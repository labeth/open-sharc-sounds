// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! What a built module does, in the simulated DSP: voices, keys, controllers, effect, meters,
//! events and reset (docs/sound-modules.md §4).

mod common;

use common::{module, request};
use soundc::sim::{Runner, BLOCK};
use soundpack::Module;

/// A module that plays, with the first sample of each output block.
struct Player {
    r: Runner,
}

impl Player {
    fn new(m: &Module) -> Player {
        Player {
            r: Runner::new(m).unwrap(),
        }
    }

    fn note_on(&mut self, note: u32, velocity: f32) {
        self.r.event(1, &[note, velocity.to_bits()]).unwrap();
    }

    fn note_off(&mut self, note: u32) {
        self.r.event(2, &[note]).unwrap();
    }

    fn control(&mut self, number: u32, value: f32) {
        self.r.event(4, &[number, value.to_bits()]).unwrap();
    }

    /// The last sample of each channel after a block of the constant input `x`.
    fn block(&mut self, x: f32) -> Vec<f32> {
        let y = self.r.process(&[[x; BLOCK]; 4]).unwrap();
        y.iter().map(|c| c[BLOCK - 1]).collect()
    }

    /// The channel `k` over some blocks.
    fn blocks(&mut self, k: usize, n: usize) -> Vec<f32> {
        (0..n).map(|_| self.block(0.0)[k]).collect()
    }
}

