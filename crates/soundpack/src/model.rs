// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! Neural model container, kind `OHSM` (docs/formats.md §4).
//!
//! Chunks: `MDHD` header, `ARCH` architecture descriptor, `TENS` tensor table, `DATA` weights,
//! `META` metadata, `LICN` provenance. The tensor set of a model is fully determined by its
//! architecture ([`Arch::expected_tensors`]); a reader rejects a model whose table differs, so
//! the DSP kernels never see a shape they were not written for.
//!
//! Layout v1 is the canonical NAM order (what a `.nam` `weights` array implies), agreed with
//! the runtime so there is one source of truth; DSP-specific repacking (PEx/PEy channel pairs,
//! padding) happens at load time in `sound-dsp`. Every tensor is `[rows][cols][taps]`,
//! row-major, rows = outputs:
//! - dilated convolution weights are `[out][in][tap]`; tap 0 multiplies the oldest input,
//!   `x[t - d·(K-1)]`, tap K-1 the newest, `x[t]`;
//! - LSTM cell weights are one matrix `[4H][in + H]` applied to `[x; h]`, gate order i, f, g, o,
//!   with one combined bias;
//! - GRU weights are `W [3H][in]`, `U [3H][H]`, input and recurrent biases, gate order z, r, c,
//!   reset gate applied after the recurrent product ("reset after").

use crate::bytes::{Reader, Writer};
use crate::container::{Container, ContainerBuilder, Kind};
use crate::licence::{self, Provenance};
use crate::meta::{self, Meta};
use crate::{Error, Result};
use alloc::vec;
use alloc::vec::Vec;

pub const TAG_HEADER: [u8; 4] = *b"MDHD";
pub const TAG_ARCH: [u8; 4] = *b"ARCH";
pub const TAG_TENSORS: [u8; 4] = *b"TENS";
pub const TAG_DATA: [u8; 4] = *b"DATA";

/// Weights layout version described in the module docs.
pub const LAYOUT: u32 = 1;

const MAX_DIM: u32 = 1 << 16;
const MAX_ELEMS: u64 = 1 << 24;
const MAX_LAYERS: u32 = 256;
const HEADER_LEN: usize = 64;
const TENSOR_ENTRY_LEN: usize = 40;
const DATA_ALIGN: usize = 16;

/// Activation functions (codes are stable on-unit values).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Activation {
    Identity = 0,
    Tanh = 1,
    HardTanh = 2,
    FastTanh = 3,
    ReLU = 4,
    LeakyReLU = 5,
    Sigmoid = 6,
    SiLU = 7,
    HardSwish = 8,
    Softsign = 9,
}

/// Every activation, indexed by its code.
const ACTIVATIONS: [Activation; 10] = [
    Activation::Identity,
    Activation::Tanh,
    Activation::HardTanh,
    Activation::FastTanh,
    Activation::ReLU,
    Activation::LeakyReLU,
    Activation::Sigmoid,
    Activation::SiLU,
    Activation::HardSwish,
    Activation::Softsign,
];

/// Activation names, indexed by code.
const ACTIVATION_NAMES: [&str; 10] = [
    "identity",
    "tanh",
    "hardtanh",
    "fasttanh",
    "relu",
    "leakyrelu",
    "sigmoid",
    "silu",
    "hardswish",
    "softsign",
];

impl Activation {
    // TRLC-LINKS: REQ-SND-305
    pub fn from_code(c: u32) -> Result<Self> {
        usize::try_from(c)
            .ok()
            .and_then(|i| ACTIVATIONS.get(i))
            .copied()
            .ok_or(Error::Invalid("activation"))
    }
    // TRLC-LINKS: REQ-SND-305
    pub fn name(self) -> &'static str {
        ACTIVATION_NAMES[self as usize]
    }
}

