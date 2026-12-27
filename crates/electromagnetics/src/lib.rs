//! Headless filament fields, induction and air-core loop coupling.
//!
//! These functions return magnetic flux density **B** in teslas. They are
//! analytical or discretized filament models. The mutual inductance module
//! uses Neumann quadrature for coaxial loops. See [`docs/analytical-magnetics.md`](../../../docs/analytical-magnetics.md)
//! for assumptions, references, numerical tolerances, and limits.

mod discharge;
mod export;
pub mod grid;
mod induction;
mod materials;
pub mod mutual;
mod solid_round_conductor;
mod trajectory;
pub mod transformer;

pub use discharge::{
    discharge_field_frames, infer_discharge_route_current_directions,
    sample_discharge_magnetic_field_frames, DischargeRouteAttachment, DischargeRouteDirections,
    DischargeRouteRole, DischargeTerminal, RouteVertexEndpoint, StoredRouteCurrentDirection,
};
pub use export::{write_magnetic_field_frames_csv, write_magnetic_field_stream_csv};
pub use induction::{
    ideal_long_air_core_solenoid_energy_sample, ideal_long_air_core_solenoid_induction_sample,
    SolenoidCurrentInterval, SolenoidEnergySample, SolenoidInductionSample,
};
pub use materials::ElectromagneticMaterialProfile;
pub use solid_round_conductor::{
    ResistivityTemperaturePoint, RoundConductorAxis, RoundConductorError,
    RoundConductorFieldSample, RoundConductorProperties, RoundConductorVectorFieldSample,
    SolidRoundConductor, TemperatureResistivityTable, WorldVector3,
};
pub use trajectory::{
    sample_ideal_long_air_core_solenoid_trajectory, SolenoidCurrentPoint, SolenoidTrajectoryError,
    SolenoidTrajectoryFrame,
};

use core::f64::consts::TAU;
use core::fmt;

use electrocad_geometry::{Point3, Polyline3};
use electrocad_units::{Amps, Meters, Seconds, Teslas};

/// 2022 CODATA recommended vacuum permeability in H/m (equivalently N/A²).
///
/// NIST reports `1.256 637 061 27(20) × 10⁻⁶` with relative standard
/// uncertainty `1.6 × 10⁻¹⁰`. This is a measured/recommended value, not the
/// formerly exact `4π × 10⁻⁷` value. See the NIST source in the module docs.
pub const VACUUM_PERMEABILITY_HENRY_PER_METER: f64 = 1.256_637_061_27e-6;

/// Magnetic flux density vector in SI teslas, expressed in a right-handed XYZ
/// frame. Positive current signs follow the model-specific axis documented on
/// each field function.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MagneticField {
    pub x: Teslas,
    pub y: Teslas,
    pub z: Teslas,
}

impl MagneticField {
    /// Returns the components in XYZ order, each in teslas.
    pub const fn components(self) -> [Teslas; 3] {
        [self.x, self.y, self.z]
    }
}

/// One ordered observation from [`sample_polyline_current_field`],
/// [`sample_polyline_contributions_field`], or
/// [`sample_quasistatic_magnetic_field_frames`].
///
/// `field` is an individual result so a singular or unrepresentable sample is
/// reported at its original point without dropping valid samples before or
/// after it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MagneticFieldSample {
    /// The SI observation point supplied by the caller.
    pub observation: Point3,
    /// The field at `observation`, or the specific model error for that point.
    pub field: Result<MagneticField, FieldError>,
}

/// One explicitly timed, quasistatic magnetic-field snapshot.
///
/// `samples` retains the caller's observation order and keeps point-local
/// field errors. The snapshot evaluates the supplied currents as steady at
/// `time`; it is not a transient Maxwell solution.
#[derive(Clone, Debug, PartialEq)]
pub struct MagneticFieldFrame {
    /// Caller-supplied simulation time in seconds.
    pub time: Seconds,
    /// Field results in the caller's observation order.
    pub samples: Vec<MagneticFieldSample>,
}

/// Invalid time sequence or current-trajectory dimensions for quasistatic
/// field sampling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldFramesError {
    /// A current trajectory does not contain one sample for every time.
    CurrentSampleCountMismatch {
        source_index: usize,
        expected: usize,
        actual: usize,
    },
    /// Simulation times must not precede zero.
    NegativeTime { time_index: usize, time: Seconds },
    /// Simulation times must be strictly increasing.
    NonIncreasingTime {
        time_index: usize,
        previous: Seconds,
        current: Seconds,
    },
}

impl fmt::Display for FieldFramesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CurrentSampleCountMismatch {
                source_index,
                expected,
                actual,
            } => write!(
                f,
                "source {source_index} has {actual} current samples; expected {expected}"
            ),
            Self::NegativeTime { time_index, time } => write!(
                f,
                "field frame time at index {time_index} is negative: {} s",
                time.get()
            ),
            Self::NonIncreasingTime {
                time_index,
                previous,
                current,
            } => write!(
                f,
                "field frame time at index {time_index} ({}) must be greater than the previous time ({})",
                current.get(),
                previous.get()
            ),
        }
    }
}

impl std::error::Error for FieldFramesError {}

/// Invalid source geometry or a model result outside the representable f64
/// range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldError {
    /// The observation point lies on the singular axis of a nonzero-current
    /// ideal line wire.
    ObservationOnWireAxis,
    /// The observation point lies on an ideal finite straight segment.
    ObservationOnWireSegment,
    /// A finite straight segment must have nonzero length.
    InvalidSegmentLength,
    /// A loop radius must be strictly positive.
    InvalidLoopRadius,
    /// A solenoid length must be strictly positive.
    InvalidSolenoidLength,
    /// An ideal solenoid radius must be strictly positive.
    InvalidSolenoidRadius,
    /// A field observation radius must be nonnegative.
    InvalidObservationRadius,
    /// The first time of an induction interval must be nonnegative.
    NegativeInductionStartTime,
    /// The induction interval must have a representable, strictly positive duration.
    NonIncreasingSolenoidCurrentInterval,
    /// The requested ideal coil must contain at least one turn.
    ZeroTurns,
    /// The norm of finite coordinates cannot be represented as an f64.
    GeometryOutOfRange(&'static str),
    /// A nonzero model result is outside the normal/subnormal f64 range.
    /// Returning an error avoids silently substituting zero/infinity.
    FieldOutOfRange(&'static str),
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ObservationOnWireAxis => {
                f.write_str("the nonzero-current infinite-wire field is singular on its axis")
            }
            Self::ObservationOnWireSegment => {
                f.write_str("the nonzero-current finite-segment field is singular on the segment")
            }
            Self::InvalidSegmentLength => {
                f.write_str("finite straight segment length must be positive")
            }
            Self::InvalidLoopRadius => f.write_str("loop radius must be positive"),
            Self::InvalidSolenoidLength => f.write_str("solenoid length must be positive"),
            Self::InvalidSolenoidRadius => f.write_str("solenoid radius must be positive"),
            Self::InvalidObservationRadius => {
                f.write_str("field observation radius must be nonnegative")
            }
            Self::NegativeInductionStartTime => {
                f.write_str("solenoid current interval start time must be nonnegative")
            }
            Self::NonIncreasingSolenoidCurrentInterval => f.write_str(
                "solenoid current interval end time must be greater than its start time",
            ),
            Self::ZeroTurns => f.write_str("coil turn count must be positive"),
            Self::GeometryOutOfRange(model) => {
                write!(f, "derived geometry for {model} is outside f64 range")
            }
            Self::FieldOutOfRange(model) => {
                write!(f, "model result for {model} is outside f64 range")
            }
        }
    }
}

impl std::error::Error for FieldError {}

