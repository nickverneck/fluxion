//! Experiment 2 extends the discharge boundary to include a lumped battery.
//! Electrical parameters are temperature independent for the battery only.
//! Both wire ends, surroundings and air are held at the design ambient.
//! Positive heat transfer is outward. All coefficients are experiment inputs,
//! assumed constant over the simulated range, without a cell or surface fit.

use super::{
    step, thermal_context, thermal_solution, time_step_to_target, validate_nonnegative,
    validate_positive, validate_temperature, EnergyLedger, SimError, SimulationModel, StepReport,
    WireConfig,
};
use electrocad_units::{
    Celsius, Joules, JoulesPerKelvin, Seconds, WattsPerKelvin, WattsPerMeterKelvin,
    WattsPerSquareMeterKelvin,
};

/// W/(m² K⁴), rounded CODATA value from
/// <https://physics.nist.gov/cuu/Constants/Table/allascii.txt>.
const STEFAN_BOLTZMANN: f64 = 5.670_374_419e-8;

/// Default is adiabatic ends and no radiation. Lateral convection still
/// applies. Conductivity and emissivity must suit the wire and its surface.
#[derive(Clone, Copy, Debug, Default)]
pub struct WireBoundary {
    /// Positive k for the two half-length paths to ideal heat sinks.
    pub conductivity: Option<WattsPerMeterKelvin>,
    /// Diffuse grey surface facing a large isothermal enclosure, in [0,1].
    pub emissivity: f64,
}

