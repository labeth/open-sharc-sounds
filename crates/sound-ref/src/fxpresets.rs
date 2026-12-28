// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! Factory presets for the engine's photocell vibe (`photovibe`, block type 60), rotary
//! speaker (`rotary`, type 61), shimmer reverb (`shimmer`, 62) and harmonizer (`harmonizer`,
//! 63). The parameter tables are the blocks' parameters in open-helixlt-firmware
//! `dsp/proto/blocks.toml` (name, min, max, default, in the block's order) as the blocks were
//! added; blocks only ever append
//! parameters. A preset is a list of overrides of the defaults ([`crate::synthpresets::values`]).
//! The presets are the ones the blocks were voiced with. Names are generic (REQ-SND-052).
//! Container: docs/formats.md §10.

use crate::synthpresets::{Param, PresetDef};

pub const PHOTOVIBE_TYPE: u32 = 60;
pub const ROTARY_TYPE: u32 = 61;
pub const SHIMMER_TYPE: u32 = 62;
pub const HARMONIZER_TYPE: u32 = 63;

pub const PHOTOVIBE: &[Param] = &[
    ("speed", 0.3, 12.0, 2.0),
    ("intensity", 0.0, 1.0, 0.75),
    ("mix", 0.0, 1.0, 0.5),
    ("width", 0.0, 1.0, 0.0),
    ("drive", 0.0, 1.0, 0.25),
    ("level", -12.0, 12.0, 0.0),
];

/// `speed`: 0 slow, 1 fast, 2 brake.
pub const ROTARY: &[Param] = &[
    ("speed", 0.0, 2.0, 0.0),
    ("balance", -1.0, 1.0, 0.0),
    ("drive", 0.0, 1.0, 0.2),
    ("mix", 0.0, 1.0, 1.0),
    ("inertia", 0.5, 2.0, 1.0),
    ("mic_spread", 0.0, 1.0, 0.75),
    ("mic_distance", 0.0, 1.0, 0.35),
];

pub const SHIMMER: &[Param] = &[
    ("mix", 0.0, 1.0, 0.45),
    ("decay", 1.0, 30.0, 8.0),
    ("shimmer", 0.0, 1.0, 0.55),
    ("fifth", 0.0, 1.0, 0.3),
    ("predelay", 0.0, 200.0, 30.0),
    ("damping", 0.0, 1.0, 0.45),
    ("ducking", 0.0, 1.0, 0.4),
    ("detune", 0.0, 25.0, 7.0),
    ("lowcut", 20.0, 500.0, 120.0),
];

/// `key`: 0 C .. 11 B; `scale`: 0 major, 1 minor, 2 dorian, 3 mixolydian, 4 lydian, 5
/// phrygian, 6 harmonic minor, 7 melodic minor; intervals in scale steps; `gate`: 0 off, 1 on.
pub const HARMONIZER: &[Param] = &[
    ("key", 0.0, 11.0, 4.0),
    ("scale", 0.0, 7.0, 1.0),
    ("v1_interval", -7.0, 7.0, 2.0),
    ("v2_interval", -7.0, 7.0, 4.0),
    ("v1_level", -60.0, 6.0, -3.0),
    ("v2_level", -60.0, 6.0, -60.0),
    ("v1_pan", -1.0, 1.0, -0.5),
    ("v2_pan", -1.0, 1.0, 0.5),
    ("v1_detune", -30.0, 30.0, 0.0),
    ("v2_detune", -30.0, 30.0, 0.0),
    ("formant", -7.0, 7.0, 0.0),
    ("glide", 1.0, 200.0, 6.0),
    ("dry_level", -60.0, 6.0, 0.0),
    ("gate", 0.0, 1.0, 1.0),
];

/// Photocell vibe presets: mix 0.5 is the chorus setting, 1 the vibrato; width sends the
/// inverted sweep to the right output.
pub const PHOTOVIBE_PRESETS: &[PresetDef] = &[
    PresetDef {
        name: "Chorus vibe",
        category: "modulation",
        set: &[("speed", 1.7), ("intensity", 0.8), ("drive", 0.35)],
    },
    PresetDef {
        name: "Vibrato",
        category: "modulation",
        set: &[
            ("speed", 5.5),
            ("intensity", 0.65),
            ("mix", 1.0),
            ("drive", 0.2),
        ],
    },
    PresetDef {
        name: "Wide throb",
        category: "modulation",
        set: &[
            ("speed", 0.9),
            ("intensity", 1.0),
            ("width", 1.0),
            ("drive", 0.45),
        ],
    },
    // meant with the expression pedal on speed (0.8 to 7 Hz), which a patch assigns
    PresetDef {
        name: "Pedal ramp",
        category: "modulation",
        set: &[
            ("speed", 0.8),
            ("intensity", 0.85),
            ("width", 0.5),
            ("drive", 0.3),
        ],
    },
    PresetDef {
        name: "Bass vibe",
        category: "bass",
        set: &[
            ("speed", 1.2),
            ("intensity", 0.7),
            ("width", 0.3),
            ("drive", 0.2),
        ],
    },
];

