// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! The room on a DSP: what the engine and its tools take, and how much one module may
//! (docs/sound-modules.md §6). Module compiler, host and studio have no figures of their own;
//! `abi/limits.toml` holds them and says where they come from.

use crate::crc32::crc32;
use crate::model::{Arch, WaveNet};
use alloc::format;
use alloc::string::String;

/// The file itself, for tools that check it.
pub const TEXT: &str = include_str!("../abi/limits.toml");

/// Cycles of an audio block, and those of them that a DSP may use.
pub const BLOCK: u32 = value("block");
pub const FULL: u32 = value("full");
/// Cycles of the engine under stress on DSP 1 and DSP 2 with the nodes every graph has, its tools
/// switched off.
pub const ENGINE: [u32; 2] = [value("engine_dsp1"), value("engine_dsp2")];
/// Instructions, and words of internal memory (state and data), for the modules of a DSP.
pub const CODE_WORDS: u32 = value("code_words");
pub const INTERNAL_WORDS: u32 = value("internal_words");
/// Cycles of the engine's own nodes; the first three count only while they are in use.
pub const TUNER: u32 = value("tuner");
pub const LOOPER: u32 = value("looper");
pub const METRONOME: u32 = value("metronome");
pub const STRIP: u32 = value("strip");
pub const GAIN: u32 = value("gain");
pub const GAIN2: u32 = value("gain2");
pub const MONO: u32 = value("mono");
/// Cycles of the engine's work around each sound, beside the sound's own.
pub const SOUND: u32 = value("sound");

/// Most nodes on a DSP that play a neural model, and most that play an impulse response. Neither shows
/// in the cycles: the engine has room for one model, and the FIR accelerator works beside the core.
pub const MODEL_NODES: u32 = value("model_nodes");
pub const IR_NODES: u32 = value("ir_nodes");
/// Cycles that an impulse response adds at most to a node, for each of its controls that take one. The
/// length makes no difference: a module bounds the work of a block itself, and the module compiler
/// refuses one that takes more than this with the longest response it plays. The time that the core
/// waits for the accelerator is in it.
pub const IR_CYCLES: u32 = value("ir") + value("ir_wait");

/// The guard of the outputs: no sample above this percentage of full scale; the time constant with which
/// the limit lets go.
pub const CEILING_PERCENT: u32 = value("ceiling_percent");
pub const RELEASE_MS: u32 = value("release_ms");
/// A mix whose mean square over [`MEAN_MS`] is this far over full scale fades out within [`FADE_MS`].
pub const MEAN_MS: u32 = value("mean_ms");
pub const MIX_FAR_DB: u32 = value("mix_far_db");
pub const FADE_MS: u32 = value("fade_ms");
/// Opened again, the outputs of the unit come back over this time.
pub const OPEN_MS: u32 = value("open_ms");
/// A single sound this far over full scale is bypassed.
pub const SOUND_FAR_DB: u32 = value("sound_far_db");

/// Cycles that a neural model of this shape adds to a node that is measured without one. None: the
/// engine has no kernel for the shape.
// TRLC-LINKS: REQ-SND-068
pub fn model_cycles(arch: &Arch) -> Option<u32> {
    lookup(&shape_key(arch)?)
}

/// Words of internal memory that a neural model of this shape takes from the [`INTERNAL_WORDS`] of a
/// DSP, beside the state and data of its module. None as for [`model_cycles`].
// TRLC-LINKS: REQ-SND-068
pub fn model_words(arch: &Arch) -> Option<u32> {
    lookup(&format!("{}_words", shape_key(arch)?))
}

/// The key of a model's shape in the file; None: no WaveNet.
// TRLC-LINKS: REQ-SND-068
fn shape_key(arch: &Arch) -> Option<String> {
    let Arch::WaveNet(net) = arch else {
        return None;
    };
    // the head scale is a weight
    let shape = Arch::WaveNet(WaveNet {
        head_scale: 0.0,
        ..net.clone()
    });
    Some(format!("wavenet_{:08x}", crc32(&shape.encode())))
}

