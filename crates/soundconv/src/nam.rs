// ENGMODEL-OWNER-UNIT: FU-SND-CONV
//! `.nam` (Neural Amp Modeler model file) → model container.
//!
//! Format: "`.nam` file specification and change log",
//! <https://neural-amp-modeler.readthedocs.io/en/latest/model-file.html> (top-level keys
//! `version`, `architecture`, `config`, `weights`, `sample_rate`, `metadata`). The flattening of
//! `weights` per architecture follows the reference implementation's `_export_weights()` and
//! NeuralAmpModelerCore's loaders (MIT; read for interoperability, no code copied):
//!
//! - WaveNet: per layer array: rechannel `[ch][in]`; per layer: dilated conv `[out][in][tap]`
//!   and bias `[out]`, input mixin `[out][cond]`, 1×1 `[ch][ch]` and bias; head rechannel
//!   `[head][ch]` (+ bias when `head_bias`); finally `head_scale`. `out = 2·ch` when gated.
//! - LSTM: per layer `W [4H][in+H]`, `b [4H]`, initial `h [H]`, initial `c [H]`; then head
//!   `[1][H]` and head bias.
//! - Linear: `receptive_field` taps (oldest first), then a bias when `bias` is true.
//!
//! Our layout v1 is this order, so conversion is a slicing of `weights` plus validation.
//! Newer WaveNet extensions (grouped convolutions, bottlenecks, FiLM, slimmable layers,
//! per-layer kernel sizes) are refused unless they hold their neutral values.

use serde_json::{Map, Value};
use soundpack::meta::Meta;
use soundpack::model::{
    Activation, Arch, LayerArray, Linear, Lstm, ModelHeader, ModelInfo, SourceFormat, WaveNet,
};
use soundpack::{Model, Provenance};

#[derive(Debug)]
pub struct Imported {
    pub model: Model,
    pub warnings: Vec<String>,
}

// TRLC-LINKS: REQ-SND-320
fn u32_of(o: &Map<String, Value>, k: &str) -> Result<u32, String> {
    o.get(k)
        .and_then(Value::as_u64)
        .filter(|&v| u32::try_from(v).is_ok())
        .map(|v| v as u32)
        .ok_or_else(|| format!("config key {k:?} missing or not a non-negative integer"))
}

// TRLC-LINKS: REQ-SND-320
fn bool_of(o: &Map<String, Value>, k: &str, default: bool) -> Result<bool, String> {
    match o.get(k) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        _ => Err(format!("config key {k:?} is not a boolean")),
    }
}

/// A key of an activation object that holds its neutral value.
// TRLC-LINKS: REQ-SND-320
fn activation_param_neutral(k: &str, val: &Value) -> bool {
    match k {
        "type" | "name" => true,
        "negative_slope" => val.as_f64() == Some(0.01),
        _ => false,
    }
}

/// The name of an activation given as a string or as a `{"type"|"name": ...}` object whose
/// other keys hold their neutral values.
// TRLC-LINKS: REQ-SND-320
fn activation_name(v: &Value) -> Result<String, String> {
    let o = match v {
        Value::String(s) => return Ok(s.clone()),
        Value::Object(o) => o,
        _ => return Err("activation is neither a string nor an object".into()),
    };
    let n = o
        .get("type")
        .or_else(|| o.get("name"))
        .and_then(Value::as_str)
        .ok_or("activation object without a type")?;
    if let Some((k, val)) = o.iter().find(|(k, val)| !activation_param_neutral(k, val)) {
        return Err(format!(
            "activation parameter {k:?} = {val} is not supported"
        ));
    }
    Ok(n.to_string())
}

/// NAM activation names (lower case) and the activation each means.
const NAM_ACTIVATIONS: &[(&str, Activation)] = &[
    ("tanh", Activation::Tanh),
    ("hardtanh", Activation::HardTanh),
    ("fasttanh", Activation::FastTanh),
    ("relu", Activation::ReLU),
    ("leakyrelu", Activation::LeakyReLU),
    ("sigmoid", Activation::Sigmoid),
    ("silu", Activation::SiLU),
    ("swish", Activation::SiLU),
    ("hardswish", Activation::HardSwish),
    ("softsign", Activation::Softsign),
    ("identity", Activation::Identity),
    ("none", Activation::Identity),
    ("linear", Activation::Identity),
];

