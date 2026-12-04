//! A headless battery, two-wire, and resistive-load transient model.
//!
//! The model is intentionally reduced order. It uses a flat battery open-circuit
//! voltage, a series internal resistance, a DC load, a linear wire-resistance
//! approximation around 20 °C, and one lumped thermal node per wire. Wire cooling
//! is represented by constant-coefficient convection to a fixed ambient.
//! Radiation, battery heating/polarization, wire insulation, and spatial
//! gradients are omitted. These assumptions are visible in [`SimulationConfig`]
//! and [`MaterialProfile`].

use std::fmt;
use std::io::{self, Write};

use electrocad_units::{
    AmpHours, Celsius, Joules, Meters, Ohms, Seconds, SquareMeters, Volts, Watts,
    WattsPerSquareMeterKelvin,
};

const NEWTON_MAX_ITERATIONS: usize = 64;
const NEWTON_RELATIVE_TOLERANCE: f64 = 1.0e-12;
const EVENT_RELATIVE_TIME_TOLERANCE: f64 = 1.0e-12;

/// Stable semantic ID for the built-in Copper IACS annealed profile.
/// Changing the profile data or interpretation requires a new ID.
pub const COPPER_IACS_PROFILE_ID: &str = "copper_iacs_standard_annealed_v1";
/// Stable semantic ID for the built-in Aluminum 1350 EC H1x maximum profile.
/// Changing the profile data or interpretation requires a new ID.
pub const ALUMINUM_1350_EC_H1X_PROFILE_ID: &str = "aluminum_1350_ec_h1x_maximum_v1";

/// Stable semantic roles for the current fixed battery/two-conductor/load
/// discharge model. These identify named model roles, not arbitrary component
/// instances. They are independent of project serialization and UI/rendering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DischargeRoleId {
    Battery,
    OutboundConductor,
    ReturnConductor,
    ResistiveLoad,
}

impl DischargeRoleId {
    /// Roles in the fixed model's canonical presentation order.
    pub const ALL: [Self; 4] = [
        Self::Battery,
        Self::OutboundConductor,
        Self::ReturnConductor,
        Self::ResistiveLoad,
    ];

    /// Stable semantic key for logs, view state, and future migration code.
    /// These keys are not serialized in project schema V1.
    pub const fn stable_key(self) -> &'static str {
        match self {
            Self::Battery => "battery",
            Self::OutboundConductor => "outbound_conductor",
            Self::ReturnConductor => "return_conductor",
            Self::ResistiveLoad => "resistive_load",
        }
    }

    /// Maps a conductor role to the current fixed model's storage slot.
    /// The returned index is an implementation mapping, not the role identity.
    pub const fn conductor_index(self) -> Option<usize> {
        match self {
            Self::OutboundConductor => Some(0),
            Self::ReturnConductor => Some(1),
            Self::Battery | Self::ResistiveLoad => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Copper,
    Aluminum,
}

/// Source-backed material data used by the lumped wire model.
///
/// Values are SI scalars and the field names state their units. The profiles
/// identify reference data and bounded linear approximations; they are not
/// certificates for a specific conductor lot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialProfile {
    /// Stable semantic ID used by project persistence. A changed profile must
    /// receive a new ID rather than changing the meaning of an existing one.
    pub stable_id: &'static str,
    pub profile_name: &'static str,
    pub reference_temperature_c: f64,
    pub resistivity_ohm_m_at_reference_temperature: f64,
    /// Effective temperature coefficient for wire resistance, in 1/K.
    pub resistance_temperature_coefficient_per_k: f64,
    /// Constant room-temperature density approximation, in kg/m³.
    pub density_kg_per_m3: f64,
    /// Constant room-temperature specific-heat approximation, in J/(kg·K).
    pub specific_heat_j_per_kg_k: f64,
    pub valid_temperature_min_c: f64,
    pub valid_temperature_max_c: f64,
    /// Material grade, source interpretation, and model caveats.
    pub provenance: &'static str,
    /// Source uncertainty, specification-limit, and ambiguity notes.
    pub uncertainty_note: &'static str,
    /// Primary and supporting references for the profile's listed values.
    pub sources: &'static [&'static str],
}

const COPPER_IACS_PROFILE: MaterialProfile = MaterialProfile {
    stable_id: COPPER_IACS_PROFILE_ID,
    profile_name: "Copper IACS / standard annealed conductor",
    reference_temperature_c: 20.0,
    resistivity_ohm_m_at_reference_temperature: 1.7241e-8,
    resistance_temperature_coefficient_per_k: 0.00393,
    density_kg_per_m3: 8_890.0,
    specific_heat_j_per_kg_k: 385.1,
    valid_temperature_min_c: 0.0,
    valid_temperature_max_c: 200.0,
    provenance: "IACS standard annealed copper electrical reference; density from the same conductor reference; specific heat is a room-temperature elemental-copper proxy. The resistance coefficient is applied to nominal 20 °C geometry without a separate thermal-expansion correction.",
    uncertainty_note: "The cited sources do not state formal measurement uncertainties for these profile values. The NBS table values and JANAF heat-capacity point are rounded references, not lot-specific measurements.",
    sources: &[
        "NBS Handbook 100, Copper Wire Tables (1966): https://nvlpubs.nist.gov/nistpubs/Legacy/hb/nbshandbook100.pdf",
        "NIST Chemistry WebBook / JANAF copper heat capacity: https://webbook.nist.gov/cgi/inchi?ID=C7440508&Table=on&Type=JANAFS",
    ],
};

const ALUMINUM_1350_H1X_PROFILE: MaterialProfile = MaterialProfile {
    stable_id: ALUMINUM_1350_EC_H1X_PROFILE_ID,
    profile_name: "Aluminum 1350 EC H1x maximum",
    reference_temperature_c: 20.0,
    resistivity_ohm_m_at_reference_temperature: 28.2e-9,
    resistance_temperature_coefficient_per_k: 0.00408,
    density_kg_per_m3: 2_705.0,
    specific_heat_j_per_kg_k: 900.0,
    valid_temperature_min_c: 20.0,
    valid_temperature_max_c: 100.0,
    provenance: "1350 electrical-conductor aluminum H1x maximum resistivity; density and specific heat are 20 °C 1350 values from the ASM handbook compilation hosted/indexed by NIST. The positive resistance coefficient uses the Kanthal magnitude and is inferred from NIST's positive absolute slope; Kanthal's table uses ± notation. Values are provisional for a generic 1350 profile, not a Kanthal lot certificate.",
    uncertainty_note: "The 28.2 nΩ·m resistivity is a specification maximum, not a typical value or statistical uncertainty. No formal uncertainty is given for the listed density or specific heat. Kanthal's ±0.00408 K^-1 notation is sign-ambiguous; the positive sign is inferred from NIST's rounded 0.1 nΩ·m/K slope.",
    sources: &[
        "ASM Handbook, Properties of Wrought Aluminum and Aluminum Alloys (1990), chapter DOI: https://doi.org/10.31399/asm.hb.v02.a0001060",
        "NIST materials data listing / mirrored handbook PDF (the listed PDF endpoint currently returns 404): https://materialsdata.nist.gov/bitstream/handle/11115/179/Properties%20of%20Wrought%20Aluminum.pdf?isAllowed=y&sequence=3",
        "Kanthal 1350 Aluminum datasheet: https://www.kanthal.com/en/products/datasheets/material-datasheets/wire/conductive-wire/1350-aluminum/",
        "NIST Chemistry WebBook / JANAF aluminum heat capacity: https://webbook.nist.gov/cgi/cbook.cgi?ID=C7429905&Table=on&Type=JANAFS",
    ],
};

