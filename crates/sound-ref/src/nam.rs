// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! NAM model JSON (`.nam`, container mapping in docs/formats.md) parsing and reference inference for the WaveNet, LSTM and Linear
//! architectures.
//!
//! Format and semantics follow the public NeuralAmpModelerCore sources (MIT, Steven Atkinson),
//! v0.2.0: `get_dsp.cpp` (JSON keys), `wavenet.cpp` (layer arrays, weight order), `dsp.cpp`
//! (Conv1D weight flattening `[out][in][tap]`, Conv1x1 `[out][in]`), `lstm.cpp` (LSTM cell,
//! weights incl. initial h/c). Architecture presets (standard/lite/feather/nano) are the
//! trainer's `get_wavenet_config` (neural-amp-modeler v0.12.3, MIT).
//!
//! A layer of a layer array, input `x` (`channels` wide) and condition `c` (the model input):
//!
//! ```text
//! z  = sum_k W_k x[t - d (K-1-k)] + b + M c[t]        (dilated conv + input mixin)
//! a  = act(z)            (gated: act(z_top) * sigmoid(z_bottom))
//! head += a
//! y  = x[t] + W1 a + b1                               (residual 1x1)
//! ```
//!
//! A layer array starts with a 1x1 "rechannel" (no bias) of its input; its head
//! accumulator starts with the previous array's head output (zero for the first array) and
//! ends with a 1x1 "head rechannel". The model output is `head_scale` times the last head
//! output.

use crate::act::Act;
use crate::rng::Rng;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct LayerArrayCfg {
    pub input_size: usize,
    pub condition_size: usize,
    pub head_size: usize,
    pub channels: usize,
    pub kernel_size: usize,
    pub dilations: Vec<usize>,
    pub activation: Act,
    pub gated: bool,
    pub head_bias: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WaveNetCfg {
    pub arrays: Vec<LayerArrayCfg>,
}

/// Trainer architecture presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Standard,
    Lite,
    Feather,
    Nano,
}

impl Preset {
    pub const ALL: [Preset; 4] = [
        Preset::Standard,
        Preset::Lite,
        Preset::Feather,
        Preset::Nano,
    ];
    // TRLC-LINKS: REQ-SND-110
    pub fn name(self) -> &'static str {
        match self {
            Preset::Standard => "standard",
            Preset::Lite => "lite",
            Preset::Feather => "feather",
            Preset::Nano => "nano",
        }
    }
    // TRLC-LINKS: REQ-SND-110
    pub fn config(self) -> WaveNetCfg {
        let full: Vec<usize> = (0..10).map(|k| 1 << k).collect();
        let (c0, h0, c1, d0, d1) = match self {
            Preset::Standard => (16, 8, 8, full.clone(), full.clone()),
            p => {
                let (c0, h0, c1) = match p {
                    Preset::Lite => (12, 6, 6),
                    Preset::Feather => (8, 4, 4),
                    _ => (4, 2, 2),
                };
                let d0: Vec<usize> = (0..7).map(|k| 1 << k).collect();
                let mut d1 = vec![128, 256, 512];
                d1.extend(full.iter().copied());
                (c0, h0, c1, d0, d1)
            }
        };
        WaveNetCfg {
            arrays: vec![
                LayerArrayCfg {
                    input_size: 1,
                    condition_size: 1,
                    head_size: h0,
                    channels: c0,
                    kernel_size: 3,
                    dilations: d0,
                    activation: Act::Tanh,
                    gated: false,
                    head_bias: false,
                },
                LayerArrayCfg {
                    input_size: c0,
                    condition_size: 1,
                    head_size: 1,
                    channels: c1,
                    kernel_size: 3,
                    dilations: d1,
                    activation: Act::Tanh,
                    gated: false,
                    head_bias: true,
                },
            ],
        }
    }
}

impl LayerArrayCfg {
    // TRLC-LINKS: REQ-SND-002, REQ-SND-113
    fn zch(&self) -> usize {
        if self.gated {
            2 * self.channels
        } else {
            self.channels
        }
    }
    // TRLC-LINKS: REQ-SND-002, REQ-SND-113
    pub fn num_weights(&self) -> usize {
        let c = self.channels;
        let z = self.zch();
        let per_layer = z * c * self.kernel_size + z + z * self.condition_size + c * c + c;
        c * self.input_size
            + per_layer * self.dilations.len()
            + self.head_size * c
            + if self.head_bias { self.head_size } else { 0 }
    }
    /// Frames of history a layer array needs (NAM `_get_receptive_field`).
    // TRLC-LINKS: REQ-SND-002, REQ-SND-113
    pub fn receptive_field(&self) -> usize {
        1 + self
            .dilations
            .iter()
            .map(|d| d * (self.kernel_size - 1))
            .sum::<usize>()
    }
    /// Multiply-accumulates per sample.
    // TRLC-LINKS: REQ-SND-113
    pub fn macs(&self) -> usize {
        let c = self.channels;
        let z = self.zch();
        let per_layer = z * c * self.kernel_size + z * self.condition_size + c * c;
        c * self.input_size + per_layer * self.dilations.len() + self.head_size * c
    }
}

