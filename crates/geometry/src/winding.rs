//! Inscribed straight-segment winding centerlines in SI meters. Length and
//! field calculations use the same chords. Refine the angular subdivision
//! to approach a smooth wire. No leads, wire thickness or clearance model.

use std::{f64::consts::TAU, fmt};

use super::{GeometryError, Meters, Point3, Polyline3};

/// Bounds a single generated polyline to about 24 MB of vertex data.
pub const MAX_WINDING_SEGMENTS: usize = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindingError {
    InvalidRadius,
    InvalidPitch,
    ZeroTurns,
    TooFewSegmentsPerTurn,
    TooManySegments,
    AllocationFailed,
    UnresolvedVertex,
    Geometry(GeometryError),
}

impl fmt::Display for WindingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRadius => f.write_str("winding radius must be positive"),
            Self::InvalidPitch => f.write_str("helical pitch must be positive"),
            Self::ZeroTurns => f.write_str("a winding needs at least one turn"),
            Self::TooFewSegmentsPerTurn => f.write_str("each turn needs at least three segments"),
            Self::TooManySegments => write!(f, "winding exceeds {MAX_WINDING_SEGMENTS} segments"),
            Self::AllocationFailed => f.write_str("unable to allocate winding vertices"),
            Self::UnresolvedVertex => {
                f.write_str("coordinate precision cannot resolve the winding")
            }
            Self::Geometry(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for WindingError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Geometry(error) => Some(error),
            _ => None,
        }
    }
}

/// One closed XY loop starting at center + (radius, 0, 0), counterclockwise
/// viewed from +Z. Requires positive radius and between three and
/// [`MAX_WINDING_SEGMENTS`] chords. The repeated first vertex closes the path.
pub fn circular_loop(
    center: Point3,
    radius: Meters,
    segments: usize,
) -> Result<Polyline3, WindingError> {
    winding(center, radius, Meters::ZERO, 1, segments)
}

/// An open helix starting at base_center + (radius, 0, 0), counterclockwise
/// viewed from +Z. Pitch is the positive axial rise per turn in meters.
/// Requires positive radius, at least one turn and at least three segments
/// per turn, bounded in total by [`MAX_WINDING_SEGMENTS`].
pub fn helical_coil(
    base_center: Point3,
    radius: Meters,
    pitch: Meters,
    turns: usize,
    segments_per_turn: usize,
) -> Result<Polyline3, WindingError> {
    if pitch.get() <= 0.0 {
        return Err(WindingError::InvalidPitch);
    }
    winding(base_center, radius, pitch, turns, segments_per_turn)
}

