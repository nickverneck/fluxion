//! Rectangular observation points for the headless magnetic field samplers.
//! Grid spacing controls where the field is observed. It does not change the
//! path discretization or regularize a singular point on an ideal filament.

use std::fmt;

use electrocad_geometry::Point3;
use electrocad_units::Meters;

/// Limit a single grid to 24 MB of XYZ coordinates. Field frames have
/// separate storage costs that scale with the number of sampled times.
pub const MAX_GRID_POINTS: usize = 1_000_000;

/// A grid that cannot be constructed. Axis indices are 0, 1, 2 for X, Y, Z.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridError {
    EmptyAxis { axis: usize },
    NonPositiveSpacing { axis: usize },
    TooManyPoints,
    UnrepresentableCoordinate { axis: usize, index: usize },
    AllocationFailed,
}

impl fmt::Display for GridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAxis { axis } => write!(f, "grid axis {axis} requires at least one point"),
            Self::NonPositiveSpacing { axis } => {
                write!(f, "grid spacing on axis {axis} must be positive")
            }
            Self::TooManyPoints => write!(f, "grid exceeds {MAX_GRID_POINTS} points"),
            Self::UnrepresentableCoordinate { axis, index } => {
                write!(
                    f,
                    "grid axis {axis} at index {index} overflows or duplicates a coordinate"
                )
            }
            Self::AllocationFailed => write!(f, "cannot allocate grid points"),
        }
    }
}

impl std::error::Error for GridError {}

/// Construct a Cartesian observation lattice, ordered by increasing X, then
/// Y, then Z (X varies fastest). The origin is included. Each axis requires
/// a positive spacing in meters and a positive point count. A count of one
/// holds that coordinate fixed, allowing a single probe, line or plane.
///
/// Coordinates use a single rounding of origin + index × spacing. The grid
/// must contain at most [`MAX_GRID_POINTS`] distinct, finite positions.
/// Use with [`crate::sample_polyline_current_field`] or
/// [`crate::sample_quasistatic_magnetic_field_frames`].
pub fn observation_grid(
    origin: Point3,
    spacing: [Meters; 3],
    counts: [usize; 3],
) -> Result<Vec<Point3>, GridError> {
    let mut size = 1_usize;
    for axis in 0..3 {
        if counts[axis] == 0 {
            return Err(GridError::EmptyAxis { axis });
        }
        if spacing[axis].get() <= 0.0 {
            return Err(GridError::NonPositiveSpacing { axis });
        }
        size = size
            .checked_mul(counts[axis])
            .filter(|&n| n <= MAX_GRID_POINTS)
            .ok_or(GridError::TooManyPoints)?;
    }

    let start = [origin.x(), origin.y(), origin.z()];
    let coordinate = |axis: usize, index: usize| {
        let at = |i: usize| spacing[axis].get().mul_add(i as f64, start[axis].get());
        let value = at(index);
        let error = GridError::UnrepresentableCoordinate { axis, index };
        if index > 0 && value <= at(index - 1) {
            return Err(error);
        }
        Meters::new(value).map_err(|_| error)
    };

    let mut points = Vec::new();
    points
        .try_reserve_exact(size)
        .map_err(|_| GridError::AllocationFailed)?;
    for k in 0..counts[2] {
        let z = coordinate(2, k)?;
        for j in 0..counts[1] {
            let y = coordinate(1, j)?;
            for i in 0..counts[0] {
                points.push(Point3::new(coordinate(0, i)?, y, z));
            }
        }
    }
    Ok(points)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_coordinates_are_x_fastest_and_include_origin() {
        // Dyadic spacings and small integer indices give exact binary64 positions.
        let origin = Point3::from_meters(-1.0, 2.0, 3.0).unwrap();
        let spacing = [0.5, 0.25, 2.0].map(|v| Meters::new(v).unwrap());
        let grid = observation_grid(origin, spacing, [3, 2, 2]).unwrap();
        assert_eq!(grid.len(), 12);
        for (n, p) in grid.iter().enumerate() {
            assert_eq!(p.x().get(), -1.0 + 0.5 * (n % 3) as f64);
            assert_eq!(p.y().get(), 2.0 + 0.25 * ((n / 3) % 2) as f64);
            assert_eq!(p.z().get(), 3.0 + 2.0 * (n / 6) as f64);
        }
        assert_eq!(observation_grid(origin, spacing, [1; 3]).unwrap(), [origin]);
    }

    #[test]
    fn rejects_invalid_axes_and_excessive_or_overflowing_allocations() {
        let origin = Point3::from_meters(0.0, 0.0, 0.0).unwrap();
        let spacing = [Meters::new(1.0).unwrap(); 3];
        assert_eq!(
            observation_grid(origin, spacing, [1, 0, 2]),
            Err(GridError::EmptyAxis { axis: 1 })
        );
        for invalid in [Meters::ZERO, Meters::new(-1.0).unwrap()] {
            let mut bad = spacing;
            bad[2] = invalid;
            assert_eq!(
                observation_grid(origin, bad, [1; 3]),
                Err(GridError::NonPositiveSpacing { axis: 2 })
            );
        }
        for counts in [[2, usize::MAX, 1], [101, 100, 100]] {
            assert_eq!(
                observation_grid(origin, spacing, counts),
                Err(GridError::TooManyPoints)
            );
        }
    }

    #[test]
    fn rejects_overflow_and_loss_of_resolution_even_after_a_distinct_first_step() {
        // At 2^53 the spacing of binary64 doubles. The second 1 m increment
        // from 2^53−1 m rounds to the preceding point, exactly.
        let origin = Point3::from_meters(2_f64.powi(53) - 1.0, f64::MAX, 0.0).unwrap();
        let spacing = [1.0, f64::MAX, 1.0].map(|v| Meters::new(v).unwrap());
        assert_eq!(
            observation_grid(origin, spacing, [3, 1, 1]),
            Err(GridError::UnrepresentableCoordinate { axis: 0, index: 2 })
        );
        assert_eq!(
            observation_grid(origin, spacing, [1, 2, 1]),
            Err(GridError::UnrepresentableCoordinate { axis: 1, index: 1 })
        );
    }
}