/// Most cycles of a call of a module's idle work, which the engine makes only if so many are left before
/// the next block (BLK_IDLE_CYCLES of block.h).
pub const IDLE_CYCLES: u32 = value("idle_cycles");
/// A function of a module that takes more cycles never ends, says soundc.
pub const RETURN_CYCLES: u32 = value("return_cycles");
/// Most words of the stack that a call of a module's functions takes, with what they call in turn.
pub const STACK_WORDS: u32 = value("stack_words");
/// Most of these that a function of the engine takes, beside what the call pushes.
pub const IMPORT_STACK_WORDS: u32 = value("import_stack_words");
/// What a file may say of a control: the largest value, and the parts of one that the smallest is one of.
pub const CONTROL_MOST: u32 = value("control_most");
pub const CONTROL_PARTS: u32 = value("control_parts");
/// Most bytes of the user interface of a sound.
pub const UI_BYTES: u32 = value("ui_bytes");
/// Most bytes of the ready-made settings of a sound, and most of them.
pub const SETTINGS_BYTES: u32 = value("settings_bytes");
pub const SETTINGS_MOST: u32 = value("settings_most");
/// Most of each number of a version.
pub const VERSION_MOST: u32 = value("version_most");
/// Most cycles of a drum kit.
pub const KIT_CYCLES: u32 = value("kit_cycles");

/// Most cycles, instructions and words of internal memory (state and data) of one module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub cycles: u32,
    pub code: u32,
    pub internal: u32,
}

/// A module that shares its DSP with others.
pub const NORMAL: Limits = Limits {
    cycles: value("normal_cycles"),
    code: value("normal_code"),
    internal: value("normal_internal"),
};

/// A module with a DSP to itself.
pub const LARGE: Limits = Limits {
    cycles: value("large_cycles"),
    code: crate::dspx::MAX_CODE,
    internal: INTERNAL_WORDS,
};

/// Cycles for modules on DSP 1 (`dsp` 0) or DSP 2, with the engine's tools switched off.
// TRLC-LINKS: REQ-SND-066
pub const fn free(dsp: usize) -> u32 {
    let [one, two] = ENGINE;
    FULL.saturating_sub(if dsp == 0 { one } else { two })
}

// A large module has a place alone on either DSP, a normal one is no larger.
const AROUND: u32 = SOUND + GAIN2 + MONO;
const _: () = assert!(LARGE.cycles + AROUND <= free(0) && LARGE.cycles + AROUND <= free(1));
const _: () = assert!(KIT_CYCLES <= NORMAL.cycles && NORMAL.cycles <= LARGE.cycles);
const _: () = assert!(NORMAL.code <= LARGE.code && LARGE.code <= CODE_WORDS);
const _: () = assert!(NORMAL.internal <= LARGE.internal);

/// The number after `key` in the file; a key that is missing stops the build.
// TRLC-LINKS: REQ-SND-066
const fn value(key: &str) -> u32 {
    match lookup(key) {
        Some(number) => number,
        None => panic!("abi/limits.toml lacks a key"),
    }
}

/// The number after `key` in the file, if the key is there.
// TRLC-LINKS: REQ-SND-066
const fn lookup(key: &str) -> Option<u32> {
    let mut text = TEXT.as_bytes();
    loop {
        if let Some(number) = entry(text, key) {
            return Some(digits(number));
        }
        let [_, rest @ ..] = text else {
            return None;
        };
        text = rest;
    }
}

/// What follows `key = ` when `text` starts with that line.
// TRLC-LINKS: REQ-SND-066
const fn entry<'a>(text: &'a [u8], key: &str) -> Option<&'a [u8]> {
    let Some(line) = without(text, b"\n") else {
        return None;
    };
    match without(line, key.as_bytes()) {
        Some(rest) => without(rest, b" = "),
        None => None,
    }
}