impl WaveNetCfg {
    // TRLC-LINKS: REQ-SND-002, REQ-SND-113
    pub fn num_weights(&self) -> usize {
        self.arrays.iter().map(|a| a.num_weights()).sum::<usize>() + 1
    }
    // TRLC-LINKS: REQ-SND-113
    pub fn macs(&self) -> usize {
        self.arrays.iter().map(|a| a.macs()).sum()
    }
    /// Activation evaluations per sample.
    // TRLC-LINKS: REQ-SND-113
    pub fn activations(&self) -> usize {
        self.arrays
            .iter()
            .map(|a| a.zch() * a.dilations.len())
            .sum()
    }
    // TRLC-LINKS: REQ-SND-002
    pub fn validate(&self) -> Result<(), String> {
        if self.arrays.is_empty() {
            return Err("no layer arrays".into());
        }
        for (i, a) in self.arrays.iter().enumerate() {
            let prev = i.checked_sub(1).map(|p| &self.arrays[p]);
            a.check(i, prev)?;
        }
        if self.arrays.last().unwrap().head_size != 1 {
            return Err("last head_size must be 1 (mono output)".into());
        }
        Ok(())
    }
}

impl LayerArrayCfg {
    /// [`WaveNetCfg::validate`] of layer array `i`, which follows `prev`.
    // TRLC-LINKS: REQ-SND-002
    fn check(&self, i: usize, prev: Option<&LayerArrayCfg>) -> Result<(), String> {
        if self.kernel_size == 0 || self.channels == 0 || self.dilations.is_empty() {
            return Err(format!("layer array {}: empty", i));
        }
        let Some(prev) = prev else {
            return Ok(());
        };
        if self.channels != prev.head_size {
            return Err(format!(
                "layer array {}: channels {} != previous head_size {}",
                i, self.channels, prev.head_size
            ));
        }
        if self.input_size != prev.channels {
            return Err(format!("layer array {}: input_size mismatch", i));
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub dilation: usize,
    /// `[zch][channels][kernel]` (NAM flattening order).
    pub conv_w: Vec<f32>,
    pub conv_b: Vec<f32>,
    /// `[zch][condition]`.
    pub mixin: Vec<f32>,
    /// `[channels][channels]`.
    pub w1: Vec<f32>,
    pub b1: Vec<f32>,
}

#[derive(Clone, Debug)]
pub struct LayerArray {
    pub cfg: LayerArrayCfg,
    /// `[channels][input_size]`.
    pub rechannel: Vec<f32>,
    pub layers: Vec<Layer>,
    /// `[head_size][channels]`.
    pub head_w: Vec<f32>,
    pub head_b: Vec<f32>,
}

#[derive(Clone, Debug)]
pub struct WaveNet {
    pub cfg: WaveNetCfg,
    pub arrays: Vec<LayerArray>,
    pub head_scale: f32,
}

impl WaveNet {
    /// Builds from the flat NAM weight vector.
    // TRLC-LINKS: REQ-SND-002
    pub fn from_weights(cfg: WaveNetCfg, w: &[f32]) -> Result<WaveNet, String> {
        cfg.validate()?;
        if w.len() != cfg.num_weights() {
            return Err(format!(
                "weights: {} given, architecture needs {}",
                w.len(),
                cfg.num_weights()
            ));
        }
        let mut it = w.iter().copied();
        let mut take = |n: usize| -> Vec<f32> { (&mut it).take(n).collect() };
        let mut arrays = Vec::new();
        for a in &cfg.arrays {
            let c = a.channels;
            let z = a.zch();
            let rechannel = take(c * a.input_size);
            let mut layers = Vec::new();
            for &d in &a.dilations {
                layers.push(Layer {
                    dilation: d,
                    conv_w: take(z * c * a.kernel_size),
                    conv_b: take(z),
                    mixin: take(z * a.condition_size),
                    w1: take(c * c),
                    b1: take(c),
                });
            }
            let head_w = take(a.head_size * c);
            let head_b = if a.head_bias {
                take(a.head_size)
            } else {
                vec![0.0; a.head_size]
            };
            arrays.push(LayerArray {
                cfg: a.clone(),
                rechannel,
                layers,
                head_w,
                head_b,
            });
        }
        let head_scale = take(1)[0];
        Ok(WaveNet {
            cfg,
            arrays,
            head_scale,
        })
    }

    /// The flat NAM weight vector (inverse of [`WaveNet::from_weights`]).
    // TRLC-LINKS: REQ-SND-002, REQ-SND-111
    pub fn weights(&self) -> Vec<f32> {
        let mut v = Vec::new();
        for a in &self.arrays {
            v.extend(&a.rechannel);
            for l in &a.layers {
                v.extend(&l.conv_w);
                v.extend(&l.conv_b);
                v.extend(&l.mixin);
                v.extend(&l.w1);
                v.extend(&l.b1);
            }
            v.extend(&a.head_w);
            if a.cfg.head_bias {
                v.extend(&a.head_b);
            }
        }
        v.push(self.head_scale);
        v
    }

    /// Randomly initialised model (PyTorch-like uniform fan-in init, scaled so that the
    /// activations see a useful range), for test content.
    // TRLC-LINKS: REQ-SND-032, REQ-SND-110
    pub fn random(cfg: WaveNetCfg, seed: u64) -> WaveNet {
        let mut r = Rng::new(seed);
        let mut w = Vec::with_capacity(cfg.num_weights());
        for a in &cfg.arrays {
            let c = a.channels;
            let z = a.zch();
            let mut push = |n: usize, fan_in: usize, w: &mut Vec<f32>| {
                let b = 1.0 / (fan_in as f32).sqrt();
                for _ in 0..n {
                    w.push(r.uniform(b));
                }
            };
            push(c * a.input_size, a.input_size, &mut w);
            for _ in &a.dilations {
                push(z * c * a.kernel_size, c * a.kernel_size, &mut w);
                push(z, c * a.kernel_size, &mut w);
                push(z * a.condition_size, a.condition_size, &mut w);
                push(c * c, c, &mut w);
                push(c, c, &mut w);
            }
            push(a.head_size * c, c, &mut w);
            if a.head_bias {
                push(a.head_size, c, &mut w);
            }
        }
        w.push(0.02);
        WaveNet::from_weights(cfg, &w).expect("consistent")
    }

    // TRLC-LINKS: REQ-SND-002
    pub fn receptive_field(&self) -> usize {
        self.cfg
            .arrays
            .iter()
            .map(|a| a.receptive_field() - 1)
            .sum::<usize>()
            + 1
    }

    /// The state after the model has heard silence for its receptive field: the histories hold
    /// the layers' response to zero input, which is not zero (biases). NAM pads its input with
    /// that many zeros (`pad_start`), and its C++ core pre-warms the same way. Starting from
    /// [`WaveNet::state`] instead gives a start-up transient of up to a receptive field.
    /// Use this one to evaluate or render a model.
    // TRLC-LINKS: REQ-SND-002
    pub fn warm_state(&self, dsp: bool) -> WaveNetState {
        let mut st = self.state();
        self.process(&mut st, &vec![0.0; self.receptive_field()], dsp);
        st
    }

    /// All-zero histories (what a freshly placed kernel image holds; see [`WaveNet::warm_state`]).
    // TRLC-LINKS: REQ-SND-002
    pub fn state(&self) -> WaveNetState {
        WaveNetState {
            hist: self
                .arrays
                .iter()
                .map(|a| {
                    a.layers
                        .iter()
                        .map(|l| {
                            let n = l.dilation * (a.cfg.kernel_size - 1) + 1;
                            Ring {
                                buf: vec![0.0; n * a.cfg.channels],
                                frames: n,
                                pos: 0,
                            }
                        })
                        .collect()
                })
                .collect(),
        }
    }

    /// One sample through the model; `dsp` selects the activations as the DSP kernels
    /// evaluate them ([`Act::apply_dsp`]) instead of exact ones.
    // TRLC-LINKS: REQ-SND-002, REQ-SND-101
    pub fn step(&self, st: &mut WaveNetState, x: f32, dsp: bool) -> f32 {
        self.step_with(st, x, &mut |a: Act, v: f32| {
            if dsp {
                a.apply_dsp(v)
            } else {
                a.apply(v)
            }
        })
    }

    /// One sample through the model with the activations evaluated by `act` (called with the
    /// layer's activation, and with [`Act::Sigmoid`] for the gates of gated layers).
    // TRLC-LINKS: REQ-SND-002
    pub fn step_with(
        &self,
        st: &mut WaveNetState,
        x: f32,
        act: &mut dyn FnMut(Act, f32) -> f32,
    ) -> f32 {
        let cond = [x];
        let mut input: Vec<f32> = vec![x];
        let mut head: Vec<f32> = vec![0.0; self.arrays[0].cfg.channels];
        for (ai, a) in self.arrays.iter().enumerate() {
            let mut s = ArrayStep {
                cfg: &a.cfg,
                cond: &cond,
                act: &mut *act,
                cur: a.rechannel(&input),
                head,
            };
            for (li, l) in a.layers.iter().enumerate() {
                s.layer(l, &mut st.hist[ai][li]);
            }
            input = s.cur;
            head = a.head_out(&s.head);
        }
        self.head_scale * head[0]
    }

    // ENGMODEL-LINKS: IF-SND-BLOCK-API, FLOW-SND-REF-NAM-RENDER, DO-SND-BLOCK-IO
    // TRLC-LINKS: REQ-SND-002
    pub fn process(&self, st: &mut WaveNetState, x: &[f32], dsp: bool) -> Vec<f32> {
        x.iter().map(|&v| self.step(st, v, dsp)).collect()
    }
}

impl LayerArray {
    /// The 1x1 rechannel (no bias) of the array's input.
    // TRLC-LINKS: REQ-SND-002
    fn rechannel(&self, input: &[f32]) -> Vec<f32> {
        let cfg = &self.cfg;
        (0..cfg.channels)
            .map(|o| {
                (0..cfg.input_size)
                    .map(|i| self.rechannel[o * cfg.input_size + i] * input[i])
                    .sum()
            })
            .collect()
    }

    /// The head rechannel of the accumulated head.
    // TRLC-LINKS: REQ-SND-002
    fn head_out(&self, head: &[f32]) -> Vec<f32> {
        let c = self.cfg.channels;
        (0..self.cfg.head_size)
            .map(|o| {
                let mut s = self.head_b[o];
                for i in 0..c {
                    s += self.head_w[o * c + i] * head[i];
                }
                s
            })
            .collect()
    }
}

/// One sample through the layers of a layer array: the residual stream `cur` and the head
/// accumulator `head`.
struct ArrayStep<'a> {
    cfg: &'a LayerArrayCfg,
    cond: &'a [f32],
    act: &'a mut dyn FnMut(Act, f32) -> f32,
    cur: Vec<f32>,
    head: Vec<f32>,
}

impl ArrayStep<'_> {
    // TRLC-LINKS: REQ-SND-002
    fn layer(&mut self, l: &Layer, ring: &mut Ring) {
        let c = self.cfg.channels;
        ring.push(&self.cur, c);
        let z: Vec<f32> = (0..self.cfg.zch()).map(|o| self.conv(l, ring, o)).collect();
        let a = self.activate(&z);
        for o in 0..c {
            self.head[o] += a[o];
        }
        for o in 0..c {
            let mut s = self.cur[o] + l.b1[o];
            for i in 0..c {
                s += l.w1[o * c + i] * a[i];
            }
            self.cur[o] = s;
        }
    }

