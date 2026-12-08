//! Steady fields and energy flow for an ideal solid round conductor.
//!
//! The model is an infinite cylinder along a caller-selected axis with
//! uniform axial current density, caller-supplied electrical properties, and
//! vacuum permeability. The radial-distance sampler uses +Z through the
//! origin; the world-space sampler accepts an explicit axis and observation
//! point. Both are analytical local previews, not finite-conductor,
//! return-path, thermal, or transient Maxwell solution. Interior axial
//! electric field and radial Poynting flux are reported only on the conductor
//! side of the surface; the external electric field and energy flow depend on
//! the omitted drive and return geometry.

use core::f64::consts::TAU;
use core::fmt;

use electrocad_geometry::Point3;
use electrocad_units::{
    Amps, AmpsPerSquareMeter, Kelvins, Meters, MetersPerSecond, OhmMeters, PerCubicMeter,
    QuantityError, SquareMeters, Teslas, VoltsPerMeter, WattsPerMeter, WattsPerSquareMeter,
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

/// World-space axis of an ideal infinite round conductor.
///
/// `unit_direction` is dimensionless and normalized by [`Self::new`]. Positive
/// conventional current follows this direction. Local azimuthal quantities use
/// the right-handed cylindrical basis around the axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundConductorAxis {
    origin: Point3,
    // The supplied direction scaled by an exact power of two. Retaining it
    // avoids changing the represented axis through component rounding during
    // unit normalization.
    scaled_direction: [f64; 3],
    scaled_direction_norm: f64,
    unit_direction: [f64; 3],
}

impl RoundConductorAxis {
    /// Creates an axis from a finite SI origin and a finite nonzero direction.
    ///
    /// The direction components are dimensionless. They need not be normalized;
    /// finite inputs are scaled before normalization to avoid overflow and
    /// underflow. If normalization would erase a nonzero component, the axis
    /// is rejected rather than silently changed. Scaling is checked for loss
    /// of represented component precision before the axis is accepted.
    pub fn new(origin: Point3, direction: [f64; 3]) -> Result<Self, RoundConductorError> {
        if direction.iter().any(|component| !component.is_finite()) {
            return Err(RoundConductorError::InvalidAxisDirection(direction));
        }
        let scale = direction.iter().copied().map(f64::abs).fold(0.0, f64::max);
        if !scale.is_finite() || scale == 0.0 {
            return Err(RoundConductorError::InvalidAxisDirection(direction));
        }

        let exponent = binary_exponent(scale);
        // Put the largest component in [1, 2), preserving every surviving
        // significand bit. A component lost to scaling would also be erased
        // by normalization and is rejected below.
        let scaled = direction.map(|component| scale_by_power_of_two(component, -exponent));
        let direction_scaling_lost_information =
            direction.iter().zip(scaled).any(|(original, value)| {
                value == 0.0 && *original != 0.0
                    || scale_by_power_of_two(value, exponent).to_bits() != original.to_bits()
            });
        if direction_scaling_lost_information {
            return Err(RoundConductorError::AxisDirectionNormalizationOutOfRange);
        }
        let norm = scaled[0].hypot(scaled[1]).hypot(scaled[2]);
        if !norm.is_finite() || norm == 0.0 {
            return Err(RoundConductorError::InvalidAxisDirection(direction));
        }
        let unit_direction = scaled.map(|component| component / norm);
        if direction
            .iter()
            .zip(unit_direction)
            .any(|(original, normalized)| *original != 0.0 && normalized == 0.0)
        {
            return Err(RoundConductorError::AxisDirectionNormalizationOutOfRange);
        }
        if unit_direction
            .iter()
            .any(|component| !component.is_finite())
        {
            return Err(RoundConductorError::AxisDirectionNormalizationOutOfRange);
        }

        Ok(Self {
            origin,
            scaled_direction: scaled,
            scaled_direction_norm: norm,
            unit_direction,
        })
    }

    /// Point on the infinite axis in SI world coordinates.
    pub const fn origin(self) -> Point3 {
        self.origin
    }

    /// Normalized, dimensionless direction components in world XYZ order.
    pub const fn unit_direction(self) -> [f64; 3] {
        self.unit_direction
    }
}

/// A world-space XYZ vector whose components all have the same SI quantity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldVector3<Q> {
    x: Q,
    y: Q,
    z: Q,
}

impl<Q: Copy> WorldVector3<Q> {
    /// X component in SI units.
    pub const fn x(self) -> Q {
        self.x
    }

    /// Y component in SI units.
    pub const fn y(self) -> Q {
        self.y
    }

    /// Z component in SI units.
    pub const fn z(self) -> Q {
        self.z
    }
}

/// One coherent arbitrary-axis sample with local cylindrical scalars and
/// world-space vector components.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundConductorVectorFieldSample {
    cylindrical: RoundConductorFieldSample,
    current_density: Option<WorldVector3<AmpsPerSquareMeter>>,
    electric_field: Option<WorldVector3<VoltsPerMeter>>,
    electron_drift_velocity: Option<WorldVector3<MetersPerSecond>>,
    magnetic_flux_density: WorldVector3<Teslas>,
    poynting_flux: Option<WorldVector3<WattsPerSquareMeter>>,
}

impl RoundConductorVectorFieldSample {
    /// The existing local cylindrical scalar sample used to form these vectors.
    pub const fn cylindrical(self) -> RoundConductorFieldSample {
        self.cylindrical
    }

    /// World-space conventional current density, absent outside the conductor.
    pub const fn current_density(self) -> Option<WorldVector3<AmpsPerSquareMeter>> {
        self.current_density
    }

    /// World-space electric field, absent where the external field is unspecified.
    pub const fn electric_field(self) -> Option<WorldVector3<VoltsPerMeter>> {
        self.electric_field
    }

    /// World-space electron drift velocity, absent outside the conductor.
    pub const fn electron_drift_velocity(self) -> Option<WorldVector3<MetersPerSecond>> {
        self.electron_drift_velocity
    }

    /// World-space magnetic flux density in teslas.
    pub const fn magnetic_flux_density(self) -> WorldVector3<Teslas> {
        self.magnetic_flux_density
    }