/// `text` without `start`, if it starts with it.
// TRLC-LINKS: REQ-SND-066
const fn without<'a>(text: &'a [u8], start: &[u8]) -> Option<&'a [u8]> {
    match (text, start) {
        (_, []) => Some(text),
        ([a, text @ ..], [b, start @ ..]) if *a == *b => without(text, start),
        _ => None,
    }
}

/// The number a line consists of from here on; anything else stops the build.
// TRLC-LINKS: REQ-SND-066
const fn digits(mut line: &[u8]) -> u32 {
    let mut number: u32 = 0;
    while let [c, rest @ ..] = line {
        number = match (*c, number.checked_mul(10)) {
            (b'0'..=b'9', Some(tens)) => tens.saturating_add((*c ^ b'0') as u32),
            (b'\n', _) if number > 0 => return number,
            _ => panic!("abi/limits.toml: a value is no number"),
        };
        line = rest;
    }
    panic!("abi/limits.toml does not end with a line")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Activation, LayerArray, Lstm};
    use alloc::vec;

    // TRLC-LINKS: REQ-SND-066
    #[test]
    fn the_constants_are_the_numbers_of_the_file() {
        let line = |key: &str| {
            let of_key = |l: &&str| l.split(" = ").next() == Some(key);
            let l = TEXT.lines().find(of_key).unwrap();
            l.split(" = ").nth(1).unwrap().parse::<u32>().unwrap()
        };
        let engine = [line("engine_dsp1"), line("engine_dsp2")];
        let nodes = [line("model_nodes"), line("ir_nodes")];
        let some = ["block", "gain", "gain2"].map(line);
        assert_eq!([BLOCK, GAIN, GAIN2], some);
        assert_eq!(IR_CYCLES, line("ir") + line("ir_wait"));
        assert_eq!((ENGINE, [MODEL_NODES, IR_NODES]), (engine, nodes));
        assert_eq!(free(1), line("full") - engine[1]);
        let header = include_str!("../abi/block.h");
        let idle = format!("#define BLK_IDLE_CYCLES {}u\n", line("idle_cycles"));
        assert!(header.contains(&idle) && IDLE_CYCLES == line("idle_cycles"));
        let module = ["stack_words", "return_cycles"].map(line);
        assert_eq!([STACK_WORDS, RETURN_CYCLES], module);
    }

    /// The nano WaveNet: arrays of 4 and 2 channels, ten layers each.
    // TRLC-LINKS: REQ-SND-068
    fn nano() -> WaveNet {
        let array = |[input_size, head_size, channels]: [u32; 3], dilations: &[u32]| LayerArray {
            input_size,
            condition_size: 1,
            head_size,
            channels,
            kernel_size: 3,
            dilations: dilations.to_vec(),
            activation: Activation::Tanh,
            gated: false,
            head_bias: channels == 2,
        };
        let short = [1, 2, 4, 8, 16, 32, 64];
        let long = [128, 256, 512, 1, 2, 4, 8, 16, 32, 64, 128, 256, 512];
        WaveNet {
            arrays: vec![array([1, 2, 4], &short), array([4, 1, 2], &long)],
            head_scale: 0.02,
        }
    }

    // TRLC-LINKS: REQ-SND-068
    #[test]
    fn a_model_costs_by_its_shape_whatever_its_weights() {
        let mut net = nano();
        let cost = model_cycles(&Arch::WaveNet(net.clone()));
        assert_eq!(cost, Some(value("wavenet_6e069b95")));
        let words = model_words(&Arch::WaveNet(net.clone()));
        assert_eq!(words, Some(value("wavenet_6e069b95_words")));
        net.head_scale = 0.5;
        assert_eq!(model_cycles(&Arch::WaveNet(net.clone())), cost);
        net.arrays[1].channels = 3;
        assert_eq!(model_cycles(&Arch::WaveNet(net)), None);
        let lstm = Lstm {
            input_size: 1,
            hidden_size: 16,
            num_layers: 1,
            output_size: 1,
        };
        assert_eq!(model_cycles(&Arch::Lstm(lstm)), None);
    }
}