/// NAM activation names (case-insensitive), as a string or `{"type"|"name": ...}` object.
// TRLC-LINKS: REQ-SND-320
pub fn activation(v: &Value) -> Result<Activation, String> {
    let name = activation_name(v)?;
    let lower = name.to_ascii_lowercase();
    NAM_ACTIVATIONS
        .iter()
        .find(|(n, _)| *n == lower)
        .map(|&(_, a)| a)
        .ok_or_else(|| format!("unknown activation {name:?}"))
}

/// An extension block that is absent, `false` or `{"active": false}`.
// TRLC-LINKS: REQ-SND-320
fn inactive(v: &Value) -> bool {
    v.is_null()
        || v == &Value::Bool(false)
        || v.get("active").and_then(Value::as_bool) == Some(false)
}

/// `layer1x1`: absent, or active with one group.
// TRLC-LINKS: REQ-SND-320
fn layer1x1_neutral(v: &Value) -> bool {
    let active = v.get("active").and_then(Value::as_bool) != Some(false);
    v.is_null() || (active && v.get("groups").and_then(Value::as_u64).unwrap_or(1) == 1)
}

/// A newer WaveNet layer key that holds its neutral (classic) value.
// TRLC-LINKS: REQ-SND-320
fn extension_neutral(k: &str, v: &Value, channels: u32) -> bool {
    match k {
        "groups" | "groups_input" | "groups_input_mixin" => v.as_u64() == Some(1),
        "bottleneck" => v.as_u64() == Some(channels as u64),
        "gating_mode" => matches!(v.as_str(), Some("none" | "gated")),
        "head1x1" | "condition_dsp" | "slimmable" | "secondary_activation" => inactive(v),
        "layer1x1" => layer1x1_neutral(v),
        _ => k.ends_with("_film") && inactive(v),
    }
}

/// Accept a newer WaveNet layer key only with its neutral (classic) value.
// TRLC-LINKS: REQ-SND-320
fn check_extension(k: &str, v: &Value, channels: u32) -> Result<(), String> {
    if extension_neutral(k, v, channels) {
        Ok(())
    } else {
        Err(format!(
            "WaveNet layer key {k:?} = {v} is a newer NAM feature this converter does not support"
        ))
    }
}

const CLASSIC_LAYER_KEYS: &[&str] = &[
    "input_size",
    "condition_size",
    "head_size",
    "channels",
    "kernel_size",
    "dilations",
    "activation",
    "gated",
    "head_bias",
];

/// `gated`, after checking every newer key of the layer array (`gating_mode` overrides it).
// TRLC-LINKS: REQ-SND-320
fn gated_with_extensions(o: &Map<String, Value>, channels: u32) -> Result<bool, String> {
    let mut gated = bool_of(o, "gated", false)?;
    for (k, v) in o
        .iter()
        .filter(|(k, _)| !CLASSIC_LAYER_KEYS.contains(&k.as_str()))
    {
        check_extension(k, v, channels)?;
        if k == "gating_mode" {
            gated = v.as_str() == Some("gated");
        }
    }
    Ok(gated)
}

// TRLC-LINKS: REQ-SND-320
fn dilations(o: &Map<String, Value>) -> Result<Vec<u32>, String> {
    Ok(o.get("dilations")
        .and_then(Value::as_array)
        .ok_or("layer array without dilations")?
        .iter()
        .map(|d| {
            d.as_u64()
                .map(|d| d as u32)
                .ok_or("dilation is not an integer")
        })
        .collect::<Result<Vec<u32>, _>>()?)
}

// TRLC-LINKS: REQ-SND-320
fn layer_array(l: &Value) -> Result<LayerArray, String> {
    let o = l.as_object().ok_or("layer array is not an object")?;
    let channels = u32_of(o, "channels")?;
    let gated = gated_with_extensions(o, channels)?;
    let dilations = dilations(o)?;
    Ok(LayerArray {
        input_size: u32_of(o, "input_size")?,
        condition_size: u32_of(o, "condition_size")?,
        head_size: u32_of(o, "head_size")?,
        channels,
        kernel_size: u32_of(o, "kernel_size")?,
        dilations,
        activation: activation(
            o.get("activation")
                .ok_or("layer array without activation")?,
        )?,
        gated,
        head_bias: bool_of(o, "head_bias", false)?,
    })
}

