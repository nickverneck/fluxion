//! Experiment 2. Hold both 2 m AWG 0 copper wires at 26 °C by choosing
//! h so that I²R = hS(26 − 25). The 48 V flat source then heats its own
//! lumped thermal node at constant power, giving an exact transient.
use electrocad_simulation::electrothermal::{run_electrothermal, ThermalBoundary, WireBoundary};
use electrocad_simulation::{demonstration_model, SimulationModel, StopEvent};
use electrocad_units::{
    Celsius, JoulesPerKelvin, Ohms, Seconds, Volts, WattsPerKelvin, WattsPerMeterKelvin,
    WattsPerSquareMeterKelvin,
};
use std::f64::consts::PI;

fn fixture(cutoff_v: f64) -> (SimulationModel, f64) {
    let d = 0.000127 * 92_f64.powf(36.0 / 39.0);
    let r = 1.7241e-8 * 2.0 / (PI * d * d / 4.0) * (1.0 + 0.00393 * 6.0);
    let i = 48.0 / (12.0 + 2.0 * r);
    let mut config = demonstration_model().unwrap().config().clone();
    config.battery.internal_resistance = Ohms::new(2.0).unwrap();
    config.battery.cutoff_voltage = Volts::new(cutoff_v).unwrap();
    config.load_resistance = Ohms::new(10.0).unwrap();
    for wire in &mut config.conductors {
        wire.awg = 0;
    }
    config.initial_wire_temperatures = [Celsius::new(26.0).unwrap(); 2];
    config.convection_coefficient =
        WattsPerSquareMeterKelvin::new(i * i * r / (PI * d * 2.0)).unwrap();
    (SimulationModel::new(config).unwrap(), 2.0 * i * i)
}

fn boundary(initial_c: f64, conductance: f64) -> ThermalBoundary {
    ThermalBoundary {
        wires: [WireBoundary::default(); 2],
        battery_capacity: JoulesPerKelvin::new(200.0).unwrap(),
        battery_conductance: WattsPerKelvin::new(conductance).unwrap(),
        initial_battery_temperature: Celsius::new(initial_c).unwrap(),
    }
}

#[test]
fn battery_storage_and_signed_ambient_exchange_match_newton_heating_and_cooling() {
    let (model, power) = fixture(35.0);
    let dt = Seconds::new(10.0).unwrap();
    for (initial, g) in [(25.0, 2.0), (65.0, 2.0), (5.0, 2.0), (25.0, 0.0)] {
        let reports = run_electrothermal(
            &model,
            boundary(initial, g),
            Seconds::new(100.0).unwrap(),
            dt,
        )
        .unwrap();
        assert_eq!(reports.len(), 10);
        let mut previous_heat = 0.0;
        let mut previous_air = 0.0;
        for report in reports {
            let t = report.discharge.time.get();
            // C dT/dt = P − G(T − Ta), including the G = 0 linear ramp.
            let rise = if g == 0.0 {
                power * t / 200.0
            } else {
                (power / g + 25.0 - initial) * (1.0 - (-g * t / 200.0).exp())
            };
            let stored = 200.0 * rise;
            let air = power * t - stored;
            // Allow 1e-10 K and 1e-8 J for f64 accumulation and 1e-12
            // coupling tolerance on the ~20 kJ electrical throughput.
            let error_k = report.battery_temperature.get() - initial - rise;
            assert!(error_k.abs() < 1e-10);
            for wire in report.discharge.conductor_temperatures {
                assert!((wire.get() - 26.0).abs() < 1e-10);
            }
            if t == 100.0 {
                let residual_j = report.energy.residual().unwrap().get();
                let normalized = report.energy.normalized_residual().unwrap();
                println!(
                    "T0={initial} °C, G={g} W/K, error={error_k:e} K, residual={residual_j:e} J, normalized={normalized:e}"
                );
            }
            for (ledger, heat_j, air_j) in [
                (report.energy, stored, air),
                (
                    report.interval_energy,
                    stored - previous_heat,
                    air - previous_air,
                ),
            ] {
                assert!((ledger.battery_stored_heat.get() - heat_j).abs() < 1e-8);
                assert!((ledger.battery_heat_to_ambient.get() - air_j).abs() < 1e-8);
                assert!(ledger.residual().unwrap().get().abs() < 1e-8);
                assert!(ledger.normalized_residual().unwrap() < 1e-12);
            }
            previous_heat = stored;
            previous_air = air;
        }
    }
}

#[test]
fn instantaneous_voltage_cutoff_advances_no_thermal_state() {
    // Initial loaded voltage ≈ 40 V < 41 V. Zero elapsed time implies
    // exactly zero energy change even with the hot battery.
    let (model, _) = fixture(41.0);
    let dt = Seconds::new(10.0).unwrap();
    let reports = run_electrothermal(&model, boundary(65.0, 2.0), dt, dt).unwrap();
    assert_eq!(reports.len(), 1);
    let report = &reports[0];
    assert!(matches!(
        report.discharge.stop_event,
        Some(StopEvent::VoltageCutoff { .. })
    ));
    assert_eq!(report.discharge.elapsed, Seconds::ZERO);
    assert_eq!(report.battery_temperature.get(), 65.0);
    assert_eq!(report.energy.battery_stored_heat.get(), 0.0);
    assert_eq!(report.energy.battery_heat_to_ambient.get(), 0.0);
    assert_eq!(report.energy.residual().unwrap().get(), 0.0);
}

#[test]
fn invalid_thermal_inputs_are_rejected() {
    let (model, _) = fixture(35.0);
    let dt = Seconds::new(1.0).unwrap();
    let invalid = |b| assert!(run_electrothermal(&model, b, dt, dt).is_err());
    invalid(boundary(-273.15, 2.0));
    invalid(boundary(25.0, -1.0));
    invalid(ThermalBoundary {
        battery_capacity: JoulesPerKelvin::ZERO,
        ..boundary(25.0, 2.0)
    });
    for emissivity in [-0.01, 1.01, f64::NAN] {
        let mut thermal = boundary(25.0, 2.0);
        thermal.wires[1].emissivity = emissivity;
        invalid(thermal);
    }
    let mut thermal = boundary(25.0, 2.0);
    thermal.wires[0].conductivity = Some(WattsPerMeterKelvin::ZERO);
    invalid(thermal);
}
