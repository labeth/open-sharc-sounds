// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! `soundc render`: the sound of a module as a WAV file.

use crate::args::{number, Args};
use crate::{module, write};
use soundc::sim::{self, Action, Take};
use soundconv::wav;
use soundpack::Module;
use std::path::Path;

const RATE: u32 = 48000;
/// EV_NOTE_ON and EV_NOTE_OFF of block.h.
const NOTE_ON: u32 = 1;
const NOTE_OFF: u32 = 2;

// TRLC-LINKS: REQ-SND-631
pub fn render(args: &[String]) -> Result<(), String> {
    let options = [
        "-o",
        "-I",
        "-i",
        "--block",
        "--seconds",
        "--set",
        "--note",
        "--tail",
        "--play",
    ];
    let a = Args::parse(args, &options, &[])?;
    let out = a.get("-o").ok_or("render needs -o OUT.wav")?;
    let m = module(&a.files[0], &a)?;
    let bs = m.block_size() as usize;
    let mut take = input(&m, &a, bs)?;
    take.actions = settings(&m, &a)?;
    take.actions.extend(notes(&a, bs)?);
    take.actions.extend(script(&a)?);
    take.actions.sort_by_key(|(b, _)| *b);
    let y = sim::render(&m, &take)?;
    let format = wav::WavFormat {
        rate: RATE,
        bits: 32,
        float: true,
        extensible: false,
    };
    let wide = |c: &Vec<f32>| c.iter().map(|x| f64::from(*x)).collect();
    let y64: Vec<Vec<f64>> = y.iter().map(wide).collect();
    write(Path::new(out), &wav::write(&format, &y64))?;
    let peak = y.iter().flatten().fold(0.0f32, |a, x| a.max(x.abs()));
    let seconds = (take.blocks * bs) as f32 / RATE as f32;
    println!("{out}: {seconds:.2} s, peak {peak:.3}");
    Ok(())
}

/// The block at a time in seconds.
// TRLC-LINKS: REQ-SND-631
fn block_at(t: f32, block_size: usize) -> usize {
    (t * RATE as f32 / block_size as f32) as usize
}

/// The input and its length: the WAV file of `-i`, or a plucked string.
// TRLC-LINKS: REQ-SND-631
fn input(m: &Module, a: &Args, block_size: usize) -> Result<Take, String> {
    let mut t = Take {
        blocks: block_at(a.number("--seconds", 4.0)?, block_size),
        ..Take::default()
    };
    let channels = m.image.n_in as usize;
    if let Some(f) = a.get("-i") {
        t.input = read_wav(f)?;
        if a.get("--seconds").is_none() {
            let samples = t.input.first().map_or(0, Vec::len);
            t.blocks =
                samples.div_ceil(block_size) + block_at(a.number("--tail", 0.0)?, block_size);
        }
    } else if channels > 0 {
        t.input = vec![soundc::measure::test_signal_n(t.blocks, block_size).concat()];
    }
    if let [mono] = &t.input[..] {
        t.input = vec![mono.clone(); channels];
    }
    Ok(t)
}

// TRLC-LINKS: REQ-SND-631
fn read_wav(f: &str) -> Result<Vec<Vec<f32>>, String> {
    let b = std::fs::read(f).map_err(|e| format!("{f}: {e}"))?;
    let w = wav::parse(&b).map_err(|e| format!("{f}: {}", e.0))?;
    if w.sample_rate != RATE {
        return Err(format!("{f}: {} Hz, need {RATE}", w.sample_rate));
    }
    let narrow = |c: &Vec<f64>| c.iter().map(|x| *x as f32).collect();
    Ok(w.channels.iter().map(narrow).collect())
}

/// `--set LABEL=VALUE`, before the first block.
// TRLC-LINKS: REQ-SND-631
fn settings(m: &Module, a: &Args) -> Result<Vec<(usize, Action)>, String> {
    let labels = m.labels();
    let one = |s: &str| {
        let (l, v) = s.split_once('=').ok_or("--set LABEL=VALUE")?;
        let k = labels.iter().find(|(n, _)| n.eq_ignore_ascii_case(l));
        let (_, k) = k.ok_or(format!("no control {l}"))?;
        Ok((0, Action::Param(*k, number(v)?)))
    };
    a.all("--set").map(one).collect()
}

/// `--note N[:VELOCITY[:START[:LENGTH]]]`: note on and off.
// TRLC-LINKS: REQ-SND-631
fn notes(a: &Args, block_size: usize) -> Result<Vec<(usize, Action)>, String> {
    let mut v = Vec::new();
    for s in a.all("--note") {
        let x: Vec<f32> = s.split(':').map(number).collect::<Result<_, _>>()?;
        let get = |k: usize, d: f32| x.get(k).copied().unwrap_or(d);
        let (note, start) = (get(0, 60.0) as u32, get(2, 0.0));
        let on = Action::Event(NOTE_ON, vec![note, get(1, 0.8).to_bits()]);
        v.push((block_at(start, block_size), on));
        let end = block_at(start + get(3, 1.0), block_size);
        v.push((end, Action::Event(NOTE_OFF, vec![note])));
    }
    Ok(v)
}

/// The lines of the file of `--play`: `BLOCK set INDEX VALUE`, `BLOCK event KIND WORD...` or `BLOCK reset`. INDEX
/// counts the parameters; KIND and the words, as whole numbers, are those of block.h.
// TRLC-LINKS: REQ-SND-631
fn script(a: &Args) -> Result<Vec<(usize, Action)>, String> {
    let Some(f) = a.get("--play") else {
        return Ok(Vec::new());
    };
    let text = std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?;
    let lines = text.lines().zip(1..);
    lines
        .map(|(l, n)| line(l).ok_or(format!("{f}:{n}: not a line of a script: {l}")))
        .collect()
}

// TRLC-LINKS: REQ-SND-631
fn line(text: &str) -> Option<(usize, Action)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let (block, action) = match words[..] {
        [b, "set", k, v] => (b, Action::Param(k.parse().ok()?, v.parse().ok()?)),
        [b, "event", kind, ref operands @ ..] => {
            let operands: Result<_, _> = operands.iter().map(|w| w.parse()).collect();
            (b, Action::Event(kind.parse().ok()?, operands.ok()?))
        }
        [b, "reset"] => (b, Action::Reset),
        _ => return None,
    };
    Some((block.parse().ok()?, action))
}

#[cfg(test)]
mod tests {
    use super::*;

    // TRLC-LINKS: REQ-SND-631
    #[test]
    fn a_line_of_a_script_is_a_control_an_event_or_a_reset() {
        assert_eq!(line("7 set 2 -0.5"), Some((7, Action::Param(2, -0.5))));
        assert_eq!(line("30 reset"), Some((30, Action::Reset)));
        let note = Action::Event(NOTE_ON, vec![60, 0.5f32.to_bits()]);
        assert_eq!(line("9 event 1 60 1056964608"), Some((9, note)));
        assert_eq!(line("9 event 5"), Some((9, Action::Event(5, vec![]))));
        for wrong in [
            "",
            "7",
            "7 set 2",
            "7 event",
            "7 event 1 x",
            "7 set x 1",
            "-1 reset",
            "7 reset 1",
        ] {
            assert_eq!(line(wrong), None, "{wrong}");
        }
    }
}
