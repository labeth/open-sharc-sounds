// ENGMODEL-OWNER-UNIT: FU-SND-CONV
//! RTNeural / AIDA-X model JSON → model container.
//!
//! Format: RTNeural's Keras-style JSON (`in_shape`, `layers[]` with `type`, `activation`,
//! `shape`, `weights`), as read by RTNeural's `model_loader.h` (BSD-3-Clause; read for
//! interoperability): weights are `layer.get_weights()` of Keras, i.e.
//! - `lstm`: `[kernel [in][4H], recurrent [H][4H], bias [4H]]`, gate order i, f, c, o;
//! - `gru`: `[kernel [in][3H], recurrent [H][3H], bias [2][3H]]` (input bias, recurrent bias),
//!   gate order z, r, c, reset applied after the recurrent product;
//! - `dense`: `[kernel [in][out], bias [out]]`.
//!
//! AIDA-X (`AidaDSP/AIDA-X`, GPL-3.0) uses one recurrent layer and one dense layer, `in_shape`
//! last element 1..3 (audio plus up to two conditioning inputs), and the optional top-level
//! keys `in_skip` (0/1: add the input to the output), `in_gain` and `out_gain` (dB).
//!
//! The container wants `[rows][cols]` with rows = outputs, so kernels are transposed and the
//! LSTM kernel and recurrent kernel are joined into one `[4H][in+H]` matrix.

use serde_json::{Map, Value};
use soundpack::meta::Meta;
use soundpack::model::{
    Arch, Gru, Lstm, ModelHeader, ModelInfo, SourceFormat, MODEL_FLAG_INPUT_SKIP,
};
use soundpack::{Model, Provenance};

use crate::nam::Imported;

/// One row of a matrix: `cols` numbers.
// TRLC-LINKS: REQ-SND-321
fn row(r: &Value, cols: usize, what: &str) -> Result<Vec<f32>, String> {
    let r = r
        .as_array()
        .ok_or_else(|| format!("{what} row is not an array"))?;
    if r.len() != cols {
        return Err(format!(
            "{what}: row of {} values, expected {cols}",
            r.len()
        ));
    }
    r.iter()
        .map(|x| {
            x.as_f64()
                .map(|x| x as f32)
                .ok_or(format!("{what}: not a number"))
        })
        .collect()
}

/// A `[rows][cols]` matrix of numbers.
// TRLC-LINKS: REQ-SND-321
fn matrix(v: &Value, [rows, cols]: [usize; 2], what: &str) -> Result<Vec<Vec<f32>>, String> {
    let a = v
        .as_array()
        .ok_or_else(|| format!("{what} is not an array"))?;
    if a.len() != rows {
        return Err(format!("{what}: {} rows, expected {rows}", a.len()));
    }
    a.iter().map(|r| row(r, cols, what)).collect()
}

// TRLC-LINKS: REQ-SND-321
fn vector(v: &Value, n: usize, what: &str) -> Result<Vec<f32>, String> {
    Ok(matrix(&Value::Array(vec![v.clone()]), [1, n], what)?.remove(0))
}

// TRLC-LINKS: REQ-SND-321
fn last_dim(v: Option<&Value>, what: &str) -> Result<usize, String> {
    v.and_then(Value::as_array)
        .and_then(|a| a.last())
        .and_then(Value::as_u64)
        .map(|x| x as usize)
        .ok_or_else(|| format!("{what} has no integer last dimension"))
}

/// Transpose `[a][b]` to row-major `[b][a]`.
// TRLC-LINKS: REQ-SND-321
fn transpose(m: &[Vec<f32>]) -> Vec<f32> {
    let (a, b) = (m.len(), m.first().map_or(0, |r| r.len()));
    let mut out = vec![0.0; a * b];
    for (i, row) in m.iter().enumerate() {
        for (j, &x) in row.iter().enumerate() {
            out[j * a + i] = x;
        }
    }
    out
}

/// The recurrent layer: its type, hidden size and Keras weights.
struct Recurrent<'a> {
    ty: &'a str,
    h: usize,
    weights: &'a [Value],
}

// TRLC-LINKS: REQ-SND-321
fn read_recurrent(rnn: &Value) -> Result<Recurrent<'_>, String> {
    let ty = rnn
        .get("type")
        .and_then(Value::as_str)
        .ok_or("layer without type")?;
    let h = last_dim(rnn.get("shape"), "recurrent layer shape")?;
    let weights = rnn
        .get("weights")
        .and_then(Value::as_array)
        .ok_or("recurrent layer without weights")?;
    Ok(Recurrent { ty, h, weights })
}

/// The dense output layer: output count, kernel (transposed to `[out][h]`) and bias.
struct Dense {
    out: usize,
    w: Vec<f32>,
    b: Vec<f32>,
}

