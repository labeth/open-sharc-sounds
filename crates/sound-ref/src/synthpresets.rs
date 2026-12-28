// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Factory presets for the engine's 6-operator FM synth (`synth_fm6`, block type 44) and
//! wavetable synth (`synth_wt`, type 42). The parameter tables below are the blocks'
//! parameters in open-helixlt-firmware (`dsp/proto/blocks.toml`: name, min,
//! max, default, in the block's order; blocks only ever append parameters), still the leading
//! parameters today: synth_wt has since appended `table` (an .ohw wavetable resource
//! id, 0..65535, default 0 = the built-in set), which presets leave at its default, so it is
//! not in the table (the encoded presets stay as they are). A preset is a
//! list of overrides of the defaults; FM algorithms are `synth::fm6_algorithm`. Names are
//! generic (REQ-SND-052). Container: docs/formats.md §10; list: docs/budgets.md
//! "Wavetable sets and synth presets".

/// (name, min, max, default).
pub type Param = (&'static str, f32, f32, f32);

pub const SYNTH_FM6_TYPE: u32 = 44;
pub const SYNTH_WT_TYPE: u32 = 42;

pub const SYNTH_FM6: &[Param] = &[
    ("level", -60.0, 12.0, -12.0),
    ("voices", 2.0, 16.0, 12.0),
    ("algorithm", 0.0, 7.0, 0.0),
    ("ratio1", 0.125, 16.0, 1.0),
    ("ratio2", 0.125, 16.0, 2.0),
    ("ratio3", 0.125, 16.0, 3.0),
    ("ratio4", 0.125, 16.0, 1.0),
    ("ratio5", 0.125, 16.0, 0.5),
    ("ratio6", 0.125, 16.0, 4.0),
    ("op_level1", 0.0, 1.0, 0.7),
    ("op_level2", 0.0, 1.0, 0.5),
    ("op_level3", 0.0, 1.0, 0.4),
    ("op_level4", 0.0, 1.0, 0.35),
    ("op_level5", 0.0, 1.0, 0.3),
    ("op_level6", 0.0, 1.0, 0.25),
    ("feedback", 0.0, 1.0, 0.1),
    ("attack", 0.5, 5000.0, 2.0),
    ("decay", 1.0, 10000.0, 400.0),
    ("sustain", 0.0, 1.0, 0.5),
    ("release", 1.0, 10000.0, 300.0),
    ("vel_sens", 0.0, 1.0, 0.5),
    ("bend_range", 0.0, 24.0, 2.0),
    ("spread", 0.0, 1.0, 0.3),
];

pub const SYNTH_WT: &[Param] = &[
    ("level", -60.0, 12.0, -12.0),
    ("voices", 1.0, 16.0, 8.0),
    ("position", 0.0, 7.0, 2.0),
    ("position_env", -7.0, 7.0, 0.0),
    ("position_lfo", 0.0, 7.0, 0.0),
    ("cutoff", 20.0, 20000.0, 4000.0),
    ("resonance", 0.0, 1.0, 0.1),
    ("filter_mode", 0.0, 2.0, 0.0),
    ("filter_env", -1.0, 1.0, 0.3),
    ("key_track", 0.0, 1.0, 0.5),
    ("velocity_cutoff", 0.0, 1.0, 0.3),
    ("filter_attack", 0.001, 10.0, 0.01),
    ("filter_decay", 0.001, 10.0, 0.5),
    ("filter_sustain", 0.0, 1.0, 0.4),
    ("filter_release", 0.001, 10.0, 0.4),
    ("amp_attack", 0.001, 10.0, 0.005),
    ("amp_decay", 0.001, 10.0, 0.3),
    ("amp_sustain", 0.0, 1.0, 0.8),
    ("amp_release", 0.001, 10.0, 0.3),
    ("lfo_wave", 0.0, 3.0, 0.0),
    ("lfo_rate", 0.05, 20.0, 0.5),
    ("lfo_pitch", 0.0, 12.0, 0.0),
    ("modwheel_vibrato", 0.0, 2.0, 0.5),
    ("bend_range", 0.0, 24.0, 2.0),
    ("velocity_amp", 0.0, 1.0, 0.7),
    ("glide", 0.0, 2.0, 0.0),
    ("spread", 0.0, 1.0, 0.3),
];

/// A preset: name, library category, overrides of the block defaults.
pub struct PresetDef {
    pub name: &'static str,
    pub category: &'static str,
    pub set: &'static [(&'static str, f32)],
}