/// A warning when the config's `head_scale` differs from the one stored with the weights.
// TRLC-LINKS: REQ-SND-320
fn head_scale_warning(c: f64, head_scale: f32) -> Option<String> {
    ((c as f32 - head_scale).abs() > 1e-6 * head_scale.abs().max(1.0)).then(|| {
        format!(
            "config head_scale {c} differs from the weights' {head_scale}; using the weights' (as NAM does)"
        )
    })
}

// TRLC-LINKS: REQ-SND-320
fn wavenet(
    cfg: &Map<String, Value>,
    w: &[f32],
    warn: &mut Vec<String>,
) -> Result<(Arch, Vec<Vec<f32>>), String> {
    let layers = cfg
        .get("layers")
        .and_then(Value::as_array)
        .ok_or("WaveNet config without a layers array")?;
    if cfg.get("head").is_some_and(|h| !h.is_null()) {
        return Err("WaveNet with a separate head is not supported".into());
    }
    let arrays = layers
        .iter()
        .map(layer_array)
        .collect::<Result<Vec<_>, _>>()?;
    let cfg_scale = cfg.get("head_scale").and_then(Value::as_f64);
    let arch_tmp = Arch::WaveNet(WaveNet {
        arrays: arrays.clone(),
        head_scale: 1.0,
    });
    arch_tmp.validate().map_err(|e| format!("WaveNet: {e}"))?;
    let shapes = arch_tmp.expected_tensors();
    let need: usize = shapes.iter().map(|s| s.elems()).sum::<usize>() + 1;
    if w.len() != need {
        return Err(format!(
            "weight count {} does not match the WaveNet config ({need} expected)",
            w.len()
        ));
    }
    let head_scale = w[need - 1];
    warn.extend(cfg_scale.and_then(|c| head_scale_warning(c, head_scale)));
    Ok((
        Arch::WaveNet(WaveNet { arrays, head_scale }),
        slice(&shapes, &w[..need - 1]),
    ))
}

// TRLC-LINKS: REQ-SND-320
fn slice(shapes: &[soundpack::model::Shape], w: &[f32]) -> Vec<Vec<f32>> {
    let mut out = Vec::with_capacity(shapes.len());
    let mut p = 0;
    for s in shapes {
        out.push(w[p..p + s.elems()].to_vec());
        p += s.elems();
    }
    out
}

// TRLC-LINKS: REQ-SND-320
fn lstm(cfg: &Map<String, Value>, w: &[f32]) -> Result<(Arch, Vec<Vec<f32>>), String> {
    for k in cfg.keys() {
        if ![
            "input_size",
            "hidden_size",
            "num_layers",
            "in_channels",
            "out_channels",
        ]
        .contains(&k.as_str())
        {
            return Err(format!("LSTM config key {k:?} is not supported"));
        }
    }
    let input_size = u32_of(cfg, "input_size")?;
    let out = if cfg.contains_key("out_channels") {
        u32_of(cfg, "out_channels")?
    } else {
        1
    };
    if cfg.contains_key("in_channels") && u32_of(cfg, "in_channels")? != input_size {
        return Err("LSTM in_channels differs from input_size".into());
    }
    let arch = Arch::Lstm(Lstm {
        input_size,
        hidden_size: u32_of(cfg, "hidden_size")?,
        num_layers: u32_of(cfg, "num_layers")?,
        output_size: out,
    });
    arch.validate().map_err(|e| format!("LSTM: {e}"))?;
    let shapes = arch.expected_tensors();
    let need: usize = shapes.iter().map(|s| s.elems()).sum();
    if w.len() != need {
        return Err(format!(
            "weight count {} does not match the LSTM config ({need} expected)",
            w.len()
        ));
    }
    Ok((arch.clone(), slice(&shapes, w)))
}

/// A channel-count key that is absent or 1.
// TRLC-LINKS: REQ-SND-320
fn mono_channel(cfg: &Map<String, Value>, k: &str) -> Result<bool, String> {
    Ok(!cfg.contains_key(k) || u32_of(cfg, k)? == 1)
}