    /// Output `o` of the dilated convolution over the history plus the input mixin.
    // TRLC-LINKS: REQ-SND-002
    fn conv(&self, l: &Layer, ring: &Ring, o: usize) -> f32 {
        let (c, k, cs) = (
            self.cfg.channels,
            self.cfg.kernel_size,
            self.cfg.condition_size,
        );
        let mut s = l.conv_b[o];
        for i in 0..c {
            for t in 0..k {
                let back = l.dilation * (k - 1 - t);
                s += l.conv_w[(o * c + i) * k + t] * ring.get(back, c)[i];
            }
        }
        for j in 0..cs {
            s += l.mixin[o * cs + j] * self.cond[j];
        }
        s
    }

    /// The activation of `z` (times the sigmoid gate of the second half when gated).
    // TRLC-LINKS: REQ-SND-002
    fn activate(&mut self, z: &[f32]) -> Vec<f32> {
        let c = self.cfg.channels;
        (0..c)
            .map(|o| {
                let v = (self.act)(self.cfg.activation, z[o]);
                if self.cfg.gated {
                    v * (self.act)(Act::Sigmoid, z[o + c])
                } else {
                    v
                }
            })
            .collect()
    }
}

/// Frame ring buffer of `frames` x `ch` values.
#[derive(Clone, Debug)]
pub struct Ring {
    buf: Vec<f32>,
    frames: usize,
    pos: usize,
}

