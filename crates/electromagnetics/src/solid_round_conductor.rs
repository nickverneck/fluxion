//! Steady fields and energy flow for an ideal solid round conductor.
//!
//! The model is an infinite cylinder along +Z with uniform axial current
//! density, caller-supplied electrical properties, and vacuum
//! permeability. It is an analytical local preview, not a finite-conductor,
//! return-path, thermal, or transient Maxwell solution. Interior axial
//! electric field and radial Poynting flux are reported only on the conductor
//! side of the surface; the external electric field and energy flow depend on
//! the omitted drive and return geometry.

use core::f64::consts::TAU;
use core::fmt;

use electrocad_units::{
    Amps, AmpsPerSquareMeter, Kelvins, Meters, MetersPerSecond, OhmMeters, PerCubicMeter,
    SquareMeters, Teslas, VoltsPerMeter, WattsPerMeter, WattsPerSquareMeter,
};

use crate::VACUUM_PERMEABILITY_HENRY_PER_METER;

/// Exact SI elementary-charge magnitude in coulombs.
const ELEMENTARY_CHARGE_COULOMBS: f64 = 1.602_176_634e-19;
/// Exact SI speed of light in vacuum in metres per second.
const SPEED_OF_LIGHT_METERS_PER_SECOND: f64 = 299_792_458.0;

/// One caller-supplied temperature/resistivity datum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResistivityTemperaturePoint {
    temperature: Kelvins,
    resistivity: OhmMeters,
}

impl ResistivityTemperaturePoint {
    /// Creates a finite, positive material datum in SI units.
    pub fn new(temperature: Kelvins, resistivity: OhmMeters) -> Result<Self, RoundConductorError> {
        for (name, value) in [
            ("resistivity", resistivity.get()),
            ("temperature", temperature.get()),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(RoundConductorError::InvalidPositiveProperty { name, value });
            }
        }
        Ok(Self {
            temperature,
            resistivity,
        })
    }

    /// Temperature in kelvins.
    pub const fn temperature(self) -> Kelvins {
        self.temperature
    }

    /// Resistivity in Ω·m.
    pub const fn resistivity(self) -> OhmMeters {
        self.resistivity
    }
}

/// Piecewise-linear resistivity data with no extrapolation.
#[derive(Clone, Debug, PartialEq)]
pub struct TemperatureResistivityTable {
    points: Vec<ResistivityTemperaturePoint>,
}

impl TemperatureResistivityTable {
    /// Creates a table with at least two strictly temperature-ordered points.
    pub fn new(points: Vec<ResistivityTemperaturePoint>) -> Result<Self, RoundConductorError> {
        if points.len() < 2 {
            return Err(RoundConductorError::InsufficientResistivityPoints {
                point_count: points.len(),
            });
        }
        for pair in points.windows(2) {
            let previous = pair[0].temperature.get();
            let next = pair[1].temperature.get();
            if next <= previous {
                return Err(RoundConductorError::TemperaturesNotStrictlyIncreasing {
                    previous,
                    next,
                });
            }
        }
        Ok(Self { points })
    }

    /// Data points in strictly increasing temperature order.
    pub fn points(&self) -> &[ResistivityTemperaturePoint] {
        &self.points
    }

    /// Lowest tabulated temperature in kelvins.
    pub fn minimum_temperature(&self) -> Kelvins {
        self.points[0].temperature
    }

    /// Highest tabulated temperature in kelvins.
    pub fn maximum_temperature(&self) -> Kelvins {
        self.points[self.points.len() - 1].temperature
    }

    /// Linearly interpolates resistivity in temperature, without extrapolation.
    pub fn resistivity_at(&self, temperature: Kelvins) -> Result<OhmMeters, RoundConductorError> {
        let requested = temperature.get();
        let minimum = self.minimum_temperature().get();
        let maximum = self.maximum_temperature().get();
        if requested < minimum || requested > maximum {
            return Err(RoundConductorError::TemperatureOutsideResistivityTable {
                temperature: requested,
                minimum,
                maximum,
            });
        }

        for point in &self.points {
            if requested == point.temperature.get() {
                return Ok(point.resistivity);
            }
        }
        for pair in self.points.windows(2) {
            let lower_temperature = pair[0].temperature.get();
            let upper_temperature = pair[1].temperature.get();
            if requested > lower_temperature && requested < upper_temperature {
                let fraction =
                    (requested - lower_temperature) / (upper_temperature - lower_temperature);
                // Scale the convex blend so tiny positive resistivities do not
                // underflow when multiplied by a fractional weight.
                let lower = pair[0].resistivity.get();
                let upper = pair[1].resistivity.get();
                let scale = lower.max(upper);
                let normalized = (lower / scale) * (1.0 - fraction) + (upper / scale) * fraction;
                let value = scale * normalized.min(1.0);
                return OhmMeters::new(value)
                    .ok()
                    .filter(|value| value.get() > 0.0)
                    .ok_or(RoundConductorError::DerivedValueOutOfRange(
                        "interpolated resistivity",
                    ));
            }
        }

        Err(RoundConductorError::TemperatureOutsideResistivityTable {
            temperature: requested,
            minimum,
            maximum,
        })
    }
}

/// Caller-supplied electrical properties for a homogeneous conductor.
///
/// Resistivity and free-electron number density are values at
/// `reference_temperature`. Their provenance and source validity range are
/// retained for result inspection. The original constructor uses them as
/// constants. The table constructor linearly interpolates only resistivity;
/// free-electron number density remains fixed at the reference condition.
#[derive(Clone, Debug, PartialEq)]
pub struct RoundConductorProperties {
    resistivity: OhmMeters,
    free_electron_number_density: PerCubicMeter,
    reference_temperature: Kelvins,
    valid_temperature_minimum: Kelvins,
    valid_temperature_maximum: Kelvins,
    provenance: String,
    resistivity_table: Option<TemperatureResistivityTable>,
}

