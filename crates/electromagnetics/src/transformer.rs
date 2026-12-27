//! Linear two-winding equivalent circuit. A uniform reluctance path links
//! both windings. Leakage inductances are independent measured or assumed
//! inputs. No gap fringing, hysteresis, saturation or eddy-current model.
use crate::VACUUM_PERMEABILITY_HENRY_PER_METER as MU;
use electrocad_simulation::{Material, WireConfig};
use electrocad_units::{Amps, Henries, Meters, SquareMeters, Webers};

#[derive(Clone, Copy, Debug)]
pub struct LinearCore {
    pub area: SquareMeters,
    pub path: Meters,
    /// Constant effective relative permeability in the intended linear regime.
    pub relative_permeability: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Winding {
    pub turns: u32,
    pub mean_turn_length: Meters,
    pub material: Material,
    pub awg: u8,
    pub leakage: Henries,
}

/// Both positive winding currents enter dotted terminals. The resulting
/// pair can be used directly with LinearRlcCircuit::couple_inductors.
#[derive(Clone, Copy, Debug)]
pub struct TransformerEquivalent {
    pub wires: [WireConfig; 2],
    pub self_inductances: [Henries; 2],
    pub mutual: Henries,
    turns: [f64; 2],
    permeance: f64,
}

impl LinearCore {
    pub fn equivalent(self, windings: [Winding; 2]) -> Result<TransformerEquivalent, &'static str> {
        if !(self.area.get() > 0. && self.path.get() > 0. && self.relative_permeability > 0.) {
            return Err("expected positive core area, path length and permeability");
        }
        let permeance = MU * self.relative_permeability * self.area.get() / self.path.get();
        let turns = windings.map(|w| f64::from(w.turns));
        let wire = |w: Winding| {
            if w.turns == 0 || w.mean_turn_length.get() <= 0. || w.leakage.get() < 0. || w.awg > 40
            {
                return Err(
                    "expected turns, positive mean turn length, AWG 0-40 and nonnegative leakage",
                );
            }
            let length = Meters::new(f64::from(w.turns) * w.mean_turn_length.get())
                .map_err(|_| "winding length overflow")?;
            Ok(WireConfig::from_awg(w.material, w.awg, length))
        };
        let wires = [wire(windings[0])?, wire(windings[1])?];
        let inductance = |i: usize| {
            Henries::new(permeance * turns[i].powi(2) + windings[i].leakage.get())
                .map_err(|_| "invalid self inductance")
        };
        let self_inductances = [inductance(0)?, inductance(1)?];
        let mutual = Henries::new(permeance * turns[0] * turns[1])
            .map_err(|_| "invalid mutual inductance")?;
        let k = mutual.get() / self_inductances[0].get().sqrt() / self_inductances[1].get().sqrt();
        if !(k > 0. && k < 1. - 64. * f64::EPSILON) {
            return Err("expected finite coupling and resolvable positive leakage");
        }
        Ok(TransformerEquivalent {
            wires,
            self_inductances,
            mutual,
            turns,
            permeance,
        })
    }
}

impl TransformerEquivalent {
    /// Net magnetomotive force divided by the primary turn count.
    pub fn magnetizing_current(
        &self,
        i: [Amps; 2],
    ) -> Result<Amps, electrocad_units::QuantityError> {
        Amps::new(i[0].get() + i[1].get() * self.turns[1] / self.turns[0])
    }

    /// Common core flux, excluding leakage.
    pub fn flux(&self, i: [Amps; 2]) -> Result<Webers, electrocad_units::QuantityError> {
        Webers::new(self.permeance * self.turns[0] * self.magnetizing_current(i)?.get())
    }
}