impl Ring {
    // TRLC-LINKS: REQ-SND-002
    fn push(&mut self, v: &[f32], ch: usize) {
        self.pos = (self.pos + 1) % self.frames;
        self.buf[self.pos * ch..(self.pos + 1) * ch].copy_from_slice(&v[..ch]);
    }
    /// Frame `back` steps in the past (0 = newest).
    // TRLC-LINKS: REQ-SND-002
    fn get(&self, back: usize, ch: usize) -> &[f32] {
        let p = (self.pos + self.frames - back) % self.frames;
        &self.buf[p * ch..(p + 1) * ch]
    }
}

#[derive(Clone, Debug)]
pub struct WaveNetState {
    hist: Vec<Vec<Ring>>,
}

// ---------------------------------------------------------------------------------- LSTM

/// Stacked LSTM with a dense head: NAM's LSTM (`skip` false) or the RTNeural/GuitarML style
/// amp model `LSTM -> Dense(1)` plus the input added to the output (`skip` true).
#[derive(Clone, Debug)]
pub struct Lstm {
    pub input_size: usize,
    pub hidden: usize,
    pub layers: Vec<LstmLayer>,
    pub head_w: Vec<f32>,
    pub head_b: f32,
    pub skip: bool,
}

#[derive(Clone, Debug)]
pub struct LstmLayer {
    pub input_size: usize,
    /// `[4H][in + H]` row-major, gate order i, f, g, o (PyTorch).
    pub w: Vec<f32>,
    pub b: Vec<f32>,
    pub h0: Vec<f32>,
    pub c0: Vec<f32>,
}

#[derive(Clone, Debug)]
pub struct LstmState {
    pub h: Vec<Vec<f32>>,
    pub c: Vec<Vec<f32>>,
}

