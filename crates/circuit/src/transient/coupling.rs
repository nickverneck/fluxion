//! Reciprocal pairwise magnetic coupling in the linear MNA path.
use super::{Inductor, LinearRlcCircuit, TransientError};
use electrocad_units::Henries;

#[derive(Clone, Copy, Debug)]
pub(super) struct Partner {
    pub index: usize,
    pub mutual: Henries,
    k: f64,
}

impl LinearRlcCircuit {
    /// Couple two existing inductors. Positive M means both positive
    /// terminals are dotted. Negative M reverses one dot. Each inductor may
    /// participate in one pair, so checking each 2×2 block suffices for the
    /// complete matrix. Ideal or numerically singular coupling is excluded.
    pub fn couple_inductors(
        &mut self,
        first: &str,
        second: &str,
        mutual: Henries,
    ) -> Result<(), TransientError> {
        let invalid = |reason| TransientError::InvalidCoupling {
            first: first.to_owned(),
            second: second.to_owned(),
            reason,
        };
        let find = |name| {
            self.inductors
                .iter()
                .position(|l| l.id == name)
                .ok_or_else(|| invalid("expected two existing inductors"))
        };
        let a = find(first)?;
        let b = find(second)?;
        if a == b || self.inductors[a].partner.is_some() || self.inductors[b].partner.is_some() {
            return Err(invalid("expected distinct unpaired inductors"));
        }
        let x = &self.inductors[a];
        let y = &self.inductors[b];
        // Divide by the square roots separately to avoid overflowing L1 L2.
        let k = (mutual.get() / x.inductance.get().sqrt()) / y.inductance.get().sqrt();
        if !k.is_finite() || k.abs() >= 1.0 - 64.0 * f64::EPSILON {
            return Err(invalid(
                "inductance matrix must be strictly positive definite",
            ));
        }
        if !pair_energy(x, y, k, x.initial_current.get(), y.initial_current.get()).is_finite() {
            return Err(TransientError::NonFiniteTotalStoredEnergy);
        }
        self.inductors[a].partner = Some(Partner {
            index: b,
            mutual,
            k,
        });
        self.inductors[b].partner = Some(Partner {
            index: a,
            mutual,
            k,
        });
        Ok(())
    }

    /// Evaluate ½ iᵀ L i, including the mutual term once per pair.
    pub(super) fn magnetic_energy(&self, current: impl Fn(&Inductor) -> f64) -> f64 {
        self.inductors
            .iter()
            .enumerate()
            .map(|(i, x)| match x.partner {
                Some(p) if p.index > i => {
                    let y = &self.inductors[p.index];
                    pair_energy(x, y, p.k, current(x), current(y))
                }
                Some(_) => 0.,
                None => super::inductor_energy(x.inductance.get(), current(x)),
            })
            .sum()
    }
}

// Factor the quadratic form to avoid subtracting nearly equal self and
// mutual energies. This is also the BE loss evaluated at Δi.
fn pair_energy(x: &Inductor, y: &Inductor, k: f64, i: f64, j: f64) -> f64 {
    let a = x.inductance.get().sqrt() * i;
    let b = y.inductance.get().sqrt() * j;
    let sum = k.mul_add(b, a);
    0.5 * sum * sum + 0.5 * (1. - k) * (1. + k) * b * b
}