impl RoundConductorProperties {
    /// Creates material inputs with explicit provenance and validity metadata.
    ///
    /// The reference temperature must lie within the finite, positive source
    /// data range. No built-in material values or assumed provenance are
    /// provided.
    pub fn new(
        resistivity: OhmMeters,
        free_electron_number_density: PerCubicMeter,
        reference_temperature: Kelvins,
        valid_temperature_minimum: Kelvins,
        valid_temperature_maximum: Kelvins,
        provenance: impl Into<String>,
    ) -> Result<Self, RoundConductorError> {
        for (name, value) in [
            ("resistivity", resistivity.get()),
            (
                "free_electron_number_density",
                free_electron_number_density.get(),
            ),
            ("reference_temperature", reference_temperature.get()),
            ("valid_temperature_minimum", valid_temperature_minimum.get()),
            ("valid_temperature_maximum", valid_temperature_maximum.get()),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(RoundConductorError::InvalidPositiveProperty { name, value });
            }
        }
        let minimum = valid_temperature_minimum.get();
        let maximum = valid_temperature_maximum.get();
        if minimum > maximum {
            return Err(RoundConductorError::InvalidTemperatureRange { minimum, maximum });
        }
        let reference = reference_temperature.get();
        if reference < minimum || reference > maximum {
            return Err(RoundConductorError::ReferenceTemperatureOutsideRange {
                reference,
                minimum,
                maximum,
            });
        }
        let provenance = provenance.into();
        if provenance.trim().is_empty() {
            return Err(RoundConductorError::MissingMaterialProvenance);
        }

        Ok(Self {
            resistivity,
            free_electron_number_density,
            reference_temperature,
            valid_temperature_minimum,
            valid_temperature_maximum,
            provenance,
            resistivity_table: None,
        })
    }

    /// Creates properties from caller-supplied temperature-dependent
    /// resistivity data.
    ///
    /// The table must lie within the declared source-valid range and cover the
    /// reference temperature. Resistivity at the reference temperature is
    /// derived from the table, avoiding a second independent value. The table
    /// is linearly interpolated between points and never extrapolated.
    pub fn new_with_resistivity_table(
        table: TemperatureResistivityTable,
        free_electron_number_density: PerCubicMeter,
        reference_temperature: Kelvins,
        valid_temperature_minimum: Kelvins,
        valid_temperature_maximum: Kelvins,
        provenance: impl Into<String>,
    ) -> Result<Self, RoundConductorError> {
        let resistivity = table.resistivity_at(reference_temperature)?;
        let mut properties = Self::new(
            resistivity,
            free_electron_number_density,
            reference_temperature,
            valid_temperature_minimum,
            valid_temperature_maximum,
            provenance,
        )?;
        let table_minimum = table.minimum_temperature().get();
        let table_maximum = table.maximum_temperature().get();
        let valid_minimum = valid_temperature_minimum.get();
        let valid_maximum = valid_temperature_maximum.get();
        if table_minimum < valid_minimum || table_maximum > valid_maximum {
            return Err(RoundConductorError::ResistivityTableOutsideMaterialRange {
                table_minimum,
                table_maximum,
                valid_minimum,
                valid_maximum,
            });
        }
        properties.resistivity_table = Some(table);
        Ok(properties)
    }

    /// Supplied resistivity in Ω·m at [`Self::reference_temperature`].
    pub const fn resistivity(&self) -> OhmMeters {
        self.resistivity
    }

    /// Supplied free-electron number density in m⁻³ at the reference condition.
    pub const fn free_electron_number_density(&self) -> PerCubicMeter {
        self.free_electron_number_density
    }

    /// Temperature in kelvins at which the supplied property values apply.
    pub const fn reference_temperature(&self) -> Kelvins {
        self.reference_temperature
    }

    /// Lower source-data temperature bound in kelvins.
    pub const fn valid_temperature_minimum(&self) -> Kelvins {
        self.valid_temperature_minimum
    }

    /// Upper source-data temperature bound in kelvins.
    pub const fn valid_temperature_maximum(&self) -> Kelvins {
        self.valid_temperature_maximum
    }

    /// Provenance supplied by the caller for these material properties.
    pub fn provenance(&self) -> &str {
        &self.provenance
    }

    /// Caller-supplied resistivity table, when this material supports
    /// temperature-aware sampling.
    pub const fn resistivity_table(&self) -> Option<&TemperatureResistivityTable> {
        self.resistivity_table.as_ref()
    }

    /// Returns resistivity at the requested temperature without extrapolation.
    ///
    /// For fixed-property instances, only the exact reference temperature is
    /// modeled. A temperature-dependent table is required for other values.
    pub fn resistivity_at_temperature(
        &self,
        temperature: Kelvins,
    ) -> Result<OhmMeters, RoundConductorError> {
        let value = temperature.get();
        let valid_minimum = self.valid_temperature_minimum.get();
        let valid_maximum = self.valid_temperature_maximum.get();
        if value < valid_minimum || value > valid_maximum {
            return Err(RoundConductorError::TemperatureOutsideMaterialRange {
                temperature: value,
                minimum: valid_minimum,
                maximum: valid_maximum,
            });
        }
        match &self.resistivity_table {
            Some(table) => table.resistivity_at(temperature),
            None if value == self.reference_temperature.get() => Ok(self.resistivity),
            None => Err(
                RoundConductorError::TemperatureDependentResistivityUnavailable {
                    temperature: value,
                    reference: self.reference_temperature.get(),
                },
            ),
        }
    }
}

/// Ideal infinite solid round conductor with its +Z axis through the origin.
#[derive(Clone, Debug, PartialEq)]
pub struct SolidRoundConductor {
    radius: Meters,
    cross_sectional_area: SquareMeters,
    properties: RoundConductorProperties,
}

impl SolidRoundConductor {
    /// Creates the conductor after checking its positive radius and area.
    pub fn new(
        radius: Meters,
        properties: RoundConductorProperties,
    ) -> Result<Self, RoundConductorError> {
        let radius_meters = radius.get();
        if radius_meters <= 0.0 {
            return Err(RoundConductorError::InvalidRadius(radius_meters));
        }
        let area = core::f64::consts::PI * radius_meters * radius_meters;
        if !area.is_finite() || area <= 0.0 {
            return Err(RoundConductorError::DerivedValueOutOfRange(
                "cross-sectional area",
            ));
        }
        let cross_sectional_area = SquareMeters::new(area)
            .map_err(|_| RoundConductorError::DerivedValueOutOfRange("cross-sectional area"))?;

        Ok(Self {
            radius,
            cross_sectional_area,
            properties,
        })
    }