impl Lstm {
    // TRLC-LINKS: REQ-SND-002, REQ-SND-113
    pub fn num_weights(num_layers: usize, input: usize, h: usize) -> usize {
        (0..num_layers)
            .map(|l| {
                let i = if l == 0 { input } else { h };
                4 * h * (i + h) + 4 * h + 2 * h
            })
            .sum::<usize>()
            + h
            + 1
    }

    // TRLC-LINKS: REQ-SND-002
    pub fn from_weights(shape: LstmShape, w: &[f32]) -> Result<Lstm, String> {
        let LstmShape {
            layers: num_layers,
            input,
            hidden: h,
            skip,
        } = shape;
        if w.len() != Lstm::num_weights(num_layers, input, h) {
            return Err(format!(
                "weights: {} given, LSTM needs {}",
                w.len(),
                Lstm::num_weights(num_layers, input, h)
            ));
        }
        let mut it = w.iter().copied();
        let mut take = |n: usize| -> Vec<f32> { (&mut it).take(n).collect() };
        let mut layers = Vec::new();
        for l in 0..num_layers {
            let i = if l == 0 { input } else { h };
            layers.push(LstmLayer {
                input_size: i,
                w: take(4 * h * (i + h)),
                b: take(4 * h),
                h0: take(h),
                c0: take(h),
            });
        }
        let head_w = take(h);
        let head_b = take(1)[0];
        Ok(Lstm {
            input_size: input,
            hidden: h,
            layers,
            head_w,
            head_b,
            skip,
        })
    }

    // TRLC-LINKS: REQ-SND-002
    pub fn weights(&self) -> Vec<f32> {
        let mut v = Vec::new();
        for l in &self.layers {
            v.extend(&l.w);
            v.extend(&l.b);
            v.extend(&l.h0);
            v.extend(&l.c0);
        }
        v.extend(&self.head_w);
        v.push(self.head_b);
        v
    }

    /// Randomly initialised model (uniform, bound 1 / sqrt(hidden)) with a zero initial
    /// state, for test content.
    // TRLC-LINKS: REQ-SND-032
    pub fn random(shape: LstmShape, seed: u64) -> Lstm {
        let (num_layers, input, h) = (shape.layers, shape.input, shape.hidden);
        let mut r = Rng::new(seed);
        let b = 1.0 / (h as f32).sqrt();
        let n = Lstm::num_weights(num_layers, input, h);
        let mut w: Vec<f32> = (0..n).map(|_| r.uniform(b)).collect();
        // zero initial state, as trained models typically settle there
        let mut off = 0;
        for l in 0..num_layers {
            let i = if l == 0 { input } else { h };
            off += 4 * h * (i + h) + 4 * h;
            for v in &mut w[off..off + 2 * h] {
                *v = 0.0;
            }
            off += 2 * h;
        }
        Lstm::from_weights(shape, &w).unwrap()
    }

    // TRLC-LINKS: REQ-SND-113
    pub fn macs(&self) -> usize {
        self.layers
            .iter()
            .map(|l| 4 * self.hidden * (l.input_size + self.hidden))
            .sum::<usize>()
            + self.hidden
    }

    // TRLC-LINKS: REQ-SND-002
    pub fn state(&self) -> LstmState {
        LstmState {
            h: self.layers.iter().map(|l| l.h0.clone()).collect(),
            c: self.layers.iter().map(|l| l.c0.clone()).collect(),
        }
    }

    // TRLC-LINKS: REQ-SND-002, REQ-SND-101
    pub fn step(&self, st: &mut LstmState, x: f32, dsp: bool) -> f32 {
        let hn = self.hidden;
        let mut inp = vec![x];
        let f = Acts::new(dsp);
        for (li, l) in self.layers.iter().enumerate() {
            let g = l.gates(&inp, &st.h[li][..hn]);
            f.cell(&g, &mut st.c[li][..hn], &mut st.h[li][..hn]);
            inp = st.h[li].clone();
        }
        let mut y = self.head_b;
        for u in 0..hn {
            y += self.head_w[u] * inp[u];
        }
        if self.skip {
            y + x
        } else {
            y
        }
    }

    // TRLC-LINKS: REQ-SND-002
    pub fn process(&self, st: &mut LstmState, x: &[f32], dsp: bool) -> Vec<f32> {
        x.iter().map(|&v| self.step(st, v, dsp)).collect()
    }
}

/// An LSTM's shape: stacked layers, input size, hidden size, and whether the input is added
/// to the output (`skip`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LstmShape {
    pub layers: usize,
    pub input: usize,
    pub hidden: usize,
    pub skip: bool,
}

impl LstmShape {
    /// Mono input (input size 1), the amp models' shape.
    // TRLC-LINKS: REQ-SND-002
    pub fn mono(layers: usize, hidden: usize, skip: bool) -> LstmShape {
        LstmShape {
            layers,
            input: 1,
            hidden,
            skip,
        }
    }
}