/// Magnetic flux density from an ideal, zero-radius straight current segment.
///
/// `start`, `end`, and `observation` are XYZ coordinates in metres. Positive
/// conventional current flows from `start` to `end`; negative current reverses
/// the field. The segment is an open filamentary contribution, so a complete
/// current path must be represented by a collection of compatible segments
/// whose fields are summed. This is not a closed-circuit, finite-conductor, or
/// material solver. It assumes vacuum (`μᵣ = 1`) and steady current, with no
/// retardation or interaction between conductors.
///
/// The returned field follows the Biot–Savart closed form. Let `u` be the unit
/// vector from `start` to `end`, and write the observation offset from `start`
/// as `rho + s*u`, where `rho` is perpendicular to `u`. With `L` the segment
/// length, `z1 = -s`, and `z2 = L-s`,
///
/// ```text
/// B = μ₀ I/(4π) (u × rho)/|rho|²
///     * (z2/sqrt(|rho|² + z2²) - z1/sqrt(|rho|² + z1²)).
/// ```
///
/// Points on the closed segment, including endpoints, are singular for a
/// nonzero current and return [`FieldError::ObservationOnWireSegment`]. Points
/// on the collinear extension outside the segment have zero contribution.
/// Zero current returns zero after validating that the source segment has
/// positive, representable length.
pub fn finite_straight_segment_field(
    start: [Meters; 3],
    end: [Meters; 3],
    observation: [Meters; 3],
    current: Amps,
) -> Result<MagneticField, FieldError> {
    let start = meters_xyz(start);
    let end = meters_xyz(end);
    let delta = checked_difference(end, start, "finite straight segment")?;
    let length = norm3(delta);
    if !length.is_finite() {
        return Err(FieldError::GeometryOutOfRange("finite straight segment"));
    }
    if length == 0.0 {
        return Err(FieldError::InvalidSegmentLength);
    }

    let current = current.get();
    if current == 0.0 {
        return Ok(MagneticField::default());
    }

    let segment_scale = delta[0].abs().max(delta[1].abs()).max(delta[2].abs());
    let normalized_segment = [
        delta[0] / segment_scale,
        delta[1] / segment_scale,
        delta[2] / segment_scale,
    ];
    let normalized_segment_length = norm3(normalized_segment);
    let direction = [
        normalized_segment[0] / normalized_segment_length,
        normalized_segment[1] / normalized_segment_length,
        normalized_segment[2] / normalized_segment_length,
    ];
    let offset = checked_difference(meters_xyz(observation), start, "finite straight segment")?;
    let projection = scaled_dot3(offset, direction);
    if !projection.is_finite() {
        return Err(FieldError::GeometryOutOfRange("finite straight segment"));
    }

    // Use the cross product to find the perpendicular distance and azimuthal
    // field direction. Subtracting `projection * direction` from a distant
    // collinear offset can manufacture a tiny nonzero residual through
    // rounding, so it is preferable to test collinearity directly.
    let offset_scale = offset[0].abs().max(offset[1].abs()).max(offset[2].abs());
    let normalized_offset = if offset_scale == 0.0 {
        [0.0; 3]
    } else {
        [
            offset[0] / offset_scale,
            offset[1] / offset_scale,
            offset[2] / offset_scale,
        ]
    };
    let transverse = cross3(normalized_segment, normalized_offset);
    let transverse_norm = norm3(transverse);
    if !transverse_norm.is_finite() {
        return Err(FieldError::GeometryOutOfRange("finite straight segment"));
    }
    let lost_offset_coordinate =
        (0..3).any(|index| offset[index] != 0.0 && normalized_offset[index] == 0.0);
    if transverse_norm == 0.0 {
        if lost_offset_coordinate {
            // Scaling a large axial coordinate can underflow a much smaller,
            // but still representable, transverse coordinate. Recover in SI
            // coordinates before classifying the point as collinear.
            let raw_transverse = cross3(direction, offset);
            let raw_transverse_norm = norm3(raw_transverse);
            if !raw_transverse_norm.is_finite() {
                return Err(FieldError::GeometryOutOfRange("finite straight segment"));
            }
            if raw_transverse_norm > 0.0 {
                let radius = raw_transverse_norm;
                let unit_field = raw_transverse.map(|component| component / radius);
                return finite_segment_field_from_radius(
                    unit_field, radius, length, projection, current,
                );
            }
            // A coordinate was lost in the scaled predicate, and the raw
            // cross product cannot resolve it either. Do not turn that
            // ambiguous geometry into a fabricated axis zero.
            return Err(FieldError::GeometryOutOfRange("finite straight segment"));
        }
        if (0.0..=length).contains(&projection) {
            return Err(FieldError::ObservationOnWireSegment);
        }
        return Ok(MagneticField::default());
    }
    let radius = offset_scale * (transverse_norm / normalized_segment_length);
    if !radius.is_finite() {
        return Err(FieldError::GeometryOutOfRange("finite straight segment"));
    }
    if radius == 0.0 {
        let raw_transverse = cross3(direction, offset);
        let raw_transverse_norm = norm3(raw_transverse);
        if raw_transverse_norm.is_finite() && raw_transverse_norm > 0.0 {
            let unit_field = raw_transverse.map(|component| component / raw_transverse_norm);
            return finite_segment_field_from_radius(
                unit_field,
                raw_transverse_norm,
                length,
                projection,
                current,
            );
        }
        return Err(FieldError::GeometryOutOfRange("finite straight segment"));
    }

    let unit_field = [
        transverse[0] / transverse_norm,
        transverse[1] / transverse_norm,
        transverse[2] / transverse_norm,
    ];
    finite_segment_field_from_radius(unit_field, radius, length, projection, current)
}

/// Magnetic flux density contribution from a piecewise-straight current path.
///
/// Positive conventional current flows in the order of `path.points()`, from
/// its first point to its last point. The result is the deterministic sum of
/// the Biot–Savart contributions from each consecutive segment. `path` may be
/// open: this function does not assert that it is a closed circuit or add a
/// return path. Callers representing a complete current loop must include and
/// sum every path segment carrying that current.
///
/// The path is an ideal zero-radius filament in vacuum, with prescribed steady
/// current. Material properties, conductor cross-section, skin/proximity
/// effects, retardation, and current distribution are not modeled. A sample on
/// any nonzero-current segment is singular and returns
/// [`FieldError::ObservationOnWireSegment`]. Unrepresentable segment fields or
/// a non-finite accumulated field return [`FieldError::FieldOutOfRange`].
pub fn polyline_current_field(
    path: &Polyline3,
    observation: Point3,
    current: Amps,
) -> Result<MagneticField, FieldError> {
    let observation = [observation.x(), observation.y(), observation.z()];
    let mut sums = [0.0; 3];
    let mut corrections = [0.0; 3];

    for pair in path.points().windows(2) {
        let segment = finite_straight_segment_field(
            [pair[0].x(), pair[0].y(), pair[0].z()],
            [pair[1].x(), pair[1].y(), pair[1].z()],
            observation,
            current,
        )?;
        for (index, value) in segment
            .components()
            .map(Teslas::get)
            .into_iter()
            .enumerate()
        {
            neumaier_add(
                &mut sums[index],
                &mut corrections[index],
                value,
                "polyline current path",
            )?;
        }
    }

    let components = [
        sums[0] + corrections[0],
        sums[1] + corrections[1],
        sums[2] + corrections[2],
    ];
    if components.iter().any(|component| !component.is_finite()) {
        return Err(FieldError::FieldOutOfRange("polyline current path"));
    }
    Ok(MagneticField {
        x: checked_teslas(components[0], "polyline current path")?,
        y: checked_teslas(components[1], "polyline current path")?,
        z: checked_teslas(components[2], "polyline current path")?,
    })
}

/// Evaluates a piecewise-straight current path at each observation point.
///
/// Current direction follows the order of `path.points()`, as in
/// [`polyline_current_field`]. The result contains exactly one sample per
/// input point in the same order. Each sample keeps its own `Result`: a
/// singular or unrepresentable field is reported at that point, and does not
/// remove, replace, or prevent evaluation of other samples. An empty
/// `observations` slice returns an empty vector.
///
/// This is a direct deterministic `f64` evaluation with work proportional to
/// observation count times segment count. It does not add spatial
/// acceleration, parallel reductions, or time dependence. The path may be
/// open; this function does not infer terminal direction, close the path, or
/// add a return conductor. It retains the ideal zero-radius filament,
/// vacuum/permeability, and prescribed steady-current limits of
/// [`polyline_current_field`].
pub fn sample_polyline_current_field(
    path: &Polyline3,
    observations: &[Point3],
    current: Amps,
) -> Vec<MagneticFieldSample> {
    observations
        .iter()
        .copied()
        .map(|observation| MagneticFieldSample {
            observation,
            field: polyline_current_field(path, observation, current),
        })
        .collect()
}

/// Samples the superposed field from ordered, explicitly oriented polyline
/// current contributions.
///
/// Each `(path, current)` pair is an independent contribution. Positive
/// conventional current follows that path's vertex order; negative current
/// reverses its contribution. Paths are evaluated and accumulated in the
/// caller's source order using deterministic serial `f64` arithmetic and
/// compensated component sums. If a source is singular or outside the
/// representable range at an observation, that sample keeps the first error
/// encountered in source order. Other observation points are still evaluated.
/// Each contribution and ordered partial sum is checked: an unrepresentable
/// intermediate sum returns an error even if a later, opposite source could
/// mathematically cancel it.
/// With no source contributions, every supplied observation receives a zero
/// field; with no observations, the result is empty.
///
/// Work is O(number of observations × total source segments). The paths may be
/// open: this function does not infer terminals or current directions, join
/// or close paths, or add return conductors. It retains the ideal zero-radius
/// filament, vacuum/permeability, and prescribed steady-current assumptions of
/// [`polyline_current_field`]. Project-route integration therefore requires an
/// explicit electrical direction/current contract.
pub fn sample_polyline_contributions_field(
    contributions: &[(&Polyline3, Amps)],
    observations: &[Point3],
) -> Vec<MagneticFieldSample> {
    observations
        .iter()
        .copied()
        .map(|observation| MagneticFieldSample {
            observation,
            field: polyline_contributions_current_field(contributions, observation),
        })
        .collect()
}

/// Samples explicitly supplied current trajectories as quasistatic magnetic
/// field frames.
///
/// Each source is an explicitly oriented polyline paired with one current
/// sample per supplied time. For each frame, the current is treated as steady
/// and the existing filamentary field model is evaluated at every observation.
/// Times must be nonnegative and strictly increasing. All time and trajectory
/// dimensions are validated before any field evaluation; physical field errors
/// remain local to their observation within a frame.
///
/// This function does not interpolate currents between times, integrate
/// Faraday induction, model retardation or radiation, or infer current signs
/// from project roles. Changing snapshots are not a transient electromagnetic
/// solution. With no times, the result is empty; with no sources, each
/// observation in each frame receives a zero field.
pub fn sample_quasistatic_magnetic_field_frames(
    contributions: &[(&Polyline3, &[Amps])],
    times: &[Seconds],
    observations: &[Point3],
) -> Result<Vec<MagneticFieldFrame>, FieldFramesError> {
    validate_frame_times(times.iter().copied())?;
    for (source_index, (_, current_samples)) in contributions.iter().enumerate() {
        if current_samples.len() != times.len() {
            return Err(FieldFramesError::CurrentSampleCountMismatch {
                source_index,
                expected: times.len(),
                actual: current_samples.len(),
            });
        }
    }

    let mut frames = Vec::with_capacity(times.len());
    for (time_index, &time) in times.iter().enumerate() {
        let frame_contributions = contributions
            .iter()
            .map(|(path, current_samples)| (*path, current_samples[time_index]))
            .collect::<Vec<_>>();
        frames.push(MagneticFieldFrame {
            time,
            samples: sample_polyline_contributions_field(&frame_contributions, observations),
        });
    }
    Ok(frames)
}

fn validate_frame_times(times: impl Iterator<Item = Seconds>) -> Result<(), FieldFramesError> {
    let mut last = None;
    for (time_index, time) in times.enumerate() {
        if time.get() < 0.0 {
            return Err(FieldFramesError::NegativeTime { time_index, time });
        }
        if let Some(previous) = last {
            if time <= previous {
                return Err(FieldFramesError::NonIncreasingTime {
                    time_index,
                    previous,
                    current: time,
                });
            }
        }
        last = Some(time);
    }
    Ok(())
}