// TRLC-LINKS: REQ-SND-321
fn read_dense(dense: &Value, h: usize) -> Result<Dense, String> {
    if dense.get("type").and_then(Value::as_str) != Some("dense") {
        return Err("second layer is not dense".into());
    }
    match dense.get("activation").and_then(Value::as_str) {
        None | Some("") | Some("linear") => {}
        Some(a) => return Err(format!("dense activation {a:?} is not supported")),
    }
    let out = last_dim(dense.get("shape"), "dense shape")?;
    let dw = dense
        .get("weights")
        .and_then(Value::as_array)
        .ok_or("dense layer without weights")?;
    if dw.len() != 2 {
        return Err("dense layer must have kernel and bias".into());
    }
    let w = transpose(&matrix(&dw[0], [h, out], "dense kernel")?);
    let b = vector(&dw[1], out, "dense bias")?;
    Ok(Dense { out, w, b })
}

/// Join the LSTM kernel `[in][4H]` and recurrent kernel `[H][4H]` into `[4H][in + H]`.
// TRLC-LINKS: REQ-SND-321
fn join_lstm(k: &[Vec<f32>], r: &[Vec<f32>], h: usize) -> Vec<f32> {
    let input = k.len();
    let cols = input + h;
    let mut wm = vec![0.0; 4 * h * cols];
    for row in 0..4 * h {
        for c in 0..input {
            wm[row * cols + c] = k[c][row];
        }
        for c in 0..h {
            wm[row * cols + input + c] = r[c][row];
        }
    }
    wm
}

/// LSTM tensors before the dense layer: joined matrix, bias, zero initial `h` and `c`.
// TRLC-LINKS: REQ-SND-321
fn lstm_tensors(rw: &[Value], input: usize, h: usize) -> Result<Vec<Vec<f32>>, String> {
    if rw.len() != 3 {
        return Err("lstm weights must be [kernel, recurrent, bias]".into());
    }
    let k = matrix(&rw[0], [input, 4 * h], "lstm kernel")?;
    let r = matrix(&rw[1], [h, 4 * h], "lstm recurrent kernel")?;
    let b = vector(&rw[2], 4 * h, "lstm bias")?;
    Ok(vec![join_lstm(&k, &r, h), b, vec![0.0; h], vec![0.0; h]])
}

/// GRU tensors before the dense layer: `W`, `U`, input bias, recurrent bias.
// TRLC-LINKS: REQ-SND-321
fn gru_tensors(rw: &[Value], input: usize, h: usize) -> Result<Vec<Vec<f32>>, String> {
    if rw.len() != 3 {
        return Err("gru weights must be [kernel, recurrent, bias]".into());
    }
    let k = matrix(&rw[0], [input, 3 * h], "gru kernel")?;
    let r = matrix(&rw[1], [h, 3 * h], "gru recurrent kernel")?;
    let mut b = matrix(&rw[2], [2, 3 * h], "gru bias (reset_after form, [2][3H])")?;
    let b_rec = b.remove(1);
    let b_in = b.remove(0);
    Ok(vec![transpose(&k), transpose(&r), b_in, b_rec])
}

/// The architecture and its tensors, the dense layer last.
// TRLC-LINKS: REQ-SND-321
fn recurrent(
    rnn: &Recurrent<'_>,
    input: usize,
    dense: Dense,
) -> Result<(Arch, Vec<Vec<f32>>), String> {
    let (arch, mut tensors) = match rnn.ty {
        "lstm" => (
            Arch::Lstm(Lstm {
                input_size: input as u32,
                hidden_size: rnn.h as u32,
                num_layers: 1,
                output_size: dense.out as u32,
            }),
            lstm_tensors(rnn.weights, input, rnn.h)?,
        ),
        "gru" => (
            Arch::Gru(Gru {
                input_size: input as u32,
                hidden_size: rnn.h as u32,
                output_size: dense.out as u32,
            }),
            gru_tensors(rnn.weights, input, rnn.h)?,
        ),
        t => return Err(format!("recurrent layer type {t:?} is not supported")),
    };
    tensors.push(dense.w);
    tensors.push(dense.b);
    Ok((arch, tensors))
}

/// The AIDA-X top-level keys `in_skip`, `in_gain` and `out_gain`.
// TRLC-LINKS: REQ-SND-321
fn aidax_keys(top: &Map<String, Value>, header: &mut ModelHeader) -> Result<(), String> {
    match top.get("in_skip").and_then(Value::as_u64) {
        None | Some(0) => {}
        Some(1) => header.flags |= MODEL_FLAG_INPUT_SKIP,
        Some(v) => return Err(format!("in_skip = {v} is not supported (0 or 1)")),
    }
    if let Some(g) = top.get("in_gain").and_then(Value::as_f64) {
        header.input_gain_db = g as f32;
    }
    if let Some(g) = top.get("out_gain").and_then(Value::as_f64) {
        header.output_gain_db = g as f32;
    }
    Ok(())
}

/// The recurrent layer and the dense layer (AIDA-X form).
// TRLC-LINKS: REQ-SND-321
fn layer_pair(top: &Map<String, Value>) -> Result<(&Value, &Value), String> {
    let layers = top
        .get("layers")
        .and_then(Value::as_array)
        .ok_or("missing layers")?;
    if layers.len() != 2 {
        return Err(format!(
            "{} layers: only one recurrent layer followed by one dense layer is supported (AIDA-X form)",
            layers.len()
        ));
    }
    Ok((&layers[0], &layers[1]))
}

