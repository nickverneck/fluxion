//! Homogeneous rectangular sheet with prescribed potential on all four
//! sides and insulating faces. The same scalar Laplace solution gives the
//! electrostatic field and the Ohmic current density for proportional drive.
//! No volume charge, spatial material variation, edge fringing or induction.
use super::{
    componentwise_backward_error, solve_sparse_lu, CircuitError, MAX_COMPONENTWISE_BACKWARD_ERROR,
};
use electrocad_units::{
    AmpsPerSquareMeter, FaradsPerMeter, Joules, Meters, Seconds, SiemensPerMeter, Volts,
    VoltsPerMeter, Watts,
};
use std::{f64::consts::TAU, fmt};

/// Coordinates are (x,y) for a planar sheet or (r,z) for an annulus.
/// The axis itself is excluded. Width is radial span in the latter case.
#[derive(Clone, Copy, Debug)]
pub enum Domain {
    Planar { thickness: Meters },
    Annular { inner_radius: Meters },
}

impl Domain {
    fn origin(self) -> f64 {
        match self {
            Self::Planar { .. } => 0.,
            Self::Annular { inner_radius } => inner_radius.get(),
        }
    }
    fn depth(self, x: f64) -> f64 {
        match self {
            Self::Planar { thickness } => thickness.get(),
            Self::Annular { inner_radius } => TAU * (inner_radius.get() + x),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    pub width: Meters,
    pub height: Meters,
    pub domain: Domain,
    pub cells: [usize; 2],
    pub permittivity: FaradsPerMeter,
    /// Zero selects a perfect dielectric.
    pub conductivity: SiemensPerMeter,
}

#[derive(Debug)]
pub enum SheetError {
    Invalid(&'static str),
    Solve(CircuitError),
    Quantity(electrocad_units::QuantityError),
}

impl fmt::Display for SheetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(s) => f.write_str(s),
            Self::Solve(e) => e.fmt(f),
            Self::Quantity(e) => e.fmt(f),
        }
    }
}
impl std::error::Error for SheetError {}
impl From<electrocad_units::QuantityError> for SheetError {
    fn from(value: electrocad_units::QuantityError) -> Self {
        Self::Quantity(value)
    }
}

