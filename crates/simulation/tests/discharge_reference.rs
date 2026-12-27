//! Independent checks of the discharge clock, observables and energy ledger.
//! Recompute the continuous reference values with
//! `python3 docs/benchmarks/discharge_reference.py`. The Rust tests do not
//! require Python. These are synthetic equivalent circuits with no cell fit.

use electrocad_simulation::{
    demonstration_model, run_until, BatteryPolarizationConfig, Material, RunSummary,
    SimulationConfig, SimulationModel, StopEvent, WireConfig,
};
use electrocad_units::{AmpHours, Celsius, Farads, Meters, Ohms, Seconds, Volts};

fn run(config: &SimulationConfig, horizon_s: f64, dt_s: f64) -> RunSummary {
    let model = SimulationModel::new(config.clone()).unwrap();
    run_until(
        &model,
        model.initial_state(),
        Seconds::new(horizon_s).unwrap(),
        Seconds::new(dt_s).unwrap(),
    )
    .unwrap()
}

fn close(measured: f64, expected: f64, tolerance: f64) {
    assert!(
        (measured - expected).abs() <= tolerance,
        "measured {measured}, expected {expected} ± {tolerance}"
    );
}

fn affine_config() -> SimulationConfig {
    // Demo defaults give 48 V full, 0.08 Ω internal, 40 V and 5% cutoffs,
    // 100% initial SOC, both wires and air at 25 °C, h = 10 W/(m² K).
    let mut cfg = demonstration_model().unwrap().config().clone();
    cfg.battery.empty_voltage = Some(Volts::new(36.0).unwrap());
    cfg.battery.capacity = AmpHours::new(0.1).unwrap();
    cfg.conductors = [WireConfig::from_awg(Material::Copper, 12, Meters::new(10.0).unwrap()); 2];
    cfg.load_resistance = Ohms::new(2.0).unwrap();
    cfg
}

#[test]
fn affine_low_heating_limit_obeys_exponential_discharge_and_integrated_work() {
    let mut cfg = affine_config();
    cfg.battery.capacity = AmpHours::new(0.01).unwrap();
    cfg.battery.initial_soc = 0.8;
    cfg.battery.cutoff_soc = 0.2;
    cfg.battery.cutoff_voltage = Volts::new(30.0).unwrap();
    cfg.conductors = [WireConfig::from_awg(Material::Copper, 0, Meters::new(1.0).unwrap()); 2];
    cfg.load_resistance = Ohms::new(200.0).unwrap();

    // At constant R, U = 36 + 12z and dz/dt = -U/(36 C × R), so U
    // decays exponentially. At <0.24 A, even without cooling each 1 m
    // AWG 0 wire gains <2e-5 K over 104 s. The resulting fractional change
    // in loop resistance is <3e-13. Bounds allow that perturbation, f64
    // roundoff and event localization at ~1e-12 relative time.
    let d = 0.127e-3 * 92_f64.powf(36.0 / 39.0);
    let wire_r = 1.7241e-8 * (1.0 + 5.0 * 0.00393) / (std::f64::consts::PI * d * d / 4.0);
    let total_r = 200.08 + 2.0 * wire_r;
    let tau = 36.0 * total_r / 12.0;
    let expected_cutoff = tau * (45.6_f64 / 38.4).ln();
    let result = run(&cfg, 150.0, 50.0);
    assert!(matches!(
        result.final_state.stop_event(),
        Some(StopEvent::StateOfChargeCutoff { .. })
    ));
    close(result.final_state.time().get(), expected_cutoff, 5e-9);
    for report in result.reports {
        let u = 45.6 * (-report.time.get() / tau).exp();
        let z = (u - 36.0) / 12.0;
        // Chemical work = Q ∫ U(z) dz. Each resistor receives its share
        // of the integrated work, which differs from endpoint power × dt.
        let work = 36.0 * (0.8 - z) * (45.6 + u) / 2.0;
        close(report.state_of_charge, z, 2e-11);
        close(report.battery_open_circuit_voltage.get(), u, 3e-10);
        close(report.current.get(), u / total_r, 2e-12);
        close(report.energy.battery_chemical_decrease.get(), work, 1e-7);
        close(
            report.energy.load_energy.get(),
            work * 200.0 / total_r,
            1e-7,
        );
        close(
            report.energy.battery_internal_heat.get(),
            work * 0.08 / total_r,
            1e-10,
        );
        close(report.energy_residual.get(), 0.0, 1e-9);
    }
}