/// One WaveNet layer array.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerArray {
    pub input_size: u32,
    pub condition_size: u32,
    pub head_size: u32,
    pub channels: u32,
    pub kernel_size: u32,
    pub dilations: Vec<u32>,
    pub activation: Activation,
    pub gated: bool,
    pub head_bias: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WaveNet {
    pub arrays: Vec<LayerArray>,
    pub head_scale: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lstm {
    pub input_size: u32,
    pub hidden_size: u32,
    pub num_layers: u32,
    pub output_size: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gru {
    pub input_size: u32,
    pub hidden_size: u32,
    pub output_size: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Linear {
    pub receptive_field: u32,
    pub bias: bool,
}

/// Architecture descriptor, chunk `ARCH`.
#[derive(Debug, Clone, PartialEq)]
pub enum Arch {
    WaveNet(WaveNet),
    Lstm(Lstm),
    Gru(Gru),
    Linear(Linear),
}

/// Tensor roles (stable on-unit codes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Role {
    WnRechannel = 1,
    WnConvW = 2,
    WnConvB = 3,
    WnMixin = 4,
    Wn1x1W = 5,
    Wn1x1B = 6,
    WnHeadW = 7,
    WnHeadB = 8,
    LstmW = 16,
    LstmB = 17,
    LstmH0 = 18,
    LstmC0 = 19,
    GruW = 24,
    GruU = 25,
    GruBIn = 26,
    GruBRec = 27,
    DenseW = 32,
    DenseB = 33,
    LinW = 40,
    LinB = 41,
}

/// Every tensor role, for decoding by code.
const ROLES: [Role; 20] = [
    Role::WnRechannel,
    Role::WnConvW,
    Role::WnConvB,
    Role::WnMixin,
    Role::Wn1x1W,
    Role::Wn1x1B,
    Role::WnHeadW,
    Role::WnHeadB,
    Role::LstmW,
    Role::LstmB,
    Role::LstmH0,
    Role::LstmC0,
    Role::GruW,
    Role::GruU,
    Role::GruBIn,
    Role::GruBRec,
    Role::DenseW,
    Role::DenseB,
    Role::LinW,
    Role::LinB,
];

impl Role {
    // TRLC-LINKS: REQ-SND-305
    pub fn from_code(c: u32) -> Result<Self> {
        ROLES
            .iter()
            .find(|&&r| r as u32 == c)
            .copied()
            .ok_or(Error::Invalid("tensor role"))
    }
    /// Biases and initial states are never quantised.
    // TRLC-LINKS: REQ-SND-305
    pub fn is_matrix(self) -> bool {
        use Role::*;
        matches!(
            self,
            WnRechannel
                | WnConvW
                | WnMixin
                | Wn1x1W
                | WnHeadW
                | LstmW
                | GruW
                | GruU
                | DenseW
                | LinW
        )
    }
}

/// Identity and shape of a tensor: role, array index `a`, layer index `l`, `[rows][cols][taps]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub role: Role,
    pub a: u32,
    pub l: u32,
    pub rows: u32,
    pub cols: u32,
    pub taps: u32,
}

impl Shape {
    // TRLC-LINKS: REQ-SND-305
    pub fn elems(&self) -> usize {
        (self.rows as usize) * (self.cols as usize) * (self.taps as usize)
    }
}

/// A shape from its role, `(array, layer)` position and `[rows, cols, taps]`.
// TRLC-LINKS: REQ-SND-305
fn sh(role: Role, (a, l): (u32, u32), [rows, cols, taps]: [u32; 3]) -> Shape {
    Shape {
        role,
        a,
        l,
        rows,
        cols,
        taps,
    }
}

/// A dimension is non-zero and at most [`MAX_DIM`].
// TRLC-LINKS: REQ-SND-305
fn dim(v: u32, what: &'static str) -> Result<()> {
    if v == 0 || v > MAX_DIM {
        Err(Error::Invalid(what))
    } else {
        Ok(())
    }
}

/// Per-array rules of a WaveNet layer array (sizes, layer count, mono condition input).
// TRLC-LINKS: REQ-SND-305
fn validate_layer_array(a: &LayerArray) -> Result<()> {
    dim(a.input_size, "input size")?;
    dim(a.condition_size, "condition size")?;
    dim(a.head_size, "head size")?;
    dim(a.channels, "channels")?;
    dim(a.kernel_size, "kernel size")?;
    if a.dilations.is_empty() || a.dilations.len() as u32 > MAX_LAYERS {
        return Err(Error::Invalid("layer count"));
    }
    for &d in &a.dilations {
        dim(d, "dilation")?;
    }
    if a.condition_size != 1 {
        return Err(Error::Invalid("condition size (mono input)"));
    }
    Ok(())
}

/// How array `i` connects to the one before it (the first takes the mono input).
// TRLC-LINKS: REQ-SND-305
fn validate_link(w: &WaveNet, i: usize) -> Result<()> {
    let a = &w.arrays[i];
    let Some(p) = i.checked_sub(1).map(|j| &w.arrays[j]) else {
        if a.input_size != 1 {
            return Err(Error::Invalid("first array input size"));
        }
        return Ok(());
    };
    // Layer outputs feed the next array's input, head outputs its head input.
    if a.input_size != p.channels || a.channels != p.head_size {
        return Err(Error::Invalid("layer array connectivity"));
    }
    Ok(())
}

// TRLC-LINKS: REQ-SND-305
fn validate_wavenet(w: &WaveNet) -> Result<()> {
    if w.arrays.is_empty() || w.arrays.len() > 16 {
        return Err(Error::Invalid("wavenet array count"));
    }
    if !w.head_scale.is_finite() {
        return Err(Error::Invalid("head scale"));
    }
    for (i, a) in w.arrays.iter().enumerate() {
        validate_layer_array(a)?;
        validate_link(w, i)?;
    }
    if w.arrays.last().map(|a| a.head_size) != Some(1) {
        return Err(Error::Invalid("last head size (mono output)"));
    }
    Ok(())
}

// TRLC-LINKS: REQ-SND-305
fn validate_lstm(l: &Lstm) -> Result<()> {
    dim(l.input_size, "input size")?;
    dim(l.hidden_size, "hidden size")?;
    if l.num_layers == 0 || l.num_layers > 16 {
        return Err(Error::Invalid("layer count"));
    }
    if l.output_size != 1 {
        return Err(Error::Invalid("output size (mono)"));
    }
    Ok(())
}

// TRLC-LINKS: REQ-SND-305
fn validate_gru(g: &Gru) -> Result<()> {
    dim(g.input_size, "input size")?;
    dim(g.hidden_size, "hidden size")?;
    if g.output_size != 1 {
        return Err(Error::Invalid("output size (mono)"));
    }
    Ok(())
}

/// A tensor is non-empty and within the element and dimension limits.
// TRLC-LINKS: REQ-SND-305
fn shape_size_ok(s: &Shape) -> bool {
    let e = s.rows as u64 * s.cols as u64 * s.taps as u64;
    let elems_ok = e != 0 && e <= MAX_ELEMS;
    let dims_ok = s.rows <= MAX_DIM && s.cols <= MAX_DIM * 2;
    elems_ok && dims_ok
}

// TRLC-LINKS: REQ-SND-305
fn wavenet_tensors(w: &WaveNet, v: &mut Vec<Shape>) {
    use Role::*;
    for (ai, a) in w.arrays.iter().enumerate() {
        let ai = ai as u32;
        let c = a.channels;
        let g = if a.gated { 2 * c } else { c };
        v.push(sh(WnRechannel, (ai, 0), [c, a.input_size, 1]));
        for li in 0..a.dilations.len() as u32 {
            v.push(sh(WnConvW, (ai, li), [g, c, a.kernel_size]));
            v.push(sh(WnConvB, (ai, li), [g, 1, 1]));
            v.push(sh(WnMixin, (ai, li), [g, a.condition_size, 1]));
            v.push(sh(Wn1x1W, (ai, li), [c, c, 1]));
            v.push(sh(Wn1x1B, (ai, li), [c, 1, 1]));
        }
        v.push(sh(WnHeadW, (ai, 0), [a.head_size, c, 1]));
        v.extend(
            a.head_bias
                .then(|| sh(WnHeadB, (ai, 0), [a.head_size, 1, 1])),
        );
    }
}

// TRLC-LINKS: REQ-SND-305
fn lstm_tensors(l: &Lstm, v: &mut Vec<Shape>) {
    use Role::*;
    let h = l.hidden_size;
    for li in 0..l.num_layers {
        let inp = if li == 0 { l.input_size } else { h };
        v.push(sh(LstmW, (0, li), [4 * h, inp + h, 1]));
        v.push(sh(LstmB, (0, li), [4 * h, 1, 1]));
        v.push(sh(LstmH0, (0, li), [h, 1, 1]));
        v.push(sh(LstmC0, (0, li), [h, 1, 1]));
    }
    v.push(sh(DenseW, (0, 0), [l.output_size, h, 1]));
    v.push(sh(DenseB, (0, 0), [l.output_size, 1, 1]));
}

// TRLC-LINKS: REQ-SND-305
fn gru_tensors(g: &Gru, v: &mut Vec<Shape>) {
    use Role::*;
    let h = g.hidden_size;
    v.push(sh(GruW, (0, 0), [3 * h, g.input_size, 1]));
    v.push(sh(GruU, (0, 0), [3 * h, h, 1]));
    v.push(sh(GruBIn, (0, 0), [3 * h, 1, 1]));
    v.push(sh(GruBRec, (0, 0), [3 * h, 1, 1]));
    v.push(sh(DenseW, (0, 0), [g.output_size, h, 1]));
    v.push(sh(DenseB, (0, 0), [g.output_size, 1, 1]));
}

// TRLC-LINKS: REQ-SND-305
fn linear_tensors(l: &Linear, v: &mut Vec<Shape>) {
    v.push(sh(Role::LinW, (0, 0), [1, 1, l.receptive_field]));
    v.extend(l.bias.then(|| sh(Role::LinB, (0, 0), [1, 1, 1])));
}

// TRLC-LINKS: REQ-SND-305
fn encode_layer_array(a: &LayerArray, w: &mut Writer) {
    w.u32(a.input_size);
    w.u32(a.condition_size);
    w.u32(a.head_size);
    w.u32(a.channels);
    w.u32(a.kernel_size);
    w.u32(a.activation as u32);
    w.bool(a.gated);
    w.bool(a.head_bias);
    w.u32(a.dilations.len() as u32);
    a.dilations.iter().for_each(|&d| w.u32(d));
}

// TRLC-LINKS: REQ-SND-305
fn encode_wavenet(n: &WaveNet, w: &mut Writer) {
    w.u32(n.arrays.len() as u32);
    w.f32(n.head_scale);
    n.arrays.iter().for_each(|a| encode_layer_array(a, w));
}

// TRLC-LINKS: REQ-SND-305
fn decode_layer_array(r: &mut Reader<'_>) -> Result<LayerArray> {
    let input_size = r.u32()?;
    let condition_size = r.u32()?;
    let head_size = r.u32()?;
    let channels = r.u32()?;
    let kernel_size = r.u32()?;
    let activation = Activation::from_code(r.u32()?)?;
    let gated = r.bool()?;
    let head_bias = r.bool()?;
    let nl = r.count(MAX_LAYERS, "layer count")?;
    let mut dilations = Vec::with_capacity(nl);
    for _ in 0..nl {
        dilations.push(r.u32()?);
    }
    Ok(LayerArray {
        input_size,
        condition_size,
        head_size,
        channels,
        kernel_size,
        dilations,
        activation,
        gated,
        head_bias,
    })
}

// TRLC-LINKS: REQ-SND-305
fn decode_wavenet(r: &mut Reader<'_>) -> Result<WaveNet> {
    let n = r.count(16, "wavenet array count")?;
    let head_scale = r.f32()?;
    let mut arrays = Vec::with_capacity(n);
    for _ in 0..n {
        arrays.push(decode_layer_array(r)?);
    }
    Ok(WaveNet { arrays, head_scale })
}

impl Arch {
    // TRLC-LINKS: REQ-SND-305
    pub fn code(&self) -> u32 {
        match self {
            Arch::WaveNet(_) => 1,
            Arch::Lstm(_) => 2,
            Arch::Gru(_) => 3,
            Arch::Linear(_) => 4,
        }
    }

    // TRLC-LINKS: REQ-SND-305
    pub fn name(&self) -> &'static str {
        match self {
            Arch::WaveNet(_) => "wavenet",
            Arch::Lstm(_) => "lstm",
            Arch::Gru(_) => "gru",
            Arch::Linear(_) => "linear",
        }
    }

    /// Structural rules (connectivity between arrays, mono in/out, size limits).
    // TRLC-LINKS: REQ-SND-305
    pub fn validate(&self) -> Result<()> {
        match self {
            Arch::WaveNet(w) => validate_wavenet(w)?,
            Arch::Lstm(l) => validate_lstm(l)?,
            Arch::Gru(g) => validate_gru(g)?,
            Arch::Linear(l) => dim(l.receptive_field, "receptive field")?,
        }
        if !self.expected_tensors().iter().all(shape_size_ok) {
            return Err(Error::Invalid("tensor size"));
        }
        Ok(())
    }

    /// The tensors this architecture needs, in storage order.
    // TRLC-LINKS: REQ-SND-305
    pub fn expected_tensors(&self) -> Vec<Shape> {
        let mut v = Vec::new();
        match self {
            Arch::WaveNet(w) => wavenet_tensors(w, &mut v),
            Arch::Lstm(l) => lstm_tensors(l, &mut v),
            Arch::Gru(g) => gru_tensors(g, &mut v),
            Arch::Linear(l) => linear_tensors(l, &mut v),
        }
        v
    }

    /// Samples of input history the model needs (0 for recurrent models).
    // TRLC-LINKS: REQ-SND-305
    pub fn receptive_field(&self) -> u32 {
        match self {
            Arch::WaveNet(w) => w
                .arrays
                .iter()
                .map(|a| {
                    a.dilations
                        .iter()
                        .map(|d| d * (a.kernel_size - 1))
                        .sum::<u32>()
                })
                .sum(),
            Arch::Linear(l) => l.receptive_field - 1,
            _ => 0,
        }
    }

    /// Number of control inputs besides the audio input (conditioned RNNs).
    // TRLC-LINKS: REQ-SND-305
    pub fn control_inputs(&self) -> u32 {
        match self {
            Arch::Lstm(l) => l.input_size - 1,
            Arch::Gru(g) => g.input_size - 1,
            _ => 0,
        }
    }

    // TRLC-LINKS: REQ-SND-305
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        match self {
            Arch::WaveNet(n) => encode_wavenet(n, &mut w),
            Arch::Lstm(l) => {
                w.u32(l.input_size);
                w.u32(l.hidden_size);
                w.u32(l.num_layers);
                w.u32(l.output_size);
            }
            Arch::Gru(g) => {
                w.u32(g.input_size);
                w.u32(g.hidden_size);
                w.u32(g.output_size);
            }
            Arch::Linear(l) => {
                w.u32(l.receptive_field);
                w.bool(l.bias);
            }
        }
        w.into_inner()
    }

    // TRLC-LINKS: REQ-SND-305
    pub fn decode(code: u32, data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        let a = match code {
            1 => Arch::WaveNet(decode_wavenet(&mut r)?),
            2 => Arch::Lstm(Lstm {
                input_size: r.u32()?,
                hidden_size: r.u32()?,
                num_layers: r.u32()?,
                output_size: r.u32()?,
            }),
            3 => Arch::Gru(Gru {
                input_size: r.u32()?,
                hidden_size: r.u32()?,
                output_size: r.u32()?,
            }),
            4 => Arch::Linear(Linear {
                receptive_field: r.u32()?,
                bias: r.bool()?,
            }),
            _ => return Err(Error::Invalid("architecture")),
        };
        a.validate()?;
        Ok(a)
    }
}