// TRLC-LINKS: REQ-SND-320
fn linear(cfg: &Map<String, Value>, w: &[f32]) -> Result<(Arch, Vec<Vec<f32>>), String> {
    let arch = Arch::Linear(Linear {
        receptive_field: u32_of(cfg, "receptive_field")?,
        bias: bool_of(cfg, "bias", false)?,
    });
    if !mono_channel(cfg, "in_channels")? || !mono_channel(cfg, "out_channels")? {
        return Err("only mono Linear models are supported".into());
    }
    arch.validate().map_err(|e| format!("Linear: {e}"))?;
    let shapes = arch.expected_tensors();
    let need: usize = shapes.iter().map(|s| s.elems()).sum();
    if w.len() != need {
        return Err(format!(
            "weight count {} does not match the Linear config ({need} expected)",
            w.len()
        ));
    }
    Ok((arch.clone(), slice(&shapes, w)))
}

// TRLC-LINKS: REQ-SND-326
fn date_string(v: &Value) -> Option<String> {
    let o = v.as_object()?;
    let g = |k: &str| o.get(k).and_then(Value::as_u64);
    Some(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        g("year")?,
        g("month")?,
        g("day")?,
        g("hour").unwrap_or(0),
        g("minute").unwrap_or(0),
        g("second").unwrap_or(0)
    ))
}

/// The file version: 0.5.x, or a newer 0.x with a warning.
// TRLC-LINKS: REQ-SND-320
fn check_version<'a>(
    top: &'a Map<String, Value>,
    warnings: &mut Vec<String>,
) -> Result<&'a str, String> {
    let version = top
        .get("version")
        .and_then(Value::as_str)
        .ok_or("missing version")?;
    let parts: Vec<u32> = version.split('.').filter_map(|p| p.parse().ok()).collect();
    match parts.as_slice() {
        [0, 5, _] => {}
        [0, m, _] if *m > 5 => warnings.push(format!(
            "file version {version} is newer than 0.5.x; converted if every key is understood"
        )),
        _ => return Err(format!("unsupported .nam version {version}")),
    }
    Ok(version)
}

// TRLC-LINKS: REQ-SND-320
fn read_weights(top: &Map<String, Value>) -> Result<Vec<f32>, String> {
    Ok(top
        .get("weights")
        .and_then(Value::as_array)
        .ok_or("missing weights")?
        .iter()
        .map(|v| v.as_f64().map(|x| x as f32).ok_or("weight is not a number"))
        .collect::<Result<_, _>>()?)
}

/// The architecture and its weights in storage order, by the file's architecture name.
// TRLC-LINKS: REQ-SND-320
fn convert_arch(
    top: &Map<String, Value>,
    warnings: &mut Vec<String>,
) -> Result<(Arch, Vec<Vec<f32>>), String> {
    let arch_name = top
        .get("architecture")
        .and_then(Value::as_str)
        .ok_or("missing architecture")?;
    let cfg = top
        .get("config")
        .and_then(Value::as_object)
        .ok_or("missing config")?;
    let weights = read_weights(top)?;
    match arch_name {
        "WaveNet" => wavenet(cfg, &weights, warnings),
        "LSTM" => lstm(cfg, &weights),
        "Linear" => linear(cfg, &weights),
        "Sequential" => Err("Sequential models are not supported yet (convert each child)".into()),
        a => Err(format!("architecture {a:?} is not supported")),
    }
}

// TRLC-LINKS: REQ-SND-320
fn sample_rate(top: &Map<String, Value>, warnings: &mut Vec<String>) -> Result<f64, String> {
    let sample_rate = match top.get("sample_rate") {
        None | Some(Value::Null) => {
            warnings.push("no sample_rate in the file: assuming 48 kHz (NAM's default)".into());
            48_000.0
        }
        Some(v) => v.as_f64().ok_or("sample_rate is not a number")?,
    };
    if sample_rate != 48_000.0 {
        warnings.push(format!(
            "model sample rate is {sample_rate} Hz; the unit runs at 48 kHz, so the runtime must resample around it"
        ));
    }
    Ok(sample_rate)
}

/// Metadata keys copied as they are.
const META_KEYS: [&str; 6] = [
    "name",
    "modeled_by",
    "gear_make",
    "gear_model",
    "gear_type",
    "tone_type",
];

/// The `.nam` metadata we keep.
// TRLC-LINKS: REQ-SND-326
fn copy_meta(m: &Map<String, Value>, meta: &mut Meta) {
    for k in META_KEYS {
        if let Some(s) = m.get(k).and_then(Value::as_str) {
            meta.set(k, s);
        }
    }
    if let Some(d) = m.get("date").and_then(date_string) {
        meta.set("date", &d);
    }
    if let Some(h) = m.get("weights_hash").and_then(Value::as_str) {
        meta.set("source_hash", h);
    }
}

