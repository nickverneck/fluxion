//! Headless, SI-valued geometry primitives for ElectroCAD.
//!
//! Coordinates and measured lengths use [`Meters`] and `f64`. The crate only
//! provides points and finite straight-segment polylines. It does not define
//! project entities, conductor routes, materials, persistence, meshes, CAD
//! solids, or rendering. In particular, callers must not interpret these
//! primitives as a physical design until a project schema assigns them that
//! meaning.

use std::fmt;

use electrocad_units::{Meters, QuantityError};

/// A point in three-dimensional SI space.
///
/// Coordinates may be positive, negative, or zero. Each coordinate is a
/// finite [`Meters`] value; non-finite raw values are rejected by
/// [`Point3::from_meters`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point3 {
    x: Meters,
    y: Meters,
    z: Meters,
}

impl Point3 {
    /// Creates a point from already validated SI coordinates.
    pub const fn new(x: Meters, y: Meters, z: Meters) -> Self {
        Self { x, y, z }
    }

    /// Creates a point from raw SI coordinate values, rejecting NaN and
    /// infinities.
    pub fn from_meters(x: f64, y: f64, z: f64) -> Result<Self, GeometryError> {
        Ok(Self::new(
            Meters::new(x).map_err(GeometryError::InvalidCoordinate)?,
            Meters::new(y).map_err(GeometryError::InvalidCoordinate)?,
            Meters::new(z).map_err(GeometryError::InvalidCoordinate)?,
        ))
    }

    pub const fn x(self) -> Meters {
        self.x
    }

    pub const fn y(self) -> Meters {
        self.y
    }

    pub const fn z(self) -> Meters {
        self.z
    }

    /// Returns the straight-line distance to `other` in SI meters.
    ///
    /// The hypot chain avoids unnecessary intermediate overflow. A
    /// coordinate subtraction or resulting distance that cannot be
    /// represented by `f64` is reported rather than silently returning an
    /// infinite length.
    pub fn distance_to(self, other: Self) -> Result<Meters, GeometryError> {
        let dx = other.x.get() - self.x.get();
        let dy = other.y.get() - self.y.get();
        let dz = other.z.get() - self.z.get();
        let distance = dx.hypot(dy).hypot(dz);
        if !dx.is_finite() || !dy.is_finite() || !dz.is_finite() || !distance.is_finite() {
            return Err(GeometryError::UnrepresentableDistance);
        }
        Meters::new(distance).map_err(|_| GeometryError::UnrepresentableDistance)
    }
}

/// An ordered chain of finite, straight segments in SI space.
///
/// Construction rejects empty/one-point paths, adjacent duplicate points,
/// unrepresentable segment distances, and an unrepresentable accumulated
/// length. Segment and total lengths are computed in `f64`; no curve fitting,
/// mesh generation, or physical conductor effects are implied.
#[derive(Clone, Debug, PartialEq)]
pub struct Polyline3 {
    points: Vec<Point3>,
    total_length: Meters,
}

impl Polyline3 {
    /// Creates a polyline and measures its straight segments.
    pub fn new(points: impl Into<Vec<Point3>>) -> Result<Self, GeometryError> {
        let points = points.into();
        if points.len() < 2 {
            return Err(GeometryError::TooFewPoints {
                actual: points.len(),
            });
        }

        let mut total_length_m = 0.0;
        for (segment_index, pair) in points.windows(2).enumerate() {
            let segment_length_m = pair[0].distance_to(pair[1])?.get();
            if segment_length_m == 0.0 {
                return Err(GeometryError::ZeroLengthSegment { segment_index });
            }

            total_length_m += segment_length_m;
            if !total_length_m.is_finite() {
                return Err(GeometryError::UnrepresentableTotalLength);
            }
        }

        let total_length =
            Meters::new(total_length_m).map_err(|_| GeometryError::UnrepresentableTotalLength)?;
        Ok(Self {
            points,
            total_length,
        })
    }

    /// Vertices in path order.
    pub fn points(&self) -> &[Point3] {
        &self.points
    }

    /// Number of straight segments (`points().len() - 1`).
    pub fn segment_count(&self) -> usize {
        self.points.len() - 1
    }

    /// Sum of the straight segment lengths in SI meters.
    pub const fn total_length(&self) -> Meters {
        self.total_length
    }
}

/// Invalid coordinates or unrepresentable geometric measurements.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GeometryError {
    InvalidCoordinate(QuantityError),
    TooFewPoints { actual: usize },
    ZeroLengthSegment { segment_index: usize },
    UnrepresentableDistance,
    UnrepresentableTotalLength,
}