impl Material {
    /// Returns the named, source-linked profile represented by this built-in
    /// material variant. Callers should display its range and provenance with
    /// simulation results.
    pub const fn profile(self) -> &'static MaterialProfile {
        match self {
            Self::Copper => &COPPER_IACS_PROFILE,
            Self::Aluminum => &ALUMINUM_1350_H1X_PROFILE,
        }
    }

    /// Friendly profile name suitable for UI labels.
    pub const fn display_name(self) -> &'static str {
        self.profile().profile_name
    }

    fn valid_temperature_range_c(self) -> (f64, f64) {
        let profile = self.profile();
        (
            profile.valid_temperature_min_c,
            profile.valid_temperature_max_c,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BatteryConfig {
    pub nominal_voltage: Volts,
    pub capacity: AmpHours,
    pub internal_resistance: Ohms,
    pub cutoff_voltage: Volts,
    /// State-of-charge threshold from 0 to 1. The model stops at this fraction.
    pub cutoff_soc: f64,
    /// Initial state of charge from 0 to 1.
    pub initial_soc: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireConfig {
    pub material: Material,
    /// AWG 0 through AWG 40. Larger conductors such as 00 AWG are not yet modeled.
    pub awg: u8,
    pub length: Meters,
}

impl WireConfig {
    pub fn from_awg(material: Material, awg: u8, length: Meters) -> Self {
        Self {
            material,
            awg,
            length,
        }
    }

    /// Returns the nominal bare-conductor cross-sectional area using the AWG
    /// diameter formula. Insulation is not included.
    pub fn cross_section_area(self) -> Result<SquareMeters, SimError> {
        validate_awg(self.awg)?;
        // AWG diameter in mm: 0.127 × 92^((36 - gauge) / 39).
        let diameter_m = 0.127e-3 * 92.0_f64.powf((36.0 - f64::from(self.awg)) / 39.0);
        let area = std::f64::consts::PI * diameter_m * diameter_m / 4.0;
        SquareMeters::new(area).map_err(SimError::from)
    }

    pub fn diameter(self) -> Result<Meters, SimError> {
        validate_awg(self.awg)?;
        let diameter_m = 0.127e-3 * 92.0_f64.powf((36.0 - f64::from(self.awg)) / 39.0);
        Meters::new(diameter_m).map_err(SimError::from)
    }

    fn resistance_at(self, temperature: Celsius) -> Result<Ohms, SimError> {
        validate_material_temperature(self.material, temperature)?;
        validate_positive("wire length", self.length.get())?;
        let area = self.cross_section_area()?.get();
        let profile = self.material.profile();
        let delta_t = temperature.get() - profile.reference_temperature_c;
        let resistance_at_reference =
            profile.resistivity_ohm_m_at_reference_temperature * self.length.get() / area;
        // The sourced coefficient is a wire-resistance coefficient. Apply it
        // to geometry-derived R20 directly; do not reinterpret it as a volume
        // resistivity coefficient. Nominal cross-section and length remain
        // fixed, so no separate thermal-expansion geometry correction is made.
        let resistance = resistance_at_reference
            * (1.0 + profile.resistance_temperature_coefficient_per_k * delta_t);
        if !resistance.is_finite() || resistance <= 0.0 {
            return Err(SimError::InvalidConfiguration(
                "calculated wire resistance is not positive and finite",
            ));
        }
        Ohms::new(resistance).map_err(SimError::from)
    }

    fn thermal_capacity_j_per_k(self) -> Result<f64, SimError> {
        let area = self.cross_section_area()?.get();
        let volume = area * self.length.get();
        let profile = self.material.profile();
        let mass = volume * profile.density_kg_per_m3;
        let capacity = mass * profile.specific_heat_j_per_kg_k;
        if !capacity.is_finite() || capacity <= 0.0 {
            return Err(SimError::InvalidConfiguration(
                "wire thermal capacity must be positive and finite",
            ));
        }
        Ok(capacity)
    }

    fn external_area_m2(self) -> Result<f64, SimError> {
        let diameter = self.diameter()?.get();
        let surface_area = std::f64::consts::PI * diameter * self.length.get();
        if surface_area.is_finite() && surface_area > 0.0 {
            Ok(surface_area)
        } else {
            Err(SimError::InvalidConfiguration(
                "wire surface area must be positive and finite",
            ))
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SimulationConfig {
    pub battery: BatteryConfig,
    /// Outbound and return conductors in series. Each may have independent
    /// material, length, and gauge while sharing the same ambient temperature.
    pub conductors: [WireConfig; 2],
    pub load_resistance: Ohms,
    pub ambient_temperature: Celsius,
    pub initial_wire_temperatures: [Celsius; 2],
    pub convection_coefficient: WattsPerSquareMeterKelvin,
}

#[derive(Clone, Debug)]
pub struct SimulationModel {
    config: SimulationConfig,
}

/// The fixed bookkeeping boundary used by this reduced model.
///
/// The included stores are the battery chemical reservoir and both wire thermal
/// nodes. The battery's internal-resistance heat and the external load's energy
/// are reported as outward flows because their thermal stores are not modeled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnergyAccountingScope {
    BatteryReservoirAndConductors,
}

impl EnergyAccountingScope {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BatteryReservoirAndConductors => {
                "battery_chemical_store_and_wire_thermal_nodes;load_and_battery_heat_sinks_external"
            }
        }
    }
}

impl SimulationModel {
    pub fn new(config: SimulationConfig) -> Result<Self, SimError> {
        validate_config(&config)?;
        Ok(Self { config })
    }

    pub fn config(&self) -> &SimulationConfig {
        &self.config
    }

    pub fn energy_accounting_scope(&self) -> EnergyAccountingScope {
        EnergyAccountingScope::BatteryReservoirAndConductors
    }

    pub fn initial_state(&self) -> SimulationState {
        SimulationState {
            time: Seconds::ZERO,
            state_of_charge: self.config.battery.initial_soc,
            wire_temperatures: self.config.initial_wire_temperatures,
            energy: EnergyLedger::default(),
            stopped: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SimulationState {
    time: Seconds,
    state_of_charge: f64,
    wire_temperatures: [Celsius; 2],
    energy: EnergyLedger,
    stopped: Option<StopEvent>,
}

impl SimulationState {
    pub fn time(&self) -> Seconds {
        self.time
    }

    pub fn state_of_charge(&self) -> f64 {
        self.state_of_charge
    }

    pub fn wire_temperatures(&self) -> [Celsius; 2] {
        self.wire_temperatures
    }

    pub fn energy(&self) -> &EnergyLedger {
        &self.energy
    }

    pub fn stop_event(&self) -> Option<&StopEvent> {
        self.stopped.as_ref()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnergyLedger {
    /// Chemical energy removed from the idealized battery store.
    pub battery_chemical_decrease: Joules,
    /// Heat generated in battery internal resistance, counted as an outward flow
    /// because battery thermal storage is outside this model's energy boundary.
    pub battery_internal_heat: Joules,
    /// Energy delivered across the boundary to the external lumped resistive load.
    pub load_energy: Joules,
    /// Net change in the two wire thermal stores relative to their initial temperatures.
    pub wire_stored_heat: Joules,
    /// Heat transferred from the two wire nodes to fixed ambient air.
    pub wire_heat_to_ambient: Joules,
}

impl EnergyLedger {
    pub fn residual(self) -> Result<Joules, SimError> {
        Joules::new(
            self.battery_chemical_decrease.get()
                - self.battery_internal_heat.get()
                - self.load_energy.get()
                - self.wire_stored_heat.get()
                - self.wire_heat_to_ambient.get(),
        )
        .map_err(SimError::from)
    }

    /// Assesses this ledger against an explicitly supplied absolute-plus-
    /// relative tolerance. The energy scale is the sum of the absolute
    /// magnitudes of every ledger term, so opposite-signed stored-energy
    /// changes cannot cancel when setting the relative scale. This reports
    /// only the arithmetic residual for the chosen ledger boundary; it does
    /// not validate model fidelity or imply a tolerance when none was given.
    pub fn assess(self, tolerance: EnergyTolerance) -> Result<EnergyAssessment, SimError> {
        let energy_scale_j = [
            self.battery_chemical_decrease.get(),
            self.battery_internal_heat.get(),
            self.load_energy.get(),
            self.wire_stored_heat.get(),
            self.wire_heat_to_ambient.get(),
        ]
        .into_iter()
        .map(f64::abs)
        .sum::<f64>();
        if !energy_scale_j.is_finite() {
            return Err(SimError::NonFiniteEnergyAssessment("energy scale"));
        }

        let relative_bound_j = tolerance.relative_fraction * energy_scale_j;
        let allowed_residual_j = tolerance.absolute_j.get() + relative_bound_j;
        if !relative_bound_j.is_finite() || !allowed_residual_j.is_finite() {
            return Err(SimError::NonFiniteEnergyAssessment("tolerance bound"));
        }

        let residual = self.residual()?;
        Ok(EnergyAssessment {
            residual,
            scale: Joules::new(energy_scale_j)?,
            allowed_residual: Joules::new(allowed_residual_j)?,
            within_tolerance: residual.get().abs() <= allowed_residual_j,
        })
    }
}

/// Explicit energy-residual tolerance. There is deliberately no default:
/// callers must choose both an absolute joule allowance and a dimensionless
/// relative fraction appropriate to their model and use case.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnergyTolerance {
    absolute_j: Joules,
    relative_fraction: f64,
}

impl EnergyTolerance {
    /// Creates a tolerance with `allowed = absolute_j + relative_fraction * scale`.
    /// Both values must be finite and nonnegative. A zero/zero tolerance is
    /// permitted as an exact-arithmetic diagnostic, not as a recommended
    /// numerical acceptance limit.
    pub fn new(absolute_j: Joules, relative_fraction: f64) -> Result<Self, SimError> {
        if absolute_j.get() < 0.0 || !relative_fraction.is_finite() || relative_fraction < 0.0 {
            return Err(SimError::InvalidEnergyTolerance {
                absolute_j: absolute_j.get(),
                relative_fraction,
            });
        }
        Ok(Self {
            absolute_j,
            relative_fraction,
        })
    }

    pub const fn absolute_j(self) -> Joules {
        self.absolute_j
    }

    pub const fn relative_fraction(self) -> f64 {
        self.relative_fraction
    }
}

/// Energy-ledger residual assessment returned by [`EnergyLedger::assess`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnergyAssessment {
    /// Signed residual from the ledger's documented boundary equation.
    pub residual: Joules,
    /// Sum of absolute magnitudes of all energy terms, in joules.
    pub scale: Joules,
    /// User-configured absolute-plus-relative residual bound, in joules.
    pub allowed_residual: Joules,
    /// Whether `abs(residual) <= allowed_residual`.
    pub within_tolerance: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StopEvent {
    VoltageCutoff {
        time: Seconds,
        terminal_voltage: Volts,
    },
    StateOfChargeCutoff {
        time: Seconds,
        state_of_charge: f64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct StepReport {
    /// Simulation time at the end of this step.
    pub time: Seconds,
    /// Actual elapsed time. A voltage or SOC cutoff may shorten the requested step.
    pub elapsed: Seconds,
    pub state_of_charge: f64,
    pub battery_open_circuit_voltage: Volts,
    pub battery_terminal_voltage: Volts,
    /// Electrical observables below use resistance evaluated at these time-average temperatures.
    pub current: electrocad_units::Amps,
    pub load_voltage: Volts,
    pub load_power: Watts,
    /// Temperatures used to evaluate conductor resistance and step electrical observables.
    pub conductor_average_temperatures: [Celsius; 2],
    pub conductor_resistances: [Ohms; 2],
    pub conductor_voltage_drops: [Volts; 2],
    /// Conductor temperatures at `time`, after the thermal step.
    pub conductor_temperatures: [Celsius; 2],
    pub conductor_powers: [Watts; 2],
    pub energy: EnergyLedger,
    /// Makes the included stores and external sinks explicit for consumers.
    pub energy_accounting_scope: EnergyAccountingScope,
    pub energy_residual: Joules,
    pub stop_event: Option<StopEvent>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunSummary {
    pub final_state: SimulationState,
    pub reports: Vec<StepReport>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SimError {
    InvalidConfiguration(&'static str),
    InvalidTimeStep(f64),
    InvalidEndTime(f64),
    TimeStepBelowClockResolution {
        current_time: Seconds,
        step: Seconds,
    },
    AlreadyStopped(StopEvent),
    InvalidEnergyTolerance {
        absolute_j: f64,
        relative_fraction: f64,
    },
    NonFiniteEnergyAssessment(&'static str),
    ThermalSolveDidNotConverge,
    Quantity(String),
    Io(String),
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfiguration(message) => {
                write!(f, "invalid simulation configuration: {message}")
            }
            Self::InvalidTimeStep(dt) => {
                write!(f, "time step must be finite and positive, got {dt}")
            }
            Self::InvalidEndTime(time) => write!(
                f,
                "end time must be finite and greater than current time, got {time}"
            ),
            Self::TimeStepBelowClockResolution { current_time, step } => write!(
                f,
                "time step of {step} cannot be represented accurately by the simulation clock at {current_time}"
            ),
            Self::AlreadyStopped(event) => write!(f, "simulation already stopped: {event:?}"),
            Self::InvalidEnergyTolerance {
                absolute_j,
                relative_fraction,
            } => write!(
                f,
                "energy tolerance values must be finite and nonnegative, got absolute {absolute_j} J and relative {relative_fraction}"
            ),
            Self::NonFiniteEnergyAssessment(stage) => {
                write!(f, "energy assessment produced a non-finite {stage}")
            }
            Self::ThermalSolveDidNotConverge => write!(
                f,
                "coupled wire temperature/current iteration did not converge"
            ),
            Self::Quantity(message) => write!(f, "invalid physical quantity: {message}"),
            Self::Io(message) => write!(f, "CSV output failed: {message}"),
        }
    }
}

impl std::error::Error for SimError {}

impl From<electrocad_units::QuantityError> for SimError {
    fn from(error: electrocad_units::QuantityError) -> Self {
        Self::Quantity(error.to_string())
    }
}

impl From<io::Error> for SimError {
    fn from(error: io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

/// Advances the deterministic model by at most `requested_dt` seconds.
///
/// Circuit current is solved algebraically. The two first-order thermal nodes
/// are integrated analytically under constant step power; electrical resistance
/// uses the time-average node temperature, found by fixed-point iteration.
/// The configured tolerances are fixed by this crate version.
pub fn step(
    model: &SimulationModel,
    state: &mut SimulationState,
    requested_dt: Seconds,
) -> Result<StepReport, SimError> {
    let requested_dt = requested_dt.get();
    if !requested_dt.is_finite() || requested_dt <= 0.0 {
        return Err(SimError::InvalidTimeStep(requested_dt));
    }
    if let Some(event) = state.stopped {
        return Err(SimError::AlreadyStopped(event));
    }

    let config = &model.config;
    let instant = solve_coupled_step(model, state.wire_temperatures, 0.0)?;
    let terminal = instant.terminal_voltage;

    // Check the instantaneous operating point first. If the endpoint moves across
    // the threshold as wire temperature changes, the event is localized below.
    if terminal.get() <= config.battery.cutoff_voltage.get() {
        let event = StopEvent::VoltageCutoff {
            time: state.time,
            terminal_voltage: terminal,
        };
        let mut next_state = state.clone();
        next_state.stopped = Some(event);
        let report = report_from_solve(&next_state, instant, Seconds::ZERO, Some(event))?;
        *state = next_state;
        return Ok(report);
    }

    let full_step = solve_coupled_step(model, state.wire_temperatures, requested_dt)?;
    let capacity_coulombs = config.battery.capacity.get() * 3_600.0;
    let available_coulombs =
        (state.state_of_charge - config.battery.cutoff_soc) * capacity_coulombs;
    let soc_event = locate_soc_cutoff(
        model,
        state.wire_temperatures,
        requested_dt,
        available_coulombs,
        full_step,
    )?;
    let voltage_event = if full_step.terminal_voltage.get() <= config.battery.cutoff_voltage.get() {
        Some(locate_voltage_cutoff(
            model,
            state.wire_temperatures,
            requested_dt,
            config.battery.cutoff_voltage.get(),
            full_step,
        )?)
    } else {
        None
    };
    let (elapsed_seconds, final_solve, event_kind) = match (soc_event, voltage_event) {
        (Some((soc_time, _soc_solve)), Some((voltage_time, voltage_solve)))
            if voltage_time < soc_time =>
        {
            (voltage_time, voltage_solve, Some(false))
        }
        (Some((soc_time, soc_solve)), Some((_voltage_time, _voltage_solve))) => {
            (soc_time, soc_solve, Some(true))
        }
        (Some((soc_time, soc_solve)), None) => (soc_time, soc_solve, Some(true)),
        (None, Some((voltage_time, voltage_solve))) => (voltage_time, voltage_solve, Some(false)),
        (None, None) => (requested_dt, full_step, None),
    };
    let elapsed = Seconds::new(elapsed_seconds)?;
    let soc_loss = final_solve.current.get() * elapsed_seconds / capacity_coulombs;
    let new_soc = if event_kind == Some(true) {
        config.battery.cutoff_soc
    } else {
        (state.state_of_charge - soc_loss).max(config.battery.cutoff_soc)
    };
    let next_time = advance_simulation_clock(state.time, elapsed)?;

    let wire_heat_change = final_solve.wire_thermal_energy_change.iter().sum::<f64>();
    let wire_heat_ambient = final_solve.wire_heat_to_ambient.iter().sum::<f64>();
    let battery_chemical =
        config.battery.nominal_voltage.get() * final_solve.current.get() * elapsed_seconds;
    let battery_heat = final_solve.current.get().powi(2)
        * config.battery.internal_resistance.get()
        * elapsed_seconds;
    let load_energy =
        final_solve.current.get().powi(2) * config.load_resistance.get() * elapsed_seconds;

    let delta_energy = EnergyLedger {
        battery_chemical_decrease: Joules::new(battery_chemical)?,
        battery_internal_heat: Joules::new(battery_heat)?,
        load_energy: Joules::new(load_energy)?,
        wire_stored_heat: Joules::new(wire_heat_change)?,
        wire_heat_to_ambient: Joules::new(wire_heat_ambient)?,
    };

    let mut next_state = state.clone();
    next_state.time = next_time;
    next_state.state_of_charge = new_soc;
    next_state.wire_temperatures = final_solve.wire_end_temperatures;
    next_state.energy = add_ledgers(state.energy, delta_energy)?;

    let event = match event_kind {
        Some(true) => Some(StopEvent::StateOfChargeCutoff {
            time: next_state.time,
            state_of_charge: new_soc,
        }),
        Some(false) => Some(StopEvent::VoltageCutoff {
            time: next_state.time,
            terminal_voltage: final_solve.terminal_voltage,
        }),
        None => None,
    };
    next_state.stopped = event;
    let report = report_from_solve(&next_state, final_solve, elapsed, event)?;
    *state = next_state;
    Ok(report)
}

/// Selects a positive step no larger than `max_step` whose rounded endpoint is at
/// or before `target_time`. The target must be strictly later than the current time.
///
/// At a nonzero current time, returns `None` if the target is the next representable
/// time. Rounding a previous step can leave this one-ULP gap. Treating it as
/// complete avoids integrating a separate physical step solely to correct the clock.
/// At zero, even the smallest representable positive target receives a step.
pub fn time_step_to_target(
    current_time: Seconds,
    target_time: Seconds,
    max_step: Seconds,
) -> Result<Option<Seconds>, SimError> {
    let current = current_time.get();
    let target = target_time.get();
    validate_target_and_max_step(current_time, target_time, max_step)?;
    if current != 0.0 && current.next_up() == target {
        return Ok(None);
    }

    let mut dt = (target - current).min(max_step.get());
    // Subtracting to form the interval and adding it back can both round.
    while current + dt > target {
        dt = dt.next_down();
    }
    let step = Seconds::new(dt)?;
    let endpoint = advance_simulation_clock(current_time, step)?;
    if endpoint.get() > target {
        return Err(SimError::TimeStepBelowClockResolution { current_time, step });
    }
    Ok(Some(step))
}

fn validate_target_and_max_step(
    current_time: Seconds,
    target_time: Seconds,
    max_step: Seconds,
) -> Result<(), SimError> {
    if target_time.get() <= current_time.get() {
        return Err(SimError::InvalidEndTime(target_time.get()));
    }
    if !max_step.get().is_finite() || max_step.get() <= 0.0 {
        return Err(SimError::InvalidTimeStep(max_step.get()));
    }
    Ok(())
}

/// Adds a positive elapsed interval while ensuring binary64 clock rounding does
/// not materially change the requested physical interval. The tolerance scales
/// with the interval, not with absolute simulation time: a large clock value
/// cannot make a disproportionately large elapsed-time error appear acceptable.
fn advance_simulation_clock(current_time: Seconds, elapsed: Seconds) -> Result<Seconds, SimError> {
    let current = current_time.get();
    let requested = elapsed.get();
    if requested == 0.0 {
        return Ok(current_time);
    }

    let endpoint = current + requested;
    let actual = endpoint - current;
    // Endpoint addition error follows the magnitude of the clock, not the step.
    // Bound its normal binary64 rounding with a small epsilon-scaled allowance,
    // but cap that allowance so clock resolution can never distort one step by
    // more than one part per billion of its requested interval.
    const MAX_RELATIVE_CLOCK_ERROR: f64 = 1.0e-9;
    let rounding_tolerance = 8.0 * f64::EPSILON * current.abs().max(endpoint.abs());
    let relative_tolerance = MAX_RELATIVE_CLOCK_ERROR * requested.abs();
    let tolerance = rounding_tolerance.min(relative_tolerance);
    if !endpoint.is_finite()
        || !actual.is_finite()
        || actual <= 0.0
        || (actual - requested).abs() > tolerance
    {
        return Err(SimError::TimeStepBelowClockResolution {
            current_time,
            step: elapsed,
        });
    }
    Ok(Seconds::new(endpoint)?)
}

/// Runs in simulation time until `end_time` (within the one-ULP rule of
/// [`time_step_to_target`]) or a battery cutoff event.
pub fn run_until(
    model: &SimulationModel,
    mut state: SimulationState,
    end_time: Seconds,
    max_step: Seconds,
) -> Result<RunSummary, SimError> {
    validate_target_and_max_step(state.time, end_time, max_step)?;
    if let Some(event) = state.stopped {
        return Err(SimError::AlreadyStopped(event));
    }
    let mut next_step = time_step_to_target(state.time, end_time, max_step)?;

    let mut reports = Vec::new();
    while let Some(dt) = next_step {
        let report = step(model, &mut state, dt)?;
        let stopped = report.stop_event.is_some();
        reports.push(report);
        if stopped || state.time == end_time {
            break;
        }
        next_step = time_step_to_target(state.time, end_time, max_step)?;
    }
    Ok(RunSummary {
        final_state: state,
        reports,
    })
}

/// Writes each step as a CSV row, including cumulative energy and conservation residual.
pub fn write_csv<W: Write>(reports: &[StepReport], mut writer: W) -> Result<(), SimError> {
    writeln!(writer, "time_s,elapsed_s,soc,current_a,battery_ocv_v,battery_terminal_v,load_voltage_v,load_power_w,wire1_average_temperature_c,wire2_average_temperature_c,wire1_resistance_ohm,wire2_resistance_ohm,wire1_drop_v,wire2_drop_v,wire1_temperature_c,wire2_temperature_c,wire1_power_w,wire2_power_w,chemical_decrease_j,battery_internal_heat_j,load_energy_j,wire_stored_heat_j,wire_heat_to_ambient_j,energy_residual_j,stop_event,energy_accounting_scope")?;
    for report in reports {
        let stop = match report.stop_event {
            Some(StopEvent::VoltageCutoff { .. }) => "voltage_cutoff",
            Some(StopEvent::StateOfChargeCutoff { .. }) => "soc_cutoff",
            None => "",
        };
        writeln!(
            writer,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            report.time.get(),
            report.elapsed.get(),
            report.state_of_charge,
            report.current.get(),
            report.battery_open_circuit_voltage.get(),
            report.battery_terminal_voltage.get(),
            report.load_voltage.get(),
            report.load_power.get(),
            report.conductor_average_temperatures[0].get(),
            report.conductor_average_temperatures[1].get(),
            report.conductor_resistances[0].get(),
            report.conductor_resistances[1].get(),
            report.conductor_voltage_drops[0].get(),
            report.conductor_voltage_drops[1].get(),
            report.conductor_temperatures[0].get(),
            report.conductor_temperatures[1].get(),
            report.conductor_powers[0].get(),
            report.conductor_powers[1].get(),
            report.energy.battery_chemical_decrease.get(),
            report.energy.battery_internal_heat.get(),
            report.energy.load_energy.get(),
            report.energy.wire_stored_heat.get(),
            report.energy.wire_heat_to_ambient.get(),
            report.energy_residual.get(),
            stop,
            report.energy_accounting_scope.as_str(),
        )?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct CoupledSolve {
    open_circuit_voltage: Volts,
    current: electrocad_units::Amps,
    terminal_voltage: Volts,
    load_voltage: Volts,
    wire_average_temperatures: [Celsius; 2],
    wire_resistances: [Ohms; 2],
    wire_drops: [Volts; 2],
    wire_end_temperatures: [Celsius; 2],
    wire_powers: [Watts; 2],
    wire_thermal_energy_change: [f64; 2],
    wire_heat_to_ambient: [f64; 2],
}

fn solve_coupled_step(
    model: &SimulationModel,
    initial_temperatures: [Celsius; 2],
    dt: f64,
) -> Result<CoupledSolve, SimError> {
    let config = &model.config;
    let ocv = config.battery.nominal_voltage.get();
    let base_resistance = config.battery.internal_resistance.get() + config.load_resistance.get();
    let mut current = ocv
        / (base_resistance
            + config.conductors[0]
                .resistance_at(initial_temperatures[0])?
                .get()
            + config.conductors[1]
                .resistance_at(initial_temperatures[1])?
                .get());

    for _ in 0..NEWTON_MAX_ITERATIONS {
        let thermal = [
            advance_wire_thermal(
                config.conductors[0],
                initial_temperatures[0],
                config.ambient_temperature,
                config.convection_coefficient,
                current,
                dt,
            )?,
            advance_wire_thermal(
                config.conductors[1],
                initial_temperatures[1],
                config.ambient_temperature,
                config.convection_coefficient,
                current,
                dt,
            )?,
        ];
        let resistances = [
            config.conductors[0].resistance_at(thermal[0].average_temperature)?,
            config.conductors[1].resistance_at(thermal[1].average_temperature)?,
        ];
        let updated_current = ocv / (base_resistance + resistances[0].get() + resistances[1].get());
        if !updated_current.is_finite() || updated_current <= 0.0 {
            return Err(SimError::InvalidConfiguration(
                "calculated discharge current is not positive and finite",
            ));
        }
        let error = (updated_current - current).abs();
        current = updated_current;
        if error <= NEWTON_RELATIVE_TOLERANCE * current.max(1.0) {
            let thermal = [
                advance_wire_thermal(
                    config.conductors[0],
                    initial_temperatures[0],
                    config.ambient_temperature,
                    config.convection_coefficient,
                    current,
                    dt,
                )?,
                advance_wire_thermal(
                    config.conductors[1],
                    initial_temperatures[1],
                    config.ambient_temperature,
                    config.convection_coefficient,
                    current,
                    dt,
                )?,
            ];
            let resistances = [
                config.conductors[0].resistance_at(thermal[0].average_temperature)?,
                config.conductors[1].resistance_at(thermal[1].average_temperature)?,
            ];
            let wire_drops = [
                Volts::new(current * resistances[0].get())?,
                Volts::new(current * resistances[1].get())?,
            ];
            let terminal_voltage =
                Volts::new(ocv - current * config.battery.internal_resistance.get())?;
            let load_voltage = Volts::new(current * config.load_resistance.get())?;
            let wire_powers = [
                Watts::new(current * wire_drops[0].get())?,
                Watts::new(current * wire_drops[1].get())?,
            ];
            return Ok(CoupledSolve {
                open_circuit_voltage: config.battery.nominal_voltage,
                current: electrocad_units::Amps::new(current)?,
                terminal_voltage,
                load_voltage,
                wire_average_temperatures: [
                    thermal[0].average_temperature,
                    thermal[1].average_temperature,
                ],
                wire_resistances: resistances,
                wire_drops,
                wire_end_temperatures: [thermal[0].end_temperature, thermal[1].end_temperature],
                wire_powers,
                wire_thermal_energy_change: [
                    thermal[0].stored_energy_change,
                    thermal[1].stored_energy_change,
                ],
                wire_heat_to_ambient: [thermal[0].ambient_heat, thermal[1].ambient_heat],
            });
        }
    }
    Err(SimError::ThermalSolveDidNotConverge)
}

fn locate_soc_cutoff(
    model: &SimulationModel,
    initial_temperatures: [Celsius; 2],
    max_dt: f64,
    available_coulombs: f64,
    full_step: CoupledSolve,
) -> Result<Option<(f64, CoupledSolve)>, SimError> {
    if full_step.current.get() * max_dt < available_coulombs {
        return Ok(None);
    }
    let mut low = 0.0;
    let mut high = max_dt;
    let mut high_solve = full_step;
    let tolerance = EVENT_RELATIVE_TIME_TOLERANCE * max_dt.max(1.0);
    for _ in 0..NEWTON_MAX_ITERATIONS {
        if high - low <= tolerance {
            break;
        }
        let middle = (low + high) / 2.0;
        let candidate = solve_coupled_step(model, initial_temperatures, middle)?;
        if candidate.current.get() * middle >= available_coulombs {
            high = middle;
            high_solve = candidate;
        } else {
            low = middle;
        }
    }
    Ok(Some((high, high_solve)))
}

fn locate_voltage_cutoff(
    model: &SimulationModel,
    initial_temperatures: [Celsius; 2],
    max_dt: f64,
    cutoff_voltage: f64,
    full_step: CoupledSolve,
) -> Result<(f64, CoupledSolve), SimError> {
    let mut low = 0.0;
    let mut high = max_dt;
    let mut high_solve = full_step;
    let tolerance = EVENT_RELATIVE_TIME_TOLERANCE * max_dt.max(1.0);
    for _ in 0..NEWTON_MAX_ITERATIONS {
        if high - low <= tolerance {
            break;
        }
        let middle = (low + high) / 2.0;
        let candidate = solve_coupled_step(model, initial_temperatures, middle)?;
        if candidate.terminal_voltage.get() <= cutoff_voltage {
            high = middle;
            high_solve = candidate;
        } else {
            low = middle;
        }
    }
    Ok((high, high_solve))
}

struct ThermalAdvance {
    average_temperature: Celsius,
    end_temperature: Celsius,
    stored_energy_change: f64,
    ambient_heat: f64,
}

fn advance_wire_thermal(
    wire: WireConfig,
    initial_temperature: Celsius,
    ambient: Celsius,
    convection: WattsPerSquareMeterKelvin,
    current: f64,
    dt: f64,
) -> Result<ThermalAdvance, SimError> {
    let capacity = wire.thermal_capacity_j_per_k()?;
    let h_area = convection.get() * wire.external_area_m2()?;
    let thermal_rate = h_area / capacity;
    let x = thermal_rate * dt;
    let decay = (-x).exp();
    let phi = if x.abs() < 1.0e-8 {
        1.0 - x / 2.0 + x * x / 6.0
    } else {
        -(-x).exp_m1() / x
    };
    let context = ThermalStepContext {
        initial_c: initial_temperature.get(),
        ambient_c: ambient.get(),
        capacity_j_per_k: capacity,
        h_area_w_per_k: h_area,
        dt_s: dt,
        decay,
        phi,
    };

    // Find a constant step power consistent with the wire's resistance at its
    // time-average temperature. For each trial power, the thermal RC equation is
    // solved analytically; Joule power is then updated and iterated to convergence.
    let mut power = current * current * wire.resistance_at(initial_temperature)?.get();
    let mut result = (initial_temperature.get(), initial_temperature.get(), 0.0);
    let mut converged = false;
    for _ in 0..NEWTON_MAX_ITERATIONS {
        result = thermal_solution(context, power);
        let average_temperature = Celsius::new(result.1)?;
        let updated_power = current * current * wire.resistance_at(average_temperature)?.get();
        if (updated_power - power).abs() <= NEWTON_RELATIVE_TOLERANCE * updated_power.max(1.0) {
            power = updated_power;
            result = thermal_solution(context, power);
            converged = true;
            break;
        }
        power = updated_power;
    }
    if !converged {
        return Err(SimError::ThermalSolveDidNotConverge);
    }
    let end_temperature = Celsius::new(result.0)?;
    let average_temperature = Celsius::new(result.1)?;
    validate_material_temperature(wire.material, end_temperature)?;
    validate_material_temperature(wire.material, average_temperature)?;
    let stored_energy_change = capacity * (result.0 - initial_temperature.get());
    let ambient_heat = result.2;
    Ok(ThermalAdvance {
        average_temperature,
        end_temperature,
        stored_energy_change,
        ambient_heat,
    })
}

#[derive(Clone, Copy)]
struct ThermalStepContext {
    initial_c: f64,
    ambient_c: f64,
    capacity_j_per_k: f64,
    h_area_w_per_k: f64,
    dt_s: f64,
    decay: f64,
    phi: f64,
}

fn thermal_solution(context: ThermalStepContext, power_w: f64) -> (f64, f64, f64) {
    if context.h_area_w_per_k > 0.0 {
        let initial_excess = context.initial_c - context.ambient_c;
        let forced_excess = power_w / context.h_area_w_per_k;
        let end_c = context.ambient_c
            + initial_excess * context.decay
            + forced_excess * (1.0 - context.decay);
        let average_c =
            context.ambient_c + initial_excess * context.phi + forced_excess * (1.0 - context.phi);
        // Integral of hA*(T - Tambient) over the step.
        let heat_to_ambient = context.h_area_w_per_k
            * (initial_excess * context.dt_s * context.phi
                + forced_excess * context.dt_s * (1.0 - context.phi));
        (end_c, average_c, heat_to_ambient)
    } else {
        let end_c = context.initial_c + power_w * context.dt_s / context.capacity_j_per_k;
        (end_c, (context.initial_c + end_c) / 2.0, 0.0)
    }
}

fn report_from_solve(
    state: &SimulationState,
    solved: CoupledSolve,
    elapsed: Seconds,
    stop_event: Option<StopEvent>,
) -> Result<StepReport, SimError> {
    Ok(StepReport {
        time: state.time,
        elapsed,
        state_of_charge: state.state_of_charge,
        battery_open_circuit_voltage: solved.open_circuit_voltage,
        battery_terminal_voltage: solved.terminal_voltage,
        current: solved.current,
        load_voltage: solved.load_voltage,
        load_power: Watts::new(solved.current.get() * solved.load_voltage.get())?,
        conductor_average_temperatures: solved.wire_average_temperatures,
        conductor_resistances: solved.wire_resistances,
        conductor_voltage_drops: solved.wire_drops,
        conductor_temperatures: solved.wire_end_temperatures,
        conductor_powers: solved.wire_powers,
        energy: state.energy,
        energy_accounting_scope: EnergyAccountingScope::BatteryReservoirAndConductors,
        energy_residual: state.energy.residual()?,
        stop_event,
    })
}

fn add_ledgers(a: EnergyLedger, b: EnergyLedger) -> Result<EnergyLedger, SimError> {
    Ok(EnergyLedger {
        battery_chemical_decrease: Joules::new(
            a.battery_chemical_decrease.get() + b.battery_chemical_decrease.get(),
        )?,
        battery_internal_heat: Joules::new(
            a.battery_internal_heat.get() + b.battery_internal_heat.get(),
        )?,
        load_energy: Joules::new(a.load_energy.get() + b.load_energy.get())?,
        wire_stored_heat: Joules::new(a.wire_stored_heat.get() + b.wire_stored_heat.get())?,
        wire_heat_to_ambient: Joules::new(
            a.wire_heat_to_ambient.get() + b.wire_heat_to_ambient.get(),
        )?,
    })
}

fn validate_config(config: &SimulationConfig) -> Result<(), SimError> {
    let battery = config.battery;
    validate_positive("battery nominal voltage", battery.nominal_voltage.get())?;
    validate_positive("battery capacity", battery.capacity.get())?;
    let capacity_coulombs = battery.capacity.get() * 3_600.0;
    validate_positive("derived battery charge capacity", capacity_coulombs)?;
    let modeled_chemical_energy = battery.nominal_voltage.get() * capacity_coulombs;
    validate_positive("derived battery chemical energy", modeled_chemical_energy)?;
    validate_nonnegative(
        "battery internal resistance",
        battery.internal_resistance.get(),
    )?;
    validate_nonnegative("battery cutoff voltage", battery.cutoff_voltage.get())?;
    if battery.cutoff_voltage.get() >= battery.nominal_voltage.get() {
        return Err(SimError::InvalidConfiguration(
            "battery cutoff voltage must be below nominal voltage",
        ));
    }
    if !(0.0..=1.0).contains(&battery.initial_soc) || !battery.initial_soc.is_finite() {
        return Err(SimError::InvalidConfiguration(
            "initial state of charge must be in [0, 1]",
        ));
    }
    if !(0.0..=1.0).contains(&battery.cutoff_soc)
        || !battery.cutoff_soc.is_finite()
        || battery.cutoff_soc >= battery.initial_soc
    {
        return Err(SimError::InvalidConfiguration(
            "cutoff state of charge must be in [0, initial SOC)",
        ));
    }
    validate_positive("load resistance", config.load_resistance.get())?;
    validate_nonnegative(
        "convection coefficient",
        config.convection_coefficient.get(),
    )?;
    validate_temperature(config.ambient_temperature)?;
    let mut maximum_loop_resistance =
        battery.internal_resistance.get() + config.load_resistance.get();
    for i in 0..2 {
        let wire = config.conductors[i];
        validate_awg(wire.awg)?;
        validate_positive("wire length", wire.length.get())?;
        // The lumped wire state approaches ambient over time. Require ambient
        // to remain inside each selected profile's supported range so a valid
        // configuration cannot eventually force unannounced extrapolation.
        validate_material_temperature(wire.material, config.ambient_temperature)?;
        validate_temperature(config.initial_wire_temperatures[i])?;
        validate_material_temperature(wire.material, config.initial_wire_temperatures[i])?;
        wire.cross_section_area()?;
        let thermal_capacity = wire.thermal_capacity_j_per_k()?;
        let surface_area = wire.external_area_m2()?;
        let h_area = config.convection_coefficient.get() * surface_area;
        validate_nonnegative("derived convection conductance", h_area)?;
        let thermal_rate = h_area / thermal_capacity;
        validate_nonnegative("derived thermal rate", thermal_rate)?;
        let (min_temperature_c, max_temperature_c) = wire.material.valid_temperature_range_c();
        let max_temperature = Celsius::new(max_temperature_c)?;
        maximum_loop_resistance += wire.resistance_at(max_temperature)?.get();
        wire.resistance_at(Celsius::new(min_temperature_c)?)?;
    }
    validate_positive(
        "maximum loop resistance over material range",
        maximum_loop_resistance,
    )?;
    let initial_loop_resistance = battery.internal_resistance.get()
        + config.load_resistance.get()
        + config.conductors[0]
            .resistance_at(config.initial_wire_temperatures[0])?
            .get()
        + config.conductors[1]
            .resistance_at(config.initial_wire_temperatures[1])?
            .get();
    let initial_current = battery.nominal_voltage.get() / initial_loop_resistance;
    if !initial_current.is_finite() || initial_current <= 0.0 {
        return Err(SimError::InvalidConfiguration(
            "initial discharge current must be positive and finite",
        ));
    }
    Ok(())
}

fn validate_awg(awg: u8) -> Result<(), SimError> {
    if awg > 40 {
        Err(SimError::InvalidConfiguration(
            "AWG must be in the supported range 0 through 40",
        ))
    } else {
        Ok(())
    }
}

fn validate_material_temperature(material: Material, temperature: Celsius) -> Result<(), SimError> {
    validate_temperature(temperature)?;
    let profile = material.profile();
    if !(profile.valid_temperature_min_c..=profile.valid_temperature_max_c)
        .contains(&temperature.get())
    {
        return Err(SimError::InvalidConfiguration(match material {
            Material::Copper => "Copper IACS profile is limited to 0 °C through 200 °C",
            Material::Aluminum => "Aluminum 1350 EC H1x profile is limited to 20 °C through 100 °C",
        }));
    }
    Ok(())
}

fn validate_temperature(temperature: Celsius) -> Result<(), SimError> {
    if temperature.get() <= -273.15 {
        Err(SimError::InvalidConfiguration(
            "temperature must be above absolute zero",
        ))
    } else {
        Ok(())
    }
}

fn validate_positive(name: &'static str, value: f64) -> Result<(), SimError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(SimError::InvalidConfiguration(name))
    }
}

fn validate_nonnegative(name: &'static str, value: f64) -> Result<(), SimError> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(SimError::InvalidConfiguration(name))
    }
}

/// Default demonstrator used by the CLI and examples.
pub fn demonstration_model() -> Result<SimulationModel, SimError> {
    let copper_wire = WireConfig::from_awg(Material::Copper, 12, Meters::new(2.0)?);
    SimulationModel::new(SimulationConfig {
        battery: BatteryConfig {
            nominal_voltage: Volts::new(48.0)?,
            capacity: AmpHours::new(20.0)?,
            internal_resistance: Ohms::new(0.08)?,
            cutoff_voltage: Volts::new(40.0)?,
            cutoff_soc: 0.05,
            initial_soc: 1.0,
        },
        conductors: [copper_wire; 2],
        load_resistance: Ohms::new(24.0)?,
        ambient_temperature: Celsius::new(25.0)?,
        initial_wire_temperatures: [Celsius::new(25.0)?; 2],
        convection_coefficient: WattsPerSquareMeterKelvin::new(10.0)?,
    })
}

impl fmt::Display for StopEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VoltageCutoff {
                time,
                terminal_voltage,
            } => {
                write!(f, "battery voltage cutoff at {time} ({terminal_voltage})")
            }
            Self::StateOfChargeCutoff {
                time,
                state_of_charge,
            } => {
                write!(f, "battery SOC cutoff at {time} (SOC {state_of_charge:.6})")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discharge_roles_keep_stable_semantic_keys() {
        assert_eq!(
            DischargeRoleId::ALL.map(DischargeRoleId::stable_key),
            [
                "battery",
                "outbound_conductor",
                "return_conductor",
                "resistive_load",
            ]
        );
    }

    #[test]
    fn discharge_wire_roles_map_to_fixed_storage_slots() {
        assert_eq!(
            DischargeRoleId::OutboundConductor.conductor_index(),
            Some(0)
        );
        assert_eq!(DischargeRoleId::ReturnConductor.conductor_index(), Some(1));
        assert_eq!(DischargeRoleId::Battery.conductor_index(), None);
        assert_eq!(DischargeRoleId::ResistiveLoad.conductor_index(), None);
    }

    fn config(material: Material) -> SimulationConfig {
        let wire = WireConfig::from_awg(material, 12, Meters::new(2.0).unwrap());
        SimulationConfig {
            battery: BatteryConfig {
                nominal_voltage: Volts::new(48.0).unwrap(),
                capacity: AmpHours::new(20.0).unwrap(),
                internal_resistance: Ohms::new(0.08).unwrap(),
                cutoff_voltage: Volts::new(40.0).unwrap(),
                cutoff_soc: 0.05,
                initial_soc: 1.0,
            },
            conductors: [wire; 2],
            load_resistance: Ohms::new(24.0).unwrap(),
            ambient_temperature: Celsius::new(25.0).unwrap(),
            initial_wire_temperatures: [Celsius::new(25.0).unwrap(); 2],
            convection_coefficient: WattsPerSquareMeterKelvin::new(10.0).unwrap(),
        }
    }

    fn independent_copper_wire_properties(wire: WireConfig, temperature_c: f64) -> (f64, f64, f64) {
        let diameter_m = 0.127e-3 * 92.0_f64.powf((36.0 - f64::from(wire.awg)) / 39.0);
        let area_m2 = std::f64::consts::PI * diameter_m.powi(2) / 4.0;
        let resistance_ohm =
            1.7241e-8 * wire.length.get() / area_m2 * (1.0 + 0.00393 * (temperature_c - 20.0));
        let thermal_capacity_j_per_k = area_m2 * wire.length.get() * 8_890.0 * 385.1;
        let external_area_m2 = std::f64::consts::PI * diameter_m * wire.length.get();
        (resistance_ohm, thermal_capacity_j_per_k, external_area_m2)
    }

    fn independent_step_energy_reference(
        cfg: &SimulationConfig,
        report: &StepReport,
        initial_wire_temperatures: [Celsius; 2],
    ) -> (EnergyLedger, f64) {
        let current_a = report.current.get();
        let elapsed_s = report.elapsed.get();
        let mut wire_stored_heat_j = 0.0;
        let mut wire_ambient_heat_j = 0.0;
        for (index, initial_temperature) in initial_wire_temperatures.iter().copied().enumerate() {
            let wire = cfg.conductors[index];
            let (_, capacity_j_per_k, external_area_m2) = independent_copper_wire_properties(
                wire,
                report.conductor_average_temperatures[index].get(),
            );
            wire_stored_heat_j += capacity_j_per_k
                * (report.conductor_temperatures[index].get() - initial_temperature.get());
            wire_ambient_heat_j += cfg.convection_coefficient.get()
                * external_area_m2
                * (report.conductor_average_temperatures[index].get()
                    - cfg.ambient_temperature.get())
                * elapsed_s;
        }
        let wire_joule_energy_j = (0..2)
            .map(|index| {
                let (resistance_ohm, _, _) = independent_copper_wire_properties(
                    cfg.conductors[index],
                    report.conductor_average_temperatures[index].get(),
                );
                current_a.powi(2) * resistance_ohm * elapsed_s
            })
            .sum::<f64>();

        (
            EnergyLedger {
                battery_chemical_decrease: Joules::new(
                    cfg.battery.nominal_voltage.get() * current_a * elapsed_s,
                )
                .unwrap(),
                battery_internal_heat: Joules::new(
                    current_a.powi(2) * cfg.battery.internal_resistance.get() * elapsed_s,
                )
                .unwrap(),
                load_energy: Joules::new(current_a.powi(2) * cfg.load_resistance.get() * elapsed_s)
                    .unwrap(),
                wire_stored_heat: Joules::new(wire_stored_heat_j).unwrap(),
                wire_heat_to_ambient: Joules::new(wire_ambient_heat_j).unwrap(),
            },
            wire_joule_energy_j,
        )
    }

    fn assert_cutoff_energy_matches_reference(
        report: &StepReport,
        expected: EnergyLedger,
        expected_wire_joule_j: f64,
    ) {
        // This fixture-specific 1e-7 J comparison bound covers f64 arithmetic
        // noise in the independently recomputed terms while remaining small
        // relative to the checked energy transfers. It is not a general ledger
        // acceptance tolerance.
        let tolerance_j = 1.0e-7;
        assert!(expected.residual().unwrap().get().abs() <= tolerance_j);
        for (name, actual, expected) in [
            (
                "battery chemical decrease",
                report.energy.battery_chemical_decrease.get(),
                expected.battery_chemical_decrease.get(),
            ),
            (
                "battery internal heat",
                report.energy.battery_internal_heat.get(),
                expected.battery_internal_heat.get(),
            ),
            (
                "load energy",
                report.energy.load_energy.get(),
                expected.load_energy.get(),
            ),
            (
                "wire stored heat",
                report.energy.wire_stored_heat.get(),
                expected.wire_stored_heat.get(),
            ),
            (
                "wire heat to ambient",
                report.energy.wire_heat_to_ambient.get(),
                expected.wire_heat_to_ambient.get(),
            ),
        ] {
            assert!(
                (actual - expected).abs() <= tolerance_j,
                "{name}: actual {actual} J, independent reference {expected} J"
            );
        }
        assert!(
            (report.energy.wire_stored_heat.get() + report.energy.wire_heat_to_ambient.get()
                - expected_wire_joule_j)
                .abs()
                <= tolerance_j,
            "wire store plus ambient heat must match independent I²R input"
        );
        assert!(
            report.energy_residual.get().abs() <= tolerance_j,
            "whole-run energy residual {} J exceeds {tolerance_j} J",
            report.energy_residual.get()
        );
        assert_eq!(report.energy.residual().unwrap(), report.energy_residual);
    }

    #[test]
    fn built_in_profiles_expose_source_linked_si_metadata() {
        let copper = Material::Copper.profile();
        assert_eq!(
            copper.profile_name,
            "Copper IACS / standard annealed conductor"
        );
        assert_eq!(copper.reference_temperature_c, 20.0);
        assert_eq!(copper.resistivity_ohm_m_at_reference_temperature, 1.7241e-8);
        assert_eq!(copper.resistance_temperature_coefficient_per_k, 0.00393);
        assert_eq!(copper.density_kg_per_m3, 8_890.0);
        assert_eq!(copper.specific_heat_j_per_kg_k, 385.1);
        assert_eq!(
            [
                copper.valid_temperature_min_c,
                copper.valid_temperature_max_c
            ],
            [0.0, 200.0]
        );
        assert!(!copper.sources.is_empty());
        assert!(copper
            .uncertainty_note
            .contains("formal measurement uncertainties"));
        assert!(Material::Copper.display_name().contains("IACS"));

        let aluminum = Material::Aluminum.profile();
        assert_eq!(aluminum.profile_name, "Aluminum 1350 EC H1x maximum");
        assert_eq!(aluminum.reference_temperature_c, 20.0);
        assert_eq!(aluminum.resistivity_ohm_m_at_reference_temperature, 28.2e-9);
        assert_eq!(aluminum.resistance_temperature_coefficient_per_k, 0.00408);
        assert_eq!(aluminum.density_kg_per_m3, 2_705.0);
        assert_eq!(aluminum.specific_heat_j_per_kg_k, 900.0);
        assert_eq!(
            [
                aluminum.valid_temperature_min_c,
                aluminum.valid_temperature_max_c
            ],
            [20.0, 100.0]
        );
        assert!(aluminum.provenance.contains("±"));
        assert!(aluminum.uncertainty_note.contains("specification maximum"));
        assert!(aluminum
            .sources
            .iter()
            .any(|source| source.contains("doi.org")));
    }

    #[test]
    fn awg_12_area_matches_nominal_reference() {
        let area_m2 = WireConfig::from_awg(Material::Copper, 12, Meters::new(1.0).unwrap())
            .cross_section_area()
            .unwrap()
            .get();
        assert!((area_m2 * 1.0e6 - 3.3088).abs() < 0.002);
    }

    #[test]
    fn initial_current_obeys_series_ohms_law() {
        let model = SimulationModel::new(config(Material::Copper)).unwrap();
        let mut state = model.initial_state();
        let report = step(&model, &mut state, Seconds::new(0.01).unwrap()).unwrap();
        let expected = 48.0
            / (0.08
                + 24.0
                + report.conductor_resistances[0].get()
                + report.conductor_resistances[1].get());
        assert!((report.current.get() - expected).abs() < 1.0e-11);
        assert_eq!(report.battery_open_circuit_voltage.get(), 48.0);
        assert!(report.battery_terminal_voltage.get() < report.battery_open_circuit_voltage.get());
        assert!(
            (report.battery_terminal_voltage.get()
                - report.load_voltage.get()
                - report
                    .conductor_voltage_drops
                    .iter()
                    .map(|v| v.get())
                    .sum::<f64>())
            .abs()
                < 1.0e-9
        );
    }

    #[test]
    fn thevenin_voltage_sag_and_joule_heating_match_independent_reference() {
        let mut cfg = config(Material::Copper);
        cfg.load_resistance = Ohms::new(1.0).unwrap();
        cfg.convection_coefficient = WattsPerSquareMeterKelvin::new(0.0).unwrap();
        let dt_s = 1.0;
        let model = SimulationModel::new(cfg.clone()).unwrap();
        let mut state = model.initial_state();
        let report = step(&model, &mut state, Seconds::new(dt_s).unwrap()).unwrap();

        // Independently expand the AWG diameter/area and copper resistance law
        // at each reported average temperature. From those
        // resistances, calculate the Thevenin-series current without using the
        // solver's resistance or current outputs as inputs to the reference.
        let reference_wire_resistances: [f64; 2] = std::array::from_fn(|index| {
            let wire = cfg.conductors[index];
            let gauge = f64::from(wire.awg);
            let diameter_m = 0.127e-3 * 92.0_f64.powf((36.0 - gauge) / 39.0);
            let area_m2 = std::f64::consts::PI * diameter_m.powi(2) / 4.0;
            let delta_temperature = report.conductor_average_temperatures[index].get() - 20.0;
            1.7241e-8 * wire.length.get() / area_m2 * (1.0 + 0.00393 * delta_temperature)
        });
        let expected_current = cfg.battery.nominal_voltage.get()
            / (cfg.battery.internal_resistance.get()
                + cfg.load_resistance.get()
                + reference_wire_resistances.iter().sum::<f64>());
        let expected_terminal_voltage = cfg.battery.nominal_voltage.get()
            - expected_current * cfg.battery.internal_resistance.get();
        let expected_load_power = expected_current.powi(2) * cfg.load_resistance.get();
        let expected_wire_powers =
            reference_wire_resistances.map(|resistance| expected_current.powi(2) * resistance);
        let expected_wire_joule_energy = expected_wire_powers.iter().sum::<f64>() * dt_s;

        // This is a one-second, high-current reference case. The current and
        // sag tolerances are far below the expected ~43 A / ~3.5 V values; the
        // power tolerance is 1e-9 W. With convection set to zero, the entire
        // wire Joule input must appear as increased wire thermal storage, within
        // 1e-8 J of the 1-second integrated I²R reference.
        assert!((report.current.get() - expected_current).abs() < 1.0e-8);
        assert!((report.battery_terminal_voltage.get() - expected_terminal_voltage).abs() < 1.0e-8);
        assert!((report.load_power.get() - expected_load_power).abs() < 1.0e-9);
        for (wire_index, expected_power) in expected_wire_powers.iter().copied().enumerate() {
            assert!((report.conductor_powers[wire_index].get() - expected_power).abs() < 1.0e-9);
        }
        assert!(report.energy.wire_heat_to_ambient.get().abs() < 1.0e-12);
        assert!((report.energy.wire_stored_heat.get() - expected_wire_joule_energy).abs() < 1.0e-8);
    }

    #[test]
    fn coupled_wire_heating_and_convection_match_independent_fixed_point() {
        let wire = WireConfig::from_awg(Material::Copper, 12, Meters::new(10.0).unwrap());
        let mut cfg = config(Material::Copper);
        cfg.conductors = [wire; 2];
        cfg.load_resistance = Ohms::new(1.0).unwrap();
        cfg.convection_coefficient = WattsPerSquareMeterKelvin::new(10.0).unwrap();
        cfg.ambient_temperature = Celsius::new(25.0).unwrap();
        cfg.initial_wire_temperatures = [Celsius::new(25.0).unwrap(); 2];

        let dt_s = 100.0;
        let model = SimulationModel::new(cfg.clone()).unwrap();
        let mut state = model.initial_state();
        let report = step(&model, &mut state, Seconds::new(dt_s).unwrap()).unwrap();

        // Independently solve the symmetric coupled circuit/thermal fixed
        // point. The temperature-dependent resistance law is linear, so for
        // each trial current the analytic average-temperature equation can be
        // solved in closed form before bisecting current.
        let initial_temperature_c = cfg.initial_wire_temperatures[0].get();
        let ambient_temperature_c = cfg.ambient_temperature.get();
        let (_, thermal_capacity_j_per_k, external_area_m2) =
            independent_copper_wire_properties(wire, 20.0);
        let h_area_w_per_k = cfg.convection_coefficient.get() * external_area_m2;
        let x = h_area_w_per_k * dt_s / thermal_capacity_j_per_k;
        let decay = (-x).exp();
        let phi = -(-x).exp_m1() / x;
        let average_base_c =
            ambient_temperature_c + (initial_temperature_c - ambient_temperature_c) * phi;
        let resistance_at_reference_ohm = independent_copper_wire_properties(wire, 20.0).0;
        let alpha_per_k = 0.00393;
        let resistance_constant = 1.0 - alpha_per_k * 20.0;

        let thermal_at_current = |current_a: f64| {
            let beta_k =
                current_a.powi(2) * resistance_at_reference_ohm * (1.0 - phi) / h_area_w_per_k;
            let average_temperature_c =
                (average_base_c + beta_k * resistance_constant) / (1.0 - beta_k * alpha_per_k);
            let resistance_ohm =
                resistance_at_reference_ohm * (1.0 + alpha_per_k * (average_temperature_c - 20.0));
            let power_w = current_a.powi(2) * resistance_ohm;
            let end_temperature_c = ambient_temperature_c
                + (initial_temperature_c - ambient_temperature_c) * decay
                + (power_w / h_area_w_per_k) * (1.0 - decay);
            let stored_heat_j =
                thermal_capacity_j_per_k * (end_temperature_c - initial_temperature_c);
            let ambient_heat_j =
                h_area_w_per_k * (average_temperature_c - ambient_temperature_c) * dt_s;
            (
                average_temperature_c,
                resistance_ohm,
                power_w,
                end_temperature_c,
                stored_heat_j,
                ambient_heat_j,
            )
        };
        let current_residual = |current_a: f64| {
            let resistance_ohm = thermal_at_current(current_a).1;
            current_a
                - cfg.battery.nominal_voltage.get()
                    / (cfg.battery.internal_resistance.get()
                        + cfg.load_resistance.get()
                        + 2.0 * resistance_ohm)
        };
        let mut lower_current_a = 0.0;
        let mut upper_current_a = cfg.battery.nominal_voltage.get()
            / (cfg.battery.internal_resistance.get() + cfg.load_resistance.get());
        assert!(current_residual(lower_current_a) < 0.0);
        assert!(current_residual(upper_current_a) > 0.0);
        for _ in 0..200 {
            let midpoint = lower_current_a + 0.5 * (upper_current_a - lower_current_a);
            if current_residual(midpoint) > 0.0 {
                upper_current_a = midpoint;
            } else {
                lower_current_a = midpoint;
            }
        }
        let expected_current_a = lower_current_a + 0.5 * (upper_current_a - lower_current_a);
        let (
            expected_average_temperature_c,
            expected_resistance_ohm,
            expected_wire_power_w,
            expected_end_temperature_c,
            expected_stored_heat_j_per_wire,
            expected_ambient_heat_j_per_wire,
        ) = thermal_at_current(expected_current_a);

        assert_eq!(report.stop_event, None);
        assert_eq!(report.time.get(), dt_s);
        assert_eq!(report.elapsed.get(), dt_s);
        assert!((report.current.get() - expected_current_a).abs() <= 1.0e-10);
        for index in 0..2 {
            assert!(
                (report.conductor_average_temperatures[index].get()
                    - expected_average_temperature_c)
                    .abs()
                    <= 1.0e-8
            );
            assert!(
                (report.conductor_temperatures[index].get() - expected_end_temperature_c).abs()
                    <= 1.0e-8
            );
            assert!(
                (report.conductor_resistances[index].get() - expected_resistance_ohm).abs()
                    <= 1.0e-12
            );
            assert!((report.conductor_powers[index].get() - expected_wire_power_w).abs() <= 1.0e-8);
        }

        let expected_wire_joule_energy_j = 2.0 * expected_wire_power_w * dt_s;
        let expected_wire_stored_heat_j = 2.0 * expected_stored_heat_j_per_wire;
        let expected_wire_ambient_heat_j = 2.0 * expected_ambient_heat_j_per_wire;
        assert!(
            (report.energy.wire_stored_heat.get() - expected_wire_stored_heat_j).abs() <= 1.0e-6
        );
        assert!(
            (report.energy.wire_heat_to_ambient.get() - expected_wire_ambient_heat_j).abs()
                <= 1.0e-6
        );
        assert!(
            (report.energy.wire_stored_heat.get() + report.energy.wire_heat_to_ambient.get()
                - expected_wire_joule_energy_j)
                .abs()
                <= 1.0e-6
        );
        let expected_battery_chemical_j =
            cfg.battery.nominal_voltage.get() * expected_current_a * dt_s;
        let expected_battery_internal_heat_j =
            expected_current_a.powi(2) * cfg.battery.internal_resistance.get() * dt_s;
        let expected_load_energy_j = expected_current_a.powi(2) * cfg.load_resistance.get() * dt_s;
        assert!(
            (report.energy.battery_chemical_decrease.get() - expected_battery_chemical_j).abs()
                <= 1.0e-5
        );
        assert!(
            (report.energy.battery_internal_heat.get() - expected_battery_internal_heat_j).abs()
                <= 1.0e-5
        );
        assert!((report.energy.load_energy.get() - expected_load_energy_j).abs() <= 1.0e-5);
        assert!(report.energy_residual.get().abs() <= 1.0e-7);
    }

    #[test]
    fn temperature_changes_wire_resistance_with_the_profile_resistance_law() {
        let wire = WireConfig::from_awg(Material::Copper, 12, Meters::new(2.0).unwrap());
        let r20 = wire
            .resistance_at(Celsius::new(20.0).unwrap())
            .unwrap()
            .get();
        let r100 = wire
            .resistance_at(Celsius::new(100.0).unwrap())
            .unwrap()
            .get();
        let expected = r20
            * (1.0
                + Material::Copper
                    .profile()
                    .resistance_temperature_coefficient_per_k
                    * 80.0);
        assert!((r100 - expected).abs() < 1.0e-12);
    }

    #[test]
    fn aluminum_resistance_matches_independent_geometry_reference() {
        let wire = WireConfig::from_awg(Material::Aluminum, 12, Meters::new(2.0).unwrap());
        let temperature_c = 80.0;
        let gauge = f64::from(wire.awg);
        let diameter_m = 0.127e-3 * 92.0_f64.powf((36.0 - gauge) / 39.0);
        let area_m2 = std::f64::consts::PI * diameter_m.powi(2) / 4.0;
        let rho20_ohm_m = 28.2e-9;
        let alpha_r_per_k = 0.00408;
        let expected = rho20_ohm_m * wire.length.get() / area_m2
            * (1.0 + alpha_r_per_k * (temperature_c - 20.0));
        let actual = wire
            .resistance_at(Celsius::new(temperature_c).unwrap())
            .unwrap()
            .get();

        // The reference expands AWG geometry and the Aluminum 1350 profile's
        // stated rho20 and effective wire-resistance coefficient independently
        // of `resistance_at`. 80 °C is inside the profile's 20–100 °C range;
        // 1e-12 Ω is far below the ~0.0213 Ω result and allows f64 roundoff.
        assert!((actual - expected).abs() < 1.0e-12);
    }

    #[test]
    fn soc_decrement_matches_independent_constant_current_reference() {
        let cfg = config(Material::Copper);
        let gauge = f64::from(cfg.conductors[0].awg);
        let diameter_m = 0.127e-3 * 92.0_f64.powf((36.0 - gauge) / 39.0);
        let area_m2 = std::f64::consts::PI * diameter_m.powi(2) / 4.0;
        let reference_resistivity_20_c = 1.7241e-8;
        let resistance_temperature_coefficient = Material::Copper
            .profile()
            .resistance_temperature_coefficient_per_k;
        let resistance_at_25_c = reference_resistivity_20_c * cfg.conductors[0].length.get()
            / area_m2
            * (1.0 + resistance_temperature_coefficient * 5.0);
        let reference_current = cfg.battery.nominal_voltage.get()
            / (cfg.battery.internal_resistance.get()
                + cfg.load_resistance.get()
                + 2.0 * resistance_at_25_c);
        let dt = 1.0e-6;
        let expected_soc = cfg.battery.initial_soc
            - reference_current * dt / (cfg.battery.capacity.get() * 3_600.0);

        let model = SimulationModel::new(cfg).unwrap();
        let mut state = model.initial_state();
        let report = step(&model, &mut state, Seconds::new(dt).unwrap()).unwrap();

        // The expected value is the constant-current charge balance using the
        // independently expanded AWG area and linear-resistance equations. The
        // 1 µs step changes wire temperature by only a few nanokelvin; 1e-15 SOC
        // tolerance covers f64 subtraction roundoff while remaining far below
        // the ~2.8e-11 reference decrement.
        assert!((report.current.get() - reference_current).abs() < 1.0e-8);
        assert!((state.state_of_charge() - expected_soc).abs() < 1.0e-15);
    }

    #[test]
    fn thermal_solution_matches_analytic_newton_cooling_without_generation() {
        let initial_c: f64 = 100.0;
        let ambient_c: f64 = 20.0;
        let capacity_j_per_k: f64 = 100.0;
        let h_area_w_per_k: f64 = 5.0;
        let dt_s: f64 = 10.0;
        let x = h_area_w_per_k * dt_s / capacity_j_per_k;
        let decay = (-x).exp();
        let phi = -(-x).exp_m1() / x;
        let context = ThermalStepContext {
            initial_c,
            ambient_c,
            capacity_j_per_k,
            h_area_w_per_k,
            dt_s,
            decay,
            phi,
        };

        let (end_c, average_c, ambient_heat_j) = thermal_solution(context, 0.0);
        // Closed-form Newton cooling: T(t) = Ta + (T0 - Ta)e^(-hA t/C).
        let expected_end_c = ambient_c + (initial_c - ambient_c) * (-x).exp();
        let expected_average_c = ambient_c + (initial_c - ambient_c) * (1.0 - (-x).exp()) / x;
        let expected_heat_j = capacity_j_per_k * (initial_c - expected_end_c);

        assert!((end_c - expected_end_c).abs() < 1.0e-12);
        assert!((average_c - expected_average_c).abs() < 1.0e-12);
        assert!((ambient_heat_j - expected_heat_j).abs() < 1.0e-12);
    }

    #[test]
    fn run_until_limits_each_step_and_reaches_an_exact_binary_target() {
        // With no cutoff, 2.5 s consists of two 1 s steps and a final 0.5 s.
        // All values are exactly representable in binary64, so equality is exact.
        let model = SimulationModel::new(config(Material::Copper)).unwrap();
        let target = Seconds::new(2.5).unwrap();
        let max_step = Seconds::new(1.0).unwrap();
        let summary = run_until(&model, model.initial_state(), target, max_step).unwrap();
        let elapsed: Vec<_> = summary.reports.iter().map(|r| r.elapsed.get()).collect();
        assert_eq!(elapsed, [1.0, 1.0, 0.5]);
        assert_eq!(summary.final_state.time(), target);
    }

    #[test]
    fn sequential_decimal_targets_finish_in_one_report_without_overshoot() {
        // With no cutoff and a 1 s cap, each interval fits in one step. The
        // binary64 sum start + (target - start) rounds below the target for
        // the first pair and above it for the second. Allow exactly one ULP
        // below the target to account for a rounded endpoint.
        let model = SimulationModel::new(config(Material::Copper)).unwrap();
        let max_step = Seconds::new(1.0).unwrap();
        for (start, target) in [(0.05, 0.21), (0.03, 0.29)] {
            let start = Seconds::new(start).unwrap();
            let target = Seconds::new(target).unwrap();
            let first = run_until(&model, model.initial_state(), start, max_step).unwrap();
            assert_eq!(first.reports.len(), 1);
            assert_eq!(first.final_state.time(), start);
            let second = run_until(&model, first.final_state, target, max_step).unwrap();
            assert_eq!(second.reports.len(), 1);
            let end = second.reports[0].time.get();
            assert_eq!(second.final_state.time().get(), end);
            assert!(target.get().next_down() <= end && end <= target.get());
        }
    }

    #[test]
    fn adjacent_targets_need_no_step_except_at_the_clock_origin() {
        // Adjacent binary64 values are one ULP apart by construction. The
        // first positive subnormal must still be reachable from zero.
        let cap = Seconds::new(1.0).unwrap();
        let adjacent = Seconds::new(1.0_f64.next_up()).unwrap();
        assert_eq!(time_step_to_target(cap, adjacent, cap).unwrap(), None);
        let smallest = Seconds::new(0.0_f64.next_up()).unwrap();
        assert_eq!(
            time_step_to_target(Seconds::ZERO, smallest, cap).unwrap(),
            Some(smallest)
        );
        for invalid_target in [cap, Seconds::ZERO] {
            assert!(matches!(
                time_step_to_target(cap, invalid_target, cap),
                Err(SimError::InvalidEndTime(_))
            ));
        }
        for invalid_cap in [Seconds::ZERO, Seconds::new(-1.0).unwrap()] {
            assert!(matches!(
                time_step_to_target(cap, adjacent, invalid_cap),
                Err(SimError::InvalidTimeStep(_))
            ));
        }
    }

    #[test]
    fn clock_rounding_cannot_materially_exceed_the_requested_step() {
        // At 2^53 s, binary64 spacing is 2 s. A requested 1.25 s rounds to
        // a 2 s clock advance and must be rejected; an exactly representable
        // 2 s increment remains usable. The tolerance is relative to dt, not
        // to the large absolute clock value.
        let model = SimulationModel::new(config(Material::Copper)).unwrap();
        let current_time = Seconds::new(9_007_199_254_740_992.0).unwrap();
        let target = Seconds::new(current_time.get() + 16.0).unwrap();
        let requested = Seconds::new(1.25).unwrap();
        let expected_error = SimError::TimeStepBelowClockResolution {
            current_time,
            step: requested,
        };

        assert_eq!(
            time_step_to_target(current_time, target, requested),
            Err(expected_error.clone())
        );

        let mut state = model.initial_state();
        state.time = current_time;
        let before = state.clone();
        assert_eq!(step(&model, &mut state, requested), Err(expected_error));
        assert_eq!(state, before);

        let exact_step = Seconds::new(2.0).unwrap();
        let report = step(&model, &mut state, exact_step).unwrap();
        assert_eq!(report.elapsed, exact_step);
        assert_eq!(report.time.get(), current_time.get() + 2.0);
    }

    #[test]
    fn ordinary_fractional_clock_rounding_does_not_stop_a_run() {
        let model = SimulationModel::new(config(Material::Copper)).unwrap();
        let target = Seconds::new(10.0).unwrap();
        let step_size = Seconds::new(0.2).unwrap();
        let summary = run_until(&model, model.initial_state(), target, step_size).unwrap();

        // The rounded 0.2 s increments can leave a small final interval, so
        // this may require one final partial report in addition to 50 steps.
        assert!((50..=51).contains(&summary.reports.len()));
        assert!(summary.final_state.time() <= target);
        assert!(target.get().next_down() <= summary.final_state.time().get());
    }

    #[test]
    fn fractional_step_at_large_but_resolvable_time_uses_endpoint_rounding_allowance() {
        let model = SimulationModel::new(config(Material::Copper)).unwrap();
        let current_time = Seconds::new(1_000.1).unwrap();
        let requested = Seconds::new(0.2).unwrap();
        let mut state = model.initial_state();
        state.time = current_time;

        let report = step(&model, &mut state, requested).unwrap();
        assert_eq!(report.elapsed, requested);
        assert!(report.time.get() > current_time.get());
    }

    #[test]
    fn run_until_reports_cutoff_before_clock_step_resolution() {
        let model = SimulationModel::new(config(Material::Copper)).unwrap();
        let current_time = Seconds::new(1.0).unwrap();
        let end_time = Seconds::new(2.0).unwrap();
        let tiny_step = Seconds::new(f64::EPSILON / 4.0).unwrap();
        let cutoff = StopEvent::VoltageCutoff {
            time: current_time,
            terminal_voltage: Volts::new(40.0).unwrap(),
        };
        let mut state = model.initial_state();
        state.time = current_time;
        state.stopped = Some(cutoff);

        assert_eq!(
            run_until(&model, state.clone(), end_time, tiny_step),
            Err(SimError::AlreadyStopped(cutoff))
        );
        assert_eq!(
            run_until(&model, state.clone(), current_time, tiny_step),
            Err(SimError::InvalidEndTime(current_time.get()))
        );
        assert_eq!(
            run_until(&model, state, end_time, Seconds::ZERO),
            Err(SimError::InvalidTimeStep(0.0))
        );
    }

    #[test]
    fn positive_step_below_clock_resolution_returns_error_without_evolving_state() {
        // At 1 s the upward spacing is EPSILON s. A quarter of that spacing
        // rounds away on addition under round-to-nearest, exactly.
        let model = SimulationModel::new(config(Material::Copper)).unwrap();
        let current_time = Seconds::new(1.0).unwrap();
        let target = Seconds::new(2.0).unwrap();
        let dt = Seconds::new(f64::EPSILON / 4.0).unwrap();
        let expected_error = SimError::TimeStepBelowClockResolution {
            current_time,
            step: dt,
        };
        assert_eq!(
            time_step_to_target(current_time, target, dt),
            Err(expected_error.clone())
        );
        let mut state = model.initial_state();
        step(&model, &mut state, current_time).unwrap();
        let before = state.clone();
        assert_eq!(
            run_until(&model, state.clone(), target, dt),
            Err(expected_error.clone())
        );
        assert_eq!(step(&model, &mut state, dt), Err(expected_error));
        assert_eq!(state, before);
    }

    #[test]
    fn one_hour_run_heats_wires_discharges_battery_and_conserves_energy() {
        let model = SimulationModel::new(config(Material::Copper)).unwrap();
        let summary = run_until(
            &model,
            model.initial_state(),
            Seconds::new(3_600.0).unwrap(),
            Seconds::new(1.0).unwrap(),
        )
        .unwrap();
        assert_eq!(summary.reports.len(), 3_600);
        assert!(summary.final_state.state_of_charge() < 1.0);
        assert!(summary.final_state.wire_temperatures()[0].get() > 25.0);
        assert!(summary.final_state.energy().residual().unwrap().get().abs() < 1.0e-7);
        assert!(summary.final_state.energy().load_energy.get() > 0.0);
    }

    #[test]
    fn smaller_fixed_step_converges_for_one_hour_soc_and_temperature() {
        let model = SimulationModel::new(config(Material::Copper)).unwrap();
        let coarse = run_until(
            &model,
            model.initial_state(),
            Seconds::new(3_600.0).unwrap(),
            Seconds::new(20.0).unwrap(),
        )
        .unwrap();
        let fine = run_until(
            &model,
            model.initial_state(),
            Seconds::new(3_600.0).unwrap(),
            Seconds::new(5.0).unwrap(),
        )
        .unwrap();

        // These tolerances are convergence checks for this smooth reduced model,
        // not claims of absolute engineering accuracy: SOC agrees within 1e-6,
        // and endpoint wire temperature within 1e-4 K over one simulated hour.
        assert!(
            (coarse.final_state.state_of_charge() - fine.final_state.state_of_charge()).abs()
                < 1.0e-6
        );
        for wire in 0..2 {
            assert!(
                (coarse.final_state.wire_temperatures()[wire].get()
                    - fine.final_state.wire_temperatures()[wire].get())
                .abs()
                    < 1.0e-4
            );
        }
    }

    #[test]
    fn identical_runs_are_bitwise_reproducible() {
        let model = SimulationModel::new(config(Material::Aluminum)).unwrap();
        let first = run_until(
            &model,
            model.initial_state(),
            Seconds::new(120.0).unwrap(),
            Seconds::new(2.0).unwrap(),
        )
        .unwrap();
        let second = run_until(
            &model,
            model.initial_state(),
            Seconds::new(120.0).unwrap(),
            Seconds::new(2.0).unwrap(),
        )
        .unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn soc_cutoff_shortens_the_last_step_and_records_an_event() {
        let mut cfg = config(Material::Copper);
        cfg.battery.capacity = AmpHours::new(0.1).unwrap();
        cfg.battery.cutoff_soc = 0.5;
        let model = SimulationModel::new(cfg.clone()).unwrap();
        let initial_state = model.initial_state();
        let initial_wire_temperatures = initial_state.wire_temperatures();
        let summary = run_until(
            &model,
            initial_state.clone(),
            Seconds::new(10_000.0).unwrap(),
            Seconds::new(1_000.0).unwrap(),
        )
        .unwrap();
        let final_report = summary.reports.last().unwrap();
        let event_time = match final_report.stop_event {
            Some(StopEvent::StateOfChargeCutoff {
                time,
                state_of_charge,
            }) => {
                assert_eq!(state_of_charge, cfg.battery.cutoff_soc);
                time
            }
            event => panic!("expected SOC cutoff event, got {event:?}"),
        };
        assert_eq!(summary.reports.len(), 1);
        assert!(final_report.elapsed.get() > 0.0 && final_report.elapsed.get() < 1_000.0);
        assert!((summary.final_state.state_of_charge() - 0.5).abs() < 1.0e-12);
        assert_eq!(event_time, final_report.time);
        assert_eq!(event_time, summary.final_state.time());
        assert_eq!(final_report.time.get(), final_report.elapsed.get());
        assert_eq!(
            summary.final_state.stop_event(),
            final_report.stop_event.as_ref()
        );
        assert_eq!(summary.final_state.energy(), &final_report.energy);

        let (expected_energy, expected_wire_joule_j) =
            independent_step_energy_reference(&cfg, final_report, initial_wire_temperatures);
        assert_cutoff_energy_matches_reference(
            final_report,
            expected_energy,
            expected_wire_joule_j,
        );

        // The SOC event pins the endpoint exactly to 0.5 even though bisection
        // retains the high side of a 1e-9 s event interval. The resulting
        // chemical-energy discrepancy is bounded by 48 V × 48 A × 1e-9 s;
        // 5e-6 J includes roundoff margin and is still far below the 8.64 kJ
        // modeled chemical decrease for this event.
        let chemical_decrease_from_soc_j = cfg.battery.nominal_voltage.get()
            * cfg.battery.capacity.get()
            * 3_600.0
            * (initial_state.state_of_charge() - summary.final_state.state_of_charge());
        assert!(
            (final_report.energy.battery_chemical_decrease.get() - chemical_decrease_from_soc_j)
                .abs()
                <= 5.0e-6
        );
    }

    #[test]
    fn demonstration_run_localizes_long_horizon_soc_cutoff() {
        // Regression for a default-model Run Until 100000 s with a 1 s maximum
        // step. The event time is a deterministic baseline for this reduced
        // demo model and implementation, not an independent analytical truth;
        // the 1e-8 s tolerance allows small f64/platform variation while
        // catching loss of event localization or clock-advance failures.
        let model = demonstration_model().unwrap();
        let summary = run_until(
            &model,
            model.initial_state(),
            Seconds::new(100_000.0).unwrap(),
            Seconds::new(1.0).unwrap(),
        )
        .unwrap();

        let final_report = summary.reports.last().expect("run has a final report");
        let (cutoff_time, cutoff_soc) = match summary.final_state.stop_event().copied() {
            Some(StopEvent::StateOfChargeCutoff {
                time,
                state_of_charge,
            }) => (time, state_of_charge),
            stop_event => panic!("expected state-of-charge cutoff, got {stop_event:?}"),
        };

        // Baseline observed from the headless CLI for the declared demo model.
        let expected_cutoff_time_s = 34_344.322_574_975_55;
        assert!((cutoff_time.get() - expected_cutoff_time_s).abs() <= 1.0e-8);
        assert_eq!(cutoff_time, final_report.time);
        assert_eq!(cutoff_time, summary.final_state.time());
        assert_eq!(
            final_report.stop_event,
            summary.final_state.stop_event().copied()
        );
        assert!(final_report.elapsed.get() > 0.0);
        assert!(final_report.elapsed.get() < 1.0);
        assert_eq!(cutoff_soc, model.config.battery.cutoff_soc);
        assert_eq!(summary.reports.len(), 34_345);
    }

    #[test]
    fn low_terminal_voltage_stops_without_advancing_time() {
        let mut cfg = config(Material::Copper);
        cfg.battery.internal_resistance = Ohms::new(20.0).unwrap();
        cfg.battery.cutoff_voltage = Volts::new(40.0).unwrap();
        let model = SimulationModel::new(cfg).unwrap();
        let mut state = model.initial_state();
        let report = step(&model, &mut state, Seconds::new(1.0).unwrap()).unwrap();
        assert!(matches!(
            report.stop_event,
            Some(StopEvent::VoltageCutoff { .. })
        ));
        assert_eq!(state.time().get(), 0.0);
    }

    #[test]
    fn voltage_cutoff_is_localized_inside_a_thermal_step() {
        let wire = WireConfig::from_awg(Material::Copper, 22, Meters::new(100.0).unwrap());
        let mut cfg = config(Material::Copper);
        cfg.battery.internal_resistance = Ohms::new(2.0).unwrap();
        cfg.battery.cutoff_voltage = Volts::new(42.0).unwrap();
        cfg.conductors = [wire; 2];
        cfg.load_resistance = Ohms::new(1.0).unwrap();
        cfg.initial_wire_temperatures = [Celsius::new(190.0).unwrap(); 2];
        let model = SimulationModel::new(cfg.clone()).unwrap();
        let initial_state = model.initial_state();
        let initial_wire_temperatures = initial_state.wire_temperatures();
        let mut state = initial_state;
        let report = step(&model, &mut state, Seconds::new(1_000.0).unwrap()).unwrap();
        assert!(matches!(
            report.stop_event,
            Some(StopEvent::VoltageCutoff { .. })
        ));
        assert!(report.elapsed.get() > 0.0 && report.elapsed.get() < 1_000.0);
        // Terminal voltage rises with wire heating and falls with cooling here;
        // this test exercises a downward crossing as the initially hot wires cool.
        assert!(report.conductor_temperatures[0].get() < 190.0);
        assert!((report.battery_terminal_voltage.get() - 42.0).abs() < 1.0e-6);
        let event_time = match report.stop_event {
            Some(StopEvent::VoltageCutoff { time, .. }) => time,
            event => panic!("expected voltage cutoff event, got {event:?}"),
        };
        assert_eq!(event_time, report.time);
        assert_eq!(event_time, state.time());
        assert_eq!(report.time.get(), report.elapsed.get());
        assert_eq!(state.stop_event(), report.stop_event.as_ref());
        assert_eq!(state.energy(), &report.energy);

        let (expected_energy, expected_wire_joule_j) =
            independent_step_energy_reference(&cfg, &report, initial_wire_temperatures);
        assert_cutoff_energy_matches_reference(&report, expected_energy, expected_wire_joule_j);
    }

    #[test]
    fn energy_ledger_closes_when_wire_resistance_changes_during_a_step() {
        let mut cfg = config(Material::Copper);
        cfg.load_resistance = Ohms::new(1.0).unwrap();
        cfg.battery.cutoff_voltage = Volts::new(30.0).unwrap();
        cfg.initial_wire_temperatures = [Celsius::new(180.0).unwrap(); 2];
        let model = SimulationModel::new(cfg).unwrap();
        let mut state = model.initial_state();
        let report = step(&model, &mut state, Seconds::new(10.0).unwrap()).unwrap();
        assert!(report.conductor_temperatures[0].get() > 180.0);
        assert!(report.energy_residual.get().abs() < 1.0e-8);
    }

    fn energy_ledger(
        chemical: f64,
        internal_heat: f64,
        load: f64,
        wire_store: f64,
        ambient: f64,
    ) -> EnergyLedger {
        EnergyLedger {
            battery_chemical_decrease: Joules::new(chemical).unwrap(),
            battery_internal_heat: Joules::new(internal_heat).unwrap(),
            load_energy: Joules::new(load).unwrap(),
            wire_stored_heat: Joules::new(wire_store).unwrap(),
            wire_heat_to_ambient: Joules::new(ambient).unwrap(),
        }
    }

    #[test]
    fn energy_assessment_reports_scale_bound_and_acceptance() {
        // The signed boundary residual is 1 J; the relative scale uses the
        // sum of magnitudes: 10 + 1 + 8 + 0.5 + 0.5 = 20 J.
        let ledger = energy_ledger(10.0, 1.0, 8.0, -0.5, 0.5);
        let pass_tolerance = EnergyTolerance::new(Joules::new(0.1).unwrap(), 0.05).unwrap();
        let assessment = ledger.assess(pass_tolerance).unwrap();
        assert_eq!(assessment.residual, Joules::new(1.0).unwrap());
        assert_eq!(assessment.scale, Joules::new(20.0).unwrap());
        assert_eq!(assessment.allowed_residual, Joules::new(1.1).unwrap());
        assert!(assessment.within_tolerance);

        let fail_tolerance = EnergyTolerance::new(Joules::new(0.1).unwrap(), 0.04).unwrap();
        let assessment = ledger.assess(fail_tolerance).unwrap();
        assert_eq!(assessment.allowed_residual, Joules::new(0.9).unwrap());
        assert!(!assessment.within_tolerance);
    }

    #[test]
    fn energy_assessment_relative_tolerance_scales_with_throughput() {
        let small = energy_ledger(10.0, 1.0, 8.0, -0.5, 0.5);
        let large = energy_ledger(100.0, 10.0, 80.0, -5.0, 5.0);
        let tolerance = EnergyTolerance::new(Joules::ZERO, 0.05).unwrap();
        let small_check = small.assess(tolerance).unwrap();
        let large_check = large.assess(tolerance).unwrap();

        assert_eq!(small_check.scale, Joules::new(20.0).unwrap());
        assert_eq!(large_check.scale, Joules::new(200.0).unwrap());
        assert_eq!(small_check.allowed_residual, Joules::new(1.0).unwrap());
        assert_eq!(large_check.allowed_residual, Joules::new(10.0).unwrap());
        assert_eq!(small_check.within_tolerance, large_check.within_tolerance);
    }

    #[test]
    fn energy_assessment_accepts_a_zero_ledger_without_a_default_tolerance() {
        let ledger = EnergyLedger::default();
        let explicit_tolerance = EnergyTolerance::new(Joules::new(0.25).unwrap(), 0.1).unwrap();
        let assessment = ledger.assess(explicit_tolerance).unwrap();
        assert_eq!(assessment.residual, Joules::ZERO);
        assert_eq!(assessment.scale, Joules::ZERO);
        assert_eq!(assessment.allowed_residual, Joules::new(0.25).unwrap());
        assert!(assessment.within_tolerance);

        let exact_tolerance = EnergyTolerance::new(Joules::ZERO, 0.0).unwrap();
        assert!(ledger.assess(exact_tolerance).unwrap().within_tolerance);
    }

    #[test]
    fn energy_tolerance_rejects_negative_or_non_finite_values() {
        assert!(matches!(
            EnergyTolerance::new(Joules::new(-1.0).unwrap(), 0.0),
            Err(SimError::InvalidEnergyTolerance { .. })
        ));
        for invalid_relative in [-0.1, f64::NAN, f64::INFINITY] {
            assert!(matches!(
                EnergyTolerance::new(Joules::ZERO, invalid_relative),
                Err(SimError::InvalidEnergyTolerance { .. })
            ));
        }
    }

    #[test]
    fn energy_assessment_rejects_non_finite_scale_and_tolerance_bound() {
        let scale_overflow = energy_ledger(f64::MAX, f64::MAX, 0.0, 0.0, 0.0);
        let exact_tolerance = EnergyTolerance::new(Joules::ZERO, 0.0).unwrap();
        assert!(matches!(
            scale_overflow.assess(exact_tolerance),
            Err(SimError::NonFiniteEnergyAssessment("energy scale"))
        ));

        let bound_overflow = energy_ledger(f64::MAX / 4.0, 0.0, 0.0, 0.0, 0.0);
        let huge_relative_tolerance = EnergyTolerance::new(Joules::ZERO, f64::MAX).unwrap();
        assert!(matches!(
            bound_overflow.assess(huge_relative_tolerance),
            Err(SimError::NonFiniteEnergyAssessment("tolerance bound"))
        ));
    }

    #[test]
    fn model_rejects_overflowing_derived_thermal_conductance() {
        let mut cfg = config(Material::Copper);
        cfg.conductors[0] = WireConfig::from_awg(Material::Copper, 0, Meters::new(100.0).unwrap());
        cfg.convection_coefficient = WattsPerSquareMeterKelvin::new(1.0e308).unwrap();
        assert!(SimulationModel::new(cfg).is_err());

        let mut cfg = config(Material::Copper);
        cfg.conductors[0].length = Meters::new(f64::MAX).unwrap();
        assert!(SimulationModel::new(cfg).is_err());

        let mut cfg = config(Material::Copper);
        cfg.battery.internal_resistance = Ohms::new(1.0e308).unwrap();
        cfg.load_resistance = Ohms::new(1.0e308).unwrap();
        assert!(SimulationModel::new(cfg).is_err());

        let mut cfg = config(Material::Copper);
        cfg.battery.capacity = AmpHours::new(f64::MAX).unwrap();
        assert!(SimulationModel::new(cfg).is_err());

        let mut cfg = config(Material::Copper);
        cfg.battery.nominal_voltage = Volts::new(1.0e300).unwrap();
        cfg.battery.cutoff_voltage = Volts::new(1.0e299).unwrap();
        cfg.battery.capacity = AmpHours::new(1.0e20).unwrap();
        assert!(SimulationModel::new(cfg).is_err());
    }

    #[test]
    fn failed_step_does_not_partially_mutate_simulation_state() {
        let mut cfg = config(Material::Copper);
        cfg.battery.nominal_voltage = Volts::new(1.0e150).unwrap();
        cfg.battery.capacity = AmpHours::new(1.0e154).unwrap();
        cfg.battery.internal_resistance = Ohms::ZERO;
        cfg.battery.cutoff_voltage = Volts::new(1.0e149).unwrap();
        cfg.load_resistance = Ohms::new(1.0e300).unwrap();
        let model = SimulationModel::new(cfg).unwrap();
        let mut state = model.initial_state();
        // Force the cumulative-ledger addition to overflow after the physical
        // step has been solved. The public state must remain transactional.
        state.energy.load_energy = Joules::new(f64::MAX).unwrap();
        let before = state.clone();

        assert!(step(&model, &mut state, Seconds::new(1.0e293).unwrap()).is_err());
        assert_eq!(state, before);
    }

    #[test]
    fn csv_export_is_structured_and_has_a_header() {
        let model = SimulationModel::new(config(Material::Aluminum)).unwrap();
        let summary = run_until(
            &model,
            model.initial_state(),
            Seconds::new(2.0).unwrap(),
            Seconds::new(1.0).unwrap(),
        )
        .unwrap();
        let mut bytes = Vec::new();
        write_csv(&summary.reports, &mut bytes).unwrap();
        let csv = String::from_utf8(bytes).unwrap();
        assert!(csv.starts_with("time_s,elapsed_s,soc,current_a,"));
        assert_eq!(csv.lines().count(), 3);
        let mut lines = csv.lines();
        let headers: Vec<_> = lines.next().unwrap().split(',').collect();
        let first_row: Vec<_> = lines.next().unwrap().split(',').collect();
        let report = &summary.reports[0];
        for (column, expected) in [
            ("soc", report.state_of_charge),
            ("current_a", report.current.get()),
            (
                "wire1_average_temperature_c",
                report.conductor_average_temperatures[0].get(),
            ),
            ("energy_residual_j", report.energy_residual.get()),
        ] {
            let index = headers.iter().position(|name| *name == column).unwrap();
            let parsed: f64 = first_row[index].parse().unwrap();
            // Rust's shortest round-trip decimal formatting must reconstruct
            // each reported binary f64 exactly.
            assert_eq!(parsed, expected, "column {column}");
        }
    }

    #[test]
    fn material_profiles_reject_temperatures_outside_their_own_ranges() {
        let copper = WireConfig::from_awg(Material::Copper, 12, Meters::new(1.0).unwrap());
        assert!(copper.resistance_at(Celsius::new(-0.01).unwrap()).is_err());
        assert!(copper.resistance_at(Celsius::new(201.0).unwrap()).is_err());

        let aluminum = WireConfig::from_awg(Material::Aluminum, 12, Meters::new(1.0).unwrap());
        assert!(aluminum
            .resistance_at(Celsius::new(19.99).unwrap())
            .is_err());
        assert!(aluminum
            .resistance_at(Celsius::new(100.01).unwrap())
            .is_err());
        assert!(aluminum.resistance_at(Celsius::new(20.0).unwrap()).is_ok());
        assert!(aluminum.resistance_at(Celsius::new(100.0).unwrap()).is_ok());

        let mut invalid_ambient = config(Material::Aluminum);
        invalid_ambient.ambient_temperature = Celsius::new(19.0).unwrap();
        assert!(SimulationModel::new(invalid_ambient).is_err());
    }
}
