//! Independent switched RC recurrence. One farad sees 0.9 Ω throughout
//! with Thevenin drive alternating between 9 and 1 volts.
use electrocad_circuit::{
    AdaptiveBackwardEulerOptions, LinearRlcCircuit, NodeId, ResistanceSwitch,
};
use electrocad_units::{Amps, Farads, Ohms, Seconds, Volts};

fn s(t: f64) -> Seconds {
    Seconds::new(t).unwrap()
}

fn circuit() -> LinearRlcCircuit {
    let mut model = LinearRlcCircuit::new();
    let v = model.add_node("supply").unwrap();
    let port = model.add_node("port").unwrap();
    let ground = NodeId::ground();
    model
        .add_voltage_source(
            "source",
            v.clone(),
            ground.clone(),
            Volts::new(10.).unwrap(),
        )
        .unwrap();
    model
        .add_resistor("high", v, port.clone(), Ohms::new(1.).unwrap())
        .unwrap();
    model
        .add_resistor("low", port.clone(), ground.clone(), Ohms::new(9.).unwrap())
        .unwrap();
    model
        .add_capacitor("cap", port, ground, Farads::new(1.).unwrap(), Volts::ZERO)
        .unwrap();
    model
}

fn event(t: f64, name: &str, r: f64) -> ResistanceSwitch<'_> {
    ResistanceSwitch {
        time: s(t),
        resistor: name,
        resistance: Ohms::new(r).unwrap(),
    }
}

fn options() -> AdaptiveBackwardEulerOptions {
    AdaptiveBackwardEulerOptions::new(
        s(0.5),
        s(1e-7),
        s(0.5),
        Volts::new(1e-4).unwrap(),
        Amps::new(1e-4).unwrap(),
        1e-4,
        24,
    )
    .unwrap()
}

#[test]
fn events_clip_trials_preserve_voltage_and_switch_dissipation_together() {
    let model = circuit();
    let events = [
        event(0.357, "high", 9.),
        event(0.357, "low", 1.),
        event(0.817, "low", 9.),
        event(0.817, "high", 1.),
    ];
    let run = || {
        model
            .run_adaptive_backward_euler_with_switches(s(1.), options(), &events)
            .unwrap()
    };
    let samples = run();
    // The initial 0.357 s trial exceeds tolerance and is retried. Neither
    // rejection nor replay may advance an event or mutate the design.
    assert!(samples[1].time().get() < 0.357);
    assert_eq!(run(), samples);
    for t in [0.357, 0.817, 1.] {
        assert_eq!(samples.iter().filter(|x| x.time() == s(t)).count(), 1);
    }
    let (mut previous, mut voltage) = (0., 0.);
    for sample in samples {
        let t = sample.time().get();
        let h = t - previous;
        assert!(h > 0.);
        let (hi, lo, drive) = if t > 0.357 && t <= 0.817 {
            (9., 1., 1.)
        } else {
            (1., 9., 9.)
        };
        let next = (voltage + drive * h / 0.9) / (1. + h / 0.9);
        let e = *sample.energy_balance();
        // Direct KCL and BE identities. 1e-12 allows accumulated f64
        // rounding of ~100 small solves at the 10 V and 100 J scales.
        assert!((sample.capacitor_voltage("cap").unwrap().get() - next).abs() < 1e-12);
        let heat = h * ((10. - next).powi(2) / hi + next * next / lo);
        assert!((e.resistor_energy_dissipated().get() - heat).abs() < 1e-12);
        assert!((e.source_energy_delivered().get() - h * 10. * (10. - next) / hi).abs() < 1e-12);
        assert!(
            (e.backward_euler_numerical_dissipation().get() - 0.5 * (next - voltage).powi(2)).abs()
                < 1e-12
        );
        assert!(e.residual().get().abs() < 1e-12 && e.normalized_residual() < 1e-12);
        previous = t;
        voltage = next;
    }
}

#[test]
fn rejects_invalid_events_before_stepping() {
    let model = circuit();
    let change = event(0.5, "high", 9.);
    for events in [
        vec![change, change],
        vec![change, event(0.2, "low", 1.)],
        vec![event(0., "high", 1.)],
        vec![event(1., "low", 1.)],
        vec![event(0.5, "cap", 1.)],
        vec![event(0.5, "high", 0.)],
        vec![event(0.5, "high", f64::from_bits(1))],
    ] {
        assert!(model
            .run_adaptive_backward_euler_with_switches(s(1.), options(), &events)
            .is_err());
    }
}