impl LstmLayer {
    /// The gate pre-activations `W [inp; h] + b` (rows i, f, g, o).
    // TRLC-LINKS: REQ-SND-002
    fn gates(&self, inp: &[f32], h: &[f32]) -> Vec<f32> {
        let hn = h.len();
        let ni = self.input_size;
        let cols = ni + hn;
        let mut g = vec![0f32; 4 * hn];
        for (r, gv) in g.iter_mut().enumerate() {
            let row = &self.w[r * cols..(r + 1) * cols];
            let mut s = self.b[r];
            for j in 0..ni {
                s += row[j] * inp[j];
            }
            for j in 0..hn {
                s += row[ni + j] * h[j];
            }
            *gv = s;
        }
        g
    }
}

/// The recurrent models' sigmoid and tanh: exact, or as the DSP kernels evaluate them.
struct Acts {
    sig: fn(f32) -> f32,
    th: fn(f32) -> f32,
}

impl Acts {
    // TRLC-LINKS: REQ-SND-101
    fn new(dsp: bool) -> Acts {
        if dsp {
            Acts {
                sig: crate::act::sigmoid_dsp,
                th: crate::act::tanh_dsp,
            }
        } else {
            Acts {
                sig: |v| Act::Sigmoid.apply(v),
                th: |v| v.tanh(),
            }
        }
    }

    /// The LSTM cell update of `c` and `h` from the gate pre-activations `g`.
    // TRLC-LINKS: REQ-SND-002
    fn cell(&self, g: &[f32], c: &mut [f32], h: &mut [f32]) {
        let (sig, th) = (self.sig, self.th);
        let hn = h.len();
        for u in 0..hn {
            let i = sig(g[u]);
            let f = sig(g[hn + u]);
            let gg = th(g[2 * hn + u]);
            let o = sig(g[3 * hn + u]);
            let cv = f * c[u] + i * gg;
            c[u] = cv;
            h[u] = o * th(cv);
        }
    }
}

// -------------------------------------------------------------------------------- Linear

/// NAM "Linear": an FIR of `receptive_field` taps (weights oldest-last in the file, see
/// `dsp.cpp` `Linear`), optional bias.
#[derive(Clone, Debug)]
pub struct Linear {
    /// `h[k]` multiplies `x[t - k]`.
    pub h: Vec<f32>,
    pub bias: f32,
}

// --------------------------------------------------------------------------------- model

#[derive(Clone, Debug)]
pub enum Arch {
    WaveNet(WaveNet),
    Lstm(Lstm),
    Linear(Linear),
}

#[derive(Clone, Debug)]
pub struct Model {
    pub version: String,
    pub sample_rate: Option<f64>,
    pub arch: Arch,
}

// TRLC-LINKS: REQ-SND-002
fn usize_of(v: &Value, k: &str) -> Result<usize, String> {
    v[k].as_u64()
        .map(|x| x as usize)
        .ok_or_else(|| format!("config.{}: missing or not an integer", k))
}

// TRLC-LINKS: REQ-SND-002
fn bool_of(v: &Value, k: &str) -> Result<bool, String> {
    v[k].as_bool()
        .ok_or_else(|| format!("config.{}: missing or not a bool", k))
}

// TRLC-LINKS: REQ-SND-002
fn weights_of(j: &Value) -> Result<Vec<f32>, String> {
    Ok(j["weights"]
        .as_array()
        .ok_or("weights: missing")?
        .iter()
        .map(|v| v.as_f64().map(|x| x as f32).ok_or("weights: non-number"))
        .collect::<Result<_, _>>()?)
}

// TRLC-LINKS: REQ-SND-002
fn layer_array_of(l: &Value) -> Result<LayerArrayCfg, String> {
    let act = l["activation"].as_str().ok_or("activation: missing")?;
    Ok(LayerArrayCfg {
        input_size: usize_of(l, "input_size")?,
        condition_size: usize_of(l, "condition_size")?,
        head_size: usize_of(l, "head_size")?,
        channels: usize_of(l, "channels")?,
        kernel_size: usize_of(l, "kernel_size")?,
        dilations: l["dilations"]
            .as_array()
            .ok_or("dilations: missing")?
            .iter()
            .map(|d| d.as_u64().map(|x| x as usize).ok_or("dilation"))
            .collect::<Result<_, _>>()?,
        activation: Act::from_name(act)
            .ok_or_else(|| format!("activation {} not supported", act))?,
        gated: bool_of(l, "gated")?,
        head_bias: bool_of(l, "head_bias")?,
    })
}

// TRLC-LINKS: REQ-SND-002
fn wavenet_of(cfg: &Value, weights: &[f32]) -> Result<WaveNet, String> {
    if !cfg["head"].is_null() {
        return Err("WaveNet with a head is not supported (nor by NAM core)".into());
    }
    let arrays = cfg["layers"]
        .as_array()
        .ok_or("config.layers: missing")?
        .iter()
        .map(layer_array_of)
        .collect::<Result<Vec<_>, _>>()?;
    let mut wn = WaveNet::from_weights(WaveNetCfg { arrays }, weights)?;
    // NAM core takes head_scale from the weight vector (last entry), not the config.
    wn.head_scale = *weights.last().unwrap();
    Ok(wn)
}