fn polyline_contributions_current_field(
    contributions: &[(&Polyline3, Amps)],
    observation: Point3,
) -> Result<MagneticField, FieldError> {
    let mut sums = [0.0; 3];
    let mut corrections = [0.0; 3];

    for &(path, current) in contributions {
        let field = polyline_current_field(path, observation, current)?;
        for (index, value) in field.components().map(Teslas::get).into_iter().enumerate() {
            neumaier_add(
                &mut sums[index],
                &mut corrections[index],
                value,
                "polyline current paths",
            )?;
        }
    }

    let components = [
        sums[0] + corrections[0],
        sums[1] + corrections[1],
        sums[2] + corrections[2],
    ];
    if components.iter().any(|component| !component.is_finite()) {
        return Err(FieldError::FieldOutOfRange("polyline current paths"));
    }
    Ok(MagneticField {
        x: checked_teslas(components[0], "polyline current paths")?,
        y: checked_teslas(components[1], "polyline current paths")?,
        z: checked_teslas(components[2], "polyline current paths")?,
    })
}

fn neumaier_add(
    sum: &mut f64,
    correction: &mut f64,
    value: f64,
    model: &'static str,
) -> Result<(), FieldError> {
    let next = *sum + value;
    if !next.is_finite() {
        return Err(FieldError::FieldOutOfRange(model));
    }
    let compensation = if sum.abs() >= value.abs() {
        (*sum - next) + value
    } else {
        (value - next) + *sum
    };
    let next_correction = *correction + compensation;
    if !next_correction.is_finite() {
        return Err(FieldError::FieldOutOfRange(model));
    }
    if !(next + next_correction).is_finite() {
        return Err(FieldError::FieldOutOfRange(model));
    }
    *sum = next;
    *correction = next_correction;
    Ok(())
}

fn finite_segment_field_from_radius(
    unit_field: [f64; 3],
    radius: f64,
    length: f64,
    projection: f64,
    current: f64,
) -> Result<MagneticField, FieldError> {
    let z1 = -projection;
    let z2 = length - projection;
    if !z1.is_finite() || !z2.is_finite() {
        return Err(FieldError::GeometryOutOfRange("finite straight segment"));
    }
    let r1 = radius.hypot(z1);
    let r2 = radius.hypot(z2);
    if !r1.is_finite() || !r2.is_finite() {
        return Err(FieldError::GeometryOutOfRange("finite straight segment"));
    }

    let angular_factor = segment_angular_factor(radius, length, z1, z2, r1, r2);
    let field_constant = VACUUM_PERMEABILITY_HENRY_PER_METER / (2.0 * TAU);
    let direct_magnitude = if angular_factor.is_finite() && angular_factor > 0.0 {
        field_constant * (current / radius) * angular_factor
    } else {
        0.0
    };
    let magnitude = if direct_magnitude.is_finite() && direct_magnitude != 0.0 {
        direct_magnitude.abs()
    } else {
        let log_angular_over_radius =
            segment_log_angular_over_radius(radius, length, z1, z2, r1, r2);
        let log_magnitude = field_constant.ln() + current.abs().ln() + log_angular_over_radius;
        value_from_log(1.0, log_magnitude, "finite straight segment")?
    };
    let signed_magnitude = current.signum() * magnitude;
    let components = [
        unit_field[0] * signed_magnitude,
        unit_field[1] * signed_magnitude,
        unit_field[2] * signed_magnitude,
    ];
    if components.iter().any(|component| !component.is_finite()) {
        return Err(FieldError::FieldOutOfRange("finite straight segment"));
    }

    Ok(MagneticField {
        x: checked_teslas(components[0], "finite straight segment")?,
        y: checked_teslas(components[1], "finite straight segment")?,
        z: checked_teslas(components[2], "finite straight segment")?,
    })
}

fn segment_log_angular_over_radius(
    radius: f64,
    length: f64,
    z1: f64,
    z2: f64,
    r1: f64,
    r2: f64,
) -> f64 {
    if (z1 <= 0.0 && z2 >= 0.0) || (z1 >= 0.0 && z2 <= 0.0) {
        // Between the endpoints, the direction-cosine difference is a sum
        // of positive terms. Keep it in log space so a small endpoint angle
        // is not lost to division underflow.
        let first = if z2 == 0.0 {
            f64::NEG_INFINITY
        } else {
            z2.abs().ln() - r2.ln()
        };
        let second = if z1 == 0.0 {
            f64::NEG_INFINITY
        } else {
            z1.abs().ln() - r1.ln()
        };
        log_sum_exp(first, second) - radius.ln()
    } else {
        // Outside the endpoints, rationalize the direction-cosine
        // difference. Dividing by radius before evaluating its square
        // removes a rho² term that can underflow even when B is representable.
        let endpoint_sum = log_sum_exp(z1.abs().ln(), z2.abs().ln());
        let denominator_sum = log_sum_exp(z2.abs().ln() + r1.ln(), z1.abs().ln() + r2.ln());
        radius.ln() + length.ln() + endpoint_sum - r1.ln() - r2.ln() - denominator_sum
    }
}

fn log_sum_exp(left: f64, right: f64) -> f64 {
    let larger = left.max(right);
    let smaller = left.min(right);
    if larger == f64::NEG_INFINITY {
        f64::NEG_INFINITY
    } else {
        larger + (smaller - larger).exp().ln_1p()
    }
}

fn meters_xyz(point: [Meters; 3]) -> [f64; 3] {
    [point[0].get(), point[1].get(), point[2].get()]
}

fn checked_difference(
    left: [f64; 3],
    right: [f64; 3],
    model: &'static str,
) -> Result<[f64; 3], FieldError> {
    let difference = [left[0] - right[0], left[1] - right[1], left[2] - right[2]];
    if difference.iter().all(|component| component.is_finite()) {
        Ok(difference)
    } else {
        Err(FieldError::GeometryOutOfRange(model))
    }
}

fn norm3(vector: [f64; 3]) -> f64 {
    vector[0].hypot(vector[1]).hypot(vector[2])
}

fn scaled_dot3(left: [f64; 3], right: [f64; 3]) -> f64 {
    // Normalize the coordinate vector before multiplying by the unit axis.
    // This avoids overflowing individual dot-product terms when large terms
    // later cancel, while the final scale restores the SI projection.
    let scale = left[0].abs().max(left[1].abs()).max(left[2].abs());
    if scale == 0.0 {
        return 0.0;
    }
    let normalized = [left[0] / scale, left[1] / scale, left[2] / scale];
    scale * (normalized[0] * right[0] + normalized[1] * right[1] + normalized[2] * right[2])
}

