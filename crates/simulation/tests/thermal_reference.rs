//! Symmetric, bare AWG 12 copper wires, fixed air at 25 °C, initially 25 °C,
//! 48 V flat OCV source with 0.08 Ω series resistance and a 2 Ω load.
use electrocad_simulation::{demonstration_model, run_until, RunSummary, SimulationModel};
use electrocad_units::{AmpHours, Meters, Ohms, Seconds, WattsPerSquareMeterKelvin};
use std::f64::consts::PI;

fn run(length_m: f64, h: f64, duration_s: f64, step_s: f64) -> RunSummary {
    let mut config = demonstration_model().unwrap().config().clone();
    config.battery.capacity = AmpHours::new(250.0).unwrap();
    config.load_resistance = Ohms::new(2.0).unwrap();
    config.convection_coefficient = WattsPerSquareMeterKelvin::new(h).unwrap();
    for wire in &mut config.conductors {
        wire.length = Meters::new(length_m).unwrap();
    }
    let model = SimulationModel::new(config).unwrap();
    let run = run_until(
        &model,
        model.initial_state(),
        Seconds::new(duration_s).unwrap(),
        Seconds::new(step_s).unwrap(),
    )
    .unwrap();
    assert_eq!(run.final_state.time().get(), duration_s);
    assert!(run.final_state.stop_event().is_none());
    for step in &run.reports {
        // Allow sub-nJ roundoff and 1e-11 of chemical throughput for
        // accumulation and the 1e-12 fixed-point termination criterion.
        let bound_j = 1e-9 + 1e-11 * step.energy.battery_chemical_decrease.get();
        assert!(step.energy_residual.get().abs() <= bound_j);
    }
    run
}

#[test]
fn near_zero_convection_retains_joule_heat_and_resolves_small_air_transfer() {
    // hA Δt/C ≈ 3.4e-17. Each wire should follow the same linear ramp as
    // the adiabatic frozen-power step to much less than a temperature ULP.
    let adiabatic = run(2.0, 0.0, 60.0, 60.0);
    let near = run(2.0, 1e-15, 60.0, 60.0);
    let step = &near.reports[0];
    let rise = step.conductor_temperatures[0].get() - 25.0;
    let d_m = 0.000127 * 92_f64.powf(24.0 / 39.0);
    let capacity = 8890.0 * 385.1 * PI * d_m.powi(2) / 4.0 * 2.0;
    let expected_air_j = 2.0 * 1e-15 * PI * d_m * 2.0 * (rise / 2.0) * 60.0;
    // Allow 1e-12 K and 1e-13 relative for f64 rounding in AWG and
    // temperature arithmetic. Even the very small air transfer is signed.
    assert!(rise > 0.0);
    assert!((rise - (adiabatic.reports[0].conductor_temperatures[0].get() - 25.0)).abs() < 1e-12);
    assert!((step.conductor_average_temperatures[0].get() - 25.0 - rise / 2.0).abs() < 1e-12);
    assert!((step.energy.wire_stored_heat.get() / (2.0 * capacity * rise) - 1.0).abs() < 1e-13);
    assert!((step.energy.wire_heat_to_ambient.get() / expected_air_j - 1.0).abs() < 1e-13);
}

#[test]
fn coupled_heating_converges_to_the_continuous_transient_and_steady_state() {
    // Independent scalar ODE for two identical 10 m wires, h = 10 W/(m² K).
    // Reproduce T(100) in Python with SciPy 1.18.1, using SI values:
    //   from math import pi
    //   from scipy.integrate import solve_ivp
    //   d = 0.000127 * 92**(24/39)
    //   A = pi*d*d/4
    //   R = lambda T: 1.7241e-8*10/A * (1 + 0.00393*(T-20))
    //   P = lambda T: (48/(2.08+2*R(T)))**2*R(T) - 10*pi*d*10*(T-25)
    //   rhs = lambda t,T: P(T)/(8890*385.1*A*10)
    //   solve_ivp(rhs,(0,100),[25.],method='DOP853',rtol=1e-13,atol=1e-13).y[0,-1]
    let reference_c = 42.865_918_498_713_41;
    let mut errors = Vec::new();
    for dt_s in [20.0, 10.0, 5.0, 2.5] {
        let run = run(10.0, 10.0, 100.0, dt_s);
        let t_c = run.final_state.wire_temperatures()[0].get();
        let error_k = (t_c - reference_c).abs();
        println!("dt={dt_s} s, T(100 s)={t_c} °C, error={error_k:e} K");
        errors.push(error_k);
    }
    // Time-averaged power has second-order global error in this smooth
    // regime. Allow 10% around the expected factor four per halving and
    // require a final error below 30 µK, well above reference roundoff.
    for pair in errors.windows(2) {
        assert!((3.6..4.4).contains(&(pair[0] / pair[1])));
    }
    assert!(errors[3] < 3e-5);

    // At equilibrium, Joule heating equals convection for each wire.
    // Independently bracket P(T) = 0 over the copper profile.
    let d_m = 0.000127 * 92_f64.powf(24.0 / 39.0);
    let net_power = |t_c: f64| {
        let r = 1.7241e-8 * 10.0 / (PI * d_m.powi(2) / 4.0) * (1.0 + 0.00393 * (t_c - 20.0));
        (48.0 / (2.08 + 2.0 * r)).powi(2) * r - 10.0 * PI * d_m * 10.0 * (t_c - 25.0)
    };
    let (mut low, mut high) = (25.0, 200.0);
    assert!(net_power(low) > 0.0 && net_power(high) < 0.0);
    for _ in 0..60 {
        let mid = (low + high) / 2.0;
        if net_power(mid) > 0.0 {
            low = mid;
        } else {
            high = mid;
        }
    }
    let long = run(10.0, 10.0, 7200.0, 20.0);
    let t_c = long.final_state.wire_temperatures()[0].get();
    let residual_j = long.final_state.energy().residual().unwrap().get();
    println!("T(7200 s)={t_c} °C, equilibrium={high} °C, energy residual={residual_j:e} J");
    // >30 effective thermal time constants, so 1e-9 K covers the
    // remaining exponential transient and iterative/roundoff error.
    assert!((t_c - high).abs() < 1e-9);
}