/// Element type of a tensor (stable codes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum DType {
    /// IEEE 754 binary32.
    F32 = 0,
    /// `f32 scale[rows]`, then `i16 q[rows][cols][taps]`; value = q · scale[row] / 32767.
    Q15Row = 1,
    /// `f32 scale[rows]`, then `i8 q[rows][cols][taps]`; value = q · scale[row] / 127.
    Q7Row = 2,
}

/// Tensor data, owned.
#[derive(Debug, Clone, PartialEq)]
pub enum TensorData {
    F32(Vec<f32>),
    Q15Row { scales: Vec<f32>, q: Vec<i16> },
    Q7Row { scales: Vec<f32>, q: Vec<i8> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tensor {
    pub shape: Shape,
    pub data: TensorData,
}

impl Tensor {
    // TRLC-LINKS: REQ-SND-305
    pub fn dtype(&self) -> DType {
        match self.data {
            TensorData::F32(_) => DType::F32,
            TensorData::Q15Row { .. } => DType::Q15Row,
            TensorData::Q7Row { .. } => DType::Q7Row,
        }
    }

    /// Values as f32 (dequantised if needed).
    // TRLC-LINKS: REQ-SND-305
    pub fn to_f32(&self) -> Vec<f32> {
        let s = &self.shape;
        let per_row = (s.cols as usize) * (s.taps as usize);
        let row_of = |i: usize| i / per_row;
        match &self.data {
            TensorData::F32(v) => v.clone(),
            TensorData::Q15Row { scales, q } => q
                .iter()
                .enumerate()
                .map(|(i, &x)| x as f32 * scales[row_of(i)] / 32767.0)
                .collect(),
            TensorData::Q7Row { scales, q } => q
                .iter()
                .enumerate()
                .map(|(i, &x)| x as f32 * scales[row_of(i)] / 127.0)
                .collect(),
        }
    }

    /// Quantise an f32 matrix per output row (symmetric, scale = row max |w|).
    // TRLC-LINKS: REQ-SND-305
    pub fn quantize(&self, dtype: DType) -> Tensor {
        let v = self.to_f32();
        if dtype == DType::F32 || !self.shape.role.is_matrix() {
            return Tensor {
                shape: self.shape,
                data: TensorData::F32(v),
            };
        }
        let rows = self.shape.rows as usize;
        let per_row = (self.shape.cols as usize) * (self.shape.taps as usize);
        let mut scales = vec![0f32; rows];
        for (i, &x) in v.iter().enumerate() {
            let r = i / per_row;
            scales[r] = scales[r].max(x.abs());
        }
        let full = if dtype == DType::Q15Row {
            32767.0
        } else {
            127.0
        };
        let qf = |i: usize, x: f32| {
            let s = scales[i / per_row];
            if s == 0.0 {
                0.0
            } else {
                libm_round(x / s * full)
            }
        };
        let data = if dtype == DType::Q15Row {
            TensorData::Q15Row {
                q: v.iter()
                    .enumerate()
                    .map(|(i, &x)| qf(i, x) as i16)
                    .collect(),
                scales,
            }
        } else {
            TensorData::Q7Row {
                q: v.iter().enumerate().map(|(i, &x)| qf(i, x) as i8).collect(),
                scales,
            }
        };
        Tensor {
            shape: self.shape,
            data,
        }
    }

    // TRLC-LINKS: REQ-SND-305
    fn encode_data(&self, w: &mut Writer) {
        match &self.data {
            TensorData::F32(v) => v.iter().for_each(|&x| w.f32(x)),
            TensorData::Q15Row { scales, q } => {
                scales.iter().for_each(|&x| w.f32(x));
                q.iter().for_each(|&x| w.u16(x as u16));
            }
            TensorData::Q7Row { scales, q } => {
                scales.iter().for_each(|&x| w.f32(x));
                q.iter().for_each(|&x| w.bytes(&[x as u8]));
            }
        }
    }

    // TRLC-LINKS: REQ-SND-305
    fn data_len(shape: &Shape, dtype: DType) -> usize {
        let n = shape.elems();
        let r = shape.rows as usize;
        match dtype {
            DType::F32 => 4 * n,
            DType::Q15Row => 4 * r + 2 * n,
            DType::Q7Row => 4 * r + n,
        }
    }
}

/// Round half away from zero without `std` (`f32::round` needs std).
// TRLC-LINKS: REQ-SND-305
fn libm_round(x: f32) -> f32 {
    let t = x as i64 as f32;
    let f = x - t;
    if f >= 0.5 {
        t + 1.0
    } else if f <= -0.5 {
        t - 1.0
    } else {
        t
    }
}

/// Source of a converted model (header field, informational).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum SourceFormat {
    Native = 0,
    Nam = 1,
    RtNeural = 2,
}

/// Header flag: add the (first) input to the output (AIDA-X `in_skip`).
pub const MODEL_FLAG_INPUT_SKIP: u32 = 1;

/// Chunk `MDHD`. Levels and loudness are NaN when unknown.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelHeader {
    pub sample_rate: f32,
    pub flags: u32,
    /// Gain applied to the input before the model (dB).
    pub input_gain_db: f32,
    /// Gain applied to the output after the model (dB).
    pub output_gain_db: f32,
    /// Analog level of digital full scale at the modelled gear's input (NAM `input_level_dbu`).
    pub input_level_dbu: f32,
    pub output_level_dbu: f32,
    /// Loudness under the NAM standardised input (dB); NAM suggests `-18 - loudness` as gain.
    pub loudness_db: f32,
    /// 0..1 heuristic of how much gain/compression the model has.
    pub gain_heuristic: f32,
    pub source: SourceFormat,
}