#[derive(Clone, Debug)]
pub struct SheetSolution {
    sheet: Sheet,
    nodes: Vec<Volts>,
    gradient_integral: f64,
    boundary_integral: f64,
    backward_error: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct FieldCell {
    pub center: [Meters; 2],
    pub potential: Volts,
    pub electric: [VoltsPerMeter; 2],
    pub current_density: [AmpsPerSquareMeter; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct SheetInterval {
    pub boundary_work: Joules,
    pub field_change: Joules,
    pub joule_heat: Joules,
    pub end_field_energy: Joules,
    pub end_power: Watts,
    pub residual: Joules,
    pub normalized_residual: f64,
}

impl Sheet {
    /// Boundary callback receives x and y coordinates in meters. Interior
    /// unknowns use the five-point finite-volume operator. Face weights
    /// are thickness times dual face length divided by edge length.
    pub fn solve(
        self,
        boundary: impl Fn(Meters, Meters) -> Volts,
    ) -> Result<SheetSolution, SheetError> {
        let [nx, ny] = self.cells;
        if !(2..=256).contains(&nx) || !(2..=256).contains(&ny) {
            return Err(SheetError::Invalid("expected 2 to 256 cells per axis"));
        }
        let dx = self.width.get() / nx as f64;
        let dy = self.height.get() / ny as f64;
        let origin = self.domain.origin();
        // Integrate 2πr over the radial dual face for axial flux. At the
        // two boundaries the dual width halves and its centroid shifts.
        let gx = |x: usize| self.domain.depth((x as f64 + 0.5) * dx) * (dy / dx);
        let gy = |x: usize| {
            let (mid, fraction) = if x == 0 {
                (0.25, 0.5)
            } else if x == nx {
                (nx as f64 - 0.25, 0.5)
            } else {
                (x as f64, 1.)
            };
            self.domain.depth(mid * dx) * (dx / dy) * fraction
        };
        if dx <= 0.
            || dy <= 0.
            || self.domain.depth(0.) <= 0.
            || origin + dx <= origin
            || gx(0) <= 0.
            || gy(0) <= 0.
            || !(2. * (gx(nx - 1) + gy(nx - 1))).is_finite()
            || self.permittivity.get() <= 0.
            || self.conductivity.get() < 0.
        {
            return Err(SheetError::Invalid("invalid sheet geometry or material"));
        }
        let index = |x, y| y * (nx + 1) + x;
        let inner = |x: usize, y: usize| x > 0 && y > 0 && x < nx && y < ny;
        let row = |x: usize, y: usize| (y - 1) * (nx - 1) + x - 1;
        let mut nodes = vec![Volts::ZERO; (nx + 1) * (ny + 1)];
        for y in 0..=ny {
            for x in 0..=nx {
                if !inner(x, y) {
                    let px = Meters::new(
                        origin
                            + if x == nx {
                                self.width.get()
                            } else {
                                x as f64 * dx
                            },
                    )?;
                    let py = if y == ny {
                        self.height
                    } else {
                        Meters::new(y as f64 * dy)?
                    };
                    nodes[index(x, y)] = boundary(px, py);
                }
            }
        }
        let count = (nx - 1) * (ny - 1);
        let mut entries = Vec::with_capacity(5 * count);
        let mut rhs = vec![0.; count];
        for y in 1..ny {
            for x in 1..nx {
                let i = row(x, y);
                entries.push((i, i, gx(x - 1) + gx(x) + 2. * gy(x)));
                for (u, v, g) in [
                    (x - 1, y, gx(x - 1)),
                    (x + 1, y, gx(x)),
                    (x, y - 1, gy(x)),
                    (x, y + 1, gy(x)),
                ] {
                    if inner(u, v) {
                        entries.push((i, row(u, v), -g));
                    } else {
                        rhs[i] += g * nodes[index(u, v)].get();
                    }
                }
            }
        }
        if rhs.iter().any(|x| !x.is_finite()) {
            return Err(SheetError::Invalid("unrepresentable sheet excitation"));
        }
        let solution = solve_sparse_lu(count, &entries, &rhs).map_err(SheetError::Solve)?;
        let backward_error = componentwise_backward_error(count, &entries, &rhs, &solution);
        if !backward_error.is_finite() || backward_error > MAX_COMPONENTWISE_BACKWARD_ERROR {
            return Err(SheetError::Solve(CircuitError::BackwardErrorTooLarge {
                value: backward_error,
                tolerance: MAX_COMPONENTWISE_BACKWARD_ERROR,
            }));
        }
        for y in 1..ny {
            for x in 1..nx {
                nodes[index(x, y)] = Volts::new(solution[row(x, y)])?;
            }
        }
        // Integrate |grad V|² over all dual volumes. Independently measure
        // boundary power from the reactions at prescribed potential nodes.
        let mut gradient_integral = 0.;
        let mut boundary_integral = 0.;
        let mut edge = |x, y, u, v, g: f64| {
            let a = nodes[index(x, y)].get();
            let b = nodes[index(u, v)].get();
            let flux = g * (a - b);
            gradient_integral += flux * (a - b);
            if !inner(x, y) {
                boundary_integral += flux * a;
            }
            if !inner(u, v) {
                boundary_integral -= flux * b;
            }
        };
        for y in 0..=ny {
            for x in 0..=nx {
                if x < nx {
                    edge(
                        x,
                        y,
                        x + 1,
                        y,
                        if y == 0 || y == ny { gx(x) / 2. } else { gx(x) },
                    );
                }
                if y < ny {
                    edge(x, y, x, y + 1, gy(x));
                }
            }
        }
        if !gradient_integral.is_finite() || !boundary_integral.is_finite() {
            return Err(SheetError::Invalid("unrepresentable field integral"));
        }
        Ok(SheetSolution {
            sheet: self,
            nodes,
            gradient_integral,
            boundary_integral,
            backward_error,
        })
    }
}

impl SheetSolution {
    /// Potential nodes in rows from y=0, X varies fastest.
    pub fn nodes(&self) -> &[Volts] {
        &self.nodes
    }
    pub fn backward_error(&self) -> f64 {
        self.backward_error
    }

    /// Bilinear interpolation and derivatives at a cell center for the
    /// specified dimensionless boundary amplitude.
    pub fn cell(&self, x: usize, y: usize, scale: f64) -> Result<FieldCell, SheetError> {
        let [nx, ny] = self.sheet.cells;
        if x >= nx || y >= ny || !scale.is_finite() {
            return Err(SheetError::Invalid("invalid observation"));
        }
        let dx = self.sheet.width.get() / nx as f64;
        let dy = self.sheet.height.get() / ny as f64;
        let i = y * (nx + 1) + x;
        let [a, b, c, d] = [i, i + 1, i + nx + 1, i + nx + 2].map(|j| self.nodes[j].get() * scale);
        let ex = 0.5 * ((a - b) + (c - d)) / dx;
        let ey = 0.5 * ((a - c) + (b - d)) / dy;
        let sigma = self.sheet.conductivity.get();
        Ok(FieldCell {
            center: [
                Meters::new(self.sheet.domain.origin() + (x as f64 + 0.5) * dx)?,
                Meters::new((y as f64 + 0.5) * dy)?,
            ],
            potential: Volts::new(0.25 * (a + b + c + d))?,
            electric: [VoltsPerMeter::new(ex)?, VoltsPerMeter::new(ey)?],
            current_density: [
                AmpsPerSquareMeter::new(sigma * ex)?,
                AmpsPerSquareMeter::new(sigma * ey)?,
            ],
        })
    }

    /// Integrate a linear ramp between two dimensionless amplitudes.
    /// The electrode work includes both displacement and conduction.
    /// Heat leaves the isothermal domain. There is no thermal storage.
    pub fn ramp(&self, from: f64, to: f64, dt: Seconds) -> Result<SheetInterval, SheetError> {
        if dt.get() <= 0. || !from.is_finite() || !to.is_finite() {
            return Err(SheetError::Invalid(
                "expected finite amplitudes and positive duration",
            ));
        }
        let eps = self.sheet.permittivity.get();
        let sigma = self.sheet.conductivity.get();
        let integrated_sigma = sigma * dt.get() * (from * from + from * to + to * to) / 3.;
        let displacement = 0.5 * eps * (to - from) * (to + from);
        let work = self.boundary_integral * (integrated_sigma + displacement);
        let heat = self.gradient_integral * integrated_sigma;
        let stored = self.gradient_integral * displacement;
        let residual = work - heat - stored;
        let scale = work.abs() + heat.abs() + stored.abs();
        if !scale.is_finite() {
            return Err(SheetError::Invalid("nonfinite sheet energy"));
        }
        Ok(SheetInterval {
            boundary_work: Joules::new(work)?,
            field_change: Joules::new(stored)?,
            joule_heat: Joules::new(heat)?,
            end_field_energy: Joules::new(0.5 * eps * self.gradient_integral * to * to)?,
            end_power: Watts::new(sigma * self.gradient_integral * to * to)?,
            residual: Joules::new(residual)?,
            normalized_residual: if scale == 0. {
                0.
            } else {
                residual.abs() / scale
            },
        })
    }
}