#[test]
fn affine_voltage_cutoff_and_energy_converge_to_continuous_electrothermal_solution() {
    let cfg = affine_config();
    let mut previous_error = f64::INFINITY;
    for dt in [1.0, 0.5, 0.25, 0.125] {
        let result = run(&cfg, 20.0, dt);
        let mut previous_soc = 1.0;
        for report in &result.reports {
            // Exact chemical store identity from the independently observed
            // SOC. The 1e-8 J bound permits roundoff from subtracting close
            // SOC values, thermal iterations and interpolation at cutoff.
            let soc = report.state_of_charge;
            let work = 360.0 * (previous_soc - soc) * (36.0 + 6.0 * (previous_soc + soc));
            close(
                report.interval_energy.battery_chemical_decrease.get(),
                work,
                1e-8,
            );
            close(report.interval_energy.residual().unwrap().get(), 0.0, 1e-8);
            close(report.energy_residual.get(), 0.0, 1e-8);
            previous_soc = soc;
        }
        let end = result.reports.last().unwrap();
        assert!(matches!(
            end.stop_event,
            Some(StopEvent::VoltageCutoff { .. })
        ));
        let time_error = (end.time.get() - 9.5156328413339).abs();
        let temperature_error = (end.conductor_temperatures[0].get() - 26.8212213764118).abs();
        let load_error = (end.energy.load_energy.get() - 7960.08418268995).abs();
        eprintln!(
            "affine dt={dt} s, abs time error={time_error:e} s, abs temperature error={temperature_error:e} K, abs load error={load_error:e} J, residual={:e} J",
            end.energy_residual.get()
        );
        // DOP853 with rtol = atol = 1e-13. A step halving should at
        // least halve the time error despite a shortened final interval.
        // At 0.125 s require sub-ppm cutoff and energy errors, allowing
        // finite-step averaging of resistance and Joule heat.
        assert!(time_error < 0.5 * previous_error);
        previous_error = time_error;
        close(end.battery_terminal_voltage.get(), 40.0, 1e-9);
        if dt == 0.125 {
            assert!(time_error < 5e-6);
            assert!(temperature_error < 1e-5);
            assert!(load_error < 0.005);
            close(end.current.get(), 18.9842697624062, 1e-6);
            close(end.state_of_charge, 0.459895131749375, 1e-7);
            close(
                end.energy.battery_internal_heat.get(),
                318.403367307598,
                0.0003,
            );
            close(end.energy.wire_stored_heat.get(), 412.605460628512, 0.003);
            close(
                end.energy.wire_heat_to_ambient.get(),
                11.8184523354169,
                0.003,
            );
        }
    }
}

#[test]
fn cooling_cutoff_is_an_endpoint_event_and_converges_to_temperature_quadrature() {
    let mut cfg = demonstration_model().unwrap().config().clone();
    cfg.battery.internal_resistance = Ohms::new(2.0).unwrap();
    cfg.battery.cutoff_voltage = Volts::new(42.0).unwrap();
    cfg.load_resistance = Ohms::new(1.0).unwrap();
    cfg.conductors = [WireConfig::from_awg(Material::Copper, 22, Meters::new(100.0).unwrap()); 2];
    cfg.initial_wire_temperatures = [Celsius::new(190.0).unwrap(); 2];

    let mut previous_error = f64::INFINITY;
    for dt in [1000.0, 4.0, 2.0, 1.0, 0.5] {
        let result = run(&cfg, 1000.0, dt);
        let end = result.reports.last().unwrap();
        assert!(matches!(
            end.stop_event,
            Some(StopEvent::VoltageCutoff { .. })
        ));
        // At cutoff, I = (48 - 42)/2 = 3 A, Rwire = (42/3 - 1)/2 = 6.5 Ω.
        // Inverting the AWG 22 copper law fixes *endpoint* T exactly,
        // even for a coarse step. Bounds allow bisection rounding.
        close(end.current.get(), 3.0, 1e-9);
        close(end.conductor_resistances[0].get(), 6.5, 1e-9);
        close(end.conductor_temperatures[0].get(), 77.8345951334617, 1e-7);
        let error = (end.time.get() - 93.2374254782005).abs();
        eprintln!("cooling dt={dt} s, abs time error={error:e} s");
        // The quadrature reference integrates dt/dT from 190 °C to cutoff.
        // Require at least first-order reduction and 10 ppm final accuracy
        // on the thermal timescale, allowing finite-step power averaging.
        assert!(error < 0.5 * previous_error);
        previous_error = error;
    }
    assert!(previous_error < 9e-4);
}

