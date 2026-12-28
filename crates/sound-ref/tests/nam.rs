// ENGMODEL-OWNER-UNIT: FU-SND-REF
//! NAM inference: weight counts of the trainer presets, JSON round trip, analytic cases.

use sound_ref::act::Act;
use sound_ref::nam::*;

// TRLC-LINKS: REQ-SND-113, REQ-SND-110
#[test]
fn preset_sizes() {
    // weight counts and receptive fields that follow from the presets and the NAM layout
    for p in Preset::ALL {
        let c = p.config();
        c.validate().unwrap();
        let w = WaveNet::random(c.clone(), 1);
        assert_eq!(w.weights().len(), c.num_weights());
        eprintln!(
            "{}: weights {} macs/sample {} act/sample {} rf {}",
            p.name(),
            c.num_weights(),
            c.macs(),
            c.activations(),
            w.receptive_field()
        );
    }
    // standard: 10864 + 2937 weights plus head_scale
    assert_eq!(Preset::Standard.config().num_weights(), 13802);
    assert_eq!(Preset::Standard.config().arrays[0].receptive_field(), 2047);
}

// TRLC-LINKS: REQ-SND-002, REQ-SND-111
#[test]
fn json_round_trip() {
    let w = WaveNet::random(Preset::Feather.config(), 7);
    let m = Model {
        version: "0.5.4".into(),
        sample_rate: Some(48000.0),
        arch: Arch::WaveNet(w.clone()),
    };
    let j = m.to_json();
    let m2 = Model::from_json(&j).unwrap();
    let Arch::WaveNet(w2) = m2.arch else { panic!() };
    assert_eq!(w.weights(), w2.weights());
    let l = Lstm::random(LstmShape::mono(1, 8, false), 3);
    let m = Model {
        version: "0.5.4".into(),
        sample_rate: None,
        arch: Arch::Lstm(l.clone()),
    };
    let Arch::Lstm(l2) = Model::from_json(&m.to_json()).unwrap().arch else {
        panic!()
    };
    assert_eq!(l.weights(), l2.weights());
}

/// A one-layer, one-channel WaveNet with identity-like weights is an explicit FIR plus tanh:
/// check against a hand evaluation.
// TRLC-LINKS: REQ-SND-002
#[test]
fn wavenet_analytic() {
    let cfg = WaveNetCfg {
        arrays: vec![LayerArrayCfg {
            input_size: 1,
            condition_size: 1,
            head_size: 1,
            channels: 1,
            kernel_size: 2,
            dilations: vec![3],
            activation: Act::Tanh,
            gated: false,
            head_bias: true,
        }],
    };
    // rechannel 2.0; conv taps [oldest 0.5, newest 0.25], bias 0.1; mixin 0.3; 1x1 1, b 0;
    // head 1.5, bias -0.2; head_scale 0.5
    let w = [2.0, 0.5, 0.25, 0.1, 0.3, 1.0, 0.0, 1.5, -0.2, 0.5];
    let net = WaveNet::from_weights(cfg, &w).unwrap();
    let mut st = net.state();
    let x: Vec<f32> = (0..10).map(|i| (i as f32 * 0.37).sin()).collect();
    let y = net.process(&mut st, &x, false);
    for t in 0..10 {
        let old = if t >= 3 { 2.0 * x[t - 3] } else { 0.0 };
        let z = 0.5 * old + 0.25 * 2.0 * x[t] + 0.1 + 0.3 * x[t];
        let want = 0.5 * (1.5 * z.tanh() - 0.2);
        assert!((y[t] - want).abs() < 1e-6, "t={} {} {}", t, y[t], want);
    }
}

/// LSTM with one unit against a hand evaluation of the PyTorch cell equations.
// TRLC-LINKS: REQ-SND-002
#[test]
fn lstm_analytic() {
    // W rows i,f,g,o over [x, h]; b; h0; c0; head
    let w = [
        0.5, -0.3, 0.2, 0.4, 1.1, 0.7, -0.6, 0.2, // W
        0.1, 0.2, -0.1, 0.05, // b
        0.0, 0.0, // h0 c0
        1.3, 0.01, // head
    ];
    let l = Lstm::from_weights(LstmShape::mono(1, 1, true), &w).unwrap();
    let mut st = l.state();
    let sg = |v: f32| 1.0 / (1.0 + (-v).exp());
    let (mut h, mut c) = (0f32, 0f32);
    for t in 0..20 {
        let x = (t as f32 * 0.3).cos() * 0.8;
        let i = sg(0.5 * x - 0.3 * h + 0.1);
        let f = sg(0.2 * x + 0.4 * h + 0.2);
        let g = (1.1 * x + 0.7 * h - 0.1).tanh();
        let o = sg(-0.6 * x + 0.2 * h + 0.05);
        c = f * c + i * g;
        h = o * c.tanh();
        let want = 1.3 * h + 0.01 + x;
        let got = l.step(&mut st, x, false);
        assert!((got - want).abs() < 1e-6);
    }
}

/// The DSP activation path stays close to the exact one on a full standard model (the WaveNet
/// tanh `act::tanh_wn` is within 5.6e-5 of tanh; measured here: 1.7e-4 of the peak).
// TRLC-LINKS: REQ-SND-101
// TRLC-LINKS: REQ-SND-002
#[test]
fn dsp_activations_close() {
    let net = WaveNet::random(Preset::Standard.config(), 11);
    let x = sound_ref::rng::test_signal(sound_ref::rng::SignalSpec {
        n: 3000,
        sr: 48000.0,
        seed: 5,
        amp: 0.5,
    });
    let a = net.process(&mut net.state(), &x, false);
    let b = net.process(&mut net.state(), &x, true);
    let e = a
        .iter()
        .zip(&b)
        .map(|(p, q)| (p - q).abs())
        .fold(0f32, f32::max);
    let m = a.iter().fold(0f32, |m, v| m.max(v.abs()));
    eprintln!("dsp vs exact: max err {:e}, peak {}", e, m);
    assert!(e < 1e-3 * m.max(1e-3));
}