impl Default for ModelHeader {
    // TRLC-LINKS: REQ-SND-305
    fn default() -> Self {
        ModelHeader {
            sample_rate: 48000.0,
            flags: 0,
            input_gain_db: 0.0,
            output_gain_db: 0.0,
            input_level_dbu: f32::NAN,
            output_level_dbu: f32::NAN,
            loudness_db: f32::NAN,
            gain_heuristic: f32::NAN,
            source: SourceFormat::Native,
        }
    }
}

/// A complete model.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub header: ModelHeader,
    pub arch: Arch,
    pub tensors: Vec<Tensor>,
    pub meta: Meta,
    pub provenance: Provenance,
}

/// What a model carries besides its architecture and weights.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelInfo {
    pub header: ModelHeader,
    pub meta: Meta,
    pub provenance: Provenance,
}

/// One f32 weight vector checked against its shape.
// TRLC-LINKS: REQ-SND-305
fn f32_tensor(shape: Shape, w: Vec<f32>) -> Result<Tensor> {
    if w.len() != shape.elems() {
        return Err(Error::Invalid("tensor element count"));
    }
    if w.iter().any(|x| !x.is_finite()) {
        return Err(Error::Invalid("non-finite weight"));
    }
    Ok(Tensor {
        shape,
        data: TensorData::F32(w),
    })
}