    /// Conductor radius in metres.
    pub const fn radius(&self) -> Meters {
        self.radius
    }

    /// Circular cross-sectional area in square metres.
    pub const fn cross_sectional_area(&self) -> SquareMeters {
        self.cross_sectional_area
    }

    /// Fixed material properties and their provenance.
    pub const fn properties(&self) -> &RoundConductorProperties {
        &self.properties
    }

    /// Evaluates one axisymmetric steady-current sample at radial distance `r`.
    ///
    /// Positive current is conventional current along +Z. Electron drift is
    /// therefore along −Z for positive current. The signed azimuthal B field
    /// follows the right-hand rule. `radial_poynting_flux` is positive outward;
    /// its conductor-side value is negative (inward) for either current
    /// polarity. At `r = radius`, this returns the conductor-side surface
    /// values. Outside the conductor, J, E, drift, and Poynting are `None`
    /// because external E and energy flow require the omitted drive/return
    /// geometry; B is defined both inside and outside by Ampère's law.
    pub fn sample(
        &self,
        current: Amps,
        radial_distance: Meters,
    ) -> Result<RoundConductorFieldSample, RoundConductorError> {
        self.sample_with_resistivity(
            current,
            radial_distance,
            self.properties.reference_temperature,
            self.properties.resistivity,
        )
    }

    /// Evaluates one sample at a supplied material temperature.
    ///
    /// Resistivity is linearly interpolated from the caller-supplied table.
    /// Requests outside either the source-valid range or table range are
    /// rejected. The supplied temperature is assumed uniform throughout the
    /// conductor. For fixed-property instances, only the exact reference
    /// temperature is modeled. Electron number density remains fixed at its
    /// reference value; no thermal state is evolved.
    pub fn sample_at_temperature(
        &self,
        current: Amps,
        radial_distance: Meters,
        temperature: Kelvins,
    ) -> Result<RoundConductorFieldSample, RoundConductorError> {
        let resistivity = self.properties.resistivity_at_temperature(temperature)?;
        self.sample_with_resistivity(current, radial_distance, temperature, resistivity)
    }

    fn sample_with_resistivity(
        &self,
        current: Amps,
        radial_distance: Meters,
        temperature: Kelvins,
        resistivity: OhmMeters,
    ) -> Result<RoundConductorFieldSample, RoundConductorError> {
        let current_amperes = current.get();
        let radial_meters = radial_distance.get();
        if radial_meters < 0.0 {
            return Err(RoundConductorError::InvalidObservationRadius(radial_meters));
        }

        let radius = self.radius.get();
        let area = self.cross_sectional_area.get();
        let inside = radial_meters <= radius;
        let (axial_current_density, axial_electric_field, electron_drift_velocity, poynting) =
            if inside {
                let current_density = checked_monomial(
                    current_amperes.signum(),
                    &[current_amperes.abs()],
                    &[area],
                    "axial current density",
                )?;
                let electric_field = checked_monomial(
                    current_density.signum(),
                    &[resistivity.get(), current_density.abs()],
                    &[],
                    "axial electric field",
                )?;
                let drift_velocity = if current_density == 0.0 {
                    0.0
                } else {
                    -checked_monomial(
                        current_density.signum(),
                        &[current_density.abs()],
                        &[
                            self.properties.free_electron_number_density.get(),
                            ELEMENTARY_CHARGE_COULOMBS,
                        ],
                        "electron drift velocity",
                    )?
                };
                if drift_velocity.abs() >= SPEED_OF_LIGHT_METERS_PER_SECOND {
                    return Err(RoundConductorError::DriftSpeedOutsideModel {
                        meters_per_second: drift_velocity,
                    });
                }
                let radial_flux = if current_density == 0.0 || radial_meters == 0.0 {
                    0.0
                } else {
                    -checked_monomial(
                        1.0,
                        &[
                            resistivity.get(),
                            current_density.abs(),
                            current_density.abs(),
                            radial_meters,
                        ],
                        &[2.0],
                        "radial Poynting flux",
                    )?
                };
                (
                    Some(AmpsPerSquareMeter::new(current_density).map_err(|_| {
                        RoundConductorError::DerivedValueOutOfRange("axial current density")
                    })?),
                    Some(VoltsPerMeter::new(electric_field).map_err(|_| {
                        RoundConductorError::DerivedValueOutOfRange("axial electric field")
                    })?),
                    Some(MetersPerSecond::new(drift_velocity).map_err(|_| {
                        RoundConductorError::DerivedValueOutOfRange("electron drift velocity")
                    })?),
                    Some(WattsPerSquareMeter::new(radial_flux).map_err(|_| {
                        RoundConductorError::DerivedValueOutOfRange("radial Poynting flux")
                    })?),
                )
            } else {
                (None, None, None, None)
            };

        let azimuthal_magnetic_flux_density = if current_amperes == 0.0 || radial_meters == 0.0 {
            0.0
        } else if inside {
            checked_monomial(
                current_amperes.signum(),
                &[
                    VACUUM_PERMEABILITY_HENRY_PER_METER,
                    current_amperes.abs(),
                    radial_meters,
                ],
                &[TAU, radius, radius],
                "azimuthal magnetic flux density",
            )?
        } else {
            checked_monomial(
                current_amperes.signum(),
                &[VACUUM_PERMEABILITY_HENRY_PER_METER, current_amperes.abs()],
                &[TAU, radial_meters],
                "azimuthal magnetic flux density",
            )?
        };
        let joule_heating_per_length = checked_monomial(
            1.0,
            &[
                resistivity.get(),
                current_amperes.abs(),
                current_amperes.abs(),
            ],
            &[area],
            "Joule heating per unit length",
        )?;

        Ok(RoundConductorFieldSample {
            temperature,
            resistivity,
            radial_distance,
            inside_conductor: inside,
            axial_current_density,
            axial_electric_field,
            electron_drift_velocity,
            azimuthal_magnetic_flux_density: Teslas::new(azimuthal_magnetic_flux_density).map_err(
                |_| RoundConductorError::DerivedValueOutOfRange("azimuthal magnetic flux density"),
            )?,
            radial_poynting_flux: poynting,
            joule_heating_per_length: WattsPerMeter::new(joule_heating_per_length).map_err(
                |_| RoundConductorError::DerivedValueOutOfRange("Joule heating per unit length"),
            )?,
        })
    }
}

