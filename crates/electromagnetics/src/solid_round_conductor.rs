//! Steady fields and energy flow for an ideal solid round conductor.
//!
//! The model is an infinite cylinder along +Z with uniform axial current
//! density, fixed caller-supplied electrical properties, and vacuum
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

/// Caller-supplied, fixed electrical properties for a homogeneous conductor.
///
/// Resistivity and free-electron number density are values at
/// `reference_temperature`. Their provenance and source validity range are
/// retained for result inspection. This model uses the values as constants;
/// it does not interpolate them or predict temperature effects.
#[derive(Clone, Debug, PartialEq)]
pub struct RoundConductorProperties {
    resistivity: OhmMeters,
    free_electron_number_density: PerCubicMeter,
    reference_temperature: Kelvins,
    valid_temperature_minimum: Kelvins,
    valid_temperature_maximum: Kelvins,
    provenance: String,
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
        })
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

    /// Provenance supplied by the caller for these fixed material values.
    pub fn provenance(&self) -> &str {
        &self.provenance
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
                    &[self.properties.resistivity.get(), current_density.abs()],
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
                            self.properties.resistivity.get(),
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
                self.properties.resistivity.get(),
                current_amperes.abs(),
                current_amperes.abs(),
            ],
            &[area],
            "Joule heating per unit length",
        )?;

        Ok(RoundConductorFieldSample {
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
    // evaluated cylindrical formulas, energy identity, and scaled-arithmetic
    // regression. It is not a physical/material uncertainty tolerance.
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