// TRLC-LINKS: REQ-SND-002
fn lstm_of(cfg: &Value, weights: &[f32]) -> Result<Lstm, String> {
    let shape = LstmShape {
        layers: usize_of(cfg, "num_layers")?,
        input: usize_of(cfg, "input_size")?,
        hidden: usize_of(cfg, "hidden_size")?,
        skip: false,
    };
    Lstm::from_weights(shape, weights)
}

// TRLC-LINKS: REQ-SND-002
fn linear_of(cfg: &Value, weights: &[f32]) -> Result<Linear, String> {
    let rf = usize_of(cfg, "receptive_field")?;
    let bias = bool_of(cfg, "bias")?;
    if weights.len() != rf + bias as usize {
        return Err("Linear: weight count".into());
    }
    Ok(Linear {
        h: (0..rf).map(|k| weights[rf - 1 - k]).collect(),
        bias: if bias { weights[rf] } else { 0.0 },
    })
}

/// The `config` of a WaveNet in NAM JSON.
// TRLC-LINKS: REQ-SND-111
fn wavenet_config_json(w: &WaveNet) -> Value {
    use serde_json::json;
    let layers: Vec<Value> = w
        .cfg
        .arrays
        .iter()
        .map(|a| {
            json!({
                "input_size": a.input_size,
                "condition_size": a.condition_size,
                "head_size": a.head_size,
                "channels": a.channels,
                "kernel_size": a.kernel_size,
                "dilations": a.dilations,
                "activation": a.activation.name(),
                "gated": a.gated,
                "head_bias": a.head_bias,
            })
        })
        .collect();
    json!({"layers": layers, "head": null, "head_scale": w.head_scale})
}

impl Model {
    // ENGMODEL-LINKS: IF-REF-NAM-FORMAT, FLOW-SND-REF-NAM-RENDER, DO-SND-NAM-MODEL
    // TRLC-LINKS: REQ-SND-002
    pub fn from_json(s: &str) -> Result<Model, String> {
        let j: Value = serde_json::from_str(s).map_err(|e| e.to_string())?;
        let version = j["version"].as_str().unwrap_or("").to_string();
        let sample_rate = j["sample_rate"].as_f64();
        let weights = weights_of(&j)?;
        let cfg = &j["config"];
        let arch = match j["architecture"].as_str().ok_or("architecture: missing")? {
            "WaveNet" => Arch::WaveNet(wavenet_of(cfg, &weights)?),
            "LSTM" => Arch::Lstm(lstm_of(cfg, &weights)?),
            "Linear" => Arch::Linear(linear_of(cfg, &weights)?),
            a => return Err(format!("architecture {} not supported", a)),
        };
        Ok(Model {
            version,
            sample_rate,
            arch,
        })
    }

    /// Serialises to NAM JSON (version 0.5.x layout).
    // ENGMODEL-LINKS: IF-REF-NAM-FORMAT, FLOW-SND-REF-NAM-TRAINING, DO-SND-NAM-MODEL
    // TRLC-LINKS: REQ-SND-111
    pub fn to_json(&self) -> String {
        use serde_json::json;
        let (arch, config, weights) = match &self.arch {
            Arch::WaveNet(w) => ("WaveNet", wavenet_config_json(w), w.weights()),
            Arch::Lstm(l) => (
                "LSTM",
                json!({"num_layers": l.layers.len(), "input_size": l.input_size, "hidden_size": l.hidden}),
                l.weights(),
            ),
            Arch::Linear(l) => {
                let mut w: Vec<f32> = l.h.iter().rev().copied().collect();
                w.push(l.bias);
                (
                    "Linear",
                    json!({"receptive_field": l.h.len(), "bias": true}),
                    w,
                )
            }
        };
        json!({
            "version": self.version,
            "architecture": arch,
            "config": config,
            "weights": weights,
            "sample_rate": self.sample_rate,
            "metadata": {"name": "generated test content (sound-ref)"},
        })
        .to_string()
    }
}

// ----------------------------------------------------------------------------------- GRU

/// Single-layer GRU amp model with a dense head (RTNeural / AIDA-X layout, Keras
/// `reset_after=True` semantics, gate order z, r, c):
///
/// ```text
/// z = sigmoid(Wz x + bz + Uz h + rz)      r = sigmoid(Wr x + br + Ur h + rr)
/// c = tanh(Wc x + bc + r * (Uc h + rc))   h' = z h + (1 - z) c
/// y = head . h' + head_b (+ x with skip)
/// ```
/// (`b` input biases, `r*` recurrent biases.)
#[derive(Clone, Debug)]
pub struct Gru {
    pub hidden: usize,
    /// `[3H]` (input size 1).
    pub w: Vec<f32>,
    /// `[3H][H]` row-major.
    pub u: Vec<f32>,
    pub b_in: Vec<f32>,
    pub b_rec: Vec<f32>,
    pub head_w: Vec<f32>,
    pub head_b: f32,
    pub skip: bool,
}

