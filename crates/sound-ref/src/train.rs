// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! A small trainer for NAM WaveNets (non-gated, tanh), so that test content can be a model
//! trained by us on our own signals (docs/architecture.md "Content rules"): the forward pass
//! is [`WaveNet::step`] over a whole sequence from zero state, the gradient is exact
//! (backpropagation through the dilated convolutions, IEEE 754 binary64 internally), the
//! optimiser Adam (Kingma & Ba 2015, "Adam: A Method for Stochastic Optimization",
//! algorithm 1). The loss is the error-to-signal ratio sum (y - t)^2 / sum t^2.

use crate::nam::{Layer, LayerArray, LayerArrayCfg, WaveNet, WaveNetCfg};

struct ArrayCache {
    /// `cur[l]`: layer l's input frames (`cur[0]` after the rechannel), L + 1 entries.
    cur: Vec<Vec<f64>>,
    act: Vec<Vec<f64>>,
    head: Vec<f64>,
    hout: Vec<f64>,
}

/// What a layer array's forward pass starts from: its input frames (`in_size` wide), the
/// model input `x`, and the previous array's head output (with its width).
struct ArrayInput<'a> {
    input: &'a [f64],
    in_size: usize,
    x: &'a [f64],
    head_init: Option<&'a (Vec<f64>, usize)>,
}

/// The taps of a dilated convolution that reach back no further than frame 0 from frame `t`.
// TRLC-LINKS: REQ-SND-110
fn taps(l: &Layer, k: usize, t: usize) -> impl Iterator<Item = usize> + '_ {
    (0..k).filter(move |&tap| t >= l.dilation * (k - 1 - tap))
}

// TRLC-LINKS: REQ-SND-110
fn forward(m: &WaveNet, x: &[f64]) -> (Vec<f64>, Vec<ArrayCache>) {
    let t_len = x.len();
    let mut caches: Vec<ArrayCache> = Vec::new();
    let mut input: Vec<f64> = x.to_vec();
    let mut in_size = 1;
    let mut head_init: Option<(Vec<f64>, usize)> = None;
    for a in &m.arrays {
        assert!(!a.cfg.gated, "training: gated layers not supported");
        let cache = array_forward(
            a,
            &ArrayInput {
                input: &input,
                in_size,
                x,
                head_init: head_init.as_ref(),
            },
        );
        input = cache.cur.last().unwrap().clone();
        in_size = a.cfg.channels;
        head_init = Some((cache.hout.clone(), a.cfg.head_size));
        caches.push(cache);
    }
    let hl = caches.last().unwrap();
    let y: Vec<f64> = (0..t_len)
        .map(|t| m.head_scale as f64 * hl.hout[t])
        .collect();
    (y, caches)
}

// TRLC-LINKS: REQ-SND-110
fn array_forward(a: &LayerArray, inp: &ArrayInput) -> ArrayCache {
    let cfg = &a.cfg;
    let c = cfg.channels;
    let t_len = inp.x.len();
    let in_size = inp.in_size;
    let cur0: Vec<f64> = (0..t_len * c)
        .map(|to| {
            let (t, o) = (to / c, to % c);
            let mut s = 0.0;
            for i in 0..in_size {
                s += a.rechannel[o * in_size + i] as f64 * inp.input[t * in_size + i];
            }
            s
        })
        .collect();
    let mut head = vec![0f64; t_len * c];
    if let Some((h, hs)) = inp.head_init {
        assert_eq!(*hs, c);
        head.copy_from_slice(h);
    }
    let fwd = LayerFwd { cfg, x: inp.x };
    let mut cur = vec![cur0];
    let mut acts = Vec::new();
    for l in &a.layers {
        let (act, next) = fwd.run(l, cur.last().unwrap(), &mut head);
        acts.push(act);
        cur.push(next);
    }
    let hout = head_forward(a, &head, t_len);
    ArrayCache {
        cur,
        act: acts,
        head,
        hout,
    }
}