fn player(file: &str) -> Player {
    Player::new(&module(&request(file)))
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

// TRLC-LINKS: REQ-SND-615
#[test]
fn notes_play_on_voices_with_pitch_velocity_and_bend() {
    let mut p = player("voices.dsp");
    assert_eq!(p.block(0.0), [0.0; 4]);
    p.note_on(69, 0.5);
    p.note_on(57, 0.25);
    p.r.event(3, &[2.0f32.to_bits()]).unwrap();
    let y = p.block(0.0);
    assert!(
        y[0] == 2.0 && close(y[1], 0.66) && y[2] == 0.75 && y[3] == 4.0,
        "{y:?}"
    );
    p.note_off(69);
    let y = p.block(0.0);
    assert!(y[0] == 1.0 && close(y[1], 0.22), "{y:?}");
    // values that are no numbers do not reach the sound
    p.r.event(3, &[f32::NAN.to_bits()]).unwrap();
    p.note_on(200, 1.0);
    assert_eq!(p.block(0.0)[3], 0.0);
    p.r.event(5, &[]).unwrap();
    assert_eq!(p.block(0.0)[0], 0.0);
}

// TRLC-LINKS: REQ-SND-931
#[test]
fn after_all_off_the_next_note_is_not_bent() {
    let mut p = player("voices.dsp");
    p.note_on(60, 1.0);
    p.r.event(3, &[2.0f32.to_bits()]).unwrap();
    assert_eq!(p.block(0.0)[3], 2.0);
    // the source that bent the notes is bypassed, and a keyboard goes on
    p.r.event(5, &[]).unwrap();
    p.block(0.0);
    p.note_on(64, 1.0);
    let y = p.block(0.0);
    assert!(y[0] == 1.0 && y[3] == 0.0, "{y:?}");
    // a bend that comes before the next note is a new one
    p.r.event(5, &[]).unwrap();
    p.block(0.0);
    p.r.event(3, &[1.0f32.to_bits()]).unwrap();
    p.note_on(65, 1.0);
    assert_eq!(p.block(0.0)[3], 1.0);
}

// TRLC-LINKS: REQ-SND-615
#[test]
fn a_stolen_voice_has_its_gate_off_for_one_block() {
    let mut p = player("voices.dsp");
    for n in [60, 62] {
        p.note_on(n, 1.0);
        p.block(0.0);
    }
    p.note_on(64, 1.0);
    assert_eq!(p.blocks(0, 3), [1.0, 2.0, 2.0]);
    // 62 went: its release does nothing, that of the lowest note does
    p.note_off(62);
    assert_eq!(p.block(0.0)[0], 2.0);
    p.note_off(60);
    assert_eq!(p.block(0.0)[0], 1.0);
    // the same note again strikes its own voice
    p.note_on(64, 1.0);
    assert_eq!(p.blocks(0, 2), [0.0, 1.0]);
}

// TRLC-LINKS: REQ-SND-615
#[test]
fn the_pedal_holds_released_notes() {
    let mut p = player("voices.dsp");
    p.control(64, 1.0);
    p.note_on(60, 1.0);
    p.block(0.0);
    p.note_off(60);
    assert_eq!(p.blocks(0, 2), [1.0, 1.0]);
    p.control(64, 0.0);
    assert_eq!(p.block(0.0)[0], 0.0);
}

// TRLC-LINKS: REQ-SND-615
#[test]
fn one_voice_returns_to_the_note_still_held() {
    let mut p = player("mono.dsp");
    for n in [69, 81] {
        p.note_on(n, 1.0);
        p.block(0.0);
    }
    assert!(close(p.block(0.0)[1], 0.88));
    p.note_off(81);
    assert_eq!(p.blocks(0, 2), [0.0, 1.0]);
    assert!(close(p.block(0.0)[1], 0.44));
    // legato: only the pitch moves
    p.r.param(0, 1.0).unwrap();
    p.note_on(81, 1.0);
    let y = p.block(0.0);
    assert!(y[0] == 1.0 && close(y[1], 0.88), "{y:?}");
    p.note_off(69);
    p.note_off(81);
    assert_eq!(p.block(0.0)[0], 0.0);
}

// TRLC-LINKS: REQ-SND-615
#[test]
fn a_silent_voice_costs_little() {
    let mut p = player("organ.dsp");
    let idle = |p: &mut Player| {
        p.block(0.0);
        p.r.take_cycles();
        p.block(0.0);
        p.r.take_cycles()
    };
    let asleep = idle(&mut p);
    (60..64).for_each(|n| p.note_on(n, 1.0));
    let playing = idle(&mut p);
    assert!(playing > asleep + 4 * 500, "{playing} {asleep}");
    (60..64).for_each(|n| p.note_off(n));
    p.blocks(0, 148);
    assert!(
        idle(&mut p) > asleep + 4 * 500,
        "the voices sleep too early"
    );
    p.blocks(0, 4);
    assert_eq!(idle(&mut p), asleep);
}

// TRLC-LINKS: REQ-SND-092, REQ-SND-612
#[test]
fn every_one_of_many_controls_is_written_as_fast_as_the_first() {
    let mut p = player("many.dsp");
    let mut write = |k: usize| {
        p.r.take_cycles();
        p.r.param(k, 1.0).unwrap();
        let cycles = p.r.take_cycles();
        assert_eq!(p.block(1.0)[0], (k + 1) as f32);
        p.r.param(k, 0.0).unwrap();
        cycles
    };
    let cycles: Vec<u64> = (0..40).map(&mut write).collect();
    assert!(
        cycles[0] > 0 && cycles.iter().all(|c| *c == cycles[0]),
        "{cycles:?}"
    );
}

// TRLC-LINKS: REQ-SND-616
#[test]
fn a_key_is_the_velocity_for_one_block() {
    let mut p = player("kit.dsp");
    p.note_on(36, 0.5);
    p.note_on(38, 0.25);
    assert_eq!(p.block(0.0), [0.5, 0.25]);
    assert_eq!(p.block(0.0), [0.0, 0.0]);
    // a second stroke while the first sounds: a block of 0 between them
    p.note_on(35, 1.0);
    p.block(0.0);
    p.note_on(36, 0.5);
    assert_eq!(p.blocks(0, 4), [0.0, 0.5, 0.0, 0.0]);
}

// TRLC-LINKS: REQ-SND-617
#[test]
fn a_controller_moves_its_control_over_the_range() {
    let mut p = player("kit.dsp");
    for (x, y) in [(0.5, 1.0), (1.0, 2.0), (7.0, 2.0), (0.0, 0.0)] {
        p.control(7, x);
        p.control(8, 0.3);
        p.note_on(36, 1.0);
        assert_eq!(p.blocks(0, 2), [y, 0.0]);
    }
}

// TRLC-LINKS: REQ-SND-618, REQ-SND-619
#[test]
fn the_voices_go_through_the_effect_which_shares_a_control() {
    let mut p = player("organ.dsp");
    let peak = |p: &mut Player| {
        let mut m = [0.0f32; 2];
        for _ in 0..40 {
            let y = p.block(0.0);
            m = [m[0].max(y[0].abs()), m[1].max(y[1].abs())];
        }
        m
    };
    p.note_on(69, 1.0);
    let y = peak(&mut p);
    assert!(
        (0.2..0.26).contains(&y[0]) && (0.4..0.51).contains(&y[1]),
        "{y:?}"
    );
    // the control reaches the voices and the effect
    p.r.param(0, 1.0).unwrap();
    let y = peak(&mut p);
    assert!((0.8..1.01).contains(&y[0]), "{y:?}");
    let last = p.block(0.0)[1].abs();
    assert_eq!(p.r.meters()[0], last);
}

// TRLC-LINKS: REQ-SND-611, REQ-SND-626
#[test]
fn a_c_module_plays_and_sends_events() {
    let mut p = player("gain.c");
    p.r.param(0, 0.5).unwrap();
    assert_eq!(p.block(0.8), [0.4]);
    assert_eq!(p.block(0.8), [0.4]);
    let (n, last) = p.r.events();
    assert_eq!((n, last[..3].to_vec()), (1, vec![1, 2, 60]));
}

// TRLC-LINKS: REQ-SND-614, REQ-SND-625
#[test]
fn a_reset_clears_external_delays_and_keeps_the_controls() {
    let m = module(&request("reverb.dsp"));
    assert!(
        m.image.state_int < 4096 && m.image.state_ext > 11302,
        "{:?}",
        m.image.state_ext
    );
    let mut p = Player::new(&m);
    p.r.param(0, 1.0).unwrap();
    for _ in 0..200 {
        p.block(0.5);
    }
    assert!(p.block(0.0)[0].abs() > 0.1);
    p.r.reset().unwrap();
    let silent = (0..250).all(|_| p.block(0.0) == [0.0, 0.0]);
    assert!(silent);
    // the mix is still 1: no direct sound
    assert_eq!(p.block(0.5), [0.5, 0.5]);
}

/// Whichever of its memories a sound does not get, its start fails, so that the engine calls none of its
/// functions (firmware, modules.rs: a_sound_whose_init_fails_is_not_called).
// TRLC-LINKS: REQ-SND-130
#[test]
fn a_sound_without_one_of_its_memories_does_not_start() {
    let m = module(&request("memories.dsp"));
    let start = |refuse: u32| Runner::refusing(&m, &m.image, refuse).map(|_| ());
    let requests = 3; // the table and the two delays
    for k in 1..=requests {
        let failed = start(k).expect_err("a memory is missing");
        assert_eq!(failed, "init failed: not enough memory", "request {k}");
    }
    assert_eq!(start(requests + 1), Ok(())); // (there is no such request)
}

/// After a reset a module sounds as it did when it was loaded: nothing of its state is left.
// TRLC-LINKS: REQ-SND-614, REQ-SND-625
#[test]
fn a_reset_module_sounds_like_a_new_one() {
    for file in ["overdrive.dsp", "reverb.dsp", "gain.c"] {
        let mut p = player(file);
        let play = |p: &mut Player| -> Vec<Vec<f32>> {
            (0..300).map(|k| p.block((k as f32 * 0.7).sin())).collect()
        };
        let first = play(&mut p);
        assert!(first.iter().flatten().any(|x| x.abs() > 0.01), "{file}");
        p.r.reset().unwrap();
        assert!(play(&mut p) == first, "{file}");
    }
}