/// Calculated cylindrical fields and energy flow at a radial sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundConductorFieldSample {
    temperature: Kelvins,
    resistivity: OhmMeters,
    radial_distance: Meters,
    inside_conductor: bool,
    axial_current_density: Option<AmpsPerSquareMeter>,
    axial_electric_field: Option<VoltsPerMeter>,
    electron_drift_velocity: Option<MetersPerSecond>,
    azimuthal_magnetic_flux_density: Teslas,
    radial_poynting_flux: Option<WattsPerSquareMeter>,
    joule_heating_per_length: WattsPerMeter,
}

impl RoundConductorFieldSample {
    /// Material temperature used for this field sample.
    pub const fn temperature(self) -> Kelvins {
        self.temperature
    }

    /// Resistivity used for this field sample.
    pub const fn resistivity(self) -> OhmMeters {
        self.resistivity
    }

    /// Requested radial distance from the cylinder axis.
    pub const fn radial_distance(self) -> Meters {
        self.radial_distance
    }

    /// Whether the sample lies on or inside the conductor surface.
    pub const fn inside_conductor(self) -> bool {
        self.inside_conductor
    }

    /// Axial conventional current density, or `None` outside the conductor.
    pub const fn axial_current_density(self) -> Option<AmpsPerSquareMeter> {
        self.axial_current_density
    }

    /// Interior axial electric field, or `None` where the external field is unspecified.
    pub const fn axial_electric_field(self) -> Option<VoltsPerMeter> {
        self.axial_electric_field
    }

    /// Axial electron drift velocity, or `None` outside the conductor.
    pub const fn electron_drift_velocity(self) -> Option<MetersPerSecond> {
        self.electron_drift_velocity
    }

    /// Signed azimuthal magnetic flux density from Ampère's law.
    pub const fn azimuthal_magnetic_flux_density(self) -> Teslas {
        self.azimuthal_magnetic_flux_density
    }

    /// Signed radial Poynting flux, positive outward; `None` outside the conductor.
    pub const fn radial_poynting_flux(self) -> Option<WattsPerSquareMeter> {
        self.radial_poynting_flux
    }

    /// Whole-conductor Joule heating per unit length for the sampled current.
    pub const fn joule_heating_per_length(self) -> WattsPerMeter {
        self.joule_heating_per_length
    }
}

/// Invalid model inputs or a derived value outside the representable range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RoundConductorError {
    /// A material property or temperature must be finite and strictly positive.
    InvalidPositiveProperty { name: &'static str, value: f64 },
    /// Source validity bounds are reversed.
    InvalidTemperatureRange { minimum: f64, maximum: f64 },
    /// A temperature request is outside the declared material source range.
    TemperatureOutsideMaterialRange {
        temperature: f64,
        minimum: f64,
        maximum: f64,
    },
    /// A temperature request is outside the supplied resistivity table.
    TemperatureOutsideResistivityTable {
        temperature: f64,
        minimum: f64,
        maximum: f64,
    },
    /// A fixed-property material cannot predict resistivity away from its reference.
    TemperatureDependentResistivityUnavailable { temperature: f64, reference: f64 },
    /// Temperature-dependent data requires at least two points.
    InsufficientResistivityPoints { point_count: usize },
    /// Table temperatures must be strictly increasing.
    TemperaturesNotStrictlyIncreasing { previous: f64, next: f64 },
    /// Resistivity table endpoints must lie inside the declared source range.
    ResistivityTableOutsideMaterialRange {
        table_minimum: f64,
        table_maximum: f64,
        valid_minimum: f64,
        valid_maximum: f64,
    },
    /// Reference temperature is outside source validity bounds.
    ReferenceTemperatureOutsideRange {
        reference: f64,
        minimum: f64,
        maximum: f64,
    },
    /// Material provenance must contain non-whitespace text.
    MissingMaterialProvenance,
    /// The conductor radius must be finite and strictly positive.
    InvalidRadius(f64),
    /// Observation radius must be finite and nonnegative.
    InvalidObservationRadius(f64),
    /// Derived geometry, field, velocity, or energy is unrepresentable.
    DerivedValueOutOfRange(&'static str),
    /// Drift speed at or above c violates the nonrelativistic conductor model.
    DriftSpeedOutsideModel { meters_per_second: f64 },
}

impl fmt::Display for RoundConductorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPositiveProperty { name, value } => {
                write!(f, "{name} must be finite and positive, got {value}")
            }
            Self::InvalidTemperatureRange { minimum, maximum } => write!(
                f,
                "material validity range must be ordered, got {minimum} K..{maximum} K"
            ),
            Self::TemperatureOutsideMaterialRange {
                temperature,
                minimum,
                maximum,
            } => write!(
                f,
                "temperature {temperature} K is outside material source range {minimum} K..{maximum} K"
            ),
            Self::TemperatureOutsideResistivityTable {
                temperature,
                minimum,
                maximum,
            } => write!(
                f,
                "temperature {temperature} K is outside resistivity table range {minimum} K..{maximum} K"
            ),
            Self::TemperatureDependentResistivityUnavailable {
                temperature,
                reference,
            } => write!(
                f,
                "temperature-dependent resistivity is unavailable at {temperature} K; fixed property is defined at {reference} K"
            ),
            Self::InsufficientResistivityPoints { point_count } => write!(
                f,
                "resistivity table requires at least two points, got {point_count}"
            ),
            Self::TemperaturesNotStrictlyIncreasing { previous, next } => write!(
                f,
                "resistivity table temperatures must strictly increase, got {previous} K then {next} K"
            ),
            Self::ResistivityTableOutsideMaterialRange {
                table_minimum,
                table_maximum,
                valid_minimum,
                valid_maximum,
            } => write!(
                f,
                "resistivity table range {table_minimum} K..{table_maximum} K is outside material source range {valid_minimum} K..{valid_maximum} K"
            ),
            Self::ReferenceTemperatureOutsideRange {
                reference,
                minimum,
                maximum,
            } => write!(
                f,
                "reference temperature {reference} K is outside source range {minimum} K..{maximum} K"
            ),
            Self::MissingMaterialProvenance => {
                f.write_str("caller-supplied material properties require provenance")
            }
            Self::InvalidRadius(radius) => {
                write!(f, "solid round-conductor radius must be positive, got {radius} m")
            }
            Self::InvalidObservationRadius(radius) => write!(
                f,
                "observation radius must be finite and nonnegative, got {radius} m"
            ),
            Self::DerivedValueOutOfRange(quantity) => {
                write!(f, "derived {quantity} is outside the representable f64 range")
            }
            Self::DriftSpeedOutsideModel { meters_per_second } => write!(
                f,
                "electron drift speed {meters_per_second} m/s reaches or exceeds c; the conductor model is nonrelativistic"
            ),
        }
    }
}

