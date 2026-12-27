//! Battery to brushed DC motor. Synthetic parameters in SI.
use electrocad_simulation::{
    drive::{DcMachine, Drive, Generator},
    BatteryConfig, Material, WireConfig,
};
use electrocad_units::{
    AmpHours, Celsius, Henries, JoulesPerKelvin, KilogramSquareMeters, Meters,
    NewtonMeterSecondsPerRadian, NewtonMetersPerAmp, Ohms, Volts, WattsPerKelvin,
    WattsPerSquareMeterKelvin,
};
use std::error::Error;

pub fn design(load: f64, resistance: Option<f64>) -> Result<Drive, Box<dyn Error>> {
    let generator = if let Some(ohms) = resistance {
        Some(Generator {
            load: Ohms::new(ohms)?,
            machine: DcMachine {
                winding: WireConfig::from_awg(Material::Copper, 20, Meters::new(12.)?),
                inductance: Henries::new(0.008)?,
                constant: NewtonMetersPerAmp::new(0.08)?,
            },
        })
    } else {
        None
    };
    let drive = Drive {
        battery: BatteryConfig {
            nominal_voltage: Volts::new(24.)?,
            empty_voltage: Some(Volts::new(20.)?),
            capacity: AmpHours::new(2.)?,
            internal_resistance: Ohms::new(0.08)?,
            initial_soc: 0.9,
            cutoff_soc: 0.1,
            cutoff_voltage: Volts::new(18.)?,
            polarization: None,
        },
        battery_heat_capacity: JoulesPerKelvin::new(1000.)?,
        battery_conductance: WattsPerKelvin::new(2.)?,
        leads: [WireConfig::from_awg(Material::Copper, 14, Meters::new(2.)?); 2],
        controller: Ohms::new(0.04)?,
        generator,
        motor: DcMachine {
            winding: WireConfig::from_awg(Material::Copper, 22, Meters::new(12.)?),
            inductance: Henries::new(0.01)?,
            constant: NewtonMetersPerAmp::new(0.1)?,
        },
        inertia: KilogramSquareMeters::new(0.002)?,
        friction: NewtonMeterSecondsPerRadian::new(0.001)?,
        mechanical_load: NewtonMeterSecondsPerRadian::new(load)?,
        air: Celsius::new(25.)?,
        convection: WattsPerSquareMeterKelvin::new(10.)?,
    };
    Ok(drive)
}