pub const FM6_PRESETS: &[PresetDef] = &[
    PresetDef {
        // three operator pairs: a tine-like pair, a soft body pair, an attack shimmer pair
        name: "Electric piano",
        category: "keys",
        set: &[
            ("algorithm", 3.0),
            ("ratio1", 1.0),
            ("ratio2", 1.0),
            ("ratio3", 1.0),
            ("ratio4", 14.0),
            ("ratio5", 2.0),
            ("ratio6", 1.0),
            ("op_level1", 0.8),
            ("op_level2", 0.35),
            ("op_level3", 0.5),
            ("op_level4", 0.15),
            ("op_level5", 0.25),
            ("op_level6", 0.2),
            ("feedback", 0.05),
            ("attack", 2.0),
            ("decay", 1800.0),
            ("sustain", 0.25),
            ("release", 450.0),
            ("vel_sens", 0.8),
        ],
    },
    PresetDef {
        name: "Bell",
        category: "keys",
        set: &[
            ("algorithm", 2.0),
            ("ratio1", 1.0),
            ("ratio2", 3.5),
            ("ratio3", 7.0),
            ("ratio4", 2.0),
            ("ratio5", 5.19),
            ("ratio6", 1.41),
            ("op_level1", 0.7),
            ("op_level2", 0.5),
            ("op_level3", 0.3),
            ("op_level4", 0.5),
            ("op_level5", 0.4),
            ("op_level6", 0.3),
            ("feedback", 0.0),
            ("attack", 1.0),
            ("decay", 4500.0),
            ("sustain", 0.0),
            ("release", 2500.0),
            ("spread", 0.5),
        ],
    },
    PresetDef {
        name: "FM bass",
        category: "bass",
        set: &[
            ("voices", 4.0),
            ("algorithm", 0.0),
            ("ratio1", 1.0),
            ("ratio2", 1.0),
            ("ratio3", 0.5),
            ("ratio4", 1.0),
            ("ratio5", 1.0),
            ("ratio6", 1.0),
            ("op_level1", 0.9),
            ("op_level2", 0.6),
            ("op_level3", 0.3),
            ("op_level4", 0.0),
            ("op_level5", 0.0),
            ("op_level6", 0.0),
            ("feedback", 0.3),
            ("attack", 1.0),
            ("decay", 300.0),
            ("sustain", 0.4),
            ("release", 80.0),
            ("spread", 0.0),
        ],
    },
    PresetDef {
        name: "Brass",
        category: "lead",
        set: &[
            ("algorithm", 1.0),
            ("ratio1", 1.0),
            ("ratio2", 1.0),
            ("ratio3", 1.0),
            ("ratio4", 1.0),
            ("ratio5", 1.0),
            ("ratio6", 1.0),
            ("op_level1", 0.8),
            ("op_level2", 0.5),
            ("op_level3", 0.6),
            ("op_level4", 0.4),
            ("op_level5", 0.3),
            ("op_level6", 0.2),
            ("feedback", 0.3),
            ("attack", 60.0),
            ("decay", 600.0),
            ("sustain", 0.7),
            ("release", 200.0),
            ("vel_sens", 0.7),
        ],
    },
    PresetDef {
        name: "Organ",
        category: "keys",
        set: &[
            ("algorithm", 7.0),
            ("ratio1", 0.5),
            ("ratio2", 1.0),
            ("ratio3", 2.0),
            ("ratio4", 3.0),
            ("ratio5", 4.0),
            ("ratio6", 8.0),
            ("op_level1", 0.6),
            ("op_level2", 0.7),
            ("op_level3", 0.5),
            ("op_level4", 0.35),
            ("op_level5", 0.3),
            ("op_level6", 0.15),
            ("feedback", 0.0),
            ("attack", 5.0),
            ("decay", 100.0),
            ("sustain", 1.0),
            ("release", 60.0),
            ("vel_sens", 0.1),
        ],
    },
    PresetDef {
        name: "Pluck",
        category: "keys",
        set: &[
            ("algorithm", 4.0),
            ("ratio1", 1.0),
            ("ratio2", 2.0),
            ("ratio3", 3.0),
            ("ratio4", 4.0),
            ("ratio5", 5.0),
            ("ratio6", 1.0),
            ("op_level1", 0.7),
            ("op_level2", 0.4),
            ("op_level3", 0.3),
            ("op_level4", 0.2),
            ("op_level5", 0.15),
            ("op_level6", 0.4),
            ("feedback", 0.15),
            ("attack", 1.0),
            ("decay", 250.0),
            ("sustain", 0.0),
            ("release", 150.0),
        ],
    },
];