// TRLC-LINKS: REQ-SND-305
fn source_format(code: u32) -> Result<SourceFormat> {
    match code {
        0 => Ok(SourceFormat::Native),
        1 => Ok(SourceFormat::Nam),
        2 => Ok(SourceFormat::RtNeural),
        _ => Err(Error::Invalid("source format")),
    }
}

// TRLC-LINKS: REQ-SND-305
fn dtype_from_code(code: u32) -> Result<DType> {
    match code {
        0 => Ok(DType::F32),
        1 => Ok(DType::Q15Row),
        2 => Ok(DType::Q7Row),
        _ => Err(Error::Invalid("dtype")),
    }
}

/// Chunk `MDHD` as read, with the fields checked against the architecture later.
struct RawHeader {
    arch_code: u32,
    header: ModelHeader,
    receptive_field: u32,
    params: u32,
    controls: u32,
}

/// The sample rate, then the audio channel counts (mono in, mono out).
// TRLC-LINKS: REQ-SND-305
fn read_rate_and_channels(r: &mut Reader<'_>) -> Result<f32> {
    let sample_rate = r.f32()?;
    if !(sample_rate.is_finite() && sample_rate > 0.0) {
        return Err(Error::Invalid("sample rate"));
    }
    let (inc, outc) = (r.u32()?, r.u32()?);
    if inc != 1 || outc != 1 {
        return Err(Error::Invalid("audio channels"));
    }
    Ok(sample_rate)
}

