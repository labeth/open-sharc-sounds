# SPDX-License-Identifier: GPL-3.0-or-later
# ENGMODEL-OWNER-UNIT: FU-SND-BENCH
"""GPU trainer for the factory NAM models (docs/budgets.md "Training material").

The model is neural-amp-modeler's own WaveNet implementation (MIT, pinned in
requirements-gpu.lock). It is loaded with ``nam.models._from_nam.init_from_nam`` from
``init.nam``, the classic NAM 0.5.4 file our CPU trainer starts from
(``sound-bench export-di DIR ARCH TARGET``). The weight layout is therefore exactly what our
runtime loads (sound_ref::nam, the firmware's run-time image). NAM 0.13's own exporter writes
format 0.7.0, so the trained weights are written back into the 0.5.4 file instead.

Training is the CPU trainer's (sound_ref::train::train_wavenet_batched) on the GPU:
- each step takes ``batch`` random segments of ``seg`` samples, each preceded by the receptive
  field, whose outputs are not counted (exact);
- the loss is the batch ESR;
- Adam with learning rate 3e-3 and betas 0.9 / 0.999.

Arithmetic is float32 on CUDA, where the CPU trainer uses binary64.

    python train_nam_gpu.py DIR OUT.nam [STEPS] [--seed N] [--decay F] [--config CFG.json]

``--config`` trains another architecture on the same material: CFG.json is a 0.5.4 ``config``
object (layer arrays, head_scale), and the initial weights are drawn as the CPU trainer's
``WaveNet::random`` draws them (uniform within 1/sqrt(fan-in), head scale 0.02; same
distribution, a different generator), from ``--seed``.

DIR holds train_x/y.wav (60 s DI), val_x/y.wav (12 s DI held-out) and pluck_x/y.wav (the
earlier models' pluck held-out). The script prints held-out ESRs every 250 steps and at the
end.
"""
import argparse
import json
import time

import numpy as np
import torch
from nam.models._from_nam import init_from_nam


# TRLC-LINKS: REQ-SND-410
def read_wav(path):
    """Mono 32-bit float WAV as written by sound-bench export-di (44-byte header)."""
    b = open(path, "rb").read()
    if b[:4] != b"RIFF" or b[20:22] != b"\x03\x00":
        raise ValueError(f"{path}: not a mono float WAV")
    return np.frombuffer(b[44:], dtype="<f4").copy()


# TRLC-LINKS: REQ-SND-410
def nam013_config(cfg):
    """The 0.5.4 file in the form NAM 0.13's loader takes: each layer array's 1x1 head
    rechannel (head_size, head_bias) as a ``head`` object of kernel size 1."""
    c = json.loads(json.dumps(cfg))
    for lc in c["config"]["layers"]:
        if "head" not in lc:
            lc["head"] = {"out_channels": lc.pop("head_size"), "kernel_size": 1,
                          "bias": lc.pop("head_bias")}
    return c


# TRLC-LINKS: REQ-SND-410
def random_weights(config, seed):
    """Initial weights for a 0.5.4 WaveNet config in the file's flat order, drawn as
    sound_ref::nam::WaveNet::random draws them: uniform in +-1/sqrt(fan-in), head scale 0.02."""
    g = np.random.default_rng(seed)
    w = []

    # TRLC-LINKS: REQ-SND-410
    def push(n, fan_in):
        b = 1.0 / np.sqrt(fan_in)
        w.extend(g.uniform(-b, b, n).astype(np.float32).tolist())

    for a in config["layers"]:
        c, k, cin, cond = a["channels"], a["kernel_size"], a["input_size"], a["condition_size"]
        z = 2 * c if a["gated"] else c
        push(c * cin, cin)
        for _ in a["dilations"]:
            push(z * c * k, c * k)
            push(z, c * k)
            push(z * cond, cond)
            push(c * c, c)
            push(c, c)
        push(a["head_size"] * c, c)
        if a["head_bias"]:
            push(a["head_size"], c)
    w.append(0.02)
    return w


# TRLC-LINKS: REQ-SND-410
def esr(model, x, y):
    with torch.no_grad():
        p = model(x, pad_start=True)
    return (torch.sum((p - y) ** 2) / torch.sum(y**2)).item()