// TRLC-LINKS: REQ-SND-326
fn read_meta(md: Option<&Map<String, Value>>, version: &str) -> Meta {
    let mut meta = Meta::new();
    if let Some(m) = md {
        copy_meta(m, &mut meta);
    }
    meta.set("source_format", "nam");
    meta.set("source_version", version);
    meta
}

// TRLC-LINKS: REQ-SND-320
fn header(md: Option<&Map<String, Value>>, sample_rate: f64) -> ModelHeader {
    let num = |k: &str| {
        md.and_then(|m| m.get(k))
            .and_then(Value::as_f64)
            .map(|x| x as f32)
            .unwrap_or(f32::NAN)
    };
    ModelHeader {
        sample_rate: sample_rate as f32,
        input_level_dbu: num("input_level_dbu"),
        output_level_dbu: num("output_level_dbu"),
        loudness_db: num("loudness"),
        gain_heuristic: num("gain"),
        source: SourceFormat::Nam,
        ..Default::default()
    }
}

// TRLC-LINKS: REQ-SND-320
pub fn import(text: &str, provenance: Provenance) -> Result<Imported, String> {
    let j: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let top = j.as_object().ok_or("top level is not an object")?;
    let mut warnings = Vec::new();
    let version = check_version(top, &mut warnings)?;
    let (arch, tensors) = convert_arch(top, &mut warnings)?;
    let sample_rate = sample_rate(top, &mut warnings)?;
    let md = top.get("metadata").and_then(Value::as_object);
    let meta = read_meta(md, version);
    let mut provenance = provenance;
    if provenance.author.is_empty() {
        if let Some(a) = meta.get("modeled_by") {
            provenance.author = a.to_string();
        }
    }
    let info = ModelInfo {
        header: header(md, sample_rate),
        meta,
        provenance,
    };
    let model = Model::from_f32(info, arch, tensors).map_err(|e| e.to_string())?;
    Ok(Imported { model, warnings })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;
    use soundpack::model::Role;

    pub fn prov() -> Provenance {
        Provenance {
            spdx: "CC0-1.0".into(),
            redistributable: true,
            ..Default::default()
        }
    }

    /// A self-made WaveNet .nam with weights 0, 1, 2, … so the slicing can be checked.
    pub fn ramp_wavenet(gated: bool) -> (String, usize) {
        let ch = 3u32;
        let g = if gated { 2 * ch } else { ch };
        let k = 2u32;
        let layers = 2u32;
        let a0 =
            (ch /*rechannel*/ + layers * (g * ch * k + g + g + ch * ch + ch) + 2 * ch) as usize;
        let a1 = (2 /*rechannel 2x3*/ * ch
            + (g2(gated) * 2 * k + g2(gated) + g2(gated) + 4 + 2)
            + 2
            + 1) as usize;
        fn g2(gated: bool) -> u32 {
            if gated {
                4
            } else {
                2
            }
        }
        let n = a0 + a1 + 1;
        let weights: Vec<f64> = (0..n).map(|i| i as f64).collect();
        let j = json!({
            "version": "0.5.4",
            "architecture": "WaveNet",
            "config": {
                "layers": [
                    {"input_size": 1, "condition_size": 1, "head_size": 2, "channels": ch,
                     "kernel_size": k, "dilations": [1, 2], "activation": "Tanh",
                     "gated": gated, "head_bias": false},
                    {"input_size": ch, "condition_size": 1, "head_size": 1, "channels": 2,
                     "kernel_size": k, "dilations": [4], "activation": "Tanh",
                     "gated": gated, "head_bias": true}
                ],
                "head": null,
                "head_scale": (n - 1) as f64
            },
            "weights": weights,
            "sample_rate": 48000,
            "metadata": {"name": "ramp", "modeled_by": "tests", "loudness": -20.5,
                          "date": {"year": 2026, "month": 1, "day": 2, "hour": 3, "minute": 4, "second": 5}}
        });
        (j.to_string(), n)
    }

    /// Every tensor continues the ramp where the one before stopped; returns the next value.
    fn check_ramp_order(m: &Model) -> f32 {
        let mut next = 0.0f32;
        for t in &m.tensors {
            let v = t.to_f32();
            assert_eq!(v[0], next, "{:?}", t.shape);
            for w in v.windows(2) {
                assert_eq!(w[1], w[0] + 1.0);
            }
            next += v.len() as f32;
        }
        next
    }

    /// Head scale, last tensor and metadata of a ramp model with `n` weights.
    fn check_ramp_model(m: &Model, n: usize) {
        let Arch::WaveNet(w) = &m.arch else { panic!() };
        assert_eq!(w.head_scale, (n - 1) as f32);
        assert_eq!(m.tensors.last().unwrap().shape.role, Role::WnHeadB);
        assert_eq!(m.meta.get("date"), Some("2026-01-02T03:04:05"));
        assert_eq!(m.header.loudness_db, -20.5);
    }

    // TRLC-LINKS: REQ-SND-320
    #[test]
    fn wavenet_slices_in_nam_order() {
        for gated in [false, true] {
            let (text, n) = ramp_wavenet(gated);
            let im = import(&text, prov()).unwrap();
            assert!(im.warnings.is_empty(), "{:?}", im.warnings);
            let m = &im.model;
            assert_eq!(check_ramp_order(m) as usize, n - 1);
            check_ramp_model(m, n);
            assert_eq!(m.provenance.author, "tests");
            let b = m.to_bytes().unwrap();
            assert_eq!(&Model::from_bytes(&b).unwrap().tensors, &m.tensors);
        }
    }

    // TRLC-LINKS: REQ-SND-320
    #[test]
    fn wavenet_errors() {
        let (text, _) = ramp_wavenet(false);
        let mut j: Value = serde_json::from_str(&text).unwrap();
        j["weights"].as_array_mut().unwrap().pop();
        assert!(import(&j.to_string(), prov())
            .unwrap_err()
            .contains("weight count"));
        let mut j: Value = serde_json::from_str(&text).unwrap();
        j["config"]["layers"][0]["groups"] = json!(2);
        assert!(import(&j.to_string(), prov())
            .unwrap_err()
            .contains("groups"));
        let mut j: Value = serde_json::from_str(&text).unwrap();
        j["config"]["layers"][0]["groups"] = json!(1);
        j["config"]["layers"][0]["conv_pre_film"] = json!({"active": false});
        assert!(import(&j.to_string(), prov()).is_ok());
        let mut j: Value = serde_json::from_str(&text).unwrap();
        j["version"] = json!("0.4.0");
        assert!(import(&j.to_string(), prov()).is_err());
        let mut j: Value = serde_json::from_str(&text).unwrap();
        j["architecture"] = json!("ConvNet");
        assert!(import(&j.to_string(), prov()).is_err());
        let mut j: Value = serde_json::from_str(&text).unwrap();
        j["config"]["layers"][0]["activation"] = json!("Mish");
        assert!(import(&j.to_string(), prov()).is_err());
        let mut j: Value = serde_json::from_str(&text).unwrap();
        j["sample_rate"] = json!(44100);
        let im = import(&j.to_string(), prov()).unwrap();
        assert_eq!(im.warnings.len(), 1);
        assert_eq!(im.model.header.sample_rate, 44100.0);
    }

    // TRLC-LINKS: REQ-SND-320
    #[test]
    fn lstm_and_linear() {
        let (h, layers) = (4usize, 2usize);
        let per0 = 4 * h * (1 + h) + 4 * h + 2 * h;
        let per1 = 4 * h * (h + h) + 4 * h + 2 * h;
        let n = per0 + per1 * (layers - 1) + h + 1;
        let j = json!({"version": "0.5.2", "architecture": "LSTM",
            "config": {"input_size": 1, "hidden_size": h, "num_layers": layers},
            "weights": (0..n).map(|i| i as f64 * 0.001).collect::<Vec<_>>(), "sample_rate": 48000});
        let m = import(&j.to_string(), prov()).unwrap().model;
        assert_eq!(m.param_count(), n);
        assert_eq!(m.tensors[0].shape.rows, 16);
        assert_eq!(m.tensors[0].shape.cols, 5);
        let j = json!({"version": "0.5.2", "architecture": "Linear",
            "config": {"receptive_field": 8, "bias": true},
            "weights": [1, 2, 3, 4, 5, 6, 7, 8, 9]});
        let im = import(&j.to_string(), prov()).unwrap();
        assert_eq!(im.model.arch.receptive_field(), 7);
        assert_eq!(im.model.tensors[1].to_f32(), vec![9.0]);
        assert_eq!(im.warnings.len(), 1); // no sample_rate
    }
}