// TRLC-LINKS: REQ-SND-305
fn read_header(bytes: &[u8]) -> Result<RawHeader> {
    let mut r = Reader::new(bytes);
    let arch_code = r.u32()?;
    if r.u32()? != LAYOUT {
        return Err(Error::Invalid("weights layout version"));
    }
    let sample_rate = read_rate_and_channels(&mut r)?;
    let receptive_field = r.u32()?;
    let params = r.u32()?;
    let flags = r.u32()?;
    let input_gain_db = r.f32()?;
    let output_gain_db = r.f32()?;
    let input_level_dbu = r.f32()?;
    let output_level_dbu = r.f32()?;
    let loudness_db = r.f32()?;
    let gain_heuristic = r.f32()?;
    let source = source_format(r.u32()?)?;
    let controls = r.u32()?;
    Ok(RawHeader {
        arch_code,
        header: ModelHeader {
            sample_rate,
            flags,
            input_gain_db,
            output_gain_db,
            input_level_dbu,
            output_level_dbu,
            loudness_db,
            gain_heuristic,
            source,
        },
        receptive_field,
        params,
        controls,
    })
}

/// One tensor table entry: its shape (which must be `exp`), dtype and data range.
// TRLC-LINKS: REQ-SND-305
fn read_table_entry(t: &mut Reader<'_>, exp: Shape) -> Result<(Shape, DType, usize, usize)> {
    let role = Role::from_code(t.u32()?)?;
    let a = t.u32()?;
    let l = t.u32()?;
    let dtype_code = t.u32()?;
    let shape = Shape {
        role,
        a,
        l,
        rows: t.u32()?,
        cols: t.u32()?,
        taps: t.u32()?,
    };
    let off = t.u32()? as usize;
    let size = t.u32()? as usize;
    let _res = t.u32()?;
    if shape != exp {
        return Err(Error::Invalid("tensor table does not match architecture"));
    }
    let dtype = dtype_from_code(dtype_code)?;
    if dtype != DType::F32 && !shape.role.is_matrix() {
        return Err(Error::Invalid("quantised bias"));
    }
    if size != Tensor::data_len(&shape, dtype) || !off.is_multiple_of(DATA_ALIGN) {
        return Err(Error::Invalid("tensor data size"));
    }
    Ok((shape, dtype, off, size))
}

// TRLC-LINKS: REQ-SND-305
fn all_finite(v: &[f32]) -> bool {
    v.iter().all(|x| x.is_finite())
}

/// Per-row scales, then the quantised values of a `Q15Row` or `Q7Row` tensor.
// TRLC-LINKS: REQ-SND-305
fn read_quantised(d: &mut Reader<'_>, shape: &Shape, dtype: DType) -> Result<TensorData> {
    let n = shape.elems();
    let scales = d.f32_vec(shape.rows as usize)?;
    if !all_finite(&scales) {
        return Err(Error::Invalid("non-finite scale"));
    }
    if dtype == DType::Q15Row {
        let mut q = Vec::with_capacity(n);
        for _ in 0..n {
            q.push(d.u16()? as i16);
        }
        return Ok(TensorData::Q15Row { scales, q });
    }
    let b = d.bytes(n)?;
    Ok(TensorData::Q7Row {
        scales,
        q: b.iter().map(|&x| x as i8).collect(),
    })
}

// TRLC-LINKS: REQ-SND-305
fn read_tensor_data(d: &mut Reader<'_>, shape: &Shape, dtype: DType) -> Result<TensorData> {
    if dtype != DType::F32 {
        return read_quantised(d, shape, dtype);
    }
    let v = d.f32_vec(shape.elems())?;
    if !all_finite(&v) {
        return Err(Error::Invalid("non-finite weight"));
    }
    Ok(TensorData::F32(v))
}

/// The tensor table and the data chunk, checked entry by entry against the architecture.
// TRLC-LINKS: REQ-SND-305
fn read_tensors(c: &Container<'_>, arch: &Arch) -> Result<Vec<Tensor>> {
    let data = c.require(&TAG_DATA)?;
    let table = c.require(&TAG_TENSORS)?;
    let mut t = Reader::new(table);
    let expected = arch.expected_tensors();
    let n = t.count(1 << 16, "tensor count")?;
    if n != expected.len() || table.len() != 4 + n * TENSOR_ENTRY_LEN {
        return Err(Error::Invalid("tensor table does not match architecture"));
    }
    let mut tensors = Vec::with_capacity(n);
    for exp in expected {
        let (shape, dtype, off, size) = read_table_entry(&mut t, exp)?;
        let end = off.checked_add(size).ok_or(Error::Truncated)?;
        let mut d = Reader::new(data.get(off..end).ok_or(Error::Truncated)?);
        let td = read_tensor_data(&mut d, &shape, dtype)?;
        tensors.push(Tensor { shape, data: td });
    }
    Ok(tensors)
}

impl Model {
    /// Build from f32 weights in [`Arch::expected_tensors`] order.
    // TRLC-LINKS: REQ-SND-305
    pub fn from_f32(info: ModelInfo, arch: Arch, weights: Vec<Vec<f32>>) -> Result<Self> {
        arch.validate()?;
        let shapes = arch.expected_tensors();
        if shapes.len() != weights.len() {
            return Err(Error::Invalid("tensor count"));
        }
        let tensors = shapes
            .into_iter()
            .zip(weights)
            .map(|(s, w)| f32_tensor(s, w))
            .collect::<Result<Vec<_>>>()?;
        Ok(Model {
            header: info.header,
            arch,
            tensors,
            meta: info.meta,
            provenance: info.provenance,
        })
    }

    // TRLC-LINKS: REQ-SND-305
    pub fn param_count(&self) -> usize {
        self.tensors.iter().map(|t| t.shape.elems()).sum()
    }

