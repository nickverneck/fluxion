use std::error::Error;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use electrocad_simulation::electrothermal::{
    run_electrothermal, write_thermal_csv, ThermalBoundary, WireBoundary,
};
use electrocad_simulation::{
    demonstration_model, run_until, write_csv, Material, SimulationModel, WireConfig,
};
use electrocad_units::{
    AmpHours, Celsius, JoulesPerKelvin, Meters, Ohms, Seconds, Volts, WattsPerKelvin,
    WattsPerMeterKelvin, WattsPerSquareMeterKelvin,
};

fn main() {
    if let Err(error) = run() {
        eprintln!("electrocad-sim: {error}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut config = demonstration_model()?.config().clone();
    let mut duration_seconds = 3_600.0;
    let mut step_seconds = 1.0;
    let mut battery_capacity = None;
    let mut battery_conductance = None;
    let mut battery_temperature = None;
    let mut wire_boundary = WireBoundary::default();
    let mut thermal = false;
    let mut output = PathBuf::from("simulation.csv");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut index = 0;
    while index < args.len() {
        let flag = args[index].as_str();
        if flag == "--help" || flag == "-h" {
            print_help();
            return Ok(());
        }
        index += 1;
        let value = args
            .get(index)
            .ok_or_else(|| format!("missing value after {flag}"))?;
        match flag {
            "--duration-seconds" => duration_seconds = parse_value(flag, value)?,
            "--step-seconds" => step_seconds = parse_value(flag, value)?,
            "--voltage-v" => {
                config.battery.nominal_voltage = Volts::new(parse_value(flag, value)?)?
            }
            "--empty-voltage-v" => {
                config.battery.empty_voltage = Some(Volts::new(parse_value(flag, value)?)?);
            }
            "--capacity-ah" => config.battery.capacity = AmpHours::new(parse_value(flag, value)?)?,
            "--internal-resistance-ohm" => {
                config.battery.internal_resistance = Ohms::new(parse_value(flag, value)?)?
            }
            "--cutoff-voltage-v" => {
                config.battery.cutoff_voltage = Volts::new(parse_value(flag, value)?)?
            }
            "--cutoff-soc" => config.battery.cutoff_soc = parse_value(flag, value)?,
            "--initial-soc" => config.battery.initial_soc = parse_value(flag, value)?,
            "--load-ohm" => config.load_resistance = Ohms::new(parse_value(flag, value)?)?,
            "--wire-material" => {
                let material = match value.to_ascii_lowercase().as_str() {
                    "copper" => Material::Copper,
                    "aluminum" | "aluminium" => Material::Aluminum,
                    _ => {
                        return Err(format!(
                            "unsupported material '{value}'; use copper or aluminum"
                        )
                        .into())
                    }
                };
                config.conductors = config
                    .conductors
                    .map(|wire| WireConfig { material, ..wire });
            }
            "--wire-awg" => {
                let awg = parse_value(flag, value)?;
                config.conductors = config.conductors.map(|wire| WireConfig { awg, ..wire });
            }
            "--wire-length-m" => {
                let length = Meters::new(parse_value(flag, value)?)?;
                config.conductors = config.conductors.map(|wire| WireConfig { length, ..wire });
            }
            "--ambient-c" => {
                let ambient = Celsius::new(parse_value(flag, value)?)?;
                config.ambient_temperature = ambient;
                config.initial_wire_temperatures = [ambient; 2];
            }
            "--convection-w-m2-k" => {
                config.convection_coefficient =
                    WattsPerSquareMeterKelvin::new(parse_value(flag, value)?)?
            }
            "--battery-heat-capacity-j-k" => {
                thermal = true;
                battery_capacity = Some(JoulesPerKelvin::new(parse_value(flag, value)?)?);
            }
            "--battery-conductance-w-k" => {
                thermal = true;
                battery_conductance = Some(WattsPerKelvin::new(parse_value(flag, value)?)?);
            }
            "--initial-battery-c" => {
                thermal = true;
                battery_temperature = Some(Celsius::new(parse_value(flag, value)?)?);
            }
            "--wire-conductivity-w-m-k" => {
                thermal = true;
                wire_boundary.conductivity =
                    Some(WattsPerMeterKelvin::new(parse_value(flag, value)?)?);
            }
            "--wire-emissivity" => {
                thermal = true;
                wire_boundary.emissivity = parse_value(flag, value)?;
            }
            "--output" => output = PathBuf::from(value),
            _ => return Err(format!("unknown option '{flag}' (try --help)").into()),
        }
        index += 1;
    }

    let model = SimulationModel::new(config)?;
    if thermal {
        let boundary = ThermalBoundary {
            wires: [wire_boundary; 2],
            battery_capacity: battery_capacity
                .ok_or("thermal run requires --battery-heat-capacity-j-k")?,
            battery_conductance: battery_conductance
                .ok_or("thermal run requires --battery-conductance-w-k")?,
            initial_battery_temperature: battery_temperature
                .unwrap_or(model.config().ambient_temperature),
        };
        let reports = run_electrothermal(
            &model,
            boundary,
            Seconds::new(duration_seconds)?,
            Seconds::new(step_seconds)?,
        )?;
        if output.as_path() == Path::new("-") {
            write_thermal_csv(&reports, io::stdout().lock())?;
        } else {
            let mut writer = io::BufWriter::new(File::create(&output)?);
            write_thermal_csv(&reports, &mut writer)?;
            io::Write::flush(&mut writer)?;
        }
        if let Some(last) = reports.last() {
            eprintln!("simulated {} s, SOC {}, current {} A, battery {} °C, wire temperatures {} / {} °C, system residual {:.6e} J, normalized {:.6e}",
                last.discharge.time.get(), last.discharge.state_of_charge, last.discharge.current.get(), last.battery_temperature.get(),
                last.discharge.conductor_temperatures[0].get(),last.discharge.conductor_temperatures[1].get(),last.energy.residual()?.get(),last.energy.normalized_residual()?);
            if let Some(event) = last.discharge.stop_event {
                eprintln!("stopped: {event}");
            }
        }
        return Ok(());
    }
    let summary = run_until(
        &model,
        model.initial_state(),
        Seconds::new(duration_seconds)?,
        Seconds::new(step_seconds)?,
    )?;
    if output.as_path() == Path::new("-") {
        write_csv(&summary.reports, io::stdout().lock())?;
    } else {
        write_csv(&summary.reports, File::create(&output)?)?;
    }

    let state = &summary.final_state;
    eprintln!(
        "simulated {:.6} s; SOC {:.6}; current {:.6} A; terminal voltage {:.6} V; wire temperatures {:.3} / {:.3} °C; energy residual {:.6e} J, normalized {:.6e}",
        state.time().get(),
        state.state_of_charge(),
        summary.reports.last().map_or(0.0, |r| r.current.get()),
        summary.reports.last().map_or(0.0, |r| r.battery_terminal_voltage.get()),
        state.wire_temperatures()[0].get(),
        state.wire_temperatures()[1].get(),
        state.energy().residual()?.get(),
        state.energy().normalized_residual()?,
    );
    if let Some(event) = state.stop_event() {
        eprintln!("stopped: {event}");
    }
    if output.as_path() != Path::new("-") {
        eprintln!("CSV written to {}", output.display());
    }
    Ok(())
}

fn parse_value<T: FromStr>(flag: &str, value: &str) -> Result<T, Box<dyn Error>>
where
    T::Err: Error + 'static,
{
    Ok(value
        .parse::<T>()
        .map_err(|error| format!("invalid value for {flag}: {error}"))?)
}

fn print_help() {
    println!("ElectroCAD headless battery/wire/load demo");
    println!("Usage: electrocad-sim [options]");
    println!("  --duration-seconds N       simulated duration (default 3600)");
    println!("  --step-seconds N           maximum step size (default 1)");
    println!("  --voltage-v N              full-charge open-circuit voltage (default 48)");
    println!("  --empty-voltage-v N        use linear OCV from N at SOC 0 to full at SOC 1");
    println!("  --capacity-ah N            battery capacity (default 20)");
    println!("  --internal-resistance-ohm N battery series resistance (default 0.08)");
    println!("  --cutoff-voltage-v N       terminal voltage cutoff (default 40)");
    println!("  --cutoff-soc N             state-of-charge cutoff (default 0.05)");
    println!("  --initial-soc N            initial state of charge (default 1)");
    println!("  --load-ohm N               resistive load (default 24)");
    println!("  --wire-material NAME       copper or aluminum (default copper)");
    println!("  --wire-awg N               AWG 0 through 40 (default 12)");
    println!("  --wire-length-m N          length of each conductor (default 2)");
    println!("  --ambient-c N              ambient and initial wire temperature (default 25)");
    println!("  --convection-w-m2-k N      convection coefficient (default 10)");
    println!("  Thermal runs require both battery heat capacity and conductance.");
    println!("  --battery-heat-capacity-j-k N   lumped battery heat capacity (J/K)");
    println!("  --battery-conductance-w-k N     battery to ambient (W/K, 0 adiabatic)");
    println!("  --initial-battery-c N           initial battery temperature (default ambient)");
    println!("  --wire-conductivity-w-m-k N     k to two ambient ends (default insulated ends)");
    println!("  --wire-emissivity N             grey radiation to ambient (default 0)");
    println!("  --output PATH              CSV path, or - for stdout (default simulation.csv)");
    println!("  -h, --help                 show this help");
    println!("Uses flat OCV by default or a user-defined linear approximation, lumped wire thermal nodes, provisional material constants, and fixed-ambient convection.");
}