fn cross3(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

fn segment_angular_factor(radius: f64, length: f64, z1: f64, z2: f64, r1: f64, r2: f64) -> f64 {
    if (z1 < 0.0 && z2 < 0.0) || (z1 > 0.0 && z2 > 0.0) {
        // The direct difference of two nearly equal signed direction cosines
        // loses precision for a distant observer beyond an endpoint. This
        // rationalized, scale-free form is algebraically equivalent and keeps
        // the subtraction out of that branch.
        let scale = radius.max(length).max(z1.abs()).max(z2.abs());
        let rho = radius / scale;
        let segment = length / scale;
        let first = z1 / scale;
        let second = z2 / scale;
        let first_radius = r1 / scale;
        let second_radius = r2 / scale;
        let numerator = rho * rho * segment * (first + second);
        let denominator =
            first_radius * second_radius * (second * first_radius + first * second_radius);
        numerator / denominator
    } else {
        z2 / r2 - z1 / r1
    }
}

/// Magnetic flux density from an ideal, infinitely long wire parallel to +Z.
///
/// `x` and `y` are the observation point's transverse coordinates in metres,
/// measured from the wire. `current` is signed: positive means conventional
/// current along +Z, negative along −Z. For positive current, the field is
/// azimuthal by the right-hand rule, `B = μ₀ I (-y, x, 0) / (2π r²)`.
///
/// The model excludes wire radius, finite length/end effects, nearby conductors,
/// and magnetic materials. For nonzero current, the point on the wire axis is
/// singular and rejected. Zero current produces zero field at every finite
/// observation point, including the axis.
pub fn infinite_straight_wire_field(
    x: Meters,
    y: Meters,
    current: Amps,
) -> Result<MagneticField, FieldError> {
    let x = x.get();
    let y = y.get();
    let current = current.get();
    if current == 0.0 {
        return Ok(MagneticField::default());
    }

    let radius = x.hypot(y);
    if radius == 0.0 {
        return Err(FieldError::ObservationOnWireAxis);
    }
    if !radius.is_finite() {
        return Err(FieldError::GeometryOutOfRange("infinite straight wire"));
    }
    let bx = wire_component(current, y, radius, -1.0)?;
    let by = wire_component(current, x, radius, 1.0)?;
    Ok(MagneticField {
        x: checked_teslas(bx, "infinite straight wire")?,
        y: checked_teslas(by, "infinite straight wire")?,
        z: Teslas::ZERO,
    })
}

fn wire_component(
    current: f64,
    transverse_coordinate: f64,
    radius: f64,
    orientation: f64,
) -> Result<f64, FieldError> {
    if transverse_coordinate == 0.0 {
        return Ok(0.0);
    }

    let normalized_coordinate = transverse_coordinate / radius;
    let direct = (VACUUM_PERMEABILITY_HENRY_PER_METER / TAU)
        * (current / radius)
        * normalized_coordinate
        * orientation;
    if direct.is_finite() && direct != 0.0 {
        return Ok(direct);
    }

    // Log-domain fallback handles extreme finite inputs without intermediate
    // overflow or underflow. Normal engineering-scale values use the direct
    // expression above to retain ordinary floating-point accuracy.
    let log_magnitude = (VACUUM_PERMEABILITY_HENRY_PER_METER / TAU).ln()
        + current.abs().ln()
        + transverse_coordinate.abs().ln()
        - 2.0 * radius.ln();
    let sign = current.signum() * transverse_coordinate.signum() * orientation;
    value_from_log(sign, log_magnitude, "infinite straight wire")
}

/// Magnetic flux density on the symmetry axis of a thin circular loop in the
/// XY plane, centered at the origin. The axis coordinate may be positive,
/// negative, or zero; `z = 0` includes the loop-center result.
///
/// Positive current is counterclockwise when viewed from +Z, producing +Z
/// field on the axis. The signed result is
/// `Bz = μ₀ N I R² / (2 (R² + z²)^(3/2))`.
///
/// This is a filamentary loop in vacuum/air, with no wire cross-section,
/// magnetic core, nearby sources, or off-axis field. `turns` is a positive
/// integer. The model assumes steady current and does not include retardation.
pub fn circular_loop_axis_field(
    radius: Meters,
    axial_position: Meters,
    turns: u32,
    current: Amps,
) -> Result<MagneticField, FieldError> {
    let radius = radius.get();
    let z = axial_position.get();
    let current = current.get();
    if radius <= 0.0 {
        return Err(FieldError::InvalidLoopRadius);
    }
    if turns == 0 {
        return Err(FieldError::ZeroTurns);
    }

    let distance = radius.hypot(z);
    if !distance.is_finite() {
        return Err(FieldError::GeometryOutOfRange("circular loop"));
    }
    if current == 0.0 {
        return Ok(MagneticField::default());
    }

    let normalized_radius = radius / distance;
    let direct = (0.5 * VACUUM_PERMEABILITY_HENRY_PER_METER * f64::from(turns))
        * (current / distance)
        * normalized_radius
        * normalized_radius;
    let field = if direct.is_finite() && direct != 0.0 {
        direct
    } else {
        let log_magnitude =
            VACUUM_PERMEABILITY_HENRY_PER_METER.ln() + f64::from(turns).ln() + current.abs().ln()
                - 2.0_f64.ln()
                + 2.0 * radius.ln()
                - 3.0 * distance.ln();
        value_from_log(current.signum(), log_magnitude, "circular loop")?
    };

    Ok(MagneticField {
        z: checked_teslas(field, "circular loop")?,
        ..MagneticField::default()
    })
}

/// Approximate uniform interior field of an ideal, infinitely long, tightly
/// wound air-core solenoid whose axis is +Z.
///
/// `length` is in metres and `turns` is the total positive integer turn count.
/// For positive current, field points +Z; negative current reverses it. The
/// ideal interior result is `Bz = μ₀ N I / length`.
///
/// This returns the ideal interior field only. It does not model the exterior
/// field, finite-length end effects, winding pitch, leakage, conductor geometry,
/// or magnetic cores. The approximation assumes steady current; air is treated
/// as vacuum (`μᵣ = 1`).
pub fn ideal_long_air_core_solenoid_field(
    length: Meters,
    turns: u32,
    current: Amps,
) -> Result<MagneticField, FieldError> {
    let length = length.get();
    let current = current.get();
    if length <= 0.0 {
        return Err(FieldError::InvalidSolenoidLength);
    }
    if turns == 0 {
        return Err(FieldError::ZeroTurns);
    }
    if current == 0.0 {
        return Ok(MagneticField::default());
    }

    let direct = (VACUUM_PERMEABILITY_HENRY_PER_METER * f64::from(turns)) * (current / length);
    let field = if direct.is_finite() && direct != 0.0 {
        direct
    } else {
        let log_magnitude =
            VACUUM_PERMEABILITY_HENRY_PER_METER.ln() + f64::from(turns).ln() + current.abs().ln()
                - length.ln();
        value_from_log(current.signum(), log_magnitude, "ideal long solenoid")?
    };

    Ok(MagneticField {
        z: checked_teslas(field, "ideal long solenoid")?,
        ..MagneticField::default()
    })
}

fn value_from_log(sign: f64, log_magnitude: f64, model: &'static str) -> Result<f64, FieldError> {
    let min_subnormal = f64::from_bits(1);
    if !log_magnitude.is_finite()
        || log_magnitude > f64::MAX.ln()
        || log_magnitude < min_subnormal.ln()
    {
        return Err(FieldError::FieldOutOfRange(model));
    }
    let value = sign * log_magnitude.exp();
    if value.is_finite() && value != 0.0 {
        Ok(value)
    } else {
        Err(FieldError::FieldOutOfRange(model))
    }
}

fn checked_teslas(value: f64, model: &'static str) -> Result<Teslas, FieldError> {
    Teslas::new(value).map_err(|_| FieldError::FieldOutOfRange(model))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(value: f64) -> Meters {
        Meters::new(value).unwrap()
    }

    fn a(value: f64) -> Amps {
        Amps::new(value).unwrap()
    }

    fn point(values: [f64; 3]) -> [Meters; 3] {
        values.map(m)
    }

    fn point3(values: [f64; 3]) -> Point3 {
        Point3::from_meters(values[0], values[1], values[2]).unwrap()
    }

    fn assert_close(actual: f64, expected: f64) {
        let tolerance = 64.0 * f64::EPSILON * expected.abs().max(f64::MIN_POSITIVE);
        assert!(
            (actual - expected).abs() <= tolerance,
            "actual={actual:.17e}, expected={expected:.17e}, tolerance={tolerance:.3e}"
        );
    }

    #[test]
    fn compensated_accumulation_rejects_unrepresentable_partial_before_later_cancellation() {
        let mut sum = f64::MAX;
        let mut correction = 0.0;
        let small_increment = 2.0_f64.powi(968);

        // Each small increment is only one eighth of an ulp at f64::MAX. The
        // rounded running sum remains finite while Neumaier compensation
        // accumulates the residual. Three leave a representable partial; a
        // subsequent quarter-ulp term makes the corrected partial exceed the
        // finite f64 range even though both accumulator fields remain finite.
        for _ in 0..3 {
            neumaier_add(&mut sum, &mut correction, small_increment, "test model").unwrap();
        }
        assert_eq!(sum, f64::MAX);
        assert_eq!(correction, 3.0 * small_increment);
        assert_eq!(
            neumaier_add(&mut sum, &mut correction, 2.0_f64.powi(969), "test model"),
            Err(FieldError::FieldOutOfRange("test model"))
        );
        // A later -f64::MAX could reduce the eventual corrected total back
        // into range. It must not erase the unrepresentable ordered partial.
        assert_eq!(sum, f64::MAX);
        assert_eq!(correction, 3.0 * small_increment);
    }

    #[test]
    fn straight_wire_matches_reference_magnitude_and_right_hand_rule() {
        // Ampere-law reference: at 3 cm from an ideal 3 A infinite wire,
        // |B| = μ0 I/(2πr). Tolerance is 64 f64 eps to cover operation-order
        // rounding; CODATA μ0 itself has 1.6e-10 relative standard uncertainty.
        let expected = 1.999_999_999_735_935e-5;
        let on_positive_x = infinite_straight_wire_field(m(0.03), m(0.0), a(3.0)).unwrap();
        assert_eq!(on_positive_x.x, Teslas::ZERO);
        assert_close(on_positive_x.y.get(), expected);
        assert_eq!(on_positive_x.z, Teslas::ZERO);

        let on_positive_y = infinite_straight_wire_field(m(0.0), m(0.03), a(3.0)).unwrap();
        assert_close(on_positive_y.x.get(), -expected);
        assert_eq!(on_positive_y.y, Teslas::ZERO);

        let reversed = infinite_straight_wire_field(m(0.03), m(0.0), a(-3.0)).unwrap();
        assert_close(reversed.y.get(), -expected);
        let opposite_position = infinite_straight_wire_field(m(-0.03), m(0.0), a(3.0)).unwrap();
        assert_close(opposite_position.y.get(), -expected);

        // At an arbitrary transverse point, the field remains tangent to a
        // circle centered on the wire and has magnitude μ0 I/(2πr).
        let x = 0.03;
        let y = 0.04;
        let radius = 0.05;
        let diagonal = infinite_straight_wire_field(m(x), m(y), a(2.0)).unwrap();
        let diagonal_magnitude =
            VACUUM_PERMEABILITY_HENRY_PER_METER * 2.0 / (2.0 * core::f64::consts::PI * radius);
        assert_close(diagonal.x.get(), -diagonal_magnitude * y / radius);
        assert_close(diagonal.y.get(), diagonal_magnitude * x / radius);
        assert_close(x * diagonal.x.get() + y * diagonal.y.get(), 0.0);
    }

    #[test]
    fn finite_segment_matches_perpendicular_midpoint_reference_and_reverses() {
        // Biot–Savart finite-wire reference: a 1 m segment along +Z, observed
        // 0.25 m away in its perpendicular bisector plane. The closed form is
        // μ0 I L / (4π r sqrt(r² + (L/2)²)); 64 eps covers f64 operation order.
        let current = 3.0;
        let length = 1.0;
        let radius = 0.25;
        let segment = finite_straight_segment_field(
            point([0.0, 0.0, -0.5]),
            point([0.0, 0.0, 0.5]),
            point([radius, 0.0, 0.0]),
            a(current),
        )
        .unwrap();
        let expected = VACUUM_PERMEABILITY_HENRY_PER_METER * current * length
            / (2.0 * TAU * radius * radius.hypot(length / 2.0));
        assert_eq!(segment.x, Teslas::ZERO);
        assert_close(segment.y.get(), expected);
        assert_eq!(segment.z, Teslas::ZERO);

        let reversed = finite_straight_segment_field(
            point([0.0, 0.0, -0.5]),
            point([0.0, 0.0, 0.5]),
            point([radius, 0.0, 0.0]),
            a(-current),
        )
        .unwrap();
        assert_close(reversed.y.get(), -expected);
        assert_eq!(reversed.x, Teslas::ZERO);
        assert_eq!(reversed.z, Teslas::ZERO);
    }

    #[test]
    fn finite_segment_approaches_infinite_wire_field_for_long_segment() {
        // The same +Z wire, current, and transverse observation are compared;
        // segment endpoints are 5,000 km away, making end effects < 1e-15.
        let x = 0.03;
        let y = -0.04;
        let current = 2.0;
        let finite = finite_straight_segment_field(
            point([0.0, 0.0, -5.0e6]),
            point([0.0, 0.0, 5.0e6]),
            point([x, y, 0.0]),
            a(current),
        )
        .unwrap();
        let infinite = infinite_straight_wire_field(m(x), m(y), a(current)).unwrap();
        for (actual, expected) in finite
            .components()
            .map(Teslas::get)
            .into_iter()
            .zip(infinite.components().map(Teslas::get))
        {
            assert!((actual - expected).abs() <= expected.abs() * 1.0e-13);
        }
    }

    #[test]
    fn finite_segment_log_fallback_preserves_a_representable_result() {
        // `current / radius` overflows for these finite inputs, but the
        // distant-end angular factor keeps the final field representable.
        // The expected value uses the rationalized Biot–Savart factor and an
        // operation order whose intermediates all fit in f64.
        let current = 1.0e308;
        let radius: f64 = 0.1;
        let length = 1.0;
        let z1 = -10.0;
        let z2 = -9.0;
        let r1 = radius.hypot(z1);
        let r2 = radius.hypot(z2);
        let angular_factor = radius * radius * length * (z1 + z2) / (r1 * r2 * (z2 * r1 + z1 * r2));
        let expected = (VACUUM_PERMEABILITY_HENRY_PER_METER / (2.0 * TAU))
            * current
            * (angular_factor / radius);
        let actual = finite_straight_segment_field(
            point([0.0, 0.0, 0.0]),
            point([0.0, 0.0, length]),
            point([radius, 0.0, 10.0]),
            a(current),
        )
        .unwrap();
        assert_eq!(actual.x, Teslas::ZERO);
        assert_eq!(actual.z, Teslas::ZERO);
        assert!((actual.y.get() - expected).abs() / expected < 2.0e-13);
    }

    #[test]
    fn finite_segment_keeps_tiny_transverse_offset_at_extreme_distance() {
        // The transverse offset is a representable subnormal, but scaling it
        // by the 1e100 m axial distance would round it to zero. The far-field
        // small-radius limit is B = μ0 I rho/2 (1/d2² - 1/d1²), directed +Y.
        let transverse_offset: f64 = 1.0e-323;
        let length: f64 = 1.0e99;
        let far_distance: f64 = 1.0e100;
        let near_distance = far_distance - length;
        let inverse_square_difference =
            ((far_distance / near_distance).powi(2) - 1.0) / far_distance.powi(2);
        let expected = (VACUUM_PERMEABILITY_HENRY_PER_METER / (2.0 * TAU))
            * 1.0e308
            * transverse_offset
            * 0.5
            * inverse_square_difference;

        let actual = finite_straight_segment_field(
            point([0.0, 0.0, 0.0]),
            point([0.0, 0.0, length]),
            point([transverse_offset, 0.0, far_distance]),
            a(1.0e308),
        )
        .unwrap();

        assert!(actual.y.get() > 0.0, "representable field became zero");
        assert_eq!(actual.x, Teslas::ZERO);
        assert_eq!(actual.z, Teslas::ZERO);
        assert!(
            (actual.y.get() - expected).abs() / expected < 2.0e-12,
            "actual={:.17e}, expected={expected:.17e}",
            actual.y.get()
        );
    }

    #[test]
    fn finite_segment_is_translation_and_proper_rotation_covariant() {
        let start = [0.2, -0.7, 1.1];
        let end = [1.3, 0.4, 2.6];
        let observation = [0.8, -0.1, 2.2];
        let baseline =
            finite_straight_segment_field(point(start), point(end), point(observation), a(4.5))
                .unwrap();

        let translation = [12.0, -8.5, 3.25];
        let translated = finite_straight_segment_field(
            point(add3(start, translation)),
            point(add3(end, translation)),
            point(add3(observation, translation)),
            a(4.5),
        )
        .unwrap();
        assert_field_close(translated, baseline, 2.0e-13);

        // Proper cyclic axis rotation (x,y,z) -> (y,z,x), determinant +1.
        let rotated = finite_straight_segment_field(
            point(rotate_cyclic(start)),
            point(rotate_cyclic(end)),
            point(rotate_cyclic(observation)),
            a(4.5),
        )
        .unwrap();
        let expected_rotation = rotate_cyclic(baseline.components().map(Teslas::get));
        assert_field_close(
            rotated,
            MagneticField {
                x: m_t(expected_rotation[0]),
                y: m_t(expected_rotation[1]),
                z: m_t(expected_rotation[2]),
            },
            2.0e-13,
        );
    }

    #[test]
    fn polyline_path_matches_segment_superposition_and_reverses_with_vertex_order() {
        let vertices = [
            [0.1, -0.4, 0.2],
            [0.8, 0.1, 1.2],
            [1.4, 1.3, 0.7],
            [-0.2, 0.9, -0.3],
        ];
        let path =
            Polyline3::new(vertices.iter().copied().map(point3).collect::<Vec<_>>()).unwrap();
        let observation = point3([2.1, -1.2, 0.3]);
        let current = 4.0;
        let actual = polyline_current_field(&path, observation, a(current)).unwrap();

        // Check the path helper against explicit ordered finite-segment
        // superposition. The same segment formula is used, but this verifies
        // that every vertex pair and its current orientation are included.
        let mut expected = [0.0; 3];
        for pair in path.points().windows(2) {
            let segment = finite_straight_segment_field(
                [pair[0].x(), pair[0].y(), pair[0].z()],
                [pair[1].x(), pair[1].y(), pair[1].z()],
                [observation.x(), observation.y(), observation.z()],
                a(current),
            )
            .unwrap();
            for (sum, value) in expected
                .iter_mut()
                .zip(segment.components().map(Teslas::get))
            {
                *sum += value;
            }
        }
        for (actual, expected) in actual
            .components()
            .map(Teslas::get)
            .into_iter()
            .zip(expected)
        {
            assert_close(actual, expected);
        }

        let reversed =
            Polyline3::new(path.points().iter().copied().rev().collect::<Vec<_>>()).unwrap();
        let reversed_field = polyline_current_field(&reversed, observation, a(current)).unwrap();
        for (actual, expected) in reversed_field
            .components()
            .map(Teslas::get)
            .into_iter()
            .zip(actual.components().map(|value| -value.get()))
        {
            assert_close(actual, expected);
        }
    }

    #[test]
    fn polyline_closed_square_matches_independent_center_field_reference() {
        let half_side = 0.5;
        let path = Polyline3::new(vec![
            point3([-half_side, -half_side, 0.0]),
            point3([half_side, -half_side, 0.0]),
            point3([half_side, half_side, 0.0]),
            point3([-half_side, half_side, 0.0]),
            point3([-half_side, -half_side, 0.0]),
        ])
        .unwrap();
        let current = 2.0;
        let field = polyline_current_field(&path, point3([0.0; 3]), a(current)).unwrap();

        // A square of half-side a has four equal finite-wire contributions at
        // its center. For each side L=2a, r=a, and endpoint angle is 45°:
        // B_side = μ0 I L/(4π r sqrt(r²+(L/2)²)). Sum four +Z contributions.
        // 64 eps allows the rounded finite-segment and summation operations.
        let side = VACUUM_PERMEABILITY_HENRY_PER_METER * current * (2.0 * half_side)
            / (2.0 * TAU * half_side * half_side.hypot(half_side));
        assert_eq!(field.x, Teslas::ZERO);
        assert_eq!(field.y, Teslas::ZERO);
        assert_close(field.z.get(), 4.0 * side);

        let reversed =
            Polyline3::new(path.points().iter().copied().rev().collect::<Vec<_>>()).unwrap();
        let reversed_field =
            polyline_current_field(&reversed, point3([0.0; 3]), a(current)).unwrap();
        assert_close(reversed_field.z.get(), -field.z.get());
    }

    #[test]
    fn polyline_field_sampling_matches_independent_square_loop_center_reference() {
        let half_side = 0.5;
        let path = Polyline3::new(vec![
            point3([-half_side, -half_side, 0.0]),
            point3([half_side, -half_side, 0.0]),
            point3([half_side, half_side, 0.0]),
            point3([-half_side, half_side, 0.0]),
            point3([-half_side, -half_side, 0.0]),
        ])
        .unwrap();
        let current = 2.0;
        let observations = [
            point3([0.0, 0.0, 0.0]),
            point3([0.0, 0.0, 0.25]),
            point3([1.0, 0.5, -0.25]),
        ];

        let samples = sample_polyline_current_field(&path, &observations, a(current));
        assert_eq!(samples.len(), observations.len());
        for (sample, observation) in samples.iter().zip(observations) {
            assert_eq!(sample.observation, observation);
            assert!(sample.field.is_ok());
        }

        // Independent closed form at the center of a square loop of half-side
        // a: each side contributes μ0 I sqrt(2)/(4πa) in +Z. Thus
        // Bz = sqrt(2) μ0 I/(πa) for counterclockwise conventional current.
        // The 64 epsilon relative tolerance covers the four segment formulas
        // and their compensated sum, not physical model uncertainty.
        let expected_center_z = 2.0_f64.sqrt() * VACUUM_PERMEABILITY_HENRY_PER_METER * current
            / (core::f64::consts::PI * half_side);
        let center = samples[0].field.unwrap();
        assert_eq!(center.x, Teslas::ZERO);
        assert_eq!(center.y, Teslas::ZERO);
        assert_close(center.z.get(), expected_center_z);
    }

    #[test]
    fn polyline_field_sampling_reverses_with_current_and_preserves_input_order() {
        let path = Polyline3::new(vec![
            point3([-0.5, -0.5, 0.0]),
            point3([0.5, -0.5, 0.0]),
            point3([0.5, 0.5, 0.0]),
            point3([-0.5, 0.5, 0.0]),
            point3([-0.5, -0.5, 0.0]),
        ])
        .unwrap();
        let observations = [
            point3([0.0, 0.0, 0.2]),
            point3([0.0, 0.0, 0.0]),
            point3([0.2, -0.1, 0.3]),
        ];
        let current = 3.0;

        let forward = sample_polyline_current_field(&path, &observations, a(current));
        let reversed = sample_polyline_current_field(&path, &observations, a(-current));
        assert_eq!(forward.len(), observations.len());
        assert_eq!(reversed.len(), observations.len());
        for (index, observation) in observations.iter().copied().enumerate() {
            assert_eq!(forward[index].observation, observation);
            assert_eq!(reversed[index].observation, observation);
            let forward_field = forward[index].field.unwrap();
            let reversed_field = reversed[index].field.unwrap();
            assert_field_close(
                reversed_field,
                MagneticField {
                    x: m_t(-forward_field.x.get()),
                    y: m_t(-forward_field.y.get()),
                    z: m_t(-forward_field.z.get()),
                },
                64.0 * f64::EPSILON,
            );
            assert_eq!(
                forward[index].field,
                polyline_current_field(&path, observation, a(current)),
                "batch order must match the caller's observation order"
            );
        }

        assert!(sample_polyline_current_field(&path, &[], a(current)).is_empty());
    }

    #[test]
    fn polyline_contributions_split_square_match_closed_form_and_single_path() {
        let half_side = 0.5;
        let bottom_left = point3([-half_side, -half_side, 0.0]);
        let bottom_right = point3([half_side, -half_side, 0.0]);
        let top_right = point3([half_side, half_side, 0.0]);
        let top_left = point3([-half_side, half_side, 0.0]);
        // Each source remains an open polyline. Their explicit vertex order
        // follows one counterclockwise square loop when concatenated.
        let first = Polyline3::new(vec![bottom_left, bottom_right, top_right]).unwrap();
        let second = Polyline3::new(vec![top_right, top_left, bottom_left]).unwrap();
        let complete = Polyline3::new(vec![
            bottom_left,
            bottom_right,
            top_right,
            top_left,
            bottom_left,
        ])
        .unwrap();
        let current = 2.0;
        let observation = point3([0.0, 0.0, 0.0]);
        let samples = sample_polyline_contributions_field(
            &[(&first, a(current)), (&second, a(current))],
            &[observation],
        );
        let actual = samples[0].field.unwrap();
        let single_path = polyline_current_field(&complete, observation, a(current)).unwrap();

        // Independent square-loop center reference: Bz = sqrt(2) μ0 I/(πa)
        // for counterclockwise current. 64 eps covers rounded segment
        // formulas and compensated accumulation, not model uncertainty.
        let expected_z = 2.0_f64.sqrt() * VACUUM_PERMEABILITY_HENRY_PER_METER * current
            / (core::f64::consts::PI * half_side);
        assert_eq!(actual.x, Teslas::ZERO);
        assert_eq!(actual.y, Teslas::ZERO);
        assert_close(actual.z.get(), expected_z);
        assert_field_close(actual, single_path, 64.0 * f64::EPSILON);
    }

    #[test]
    fn polyline_contribution_reversal_matches_negative_current_and_cancels() {
        let path = Polyline3::new(vec![
            point3([-0.7, -0.4, 0.2]),
            point3([0.6, -0.2, 0.8]),
            point3([0.4, 0.9, -0.3]),
        ])
        .unwrap();
        let reversed =
            Polyline3::new(path.points().iter().copied().rev().collect::<Vec<_>>()).unwrap();
        let observations = [point3([1.3, -0.9, 1.2]), point3([-1.0, 0.8, 0.5])];
        let forward = sample_polyline_contributions_field(&[(&path, a(-3.5))], &observations);
        let reversed_samples =
            sample_polyline_contributions_field(&[(&reversed, a(3.5))], &observations);
        for (sample, reversed_sample) in forward.iter().zip(&reversed_samples) {
            assert_eq!(sample.observation, reversed_sample.observation);
            assert_field_close(
                sample.field.unwrap(),
                reversed_sample.field.unwrap(),
                64.0 * f64::EPSILON,
            );
        }

        let off_wire = point3([1.3, -0.9, 1.2]);
        let cancelled =
            sample_polyline_contributions_field(&[(&path, a(3.5)), (&path, a(-3.5))], &[off_wire]);
        assert_eq!(cancelled[0].observation, off_wire);
        assert_eq!(cancelled[0].field.unwrap(), MagneticField::default());
    }

    #[test]
    fn polyline_contribution_sampling_preserves_observation_and_source_order() {
        let first =
            Polyline3::new(vec![point3([0.0, 0.0, -1.0]), point3([0.0, 0.0, 1.0])]).unwrap();
        let second =
            Polyline3::new(vec![point3([-1.0, 0.5, 0.0]), point3([1.0, 0.5, 0.0])]).unwrap();
        let contributions = [(&first, a(1.25)), (&second, a(-2.0))];
        let observations = [
            point3([0.4, -0.3, 0.6]),
            point3([-0.6, 0.8, 0.1]),
            point3([1.2, 0.1, -0.7]),
        ];
        let samples = sample_polyline_contributions_field(&contributions, &observations);
        let repeated = sample_polyline_contributions_field(&contributions, &observations);
        assert_eq!(samples, repeated, "fixed source order is deterministic");

        for (index, observation) in observations.iter().copied().enumerate() {
            assert_eq!(samples[index].observation, observation);
            // Source terms are evaluated in the supplied tuple order and
            // summed as ordinary vector contributions at each observation.
            let first_field = polyline_current_field(&first, observation, a(1.25)).unwrap();
            let second_field = polyline_current_field(&second, observation, a(-2.0)).unwrap();
            let expected = MagneticField {
                x: m_t(first_field.x.get() + second_field.x.get()),
                y: m_t(first_field.y.get() + second_field.y.get()),
                z: m_t(first_field.z.get() + second_field.z.get()),
            };
            assert_field_close(samples[index].field.unwrap(), expected, 64.0 * f64::EPSILON);
        }
    }

    #[test]
    fn polyline_contribution_sampling_keeps_errors_local_to_observations() {
        let singular_path =
            Polyline3::new(vec![point3([0.0, 0.0, -1.0]), point3([0.0, 0.0, 1.0])]).unwrap();
        let other_path =
            Polyline3::new(vec![point3([-1.0, 2.0, 0.0]), point3([1.0, 2.0, 0.0])]).unwrap();
        let observations = [
            point3([1.0, 0.0, 0.0]),
            point3([0.0, 0.0, 0.0]),
            point3([0.0, 1.0, 0.0]),
        ];
        let samples = sample_polyline_contributions_field(
            &[(&singular_path, a(1.0)), (&other_path, a(0.5))],
            &observations,
        );
        assert_eq!(samples.len(), observations.len());
        for (sample, observation) in samples.iter().zip(observations) {
            assert_eq!(sample.observation, observation);
        }
        assert!(samples[0].field.is_ok());
        assert_eq!(samples[1].field, Err(FieldError::ObservationOnWireSegment));
        assert!(samples[2].field.is_ok());

        // A finite but unrepresentable source result is likewise retained at
        // only its own observation, with valid neighboring samples preserved.
        let overflow_path =
            Polyline3::new(vec![point3([0.0, 0.0, -1.0]), point3([0.0, 0.0, 1.0])]).unwrap();
        let overflow_observations = [
            point3([1.0e-4, 0.0, 0.0]),
            point3([1.0e-8, 0.0, 0.0]),
            point3([-1.0e-4, 0.0, 0.0]),
        ];
        let overflow_samples = sample_polyline_contributions_field(
            &[(&overflow_path, a(1.0e307))],
            &overflow_observations,
        );
        assert!(overflow_samples[0].field.is_ok());
        assert_eq!(
            overflow_samples[1].field,
            Err(FieldError::FieldOutOfRange("finite straight segment"))
        );
        assert!(overflow_samples[2].field.is_ok());
    }

    #[test]
    fn polyline_contribution_sampling_reports_accumulation_overflow_and_empty_inputs() {
        let path = Polyline3::new(vec![point3([0.0, 0.0, -1.0]), point3([0.0, 0.0, 1.0])]).unwrap();
        let observation = point3([2.0e-7, 0.0, 0.0]);
        let one_source =
            sample_polyline_contributions_field(&[(&path, a(1.0e308))], &[observation]);
        assert!(one_source[0].field.is_ok());
        let overflow = sample_polyline_contributions_field(
            &[(&path, a(1.0e308)), (&path, a(1.0e308))],
            &[observation],
        );
        assert_eq!(
            overflow[0].field,
            Err(FieldError::FieldOutOfRange("polyline current paths"))
        );

        // The same signed sources have a representable total when cancellation
        // occurs before the large positive contribution, but the supplied
        // source order is significant: the other ordering overflows its
        // intermediate partial sum and must report that error.
        let cancellation_first = [
            (&path, a(1.0e308)),
            (&path, a(-1.0e308)),
            (&path, a(1.0e308)),
        ];
        let ordered = sample_polyline_contributions_field(&cancellation_first, &[observation]);
        let repeated = sample_polyline_contributions_field(&cancellation_first, &[observation]);
        assert_eq!(ordered, repeated, "fixed source order is deterministic");
        assert_eq!(ordered[0].field.unwrap(), one_source[0].field.unwrap());

        let overflow_first = [
            (&path, a(1.0e308)),
            (&path, a(1.0e308)),
            (&path, a(-1.0e308)),
        ];
        let reordered = sample_polyline_contributions_field(&overflow_first, &[observation]);
        assert_eq!(
            reordered[0].field,
            Err(FieldError::FieldOutOfRange("polyline current paths"))
        );

        let observations = [point3([1.0, 0.0, 0.0]), point3([0.0, 1.0, 0.0])];
        let zero_sources = sample_polyline_contributions_field(&[], &observations);
        assert_eq!(zero_sources.len(), observations.len());
        for (sample, observation) in zero_sources.iter().zip(observations) {
            assert_eq!(sample.observation, observation);
            assert_eq!(sample.field.unwrap(), MagneticField::default());
        }
        assert!(sample_polyline_contributions_field(&[(&path, a(1.0))], &[]).is_empty());
    }

    fn seconds(value: f64) -> Seconds {
        Seconds::new(value).unwrap()
    }

    #[test]
    fn quasistatic_field_frames_preserve_time_observation_and_current_order() {
        let path = Polyline3::new(vec![point3([0.0, 0.0, -1.0]), point3([0.0, 0.0, 1.0])]).unwrap();
        let reversed =
            Polyline3::new(path.points().iter().copied().rev().collect::<Vec<_>>()).unwrap();
        let times = [seconds(0.0), seconds(0.5), seconds(2.0)];
        let currents = [a(0.0), a(2.0), a(-2.0)];
        let observations = [point3([1.0, 0.0, 0.0]), point3([0.0, 2.0, 0.0])];

        let frames =
            sample_quasistatic_magnetic_field_frames(&[(&path, &currents)], &times, &observations)
                .unwrap();
        assert_eq!(frames.len(), times.len());
        for (frame, time) in frames.iter().zip(times) {
            assert_eq!(frame.time, time);
            assert_eq!(frame.samples.len(), observations.len());
            for (sample, observation) in frame.samples.iter().zip(observations) {
                assert_eq!(sample.observation, observation);
            }
        }

        for sample in &frames[0].samples {
            assert_eq!(sample.field.unwrap(), MagneticField::default());
        }

        let unit_current = sample_polyline_contributions_field(&[(&path, a(1.0))], &observations);
        let reversed_path_positive =
            sample_polyline_contributions_field(&[(&reversed, a(2.0))], &observations);
        for index in 0..observations.len() {
            let one_amp = unit_current[index].field.unwrap();
            let two_amps = frames[1].samples[index].field.unwrap();
            assert_field_close(
                two_amps,
                MagneticField {
                    x: m_t(2.0 * one_amp.x.get()),
                    y: m_t(2.0 * one_amp.y.get()),
                    z: m_t(2.0 * one_amp.z.get()),
                },
                64.0 * f64::EPSILON,
            );
            let negative_two_amps = frames[2].samples[index].field.unwrap();
            assert_field_close(
                negative_two_amps,
                MagneticField {
                    x: m_t(-two_amps.x.get()),
                    y: m_t(-two_amps.y.get()),
                    z: m_t(-two_amps.z.get()),
                },
                64.0 * f64::EPSILON,
            );
            assert_field_close(
                negative_two_amps,
                reversed_path_positive[index].field.unwrap(),
                64.0 * f64::EPSILON,
            );
        }
    }

    #[test]
    fn quasistatic_field_frames_keep_physical_errors_local_to_frame_and_observation() {
        let path = Polyline3::new(vec![point3([0.0, 0.0, -1.0]), point3([0.0, 0.0, 1.0])]).unwrap();
        let times = [seconds(0.0), seconds(1.0), seconds(2.0)];
        let currents = [a(0.0), a(1.0e308), a(1.0)];
        let observations = [
            point3([0.0, 0.0, 0.0]),
            point3([1.0e-8, 0.0, 0.0]),
            point3([1.0e-4, 0.0, 0.0]),
        ];

        let frames =
            sample_quasistatic_magnetic_field_frames(&[(&path, &currents)], &times, &observations)
                .unwrap();

        for sample in &frames[0].samples {
            assert_eq!(sample.field.unwrap(), MagneticField::default());
        }
        assert_eq!(
            frames[1].samples[0].field,
            Err(FieldError::ObservationOnWireSegment)
        );
        assert_eq!(
            frames[1].samples[1].field,
            Err(FieldError::FieldOutOfRange("finite straight segment"))
        );
        assert!(frames[1].samples[2].field.is_ok());
        assert_eq!(
            frames[2].samples[0].field,
            Err(FieldError::ObservationOnWireSegment)
        );
        assert!(frames[2].samples[1].field.is_ok());
        assert!(frames[2].samples[2].field.is_ok());
    }

    #[test]
    fn quasistatic_field_frames_reject_invalid_times_and_trajectory_dimensions() {
        let path = Polyline3::new(vec![point3([0.0, 0.0, -1.0]), point3([0.0, 0.0, 1.0])]).unwrap();
        let two_times = [seconds(0.0), seconds(1.0)];
        let one_current = [a(1.0)];
        assert_eq!(
            sample_quasistatic_magnetic_field_frames(
                &[(&path, &one_current)],
                &two_times,
                &[point3([0.0, 0.0, 0.0])],
            ),
            Err(FieldFramesError::CurrentSampleCountMismatch {
                source_index: 0,
                expected: 2,
                actual: 1,
            })
        );

        let no_currents: [Amps; 0] = [];
        assert_eq!(
            sample_quasistatic_magnetic_field_frames(&[], &[seconds(-1.0)], &[]),
            Err(FieldFramesError::NegativeTime {
                time_index: 0,
                time: seconds(-1.0),
            })
        );
        assert_eq!(
            sample_quasistatic_magnetic_field_frames(&[], &[seconds(0.0), seconds(0.0)], &[]),
            Err(FieldFramesError::NonIncreasingTime {
                time_index: 1,
                previous: seconds(0.0),
                current: seconds(0.0),
            })
        );
        assert_eq!(
            sample_quasistatic_magnetic_field_frames(&[], &[seconds(1.0), seconds(0.5)], &[]),
            Err(FieldFramesError::NonIncreasingTime {
                time_index: 1,
                previous: seconds(1.0),
                current: seconds(0.5),
            })
        );
        assert!(
            sample_quasistatic_magnetic_field_frames(&[(&path, &no_currents)], &[], &[])
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn polyline_field_sampling_is_translation_and_proper_rotation_covariant() {
        let vertices = [
            [0.1, -0.4, 0.2],
            [0.8, 0.1, 1.2],
            [1.4, 1.3, 0.7],
            [-0.2, 0.9, -0.3],
        ];
        let path =
            Polyline3::new(vertices.iter().copied().map(point3).collect::<Vec<_>>()).unwrap();
        let observations = [point3([2.1, -1.2, 0.3]), point3([-1.0, 1.7, 2.4])];
        let current = a(4.5);
        let baseline = sample_polyline_current_field(&path, &observations, current);

        let translation = [12.0, -8.5, 3.25];
        let translated_path = Polyline3::new(
            path.points()
                .iter()
                .map(|point| {
                    point3(add3(
                        [point.x().get(), point.y().get(), point.z().get()],
                        translation,
                    ))
                })
                .collect::<Vec<_>>(),
        )
        .unwrap();
        let translated_observations = observations.map(|observation| {
            point3(add3(
                [
                    observation.x().get(),
                    observation.y().get(),
                    observation.z().get(),
                ],
                translation,
            ))
        });
        let translated =
            sample_polyline_current_field(&translated_path, &translated_observations, current);
        for (actual, expected) in translated.iter().zip(&baseline) {
            assert_field_close(actual.field.unwrap(), expected.field.unwrap(), 2.0e-13);
        }

        // Proper cyclic axis rotation (x,y,z) -> (y,z,x), determinant +1.
        let rotated_path = Polyline3::new(
            path.points()
                .iter()
                .map(|point| {
                    point3(rotate_cyclic([
                        point.x().get(),
                        point.y().get(),
                        point.z().get(),
                    ]))
                })
                .collect::<Vec<_>>(),
        )
        .unwrap();
        let rotated_observations = observations.map(|observation| {
            point3(rotate_cyclic([
                observation.x().get(),
                observation.y().get(),
                observation.z().get(),
            ]))
        });
        let rotated = sample_polyline_current_field(&rotated_path, &rotated_observations, current);
        for (actual, expected) in rotated.iter().zip(&baseline) {
            let expected_field = expected.field.unwrap();
            let expected_components = rotate_cyclic(expected_field.components().map(Teslas::get));
            assert_field_close(
                actual.field.unwrap(),
                MagneticField {
                    x: m_t(expected_components[0]),
                    y: m_t(expected_components[1]),
                    z: m_t(expected_components[2]),
                },
                2.0e-13,
            );
        }
    }

    #[test]
    fn polyline_field_sampling_keeps_singular_and_unrepresentable_errors_per_point() {
        let path = Polyline3::new(vec![
            point3([0.0, 0.0, -1.0]),
            point3([0.0, 0.0, 0.0]),
            point3([0.0, 0.0, 1.0]),
        ])
        .unwrap();
        let observations = [
            point3([1.0, 0.0, 0.0]),
            point3([0.0, 0.0, 0.0]),
            point3([0.0, 1.0, 0.0]),
        ];
        let samples = sample_polyline_current_field(&path, &observations, a(1.0));
        assert_eq!(samples.len(), observations.len());
        for (sample, observation) in samples.iter().zip(observations) {
            assert_eq!(
                sample.field,
                polyline_current_field(&path, observation, a(1.0))
            );
        }
        assert!(samples[0].field.is_ok());
        assert_eq!(samples[1].field, Err(FieldError::ObservationOnWireSegment));
        assert!(samples[2].field.is_ok());

        // A very near, finite observation can still request an unrepresentable
        // field. Keep its specific error in place without dropping valid
        // samples before or after it.
        let overflow_observations = [
            point3([1.0, 0.0, 0.0]),
            point3([1.0e-8, 0.0, 0.0]),
            point3([0.0, 1.0, 0.0]),
        ];
        let overflow_samples =
            sample_polyline_current_field(&path, &overflow_observations, a(1.0e307));
        assert_eq!(overflow_samples.len(), overflow_observations.len());
        for (sample, observation) in overflow_samples.iter().zip(overflow_observations) {
            assert_eq!(
                sample.field,
                polyline_current_field(&path, observation, a(1.0e307))
            );
        }
        assert!(overflow_samples[0].field.is_ok());
        assert_eq!(
            overflow_samples[1].field,
            Err(FieldError::FieldOutOfRange("polyline current path"))
        );
        assert!(overflow_samples[2].field.is_ok());
    }

    #[test]
    fn polyline_field_reports_segment_singularities_and_unrepresentable_sums() {
        let path = Polyline3::new(vec![
            point3([0.0, 0.0, -1.0]),
            point3([0.0, 0.0, 0.0]),
            point3([0.0, 0.0, 1.0]),
        ])
        .unwrap();
        assert_eq!(
            polyline_current_field(&path, point3([0.0, 0.0, 0.0]), a(1.0)),
            Err(FieldError::ObservationOnWireSegment)
        );

        // Each half-segment contributes a finite value near 1e308 T, but
        // their same-direction sum exceeds f64. The path result must report
        // that overflow rather than expose infinity or NaN.
        assert_eq!(
            polyline_current_field(&path, point3([1.0e-8, 0.0, 0.0]), a(1.0e307)),
            Err(FieldError::FieldOutOfRange("polyline current path"))
        );
    }

    #[test]
    fn finite_segment_singularity_axis_extensions_and_zero_current_are_explicit() {
        let start = point([0.0, 0.0, 0.0]);
        let end = point([0.0, 0.0, 1.0]);
        assert_eq!(
            finite_straight_segment_field(start, end, point([0.0, 0.0, 0.5]), a(1.0)),
            Err(FieldError::ObservationOnWireSegment)
        );
        assert_eq!(
            finite_straight_segment_field(start, end, start, a(1.0)),
            Err(FieldError::ObservationOnWireSegment)
        );
        for outside in [-1.0, 2.0] {
            assert_eq!(
                finite_straight_segment_field(start, end, point([0.0, 0.0, outside]), a(1.0))
                    .unwrap(),
                MagneticField::default()
            );
        }
        // Axis classification is independent of the segment's orientation;
        // these exact integer coordinates are collinear with a 3-4-5 vector.
        assert_eq!(
            finite_straight_segment_field(
                point([1.0, 2.0, 3.0]),
                point([4.0, 6.0, 8.0]),
                point([7.0, 10.0, 13.0]),
                a(1.0),
            )
            .unwrap(),
            MagneticField::default()
        );
        assert_eq!(
            finite_straight_segment_field(
                point([1.0, 2.0, 3.0]),
                point([4.0, 6.0, 8.0]),
                point([2.5, 4.0, 5.5]),
                a(1.0),
            ),
            Err(FieldError::ObservationOnWireSegment)
        );
        assert_eq!(
            finite_straight_segment_field(start, end, point([0.0, 0.0, 0.5]), a(0.0)).unwrap(),
            MagneticField::default()
        );
    }

    #[test]
    fn finite_segment_rejects_invalid_or_unrepresentable_geometry_and_field() {
        let origin = point([0.0, 0.0, 0.0]);
        assert_eq!(
            finite_straight_segment_field(origin, origin, point([1.0, 0.0, 0.0]), a(1.0)),
            Err(FieldError::InvalidSegmentLength)
        );
        assert_eq!(
            finite_straight_segment_field(
                point([-f64::MAX, 0.0, 0.0]),
                point([f64::MAX, 0.0, 0.0]),
                point([0.0, 1.0, 0.0]),
                a(1.0),
            ),
            Err(FieldError::GeometryOutOfRange("finite straight segment"))
        );
        assert_eq!(
            finite_straight_segment_field(
                point([-f64::MAX, 0.0, 0.0]),
                point([-f64::MAX, 0.0, 1.0]),
                point([f64::MAX, 1.0, 0.0]),
                a(1.0),
            ),
            Err(FieldError::GeometryOutOfRange("finite straight segment"))
        );
        assert_eq!(
            finite_straight_segment_field(
                point([0.0, 0.0, -0.5]),
                point([0.0, 0.0, 0.5]),
                point([f64::MIN_POSITIVE, 0.0, 0.0]),
                a(f64::MAX),
            ),
            Err(FieldError::FieldOutOfRange("finite straight segment"))
        );
        assert!(Meters::new(f64::NAN).is_err());
        assert!(Amps::new(f64::INFINITY).is_err());
    }

    fn add3(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
        [left[0] + right[0], left[1] + right[1], left[2] + right[2]]
    }

    fn rotate_cyclic(vector: [f64; 3]) -> [f64; 3] {
        [vector[1], vector[2], vector[0]]
    }

    fn m_t(value: f64) -> Teslas {
        Teslas::new(value).unwrap()
    }

    fn assert_field_close(actual: MagneticField, expected: MagneticField, relative_tolerance: f64) {
        let expected_components = expected.components().map(Teslas::get);
        let field_scale = norm3(expected_components).max(f64::MIN_POSITIVE);
        for (actual, expected) in actual
            .components()
            .map(Teslas::get)
            .into_iter()
            .zip(expected_components)
        {
            let tolerance = relative_tolerance * field_scale;
            assert!(
                (actual - expected).abs() <= tolerance,
                "actual={actual:.17e}, expected={expected:.17e}, tolerance={tolerance:.3e}"
            );
        }
    }

    #[test]
    fn circular_loop_axis_includes_center_and_reverses_with_current() {
        // Biot-Savart reference at the center: Bz = μ0 N I/(2R).
        let radius = 0.05;
        let turns = 20;
        let current = 2.0;
        let center_expected = 5.026_548_245_08e-4;
        let center = circular_loop_axis_field(m(radius), m(0.0), turns, a(current)).unwrap();
        assert_close(center.z.get(), center_expected);
        assert_eq!(center.x, Teslas::ZERO);
        assert_eq!(center.y, Teslas::ZERO);

        // At z=R the ratio to the center field is 1/(2√2).
        let one_radius = circular_loop_axis_field(m(radius), m(radius), turns, a(current)).unwrap();
        assert_close(one_radius.z.get(), center_expected / (2.0 * 2.0_f64.sqrt()));
        let reversed = circular_loop_axis_field(m(radius), m(0.0), turns, a(-current)).unwrap();
        assert_close(reversed.z.get(), -center_expected);
    }

    #[test]
    fn ideal_solenoid_matches_ampere_law_and_signed_axis() {
        // Ampere-law reference: B = μ0 (N/L) I for an ideal long solenoid.
        let expected = 5.026_548_245_08e-3;
        let field = ideal_long_air_core_solenoid_field(m(0.5), 1_000, a(2.0)).unwrap();
        assert_close(field.z.get(), expected);
        assert_eq!(field.x, Teslas::ZERO);
        assert_eq!(field.y, Teslas::ZERO);

        let reversed = ideal_long_air_core_solenoid_field(m(0.5), 1_000, a(-2.0)).unwrap();
        assert_close(reversed.z.get(), -expected);
    }

    #[test]
    fn zero_current_is_zero_for_each_model() {
        assert_eq!(
            infinite_straight_wire_field(m(1.0), m(-2.0), a(0.0)).unwrap(),
            MagneticField::default()
        );
        assert_eq!(
            infinite_straight_wire_field(m(0.0), m(0.0), a(0.0)).unwrap(),
            MagneticField::default()
        );
        assert_eq!(
            circular_loop_axis_field(m(0.2), m(0.0), 4, a(0.0)).unwrap(),
            MagneticField::default()
        );
        assert_eq!(
            ideal_long_air_core_solenoid_field(m(1.0), 4, a(0.0)).unwrap(),
            MagneticField::default()
        );
    }

    #[test]
    fn invalid_geometry_and_turn_counts_are_rejected() {
        assert_eq!(
            infinite_straight_wire_field(m(0.0), m(0.0), a(1.0)),
            Err(FieldError::ObservationOnWireAxis)
        );
        assert_eq!(
            circular_loop_axis_field(m(0.0), m(0.0), 1, a(1.0)),
            Err(FieldError::InvalidLoopRadius)
        );
        assert_eq!(
            circular_loop_axis_field(m(-1.0), m(0.0), 1, a(1.0)),
            Err(FieldError::InvalidLoopRadius)
        );
        assert_eq!(
            ideal_long_air_core_solenoid_field(m(0.0), 1, a(1.0)),
            Err(FieldError::InvalidSolenoidLength)
        );
        assert_eq!(
            ideal_long_air_core_solenoid_field(m(1.0), 0, a(1.0)),
            Err(FieldError::ZeroTurns)
        );
        assert_eq!(
            circular_loop_axis_field(m(1.0), m(0.0), 0, a(1.0)),
            Err(FieldError::ZeroTurns)
        );
        assert!(Meters::new(f64::INFINITY).is_err());
        assert!(Amps::new(f64::NAN).is_err());
    }

    #[test]
    fn unrepresentable_field_outputs_are_reported() {
        let huge_current = a(f64::MAX);
        let tiny_length = m(f64::MIN_POSITIVE);
        assert_eq!(
            ideal_long_air_core_solenoid_field(tiny_length, 1, huge_current),
            Err(FieldError::FieldOutOfRange("ideal long solenoid"))
        );
        assert_eq!(
            circular_loop_axis_field(tiny_length, m(0.0), 1, huge_current),
            Err(FieldError::FieldOutOfRange("circular loop"))
        );
        assert_eq!(
            infinite_straight_wire_field(tiny_length, m(0.0), huge_current),
            Err(FieldError::FieldOutOfRange("infinite straight wire"))
        );
        assert_eq!(
            infinite_straight_wire_field(m(f64::MAX), m(f64::MAX), a(1.0)),
            Err(FieldError::GeometryOutOfRange("infinite straight wire"))
        );
    }

    #[test]
    fn log_domain_fallback_preserves_representable_extreme_fields() {
        // These inputs are finite, and their final fields fit in f64, but the
        // direct current/distance intermediate overflows. The fallback uses
        // logs, so allow 2e-13 relative error for its log/exp rounding.
        let current = 1.0e308;
        let wire_expected = (VACUUM_PERMEABILITY_HENRY_PER_METER / TAU) * current / 0.01;
        let wire = infinite_straight_wire_field(m(0.01), m(0.0), a(current)).unwrap();
        assert!((wire.y.get() - wire_expected).abs() / wire_expected < 2.0e-13);

        let loop_expected = 0.5 * VACUUM_PERMEABILITY_HENRY_PER_METER * current / 0.01;
        let loop_field = circular_loop_axis_field(m(0.01), m(0.0), 1, a(current)).unwrap();
        assert!((loop_field.z.get() - loop_expected).abs() / loop_expected < 2.0e-13);

        let solenoid_expected = VACUUM_PERMEABILITY_HENRY_PER_METER * current / 0.01;
        let solenoid = ideal_long_air_core_solenoid_field(m(0.01), 1, a(current)).unwrap();
        assert!((solenoid.z.get() - solenoid_expected).abs() / solenoid_expected < 2.0e-13);
    }
}