    /// Quantise every matrix to `dtype`, only when it has at least `min_elems` elements.
    // TRLC-LINKS: REQ-SND-305, REQ-SND-325
    pub fn quantized(&self, dtype: DType, min_elems: usize) -> Model {
        let mut m = self.clone();
        for t in &mut m.tensors {
            if t.shape.elems() >= min_elems {
                *t = t.quantize(dtype);
            }
        }
        m
    }

    /// Weight bytes as stored (sum of tensor data lengths).
    // TRLC-LINKS: REQ-SND-305
    pub fn weight_bytes(&self) -> usize {
        self.tensors
            .iter()
            .map(|t| Tensor::data_len(&t.shape, t.dtype()))
            .sum()
    }

    /// Chunk `MDHD`.
    // TRLC-LINKS: REQ-SND-305
    fn encode_header(&self) -> Vec<u8> {
        let mut h = Writer::new();
        h.u32(self.arch.code());
        h.u32(LAYOUT);
        h.f32(self.header.sample_rate);
        h.u32(1); // audio input channels
        h.u32(1); // audio output channels
        h.u32(self.arch.receptive_field());
        h.u32(self.param_count() as u32);
        h.u32(self.header.flags);
        h.f32(self.header.input_gain_db);
        h.f32(self.header.output_gain_db);
        h.f32(self.header.input_level_dbu);
        h.f32(self.header.output_level_dbu);
        h.f32(self.header.loudness_db);
        h.f32(self.header.gain_heuristic);
        h.u32(self.header.source as u32);
        h.u32(self.arch.control_inputs());
        debug_assert_eq!(h.len(), HEADER_LEN);
        h.into_inner()
    }

    /// Chunks `TENS` and `DATA`.
    // TRLC-LINKS: REQ-SND-305
    fn encode_tensors(&self) -> (Vec<u8>, Vec<u8>) {
        let mut data = Writer::new();
        let mut table = Writer::new();
        table.u32(self.tensors.len() as u32);
        for t in &self.tensors {
            data.align(DATA_ALIGN);
            let off = data.len();
            t.encode_data(&mut data);
            let s = &t.shape;
            table.u32(s.role as u32);
            table.u32(s.a);
            table.u32(s.l);
            table.u32(t.dtype() as u32);
            table.u32(s.rows);
            table.u32(s.cols);
            table.u32(s.taps);
            table.u32(off as u32);
            table.u32((data.len() - off) as u32);
            table.u32(0);
        }
        data.align(DATA_ALIGN);
        (table.into_inner(), data.into_inner())
    }