# TRLC-LINKS: REQ-SND-410
def parse_args():
    ap = argparse.ArgumentParser()
    ap.add_argument("dir")
    ap.add_argument("out")
    ap.add_argument("steps", type=int, nargs="?", default=1500)
    ap.add_argument("--seed", type=int, default=7)
    ap.add_argument("--seg", type=int, default=8192)
    ap.add_argument("--batch", type=int, default=16)
    ap.add_argument("--lr", type=float, default=3e-3)
    ap.add_argument("--config", help="train this 0.5.4 config (JSON) from a fresh init")
    ap.add_argument("--compile", action="store_true", help="torch.compile the training step")
    ap.add_argument("--graph", action="store_true",
                    help="capture the whole step (segment draw, forward, backward, Adam, learning "
                    "rate decay) as one CUDA graph: one launch per step, so the host CPU is idle")
    ap.add_argument("--every", type=int, default=250, help="held-out report interval (steps)")
    ap.add_argument("--decay", type=float, default=1.0,
                    help="final learning rate as a fraction of --lr (exponential decay); "
                    "1 = constant, as the CPU trainer")
    return ap.parse_args()


# TRLC-LINKS: REQ-SND-410
def load_model(a, dev):
    """The model of DIR/init.nam (with ``--config``: that config, fresh weights), checked to
    round-trip the 0.5.4 weight layout, on ``dev``; and the 0.5.4 file it came from."""
    cfg = json.load(open(f"{a.dir}/init.nam"))
    if a.config:
        cfg["config"] = json.load(open(a.config))
        cfg["weights"] = random_weights(cfg["config"], a.seed)
    model = init_from_nam(nam013_config(cfg))
    w0 = np.asarray(model._export_weights(), dtype=np.float32)
    if not np.array_equal(w0, np.array(cfg["weights"], dtype=np.float32)):
        raise RuntimeError("NAM does not round-trip the 0.5.4 weight layout")
    return model.to(dev), cfg


# TRLC-LINKS: REQ-SND-410
def zero_optimizer_state(opt):
    """Zeroes every tensor in the optimizer's state."""
    for v in [v for st in opt.state.values() for v in st.values()]:
        if torch.is_tensor(v):
            v.zero_()