/// The head rechannel of the accumulated head, frame by frame.
// TRLC-LINKS: REQ-SND-110
fn head_forward(a: &LayerArray, head: &[f64], t_len: usize) -> Vec<f64> {
    let (c, hs) = (a.cfg.channels, a.cfg.head_size);
    (0..t_len * hs)
        .map(|to| {
            let (t, o) = (to / hs, to % hs);
            let mut s = a.head_b[o] as f64;
            for i in 0..c {
                s += a.head_w[o * c + i] as f64 * head[t * c + i];
            }
            s
        })
        .collect()
}

/// The forward pass of the layers of one array over the whole sequence `x`.
struct LayerFwd<'a> {
    cfg: &'a LayerArrayCfg,
    x: &'a [f64],
}

impl LayerFwd<'_> {
    /// Layer `l` on the input frames `prev`: its activations and output frames; adds the
    /// activations to `head`.
    // TRLC-LINKS: REQ-SND-110
    fn run(&self, l: &Layer, prev: &[f64], head: &mut [f64]) -> (Vec<f64>, Vec<f64>) {
        let c = self.cfg.channels;
        let act: Vec<f64> = (0..prev.len())
            .map(|to| self.z(l, prev, to).tanh())
            .collect();
        for (h, a) in head.iter_mut().zip(&act) {
            *h += a;
        }
        let mut next = prev.to_vec();
        for (to, nv) in next.iter_mut().enumerate() {
            let (t, o) = (to / c, to % c);
            let mut s = l.b1[o] as f64;
            for i in 0..c {
                s += l.w1[o * c + i] as f64 * act[t * c + i];
            }
            *nv += s;
        }
        (act, next)
    }

    /// The pre-activation of channel `o` at frame `t` (`to = t c + o`).
    // TRLC-LINKS: REQ-SND-110
    fn z(&self, l: &Layer, prev: &[f64], to: usize) -> f64 {
        let (c, k) = (self.cfg.channels, self.cfg.kernel_size);
        let (t, o) = (to / c, to % c);
        let mut s = l.conv_b[o] as f64 + l.mixin[o] as f64 * self.x[t];
        for i in 0..c {
            for tap in taps(l, k, t) {
                let back = l.dilation * (k - 1 - tap);
                s += l.conv_w[(o * c + i) * k + tap] as f64 * prev[(t - back) * c + i];
            }
        }
        s
    }
}

/// Gradient of the loss with respect to the flat weights (the order of [`WaveNet::weights`]),
/// and the loss.
// TRLC-LINKS: REQ-SND-110
pub fn gradient(m: &WaveNet, x: &[f32], target: &[f32]) -> (Vec<f64>, f64) {
    let energy: f64 = target
        .iter()
        .map(|&v| (v as f64) * (v as f64))
        .sum::<f64>()
        .max(1e-12);
    gradient_masked(m, Pair { x, target }, Mask { skip: 0, energy })
}

/// A training signal: the model input `x` and the wanted output `target`.
#[derive(Clone, Copy, Debug)]
pub struct Pair<'a> {
    pub x: &'a [f32],
    pub target: &'a [f32],
}

/// Which outputs a loss counts (from `skip` on) and its normalisation `energy`.
#[derive(Clone, Copy, Debug)]
pub struct Mask {
    pub skip: usize,
    pub energy: f64,
}

/// [`gradient`] counting only the outputs from `mask.skip` on (the first `skip` samples are
/// the receptive-field prefix of a training segment), normalised by `mask.energy`: the
/// gradient of sum_{t >= skip} (y - t)^2 / energy.
// TRLC-LINKS: REQ-SND-110
pub fn gradient_masked(m: &WaveNet, data: Pair, mask: Mask) -> (Vec<f64>, f64) {
    let xd: Vec<f64> = data.x.iter().map(|&v| v as f64).collect();
    let (y, caches) = forward(m, &xd);
    let t_len = data.x.len();
    let (loss, dy) = loss_and_dy(&y, data.target, mask);
    let hl = &caches.last().unwrap().hout;
    let g_scale: f64 = (0..t_len).map(|t| dy[t] * hl[t]).sum();
    // per-array gradients, assembled in the flat order at the end
    let na = m.arrays.len();
    let mut grads: Vec<Vec<f64>> = vec![Vec::new(); na];
    let mut back = Grads {
        dout_cur: vec![0.0; t_len * m.arrays[na - 1].cfg.channels],
        dhout: dy.iter().map(|v| v * m.head_scale as f64).collect(),
    };
    for ai in (0..na).rev() {
        // rechannel: cur0 = R inp
        let inp: Vec<f64> = if ai == 0 {
            xd.clone()
        } else {
            caches[ai - 1].cur.last().unwrap().clone()
        };
        let ab = ArrayBack {
            a: &m.arrays[ai],
            cache: &caches[ai],
            xd: &xd,
        };
        let (g, into_prev) = ab.run(&back, &inp);
        grads[ai] = g;
        // into the previous array: its last residual output and its head output
        back = into_prev;
    }
    let mut flat: Vec<f64> = grads.concat();
    flat.push(g_scale);
    (flat, loss)
}

