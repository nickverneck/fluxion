//! Independent references for geometry-dependent M, Faraday's law, Lenz's
//! law and a loaded secondary. See docs/benchmarks/coupled_reference.py.
use electrocad_circuit::{LinearRlcCircuit, NodeId};
use electrocad_electromagnetics::mutual::RoundLoop;
use electrocad_units::{Amps, Henries, Meters, Ohms, Seconds, Volts};

fn ring(z: f64) -> RoundLoop {
    RoundLoop {
        z: Meters::new(z).unwrap(),
        radius: Meters::new(0.1).unwrap(),
        wire_radius: Meters::new(0.001).unwrap(),
    }
}

#[test]
fn neumann_refines_to_maxwell_coaxial_elliptic_integrals() {
    let (p, s) = (ring(0.), ring(0.05));
    // Thin-wire formula evaluated separately, only roundoff allowed.
    assert!((p.self_inductance().unwrap().get() / 6.201015979965102e-7 - 1.).abs() < 1e-14);
    // Maxwell's formula for m = 16/17, SciPy ellipk(m), ellipe(m).
    let reference = 1.1126108933750631e-7;
    let mut previous = None;
    for n in [64, 128, 256, 512] {
        let m = p.mutual_inductance(s, n).unwrap().get();
        let error = (m / reference - 1.).abs();
        println!("segments={n}, M={m} H, relative error={error:e}");
        assert!((s.mutual_inductance(p, n).unwrap().get() / m - 1.).abs() < 1e-13);
        if let Some(old) = previous {
            // Smooth separated loops give second order chord errors.
            assert!((3.9..4.1).contains(&(old / error)));
        }
        previous = Some(error);
    }
    assert!(previous.unwrap() < 1.2e-5);
    assert!(p.mutual_inductance(ring(0.1), 512).unwrap().get() < reference);
    assert!(p.mutual_inductance(ring(0.002), 512).is_err());
}

fn pair(r2: f64) -> LinearRlcCircuit {
    let mut c = LinearRlcCircuit::new();
    let source = c.add_node("source").unwrap();
    let primary = c.add_node("primary").unwrap();
    let secondary = c.add_node("secondary").unwrap();
    let g = NodeId::ground();
    c.add_voltage_source("drive", source.clone(), g.clone(), Volts::new(2.).unwrap())
        .unwrap();
    c.add_resistor("R", source, primary.clone(), Ohms::new(2.).unwrap())
        .unwrap();
    c.add_resistor("load", secondary.clone(), g.clone(), Ohms::new(r2).unwrap())
        .unwrap();
    for (name, node) in [("p", primary), ("s", secondary)] {
        c.add_inductor(
            name,
            node,
            g.clone(),
            Henries::new(0.01).unwrap(),
            Amps::ZERO,
        )
        .unwrap();
    }
    c
}

#[test]
fn coupled_modes_faraday_sign_and_load_work_close_at_every_step() {
    // Equal 10 mH, 2 Ω loops. i_p ± i_s obey scalar RL equations with
    // L±M. Check against the discrete BE solution to isolate stamping and
    // energy errors from time truncation. Allow ~100 ulps per step.
    let h = 0.0001;
    for m in [0.006, -0.006, 0.] {
        let mut c = pair(2.);
        c.couple_inductors("p", "s", Henries::new(m).unwrap())
            .unwrap();
        let samples = c.run_backward_euler(Seconds::new(h).unwrap(), 200).unwrap();
        let (mut old_p, mut old_s) = (0., 0.);
        let mut work = 0.;
        for (n, sample) in samples.iter().enumerate() {
            let mode = |l: f64| 1. - (1. + 2. * h / l).powi(-(n as i32 + 1));
            let (a, b) = (mode(0.01 + m), mode(0.01 - m));
            let i = sample.inductor_current("p").unwrap().get();
            let j = sample.inductor_current("s").unwrap().get();
            assert!((i - 0.5 * (a + b)).abs() < 1e-13);
            assert!((j - 0.5 * (a - b)).abs() < 1e-13);
            let fp = sample.flux_linkage("p").unwrap().get();
            let fs = sample.flux_linkage("s").unwrap().get();
            assert!(((fp - old_p) / h - (2. - 2. * i)).abs() < 1e-12);
            assert!(((fs - old_s) / h + 2. * j).abs() < 1e-12);
            (old_p, old_s) = (fp, fs);
            assert!(m * j <= 0.);
            let energy = sample.total_inductor_energy().get();
            assert!(energy >= 0.);
            assert!((energy - 0.005 * (i * i + j * j) - m * i * j).abs() < 1e-15);
            let e = sample.energy_balance();
            assert!(e.backward_euler_numerical_dissipation().get() >= 0.);
            assert!(e.residual().get().abs() < 1e-15);
            work += 2. * j * j * h;
        }
        assert_eq!(work > 0., m != 0.);
    }
}

#[test]
fn loaded_secondary_changes_primary_and_nonpassive_pairs_are_rejected() {
    let mut c = pair(2.);
    for (x, y, m) in [
        ("p", "p", 0.001),
        ("p", "R", 0.001),
        ("p", "s", 0.01),
        ("p", "s", -0.011),
    ] {
        assert!(c.couple_inductors(x, y, Henries::new(m).unwrap()).is_err());
    }
    let m = Henries::new(0.006).unwrap();
    c.couple_inductors("p", "s", m).unwrap();
    assert!(c.couple_inductors("s", "p", m).is_err());
    let current = |r| {
        let mut c = pair(r);
        c.couple_inductors("p", "s", m).unwrap();
        c.run_backward_euler(Seconds::new(0.0001).unwrap(), 10)
            .unwrap()[9]
            .inductor_current("p")
            .unwrap()
            .get()
    };
    // At 1 ms the low secondary resistance permits stronger opposing
    // flux, reducing the apparent primary inductance during turn-on.
    assert!(current(2.) > current(200.));
}