    /// World-space Poynting flux, absent where external energy flow is unspecified.
    pub const fn poynting_flux(self) -> Option<WorldVector3<WattsPerSquareMeter>> {
        self.poynting_flux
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

    /// Evaluates one world-space observation using this conductor's local
    /// cylindrical steady-current model about `axis`.
    ///
    /// Positive conventional current follows `axis.unit_direction()`; the
    /// returned `Jz`, `Ez`, drift, `Bθ`, and radial Poynting values are scalar
    /// components in that local basis, not world-space vectors. The conductor
    /// remains infinite along the supplied axis. This method does not model
    /// finite ends, bends, a return path, external E/energy flow, or thermal
    /// coupling. The external fields have the same `None` limits as
    /// [`Self::sample`].
    pub fn sample_along_axis(
        &self,
        current: Amps,
        axis: RoundConductorAxis,
        observation: Point3,
    ) -> Result<RoundConductorFieldSample, RoundConductorError> {
        let radial_position = radial_position_to_axis(axis, observation)?;
        self.sample(current, radial_position.distance)
    }

    /// Evaluates one world-space observation with caller-supplied material
    /// temperature about `axis`.
    ///
    /// The local cylindrical quantities, direction convention, infinite-axis
    /// assumptions, and external-field limits match [`Self::sample_along_axis`].
    /// Resistivity follows the existing fixed-reference or bounded tabulated
    /// material model; electron density remains fixed at its reference value.
    pub fn sample_along_axis_at_temperature(
        &self,
        current: Amps,
        axis: RoundConductorAxis,
        observation: Point3,
        temperature: Kelvins,
    ) -> Result<RoundConductorFieldSample, RoundConductorError> {
        let radial_position = radial_position_to_axis(axis, observation)?;
        self.sample_at_temperature(current, radial_position.distance, temperature)
    }

    /// Evaluates an arbitrary-axis sample and converts its local fields to
    /// world-space XYZ vectors using the same observation and radial solution.
    ///
    /// The returned value includes the local cylindrical scalars as well as
    /// vectors for current density, electric field, electron drift, magnetic
    /// flux density, and Poynting flux. At the axis, magnetic and Poynting
    /// vectors are zero; no radial direction is invented. External E and
    /// Poynting flow remain `None` outside the conductor.
    pub fn sample_along_axis_with_vectors(
        &self,
        current: Amps,
        axis: RoundConductorAxis,
        observation: Point3,
    ) -> Result<RoundConductorVectorFieldSample, RoundConductorError> {
        let radial_position = radial_position_to_axis(axis, observation)?;
        let cylindrical = self.sample(current, radial_position.distance)?;
        world_vector_field_sample(cylindrical, axis, radial_position)
    }

    /// Temperature-aware form of [`Self::sample_along_axis_with_vectors`].
    pub fn sample_along_axis_at_temperature_with_vectors(
        &self,
        current: Amps,
        axis: RoundConductorAxis,
        observation: Point3,
        temperature: Kelvins,
    ) -> Result<RoundConductorVectorFieldSample, RoundConductorError> {
        let radial_position = radial_position_to_axis(axis, observation)?;
        let cylindrical =
            self.sample_at_temperature(current, radial_position.distance, temperature)?;
        world_vector_field_sample(cylindrical, axis, radial_position)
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

fn binary_exponent(value: f64) -> i32 {
    let bits = value.abs().to_bits();
    let exponent_bits = ((bits >> 52) & 0x7ff) as i32;
    if exponent_bits != 0 {
        exponent_bits - 1023
    } else {
        let fraction = bits & ((1_u64 << 52) - 1);
        (63 - fraction.leading_zeros() as i32) - 1074
    }
}

fn scale_by_power_of_two(mut value: f64, mut shift: i32) -> f64 {
    while shift > 1023 {
        value *= binary_power_of_two(1023);
        shift -= 1023;
    }
    while shift < -1022 {
        value *= binary_power_of_two(-1022);
        shift += 1022;
    }
    value * binary_power_of_two(shift)
}

fn binary_power_of_two(exponent: i32) -> f64 {
    debug_assert!((-1022..=1023).contains(&exponent));
    f64::from_bits(((exponent + 1023) as u64) << 52)
}

#[derive(Clone, Copy)]
struct AxisRadialPosition {
    distance: Meters,
    // Proportional to `offset × axis.direction`; its scale depends on the
    // stable path selected by the distance calculation, but its orientation
    // is the same and is used only to build the local radial frame.
    offset_cross_axis: [f64; 3],
}

fn radial_position_to_axis(
    axis: RoundConductorAxis,
    observation: Point3,
) -> Result<AxisRadialPosition, RoundConductorError> {
    let origin = axis.origin;
    let offset = [
        observation.x().get() - origin.x().get(),
        observation.y().get() - origin.y().get(),
        observation.z().get() - origin.z().get(),
    ];
    if offset.iter().any(|component| !component.is_finite()) {
        return Err(RoundConductorError::DerivedValueOutOfRange(
            "point-to-axis offset",
        ));
    }
    if offset.iter().all(|component| *component == 0.0) {
        return Ok(AxisRadialPosition {
            distance: Meters::new(0.0).expect("zero meters is finite"),
            offset_cross_axis: [0.0; 3],
        });
    }

    let scale = offset.iter().copied().map(f64::abs).fold(0.0, f64::max);
    let offset_exponent = binary_exponent(scale);
    let scaled_offset = offset.map(|component| scale_by_power_of_two(component, -offset_exponent));
    let offset_scaling_lost_information =
        offset.iter().zip(scaled_offset).any(|(original, scaled)| {
            scaled == 0.0 && *original != 0.0
                || scale_by_power_of_two(scaled, offset_exponent).to_bits() != original.to_bits()
        });
    let scaled_cross = cross_with_quality(scaled_offset, axis.scaled_direction);
    let scaled_cross_norm = scaled_cross[0]
        .0
        .hypot(scaled_cross[1].0)
        .hypot(scaled_cross[2].0);
    if !scaled_cross_norm.is_finite() {
        return Err(RoundConductorError::DerivedValueOutOfRange(
            "scaled point-to-axis radial distance",
        ));
    }

    // Retry in SI coordinates if scaling discarded an offset component or a
    // compensated product was ambiguous. The distance uses the power-of-two-scaled
    // original direction, then divides by its norm; using the separately
    // rounded unit vector here can move the represented axis enough to create
    // or erase a near-axis separation.
    let scaled_result_is_ambiguous =
        offset_scaling_lost_information || scaled_cross.iter().any(|(_, ambiguous)| *ambiguous);
    let (radial_distance, offset_cross_axis) = if scaled_result_is_ambiguous {
        let raw_cross = cross_with_quality(offset, axis.scaled_direction);
        if raw_cross.iter().any(|(_, ambiguous)| *ambiguous) {
            return Err(RoundConductorError::DerivedValueOutOfRange(
                "point-to-axis radial distance",
            ));
        }
        let raw_norm = raw_cross[0].0.hypot(raw_cross[1].0).hypot(raw_cross[2].0);
        let raw_distance = raw_norm / axis.scaled_direction_norm;
        if !raw_distance.is_finite() || (raw_norm != 0.0 && raw_distance == 0.0) {
            return Err(RoundConductorError::DerivedValueOutOfRange(
                "point-to-axis radial distance",
            ));
        }
        (raw_distance, raw_cross.map(|(component, _)| component))
    } else if scaled_cross_norm == 0.0 {
        (0.0, scaled_cross.map(|(component, _)| component))
    } else {
        let radial = scale_by_power_of_two(
            scaled_cross_norm / axis.scaled_direction_norm,
            offset_exponent,
        );
        if !radial.is_finite() || radial == 0.0 {
            return Err(RoundConductorError::DerivedValueOutOfRange(
                "point-to-axis radial distance",
            ));
        }
        (radial, scaled_cross.map(|(component, _)| component))
    };

    Ok(AxisRadialPosition {
        distance: Meters::new(radial_distance).map_err(|_| {
            RoundConductorError::DerivedValueOutOfRange("point-to-axis radial distance")
        })?,
        offset_cross_axis,
    })
}

fn world_vector_field_sample(
    cylindrical: RoundConductorFieldSample,
    axis: RoundConductorAxis,
    radial_position: AxisRadialPosition,
) -> Result<RoundConductorVectorFieldSample, RoundConductorError> {
    let (radial_direction, azimuthal_direction) =
        match local_radial_basis(axis.unit_direction, radial_position.offset_cross_axis)? {
            Some(basis) => (basis.radial, basis.azimuthal),
            None => ([0.0; 3], [0.0; 3]),
        };
    let axis_direction = axis.unit_direction;

    Ok(RoundConductorVectorFieldSample {
        cylindrical,
        current_density: optional_world_vector(
            cylindrical
                .axial_current_density()
                .map(AmpsPerSquareMeter::get),
            axis_direction,
            "world current density component",
            AmpsPerSquareMeter::new,
        )?,
        electric_field: optional_world_vector(
            cylindrical.axial_electric_field().map(VoltsPerMeter::get),
            axis_direction,
            "world electric field component",
            VoltsPerMeter::new,
        )?,
        electron_drift_velocity: optional_world_vector(
            cylindrical
                .electron_drift_velocity()
                .map(MetersPerSecond::get),
            axis_direction,
            "world electron drift component",
            MetersPerSecond::new,
        )?,
        magnetic_flux_density: world_vector3(
            cylindrical.azimuthal_magnetic_flux_density().get(),
            azimuthal_direction,
            "world magnetic flux density component",
            Teslas::new,
        )?,
        poynting_flux: optional_world_vector(
            cylindrical
                .radial_poynting_flux()
                .map(WattsPerSquareMeter::get),
            radial_direction,
            "world Poynting flux component",
            WattsPerSquareMeter::new,
        )?,
    })
}

struct LocalRadialBasis {
    radial: [f64; 3],
    azimuthal: [f64; 3],
}

fn local_radial_basis(
    axis_direction: [f64; 3],
    offset_cross_axis: [f64; 3],
) -> Result<Option<LocalRadialBasis>, RoundConductorError> {
    // `offset × axis` points opposite the right-handed azimuthal basis.
    // Normalize after scaling by the largest component so even a subnormal
    // but resolved cross product can supply its direction.
    let Some(cross_direction) =
        normalize_nonzero_vector(offset_cross_axis, "world cylindrical azimuthal basis")?
    else {
        return Ok(None);
    };
    let azimuthal_direction = cross_direction.map(|component| -component);

    // u × (-eθ) points radially outward. The axis and cross-derived frame are
    // unit scale, so these products cannot overflow; normalizing removes their
    // small floating-point orthogonality error.
    let radial_unscaled = [
        axis_direction[1] * cross_direction[2] - axis_direction[2] * cross_direction[1],
        axis_direction[2] * cross_direction[0] - axis_direction[0] * cross_direction[2],
        axis_direction[0] * cross_direction[1] - axis_direction[1] * cross_direction[0],
    ];
    let radial_direction =
        normalize_nonzero_vector(radial_unscaled, "world cylindrical radial basis")?.ok_or(
            RoundConductorError::DerivedValueOutOfRange("world cylindrical radial basis"),
        )?;
    Ok(Some(LocalRadialBasis {
        radial: radial_direction,
        azimuthal: azimuthal_direction,
    }))
}

fn normalize_nonzero_vector(
    vector: [f64; 3],
    quantity: &'static str,
) -> Result<Option<[f64; 3]>, RoundConductorError> {
    if vector.iter().any(|component| !component.is_finite()) {
        return Err(RoundConductorError::DerivedValueOutOfRange(quantity));
    }
    let scale = vector.iter().copied().map(f64::abs).fold(0.0, f64::max);
    if scale == 0.0 {
        return Ok(None);
    }
    let scaled = vector.map(|component| component / scale);
    let norm = scaled[0].hypot(scaled[1]).hypot(scaled[2]);
    if !norm.is_finite() || norm == 0.0 {
        return Err(RoundConductorError::DerivedValueOutOfRange(quantity));
    }
    let unit = scaled.map(|component| component / norm);
    if unit.iter().any(|component| !component.is_finite())
        || vector
            .iter()
            .zip(unit)
            .any(|(original, normalized)| *original != 0.0 && normalized == 0.0)
    {
        return Err(RoundConductorError::DerivedValueOutOfRange(quantity));
    }
    Ok(Some(unit))
}

fn optional_world_vector<Q>(
    value: Option<f64>,
    direction: [f64; 3],
    quantity: &'static str,
    constructor: fn(f64) -> Result<Q, QuantityError>,
) -> Result<Option<WorldVector3<Q>>, RoundConductorError> {
    value
        .map(|value| world_vector3(value, direction, quantity, constructor))
        .transpose()
}

fn world_vector3<Q>(
    magnitude: f64,
    direction: [f64; 3],
    quantity: &'static str,
    constructor: fn(f64) -> Result<Q, QuantityError>,
) -> Result<WorldVector3<Q>, RoundConductorError> {
    let mut components = [0.0; 3];
    for (component, direction_component) in components.iter_mut().zip(direction) {
        *component = magnitude * direction_component;
        if !component.is_finite()
            || (magnitude != 0.0 && direction_component != 0.0 && *component == 0.0)
        {
            return Err(RoundConductorError::DerivedValueOutOfRange(quantity));
        }
    }
    Ok(WorldVector3 {
        x: constructor(components[0])
            .map_err(|_| RoundConductorError::DerivedValueOutOfRange(quantity))?,
        y: constructor(components[1])
            .map_err(|_| RoundConductorError::DerivedValueOutOfRange(quantity))?,
        z: constructor(components[2])
            .map_err(|_| RoundConductorError::DerivedValueOutOfRange(quantity))?,
    })
}

fn cross_with_quality(lhs: [f64; 3], rhs: [f64; 3]) -> [(f64, bool); 3] {
    [
        difference_of_products(lhs[1], rhs[2], lhs[2], rhs[1]),
        difference_of_products(lhs[2], rhs[0], lhs[0], rhs[2]),
        difference_of_products(lhs[0], rhs[1], lhs[1], rhs[0]),
    ]
}

/// Computes `a*b - c*d` with product and subtraction residuals retained.
/// The boolean marks cases where an intermediate underflow/overflow means the
/// represented result cannot be established reliably.
fn difference_of_products(a: f64, b: f64, c: f64, d: f64) -> (f64, bool) {
    let first_product = a * b;
    let second_product = c * d;
    if !first_product.is_finite() || !second_product.is_finite() {
        return (0.0, true);
    }

    let first_error = a.mul_add(b, -first_product);
    let second_error = c.mul_add(d, -second_product);
    let (difference, difference_error) = two_difference(first_product, second_product);
    if !difference.is_finite() || !first_error.is_finite() || !second_error.is_finite() {
        return (0.0, true);
    }

    let product_underflow = (first_product == 0.0 && a != 0.0 && b != 0.0)
        || (second_product == 0.0 && c != 0.0 && d != 0.0);
    let low_product_uncertain = low_magnitude_product_is_inexact(a, b, first_product)
        || low_magnitude_product_is_inexact(c, d, second_product);

    // Grow an exact floating-point expansion with all residuals. A single FMA
    // corrects only the first product and cannot recover rounding in the
    // second product or in their subtraction.
    let mut expansion = SmallExpansion::empty();
    for term in [difference_error, first_error, -second_error, difference] {
        expansion = grow_expansion(expansion, term);
    }
    let value = expansion.estimate();
    let expansion_lost_to_zero = value == 0.0 && expansion.has_nonzero_component();
    (
        value,
        product_underflow || low_product_uncertain || expansion_lost_to_zero,
    )
}

fn two_difference(a: f64, b: f64) -> (f64, f64) {
    let difference = a - b;
    let b_virtual = a - difference;
    let a_virtual = difference + b_virtual;
    let b_roundoff = b_virtual - b;
    let a_roundoff = a - a_virtual;
    (difference, a_roundoff + b_roundoff)
}

fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let sum = a + b;
    let b_virtual = sum - a;
    let a_virtual = sum - b_virtual;
    let b_roundoff = b - b_virtual;
    let a_roundoff = a - a_virtual;
    (sum, a_roundoff + b_roundoff)
}

#[derive(Clone, Copy)]
struct SmallExpansion {
    components: [f64; 4],
    length: usize,
}

impl SmallExpansion {
    const fn empty() -> Self {
        Self {
            components: [0.0; 4],
            length: 0,
        }
    }

    fn estimate(self) -> f64 {
        self.components[..self.length].iter().copied().sum()
    }

    fn has_nonzero_component(self) -> bool {
        self.components[..self.length]
            .iter()
            .any(|component| *component != 0.0)
    }
}

fn grow_expansion(expansion: SmallExpansion, value: f64) -> SmallExpansion {
    let mut result = SmallExpansion::empty();
    let mut accumulator = value;
    for &component in &expansion.components[..expansion.length] {
        let (sum, error) = two_sum(accumulator, component);
        if error != 0.0 {
            result.components[result.length] = error;
            result.length += 1;
        }
        accumulator = sum;
    }
    if accumulator != 0.0 || result.length == 0 {
        result.components[result.length] = accumulator;
        result.length += 1;
    }
    result
}

fn low_magnitude_product_is_inexact(a: f64, b: f64, product: f64) -> bool {
    let exponent = (product.abs().to_bits() >> 52) & 0x7ff;
    exponent <= 1 && !exact_product_matches(a, b, product)
}

fn exact_product_matches(a: f64, b: f64, product: f64) -> bool {
    if a == 0.0 || b == 0.0 {
        return product == 0.0;
    }

    let (a_significand, a_exponent) = significand_and_exponent(a);
    let (b_significand, b_exponent) = significand_and_exponent(b);
    let (product_significand, product_exponent) = significand_and_exponent(product);
    let exact_significand = a_significand * b_significand;
    let exact_exponent = a_exponent + b_exponent;
    canonical_significand_exponent(exact_significand, exact_exponent)
        == canonical_significand_exponent(product_significand, product_exponent)
}

fn significand_and_exponent(value: f64) -> (u128, i32) {
    let bits = value.abs().to_bits();
    let fraction = bits & ((1_u64 << 52) - 1);
    let exponent = (bits >> 52) & 0x7ff;
    if exponent != 0 {
        ((fraction | (1_u64 << 52)) as u128, exponent as i32 - 1075)
    } else {
        (fraction as u128, -1074)
    }
}

fn canonical_significand_exponent(mut significand: u128, mut exponent: i32) -> (u128, i32) {
    if significand != 0 {
        let trailing_zeros = significand.trailing_zeros();
        significand >>= trailing_zeros;
        exponent += trailing_zeros as i32;
    }
    (significand, exponent)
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
    /// Axis direction components must all be finite and at least one must be
    /// nonzero.
    InvalidAxisDirection([f64; 3]),
    /// Direction scaling cannot preserve the supplied component ratio.
    AxisDirectionNormalizationOutOfRange,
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
            Self::InvalidAxisDirection(direction) => write!(
                f,
                "conductor axis direction must be finite and nonzero, got {direction:?}"
            ),
            Self::AxisDirectionNormalizationOutOfRange => f.write_str(
                "conductor axis direction is too ill-scaled to preserve its component ratio",
            ),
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

    fn point(x: f64, y: f64, z: f64) -> Point3 {
        Point3::from_meters(x, y, z).unwrap()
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

    fn vector_components<Q: Copy>(vector: WorldVector3<Q>, value: fn(Q) -> f64) -> [f64; 3] {
        [value(vector.x()), value(vector.y()), value(vector.z())]
    }

    fn close_vector(actual: [f64; 3], expected: [f64; 3]) {
        let scale = expected
            .iter()
            .copied()
            .map(f64::abs)
            .fold(f64::MIN_POSITIVE, f64::max);
        for (actual, expected) in actual.into_iter().zip(expected) {
            assert!(
                (actual - expected).abs() <= TOLERANCE * scale,
                "actual={actual:.17e}, expected={expected:.17e}, absolute tolerance={:e}",
                TOLERANCE * scale,
            );
        }
    }

    fn close_samples(actual: RoundConductorFieldSample, expected: RoundConductorFieldSample) {
        assert_eq!(actual.inside_conductor(), expected.inside_conductor());
        close(
            actual.radial_distance().get(),
            expected.radial_distance().get(),
        );
        assert_eq!(actual.temperature(), expected.temperature());
        assert_eq!(actual.resistivity(), expected.resistivity());
        let compare_optional = |actual: Option<f64>, expected: Option<f64>| match (actual, expected)
        {
            (Some(actual), Some(expected)) => close(actual, expected),
            (None, None) => {}
            _ => panic!("oriented and radial samples disagree on field availability"),
        };
        compare_optional(
            actual.axial_current_density().map(AmpsPerSquareMeter::get),
            expected
                .axial_current_density()
                .map(AmpsPerSquareMeter::get),
        );
        compare_optional(
            actual.axial_electric_field().map(VoltsPerMeter::get),
            expected.axial_electric_field().map(VoltsPerMeter::get),
        );
        compare_optional(
            actual.electron_drift_velocity().map(MetersPerSecond::get),
            expected.electron_drift_velocity().map(MetersPerSecond::get),
        );
        compare_optional(
            actual.radial_poynting_flux().map(WattsPerSquareMeter::get),
            expected
                .radial_poynting_flux()
                .map(WattsPerSquareMeter::get),
        );
        close(
            actual.azimuthal_magnetic_flux_density().get(),
            expected.azimuthal_magnetic_flux_density().get(),
        );
        close(
            actual.joule_heating_per_length().get(),
            expected.joule_heating_per_length().get(),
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

        let axis = RoundConductorAxis::new(point(0.0, 0.0, 0.0), [0.0, 0.0, 1.0]).unwrap();
        let vector_sample = model
            .sample_along_axis_at_temperature_with_vectors(
                amps(current),
                axis,
                point(radius, 0.0, 0.0),
                kelvins(350.0),
            )
            .unwrap();
        close(vector_sample.cylindrical().resistivity().get(), 3.0e-8);
        assert_eq!(vector_sample.cylindrical().temperature(), kelvins(350.0));
        close(
            vector_sample.electric_field().unwrap().z().get(),
            vector_sample
                .cylindrical()
                .axial_electric_field()
                .unwrap()
                .get(),
        );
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
    fn oriented_samples_match_the_plus_z_sampler_after_rotation_and_translation() {
        let model = conductor(0.05);
        let current = amps(10.0);
        let radial_distance = 0.03;
        let expected = model.sample(current, meters(radial_distance)).unwrap();

        let z_axis = RoundConductorAxis::new(point(0.0, 0.0, 0.0), [0.0, 0.0, 7.0]).unwrap();
        let along_z = model
            .sample_along_axis(current, z_axis, point(radial_distance, 0.0, 4.0))
            .unwrap();
        close_samples(along_z, expected);
        assert_eq!(z_axis.unit_direction(), [0.0, 0.0, 1.0]);

        let origin = point(13.0, -5.0, 7.0);
        let x_axis = RoundConductorAxis::new(origin, [9.0, 0.0, 0.0]).unwrap();
        let along_x = model
            .sample_along_axis(current, x_axis, point(16.25, -5.0 + radial_distance, 7.0))
            .unwrap();
        close_samples(along_x, expected);

        // A proper rotation of +Z to (1,2,2)/3 with a perpendicular unit
        // vector (2,-1,0)/sqrt(5) preserves the local cylindrical sample.
        let root_five = 5.0_f64.sqrt();
        let direction = [1.0, 2.0, 2.0];
        let axis = RoundConductorAxis::new(origin, direction).unwrap();
        let unit = axis.unit_direction();
        let transverse = [2.0 / root_five, -1.0 / root_five, 0.0];
        let axial_distance = 1.25;
        let observation = point(
            origin.x().get() + axial_distance * unit[0] + radial_distance * transverse[0],
            origin.y().get() + axial_distance * unit[1] + radial_distance * transverse[1],
            origin.z().get() + axial_distance * unit[2] + radial_distance * transverse[2],
        );
        let rotated = model.sample_along_axis(current, axis, observation).unwrap();
        close_samples(rotated, expected);
    }

    #[test]
    fn oriented_samples_cover_center_surface_exterior_reversal_and_zero_current() {
        let model = conductor(0.05);
        let origin = point(1.0, -2.0, 3.0);
        let current = amps(10.0);

        let x_axis = RoundConductorAxis::new(origin, [1.0, 0.0, 0.0]).unwrap();
        let center = model
            .sample_along_axis(current, x_axis, point(4.0, -2.0, 3.0))
            .unwrap();
        close(center.radial_distance().get(), 0.0);
        assert!(center.inside_conductor());
        assert_eq!(center.azimuthal_magnetic_flux_density().get(), 0.0);
        assert_eq!(center.radial_poynting_flux().unwrap().get(), 0.0);

        let y_axis = RoundConductorAxis::new(point(0.0, -2.0, 3.0), [0.0, -1.0, 0.0]).unwrap();
        let surface_point = point(0.05, -4.0, 3.0);
        let surface = model
            .sample_along_axis(current, y_axis, surface_point)
            .unwrap();
        assert_eq!(surface.radial_distance(), meters(0.05));
        assert!(surface.inside_conductor());
        assert!(surface.radial_poynting_flux().unwrap().get() < 0.0);

        let z_axis = RoundConductorAxis::new(origin, [0.0, 0.0, 2.0]).unwrap();
        let outside = model
            .sample_along_axis(current, z_axis, point(1.06, -2.0, 9.0))
            .unwrap();
        close(outside.radial_distance().get(), 0.06);
        assert!(!outside.inside_conductor());
        assert_eq!(outside.axial_current_density(), None);
        assert_eq!(outside.axial_electric_field(), None);
        assert_eq!(outside.electron_drift_velocity(), None);
        assert_eq!(outside.radial_poynting_flux(), None);
        assert!(outside.azimuthal_magnetic_flux_density().get() > 0.0);

        let negative = model
            .sample_along_axis(amps(-10.0), y_axis, surface_point)
            .unwrap();
        close(
            negative.axial_current_density().unwrap().get(),
            -surface.axial_current_density().unwrap().get(),
        );
        close(
            negative.axial_electric_field().unwrap().get(),
            -surface.axial_electric_field().unwrap().get(),
        );
        close(
            negative.electron_drift_velocity().unwrap().get(),
            -surface.electron_drift_velocity().unwrap().get(),
        );
        close(
            negative.azimuthal_magnetic_flux_density().get(),
            -surface.azimuthal_magnetic_flux_density().get(),
        );
        close(
            negative.radial_poynting_flux().unwrap().get(),
            surface.radial_poynting_flux().unwrap().get(),
        );

        let zero = model
            .sample_along_axis(amps(0.0), y_axis, surface_point)
            .unwrap();
        assert_eq!(zero.axial_current_density().unwrap().get(), 0.0);
        assert_eq!(zero.axial_electric_field().unwrap().get(), 0.0);
        assert_eq!(zero.electron_drift_velocity().unwrap().get(), 0.0);
        assert_eq!(zero.azimuthal_magnetic_flux_density().get(), 0.0);
        assert_eq!(zero.radial_poynting_flux().unwrap().get(), 0.0);
        assert_eq!(zero.joule_heating_per_length().get(), 0.0);
    }

    #[test]
    fn world_vectors_match_plus_z_signs_and_rotated_translated_covariance() {
        let model = conductor(0.05);
        let current = amps(10.0);
        let radial_distance = 0.03;
        let z_axis = RoundConductorAxis::new(point(0.0, 0.0, 0.0), [0.0, 0.0, 2.0]).unwrap();
        let along_z = model
            .sample_along_axis_with_vectors(current, z_axis, point(radial_distance, 0.0, 4.0))
            .unwrap();
        let expected = model.sample(current, meters(radial_distance)).unwrap();
        close_samples(along_z.cylindrical(), expected);
        close_vector(
            vector_components(along_z.current_density().unwrap(), AmpsPerSquareMeter::get),
            [0.0, 0.0, expected.axial_current_density().unwrap().get()],
        );
        close_vector(
            vector_components(along_z.electric_field().unwrap(), VoltsPerMeter::get),
            [0.0, 0.0, expected.axial_electric_field().unwrap().get()],
        );
        close_vector(
            vector_components(
                along_z.electron_drift_velocity().unwrap(),
                MetersPerSecond::get,
            ),
            [0.0, 0.0, expected.electron_drift_velocity().unwrap().get()],
        );
        close_vector(
            vector_components(along_z.magnetic_flux_density(), Teslas::get),
            [0.0, expected.azimuthal_magnetic_flux_density().get(), 0.0],
        );
        close_vector(
            vector_components(along_z.poynting_flux().unwrap(), WattsPerSquareMeter::get),
            [expected.radial_poynting_flux().unwrap().get(), 0.0, 0.0],
        );

        // Rotate +Z onto +X, translate the axis, and place the observer at
        // +Z radius. Right-handed cylindrical orientation gives eθ = −Y.
        let origin = point(4.0, -3.0, 7.0);
        let x_axis = RoundConductorAxis::new(origin, [5.0, 0.0, 0.0]).unwrap();
        let along_x = model
            .sample_along_axis_with_vectors(
                current,
                x_axis,
                point(
                    origin.x().get() + 1.5,
                    origin.y().get(),
                    origin.z().get() + radial_distance,
                ),
            )
            .unwrap();
        close_samples(along_x.cylindrical(), expected);
        close_vector(
            vector_components(along_x.current_density().unwrap(), AmpsPerSquareMeter::get),
            [expected.axial_current_density().unwrap().get(), 0.0, 0.0],
        );
        close_vector(
            vector_components(along_x.magnetic_flux_density(), Teslas::get),
            [0.0, -expected.azimuthal_magnetic_flux_density().get(), 0.0],
        );
        close_vector(
            vector_components(along_x.poynting_flux().unwrap(), WattsPerSquareMeter::get),
            [0.0, 0.0, expected.radial_poynting_flux().unwrap().get()],
        );

        // General proper rotation: u=(1,2,2)/3, er=(2,-1,0)/sqrt(5), and
        // eθ=u×er=(2,4,-5)/(3sqrt(5)).
        let root_five = 5.0_f64.sqrt();
        let general_axis = RoundConductorAxis::new(origin, [1.0, 2.0, 2.0]).unwrap();
        let general_u = general_axis.unit_direction();
        let general_er = [2.0 / root_five, -1.0 / root_five, 0.0];
        let axial_distance = 1.25;
        let general_observation = point(
            origin.x().get() + axial_distance * general_u[0] + radial_distance * general_er[0],
            origin.y().get() + axial_distance * general_u[1] + radial_distance * general_er[1],
            origin.z().get() + axial_distance * general_u[2] + radial_distance * general_er[2],
        );
        let general = model
            .sample_along_axis_with_vectors(current, general_axis, general_observation)
            .unwrap();
        close_samples(general.cylindrical(), expected);
        close_vector(
            vector_components(general.current_density().unwrap(), AmpsPerSquareMeter::get),
            general_u.map(|component| component * expected.axial_current_density().unwrap().get()),
        );
        let general_etheta = [
            2.0 / (3.0 * root_five),
            4.0 / (3.0 * root_five),
            -5.0 / (3.0 * root_five),
        ];
        close_vector(
            vector_components(general.magnetic_flux_density(), Teslas::get),
            general_etheta
                .map(|component| component * expected.azimuthal_magnetic_flux_density().get()),
        );
        close_vector(
            vector_components(general.poynting_flux().unwrap(), WattsPerSquareMeter::get),
            general_er.map(|component| component * expected.radial_poynting_flux().unwrap().get()),
        );
    }

    #[test]
    fn world_vectors_preserve_center_surface_exterior_and_current_reversal_semantics() {
        let model = conductor(0.05);
        let origin = point(1.0, -2.0, 3.0);
        let axis = RoundConductorAxis::new(origin, [1.0, 2.0, 2.0]).unwrap();
        let center = model
            .sample_along_axis_with_vectors(amps(10.0), axis, origin)
            .unwrap();
        assert_eq!(center.cylindrical().radial_distance().get(), 0.0);
        close_vector(
            vector_components(center.current_density().unwrap(), AmpsPerSquareMeter::get),
            axis.unit_direction().map(|component| {
                center.cylindrical().axial_current_density().unwrap().get() * component
            }),
        );
        assert_eq!(
            vector_components(center.magnetic_flux_density(), Teslas::get),
            [0.0; 3]
        );
        assert_eq!(
            vector_components(center.poynting_flux().unwrap(), WattsPerSquareMeter::get),
            [0.0; 3]
        );

        let z_axis = RoundConductorAxis::new(point(0.0, 0.0, 0.0), [0.0, 0.0, 1.0]).unwrap();
        let surface_point = point(0.05, 0.0, 0.0);
        let positive = model
            .sample_along_axis_with_vectors(amps(10.0), z_axis, surface_point)
            .unwrap();
        let negative = model
            .sample_along_axis_with_vectors(amps(-10.0), z_axis, surface_point)
            .unwrap();
        assert!(positive.cylindrical().inside_conductor());
        close_vector(
            vector_components(positive.magnetic_flux_density(), Teslas::get),
            [
                0.0,
                positive
                    .cylindrical()
                    .azimuthal_magnetic_flux_density()
                    .get(),
                0.0,
            ],
        );
        close(
            positive.poynting_flux().unwrap().x().get(),
            -positive.electric_field().unwrap().z().get()
                * positive.magnetic_flux_density().y().get()
                / VACUUM_PERMEABILITY_HENRY_PER_METER,
        );
        let positive_j =
            vector_components(positive.current_density().unwrap(), AmpsPerSquareMeter::get);
        let negative_j =
            vector_components(negative.current_density().unwrap(), AmpsPerSquareMeter::get);
        close_vector(negative_j, positive_j.map(|value| -value));
        let positive_b = vector_components(positive.magnetic_flux_density(), Teslas::get);
        let negative_b = vector_components(negative.magnetic_flux_density(), Teslas::get);
        close_vector(negative_b, positive_b.map(|value| -value));
        close_vector(
            vector_components(negative.poynting_flux().unwrap(), WattsPerSquareMeter::get),
            vector_components(positive.poynting_flux().unwrap(), WattsPerSquareMeter::get),
        );

        let outside = model
            .sample_along_axis_with_vectors(amps(10.0), z_axis, point(0.1, 0.0, 0.0))
            .unwrap();
        assert!(!outside.cylindrical().inside_conductor());
        assert_eq!(outside.current_density(), None);
        assert_eq!(outside.electric_field(), None);
        assert_eq!(outside.electron_drift_velocity(), None);
        assert_eq!(outside.poynting_flux(), None);
        assert_ne!(
            vector_components(outside.magnetic_flux_density(), Teslas::get),
            [0.0; 3]
        );
    }

    #[test]
    #[allow(clippy::excessive_precision)] // Retain the reviewed near-axis cancellation fixture.
    fn world_vectors_reuse_compensated_near_axis_frame_and_reject_erased_components() {
        let model = conductor(1.0);
        let origin = point(0.0, 0.0, 0.0);
        let direction_y = 6.304_201_497_213_395_29e-1;
        let observation_y = 6.304_201_497_213_394_18e-1;
        let axis = RoundConductorAxis::new(origin, [1.0, direction_y, 0.0]).unwrap();
        let world = model
            .sample_along_axis_with_vectors(amps(10.0), axis, point(1.0, observation_y, 0.0))
            .unwrap();
        let expected_distance = (direction_y - observation_y).abs() / 1.0_f64.hypot(direction_y);
        close(
            world.cylindrical().radial_distance().get(),
            expected_distance,
        );
        assert!(world.cylindrical().radial_distance().get() > 0.0);
        assert!(world.magnetic_flux_density().z().get() < 0.0);
        assert!(world.poynting_flux().unwrap().x().get() < 0.0);

        let min_subnormal = f64::from_bits(1);
        let axis = RoundConductorAxis::new(origin, [1.0, min_subnormal, 0.0]).unwrap();
        let model = conductor(1.0);
        let current = model.cross_sectional_area().get() * 0.25;
        assert_eq!(
            model.sample_along_axis_with_vectors(amps(current), axis, point(0.0, 0.1, 0.0),),
            Err(RoundConductorError::DerivedValueOutOfRange(
                "world current density component"
            ))
        );
    }

    #[test]
    #[allow(clippy::excessive_precision)] // Keep the source review's exact decimal fixture.
    fn oriented_distance_resolves_near_axis_separation_without_moving_exact_axis_points() {
        let model = conductor(1.0);
        let current = amps(0.0);
        let origin = point(0.0, 0.0, 0.0);
        let direction_y = 6.304_201_497_213_395_29e-1;
        let observation_y = 6.304_201_497_213_394_18e-1;
        let axis = RoundConductorAxis::new(origin, [1.0, direction_y, 0.0]).unwrap();
        let near_axis = model
            .sample_along_axis(current, axis, point(1.0, observation_y, 0.0))
            .unwrap();
        let expected_distance = (direction_y - observation_y).abs() / 1.0_f64.hypot(direction_y);
        close(near_axis.radial_distance().get(), expected_distance);
        assert!(near_axis.radial_distance().get() > 0.0);

        // The old cross-product path used these rounded unit components; its
        // two products round equal without compensation even though their
        // determinant is nonzero.
        let unit = axis.unit_direction();
        let (compensated_unit_determinant, ambiguous) =
            difference_of_products(1.0, unit[1], observation_y, unit[0]);
        assert!(!ambiguous);
        close(compensated_unit_determinant, 4.784_838_466_053_690_53e-17);

        // These represented coordinates are exactly collinear with an
        // arbitrary non-axis-aligned direction, so compensated determinants
        // must retain an exact zero rather than manufacturing a tiny radius.
        let translated_origin = point(3.0, -4.0, 5.0);
        let arbitrary_axis = RoundConductorAxis::new(translated_origin, [1.0, 2.0, 2.0]).unwrap();
        let exact_axis_point = point(3.5, -3.0, 6.0);
        let on_axis = model
            .sample_along_axis(current, arbitrary_axis, exact_axis_point)
            .unwrap();
        assert_eq!(on_axis.radial_distance().get(), 0.0);

        // Both direction and offset have non-power-of-two magnitudes; exact
        // binary scaling keeps their shared 3:1 ratio instead of introducing
        // component rounding through division by each vector's maximum.
        let non_power_scaled_axis = RoundConductorAxis::new(origin, [3.0, 4.0, 0.0]).unwrap();
        let exact_scaled_axis_point = model
            .sample_along_axis(current, non_power_scaled_axis, point(9.0, 12.0, 0.0))
            .unwrap();
        assert_eq!(exact_scaled_axis_point.radial_distance().get(), 0.0);
    }

    #[test]
    fn oriented_surface_fields_satisfy_electron_and_energy_identities() {
        let radius = 0.05;
        let current = 10.0;
        let model = conductor(radius);
        let axis = RoundConductorAxis::new(point(4.0, -3.0, 7.0), [1.0, 0.0, 0.0]).unwrap();
        let sample = model
            .sample_along_axis(amps(current), axis, point(4.0, -3.0, 7.0 + radius))
            .unwrap();
        let current_density = sample.axial_current_density().unwrap().get();
        let electron_drift = sample.electron_drift_velocity().unwrap().get();
        let radial_flux = sample.radial_poynting_flux().unwrap().get();
        let joule_per_length = sample.joule_heating_per_length().get();
        let resistivity = sample.resistivity().get();
        let area = core::f64::consts::PI * radius * radius;

        close(current_density, current / area);
        close(
            electron_drift,
            -current_density / (8.5e28 * ELEMENTARY_CHARGE_COULOMBS),
        );
        close(
            -TAU * radius * radial_flux,
            resistivity * current * current / area,
        );
        close(joule_per_length, resistivity * current * current / area);

        let temperature_model =
            SolidRoundConductor::new(meters(radius), temperature_dependent_properties()).unwrap();
        let temperature_sample = temperature_model
            .sample_along_axis_at_temperature(
                amps(current),
                axis,
                point(4.0, -3.0, 7.0 + radius),
                kelvins(350.0),
            )
            .unwrap();
        let radial_reference = temperature_model
            .sample_at_temperature(amps(current), meters(radius), kelvins(350.0))
            .unwrap();
        close_samples(temperature_sample, radial_reference);
    }

    #[test]
    fn axis_normalization_and_point_to_axis_range_errors_are_explicit() {
        let origin = point(0.0, 0.0, 0.0);
        let unit = RoundConductorAxis::new(origin, [f64::MAX, -f64::MAX, f64::MAX]).unwrap();
        close(unit.unit_direction()[0], 1.0 / 3.0_f64.sqrt());
        close(unit.unit_direction()[1], -1.0 / 3.0_f64.sqrt());
        close(unit.unit_direction()[2], 1.0 / 3.0_f64.sqrt());
        assert_eq!(unit.origin(), origin);

        for direction in [
            [0.0, 0.0, 0.0],
            [f64::NAN, 1.0, 0.0],
            [f64::INFINITY, 0.0, 1.0],
        ] {
            assert!(matches!(
                RoundConductorAxis::new(origin, direction),
                Err(RoundConductorError::InvalidAxisDirection(_))
            ));
        }
        assert_eq!(
            RoundConductorAxis::new(origin, [f64::MAX, f64::from_bits(1), 0.0]),
            Err(RoundConductorError::AxisDirectionNormalizationOutOfRange)
        );

        let model = conductor(1.0);
        let overflow_axis =
            RoundConductorAxis::new(point(-f64::MAX, 0.0, 0.0), [0.0, 0.0, 1.0]).unwrap();
        assert_eq!(
            model.sample_along_axis(amps(0.0), overflow_axis, point(f64::MAX, 0.0, 0.0)),
            Err(RoundConductorError::DerivedValueOutOfRange(
                "point-to-axis offset"
            ))
        );

        let radial_overflow_axis = RoundConductorAxis::new(origin, [0.0, 0.0, 1.0]).unwrap();
        assert_eq!(
            model.sample_along_axis(
                amps(0.0),
                radial_overflow_axis,
                point(f64::MAX, f64::MAX, 0.0),
            ),
            Err(RoundConductorError::DerivedValueOutOfRange(
                "point-to-axis radial distance"
            ))
        );

        let x_axis = RoundConductorAxis::new(origin, [1.0, 0.0, 0.0]).unwrap();
        let minimum_subnormal = f64::from_bits(1);
        let lost_coordinate = model
            .sample_along_axis(amps(0.0), x_axis, point(f64::MAX, minimum_subnormal, 0.0))
            .unwrap();
        assert_eq!(lost_coordinate.radial_distance().get().to_bits(), 1);

        let subnormal_tilt_axis =
            RoundConductorAxis::new(origin, [1.0, minimum_subnormal, 0.0]).unwrap();
        let exact_subnormal_axis_point = model
            .sample_along_axis(
                amps(0.0),
                subnormal_tilt_axis,
                point(1.0, minimum_subnormal, 0.0),
            )
            .unwrap();
        assert_eq!(exact_subnormal_axis_point.radial_distance().get(), 0.0);
        assert_eq!(
            model.sample_along_axis(
                amps(0.0),
                subnormal_tilt_axis,
                point(1.5, 2.0 * minimum_subnormal, 0.0),
            ),
            Err(RoundConductorError::DerivedValueOutOfRange(
                "point-to-axis radial distance"
            ))
        );
        assert_eq!(
            model.sample_along_axis(
                amps(0.0),
                subnormal_tilt_axis,
                point(0.75, minimum_subnormal, 0.0),
            ),
            Err(RoundConductorError::DerivedValueOutOfRange(
                "point-to-axis radial distance"
            ))
        );

        let lost_component_with_resolved_radius = model
            .sample_along_axis(amps(0.0), x_axis, point(f64::MAX, 1.0e-16, 1.0e-15))
            .unwrap();
        close(
            lost_component_with_resolved_radius.radial_distance().get(),
            1.0e-16_f64.hypot(1.0e-15),
        );

        let tiny_transverse_axis =
            RoundConductorAxis::new(origin, [1.0, 1.0e-200, 1.0e-200]).unwrap();
        assert_eq!(
            model.sample_along_axis(
                amps(0.0),
                tiny_transverse_axis,
                point(1.0, 1.0e-200, 1.0e-200),
            ),
            Err(RoundConductorError::DerivedValueOutOfRange(
                "point-to-axis radial distance"
            ))
        );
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