/// The masked loss of the outputs `y` and its gradient with respect to them.
// TRLC-LINKS: REQ-SND-110
fn loss_and_dy(y: &[f64], target: &[f32], mask: Mask) -> (f64, Vec<f64>) {
    let (skip, energy) = (mask.skip, mask.energy);
    let loss: f64 = y
        .iter()
        .zip(target)
        .skip(skip)
        .map(|(a, &b)| (a - b as f64).powi(2))
        .sum::<f64>()
        / energy;
    let dy: Vec<f64> = y
        .iter()
        .zip(target)
        .enumerate()
        .map(|(t, (a, &b))| {
            if t < skip {
                0.0
            } else {
                2.0 * (a - b as f64) / energy
            }
        })
        .collect();
    (loss, dy)
}

/// The loss gradient with respect to an array's outputs: its last residual output
/// (`dout_cur`) and its head output (`dhout`).
struct Grads {
    dout_cur: Vec<f64>,
    dhout: Vec<f64>,
}

/// Backpropagation through one layer array.
struct ArrayBack<'a> {
    a: &'a LayerArray,
    cache: &'a ArrayCache,
    xd: &'a [f64],
}

impl ArrayBack<'_> {
    /// The array's flat weight gradient from the gradients of its outputs and its input
    /// frames `inp`; and the gradients of its inputs (the previous array's outputs).
    // TRLC-LINKS: REQ-SND-110
    fn run(&self, out: &Grads, inp: &[f64]) -> (Vec<f64>, Grads) {
        let (a, cfg) = (self.a, &self.a.cfg);
        let (g_head_w, g_head_b, dhead) = self.head_back(&out.dhout);
        let nl = a.layers.len();
        let mut lgrads: Vec<[Vec<f64>; 5]> = Vec::new();
        let mut dcur = out.dout_cur.clone();
        for li in (0..nl).rev() {
            let lb = LayerBack {
                cfg,
                l: &a.layers[li],
                prev: &self.cache.cur[li],
                act: &self.cache.act[li],
                xd: self.xd,
            };
            let (lg, dprev) = lb.run(&dcur, &dhead);
            lgrads.push(lg);
            dcur = dprev;
        }
        lgrads.reverse();
        let (g_r, dinp) = self.rechannel_back(&dcur, inp);
        let mut g = g_r;
        for lg in &lgrads {
            for v in lg {
                g.extend(v);
            }
        }
        g.extend(&g_head_w);
        if cfg.head_bias {
            g.extend(&g_head_b);
        }
        let into_prev = Grads {
            dout_cur: dinp,
            dhout: dhead,
        };
        (g, into_prev)
    }

    /// Head rechannel: gradients of its weights and bias, and of the accumulated head.
    // TRLC-LINKS: REQ-SND-110
    fn head_back(&self, dhout: &[f64]) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let a = self.a;
        let (c, hs) = (a.cfg.channels, a.cfg.head_size);
        let t_len = self.xd.len();
        let mut g_head_w = vec![0f64; hs * c];
        let mut g_head_b = vec![0f64; hs];
        let mut dhead = vec![0f64; t_len * c];
        for to in 0..t_len * hs {
            let (t, o) = (to / hs, to % hs);
            let d = dhout[t * hs + o];
            g_head_b[o] += d;
            for i in 0..c {
                g_head_w[o * c + i] += d * self.cache.head[t * c + i];
                dhead[t * c + i] += a.head_w[o * c + i] as f64 * d;
            }
        }
        (g_head_w, g_head_b, dhead)
    }

    /// Rechannel (`cur0 = R inp`): gradients of its weights and of its input.
    // TRLC-LINKS: REQ-SND-110
    fn rechannel_back(&self, dcur: &[f64], inp: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let a = self.a;
        let (c, in_size) = (a.cfg.channels, a.cfg.input_size);
        let t_len = self.xd.len();
        let mut g_r = vec![0f64; c * in_size];
        let mut dinp = vec![0f64; t_len * in_size];
        for to in 0..t_len * c {
            let (t, o) = (to / c, to % c);
            let d = dcur[t * c + o];
            for i in 0..in_size {
                g_r[o * in_size + i] += d * inp[t * in_size + i];
                dinp[t * in_size + i] += a.rechannel[o * in_size + i] as f64 * d;
            }
        }
        (g_r, dinp)
    }
}