class Trainer:
    """The training material on the GPU and the two training loops (CUDA graph, eager)."""

    # TRLC-LINKS: REQ-SND-410
    def __init__(self, a, model, dev):
        self.a, self.model, self.dev = a, model, dev
        self.rf = model.receptive_field
        self.data = {
            k: [torch.tensor(read_wav(f"{a.dir}/{k}_{s}.wav"), device=dev) for s in "xy"]
            for k in ("train", "val", "pluck")
        }
        self.x, self.y = self.data["train"]
        # every batch is one gather on the GPU: segment starts drawn there, indices = start + offsets
        self.offs_x = torch.arange(-self.rf + 1, a.seg, device=dev)
        self.offs_y = torch.arange(0, a.seg, device=dev)
        self.n = len(self.x)
        self.gamma = a.decay ** (1.0 / a.steps)
        self.t0 = None

    # TRLC-LINKS: REQ-SND-410
    def due(self, step):
        """Whether the held-out ESRs are reported after ``step``."""
        return step % self.a.every == 0 or step == self.a.steps

    # TRLC-LINKS: REQ-SND-410
    def report(self, step, loss):
        model, data = self.model, self.data
        model.eval()
        print(
            f"step {step}: batch ESR {loss:.4f}, held-out DI {esr(model, *data['val']):.4f}, "
            f"pluck {esr(model, *data['pluck']):.4f} ({time.time() - self.t0:.0f}s)",
            flush=True,
        )
        model.train()

    # TRLC-LINKS: REQ-SND-410
    def warm_up(self, opt, body):
        """Runs ``body`` on a side stream (allocates the Adam state), then restores the initial
        weights and zeroes the optimizer state."""
        w_init = [q.detach().clone() for q in self.model.parameters()]
        side = torch.cuda.Stream()
        side.wait_stream(torch.cuda.current_stream())
        with torch.cuda.stream(side):
            for _ in range(3):
                opt.zero_grad(set_to_none=True)
                body()
        torch.cuda.current_stream().wait_stream(side)
        with torch.no_grad():
            for q, w in zip(self.model.parameters(), w_init, strict=True):
                q.copy_(w)
            zero_optimizer_state(opt)

    # TRLC-LINKS: REQ-SND-410
    def run_graph(self):
        """The whole step captured as one CUDA graph."""
        a, model, dev = self.a, self.model, self.dev
        # capturable Adam with the learning rate as a device tensor, decayed inside the graph
        torch.cuda.manual_seed(a.seed)
        lr = torch.tensor(a.lr, device=dev)
        opt = torch.optim.Adam(model.parameters(), lr=lr, betas=(0.9, 0.999), eps=1e-8,
                               capturable=True)
        loss_buf = torch.zeros((), device=dev)

        # TRLC-LINKS: REQ-SND-410
        def body():
            starts = torch.randint(self.rf, self.n - a.seg, (a.batch, 1), device=dev)
            p = model(self.x[starts + self.offs_x], pad_start=False)
            yb = self.y[starts + self.offs_y]
            l = torch.sum((p - yb) ** 2) / torch.sum(yb**2)
            l.backward()
            opt.step()
            loss_buf.copy_(l.detach())

        self.warm_up(opt, body)
        torch.cuda.manual_seed(a.seed)
        opt.zero_grad(set_to_none=True)
        graph = torch.cuda.CUDAGraph()
        with torch.cuda.graph(graph):
            body()
            lr.mul_(self.gamma)
        self.t0 = time.time()
        for step in range(1, a.steps + 1):
            graph.replay()
            if self.due(step):
                self.report(step, loss_buf.item())

    # TRLC-LINKS: REQ-SND-410
    def run_eager(self):
        """One launch per operation, optionally ``torch.compile``d."""
        a, model = self.a, self.model
        gen = torch.Generator(device=self.dev)
        gen.manual_seed(a.seed)
        opt = torch.optim.Adam(model.parameters(), lr=a.lr, betas=(0.9, 0.999), eps=1e-8)
        sched = torch.optim.lr_scheduler.ExponentialLR(opt, gamma=self.gamma)

        # TRLC-LINKS: REQ-SND-410
        def train_step(xb, yb):
            p = model(xb, pad_start=False)
            l = torch.sum((p - yb) ** 2) / torch.sum(yb**2)
            opt.zero_grad(set_to_none=True)
            l.backward()
            opt.step()
            return l.detach()

        if a.compile:
            train_step = torch.compile(train_step)
        self.t0 = time.time()
        for step in range(1, a.steps + 1):
            starts = torch.randint(self.rf, self.n - a.seg, (a.batch, 1), device=self.dev,
                                   generator=gen)
            l = train_step(self.x[starts + self.offs_x], self.y[starts + self.offs_y])
            sched.step()
            if self.due(step):
                self.report(step, l.item())


# TRLC-LINKS: REQ-SND-410
def save(a, cfg, tr):
    """Writes the trained weights back into the 0.5.4 file and prints the summary."""
    model = tr.model.cpu().eval()
    cfg["weights"] = [float(v) for v in np.asarray(model._export_weights(), dtype=np.float32)]
    with open(a.out, "w") as fp:
        json.dump(cfg, fp)
    t0 = tr.t0
    print(f"{a.out}: {len(cfg['weights'])} weights, {a.steps} steps, {time.time() - t0:.0f}s, "
          f"torch {torch.__version__}, seed {a.seed}, decay {a.decay}, batch {a.batch}, "
          f"{'CUDA graph, ' if a.graph else ''}"
          f"{1000 * (time.time() - t0) / a.steps:.1f} ms/step")


# ENGMODEL-LINKS: IF-SND-BENCH-TRAINING-SET, DO-SND-BENCH-TRAINING-SET, DO-SND-NAM-MODEL, FLOW-SND-BENCH-TRAIN
# TRLC-LINKS: REQ-SND-410
def main():
    a = parse_args()
    torch.manual_seed(a.seed)
    torch.set_num_threads(1)
    dev = torch.device("cuda")
    model, cfg = load_model(a, dev)
    tr = Trainer(a, model, dev)
    if a.graph:
        tr.run_graph()
    else:
        tr.run_eager()
    save(a, cfg, tr)


if __name__ == "__main__":
    main()