// TRLC-LINKS: REQ-SND-321
// ENGMODEL-LINKS: IF-REF-RTNEURAL-FORMAT, DO-SND-RTNEURAL-MODEL
pub fn import(text: &str, provenance: Provenance, sample_rate: f32) -> Result<Imported, String> {
    let j: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let top: &Map<String, Value> = j.as_object().ok_or("top level is not an object")?;
    let mut warnings = Vec::new();
    let input = last_dim(top.get("in_shape"), "in_shape")?;
    let (rnn, dense) = layer_pair(top)?;
    let rnn = read_recurrent(rnn)?;
    let dense = read_dense(dense, rnn.h)?;
    let (arch, tensors) = recurrent(&rnn, input, dense)?;
    let mut header = ModelHeader {
        sample_rate,
        source: SourceFormat::RtNeural,
        ..Default::default()
    };
    aidax_keys(top, &mut header)?;
    if input > 1 {
        warnings.push(format!(
            "conditioned model: {} control input(s) besides audio; the preset supplies their values",
            input - 1
        ));
    }
    warnings.push(format!(
        "RTNeural JSON carries no sample rate: recorded as {sample_rate} Hz (use --sample-rate to change)"
    ));
    let mut meta = Meta::new();
    meta.set("source_format", "rtneural");
    let info = ModelInfo {
        header,
        meta,
        provenance,
    };
    let model = Model::from_f32(info, arch, tensors).map_err(|e| e.to_string())?;
    Ok(Imported { model, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nam::tests::prov;
    use serde_json::json;

    /// Element (r, c) of a Keras kernel [rows][cols] has value r*1000 + c, so transposes show.
    fn kernel(rows: usize, cols: usize) -> Value {
        json!((0..rows)
            .map(|r| (0..cols).map(|c| (r * 1000 + c) as f64).collect::<Vec<_>>())
            .collect::<Vec<_>>())
    }

    /// Row 7 (gate f, unit 1) of the joined LSTM matrix: x part = kernel[c][7], h part =
    /// recurrent[c][7].
    fn check_row_7(w: &[f32], inp: usize, cols: usize) {
        assert_eq!(w[7 * cols], 7.0);
        assert_eq!(w[7 * cols + 1], 1007.0);
        assert_eq!(w[7 * cols + inp + 2], 2007.0);
    }

    // TRLC-LINKS: REQ-SND-321
    #[test]
    fn lstm_join_and_transpose() {
        let (inp, h) = (2usize, 3usize);
        let j = json!({
            "in_shape": [null, null, inp], "in_skip": 1, "in_gain": -3.0,
            "layers": [
                {"type": "lstm", "activation": "", "shape": [null, null, h],
                 "weights": [kernel(inp, 4 * h), kernel(h, 4 * h), (0..4 * h).map(|i| i as f64).collect::<Vec<_>>()]},
                {"type": "dense", "activation": "", "shape": [null, null, 1],
                 "weights": [kernel(h, 1), [0.5]]}
            ]
        });
        let im = import(&j.to_string(), prov(), 48_000.0).unwrap();
        let m = im.model;
        assert_eq!(m.header.flags & MODEL_FLAG_INPUT_SKIP, 1);
        assert_eq!(m.header.input_gain_db, -3.0);
        assert_eq!(m.arch.control_inputs(), 1);
        check_row_7(&m.tensors[0].to_f32(), inp, inp + h);
        assert_eq!(m.tensors[4].to_f32(), vec![0.0, 1000.0, 2000.0]);
        assert_eq!(m.tensors[5].to_f32(), vec![0.5]);
        let b = m.to_bytes().unwrap();
        assert!(Model::from_bytes(&b).is_ok());
    }

    // TRLC-LINKS: REQ-SND-321
    #[test]
    fn gru_and_errors() {
        let h = 4usize;
        let mk = |bias: Value| {
            json!({
                "in_shape": [null, null, 1],
                "layers": [
                    {"type": "gru", "activation": "", "shape": [null, null, h],
                     "weights": [kernel(1, 3 * h), kernel(h, 3 * h), bias]},
                    {"type": "dense", "activation": "", "shape": [null, null, 1],
                     "weights": [kernel(h, 1), [0.0]]}
                ]
            })
            .to_string()
        };
        let m = import(&mk(kernel(2, 3 * h)), prov(), 48_000.0)
            .unwrap()
            .model;
        assert_eq!(m.tensors[1].to_f32()[h], 1.0); // U[1][0] = recurrent[0][1]
        assert_eq!(m.tensors[3].to_f32()[2], 1002.0);
        // reset_after=False form (1-D bias) is refused.
        assert!(import(&mk(json!(vec![0.0; 3 * h])), prov(), 48_000.0).is_err());
        let bad = json!({"in_shape": [null, null, 1], "layers": []}).to_string();
        assert!(import(&bad, prov(), 48_000.0).is_err());
    }
}