/// Backpropagation through one layer, from its forward cache.
struct LayerBack<'a> {
    cfg: &'a LayerArrayCfg,
    l: &'a Layer,
    prev: &'a [f64],
    act: &'a [f64],
    xd: &'a [f64],
}

/// A layer's gradient accumulators (`[conv_w, conv_b, mixin, w1, b1]` and its input).
struct LayerGrad {
    g_w: Vec<f64>,
    g_b: Vec<f64>,
    g_mix: Vec<f64>,
    g_w1: Vec<f64>,
    g_b1: Vec<f64>,
    dprev: Vec<f64>,
}

impl LayerBack<'_> {
    /// The layer's weight gradients and the gradient of its input, from the gradients of its
    /// output `dcur` and of the head `dhead`.
    // TRLC-LINKS: REQ-SND-110
    fn run(&self, dcur: &[f64], dhead: &[f64]) -> ([Vec<f64>; 5], Vec<f64>) {
        let (c, k) = (self.cfg.channels, self.cfg.kernel_size);
        let mut g = LayerGrad {
            g_w: vec![0f64; c * c * k],
            g_b: vec![0f64; c],
            g_mix: vec![0f64; c],
            g_w1: vec![0f64; c * c],
            g_b1: vec![0f64; c],
            dprev: dcur.to_vec(),
        };
        for t in (0..self.xd.len()).rev() {
            let dz = self.dz(t, dcur, dhead);
            self.residual_back(t, dcur, &mut g);
            self.conv_back_frame(t, &dz, &mut g);
        }
        ([g.g_w, g.g_b, g.g_mix, g.g_w1, g.g_b1], g.dprev)
    }

    /// The gradient of the pre-activations at frame `t`.
    // TRLC-LINKS: REQ-SND-110
    fn dz(&self, t: usize, dcur: &[f64], dhead: &[f64]) -> Vec<f64> {
        let c = self.cfg.channels;
        let mut dz = vec![0f64; c];
        for i in 0..c {
            let mut da = dhead[t * c + i];
            for o in 0..c {
                da += self.l.w1[o * c + i] as f64 * dcur[t * c + o];
            }
            let av = self.act[t * c + i];
            dz[i] = da * (1.0 - av * av);
        }
        dz
    }

    /// The residual 1x1's weight and bias gradients at frame `t`.
    // TRLC-LINKS: REQ-SND-110
    fn residual_back(&self, t: usize, dcur: &[f64], g: &mut LayerGrad) {
        let c = self.cfg.channels;
        for o in 0..c {
            let d = dcur[t * c + o];
            g.g_b1[o] += d;
            for i in 0..c {
                g.g_w1[o * c + i] += d * self.act[t * c + i];
            }
        }
    }

    /// The dilated convolution's gradients from the pre-activation gradients `dz` at frame `t`.
    // TRLC-LINKS: REQ-SND-110
    fn conv_back_frame(&self, t: usize, dz: &[f64], g: &mut LayerGrad) {
        for (o, &d) in dz.iter().enumerate() {
            if d == 0.0 {
                continue;
            }
            self.conv_back((t, o, d), g);
        }
    }

    /// The dilated convolution's gradients from pre-activation gradient `d` of channel `o` at
    /// frame `t`, and its share of the input gradient.
    // TRLC-LINKS: REQ-SND-110
    fn conv_back(&self, (t, o, d): (usize, usize, f64), g: &mut LayerGrad) {
        let (c, k) = (self.cfg.channels, self.cfg.kernel_size);
        let l = self.l;
        g.g_b[o] += d;
        g.g_mix[o] += d * self.xd[t];
        for i in 0..c {
            for tap in taps(l, k, t) {
                let back = l.dilation * (k - 1 - tap);
                g.g_w[(o * c + i) * k + tap] += d * self.prev[(t - back) * c + i];
                g.dprev[(t - back) * c + i] += l.conv_w[(o * c + i) * k + tap] as f64 * d;
            }
        }
    }
}

