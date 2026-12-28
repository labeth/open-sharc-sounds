// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! Instruments as Faust programs are commonly written elsewhere, for the web or for a computer
//! (docs/sound-modules.md §4): they play here, and what the unit does otherwise is told.

mod common;

use common::{module, request, run};
use soundc::sim::{Runner, BLOCK};
use soundc::{Request, Severity};
use soundpack::Module;

/// A module that plays, with the last sample of both outputs of each block.
struct Player(Runner);

impl Player {
    fn new(file: &str) -> Player {
        Player(Runner::new(&module(&request(file))).unwrap())
    }

    fn event(&mut self, kind: u32, operands: &[u32]) {
        self.0.event(kind, operands).unwrap();
    }

    fn note_on(&mut self, note: u32, velocity: f32) {
        self.event(1, &[note, velocity.to_bits()]);
    }

    fn block(&mut self) -> Vec<Vec<f32>> {
        self.0
            .process(&[[0.0; BLOCK]; 4])
            .unwrap()
            .iter()
            .map(|c| c.to_vec())
            .collect()
    }

    fn now(&mut self) -> [f32; 2] {
        let y = self.block();
        [y[0][BLOCK - 1], y[1][BLOCK - 1]]
    }
}

fn assert_close(is: [f32; 2], wanted: [f32; 2]) {
    let far = is.iter().zip(&wanted).any(|(a, b)| (a - b).abs() > 1e-3);
    assert!(!far, "{is:?}, not {wanted:?}");
}

/// The texts of a build's messages that are no measurement.
fn messages(r: &Request) -> Vec<String> {
    let of = run(r).diagnostics.into_iter();
    of.map(|d| d.message)
        .filter(|m| m.contains("nvoices") || m.contains("options") || m.contains("no key"))
        .collect()
}

// TRLC-LINKS: REQ-SND-098
#[test]
fn voices_in_the_options_are_those_of_the_own_line() {
    let r = request("web_options.dsp");
    let list = "declare options \"[midi:on][nvoices:8]\";";
    let with = |line: &str| {
        assert!(r.source.contains(list));
        Request {
            source: r.source.replace(list, line),
            ..r.clone()
        }
    };
    assert_eq!(messages(&r), [""; 0]);
    let made = module(&r).image;
    assert!(made == module(&with("declare nvoices \"8\";")).image);
    assert!(made != module(&with("declare nvoices \"7\";")).image);
    // the own line wins, and more than the unit has are cut
    let both = with("declare options \"[nvoices:3]\"; declare nvoices \"8\";");
    assert!(made == module(&both).image && messages(&both).len() == 1);
    let many = with("declare options \"[nvoices:64]\";");
    assert!(module(&many).image == module(&with("declare nvoices \"16\";")).image);
    assert!(messages(&many)[0].contains("at most 16"));
    // without voices the notes move nothing, which is told
    assert!(messages(&with("declare options \"[midi:on]\";"))[0].contains("no key"));
}

// TRLC-LINKS: REQ-SND-098, REQ-SND-615
#[test]
fn a_synth_of_the_web_sounds_when_a_note_is_played() {
    let mut p = Player::new("web_options.dsp");
    let loudest = |p: &mut Player| {
        let blocks = (0..60).map(|_| p.block());
        blocks
            .flatten()
            .flatten()
            .fold(0.0f32, |a, x| a.max(x.abs()))
    };
    assert_eq!(loudest(&mut p), 0.0);
    p.note_on(69, 0.5);
    let peak = loudest(&mut p);
    assert!((0.3..0.55).contains(&peak), "{peak}");
}

// TRLC-LINKS: REQ-SND-615, REQ-SND-629
#[test]
fn a_note_moves_its_controls_in_every_group() {
    let mut p = Player::new("web_groups.dsp");
    p.note_on(69, 0.5);
    assert_close(p.now(), [0.44, 0.22]);
    p.note_on(81, 1.0);
    assert_close(p.now(), [1.32, 1.1]);
    p.event(2, &[69]);
    assert_close(p.now(), [0.88, 0.88]);
    p.event(5, &[]);
    assert_close(p.now(), [0.0, 0.0]);
    p.note_on(69, 1.0);
    p.now();
    p.0.reset().unwrap();
    assert_close(p.now(), [0.0, 0.0]);
}

// TRLC-LINKS: REQ-SND-615
#[test]
fn a_wheel_that_is_a_factor_rests_at_one() {
    let mut p = Player::new("web_wheel.dsp");
    let wheel = |p: &mut Player, semitones: f32| p.event(3, &[semitones.to_bits()]);
    p.note_on(69, 1.0);
    assert_close(p.now(), [0.44, 1.0]);
    wheel(&mut p, 12.0);
    assert_close(p.now(), [0.88, 1.0]);
    wheel(&mut p, -12.0);
    assert_close(p.now(), [0.22, 1.0]);
    wheel(&mut p, 24.0); // (the control ends at 3)
    assert_close(p.now(), [1.32, 1.0]);
    wheel(&mut p, 0.0);
    assert_close(p.now(), [0.44, 1.0]);
    // the pedal holds the note, and lets it go
    p.event(4, &[64, 1.0f32.to_bits()]);
    p.event(2, &[69]);
    p.now();
    assert_close(p.now(), [0.44, 1.0]);
    p.event(4, &[64, 0.0f32.to_bits()]);
    p.now();
    assert_close(p.now(), [0.0, 0.0]);
}

