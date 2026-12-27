//! PM motor and generator power and impulse identities. Recompute the
//! reference states with python3 docs/benchmarks/drive_reference.py.
#[path = "../examples/drive/design.rs"]
mod design;
use design::design;
use electrocad_simulation::StopEvent;
use electrocad_units::{Seconds, Volts};

fn sec(t: f64) -> Seconds {
    Seconds::new(t).unwrap()
}

#[test]
fn shaft_load_and_generator_reaction_change_speed_current_and_soc() {
    let run = |load, rl| {
        let drive = design(load, rl).unwrap();
        let reports = drive.run(sec(5.), sec(0.001)).unwrap();
        let mut old_speed = 0.;
        for r in &reports {
            let state = r.state;
            let e = r.energy;
            let w = state.speed.get();
            // Independent identities on a ~1 kJ run with 5000 additions
            // and small temperature differences multiplied by 1000 J/K.
            // Permit 10 nJ on accumulated work and 0.1 nJ per interval.
            assert!(r.interval.residual().unwrap().get().abs() < 1e-10);
            assert!(e.residual().unwrap().get().abs() < 1e-8);
            assert!(e.normalized_residual().unwrap() < 1e-9);
            let useful =
                e.mechanical_output.get() + e.friction_heat.get() + e.generator_conversion.get();
            assert!((e.motor_conversion.get() - useful - 0.001 * w * w).abs() < 1e-8);
            let chem = 7200. * (0.9 - state.soc) * (20. + 2. * (0.9 + state.soc));
            assert!((chem - e.chemical.get()).abs() < 1e-8);
            if let Some(g) = state.generator {
                let j = g.current.get();
                let generated = e.generator_heat.get() + e.generator_output.get() + 0.004 * j * j;
                assert!((e.generator_conversion.get() - generated).abs() < 1e-8);
                assert!((g.opposing_torque.get() * w - g.emf.get() * j).abs() < 1e-12);
            }
            assert!((w * r.torque.get() - state.current.get() * r.back_emf.get()).abs() < 1e-12);
            let mid_speed = 0.5 * (w + old_speed);
            assert!(
                (r.interval.kinetic_change.get() - 0.002 * mid_speed * (w - old_speed)).abs()
                    < 1e-12
            );
            old_speed = w;
        }
        *reports.last().unwrap()
    };
    let free = run(0., None);
    let loaded = run(0.002, None);
    let chain = run(0., Some(2.));
    let light = run(0., Some(10.));
    for (a, b) in [(loaded, free), (chain, light)] {
        assert!(a.state.speed < b.state.speed);
        assert!(a.state.current > b.state.current);
        assert!(a.state.soc < b.state.soc);
        assert!(a.state.temperatures[2] > b.state.temperatures[2]);
    }
    assert!(
        chain.state.generator.unwrap().opposing_torque
            > light.state.generator.unwrap().opposing_torque
    );
    // At 5 s the fast transient has decayed. Allow 1e-5 rad/s and 0.1 mJ
    // for the remaining midpoint discretization and printed reference digits.
    assert!((loaded.state.speed.get() - 188.88983689).abs() < 1e-5);
    assert!((loaded.energy.mechanical_output.get() - 344.74722844).abs() < 1e-4);
    assert!((chain.state.speed.get() - 180.69146336).abs() < 1e-5);
    assert!((chain.energy.generator_output.get() - 348.76241297).abs() < 1e-4);
}

#[test]
fn first_terminal_cutoff_reintegrates_a_shortened_step() {
    let mut drive = design(0.002, None).unwrap();
    drive.battery.cutoff_voltage = Volts::new(23.5).unwrap();
    let reports = drive.run(sec(1.), sec(0.001)).unwrap();
    let first = reports[0];
    // 0.1 V of sag at ~200 V/s. A 1 ps bracket allows 1 nV including
    // rounding. No later energy may leak into the shortened interval.
    assert_eq!(reports.len(), 1);
    assert!(matches!(first.stop, Some(StopEvent::VoltageCutoff { .. })));
    assert!((first.terminal.get() - 23.5).abs() < 1e-9);
    assert!(first.elapsed.get() < 0.001);
    assert!(first.energy.residual().unwrap().get().abs() < 1e-10);
}

#[test]
fn empty_reservoir_never_spends_negative_charge() {
    let mut drive = design(0., None).unwrap();
    drive.battery.capacity = electrocad_units::AmpHours::new(1e-7).unwrap();
    drive.battery.cutoff_soc = 0.;
    let reports = drive.run(sec(1.), sec(0.001)).unwrap();
    let last = reports.last().unwrap();
    assert!(matches!(
        last.stop,
        Some(StopEvent::StateOfChargeCutoff { .. })
    ));
    // Lower side of the bracket may retain at most 1e-13 of capacity.
    // Chemical work is the affine voltage integral, tolerance 1e-14 J
    // includes that remainder and roundoff on a 7 mJ discharge.
    assert!((0.0..=1e-13).contains(&last.state.soc));
    assert!((last.energy.chemical.get() - 0.00036 * 0.9 * 21.8).abs() < 1e-14);
}