/// Rotary speaker presets (a footswitch or snapshot switches the speed).
pub const ROTARY_PRESETS: &[PresetDef] = &[
    PresetDef {
        name: "Chorale to tremolo",
        category: "modulation",
        set: &[
            ("drive", 0.15),
            ("mic_spread", 0.75),
            ("mic_distance", 0.35),
        ],
    },
    PresetDef {
        name: "Fast driven",
        category: "modulation",
        set: &[
            ("speed", 1.0),
            ("balance", 0.2),
            ("drive", 0.6),
            ("mic_spread", 0.6),
            ("mic_distance", 0.2),
        ],
    },
    PresetDef {
        name: "Wide slow brake",
        category: "modulation",
        set: &[
            ("balance", -0.1),
            ("drive", 0.05),
            ("inertia", 1.4),
            ("mic_spread", 1.0),
            ("mic_distance", 0.65),
        ],
    },
];

/// Shimmer reverb presets: the octave shifters' share of the feedback (shimmer), the fifth's
/// share of it (fifth).
pub const SHIMMER_PRESETS: &[PresetDef] = &[
    PresetDef {
        name: "Cathedral",
        category: "reverb",
        set: &[
            ("decay", 10.0),
            ("shimmer", 0.6),
            ("fifth", 0.2),
            ("predelay", 40.0),
            ("damping", 0.4),
            ("ducking", 0.3),
        ],
    },
    PresetDef {
        name: "Octave halo",
        category: "reverb",
        set: &[
            ("mix", 0.5),
            ("decay", 15.0),
            ("shimmer", 0.85),
            ("fifth", 0.0),
            ("predelay", 60.0),
            ("damping", 0.3),
            ("ducking", 0.6),
            ("detune", 5.0),
        ],
    },
    PresetDef {
        name: "Fifths bloom",
        category: "reverb",
        set: &[
            ("mix", 0.4),
            ("decay", 6.0),
            ("shimmer", 0.65),
            ("fifth", 0.8),
            ("predelay", 20.0),
            ("damping", 0.55),
            ("ducking", 0.2),
            ("detune", 12.0),
        ],
    },
];

/// Harmonizer presets, all in E minor (a patch sets its song's key and scale).
pub const HARMONIZER_PRESETS: &[PresetDef] = &[
    PresetDef {
        name: "Twin lead third",
        category: "pitch",
        set: &[("v1_level", -2.0), ("v1_pan", 0.6)],
    },
    PresetDef {
        name: "Choir third and fifth",
        category: "pitch",
        set: &[
            ("v1_level", -5.0),
            ("v2_level", -7.0),
            ("v1_pan", -0.7),
            ("v2_pan", 0.7),
            ("v1_detune", 7.0),
            ("v2_detune", -7.0),
        ],
    },
    PresetDef {
        name: "Low fourth and octave",
        category: "pitch",
        set: &[
            ("v1_interval", -3.0),
            ("v2_interval", -7.0),
            ("v1_level", -4.0),
            ("v2_level", -6.0),
            ("v1_pan", -0.4),
            ("v2_pan", 0.4),
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synthpresets::values;

    /// Every preset value lies in its parameter's range, and no preset sets a parameter twice.
    // TRLC-LINKS: REQ-SND-343
    #[test]
    fn presets_in_range_with_known_parameters() {
        for (table, ps) in [
            (PHOTOVIBE, PHOTOVIBE_PRESETS),
            (ROTARY, ROTARY_PRESETS),
            (SHIMMER, SHIMMER_PRESETS),
            (HARMONIZER, HARMONIZER_PRESETS),
        ] {
            for p in ps {
                let v = values(table, p);
                assert!(
                    v.iter().zip(table).all(|(x, t)| (t.1..=t.2).contains(x)),
                    "{}",
                    p.name
                );
                let mut seen = std::collections::HashSet::new();
                assert!(
                    p.set.iter().all(|s| seen.insert(s.0)),
                    "{}: set twice",
                    p.name
                );
            }
        }
    }

    /// The tables' defaults lie in their ranges (the firmware's blocks.toml rows).
    // TRLC-LINKS: REQ-SND-343
    #[test]
    fn tables_are_consistent() {
        for t in PHOTOVIBE
            .iter()
            .chain(ROTARY)
            .chain(SHIMMER)
            .chain(HARMONIZER)
        {
            assert!(t.1 < t.2 && (t.1..=t.2).contains(&t.3), "{}", t.0);
        }
    }
}
