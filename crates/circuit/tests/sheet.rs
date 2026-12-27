use electrocad_circuit::sheet::{Domain, Sheet};
use electrocad_units::{FaradsPerMeter, Meters, Seconds, SiemensPerMeter, Volts};
use std::f64::consts::PI;

fn sheet(nx: usize, ny: usize) -> Sheet {
    Sheet {
        cells: [nx, ny],
        width: Meters::new(0.1).unwrap(),
        height: Meters::new(0.1).unwrap(),
        domain: Domain::Planar {
            thickness: Meters::new(0.01).unwrap(),
        },
        permittivity: FaradsPerMeter::new(2e-11).unwrap(),
        conductivity: SiemensPerMeter::new(1e-9).unwrap(),
    }
}

#[test]
fn constant_gradient_and_dielectric_discharge_return_stored_energy() {
    let mut domain = sheet(12, 8);
    domain.conductivity = SiemensPerMeter::ZERO;
    let solution = domain
        .solve(|x, _| Volts::new(10. * x.get()).unwrap())
        .unwrap();
    // V = 10 x. E = −10 x-hat V/m and W = ε volume |E|²/2.
    // 1e−12 relative allows sparse solve rounding and differencing.
    let cell = solution.cell(6, 4, 1.).unwrap();
    assert!((cell.electric[0].get() + 10.).abs() < 1e-11);
    assert!(cell.electric[1].get().abs() < 1e-11);
    let interval = solution.ramp(1., 0., Seconds::new(1.).unwrap()).unwrap();
    assert!((interval.boundary_work.get() / 1e-13 + 1.).abs() < 1e-12);
    assert_eq!(interval.joule_heat.get(), 0.);
    assert!(interval.normalized_residual < 1e-12);
    assert!(solution.cell(12, 0, 1.).is_err());
    assert!(solution.ramp(0., 1., Seconds::ZERO).is_err());
    assert!(sheet(0, 1).solve(|_, _| Volts::ZERO).is_err());
}

#[test]
fn sine_boundary_refines_to_harmonic_solution_and_integrated_energy() {
    // V = sin(πx/a) sinh(πy/a) / sinh π. Green's identity gives the
    // integrated gradient square from the top boundary alone.
    let integral = 0.01 * PI / 2. / PI.tanh();
    let mut previous = None;
    for n in [8, 16, 32, 64] {
        let domain = sheet(n, n);
        let solution = domain
            .solve(|x, y| {
                if y == domain.height && x < domain.width {
                    Volts::new((PI * x.get() / 0.1).sin()).unwrap()
                } else {
                    Volts::ZERO
                }
            })
            .unwrap();
        let mut peak = 0_f64;
        for (i, v) in solution.nodes().iter().enumerate() {
            let x = PI * (i % (n + 1)) as f64 / n as f64;
            let y = PI * (i / (n + 1)) as f64 / n as f64;
            peak = peak.max((v.get() - x.sin() * y.sinh() / PI.sinh()).abs());
        }
        let step = solution.ramp(0., 1., Seconds::new(1.).unwrap()).unwrap();
        let errors = [
            peak,
            (step.end_field_energy.get() / (1e-11 * integral) - 1.).abs(),
            (step.joule_heat.get() / (1e-9 * integral / 3.) - 1.).abs(),
        ];
        println!("n={n} node V, relative storage and heat errors {errors:?}");
        if let Some(last) = previous {
            for (a, b) in std::iter::zip(last, errors) {
                // Smooth second order stencil, with coarser-grid variation.
                assert!((3.5..4.5).contains(&(a / b)));
            }
        }
        previous = Some(errors);
        assert!(step.normalized_residual < 1e-11);
    }
    let [v, w, q] = previous.unwrap();
    assert!(v < 1e-4 && w < 5e-4 && q < 5e-4);
}

#[test]
fn annular_field_and_energy_converge_to_coaxial_capacitor() {
    let mut previous = None;
    for n in [8, 16, 32, 64] {
        let mut domain = sheet(n, n);
        domain.domain = Domain::Annular {
            inner_radius: Meters::new(0.1).unwrap(),
        };
        let solution = domain
            .solve(|r, _| Volts::new((0.2 / r.get()).ln() / 2_f64.ln()).unwrap())
            .unwrap();
        let mut error = 0_f64;
        for x in 0..n {
            let field = solution.cell(x, n / 2, 1.).unwrap();
            let r = field.center[0].get();
            let exact = 1. / (r * 2_f64.ln());
            error = error.max((field.electric[0].get() / exact - 1.).abs());
        }
        let interval = solution.ramp(0., 1., Seconds::new(1.).unwrap()).unwrap();
        // W = ½ C V², C = 2πε length/ln(b/a). Second-order cylindrical
        // face weights should reduce both errors about fourfold.
        let expected = PI * 0.1 * 2e-11 / 2_f64.ln();
        let energy = (interval.field_change.get() / expected - 1.).abs();
        println!("coax n={n} relative errors E={error:e} W={energy:e}");
        if let Some((e, w)) = previous {
            assert!((3.2..4.8).contains(&(e / error)));
            assert!((3.2..4.8).contains(&(w / energy)));
        }
        assert!(interval.normalized_residual < 1e-11);
        previous = Some((error, energy));
    }
}