fn winding(
    center: Point3,
    radius: Meters,
    pitch: Meters,
    turns: usize,
    n: usize,
) -> Result<Polyline3, WindingError> {
    if radius.get() <= 0.0 {
        return Err(WindingError::InvalidRadius);
    }
    if turns == 0 {
        return Err(WindingError::ZeroTurns);
    }
    if n < 3 {
        return Err(WindingError::TooFewSegmentsPerTurn);
    }
    let segments = turns
        .checked_mul(n)
        .filter(|&count| count <= MAX_WINDING_SEGMENTS)
        .ok_or(WindingError::TooManySegments)?;
    let mut points = Vec::<Point3>::new();
    points
        .try_reserve_exact(segments + 1)
        .map_err(|_| WindingError::AllocationFailed)?;

    for i in 0..=segments {
        // Reuse identical phases on every turn, including the exact seam.
        let phase = i % n;
        let (sin, cos) = match 4 * phase {
            0 => (0.0, 1.0),
            q if q == n => (1.0, 0.0),
            q if q == 2 * n => (0.0, -1.0),
            q if q == 3 * n => (-1.0, 0.0),
            _ => (TAU * phase as f64 / n as f64).sin_cos(),
        };
        let point = Point3::from_meters(
            radius.get().mul_add(cos, center.x().get()),
            radius.get().mul_add(sin, center.y().get()),
            pitch.get().mul_add(i as f64 / n as f64, center.z().get()),
        )
        .map_err(WindingError::Geometry)?;
        // A finite 3D segment may still have lost its radius or axial rise
        // when a small winding is translated to large world coordinates.
        if (cos != 0.0 && point.x() == center.x())
            || (sin != 0.0 && point.y() == center.y())
            || points.last().is_some_and(|prev| {
                (point.x() == prev.x() && point.y() == prev.y())
                    || (pitch.get() > 0.0 && point.z() <= prev.z())
            })
        {
            return Err(WindingError::UnresolvedVertex);
        }
        points.push(point);
    }
    Polyline3::new(points).map_err(WindingError::Geometry)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(value: f64) -> Meters {
        Meters::new(value).unwrap()
    }

    #[test]
    fn translated_square_loop_closes_exactly_and_runs_counterclockwise() {
        // Exact binary cardinal vertices. Each of the four chords of a
        // unit-radius square has length sqrt(2). Allow hypot and sum rounding.
        let center = Point3::from_meters(2.0, -3.0, 4.0).unwrap();
        let path = circular_loop(center, m(1.0), 4).unwrap();
        for (point, (x, y)) in path.points().iter().zip([
            (3.0, -3.0),
            (2.0, -2.0),
            (1.0, -3.0),
            (2.0, -4.0),
            (3.0, -3.0),
        ]) {
            assert_eq!(*point, Point3::from_meters(x, y, 4.0).unwrap());
        }
        assert_eq!(path.segment_count(), 4);
        let expected = 4.0 * 2.0_f64.sqrt();
        assert!((path.total_length().get() - expected).abs() < 8.0 * f64::EPSILON * expected);
    }

    #[test]
    fn helical_length_converges_to_smooth_arc_under_refinement() {
        // Unrolling a cylinder gives the exact smooth length. Chord errors
        // scale as n^-2. Allow 1% around the asymptotic ratio for finite n.
        let base = Point3::from_meters(0.0, 0.0, -0.5).unwrap();
        let exact = 3.0 * TAU.hypot(0.25);
        let error = |n| {
            let path = helical_coil(base, m(1.0), m(0.25), 3, n).unwrap();
            assert_eq!(path.segment_count(), 3 * n);
            for turn in 0..=3 {
                let z = -0.5 + turn as f64 * 0.25;
                assert_eq!(
                    path.points()[turn * n],
                    Point3::from_meters(1.0, 0.0, z).unwrap()
                );
            }
            let error = exact - path.total_length().get();
            assert!(error > 0.0);
            error
        };
        assert!((error(32) / error(64) - 4.0).abs() < 0.04);
    }

    #[test]
    fn invalid_dimensions_counts_and_unresolvable_vertices_are_rejected() {
        let origin = Point3::from_meters(0.0, 0.0, 0.0).unwrap();
        for bad in [m(0.0), m(-1.0)] {
            assert_eq!(
                circular_loop(origin, bad, 8),
                Err(WindingError::InvalidRadius)
            );
            assert_eq!(
                helical_coil(origin, m(1.0), bad, 1, 8),
                Err(WindingError::InvalidPitch)
            );
        }
        assert_eq!(
            circular_loop(origin, m(1.0), 2),
            Err(WindingError::TooFewSegmentsPerTurn)
        );
        assert_eq!(
            helical_coil(origin, m(1.0), m(1.0), 0, 4),
            Err(WindingError::ZeroTurns)
        );
        assert_eq!(
            helical_coil(origin, m(1.0), m(1.0), usize::MAX, 4),
            Err(WindingError::TooManySegments)
        );
        assert_eq!(
            circular_loop(origin, m(1.0), MAX_WINDING_SEGMENTS + 1),
            Err(WindingError::TooManySegments)
        );
        let far = Point3::from_meters(0.0, 0.0, 1e30).unwrap();
        assert_eq!(
            helical_coil(far, m(1.0), m(1.0), 1, 4),
            Err(WindingError::UnresolvedVertex)
        );
        let far_y = Point3::from_meters(0.0, 1e30, 0.0).unwrap();
        assert_eq!(
            circular_loop(far_y, m(1.0), 3),
            Err(WindingError::UnresolvedVertex)
        );
        assert!(matches!(
            helical_coil(origin, m(1.0), m(f64::MAX), 2, 4),
            Err(WindingError::Geometry(GeometryError::InvalidCoordinate(_)))
        ));
        assert!(matches!(
            circular_loop(origin, m(f64::MAX / 3.0), 4),
            Err(WindingError::Geometry(
                GeometryError::UnrepresentableTotalLength
            ))
        ));
    }
}