/// What to train and how: the architecture, Adam steps of rate `lr`, the initialisation seed.
#[derive(Clone, Debug)]
pub struct TrainOpts {
    pub cfg: WaveNetCfg,
    pub steps: usize,
    pub lr: f64,
    pub seed: u64,
}

/// Adam's moment estimates.
struct Adam {
    mo: Vec<f64>,
    ve: Vec<f64>,
    lr: f64,
}

impl Adam {
    /// One Adam step (`step` from 1) of the weights `w` along the gradient `g`.
    // TRLC-LINKS: REQ-SND-110
    fn update(&mut self, w: &mut [f64], g: &[f64], step: usize) {
        let (b1, b2, eps) = (0.9f64, 0.999f64, 1e-8f64);
        let lr = self.lr;
        let (mo, ve) = (&mut self.mo, &mut self.ve);
        for j in 0..w.len() {
            mo[j] = b1 * mo[j] + (1.0 - b1) * g[j];
            ve[j] = b2 * ve[j] + (1.0 - b2) * g[j] * g[j];
            let mh = mo[j] / (1.0 - b1.powi(step as i32));
            let vh = ve[j] / (1.0 - b2.powi(step as i32));
            w[j] -= lr * mh / (vh.sqrt() + eps);
        }
    }
}

/// A training run: options and the per-step report.
struct Run<'a> {
    opts: &'a TrainOpts,
    report: &'a mut dyn FnMut(usize, f64, &WaveNet),
}

impl Run<'_> {
    /// Adam from the model `m`, with `grad` giving the gradient and loss of a model; returns
    /// the model and the last loss.
    // TRLC-LINKS: REQ-SND-110
    fn adam(
        self,
        mut m: WaveNet,
        mut grad: impl FnMut(&WaveNet) -> (Vec<f64>, f64),
    ) -> (WaveNet, f64) {
        let cfg = &self.opts.cfg;
        let mut w: Vec<f64> = m.weights().iter().map(|&v| v as f64).collect();
        let n = w.len();
        let mut adam = Adam {
            mo: vec![0f64; n],
            ve: vec![0f64; n],
            lr: self.opts.lr,
        };
        let mut loss = f64::INFINITY;
        for step in 1..=self.opts.steps {
            let (g, l) = grad(&m);
            loss = l;
            adam.update(&mut w, &g, step);
            let wf: Vec<f32> = w.iter().map(|&v| v as f32).collect();
            m = WaveNet::from_weights(cfg.clone(), &wf).expect("weights");
            (self.report)(step, loss, &m);
        }
        (m, loss)
    }
}

/// Trains a WaveNet of `opts.cfg` to map `data.x` to `data.target` (from zero state),
/// `opts.steps` Adam steps of rate `opts.lr` on the whole sequence; returns the model and the
/// final loss (ESR).
// ENGMODEL-LINKS: IF-SND-REF-TRAINING, FLOW-SND-REF-NAM-TRAINING, DO-SND-NAM-MODEL
// TRLC-LINKS: REQ-SND-110
pub fn train_wavenet(opts: &TrainOpts, data: Pair) -> (WaveNet, f64) {
    train_wavenet_report(opts, data, &mut |_, _, _| {})
}

/// [`train_wavenet`] calling `report(step, loss, model)` after every step.
// ENGMODEL-LINKS: IF-SND-REF-TRAINING, FLOW-SND-REF-NAM-TRAINING, DO-SND-NAM-MODEL
// TRLC-LINKS: REQ-SND-110
pub fn train_wavenet_report(
    opts: &TrainOpts,
    data: Pair,
    report: &mut dyn FnMut(usize, f64, &WaveNet),
) -> (WaveNet, f64) {
    let m = WaveNet::random(opts.cfg.clone(), opts.seed);
    Run { opts, report }.adam(m, |m| gradient(m, data.x, data.target))
}

