//! Single-turn, coaxial air-core loops. Uniform current, round bare wire,
//! no leads. See docs/experiments.md for the thin-wire reference and limits.
use crate::VACUUM_PERMEABILITY_HENRY_PER_METER as MU;
use electrocad_geometry::{winding::circular_loop, Point3};
use electrocad_units::{Henries, Meters};
use std::f64::consts::PI;

/// Plane perpendicular to +Z. Both positive currents are counterclockwise
/// viewed from +Z. Use the negative mutual value to reverse one winding.
#[derive(Debug, Clone, Copy)]
pub struct RoundLoop {
    pub z: Meters,
    pub radius: Meters,
    pub wire_radius: Meters,
}

impl RoundLoop {
    /// Thin-wire approximation including low-frequency internal inductance.
    /// The 5% radius limit is a model guard, not an error guarantee.
    pub fn self_inductance(self) -> Result<Henries, &'static str> {
        let (r, a) = (self.radius.get(), self.wire_radius.get());
        if r <= 0. || a <= 0. || a > 0.05 * r {
            return Err("expected 0 < wire radius <= 5% of loop radius");
        }
        let l = MU * r * ((8. * (r / a)).ln() - 1.75);
        if !l.is_finite() || l <= 0. {
            return Err("unrepresentable self inductance");
        }
        Henries::new(l).map_err(|_| "invalid loop inductance")
    }

    /// Neumann integral with midpoint quadrature on inscribed chords.
    /// The polygons have a common angular origin and subdivision count,
    /// so every row of the double sum is a cyclic shift of the first.
    /// Refine segments until changes are small compared to the desired
    /// tolerance. A coarse grid can badly under-resolve a narrow gap.
    pub fn mutual_inductance(self, other: Self, segments: usize) -> Result<Henries, &'static str> {
        let l1 = self.self_inductance()?.get();
        let l2 = other.self_inductance()?.get();
        let gap = (self.z.get() - other.z.get()).abs();
        if !gap.is_finite() || gap <= self.wire_radius.get() + other.wire_radius.get() {
            return Err("loop planes must be separated by more than the combined wire radii");
        }
        let path = |l: Self| {
            circular_loop(
                Point3::new(Meters::ZERO, Meters::ZERO, l.z),
                l.radius,
                segments,
            )
            .map_err(|_| "invalid loop discretization")
        };
        let first = path(self)?;
        let second = path(other)?;
        let chord = |p: &[Point3]| {
            let dx = p[1].x().get() - p[0].x().get();
            let dy = p[1].y().get() - p[0].y().get();
            (dx, dy, p[0].x().get() + 0.5 * dx, p[0].y().get() + 0.5 * dy)
        };
        let (dx, dy, x, y) = chord(first.points());
        let mut sum = 0.;
        let mut correction = 0.;
        for p in second.points().windows(2) {
            let (ex, ey, u, v) = chord(p);
            let distance = (x - u).hypot(y - v).hypot(gap);
            // Compensate cancellation between opposite sides of the loop.
            let term = (dx * ex + dy * ey) / distance - correction;
            let next = sum + term;
            correction = (next - sum) - term;
            sum = next;
        }
        let mutual = MU / (4. * PI) * segments as f64 * sum;
        if !(mutual > 0. && mutual < l1.sqrt() * l2.sqrt()) {
            return Err("unresolved or nonpassive coupling, check spacing and refine the loops");
        }
        Henries::new(mutual).map_err(|_| "unrepresentable mutual inductance")
    }
}