#[test]
fn dissimilar_wires_stop_at_first_voltage_crossing_before_recovery() {
    let mut cfg = demonstration_model().unwrap().config().clone();
    cfg.battery.internal_resistance = Ohms::new(30.0).unwrap();
    cfg.battery.cutoff_voltage = Volts::new(16.2).unwrap();
    cfg.load_resistance = Ohms::new(2.0).unwrap();
    cfg.conductors = [
        WireConfig::from_awg(Material::Copper, 22, Meters::new(100.0).unwrap()),
        WireConfig::from_awg(Material::Copper, 12, Meters::new(1000.0).unwrap()),
    ];
    cfg.ambient_temperature = Celsius::new(95.0).unwrap();
    cfg.initial_wire_temperatures = [Celsius::new(190.0).unwrap(), Celsius::ZERO];

    // Cooling of the thinner wire initially dominates warming of the
    // thicker one. DOP853 finds 16.2 V at 19.297686 s and (if the circuit
    // remained connected) again at 270.117692 s. The full 1000 s bracket
    // has *both* endpoints above cutoff. Allow 0.004 s for one averaged
    // thermal step to the event, tightening to 1 ppm at 1 s resolution.
    for (dt, tolerance) in [(1000.0, 0.004), (1.0, 1.9e-5)] {
        let result = run(&cfg, 1000.0, dt);
        let end = result.reports.last().unwrap();
        assert!(matches!(
            end.stop_event,
            Some(StopEvent::VoltageCutoff { .. })
        ));
        close(end.time.get(), 19.2976857341308, tolerance);
        close(end.battery_terminal_voltage.get(), 16.2, 1e-9);
        // Heat flows in from ambient. A 1e-7 J bound allows roundoff
        // on competing thermal terms of order 1e5 J.
        assert!(end.energy.wire_heat_to_ambient.get() < 0.0);
        close(end.energy_residual.get(), 0.0, 1e-7);
    }
}

#[test]
fn early_soc_cutoff_precedes_invalid_post_discharge_temperature() {
    let mut cfg = demonstration_model().unwrap().config().clone();
    cfg.load_resistance = Ohms::new(0.5).unwrap();
    cfg.battery.capacity = AmpHours::new(0.01).unwrap();
    cfg.battery.cutoff_voltage = Volts::ZERO;
    let result = run(&cfg, 1000.0, 1000.0);
    assert!(matches!(
        result.final_state.stop_event(),
        Some(StopEvent::StateOfChargeCutoff { .. })
    ));
    // DOP853 with continuous resistance feedback. Allow 1 ppm time and
    // 10 ppm temperature-rise errors for one averaged heating step. Flat
    // OCV fixes total work to 48 V × 36 C × 0.95 to bisection accuracy.
    let end = result.reports.last().unwrap();
    close(end.time.get(), 0.428429685671247, 4e-7);
    close(
        end.conductor_temperatures[0].get(),
        26.2820921546044,
        1.3e-5,
    );
    close(end.energy.battery_chemical_decrease.get(), 1641.6, 1e-7);
    close(end.energy_residual.get(), 0.0, 1e-8);

    // Repeat with an initially relaxed parallel RC branch. DOP853 finds
    // 0.4314671 s. The same averaging tolerances apply. A 5e-7 J allowance
    // on chemical work covers 1e-10 s localization uncertainty at about 4 kW.
    cfg.battery.polarization = Some(BatteryPolarizationConfig {
        resistance: Ohms::new(0.2).unwrap(),
        capacitance: Farads::new(50.0).unwrap(),
    });
    // A single step to cutoff freezes wire resistance during polarization,
    // giving a 1.26 ppm capacitor-energy error despite charge conservation.
    // Require at least first-order error reduction as steps are halved
    // and <1 ppm error once the transient is resolved by multiple steps.
    let reference_j = 11.2030637435652;
    let mut previous_error = f64::INFINITY;
    for dt in [100.0, 0.2, 0.1, 0.05] {
        let result = run(&cfg, 100.0, dt);
        let end = result.reports.last().unwrap();
        assert!(matches!(
            end.stop_event,
            Some(StopEvent::StateOfChargeCutoff { .. })
        ));
        close(end.time.get(), 0.431467100616885, 4e-7);
        close(
            end.conductor_temperatures[0].get(),
            26.2730476048604,
            1.3e-5,
        );
        close(end.energy.battery_chemical_decrease.get(), 1641.6, 5e-7);
        close(end.energy_residual.get(), 0.0, 1e-8);
        let stored = end.energy.battery_polarization_stored_energy_change.get();
        let error = (stored - reference_j).abs();
        eprintln!(
            "polarization dt={dt} s, abs capacitor energy error={error:e} J, residual={:e} J",
            end.energy_residual.get()
        );
        assert!(error < previous_error * 0.5);
        previous_error = error;
        if dt <= 0.2 {
            assert!(error < reference_j * 1e-6);
        }
    }
}