/// A long training signal cut into minibatches: every step draws `batch` random segments of
/// `seg` samples; their gradients are summed on `threads` threads.
#[derive(Clone, Copy, Debug)]
pub struct Segments<'a> {
    pub data: Pair<'a>,
    pub seg: usize,
    pub batch: usize,
    pub threads: usize,
}

impl Segments<'_> {
    /// The summed gradient and loss of the segments starting at `ss` (each preceded by the
    /// receptive field `rf`), normalised by `energy`.
    // TRLC-LINKS: REQ-SND-110
    fn chunk_gradient(&self, m: &WaveNet, ss: &[usize], energy: f64) -> (Vec<f64>, f64) {
        let (x, target, seg) = (self.data.x, self.data.target, self.seg);
        let rf = m.receptive_field();
        let mut g = vec![0f64; m.cfg.num_weights()];
        let mut l = 0.0;
        for &s in ss {
            let part = Pair {
                x: &x[s - rf..s + seg],
                target: &target[s - rf..s + seg],
            };
            let (gs, ls) = gradient_masked(m, part, Mask { skip: rf, energy });
            g.iter_mut().zip(gs).for_each(|(a, b)| *a += b);
            l += ls;
        }
        (g, l)
    }

    /// One step's gradient and batch ESR for the segments starting at `starts`.
    // TRLC-LINKS: REQ-SND-110
    fn batch_gradient(&self, m: &WaveNet, starts: &[usize]) -> (Vec<f64>, f64) {
        let (target, seg) = (self.data.target, self.seg);
        let energy: f64 = starts
            .iter()
            .flat_map(|&s| target[s..s + seg].iter())
            .map(|&v| (v as f64) * (v as f64))
            .sum::<f64>()
            .max(1e-12);
        let threads = self.threads.max(1);
        let results: Vec<(Vec<f64>, f64)> = std::thread::scope(|sc| {
            let hs: Vec<_> = (0..threads)
                .map(|k| {
                    let ss: Vec<usize> = starts.iter().copied().skip(k).step_by(threads).collect();
                    sc.spawn(move || self.chunk_gradient(m, &ss, energy))
                })
                .collect();
            hs.into_iter().map(|h| h.join().expect("worker")).collect()
        });
        let mut g = vec![0f64; m.cfg.num_weights()];
        let mut loss = 0.0;
        for (gs, ls) in results {
            g.iter_mut().zip(gs).for_each(|(a, b)| *a += b);
            loss += ls;
        }
        (g, loss)
    }
}