// TRLC-LINKS: REQ-SND-619
#[test]
fn an_effect_is_found_wherever_the_source_defines_it() {
    let mut p = Player::new("web_effect.dsp");
    p.note_on(60, 1.0);
    p.note_on(62, 1.0);
    assert_close(p.now(), [0.5, 0.25]);
}

// TRLC-LINKS: REQ-SND-131
#[test]
fn controls_of_the_same_name_in_two_groups_are_two() {
    const NAMES: [&str; 5] = [
        "Low Level",
        "Low In Trim",
        "High Level",
        "High In Trim",
        "Air",
    ];
    let r = request("web_names.dsp");
    let names = |m: &Module| -> Vec<String> {
        let labels = m.labels().into_iter();
        labels.map(|(name, _)| name).collect()
    };
    let m = module(&r);
    let mut sorted = names(&m);
    sorted.sort();
    let mut wanted = NAMES.to_vec();
    wanted.sort();
    assert_eq!(sorted, wanted);
    // a second build gives the same module, and one more control leaves the names as they are
    assert!(module(&r).to_bytes().unwrap() == m.to_bytes().unwrap());
    let more = "process = *(hslider(\"Volume\", 1, 0, 1, 0.01)) <:";
    let more = Request {
        source: r.source.replace("process = _ <:", more),
        ..r.clone()
    };
    let more = names(&module(&more));
    assert!(more.len() == 6 && NAMES.iter().all(|n| more.contains(&n.to_string())));
    // a preset with the short name is refused with the long ones
    let presets = r#"{"v":1,"module":"ID","presets":[{"name":"a","params":{"Level":1}}]}"#;
    let faults = m.preset_faults(&presets.replace("ID", m.meta.get("module").unwrap()));
    assert_eq!(faults.len(), 1);
    assert!(faults[0].contains("no control Level; there is "));
    assert!(faults[0].contains("Low Level") && faults[0].contains("High Level"));
    // each moves its own band
    let mut p = Player(Runner::new(&m).unwrap());
    let set = |p: &mut Player, name: &str, x: f32| {
        let at = m.labels().iter().find(|l| l.0 == name).unwrap().1;
        p.0.param(at, x).unwrap();
        let y = p.0.process(&[[1.0; BLOCK]; 4]).unwrap();
        [y[0][BLOCK - 1], y[1][BLOCK - 1]]
    };
    assert_close(set(&mut p, "Low Level", 1.0), [1.0, 0.5]);
    assert_close(set(&mut p, "High Level", 0.25), [1.0, 0.25]);
    assert_close(set(&mut p, "High In Trim", 2.0), [1.0, 0.5]);
    assert_close(set(&mut p, "Low In Trim", 0.5), [0.5, 0.5]);
}

// TRLC-LINKS: REQ-SND-619
#[test]
fn an_effect_with_one_input_gets_the_sum_of_a_stereo_voice() {
    let mut p = Player::new("web_mono.dsp");
    p.note_on(60, 1.0);
    assert_close(p.now(), [0.375, 0.375]);
    p.note_on(62, 1.0);
    assert_close(p.now(), [0.75, 0.75]);
}

// TRLC-LINKS: REQ-SND-615
#[test]
fn key_and_velocity_are_the_numbers_of_midi() {
    let mut p = Player::new("web_numbers.dsp");
    p.note_on(69, 1.0);
    assert_close(p.now(), [0.69, 1.27]);
    p.note_on(40, 64.0 / 127.0);
    assert_close(p.now(), [1.09, 1.91]);
    p.event(3, &[2.0f32.to_bits()]); // (the wheel, by two semitones for both voices)
    assert_close(p.now(), [1.13, 1.91]);
    let mut p = Player::new("web_both.dsp");
    p.note_on(69, 64.0 / 127.0);
    assert_close(p.now(), [69.44, 64.504]);
}

// TRLC-LINKS: REQ-SND-615, REQ-SND-630
#[test]
fn both_ways_to_the_sampling_rate_give_the_pitch() {
    let mut p = Player::new("web_rate.dsp");
    p.note_on(69, 1.0);
    let mut ramps: [Vec<f32>; 2] = Default::default();
    for _ in 0..1500 {
        let y = p.block();
        for (ramp, block) in ramps.iter_mut().zip(&y) {
            ramp.extend(block);
        }
    }
    for ramp in &ramps {
        let falls = ramp.windows(2).filter(|w| w[1] < w[0]).count();
        assert!((439..=441).contains(&falls), "{falls} periods in a second");
    }
}

// TRLC-LINKS: REQ-SND-099
#[test]
fn an_unknown_option_is_a_note_and_no_fault() {
    let mut r = request("web_rate.dsp");
    r.source = r.source.replace("[nvoices:1]", "[nvoices:1][osc:on]");
    let b = run(&r);
    assert!(b.module.is_some());
    let told = b.diagnostics.iter().find(|d| d.message.contains("osc"));
    assert_eq!(told.unwrap().severity, Severity::Info);
}