impl std::error::Error for RoundConductorError {}

fn checked_monomial(
    sign: f64,
    numerators: &[f64],
    denominators: &[f64],
    quantity: &'static str,
) -> Result<f64, RoundConductorError> {
    if sign == 0.0 || numerators.contains(&0.0) {
        return Ok(0.0);
    }

    let mut direct = sign;
    let mut direct_path_is_accurate = true;
    for &factor in numerators {
        direct *= factor;
        if !direct.is_finite() || direct == 0.0 || direct.abs() < f64::MIN_POSITIVE {
            direct_path_is_accurate = false;
            break;
        }
    }
    if direct_path_is_accurate {
        for &factor in denominators {
            direct /= factor;
            if !direct.is_finite() || direct == 0.0 || direct.abs() < f64::MIN_POSITIVE {
                direct_path_is_accurate = false;
                break;
            }
        }
    }
    if direct_path_is_accurate {
        return Ok(direct);
    }

    let log_magnitude = numerators.iter().map(|value| value.abs().ln()).sum::<f64>()
        - denominators
            .iter()
            .map(|value| value.abs().ln())
            .sum::<f64>();
    let minimum_subnormal = f64::from_bits(1);
    if !log_magnitude.is_finite()
        || log_magnitude > f64::MAX.ln()
        || log_magnitude < minimum_subnormal.ln()
    {
        return Err(RoundConductorError::DerivedValueOutOfRange(quantity));
    }
    let value = sign * log_magnitude.exp();
    if value.is_finite() && value != 0.0 {
        Ok(value)
    } else {
        Err(RoundConductorError::DerivedValueOutOfRange(quantity))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // About 90 f64 epsilons covers rounding across the independently
    // evaluated cylindrical formulas, energy identity, interpolation
    // midpoint, and scaled-arithmetic regressions. It is not a
    // physical/material uncertainty tolerance.
    const TOLERANCE: f64 = 2.0e-14;

    fn meters(value: f64) -> Meters {
        Meters::new(value).unwrap()
    }

    fn amps(value: f64) -> Amps {
        Amps::new(value).unwrap()
    }

    fn ohm_meters(value: f64) -> OhmMeters {
        OhmMeters::new(value).unwrap()
    }

    fn resistivity_point(temperature: f64, resistivity: f64) -> ResistivityTemperaturePoint {
        ResistivityTemperaturePoint::new(kelvins(temperature), ohm_meters(resistivity)).unwrap()
    }

    fn number_density(value: f64) -> PerCubicMeter {
        PerCubicMeter::new(value).unwrap()
    }

    fn kelvins(value: f64) -> Kelvins {
        Kelvins::new(value).unwrap()
    }

    fn properties() -> RoundConductorProperties {
        RoundConductorProperties::new(
            ohm_meters(1.68e-8),
            number_density(8.5e28),
            kelvins(293.15),
            kelvins(250.0),
            kelvins(400.0),
            "caller-supplied synthetic test values at 293.15 K",
        )
        .unwrap()
    }

    fn resistivity_table() -> TemperatureResistivityTable {
        TemperatureResistivityTable::new(vec![
            ResistivityTemperaturePoint::new(kelvins(250.0), ohm_meters(1.0e-8)).unwrap(),
            ResistivityTemperaturePoint::new(kelvins(300.0), ohm_meters(2.0e-8)).unwrap(),
            ResistivityTemperaturePoint::new(kelvins(400.0), ohm_meters(4.0e-8)).unwrap(),
        ])
        .unwrap()
    }

    fn temperature_dependent_properties() -> RoundConductorProperties {
        RoundConductorProperties::new_with_resistivity_table(
            resistivity_table(),
            number_density(8.5e28),
            kelvins(300.0),
            kelvins(230.0),
            kelvins(450.0),
            "caller-supplied synthetic linear resistivity curve",
        )
        .unwrap()
    }

    fn conductor(radius: f64) -> SolidRoundConductor {
        SolidRoundConductor::new(meters(radius), properties()).unwrap()
    }

    fn close(actual: f64, expected: f64) {
        let scale = expected.abs().max(f64::MIN_POSITIVE);
        assert!(
            (actual - expected).abs() <= TOLERANCE * scale,
            "actual={actual:.17e}, expected={expected:.17e}, relative tolerance={TOLERANCE:e}"
        );
    }

    #[test]
    fn inside_center_surface_and_outside_match_cylindrical_references() {
        let radius = 0.05;
        let current = 10.0;
        let resistivity = 1.68e-8;
        let density = 8.5e28;
        let model = conductor(radius);
        let area = core::f64::consts::PI * radius * radius;
        let current_density = current / area;
        let electric_field = resistivity * current_density;

        let center = model.sample(amps(current), meters(0.0)).unwrap();
        assert!(center.inside_conductor());
        close(
            center.axial_current_density().unwrap().get(),
            current_density,
        );
        close(center.axial_electric_field().unwrap().get(), electric_field);
        let electron_drift_velocity = center.electron_drift_velocity().unwrap().get();
        close(
            electron_drift_velocity,
            -current_density / (density * ELEMENTARY_CHARGE_COULOMBS),
        );
        close(
            -density * ELEMENTARY_CHARGE_COULOMBS * electron_drift_velocity,
            current_density,
        );
        assert_eq!(center.azimuthal_magnetic_flux_density(), Teslas::ZERO);
        assert_eq!(
            center.radial_poynting_flux().unwrap(),
            WattsPerSquareMeter::ZERO
        );

        let interior_radius = radius * 0.4;
        let interior = model
            .sample(amps(current), meters(interior_radius))
            .unwrap();
        close(
            interior.azimuthal_magnetic_flux_density().get(),
            VACUUM_PERMEABILITY_HENRY_PER_METER * current * interior_radius
                / (TAU * radius * radius),
        );
        close(
            interior.radial_poynting_flux().unwrap().get(),
            -electric_field
                * (VACUUM_PERMEABILITY_HENRY_PER_METER * current * interior_radius
                    / (TAU * radius * radius))
                / VACUUM_PERMEABILITY_HENRY_PER_METER,
        );

        let surface = model.sample(amps(current), meters(radius)).unwrap();
        close(
            surface.azimuthal_magnetic_flux_density().get(),
            VACUUM_PERMEABILITY_HENRY_PER_METER * current / (TAU * radius),
        );
        let outside = model.sample(amps(current), meters(2.0 * radius)).unwrap();
        assert!(!outside.inside_conductor());
        assert_eq!(outside.axial_current_density(), None);
        assert_eq!(outside.axial_electric_field(), None);
        assert_eq!(outside.electron_drift_velocity(), None);
        assert_eq!(outside.radial_poynting_flux(), None);
        close(
            outside.azimuthal_magnetic_flux_density().get(),
            VACUUM_PERMEABILITY_HENRY_PER_METER * current / (TAU * 2.0 * radius),
        );
        close(
            surface.azimuthal_magnetic_flux_density().get(),
            model
                .sample(amps(current), meters(radius * (1.0 + 1.0e-12)))
                .unwrap()
                .azimuthal_magnetic_flux_density()
                .get()
                * (1.0 + 1.0e-12),
        );
    }

    #[test]
    fn signed_current_reverses_electron_drift_and_magnetic_field_but_flux_stays_inward() {
        let model = conductor(0.05);
        let positive = model.sample(amps(10.0), meters(0.05)).unwrap();
        let negative = model.sample(amps(-10.0), meters(0.05)).unwrap();
        close(
            positive.axial_current_density().unwrap().get(),
            -negative.axial_current_density().unwrap().get(),
        );
        close(
            positive.electron_drift_velocity().unwrap().get(),
            -negative.electron_drift_velocity().unwrap().get(),
        );
        close(
            positive.azimuthal_magnetic_flux_density().get(),
            -negative.azimuthal_magnetic_flux_density().get(),
        );
        assert!(positive.radial_poynting_flux().unwrap().get() < 0.0);
        assert!(negative.radial_poynting_flux().unwrap().get() < 0.0);
        close(
            positive.radial_poynting_flux().unwrap().get(),
            negative.radial_poynting_flux().unwrap().get(),
        );
        close(
            positive.joule_heating_per_length().get(),
            negative.joule_heating_per_length().get(),
        );
    }

    #[test]
    fn surface_poynting_power_matches_independent_joule_and_resistance_per_length() {
        let radius = 0.05;
        let current = -10.0;
        let resistivity = 1.68e-8;
        let model = conductor(radius);
        let surface = model.sample(amps(current), meters(radius)).unwrap();
        let inward_poynting_power_per_length =
            -TAU * radius * surface.radial_poynting_flux().unwrap().get();
        let area = core::f64::consts::PI * radius * radius;
        let resistance_per_length = resistivity / area;
        let independent_joule_power = resistivity * current * current / area;
        close(inward_poynting_power_per_length, independent_joule_power);
        close(
            surface.joule_heating_per_length().get(),
            independent_joule_power,
        );
        close(
            current * current * resistance_per_length,
            independent_joule_power,
        );
    }

    #[test]
    fn zero_current_fields_are_zero_and_external_fields_remain_unspecified() {
        let model = conductor(0.05);
        let inside = model.sample(amps(0.0), meters(0.03)).unwrap();
        assert_eq!(
            inside.axial_current_density().unwrap(),
            AmpsPerSquareMeter::ZERO
        );
        assert_eq!(inside.axial_electric_field().unwrap(), VoltsPerMeter::ZERO);
        assert_eq!(
            inside.electron_drift_velocity().unwrap(),
            MetersPerSecond::ZERO
        );
        assert_eq!(inside.azimuthal_magnetic_flux_density(), Teslas::ZERO);
        assert_eq!(
            inside.radial_poynting_flux().unwrap(),
            WattsPerSquareMeter::ZERO
        );
        assert_eq!(inside.joule_heating_per_length(), WattsPerMeter::ZERO);

        let outside = model.sample(amps(0.0), meters(0.1)).unwrap();
        assert_eq!(outside.azimuthal_magnetic_flux_density(), Teslas::ZERO);
        assert_eq!(outside.axial_electric_field(), None);
        assert_eq!(outside.radial_poynting_flux(), None);
    }

    #[test]
    fn material_provenance_and_validity_metadata_are_retained() {
        let properties = properties();
        assert_eq!(properties.reference_temperature().get(), 293.15);
        assert_eq!(properties.valid_temperature_minimum().get(), 250.0);
        assert_eq!(properties.valid_temperature_maximum().get(), 400.0);
        assert!(properties.provenance().contains("synthetic test values"));
    }

    #[test]
    fn resistivity_table_returns_knots_and_independent_linear_midpoint() {
        let table = resistivity_table();
        assert_eq!(table.points().len(), 3);
        assert_eq!(
            table.resistivity_at(kelvins(250.0)).unwrap(),
            ohm_meters(1.0e-8)
        );
        assert_eq!(
            table.resistivity_at(kelvins(300.0)).unwrap(),
            ohm_meters(2.0e-8)
        );
        assert_eq!(
            table.resistivity_at(kelvins(400.0)).unwrap(),
            ohm_meters(4.0e-8)
        );

        // Between the independent 300 K and 400 K synthetic endpoints,
        // linear-in-temperature resistivity at 350 K is their arithmetic mean.
        let expected_midpoint = (2.0e-8 + 4.0e-8) / 2.0;
        close(
            table.resistivity_at(kelvins(350.0)).unwrap().get(),
            expected_midpoint,
        );

        let minimum_subnormal = f64::from_bits(1);
        let subnormal_table = TemperatureResistivityTable::new(vec![
            resistivity_point(300.0, minimum_subnormal),
            resistivity_point(400.0, minimum_subnormal),
        ])
        .unwrap();
        assert_eq!(
            subnormal_table
                .resistivity_at(kelvins(350.0))
                .unwrap()
                .get(),
            minimum_subnormal
        );
    }

    #[test]
    fn temperature_sample_preserves_signed_fields_and_energy_identity_at_multiple_temperatures() {
        let radius = 0.05;
        let area = core::f64::consts::PI * radius * radius;
        let current = 10.0;
        let current_density = current / area;
        let model =
            SolidRoundConductor::new(meters(radius), temperature_dependent_properties()).unwrap();

        // Synthetic reference curve is exactly linear on [300 K, 400 K], so
        // the independent reference is rho(T)=2e-8 + (T-300 K)*2e-10 Ω·m/K.
        for temperature in [300.0, 325.0, 350.0, 400.0] {
            let expected_resistivity = 2.0e-8 + (temperature - 300.0) * 2.0e-10;
            for signed_current in [current, -current] {
                let sample = model
                    .sample_at_temperature(
                        amps(signed_current),
                        meters(radius),
                        kelvins(temperature),
                    )
                    .unwrap();
                close(sample.resistivity().get(), expected_resistivity);
                assert_eq!(sample.temperature(), kelvins(temperature));
                close(
                    sample.axial_current_density().unwrap().get(),
                    signed_current / area,
                );
                let expected_electric_field = expected_resistivity * signed_current / area;
                close(
                    sample.axial_electric_field().unwrap().get(),
                    expected_electric_field,
                );
                let expected_magnetic_field =
                    VACUUM_PERMEABILITY_HENRY_PER_METER * signed_current / (TAU * radius);
                close(
                    sample.azimuthal_magnetic_flux_density().get(),
                    expected_magnetic_field,
                );

                let expected_surface_flux =
                    -expected_resistivity * current_density * current_density * radius / 2.0;
                close(
                    sample.radial_poynting_flux().unwrap().get(),
                    expected_surface_flux,
                );
                let inward_flux_power_per_length =
                    -TAU * radius * sample.radial_poynting_flux().unwrap().get();
                let independent_joule_power =
                    expected_resistivity * signed_current * signed_current / area;
                close(inward_flux_power_per_length, independent_joule_power);
                close(
                    sample.joule_heating_per_length().get(),
                    independent_joule_power,
                );
            }
        }

        let reference_sample = model.sample(amps(current), meters(radius)).unwrap();
        let explicit_reference_sample = model
            .sample_at_temperature(amps(current), meters(radius), kelvins(300.0))
            .unwrap();
        assert_eq!(reference_sample, explicit_reference_sample);
    }

    #[test]
    fn temperature_sampling_rejects_out_of_table_and_source_ranges() {
        let model =
            SolidRoundConductor::new(meters(0.05), temperature_dependent_properties()).unwrap();
        assert!(matches!(
            model.sample_at_temperature(amps(1.0), meters(0.0), kelvins(240.0)),
            Err(RoundConductorError::TemperatureOutsideResistivityTable {
                temperature: 240.0,
                minimum: 250.0,
                maximum: 400.0,
            })
        ));
        assert!(matches!(
            model.sample_at_temperature(amps(1.0), meters(0.0), kelvins(460.0)),
            Err(RoundConductorError::TemperatureOutsideMaterialRange {
                temperature: 460.0,
                minimum: 230.0,
                maximum: 450.0,
            })
        ));

        let fixed_model = SolidRoundConductor::new(meters(0.05), properties()).unwrap();
        assert!(fixed_model
            .sample_at_temperature(amps(1.0), meters(0.0), kelvins(293.15))
            .is_ok());
        assert!(matches!(
            fixed_model.sample_at_temperature(amps(1.0), meters(0.0), kelvins(300.0)),
            Err(
                RoundConductorError::TemperatureDependentResistivityUnavailable {
                    temperature: 300.0,
                    reference: 293.15,
                }
            )
        ));
        assert!(matches!(
            fixed_model.sample_at_temperature(amps(1.0), meters(0.0), kelvins(450.0)),
            Err(RoundConductorError::TemperatureOutsideMaterialRange {
                temperature: 450.0,
                ..
            })
        ));
    }

    #[test]
    fn resistivity_table_rejects_invalid_points_order_and_metadata() {
        let point = |temperature, resistivity| {
            ResistivityTemperaturePoint::new(kelvins(temperature), ohm_meters(resistivity))
        };
        assert!(matches!(
            TemperatureResistivityTable::new(vec![point(300.0, 2.0e-8).unwrap()]),
            Err(RoundConductorError::InsufficientResistivityPoints { point_count: 1 })
        ));
        assert!(matches!(
            point(300.0, 0.0),
            Err(RoundConductorError::InvalidPositiveProperty {
                name: "resistivity",
                ..
            })
        ));
        assert!(matches!(
            TemperatureResistivityTable::new(vec![
                point(300.0, 2.0e-8).unwrap(),
                point(300.0, 3.0e-8).unwrap(),
            ]),
            Err(RoundConductorError::TemperaturesNotStrictlyIncreasing { .. })
        ));
        assert!(matches!(
            TemperatureResistivityTable::new(vec![
                point(350.0, 3.0e-8).unwrap(),
                point(300.0, 2.0e-8).unwrap(),
            ]),
            Err(RoundConductorError::TemperaturesNotStrictlyIncreasing { .. })
        ));
        assert!(matches!(
            RoundConductorProperties::new_with_resistivity_table(
                resistivity_table(),
                number_density(8.5e28),
                kelvins(225.0),
                kelvins(230.0),
                kelvins(450.0),
                "synthetic range mismatch",
            ),
            Err(RoundConductorError::TemperatureOutsideResistivityTable { .. })
        ));
        assert!(matches!(
            RoundConductorProperties::new_with_resistivity_table(
                resistivity_table(),
                number_density(8.5e28),
                kelvins(300.0),
                kelvins(260.0),
                kelvins(390.0),
                "synthetic table outside declared source range",
            ),
            Err(RoundConductorError::ResistivityTableOutsideMaterialRange { .. })
        ));
    }

    #[test]
    fn rejects_invalid_material_geometry_and_observation_inputs() {
        for invalid in [0.0, -1.0] {
            assert!(matches!(
                SolidRoundConductor::new(meters(invalid), properties()),
                Err(RoundConductorError::InvalidRadius(_))
            ));
        }
        assert!(matches!(
            SolidRoundConductor::new(meters(1.0e200), properties()),
            Err(RoundConductorError::DerivedValueOutOfRange(
                "cross-sectional area"
            ))
        ));
        assert!(matches!(
            RoundConductorProperties::new(
                ohm_meters(0.0),
                number_density(8.5e28),
                kelvins(293.15),
                kelvins(250.0),
                kelvins(400.0),
                "valid provenance",
            ),
            Err(RoundConductorError::InvalidPositiveProperty {
                name: "resistivity",
                ..
            })
        ));
        assert!(matches!(
            RoundConductorProperties::new(
                ohm_meters(1.0e-8),
                number_density(-1.0),
                kelvins(293.15),
                kelvins(250.0),
                kelvins(400.0),
                "valid provenance",
            ),
            Err(RoundConductorError::InvalidPositiveProperty {
                name: "free_electron_number_density",
                ..
            })
        ));
        assert!(matches!(
            RoundConductorProperties::new(
                ohm_meters(1.0e-8),
                number_density(1.0e28),
                kelvins(240.0),
                kelvins(250.0),
                kelvins(400.0),
                "valid provenance",
            ),
            Err(RoundConductorError::ReferenceTemperatureOutsideRange { .. })
        ));
        assert!(matches!(
            RoundConductorProperties::new(
                ohm_meters(1.0e-8),
                number_density(1.0e28),
                kelvins(293.15),
                kelvins(400.0),
                kelvins(250.0),
                "valid provenance",
            ),
            Err(RoundConductorError::InvalidTemperatureRange { .. })
        ));
        assert_eq!(
            RoundConductorProperties::new(
                ohm_meters(1.0e-8),
                number_density(1.0e28),
                kelvins(293.15),
                kelvins(250.0),
                kelvins(400.0),
                "   ",
            ),
            Err(RoundConductorError::MissingMaterialProvenance)
        );
        assert_eq!(
            conductor(0.05).sample(amps(1.0), meters(-1.0)),
            Err(RoundConductorError::InvalidObservationRadius(-1.0))
        );
    }

    #[test]
    fn rejects_out_of_range_derived_fields_and_superluminal_drift() {
        let tiny = SolidRoundConductor::new(meters(1.0e-100), properties()).unwrap();
        assert_eq!(
            tiny.sample(amps(f64::MAX), meters(0.5e-100)),
            Err(RoundConductorError::DerivedValueOutOfRange(
                "axial current density"
            ))
        );

        let sparse_electrons = RoundConductorProperties::new(
            ohm_meters(1.0e-8),
            number_density(1.0e-40),
            kelvins(300.0),
            kelvins(250.0),
            kelvins(400.0),
            "explicit synthetic validity fixture",
        )
        .unwrap();
        let model = SolidRoundConductor::new(meters(1.0), sparse_electrons).unwrap();
        assert!(matches!(
            model.sample(amps(1.0), meters(0.5)),
            Err(RoundConductorError::DriftSpeedOutsideModel { .. })
        ));
    }

    #[test]
    fn exterior_magnetic_sample_does_not_require_an_unreported_interior_current_density() {
        let tiny_resistivity = OhmMeters::new(f64::from_bits(1)).unwrap();
        let properties = RoundConductorProperties::new(
            tiny_resistivity,
            number_density(1.0e28),
            kelvins(300.0),
            kelvins(250.0),
            kelvins(400.0),
            "synthetic range fixture for exterior-field evaluation",
        )
        .unwrap();
        let radius = 1.0e-100;
        let current = 1.0e109;
        let model = SolidRoundConductor::new(meters(radius), properties).unwrap();
        let outside = model.sample(amps(current), meters(1.0e100)).unwrap();

        assert!(!outside.inside_conductor());
        assert_eq!(outside.axial_current_density(), None);
        close(
            outside.azimuthal_magnetic_flux_density().get(),
            VACUUM_PERMEABILITY_HENRY_PER_METER * current / (TAU * 1.0e100),
        );
        assert!(outside.joule_heating_per_length().get().is_finite());
    }

    #[test]
    fn drift_falls_back_to_scaled_arithmetic_after_subnormal_intermediate() {
        let density = 1.0e308;
        let radius = 1.0;
        let target_current_density = 1.0e-15;
        let current = target_current_density * core::f64::consts::PI * radius * radius;
        let properties = RoundConductorProperties::new(
            ohm_meters(1.0e-8),
            number_density(density),
            kelvins(300.0),
            kelvins(250.0),
            kelvins(400.0),
            "synthetic subnormal-intermediate regression",
        )
        .unwrap();
        let model = SolidRoundConductor::new(meters(radius), properties).unwrap();
        let sample = model.sample(amps(current), meters(0.0)).unwrap();
        let current_density = sample.axial_current_density().unwrap().get();
        let expected_drift = -current_density / (density * ELEMENTARY_CHARGE_COULOMBS);

        close(
            sample.electron_drift_velocity().unwrap().get(),
            expected_drift,
        );
    }
}