impl WireBoundary {
    /// Convection, axial conduction and the secant of the radiation law in W/K.
    pub(super) fn conductances(
        self,
        wire: WireConfig,
        h: WattsPerSquareMeterKelvin,
        ambient: Celsius,
        temperature: Celsius,
    ) -> Result<[f64; 3], SimError> {
        let area = wire.external_area_m2()?;
        let ends = match self.conductivity {
            None => 0.0,
            Some(k) => 4.0 * k.get() * wire.cross_section_area()?.get() / wire.length.get(),
        };
        let t = temperature.get() + 273.15;
        let a = ambient.get() + 273.15;
        // Factor T^4 - Ta^4 so the expression is also valid at T = Ta.
        let radiation = self.emissivity * STEFAN_BOLTZMANN * area * (t + a) * (t * t + a * a);
        let coefficients = [h.get() * area, ends, radiation];
        validate_nonnegative("wire thermal conductance", coefficients.iter().sum())?;
        Ok(coefficients)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThermalBoundary {
    /// Same outbound and return ordering as SimulationConfig.
    pub wires: [WireBoundary; 2],
    /// Total battery heat capacity, strictly positive.
    pub battery_capacity: JoulesPerKelvin,
    /// Conductance to the fixed ambient. Zero is adiabatic.
    pub battery_conductance: WattsPerKelvin,
    pub initial_battery_temperature: Celsius,
}

impl ThermalBoundary {
    fn validate(self, model: &SimulationModel) -> Result<(), SimError> {
        validate_temperature(self.initial_battery_temperature)?;
        validate_positive("battery thermal capacity", self.battery_capacity.get())?;
        validate_nonnegative(
            "battery thermal conductance",
            self.battery_conductance.get(),
        )?;
        validate_nonnegative(
            "battery thermal rate",
            self.battery_conductance.get() / self.battery_capacity.get(),
        )?;
        let cfg = model.config();
        for (boundary, wire) in self.wires.into_iter().zip(cfg.conductors) {
            if !(0.0..=1.0).contains(&boundary.emissivity) {
                return Err(SimError::InvalidConfiguration(
                    "emissivity must be in [0,1]",
                ));
            }
            if let Some(k) = boundary.conductivity {
                validate_positive("wire thermal conductivity", k.get())?;
            }
            let upper = Celsius::new(wire.material.profile().valid_temperature_max_c)?;
            let g = boundary.conductances(
                wire,
                cfg.convection_coefficient,
                cfg.ambient_temperature,
                upper,
            )?;
            validate_nonnegative(
                "wire thermal rate",
                g.iter().sum::<f64>() / wire.thermal_capacity_j_per_k()?,
            )?;
        }
        Ok(())
    }
}

/// Whole-system boundary. Internal resistor and polarization losses heat
/// the battery. Their values remain in the nested discharge diagnostic only.
#[derive(Clone, Copy, Debug, Default)]
pub struct ThermalLedger {
    pub battery_chemical_decrease: Joules,
    pub polarization_stored_change: Joules,
    pub load_energy: Joules,
    pub battery_stored_heat: Joules,
    pub battery_heat_to_ambient: Joules,
    pub wire_stored_heat: Joules,
    pub convection: Joules,
    pub end_conduction: Joules,
    pub radiation: Joules,
}

impl ThermalLedger {
    fn terms(self) -> [f64; 9] {
        [
            self.battery_chemical_decrease.get(),
            -self.polarization_stored_change.get(),
            -self.load_energy.get(),
            -self.battery_stored_heat.get(),
            -self.battery_heat_to_ambient.get(),
            -self.wire_stored_heat.get(),
            -self.convection.get(),
            -self.end_conduction.get(),
            -self.radiation.get(),
        ]
    }

    pub fn residual(self) -> Result<Joules, SimError> {
        Ok(Joules::new(self.terms().iter().sum())?)
    }

    pub fn normalized_residual(self) -> Result<f64, SimError> {
        let scale = self.terms().into_iter().map(f64::abs).sum();
        validate_nonnegative("electrothermal ledger scale", scale)?;
        Ok(if scale == 0.0 {
            0.0
        } else {
            self.residual()?.get().abs() / scale
        })
    }

    fn from_transfers(
        discharge: EnergyLedger,
        stored: f64,
        ambient: f64,
        flows: [f64; 3],
    ) -> Result<Self, SimError> {
        Ok(Self {
            battery_chemical_decrease: discharge.battery_chemical_decrease,
            polarization_stored_change: discharge.battery_polarization_stored_energy_change,
            load_energy: discharge.load_energy,
            battery_stored_heat: Joules::new(stored)?,
            battery_heat_to_ambient: Joules::new(ambient)?,
            wire_stored_heat: discharge.wire_stored_heat,
            convection: Joules::new(flows[0])?,
            end_conduction: Joules::new(flows[1])?,
            radiation: Joules::new(flows[2])?,
        })
    }
}

#[derive(Clone, Debug)]
pub struct ThermalReport {
    /// Original electrical boundary for diagnostics. Use the outer ledgers
    /// for conservation including the battery temperature state.
    pub discharge: StepReport,
    pub battery_temperature: Celsius,
    pub interval_energy: ThermalLedger,
    pub energy: ThermalLedger,
}

/// Run from the configured initial state to duration or first cutoff.
/// The common time step solves mean wire resistance, radiative conductance
/// and heating together. Battery heat uses the actual accepted interval,
/// including RC losses but excluding stored polarization energy. Because
/// battery parameters are fixed, its thermal node can advance last.
pub fn run_electrothermal(
    model: &SimulationModel,
    boundary: ThermalBoundary,
    duration: Seconds,
    max_step: Seconds,
) -> Result<Vec<ThermalReport>, SimError> {
    boundary.validate(model)?;
    let mut experiment = model.clone();
    experiment.wire_boundaries = boundary.wires;
    let cfg = experiment.config();
    let mut state = experiment.initial_state();
    let mut temperature = boundary.initial_battery_temperature;
    let capacity = boundary.battery_capacity.get();
    let mut rejected = 0.0;
    let mut totals = [0.0; 3];
    let mut reports = Vec::new();
    while let Some(dt) = time_step_to_target(state.time(), duration, max_step)? {
        let discharge = step(&experiment, &mut state, dt)?;
        let elapsed = discharge.elapsed.get();
        let input = discharge.interval_energy;
        let old = temperature;
        let mut to_air = 0.0;
        if elapsed > 0.0 {
            let heat = input.battery_internal_heat.get() + input.battery_polarization_heat.get();
            let context = thermal_context(
                old,
                cfg.ambient_temperature,
                capacity,
                boundary.battery_conductance.get(),
                elapsed,
            )?;
            let (end, _, out) = thermal_solution(context, heat / elapsed);
            temperature = Celsius::new(end)?;
            validate_temperature(temperature)?;
            to_air = out;
        }
        rejected += to_air;
        let mut flows = [0.0; 3];
        for (i, &mean) in discharge.conductor_average_temperatures.iter().enumerate() {
            let coefficients = boundary.wires[i].conductances(
                cfg.conductors[i],
                cfg.convection_coefficient,
                cfg.ambient_temperature,
                mean,
            )?;
            for (j, g) in coefficients.into_iter().enumerate() {
                flows[j] += g * (mean.get() - cfg.ambient_temperature.get()) * elapsed;
            }
        }
        for (total, q) in totals.iter_mut().zip(flows) {
            *total += q;
        }
        let interval_energy = ThermalLedger::from_transfers(
            input,
            capacity * (temperature.get() - old.get()),
            to_air,
            flows,
        )?;
        let energy = ThermalLedger::from_transfers(
            discharge.energy,
            capacity * (temperature.get() - boundary.initial_battery_temperature.get()),
            rejected,
            totals,
        )?;
        reports.push(ThermalReport {
            discharge,
            battery_temperature: temperature,
            interval_energy,
            energy,
        });
        if state.stop_event().is_some() || state.time() == duration {
            break;
        }
    }
    Ok(reports)
}

/// Standard discharge columns still describe the inner electrical system.
/// The system_* residuals include battery storage and its ambient exchange.
/// Wire convection, contact and radiation columns partition wire_heat_to_ambient.
pub fn write_thermal_csv(
    reports: &[ThermalReport],
    mut writer: impl std::io::Write,
) -> Result<(), SimError> {
    write!(
        writer,
        "{},battery_temperature_c,system_boundary",
        super::DISCHARGE_COLUMNS
    )?;
    for prefix in ["interval_", ""] {
        for name in [
            "battery_stored_heat_j",
            "battery_heat_to_ambient_j",
            "wire_convection_j",
            "wire_end_conduction_j",
            "wire_radiation_j",
            "system_residual_j",
            "system_absolute_residual_j",
            "system_normalized_residual",
        ] {
            write!(writer, ",{prefix}{name}")?;
        }
    }
    writeln!(writer)?;
    for report in reports {
        super::write_discharge_row(&mut writer, &report.discharge)?;
        write!(
            writer,
            ",{},discharge_plus_lumped_battery_heat_store",
            report.battery_temperature.get()
        )?;
        for ledger in [report.interval_energy, report.energy] {
            let residual = ledger.residual()?.get();
            write!(
                writer,
                ",{},{},{},{},{},{},{},{}",
                ledger.battery_stored_heat.get(),
                ledger.battery_heat_to_ambient.get(),
                ledger.convection.get(),
                ledger.end_conduction.get(),
                ledger.radiation.get(),
                residual,
                residual.abs(),
                ledger.normalized_residual()?
            )?;
        }
        writeln!(writer)?;
    }
    Ok(())
}

/// One thermal interval with externally integrated wire Joule work.
#[derive(Clone, Copy, Debug)]
pub struct WireHeatStep {
    pub temperature: Celsius,
    pub stored_change: Joules,
    pub to_ambient: Joules,
}

impl WireConfig {
    /// Newton cooling to a fixed ambient with uniform interval-average
    /// power. Suitable for a slow thermal state driven by a resolved AC
    /// cycle. The caller supplies the actual work including all harmonics.
    pub fn advance_wire_heat(
        self,
        initial: Celsius,
        ambient: Celsius,
        h: WattsPerSquareMeterKelvin,
        work: Joules,
        dt: Seconds,
    ) -> Result<WireHeatStep, SimError> {
        super::validate_material_temperature(self.material, initial)?;
        validate_temperature(ambient)?;
        validate_positive("wire thermal interval", dt.get())?;
        validate_nonnegative("wire Joule work", work.get())?;
        validate_nonnegative("convection coefficient", h.get())?;
        let capacity = self.thermal_capacity_j_per_k()?;
        let context = thermal_context(
            initial,
            ambient,
            capacity,
            h.get() * self.external_area_m2()?,
            dt.get(),
        )?;
        let (end, _, air) = thermal_solution(context, work.get() / dt.get());
        let temperature = Celsius::new(end)?;
        super::validate_material_temperature(self.material, temperature)?;
        Ok(WireHeatStep {
            temperature,
            stored_change: Joules::new(capacity * (end - initial.get()))?,
            to_ambient: Joules::new(air)?,
        })
    }
}