impl fmt::Display for GeometryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCoordinate(error) => write!(f, "invalid point coordinate: {error}"),
            Self::TooFewPoints { actual } => {
                write!(f, "a 3D polyline needs at least two points, got {actual}")
            }
            Self::ZeroLengthSegment { segment_index } => {
                write!(f, "3D polyline segment {segment_index} has zero length")
            }
            Self::UnrepresentableDistance => {
                write!(f, "3D point distance is not representable as a finite f64")
            }
            Self::UnrepresentableTotalLength => {
                write!(
                    f,
                    "3D polyline total length is not representable as a finite f64"
                )
            }
        }
    }
}

impl std::error::Error for GeometryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidCoordinate(error) => Some(error),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f64, y: f64, z: f64) -> Point3 {
        Point3::from_meters(x, y, z).unwrap()
    }

    fn close(actual: f64, expected: f64) {
        let tolerance = 8.0 * f64::EPSILON * expected.abs().max(1.0);
        assert!(
            (actual - expected).abs() <= tolerance,
            "actual {actual}, expected {expected}, tolerance {tolerance}"
        );
    }

    #[test]
    fn three_four_twelve_segment_matches_thirteen_meter_reference() {
        let distance = point(0.0, 0.0, 0.0)
            .distance_to(point(3.0, 4.0, 12.0))
            .unwrap();

        // Euclidean distance: sqrt(3² + 4² + 12²) = 13 m. The tolerance is
        // eight f64 epsilons to allow the rounded hypot operations.
        close(distance.get(), 13.0);
    }

    #[test]
    fn polyline_sums_independent_segment_reference_lengths() {
        let path = Polyline3::new(vec![
            point(0.0, 0.0, 0.0),
            point(3.0, 4.0, 0.0),
            point(3.0, 4.0, 12.0),
        ])
        .unwrap();

        // The two segment lengths are 5 m and 12 m, hence 17 m total.
        assert_eq!(path.segment_count(), 2);
        close(path.total_length().get(), 17.0);
    }

    #[test]
    fn distance_is_translation_and_rotation_invariant() {
        let origin = point(0.0, 0.0, 0.0);
        let endpoint = point(3.0, 4.0, 12.0);
        let reference = origin.distance_to(endpoint).unwrap().get();

        // Translation by (100, -50, 7) m preserves the displacement.
        let translated = point(100.0, -50.0, 7.0)
            .distance_to(point(103.0, -46.0, 19.0))
            .unwrap()
            .get();
        // A 90-degree z rotation maps (3, 4, 12) to (-4, 3, 12).
        let rotated = origin.distance_to(point(-4.0, 3.0, 12.0)).unwrap().get();

        close(translated, reference);
        close(rotated, reference);
    }

    #[test]
    fn negative_coordinates_are_valid_and_measure_positive_distance() {
        let start = point(-3.0, -4.0, -12.0);
        let end = point(0.0, 0.0, 0.0);

        assert_eq!(start.x().get(), -3.0);
        close(start.distance_to(end).unwrap().get(), 13.0);
    }

    #[test]
    fn polyline_requires_at_least_two_points() {
        assert_eq!(
            Polyline3::new(Vec::new()).unwrap_err(),
            GeometryError::TooFewPoints { actual: 0 }
        );
        assert_eq!(
            Polyline3::new(vec![point(1.0, 2.0, 3.0)]).unwrap_err(),
            GeometryError::TooFewPoints { actual: 1 }
        );
    }

    #[test]
    fn polyline_rejects_repeated_consecutive_points() {
        let repeated = point(1.0, 2.0, 3.0);
        assert_eq!(
            Polyline3::new(vec![point(0.0, 0.0, 0.0), repeated, repeated]).unwrap_err(),
            GeometryError::ZeroLengthSegment { segment_index: 1 }
        );
    }

    #[test]
    fn point_distance_rejects_overflowing_coordinate_subtraction() {
        assert_eq!(
            point(-f64::MAX, 0.0, 0.0)
                .distance_to(point(f64::MAX, 0.0, 0.0))
                .unwrap_err(),
            GeometryError::UnrepresentableDistance
        );
    }

    #[test]
    fn polyline_rejects_unrepresentable_segment_length() {
        assert_eq!(
            Polyline3::new(vec![
                point(0.0, 0.0, 0.0),
                point(f64::MAX, f64::MAX, f64::MAX),
            ])
            .unwrap_err(),
            GeometryError::UnrepresentableDistance
        );
    }

    #[test]
    fn polyline_rejects_overflowing_total_length() {
        assert_eq!(
            Polyline3::new(vec![
                point(0.0, 0.0, 0.0),
                point(1.0e308, 0.0, 0.0),
                point(1.0e308, 1.0e308, 0.0),
            ])
            .unwrap_err(),
            GeometryError::UnrepresentableTotalLength
        );
    }

    #[test]
    fn point_rejects_non_finite_raw_coordinate() {
        assert!(matches!(
            Point3::from_meters(f64::NAN, 0.0, 0.0),
            Err(GeometryError::InvalidCoordinate(_))
        ));
    }
}