impl Gru {
    /// Flat weights in the Keras / AIDA-X export order (gate order z, r, h): GRU `kernel`
    /// `[1][3H]`, `recurrent_kernel` `[H][3H]` (row-major), `bias` `[2][3H]` (input, then
    /// recurrent), dense `kernel` `[H][1]`, dense `bias` `[1]` (Keras API reference,
    /// keras.layers.GRU / Dense weights; RTNeural's GRU loader reads the same tensors).
    // TRLC-LINKS: REQ-SND-112, REQ-SND-113
    pub fn num_weights(h: usize) -> usize {
        3 * h + 3 * h * h + 6 * h + h + 1
    }

    /// [`Gru`] from [`Gru::weights`]-ordered flat weights (see [`Gru::num_weights`]).
    // TRLC-LINKS: REQ-SND-112
    pub fn from_weights(h: usize, w: &[f32], skip: bool) -> Result<Gru, String> {
        if w.len() != Gru::num_weights(h) {
            return Err(format!(
                "weights: {} given, GRU needs {}",
                w.len(),
                Gru::num_weights(h)
            ));
        }
        let k = &w[..3 * h];
        let rk = &w[3 * h..3 * h + 3 * h * h];
        let b = &w[3 * h + 3 * h * h..9 * h + 3 * h * h];
        let d = &w[9 * h + 3 * h * h..];
        let mut u = vec![0f32; 3 * h * h];
        for r in 0..3 * h {
            for c in 0..h {
                u[r * h + c] = rk[c * 3 * h + r];
            }
        }
        Ok(Gru {
            hidden: h,
            w: k.to_vec(),
            u,
            b_in: b[..3 * h].to_vec(),
            b_rec: b[3 * h..].to_vec(),
            head_w: d[..h].to_vec(),
            head_b: d[h],
            skip,
        })
    }

    /// The flat weights in the order [`Gru::from_weights`] reads.
    // TRLC-LINKS: REQ-SND-112
    pub fn weights(&self) -> Vec<f32> {
        let h = self.hidden;
        let mut v = self.w.clone();
        for c in 0..h {
            for r in 0..3 * h {
                v.push(self.u[r * h + c]);
            }
        }
        v.extend(&self.b_in);
        v.extend(&self.b_rec);
        v.extend(&self.head_w);
        v.push(self.head_b);
        v
    }

    // TRLC-LINKS: REQ-SND-112, REQ-SND-032
    pub fn random(h: usize, seed: u64, skip: bool) -> Gru {
        let mut r = Rng::new(seed);
        let s = 1.0 / (h as f32).sqrt();
        let mut v = |n: usize| -> Vec<f32> { (0..n).map(|_| r.uniform(s)).collect() };
        Gru {
            hidden: h,
            w: v(3 * h),
            u: v(3 * h * h),
            b_in: v(3 * h),
            b_rec: v(3 * h),
            head_w: v(h),
            head_b: v(1)[0],
            skip,
        }
    }

    // TRLC-LINKS: REQ-SND-113
    pub fn macs(&self) -> usize {
        3 * self.hidden * (self.hidden + 1) + self.hidden
    }

    // TRLC-LINKS: REQ-SND-112
    pub fn process(&self, h: &mut [f32], x: &[f32], dsp: bool) -> Vec<f32> {
        let n = self.hidden;
        type F = fn(f32) -> f32;
        let (sig, th): (F, F) = if dsp {
            (crate::act::sigmoid_dsp, crate::act::tanh_dsp)
        } else {
            (|v| Act::Sigmoid.apply(v), |v| v.tanh())
        };
        x.iter()
            .map(|&xv| {
                let mut hn = vec![0f32; n];
                let rec = |row: usize, h: &[f32]| -> f32 {
                    let mut s = self.b_rec[row];
                    for j in 0..n {
                        s += self.u[row * n + j] * h[j];
                    }
                    s
                };
                for k in 0..n {
                    // z and r: one sum of (b_in + b_rec) + w x + U h, in that order
                    let zr = |row: usize| -> f32 {
                        let mut s = self.b_in[row] + self.b_rec[row];
                        s += self.w[row] * xv;
                        for j in 0..n {
                            s += self.u[row * n + j] * h[j];
                        }
                        s
                    };
                    let z = sig(zr(k));
                    let r = sig(zr(n + k));
                    let c =
                        th(self.b_in[2 * n + k] + self.w[2 * n + k] * xv + r * rec(2 * n + k, h));
                    hn[k] = z * h[k] + (1.0 - z) * c;
                }
                h.copy_from_slice(&hn);
                let mut y = self.head_b;
                for k in 0..n {
                    y += self.head_w[k] * h[k];
                }
                if self.skip {
                    y + xv
                } else {
                    y
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod gru_weights {
    use super::Gru;

    // TRLC-LINKS: REQ-SND-112
    #[test]
    fn keras_order_round_trip() {
        let g = Gru::random(8, 3, true);
        let w = g.weights();
        assert_eq!(w.len(), Gru::num_weights(8));
        let h = Gru::from_weights(8, &w, true).unwrap();
        assert_eq!(h.u, g.u);
        assert_eq!(h.b_rec, g.b_rec);
        assert_eq!(h.weights(), w);
    }
}