/// Minibatch training on a long signal: every step draws `set.batch` random segments of
/// `set.seg` samples, each preceded by the model's receptive field (its outputs there are not
/// counted), so a segment's outputs equal those of the whole signal (the WaveNet is causal
/// with a finite receptive field). The segment gradients are summed on `set.threads` threads;
/// Adam as in [`train_wavenet`]. The loss is the batch ESR.
// ENGMODEL-LINKS: IF-SND-REF-TRAINING, FLOW-SND-REF-NAM-TRAINING, DO-SND-NAM-MODEL
// TRLC-LINKS: REQ-SND-110
pub fn train_wavenet_batched(
    opts: &TrainOpts,
    set: Segments,
    report: &mut dyn FnMut(usize, f64, &WaveNet),
) -> (WaveNet, f64) {
    let (x, target, seg) = (set.data.x, set.data.target, set.seg);
    let m = WaveNet::random(opts.cfg.clone(), opts.seed);
    let rf = m.receptive_field();
    assert!(x.len() > rf + seg && x.len() == target.len());
    let mut r = crate::rng::Rng::new(opts.seed ^ 0xBA7C);
    Run { opts, report }.adam(m, |m| {
        let starts: Vec<usize> = (0..set.batch)
            .map(|_| rf + ((r.uniform(1.0) * 0.5 + 0.5) * (x.len() - rf - seg) as f32) as usize)
            .collect();
        set.batch_gradient(m, &starts)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nam::Preset;

    fn tiny() -> WaveNetCfg {
        let mut cfg = Preset::Nano.config();
        cfg.arrays[0].dilations = vec![1, 2];
        cfg.arrays[1].dilations = vec![1, 4];
        cfg
    }

    // TRLC-LINKS: REQ-SND-110
    #[test]
    fn forward_matches_inference() {
        let m = WaveNet::random(tiny(), 3);
        let x = crate::rng::test_signal(crate::rng::SignalSpec {
            n: 200,
            sr: 48000.0,
            seed: 1,
            amp: 0.5,
        });
        let want = m.process(&mut m.state(), &x, false);
        let xd: Vec<f64> = x.iter().map(|&v| v as f64).collect();
        let (y, _) = forward(&m, &xd);
        for (a, b) in y.iter().zip(&want) {
            assert!((a - *b as f64).abs() < 1e-5, "{a} {b}");
        }
    }

    // TRLC-LINKS: REQ-SND-110
    #[test]
    fn gradient_matches_finite_differences() {
        let m = WaveNet::random(tiny(), 4);
        let x = crate::rng::test_signal(crate::rng::SignalSpec {
            n: 120,
            sr: 48000.0,
            seed: 2,
            amp: 0.5,
        });
        let t: Vec<f32> = x.iter().map(|v| (2.0 * v).tanh() * 0.7).collect();
        let (g, _) = gradient(&m, &x, &t);
        let w0 = m.weights();
        let loss_at = |w: &[f32]| {
            let mm = WaveNet::from_weights(tiny(), w).unwrap();
            gradient(&mm, &x, &t).1
        };
        for j in (0..w0.len()).step_by(7) {
            let h = 1e-3f32;
            let mut wp = w0.clone();
            wp[j] += h;
            let mut wm = w0.clone();
            wm[j] -= h;
            let fd = (loss_at(&wp) - loss_at(&wm)) / (2.0 * h as f64);
            assert!(
                (fd - g[j]).abs() <= 2e-3 * (1.0 + g[j].abs()),
                "weight {j}: fd {fd} grad {}",
                g[j]
            );
        }
    }

    /// A segment with its receptive-field prefix gives the same outputs, hence the same masked
    /// gradient, as the corresponding part of the whole signal.
    // TRLC-LINKS: REQ-SND-110
    #[test]
    fn segment_gradient_equals_whole_signal_gradient() {
        let m = WaveNet::random(tiny(), 6);
        let rf = m.receptive_field();
        let x = crate::rng::test_signal(crate::rng::SignalSpec {
            n: rf + 300,
            sr: 48000.0,
            seed: 3,
            amp: 0.5,
        });
        let t: Vec<f32> = x.iter().map(|v| (2.0 * v).tanh()).collect();
        let e = 1.0;
        let (gw, lw) = gradient_masked(
            &m,
            Pair { x: &x, target: &t },
            Mask {
                skip: rf + 100,
                energy: e,
            },
        );
        let s = 100;
        let (gs, ls) = gradient_masked(
            &m,
            Pair {
                x: &x[s..],
                target: &t[s..],
            },
            Mask {
                skip: rf,
                energy: e,
            },
        );
        assert!((lw - ls).abs() < 1e-9 * lw.max(1.0), "{lw} {ls}");
        for (a, b) in gw.iter().zip(&gs) {
            assert!((a - b).abs() <= 1e-9 * (1.0 + a.abs()), "{a} {b}");
        }
    }

    // TRLC-LINKS: REQ-SND-110
    #[test]
    fn learns_a_saturator() {
        let x = crate::rng::test_signal(crate::rng::SignalSpec {
            n: 2000,
            sr: 48000.0,
            seed: 5,
            amp: 0.6,
        });
        let t: Vec<f32> = x.iter().map(|v| (3.0 * v).tanh() * 0.5).collect();
        let (_, l) = train_wavenet(
            &TrainOpts {
                cfg: tiny(),
                steps: 300,
                lr: 3e-3,
                seed: 9,
            },
            Pair { x: &x, target: &t },
        );
        assert!(l < 0.05, "loss {l}");
    }
}