    // TRLC-LINKS: REQ-SND-305
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        self.arch.validate()?;
        if self.provenance.check().is_err() {
            return Err(Error::Invalid("licence"));
        }
        let h = self.encode_header();
        let (table, data) = self.encode_tensors();
        Ok(ContainerBuilder::new(Kind::Model)
            .flags(self.provenance.container_flags())
            .chunk(TAG_HEADER, h)
            .chunk(TAG_ARCH, self.arch.encode())
            .chunk(TAG_TENSORS, table)
            .chunk(TAG_DATA, data)
            .chunk(meta::TAG, self.meta.encode())
            .chunk(licence::TAG, self.provenance.encode())
            .build())
    }

    // TRLC-LINKS: REQ-SND-305
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let c = Container::parse_kind(bytes, Kind::Model)?;
        Self::from_container(&c)
    }

    // TRLC-LINKS: REQ-SND-305, REQ-SND-972
    pub fn from_container(c: &Container<'_>) -> Result<Self> {
        c.check_once(&[])?;
        let raw = read_header(c.require(&TAG_HEADER)?)?;
        let arch = Arch::decode(raw.arch_code, c.require(&TAG_ARCH)?)?;
        if raw.receptive_field != arch.receptive_field() || raw.controls != arch.control_inputs() {
            return Err(Error::Invalid("header disagrees with architecture"));
        }
        let tensors = read_tensors(c, &arch)?;
        let meta = match c.chunk(&meta::TAG) {
            Some(d) => Meta::decode(d)?,
            None => Meta::default(),
        };
        let m = Model {
            header: raw.header,
            arch,
            tensors,
            meta,
            provenance: Provenance::decode(c.require(&licence::TAG)?)?,
        };
        if m.param_count() != raw.params as usize {
            return Err(Error::Invalid("parameter count"));
        }
        m.provenance.check_container_flags(c.flags)?;
        Ok(m)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::container::FLAG_NOT_FOR_REDISTRIBUTION;
    use alloc::string::ToString;

    /// Deterministic pseudo-random weights (xorshift), so tests need no content.
    pub fn prng_weights(shapes: &[Shape], seed: u32) -> Vec<Vec<f32>> {
        let mut s = seed | 1;
        shapes
            .iter()
            .map(|sh| {
                (0..sh.elems())
                    .map(|_| {
                        s ^= s << 13;
                        s ^= s >> 17;
                        s ^= s << 5;
                        (s as f32 / u32::MAX as f32) * 2.0 - 1.0
                    })
                    .collect()
            })
            .collect()
    }

    pub fn test_provenance() -> Provenance {
        Provenance {
            spdx: "CC0-1.0".into(),
            author: "soundpack tests".into(),
            redistributable: true,
            ..Default::default()
        }
    }

    pub fn small_wavenet() -> Arch {
        let a0 = LayerArray {
            input_size: 1,
            condition_size: 1,
            head_size: 2,
            channels: 4,
            kernel_size: 3,
            dilations: vec![1, 2, 4],
            activation: Activation::Tanh,
            gated: false,
            head_bias: false,
        };
        let a1 = LayerArray {
            input_size: 4,
            condition_size: 1,
            head_size: 1,
            channels: 2,
            kernel_size: 3,
            dilations: vec![8, 16],
            activation: Activation::Tanh,
            gated: true,
            head_bias: true,
        };
        Arch::WaveNet(WaveNet {
            arrays: vec![a0, a1],
            head_scale: 0.02,
        })
    }

    fn info(header: ModelHeader, meta: Meta) -> ModelInfo {
        ModelInfo {
            header,
            meta,
            provenance: test_provenance(),
        }
    }

    fn build(arch: Arch) -> Model {
        let w = prng_weights(&arch.expected_tensors(), 7);
        let mut meta = Meta::new();
        meta.set("name", "test");
        let header = ModelHeader {
            loudness_db: -12.5,
            ..Default::default()
        };
        Model::from_f32(info(header, meta), arch, w).unwrap()
    }

    /// A decoded model equals the one encoded (NaN header fields compared by bits).
    fn check_same_model(d: &Model, m: &Model) {
        assert_eq!(
            d.header.input_level_dbu.to_bits(),
            m.header.input_level_dbu.to_bits()
        );
        assert_eq!(d.arch, m.arch);
        assert_eq!(d.tensors, m.tensors);
        assert_eq!(d.provenance, m.provenance);
    }

    // TRLC-LINKS: REQ-SND-305
    #[test]
    fn round_trip_all_architectures() {
        for arch in [
            small_wavenet(),
            Arch::Lstm(Lstm {
                input_size: 1,
                hidden_size: 8,
                num_layers: 2,
                output_size: 1,
            }),
            Arch::Gru(Gru {
                input_size: 3,
                hidden_size: 6,
                output_size: 1,
            }),
            Arch::Linear(Linear {
                receptive_field: 32,
                bias: true,
            }),
        ] {
            let m = build(arch);
            let b = m.to_bytes().unwrap();
            let d = Model::from_bytes(&b).unwrap();
            check_same_model(&d, &m);
            assert_eq!(d.meta.get("name"), Some("test"));
        }
    }

    // TRLC-LINKS: REQ-SND-305
    #[test]
    fn receptive_field_and_counts() {
        let a = small_wavenet();
        // (1+2+4)*2 + (8+16)*2
        assert_eq!(a.receptive_field(), 62);
        let shapes = a.expected_tensors();
        // array 0: rechannel 4, per layer 4*4*3+4+4+16+4 = 76 (x3), head 8
        // array 1: rechannel 8, per layer 4*2*3+4+4+4+2 = 38 (x2), head 2 + bias 1
        let n: usize = shapes.iter().map(|s| s.elems()).sum();
        assert_eq!(n, 4 + 3 * 76 + 8 + 8 + 2 * 38 + 2 + 1);
    }

    // TRLC-LINKS: REQ-SND-305
    #[test]
    fn connectivity_rules() {
        let Arch::WaveNet(mut w) = small_wavenet() else {
            unreachable!()
        };
        w.arrays[1].input_size = 3;
        assert!(Arch::WaveNet(w.clone()).validate().is_err());
        w.arrays[1].input_size = 4;
        w.arrays[1].head_size = 2;
        assert!(Arch::WaveNet(w).validate().is_err());
    }

    // TRLC-LINKS: REQ-SND-305, REQ-SND-325
    #[test]
    fn quantisation_error_is_bounded() {
        let m = build(small_wavenet());
        for (dt, full) in [(DType::Q15Row, 32767.0f32), (DType::Q7Row, 127.0)] {
            let q = m.quantized(dt, 16);
            let b = q.to_bytes().unwrap();
            assert!(b.len() < m.to_bytes().unwrap().len());
            let d = Model::from_bytes(&b).unwrap();
            for (t0, t1) in m.tensors.iter().zip(&d.tensors) {
                check_quantisation_error(t0, t1, full);
            }
        }
    }

    /// Every dequantised value is within half a step of the original; biases stay f32.
    fn check_quantisation_error(t0: &Tensor, t1: &Tensor, full: f32) {
        let a = t0.to_f32();
        let bq = t1.to_f32();
        let maxabs = a.iter().fold(0f32, |x, y| x.max(y.abs()));
        for (x, y) in a.iter().zip(&bq) {
            assert!((x - y).abs() <= maxabs / full * 0.5 + 1e-6);
        }
        if !t0.shape.role.is_matrix() {
            assert_eq!(t1.dtype(), DType::F32);
        }
    }

    // TRLC-LINKS: REQ-SND-303, REQ-SND-305
    #[test]
    fn rejects_mismatch_and_bad_licence() {
        let mut m = build(small_wavenet());
        m.provenance = Provenance::default();
        assert!(m.to_bytes().is_err());
        let arch = small_wavenet();
        let mut w = prng_weights(&arch.expected_tensors(), 1);
        w.pop();
        assert!(
            Model::from_f32(info(ModelHeader::default(), Meta::new()), arch.clone(), w).is_err()
        );
        let mut w = prng_weights(&arch.expected_tensors(), 1);
        w[0][0] = f32::NAN;
        assert!(Model::from_f32(info(ModelHeader::default(), Meta::new()), arch, w).is_err());
        assert_eq!(Activation::Tanh.name().to_string(), "tanh");
    }

    // TRLC-LINKS: REQ-SND-303
    #[test]
    fn personal_use_sets_container_flag() {
        let mut m = build(small_wavenet());
        m.provenance = Provenance {
            personal_use: true,
            ..Default::default()
        };
        let b = m.to_bytes().unwrap();
        let c = Container::parse(&b).unwrap();
        assert_eq!(c.flags & FLAG_NOT_FOR_REDISTRIBUTION, 1);
        assert!(Model::from_bytes(&b).unwrap().provenance.personal_use);
    }
}
