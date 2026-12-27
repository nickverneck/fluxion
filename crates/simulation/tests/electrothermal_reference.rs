//! Reproduce independently with python3 docs/benchmarks/electrothermal_reference.py.
//! Synthetic copper k and emissivity apply only to this reference fixture.
use electrocad_simulation::{
    demonstration_model,
    electrothermal::{run_electrothermal, ThermalBoundary, ThermalReport, WireBoundary},
    SimulationModel,
};
use electrocad_units::{
    AmpHours, Celsius, JoulesPerKelvin, Meters, Ohms, Seconds, WattsPerKelvin, WattsPerMeterKelvin,
};

fn run(duration: f64, dt: f64) -> Vec<ThermalReport> {
    let mut cfg = demonstration_model().unwrap().config().clone();
    cfg.battery.capacity = AmpHours::new(250.0).unwrap();
    cfg.load_resistance = Ohms::new(2.0).unwrap();
    for wire in &mut cfg.conductors {
        wire.length = Meters::new(0.5).unwrap();
    }
    let boundary = ThermalBoundary {
        wires: [WireBoundary {
            conductivity: Some(WattsPerMeterKelvin::new(400.0).unwrap()),
            emissivity: 0.6,
        }; 2],
        battery_capacity: JoulesPerKelvin::new(1000.0).unwrap(),
        battery_conductance: WattsPerKelvin::new(2.0).unwrap(),
        initial_battery_temperature: Celsius::new(25.0).unwrap(),
    };
    let reports = run_electrothermal(
        &SimulationModel::new(cfg).unwrap(),
        boundary,
        Seconds::new(duration).unwrap(),
        Seconds::new(dt).unwrap(),
    )
    .unwrap();
    for report in &reports {
        // 1 nJ for subtraction of nearly equal temperatures plus 1e-11
        // relative for Picard termination and accumulated f64 rounding.
        for balance in [report.interval_energy, report.energy] {
            assert!(
                balance.residual().unwrap().get().abs()
                    < 1e-9 + 1e-11 * balance.battery_chemical_decrease.get()
            );
            assert!(balance.normalized_residual().unwrap() < 1e-11);
        }
    }
    reports
}

#[test]
fn continuous_heat_transfer_and_battery_storage_converge_under_refinement() {
    // DOP853, 25 °C air, enclosure and contacts, flat 48 V, Cu AWG12.
    // A smooth transient should show second order convergence, allowing
    // 10% around the expected factor four reduction before roundoff dominates.
    let mut previous = None;
    for dt in [20., 10., 5., 2.5] {
        let reports = run(100., dt);
        let end = reports.last().unwrap();
        let errors = [
            (end.discharge.conductor_temperatures[0].get() - 41.529191822127856).abs(),
            (end.battery_temperature.get() - 28.840970616365254).abs(),
            (end.energy.convection.get() - 61.06000392050791).abs(),
            (end.energy.end_conduction.get() - 20.052353322941194).abs(),
            (end.energy.radiation.get() - 23.37441675578502).abs(),
        ];
        println!("dt={dt} s, absolute errors [K,K,J,J,J] {errors:?}");
        if let Some(last) = previous {
            for (coarse, fine) in std::iter::zip(last, errors) {
                assert!((3.6..4.4).contains(&(coarse / fine)));
            }
        }
        previous = Some(errors);
    }
    // Resolve wire temperature to 40 µK, battery to 0.01 µK and each
    // transfer to 10 ppm, consistent with the measured quadratic truncation.
    let [wire, battery, air, ends, radiation] = previous.unwrap();
    assert!(wire < 4e-5 && battery < 1e-8);
    assert!(air < 6e-4 && ends < 2e-4 && radiation < 2e-4);
}

#[test]
fn converges_to_steady_heat_balance_while_soc_keeps_falling() {
    let reports = run(3600., 1.);
    let end = reports.last().unwrap();
    // At one hour the wire is equilibrated to roundoff (Brent root of
    // I²R = convection + radiation + end conduction). The battery still
    // trails its 46.18183459 °C asymptote, so use the time-domain solution.
    let w = end.discharge.conductor_temperatures[0].get();
    assert!((w - 52.7139187051121).abs() < 1e-9);
    assert!((end.discharge.current.get() - 23.011863565513515).abs() < 1e-10);
    assert!((end.battery_temperature.get() - 46.16602294260181).abs() < 1e-8);
    // Bound discretization below 1e-10 SOC and 0.1 mJ per integrated
    // flow, based on the refinement above plus 3600 additions.
    assert!((end.discharge.state_of_charge - 0.9079517832220891).abs() < 1e-10);
    for (actual, expected) in [
        (end.energy.load_energy, 3812793.399458423),
        (end.energy.battery_heat_to_ambient, 131345.71303573507),
        (end.energy.convection, 6237.526370866232),
        (end.energy.end_conduction, 2048.428998016553),
        (end.energy.radiation, 2577.938683361218),
    ] {
        assert!((actual.get() - expected).abs() < 1e-4);
    }
}