/// Wavetable presets (positions refer to the synth's built-in set; with a loaded set the same
/// position morphs that set's frames).
pub const WT_PRESETS: &[PresetDef] = &[
    PresetDef {
        name: "Warm pad",
        category: "pad",
        set: &[
            ("position", 1.5),
            ("position_lfo", 1.0),
            ("lfo_rate", 0.2),
            ("cutoff", 1800.0),
            ("resonance", 0.2),
            ("filter_env", 0.2),
            ("filter_attack", 1.2),
            ("amp_attack", 0.8),
            ("amp_decay", 1.0),
            ("amp_sustain", 0.8),
            ("amp_release", 1.5),
            ("spread", 0.6),
        ],
    },
    PresetDef {
        name: "Sweep lead",
        category: "lead",
        set: &[
            ("voices", 1.0),
            ("position", 2.0),
            ("position_env", 3.0),
            ("cutoff", 5000.0),
            ("resonance", 0.35),
            ("filter_env", 0.4),
            ("amp_attack", 0.005),
            ("amp_decay", 0.3),
            ("amp_sustain", 0.8),
            ("amp_release", 0.2),
            ("glide", 0.05),
            ("modwheel_vibrato", 0.3),
        ],
    },
    PresetDef {
        name: "Formant bass",
        category: "bass",
        set: &[
            ("voices", 4.0),
            ("position", 5.0),
            ("position_env", -3.0),
            ("cutoff", 900.0),
            ("resonance", 0.3),
            ("filter_env", 0.5),
            ("amp_attack", 0.002),
            ("amp_decay", 0.25),
            ("amp_sustain", 0.6),
            ("amp_release", 0.1),
            ("spread", 0.0),
        ],
    },
    PresetDef {
        name: "Glass keys",
        category: "keys",
        set: &[
            ("position", 6.0),
            ("position_env", 2.0),
            ("cutoff", 7000.0),
            ("filter_env", 0.1),
            ("velocity_cutoff", 0.6),
            ("amp_attack", 0.002),
            ("amp_decay", 1.2),
            ("amp_sustain", 0.3),
            ("amp_release", 0.8),
        ],
    },
];

/// The full parameter vector of `p` for the block with parameters `table`.
// ENGMODEL-LINKS: IF-SND-REF-FACTORY-CONTENT, FLOW-SND-REF-FACTORY-CONTENT, DO-SND-REF-SYNTH-PRESET
// TRLC-LINKS: REQ-SND-107
pub fn values(table: &[Param], p: &PresetDef) -> Vec<f32> {
    let mut v: Vec<f32> = table.iter().map(|t| t.3).collect();
    for &(name, x) in p.set {
        let i = table
            .iter()
            .position(|t| t.0 == name)
            .unwrap_or_else(|| panic!("{}: no parameter {name}", p.name));
        v[i] = x;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    // TRLC-LINKS: REQ-SND-107
    #[test]
    fn presets_in_range_with_known_parameters() {
        for (table, ps) in [(SYNTH_FM6, FM6_PRESETS), (SYNTH_WT, WT_PRESETS)] {
            for p in ps {
                check_preset(table, p);
            }
        }
    }

    fn check_preset(table: &[Param], p: &PresetDef) {
        let v = values(table, p);
        for (x, t) in v.iter().zip(table) {
            assert!((t.1..=t.2).contains(x), "{}: {} = {x}", p.name, t.0);
        }
        let mut seen = std::collections::HashSet::new();
        assert!(
            p.set.iter().all(|s| seen.insert(s.0)),
            "{}: a parameter set twice",
            p.name
        );
    }

    /// Every FM preset's audible carriers have a non-zero level.
    // TRLC-LINKS: REQ-SND-107
    #[test]
    fn fm_carriers_sound() {
        for p in FM6_PRESETS {
            let v = values(SYNTH_FM6, p);
            let (_, c) = crate::synth::fm6_algorithm(v[2] as usize);
            assert!((0..6).any(|i| c[i] > 0.0 && v[9 + i] > 0.0), "{}", p.name);
        }
    }
}
