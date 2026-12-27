//! Headless DC circuit analysis using modified nodal analysis (MNA).
//!
//! The DC solver supports ideal independent voltage and current sources,
//! positive resistors, a fixed-temperature Shockley diode with optional
//! lumped series resistance, and an explicit ground reference. The isolated
//! transient module adds fixed and locally error-controlled backward-Euler
//! RC/RL/RLC analysis for linear elements plus a separate, bounded fixed-
//! temperature Shockley-diode transient path. Neither path is a general DAE
//! solver or SPICE netlist implementation.

pub mod sheet;
mod transient;

pub use transient::{
    AdaptiveBackwardEulerOptions, LinearRcCircuit, LinearRlcCircuit,
    PiecewiseLinearCurrentWaveform, PiecewiseLinearVoltageWaveform, ResistanceSwitch,
    ShockleyRlcCircuit, TransientEnergyBalance, TransientError, TransientSample,
};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use electrocad_units::{Amps, Kelvins, Ohms, Volts};
use faer::col::Col;
use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};

/// Maximum accepted componentwise backward error for the assembled system.
/// The dimensionless per-equation check prevents a large-scale row from hiding
/// an inaccurate smaller row. Poorly conditioned systems may still have a
/// small backward error.
pub const MAX_COMPONENTWISE_BACKWARD_ERROR: f64 = 1.0e-12;

type MnaEntries = Vec<(usize, usize, f64)>;
type MnaSystem = (MnaEntries, Vec<f64>);

/// Physical equation unit for a row of an original MNA system.
///
/// Row kinds must be supplied in the original, unpermuted matrix order. KCL
/// equations are measured in amperes; ideal voltage constraints are measured
/// in volts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MnaResidualRowKind {
    /// Kirchhoff current law at a node.
    Kcl,
    /// An ideal voltage-source or other ideal voltage equation.
    VoltageConstraint,
}

/// Explicit absolute and relative tolerances for an opt-in MNA residual
/// diagnostic.
///
/// This type has no default values. The absolute limits are in the equation
/// units, and `relative` is dimensionless and constrained to `[0, 1]`. These
/// tolerances do not alter the circuit solver's componentwise backward-error
/// acceptance policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MnaResidualTolerances {
    kcl_absolute: Amps,
    voltage_constraint_absolute: Volts,
    relative: f64,
}

impl MnaResidualTolerances {
    /// Creates an explicit opt-in residual policy.
    pub fn new(
        kcl_absolute: Amps,
        voltage_constraint_absolute: Volts,
        relative: f64,
    ) -> Result<Self, MnaResidualDiagnosticError> {
        for (name, value) in [
            ("kcl_absolute", kcl_absolute.get()),
            (
                "voltage_constraint_absolute",
                voltage_constraint_absolute.get(),
            ),
            ("relative", relative),
        ] {
            if !value.is_finite() || value < 0.0 {
                return Err(MnaResidualDiagnosticError::InvalidTolerance { name, value });
            }
        }
        if relative > 1.0 {
            return Err(MnaResidualDiagnosticError::InvalidTolerance {
                name: "relative",
                value: relative,
            });
        }
        Ok(Self {
            kcl_absolute,
            voltage_constraint_absolute,
            relative,
        })
    }

    /// Absolute tolerance applied to KCL residuals, in amperes.
    pub const fn kcl_absolute(self) -> Amps {
        self.kcl_absolute
    }

    /// Absolute tolerance applied to voltage-constraint residuals, in volts.
    pub const fn voltage_constraint_absolute(self) -> Volts {
        self.voltage_constraint_absolute
    }

    /// Dimensionless relative tolerance.
    pub const fn relative(self) -> f64 {
        self.relative
    }

    const fn absolute_for(self, kind: MnaResidualRowKind) -> f64 {
        match kind {
            MnaResidualRowKind::Kcl => self.kcl_absolute.get(),
            MnaResidualRowKind::VoltageConstraint => self.voltage_constraint_absolute.get(),
        }
    }
}

/// A signed or nonnegative MNA residual quantity with its physical unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MnaResidualValue {
    /// A current residual, scale, or tolerance in amperes.
    Amps(Amps),
    /// A voltage residual, scale, or tolerance in volts.
    Volts(Volts),
}

impl MnaResidualValue {
    fn from_si(
        kind: MnaResidualRowKind,
        value: f64,
        row: usize,
        operation: &'static str,
    ) -> Result<Self, MnaResidualDiagnosticError> {
        match kind {
            MnaResidualRowKind::Kcl => Amps::new(value)
                .map(Self::Amps)
                .map_err(|_| MnaResidualDiagnosticError::NonFiniteArithmetic { row, operation }),
            MnaResidualRowKind::VoltageConstraint => Volts::new(value)
                .map(Self::Volts)
                .map_err(|_| MnaResidualDiagnosticError::NonFiniteArithmetic { row, operation }),
        }
    }

    /// Returns the numeric value in SI units.
    pub const fn get(self) -> f64 {
        match self {
            Self::Amps(value) => value.get(),
            Self::Volts(value) => value.get(),
        }
    }
}

/// Residual metrics for one original MNA row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MnaResidualRowAssessment {
    /// Zero-based row index in the original, unpermuted MNA matrix.
    pub row: usize,
    /// Unit family for this equation.
    pub kind: MnaResidualRowKind,
    /// Signed residual using the convention `b - A*x`.
    pub residual: MnaResidualValue,
    /// Componentwise scale `|b| + Σ|A_ij*x_j|` for this row.
    pub scale: MnaResidualValue,
    /// Configured bound `absolute(kind) + relative*scale` for this row.
    pub allowed_residual: MnaResidualValue,
    /// Standard dimensionless componentwise backward error for this row.
    pub componentwise_backward_error: f64,
    /// Whether this row meets the explicitly configured mixed tolerance.
    pub mixed_tolerance_passed: bool,
}

/// Per-row residual diagnostic for an original MNA system.
///
/// The componentwise backward error and the mixed absolute/relative result are
/// separate. A mixed-tolerance pass does not change or override eta, nor does
/// it affect solver status.
#[derive(Clone, Debug, PartialEq)]
pub struct MnaResidualAssessment {
    /// Assessments in the original matrix row order.
    pub rows: Vec<MnaResidualRowAssessment>,
    /// Maximum dimensionless componentwise backward error across all rows.
    pub maximum_componentwise_backward_error: f64,
    /// Whether every row met the explicitly configured mixed tolerance.
    pub mixed_tolerances_passed: bool,
}

/// Invalid inputs or non-finite arithmetic in an opt-in MNA residual
/// diagnostic.
#[derive(Clone, Debug, PartialEq)]
pub enum MnaResidualDiagnosticError {
    /// Input vectors do not have the same matrix order.
    DimensionMismatch {
        input: &'static str,
        expected: usize,
        actual: usize,
    },
    /// An absolute or relative tolerance is outside its accepted domain.
    InvalidTolerance { name: &'static str, value: f64 },
    /// A sparse entry refers to a row or column outside the matrix order.
    EntryOutOfBounds {
        entry: usize,
        row: usize,
        column: usize,
        dimension: usize,
    },
    /// A matrix, right-hand side, or solution value is not finite.
    NonFiniteInput { input: &'static str, index: usize },
    /// Intermediate residual arithmetic overflowed or became non-finite.
    NonFiniteArithmetic { row: usize, operation: &'static str },
}

impl fmt::Display for MnaResidualDiagnosticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DimensionMismatch {
                input,
                expected,
                actual,
            } => write!(
                f,
                "MNA residual {input} length {actual} does not match matrix order {expected}"
            ),
            Self::InvalidTolerance { name, value } => {
                write!(f, "MNA residual tolerance {name} is invalid: {value}")
            }
            Self::EntryOutOfBounds {
                entry,
                row,
                column,
                dimension,
            } => write!(
                f,
                "MNA residual matrix entry {entry} at ({row}, {column}) is outside order {dimension}"
            ),
            Self::NonFiniteInput { input, index } => {
                write!(f, "MNA residual {input} at index {index} is not finite")
            }
            Self::NonFiniteArithmetic { row, operation } => write!(
                f,
                "MNA residual arithmetic was non-finite during {operation} in row {row}"
            ),
        }
    }
}

impl std::error::Error for MnaResidualDiagnosticError {}

/// Evaluates caller-supplied rowwise residual tolerances on an original MNA
/// system.
///
/// Matrix entries and row kinds must be in the original equation order before
/// any backend pivoting or permutation. The right-hand side and matrix values
/// are SI: KCL rows are in amperes and voltage-constraint rows are in volts.
/// The policy is an opt-in diagnostic only; it does not alter solver
/// acceptance or the reported componentwise backward error.
pub fn evaluate_mna_residuals(
    entries: &[(usize, usize, f64)],
    rhs: &[f64],
    solution: &[f64],
    row_kinds: &[MnaResidualRowKind],
    tolerances: MnaResidualTolerances,
) -> Result<MnaResidualAssessment, MnaResidualDiagnosticError> {
    let dimension = rhs.len();
    if solution.len() != dimension {
        return Err(MnaResidualDiagnosticError::DimensionMismatch {
            input: "solution",
            expected: dimension,
            actual: solution.len(),
        });
    }
    if row_kinds.len() != dimension {
        return Err(MnaResidualDiagnosticError::DimensionMismatch {
            input: "row-kind",
            expected: dimension,
            actual: row_kinds.len(),
        });
    }

    let mut rows = Vec::with_capacity(dimension);
    let mut maximum_componentwise_backward_error = 0.0_f64;
    let mut mixed_tolerances_passed = true;
    visit_mna_residual_rows::<true>(dimension, entries, rhs, solution, |row, residual, scale| {
        let kind = row_kinds[row];
        let denominator = scale;
        let componentwise_backward_error = if denominator == 0.0 {
            if residual == 0.0 {
                0.0
            } else {
                f64::INFINITY
            }
        } else {
            residual.abs() / denominator
        };
        let relative_bound = tolerances.relative * scale;
        if !componentwise_backward_error.is_finite() || !relative_bound.is_finite() {
            return Err(MnaResidualDiagnosticError::NonFiniteArithmetic {
                row,
                operation: "residual bound",
            });
        }
        let absolute_bound = tolerances.absolute_for(kind);
        let allowed_residual = absolute_bound + relative_bound;
        if !allowed_residual.is_finite() {
            return Err(MnaResidualDiagnosticError::NonFiniteArithmetic {
                row,
                operation: "absolute-plus-relative bound",
            });
        }
        let mixed_tolerance_passed = residual.abs() <= allowed_residual;
        let assessment = MnaResidualRowAssessment {
            row,
            kind,
            residual: MnaResidualValue::from_si(kind, residual, row, "typed residual")?,
            scale: MnaResidualValue::from_si(kind, scale, row, "typed row scale")?,
            allowed_residual: MnaResidualValue::from_si(
                kind,
                allowed_residual,
                row,
                "typed allowed residual",
            )?,
            componentwise_backward_error,
            mixed_tolerance_passed,
        };
        maximum_componentwise_backward_error =
            maximum_componentwise_backward_error.max(componentwise_backward_error);
        mixed_tolerances_passed &= mixed_tolerance_passed;
        rows.push(assessment);
        Ok(())
    })?;

    Ok(MnaResidualAssessment {
        rows,
        maximum_componentwise_backward_error,
        mixed_tolerances_passed,
    })
}

/// Boltzmann constant divided by elementary charge in V/K.
///
/// Both SI defining constants are exact after the 2019 SI revision. The
/// rounded ratio is sufficient for this explicitly idealized junction model.
const BOLTZMANN_OVER_ELEMENTARY_CHARGE_V_PER_K: f64 = 8.617_333_262_145_179e-5;

#[derive(Clone, Copy, Debug)]
struct NonlinearResidualMetrics {
    maximum_componentwise: f64,
    rms_componentwise: f64,
    rms_scaled_residual: f64,
}

struct AcceptedNonlinearTrial {
    state: Vec<f64>,
    rows: Vec<NonlinearResidualRow>,
    metrics: NonlinearResidualMetrics,
    voltage_update: f64,
    current_update: f64,
}

enum LastFailedNonlinearEvaluation {
    CurrentIterate,
    LineSearchTrial {
        rows: Vec<NonlinearResidualRow>,
        step_scale: f64,
    },
}

impl NonlinearResidualMetrics {
    fn from_row_errors(row_errors: impl IntoIterator<Item = f64>) -> Self {
        let row_errors: Vec<_> = row_errors.into_iter().collect();
        let mut maximum_componentwise = 0.0_f64;
        for &error in &row_errors {
            maximum_componentwise = maximum_componentwise.max(error);
        }
        let rms_componentwise = stable_rms(&row_errors);
        Self {
            maximum_componentwise,
            rms_componentwise,
            // Tests which construct metrics from row errors have no separate
            // original-equation residual scale; preserve their eta merit.
            rms_scaled_residual: rms_componentwise,
        }
    }

    fn with_scaled_residual(
        mut self,
        row_residuals: impl IntoIterator<Item = f64>,
        row_scales: &[f64],
    ) -> Result<Self, CircuitError> {
        let row_residuals: Vec<_> = row_residuals.into_iter().collect();
        if row_residuals.len() != row_scales.len()
            || row_scales
                .iter()
                .any(|scale| !scale.is_finite() || *scale <= 0.0)
            || row_residuals.iter().any(|residual| !residual.is_finite())
        {
            return Err(CircuitError::NonFiniteAssembledSystem);
        }
        let scaled_residuals: Vec<_> = row_residuals
            .iter()
            .zip(row_scales)
            .map(|(residual, scale)| residual / scale)
            .collect();
        if scaled_residuals
            .iter()
            .any(|residual| !residual.is_finite())
        {
            return Err(CircuitError::NonFiniteAssembledSystem);
        }
        self.rms_scaled_residual = stable_rms(&scaled_residuals);
        if !self.rms_scaled_residual.is_finite() {
            return Err(CircuitError::NonFiniteAssembledSystem);
        }
        Ok(self)
    }

    fn meets_componentwise_tolerance(self, tolerance: f64) -> bool {
        self.maximum_componentwise <= tolerance
    }

    fn merit_decreases_from(self, previous: Self) -> bool {
        self.rms_componentwise < previous.rms_componentwise
    }

    fn scaled_residual_merit_decreases_from(self, previous: Self) -> bool {
        self.rms_scaled_residual < previous.rms_scaled_residual
    }

    fn from_equation_rows(
        rows: &[NonlinearResidualRow],
        frozen_scales: &[f64],
    ) -> Result<Self, CircuitError> {
        if rows.len() != frozen_scales.len() {
            return Err(CircuitError::NonFiniteAssembledSystem);
        }
        let mut componentwise_errors = Vec::with_capacity(rows.len());
        let mut absolute_residuals = Vec::with_capacity(rows.len());
        for (row, denominator) in rows.iter().zip(frozen_scales) {
            if !row.signed_residual.is_finite()
                || !row.componentwise_scale.is_finite()
                || row.componentwise_scale < 0.0
                || !denominator.is_finite()
                || *denominator <= 0.0
            {
                return Err(CircuitError::NonFiniteAssembledSystem);
            }
            let absolute_residual = row.signed_residual.abs();
            let error = if row.componentwise_scale == 0.0 {
                if absolute_residual == 0.0 {
                    0.0
                } else {
                    f64::INFINITY
                }
            } else {
                absolute_residual / row.componentwise_scale
            };
            componentwise_errors.push(error);
            absolute_residuals.push(absolute_residual);
        }
        Self::from_row_errors(componentwise_errors)
            .with_scaled_residual(absolute_residuals, frozen_scales)
    }
}

fn stable_rms(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut maximum = 0.0_f64;
    for value in values {
        if !value.is_finite() {
            return f64::INFINITY;
        }
        maximum = maximum.max(value.abs());
    }
    if maximum == 0.0 {
        return 0.0;
    }
    let normalized_sum_squares = values
        .iter()
        .map(|value| (value / maximum) * (value / maximum))
        .sum::<f64>();
    maximum * (normalized_sum_squares / values.len() as f64).sqrt()
}

#[derive(Clone, Copy, Debug)]
struct NonlinearResidualRow {
    /// Signed original-equation residual using `b - A*x`.
    signed_residual: f64,
    componentwise_scale: f64,
}

/// A two-part sum used where a small physical residual is formed by
/// cancellation of much larger current terms. The low part retains the
/// rounding error from adding each term to the high part.
#[derive(Clone, Copy, Debug, Default)]
struct CompensatedSum {
    high: f64,
    low: f64,
}

impl CompensatedSum {
    fn add(&mut self, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let next = self.high + value;
        if !next.is_finite() {
            return false;
        }
        let error = if self.high.abs() >= value.abs() {
            (self.high - next) + value
        } else {
            (value - next) + self.high
        };
        let low = self.low + error;
        if !low.is_finite() {
            return false;
        }
        self.high = next;
        self.low = low;
        true
    }

    fn total(self) -> f64 {
        self.high + self.low
    }
}

fn frozen_nonlinear_merit_scales(
    rows: &[NonlinearResidualRow],
    kcl_row_count: usize,
) -> Result<Vec<f64>, CircuitError> {
    if kcl_row_count > rows.len()
        || rows.iter().any(|row| {
            !row.signed_residual.is_finite()
                || !row.componentwise_scale.is_finite()
                || row.componentwise_scale < 0.0
        })
    {
        return Err(CircuitError::NonFiniteAssembledSystem);
    }
    let kcl_group_scale = rows[..kcl_row_count]
        .iter()
        .map(|row| row.componentwise_scale)
        .fold(0.0_f64, f64::max);
    let constraint_group_scale = rows[kcl_row_count..]
        .iter()
        .map(|row| row.componentwise_scale)
        .fold(0.0_f64, f64::max);
    let scales: Vec<_> = rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            if row.componentwise_scale > 0.0 {
                row.componentwise_scale
            } else {
                let group_scale = if index < kcl_row_count {
                    kcl_group_scale
                } else {
                    constraint_group_scale
                };
                // If an entire unit group starts with zero equation scale,
                // 1 SI unit is a finite fallback; final convergence still
                // uses the independent componentwise backward-error gate.
                if group_scale > 0.0 {
                    group_scale
                } else {
                    1.0
                }
            }
        })
        .collect();
    if scales
        .iter()
        .any(|scale| !scale.is_finite() || *scale <= 0.0)
    {
        return Err(CircuitError::NonFiniteAssembledSystem);
    }
    Ok(scales)
}

/// Safeguards for the fixed-temperature nonlinear DC solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DcNewtonOptions {
    /// Maximum Newton updates before returning a convergence error.
    pub max_iterations: usize,
    /// Maximum node-voltage change allowed in one accepted update.
    pub maximum_voltage_step: Volts,
    /// Absolute node-voltage update required for convergence.
    pub absolute_voltage_tolerance: Volts,
    /// Absolute voltage-source branch-current update required for convergence.
    pub absolute_current_tolerance: Amps,
    /// Maximum componentwise residual of the original nonlinear equations.
    pub componentwise_backward_error_tolerance: f64,
    /// Maximum backtracking halvings for a merit-decreasing Newton update.
    pub max_backtracking_steps: usize,
}

impl Default for DcNewtonOptions {
    fn default() -> Self {
        Self {
            max_iterations: 50,
            maximum_voltage_step: Volts::new(0.1).expect("finite default voltage step"),
            absolute_voltage_tolerance: Volts::new(1.0e-12).expect("finite default tolerance"),
            absolute_current_tolerance: Amps::new(1.0e-12).expect("finite default tolerance"),
            componentwise_backward_error_tolerance: MAX_COMPONENTWISE_BACKWARD_ERROR,
            max_backtracking_steps: 24,
        }
    }
}

impl DcNewtonOptions {
    fn validate(self) -> Result<(), CircuitError> {
        if self.max_iterations == 0 {
            return Err(CircuitError::InvalidDcNewtonOptions("max_iterations"));
        }
        if self.max_backtracking_steps == 0 {
            return Err(CircuitError::InvalidDcNewtonOptions(
                "max_backtracking_steps",
            ));
        }
        for (name, value) in [
            ("maximum_voltage_step", self.maximum_voltage_step.get()),
            (
                "absolute_voltage_tolerance",
                self.absolute_voltage_tolerance.get(),
            ),
            (
                "absolute_current_tolerance",
                self.absolute_current_tolerance.get(),
            ),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(CircuitError::InvalidDcNewtonOptions(name));
            }
        }
        if !self.componentwise_backward_error_tolerance.is_finite()
            || self.componentwise_backward_error_tolerance <= 0.0
            || self.componentwise_backward_error_tolerance > 1.0
        {
            return Err(CircuitError::InvalidDcNewtonOptions(
                "componentwise_backward_error_tolerance",
            ));
        }
        Ok(())
    }
}

/// Progress details attached to a nonlinear DC convergence failure.
///
/// These values explain iteration and line-search progress; they do not
/// identify matrix rank, prove singularity, or establish whether a finite
/// nonlinear root exists.
#[derive(Clone, Debug, PartialEq)]
pub struct DcNewtonFailureDiagnostics {
    /// Maximum node-voltage update from the last accepted iteration, if any.
    /// This is an absolute difference in volts, not the unscaled Newton target.
    pub last_accepted_max_voltage_update: Option<Volts>,
    /// Maximum ideal-source branch-current update from the last accepted
    /// iteration, if any. This is an absolute difference in amperes.
    pub last_accepted_max_current_update: Option<Amps>,
    /// Configured absolute node-voltage update convergence tolerance in volts.
    pub absolute_voltage_tolerance: Volts,
    /// Configured absolute voltage-source current update convergence
    /// tolerance in amperes.
    pub absolute_current_tolerance: Amps,
    /// Configured dimensionless maximum componentwise backward-error
    /// convergence tolerance for the original nonlinear equations.
    pub componentwise_backward_error_tolerance: f64,
    /// Details for the final line-search failure iteration, or `None` when
    /// termination occurred at the iteration limit after accepted updates.
    pub line_search: Option<DcNewtonLineSearchDiagnostics>,
    /// Worst componentwise residual among the original nonlinear MNA rows at
    /// the reported iterate or final evaluable line-search trial.
    pub worst_original_equation: Option<Box<DcNewtonWorstResidualRow>>,
}

/// Identity of a row in the original, unpermuted nonlinear MNA equations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DcNewtonResidualLocation {
    /// Kirchhoff current law at this non-ground node.
    Kcl(NodeId),
    /// Ideal voltage-source constraint identified by its element ID.
    VoltageConstraint(String),
}

impl DcNewtonResidualLocation {
    const fn kind(&self) -> MnaResidualRowKind {
        match self {
            Self::Kcl(_) => MnaResidualRowKind::Kcl,
            Self::VoltageConstraint(_) => MnaResidualRowKind::VoltageConstraint,
        }
    }
}

/// Which nonlinear state was used to evaluate a failure residual.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DcNewtonResidualEvaluation {
    /// The current iterate, which is the last accepted state when a line
    /// search failed or the final state when the iteration limit was reached.
    CurrentIterate,
    /// A finite candidate from the failed line search, identified by its
    /// fraction of the full Newton update.
    LineSearchTrial { step_scale: f64 },
}

/// Worst original-equation residual row attached to a nonlinear DC failure.
#[derive(Clone, Debug, PartialEq)]
pub struct DcNewtonWorstResidualRow {
    /// Zero-based row index in original MNA order, before sparse-backend
    /// pivoting or permutation.
    pub row: usize,
    /// KCL node or voltage-source constraint represented by this row.
    pub location: DcNewtonResidualLocation,
    /// State at which the original nonlinear equation was reevaluated.
    pub evaluation: DcNewtonResidualEvaluation,
    /// Signed residual using `b - A*x`, in amperes for KCL or volts for a
    /// voltage constraint.
    pub residual: MnaResidualValue,
    /// Componentwise scale formed by summing the magnitudes of the original
    /// nonlinear equation terms and the right-hand-side magnitude, in the
    /// same unit as the signed residual.
    pub scale: MnaResidualValue,
    /// Dimensionless componentwise backward error for this row. This is not
    /// a forward voltage or current error estimate.
    pub componentwise_backward_error: f64,
}

impl fmt::Display for DcNewtonWorstResidualRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = match self.location.kind() {
            MnaResidualRowKind::Kcl => "A",
            MnaResidualRowKind::VoltageConstraint => "V",
        };
        let location = match &self.location {
            DcNewtonResidualLocation::Kcl(node) => format!("KCL at node {node}"),
            DcNewtonResidualLocation::VoltageConstraint(source_id) => {
                format!("voltage constraint {source_id:?}")
            }
        };
        let evaluation = match self.evaluation {
            DcNewtonResidualEvaluation::CurrentIterate => "current iterate".to_owned(),
            DcNewtonResidualEvaluation::LineSearchTrial { step_scale } => {
                format!("line-search trial at scale {step_scale:e}")
            }
        };
        write!(
            f,
            "worst original-equation row {location} (row {}, {evaluation}): b-Ax={:e} {unit}, scale={:e} {unit}, componentwise eta={:e}",
            self.row,
            self.residual.get(),
            self.scale.get(),
            self.componentwise_backward_error
        )
    }
}

/// Candidate-trial details for a nonlinear DC line-search failure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DcNewtonLineSearchDiagnostics {
    /// Number of candidate states evaluated in the failed line search. At
    /// least one trial is attempted before this diagnostic is produced.
    pub attempted_trials: usize,
    /// Step fraction used for the final candidate trial, in `[0, 1]`.
    /// Extreme finite input magnitudes can underflow the fraction to zero.
    pub last_attempted_scale: f64,
    /// Configured maximum number of halvings after the initial candidate.
    pub maximum_backtracking_steps: usize,
}

impl DcNewtonFailureDiagnostics {
    fn from_options(
        options: DcNewtonOptions,
        last_accepted_updates: Option<(f64, f64)>,
        line_search: Option<DcNewtonLineSearchDiagnostics>,
        worst_original_equation: Option<Box<DcNewtonWorstResidualRow>>,
    ) -> Self {
        let (voltage_update, current_update) = last_accepted_updates
            .map(|(voltage, current)| {
                (
                    Volts::new(voltage).expect("accepted voltage update is finite"),
                    Amps::new(current).expect("accepted current update is finite"),
                )
            })
            .map_or((None, None), |(voltage, current)| {
                (Some(voltage), Some(current))
            });
        Self {
            last_accepted_max_voltage_update: voltage_update,
            last_accepted_max_current_update: current_update,
            absolute_voltage_tolerance: options.absolute_voltage_tolerance,
            absolute_current_tolerance: options.absolute_current_tolerance,
            componentwise_backward_error_tolerance: options.componentwise_backward_error_tolerance,
            line_search,
            worst_original_equation,
        }
    }
}

impl fmt::Display for DcNewtonFailureDiagnostics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let voltage_update = self.last_accepted_max_voltage_update.map_or_else(
            || "unavailable".to_owned(),
            |value| format!("{:e}", value.get()),
        );
        let current_update = self.last_accepted_max_current_update.map_or_else(
            || "unavailable".to_owned(),
            |value| format!("{:e}", value.get()),
        );
        write!(
            f,
            "last accepted maximum updates ΔV={voltage_update} V (tolerance {:e} V), ΔI={current_update} A (tolerance {:e} A); componentwise backward-error tolerance {:e}",
            self.absolute_voltage_tolerance.get(),
            self.absolute_current_tolerance.get(),
            self.componentwise_backward_error_tolerance
        )?;
        match self.line_search {
            Some(line_search) => write!(
                f,
                "; line search tried {} candidate(s), final scale {:e} (maximum {} halvings)",
                line_search.attempted_trials,
                line_search.last_attempted_scale,
                line_search.maximum_backtracking_steps
            )?,
            None => f.write_str("; line-search details unavailable at iteration limit")?,
        }
        if let Some(row) = &self.worst_original_equation {
            write!(f, "; {row}")?;
        }
        Ok(())
    }
}

/// Circuit node, with ground represented explicitly.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeId {
    /// The global reference node, at exactly 0 V.
    Ground,
    /// A named non-ground node.
    Named(String),
}

impl NodeId {
    /// Returns the ground node.
    pub const fn ground() -> Self {
        Self::Ground
    }

    /// Creates a non-ground node identifier.
    ///
    /// Names must be nonempty, have no surrounding whitespace, and contain no
    /// ASCII whitespace. Ground aliases are reserved and must use
    /// [`NodeId::ground`].
    pub fn new(name: impl AsRef<str>) -> Result<Self, CircuitError> {
        let name = name.as_ref();
        let lower = name.to_ascii_lowercase();
        if name.is_empty()
            || name.trim() != name
            || name.bytes().any(|byte| byte.is_ascii_whitespace())
            || matches!(lower.as_str(), "0" | "gnd" | "ground")
        {
            return Err(CircuitError::InvalidNodeName(name.to_owned()));
        }
        Ok(Self::Named(name.to_owned()))
    }

    fn label(&self) -> &str {
        match self {
            Self::Ground => "0",
            Self::Named(name) => name,
        }
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// A circuit made from independent sources, positive resistors, and optional
/// fixed-temperature ideal Shockley diodes.
#[derive(Clone, Debug, Default)]
pub struct Circuit {
    nodes: BTreeSet<NodeId>,
    element_ids: BTreeSet<String>,
    elements: Vec<Element>,
}

fn validate_resistance(id: &str, resistance: Ohms) -> Result<(), CircuitError> {
    let value = resistance.get();
    if !value.is_finite() || value <= 0.0 {
        return Err(CircuitError::InvalidResistance {
            element: id.to_owned(),
            ohms: value,
        });
    }
    let conductance = 1.0 / value;
    if !conductance.is_finite() {
        return Err(CircuitError::InvalidConductance {
            element: id.to_owned(),
            siemens: conductance,
        });
    }
    Ok(())
}

impl Circuit {
    /// Creates an empty circuit. Ground is available through
    /// [`NodeId::ground`] and does not need declaration.
    pub fn new() -> Self {
        Self::default()
    }

    /// Declares a unique non-ground node and returns its identifier.
    pub fn add_node(&mut self, name: impl AsRef<str>) -> Result<NodeId, CircuitError> {
        let node = NodeId::new(name)?;
        if !self.nodes.insert(node.clone()) {
            return Err(CircuitError::DuplicateNode(node));
        }
        Ok(node)
    }

    /// Adds a positive resistor. Current is reported positive from `positive`
    /// to `negative`.
    pub fn add_resistor(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        resistance: Ohms,
    ) -> Result<(), CircuitError> {
        let id = id.as_ref();
        self.validate_element(id, &positive, &negative)?;
        validate_resistance(id, resistance)?;
        self.insert_element(
            id,
            Element::Resistor {
                id: id.to_owned(),
                positive,
                negative,
                resistance,
            },
        );
        Ok(())
    }

    /// Adds an ideal fixed-temperature Shockley diode with zero series resistance.
    ///
    /// Positive diode current flows from `anode` to `cathode`. The saturation
    /// current is the value at the supplied absolute junction temperature;
    /// the solver does not derive its temperature dependence. The emission
    /// coefficient `n` is dimensionless. The model is
    /// `I = Is * expm1(Vd / (n kT/q))`, without reverse breakdown, charge
    /// storage, or SPICE limiting/gmin behavior.
    pub fn add_shockley_diode(
        &mut self,
        id: impl AsRef<str>,
        anode: NodeId,
        cathode: NodeId,
        saturation_current: Amps,
        emission_coefficient: f64,
        temperature: Kelvins,
    ) -> Result<(), CircuitError> {
        self.add_shockley_diode_model(
            id.as_ref(),
            anode,
            cathode,
            saturation_current,
            emission_coefficient,
            temperature,
            0.0,
        )
    }

    /// Adds a fixed-temperature Shockley diode with a lumped ohmic series
    /// resistance. Positive branch current flows from anode to cathode. The
    /// terminal voltage is the junction voltage plus `I * series_resistance`.
    /// A zero series resistance is equivalent to [`Self::add_shockley_diode`].
    /// The model still excludes reverse breakdown, junction charge, and
    /// temperature dependence of the saturation current.
    #[allow(clippy::too_many_arguments)]
    pub fn add_shockley_diode_with_series_resistance(
        &mut self,
        id: impl AsRef<str>,
        anode: NodeId,
        cathode: NodeId,
        saturation_current: Amps,
        emission_coefficient: f64,
        temperature: Kelvins,
        series_resistance: Ohms,
    ) -> Result<(), CircuitError> {
        self.add_shockley_diode_model(
            id.as_ref(),
            anode,
            cathode,
            saturation_current,
            emission_coefficient,
            temperature,
            series_resistance.get(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn add_shockley_diode_model(
        &mut self,
        id: &str,
        anode: NodeId,
        cathode: NodeId,
        saturation_current: Amps,
        emission_coefficient: f64,
        temperature: Kelvins,
        series_resistance: f64,
    ) -> Result<(), CircuitError> {
        self.validate_element(id, &anode, &cathode)?;
        if !series_resistance.is_finite() || series_resistance < 0.0 {
            return Err(CircuitError::InvalidDiodeParameter {
                element: id.to_owned(),
                parameter: "series resistance",
                value: series_resistance,
            });
        }
        let saturation = saturation_current.get();
        if !saturation.is_finite() || saturation <= 0.0 {
            return Err(CircuitError::InvalidDiodeParameter {
                element: id.to_owned(),
                parameter: "saturation current",
                value: saturation,
            });
        }
        if !emission_coefficient.is_finite() || emission_coefficient <= 0.0 {
            return Err(CircuitError::InvalidDiodeParameter {
                element: id.to_owned(),
                parameter: "emission coefficient",
                value: emission_coefficient,
            });
        }
        let temperature_k = temperature.get();
        if !temperature_k.is_finite() || temperature_k <= 0.0 {
            return Err(CircuitError::InvalidDiodeParameter {
                element: id.to_owned(),
                parameter: "absolute temperature",
                value: temperature_k,
            });
        }
        let thermal_voltage = BOLTZMANN_OVER_ELEMENTARY_CHARGE_V_PER_K * temperature_k;
        if !thermal_voltage.is_finite() || thermal_voltage <= 0.0 {
            return Err(CircuitError::InvalidDiodeParameter {
                element: id.to_owned(),
                parameter: "derived thermal voltage",
                value: thermal_voltage,
            });
        }
        let emission_voltage = emission_coefficient * thermal_voltage;
        if !emission_voltage.is_finite() || emission_voltage <= 0.0 {
            return Err(CircuitError::InvalidDiodeParameter {
                element: id.to_owned(),
                parameter: "emission voltage n*k*T/q",
                value: emission_voltage,
            });
        }
        self.insert_element(
            id,
            Element::ShockleyDiode {
                id: id.to_owned(),
                anode,
                cathode,
                saturation_current,
                emission_coefficient,
                temperature,
                series_resistance: Ohms::new(series_resistance).map_err(|_| {
                    CircuitError::InvalidDiodeParameter {
                        element: id.to_owned(),
                        parameter: "series resistance",
                        value: series_resistance,
                    }
                })?,
            },
        );
        Ok(())
    }

    /// Adds an ideal independent voltage source. `voltage` is the prescribed
    /// potential `V(positive) - V(negative)`. Its solved branch current is
    /// positive from `positive` to `negative`.
    pub fn add_voltage_source(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        voltage: Volts,
    ) -> Result<(), CircuitError> {
        let id = id.as_ref();
        self.validate_element(id, &positive, &negative)?;
        let value = voltage.get();
        if !value.is_finite() {
            return Err(CircuitError::NonFiniteSource {
                element: id.to_owned(),
                value,
            });
        }
        self.insert_element(
            id,
            Element::VoltageSource {
                id: id.to_owned(),
                positive,
                negative,
                voltage,
            },
        );
        Ok(())
    }

    /// Adds an ideal independent current source. Positive current flows from
    /// `positive` to `negative`.
    pub fn add_current_source(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        current: Amps,
    ) -> Result<(), CircuitError> {
        let id = id.as_ref();
        self.validate_element(id, &positive, &negative)?;
        let value = current.get();
        if !value.is_finite() {
            return Err(CircuitError::NonFiniteSource {
                element: id.to_owned(),
                value,
            });
        }
        self.insert_element(
            id,
            Element::CurrentSource {
                id: id.to_owned(),
                positive,
                negative,
                current,
            },
        );
        Ok(())
    }

    /// Solves the DC circuit and checks its original equations using an
    /// independent componentwise backward error. Circuits without diodes use
    /// one sparse linear solve; circuits with a Shockley diode use the default
    /// safeguarded Newton limits.
    pub fn solve_dc(&self) -> Result<DcSolution, CircuitError> {
        self.solve_dc_with_options(DcNewtonOptions::default())
    }

    /// Solves the DC circuit with explicit nonlinear iteration limits.
    ///
    /// Linear circuits retain their existing one-shot path. The options are
    /// validated for both linear and nonlinear circuits so callers can safely
    /// prepare one configuration before changing a design.
    pub fn solve_dc_with_options(
        &self,
        options: DcNewtonOptions,
    ) -> Result<DcSolution, CircuitError> {
        options.validate()?;
        if self
            .elements
            .iter()
            .any(|element| matches!(element, Element::ShockleyDiode { .. }))
        {
            self.solve_dc_nonlinear(options)
        } else {
            self.solve_dc_linear()
        }
    }

    fn solve_dc_linear(&self) -> Result<DcSolution, CircuitError> {
        self.validate_ground_reference()?;
        self.validate_floating_nodes()?;
        self.validate_voltage_source_constraints()?;

        let node_indices: BTreeMap<NodeId, usize> = self
            .nodes
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, node)| (node, index))
            .collect();
        let voltage_sources: Vec<&Element> = self
            .elements
            .iter()
            .filter(|element| matches!(element, Element::VoltageSource { .. }))
            .collect();
        let node_count = self.nodes.len();
        let dimension = node_count + voltage_sources.len();
        let mut voltage_source_rows = BTreeMap::new();
        for (index, source) in voltage_sources.iter().enumerate() {
            voltage_source_rows.insert(source.id(), node_count + index);
        }

        let mut coefficients = BTreeMap::<(usize, usize), f64>::new();
        let mut rhs = vec![0.0; dimension];
        for element in &self.elements {
            match element {
                Element::Resistor {
                    positive,
                    negative,
                    resistance,
                    id,
                } => {
                    let conductance = 1.0 / resistance.get();
                    let p = node_index(positive, &node_indices);
                    let n = node_index(negative, &node_indices);
                    stamp_conductance(&mut coefficients, p, n, conductance, id)?;
                }
                Element::CurrentSource {
                    positive,
                    negative,
                    current,
                    ..
                } => {
                    // MNA RHS uses positive current injection into a node.
                    // A source directed p -> n therefore contributes -I at p
                    // and +I at n.
                    if let Some(p) = node_index(positive, &node_indices) {
                        rhs[p] -= current.get();
                    }
                    if let Some(n) = node_index(negative, &node_indices) {
                        rhs[n] += current.get();
                    }
                }
                Element::VoltageSource {
                    positive,
                    negative,
                    voltage,
                    id,
                } => {
                    let row = voltage_source_rows[id.as_str()];
                    let p = node_index(positive, &node_indices);
                    let n = node_index(negative, &node_indices);
                    stamp_incidence(&mut coefficients, p, row, 1.0, id)?;
                    stamp_incidence(&mut coefficients, n, row, -1.0, id)?;
                    rhs[row] = voltage.get();
                }
                Element::ShockleyDiode { id, .. } => {
                    return Err(CircuitError::UnexpectedNonlinearElement(id.clone()));
                }
            }
        }

        if rhs.iter().any(|value| !value.is_finite()) {
            return Err(CircuitError::NonFiniteAssembledSystem);
        }
        let entries: Vec<(usize, usize, f64)> = coefficients
            .into_iter()
            .filter_map(|((row, col), value)| (value != 0.0).then_some((row, col, value)))
            .collect();
        let solution = if dimension == 0 {
            Vec::new()
        } else {
            solve_sparse_lu(dimension, &entries, &rhs)?
        };
        if solution.iter().any(|value| !value.is_finite()) {
            return Err(CircuitError::NonFiniteSolution);
        }

        let backward_error = componentwise_backward_error(dimension, &entries, &rhs, &solution);
        if !backward_error.is_finite() || backward_error > MAX_COMPONENTWISE_BACKWARD_ERROR {
            return Err(CircuitError::BackwardErrorTooLarge {
                value: backward_error,
                tolerance: MAX_COMPONENTWISE_BACKWARD_ERROR,
            });
        }

        let mut node_voltages = BTreeMap::new();
        for (node, index) in &node_indices {
            node_voltages.insert(
                node.clone(),
                Volts::new(solution[*index]).map_err(|_| CircuitError::NonFiniteSolution)?,
            );
        }
        let mut branch_currents = BTreeMap::new();
        for element in &self.elements {
            let current = match element {
                Element::Resistor {
                    positive,
                    negative,
                    resistance,
                    ..
                } => {
                    (node_voltage(positive, &node_voltages)
                        - node_voltage(negative, &node_voltages))
                        / resistance.get()
                }
                Element::CurrentSource { current, .. } => current.get(),
                Element::VoltageSource { .. } => {
                    let row = voltage_source_rows[element.id()];
                    solution[row]
                }
                Element::ShockleyDiode { .. } => {
                    return Err(CircuitError::UnexpectedNonlinearElement(
                        element.id().to_owned(),
                    ));
                }
            };
            branch_currents.insert(
                element.id().to_owned(),
                Amps::new(current).map_err(|_| CircuitError::NonFiniteSolution)?,
            );
        }

        Ok(DcSolution {
            node_voltages,
            branch_currents,
            componentwise_backward_error: backward_error,
            matrix_order: dimension,
            nonzero_count: entries.len(),
        })
    }

    fn solve_dc_nonlinear(&self, options: DcNewtonOptions) -> Result<DcSolution, CircuitError> {
        self.validate_ground_reference()?;
        self.validate_floating_nodes()?;
        let initial_node_potentials = self.source_referenced_node_potentials()?;

        let node_indices: BTreeMap<NodeId, usize> = self
            .nodes
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, node)| (node, index))
            .collect();
        let voltage_sources: Vec<&Element> = self
            .elements
            .iter()
            .filter(|element| matches!(element, Element::VoltageSource { .. }))
            .collect();
        let node_count = self.nodes.len();
        let dimension = node_count + voltage_sources.len();
        let mut voltage_source_rows = BTreeMap::new();
        for (index, source) in voltage_sources.iter().enumerate() {
            voltage_source_rows.insert(source.id(), node_count + index);
        }

        // Seed only source-constrained nodes whose ideal-voltage-source graph
        // is referenced to ground. Ungrounded source components retain the
        // deterministic zero gauge; all source-current unknowns remain zero.
        // This is an initial guess only: later states are governed by the
        // original nonlinear equations and unchanged convergence checks.
        let mut state = vec![0.0; dimension];
        for (node, potential) in initial_node_potentials {
            state[node_indices[&node]] = potential;
        }
        let initial_rows =
            self.nonlinear_residual_rows(&node_indices, &voltage_source_rows, &state)?;
        let merit_scales = frozen_nonlinear_merit_scales(&initial_rows, node_count)?;
        let mut current_rows = initial_rows;
        let mut residual =
            NonlinearResidualMetrics::from_equation_rows(&current_rows, &merit_scales)?;
        let mut last_accepted_updates: Option<(f64, f64)> = None;

        for iteration in 1..=options.max_iterations {
            let (entries, rhs) =
                self.assemble_nonlinear_tangent(&node_indices, &voltage_source_rows, &state)?;
            let target = solve_sparse_lu(dimension, &entries, &rhs)?;
            let max_voltage_delta = state[..node_count]
                .iter()
                .zip(&target[..node_count])
                .map(|(old, new)| (new - old).abs())
                .fold(0.0_f64, f64::max);
            let max_current_delta = state[node_count..]
                .iter()
                .zip(&target[node_count..])
                .map(|(old, new)| (new - old).abs())
                .fold(0.0_f64, f64::max);
            if !max_voltage_delta.is_finite() || !max_current_delta.is_finite() {
                return Err(CircuitError::NonFiniteSolution);
            }

            let step_limit = options.maximum_voltage_step.get();
            let mut alpha = if max_voltage_delta > step_limit {
                step_limit / max_voltage_delta
            } else {
                1.0
            };
            let mut accepted: Option<AcceptedNonlinearTrial> = None;
            let mut last_trial_error: Option<f64> = None;
            let mut last_failure_evaluation = LastFailedNonlinearEvaluation::CurrentIterate;
            let mut last_physical_error = None;
            let mut had_valid_trial = false;
            let mut attempted_trials = 0;
            let mut last_attempted_scale = alpha;
            for _ in 0..=options.max_backtracking_steps {
                attempted_trials += 1;
                last_attempted_scale = alpha;
                let trial: Vec<f64> = state
                    .iter()
                    .zip(&target)
                    .map(|(old, new)| old + alpha * (new - old))
                    .collect();
                let trial_voltage_delta = state[..node_count]
                    .iter()
                    .zip(&trial[..node_count])
                    .map(|(old, new)| (new - old).abs())
                    .fold(0.0_f64, f64::max);
                let trial_current_delta = state[node_count..]
                    .iter()
                    .zip(&trial[node_count..])
                    .map(|(old, new)| (new - old).abs())
                    .fold(0.0_f64, f64::max);
                match self.nonlinear_residual_rows(&node_indices, &voltage_source_rows, &trial) {
                    Ok(trial_rows) => {
                        let trial_error = match NonlinearResidualMetrics::from_equation_rows(
                            &trial_rows,
                            &merit_scales,
                        ) {
                            Ok(error) => error,
                            Err(CircuitError::NonFiniteAssembledSystem) => {
                                // A large trial can overflow only after
                                // normalization by the frozen merit scales.
                                // Backtrack and retain the original equation
                                // gates instead of aborting a recoverable step.
                                last_trial_error = Some(f64::INFINITY);
                                last_failure_evaluation =
                                    LastFailedNonlinearEvaluation::LineSearchTrial {
                                        rows: trial_rows,
                                        step_scale: alpha,
                                    };
                                alpha *= 0.5;
                                continue;
                            }
                            Err(error) => return Err(error),
                        };
                        had_valid_trial = true;
                        if trial_error.merit_decreases_from(residual)
                            || trial_error.scaled_residual_merit_decreases_from(residual)
                            || (trial_error.meets_componentwise_tolerance(
                                options.componentwise_backward_error_tolerance,
                            ) && trial_voltage_delta
                                <= options.absolute_voltage_tolerance.get()
                                && trial_current_delta <= options.absolute_current_tolerance.get())
                        {
                            accepted = Some(AcceptedNonlinearTrial {
                                state: trial,
                                rows: trial_rows,
                                metrics: trial_error,
                                voltage_update: trial_voltage_delta,
                                current_update: trial_current_delta,
                            });
                            break;
                        }
                        last_trial_error = Some(trial_error.maximum_componentwise);
                        last_failure_evaluation = LastFailedNonlinearEvaluation::LineSearchTrial {
                            rows: trial_rows,
                            step_scale: alpha,
                        };
                    }
                    Err(error) => {
                        last_trial_error = Some(residual.maximum_componentwise);
                        if matches!(
                            error,
                            CircuitError::DiodeCurrentOutOfRange { .. }
                                | CircuitError::DiodeConductanceOutOfRange { .. }
                                | CircuitError::DiodeSeriesInversionDidNotConverge { .. }
                        ) {
                            // A smaller Newton fraction may stay inside the
                            // representable region; never alter the diode law.
                            // The current iterate has already passed the same
                            // constitutive evaluation, and halving moves the
                            // trial toward that state. If the bounded search
                            // cannot find any finite trial, the diode-specific
                            // error is returned below instead of a line-search
                            // failure.
                            last_failure_evaluation = LastFailedNonlinearEvaluation::CurrentIterate;
                            last_physical_error = Some(error);
                            alpha *= 0.5;
                            continue;
                        }
                        return Err(error);
                    }
                }
                alpha *= 0.5;
            }

            let Some(accepted) = accepted else {
                if residual
                    .meets_componentwise_tolerance(options.componentwise_backward_error_tolerance)
                    && max_voltage_delta <= options.absolute_voltage_tolerance.get()
                    && max_current_delta <= options.absolute_current_tolerance.get()
                {
                    let rows =
                        self.nonlinear_residual_rows(&node_indices, &voltage_source_rows, &state)?;
                    residual = NonlinearResidualMetrics::from_equation_rows(&rows, &merit_scales)?;
                    return self.nonlinear_solution(
                        &node_indices,
                        &voltage_source_rows,
                        dimension,
                        &state,
                        residual.maximum_componentwise,
                        entries.len(),
                    );
                }
                if !had_valid_trial {
                    if let Some(error) = last_physical_error {
                        return Err(error);
                    }
                }
                let last_failure_worst_row = match last_failure_evaluation {
                    LastFailedNonlinearEvaluation::CurrentIterate => self
                        .nonlinear_worst_residual_row(
                            &current_rows,
                            node_count,
                            &voltage_source_rows,
                            DcNewtonResidualEvaluation::CurrentIterate,
                        )?,
                    LastFailedNonlinearEvaluation::LineSearchTrial { rows, step_scale } => self
                        .nonlinear_worst_residual_row(
                            &rows,
                            node_count,
                            &voltage_source_rows,
                            DcNewtonResidualEvaluation::LineSearchTrial { step_scale },
                        )?,
                };
                return Err(CircuitError::DcNewtonLineSearchFailed {
                    iteration,
                    backward_error: last_trial_error.unwrap_or(residual.maximum_componentwise),
                    diagnostics: DcNewtonFailureDiagnostics::from_options(
                        options,
                        last_accepted_updates,
                        Some(DcNewtonLineSearchDiagnostics {
                            attempted_trials,
                            last_attempted_scale,
                            maximum_backtracking_steps: options.max_backtracking_steps,
                        }),
                        last_failure_worst_row.map(Box::new),
                    ),
                });
            };

            state = accepted.state;
            current_rows = accepted.rows;
            residual = accepted.metrics;
            last_accepted_updates = Some((accepted.voltage_update, accepted.current_update));
            if residual
                .meets_componentwise_tolerance(options.componentwise_backward_error_tolerance)
                && accepted.voltage_update <= options.absolute_voltage_tolerance.get()
                && accepted.current_update <= options.absolute_current_tolerance.get()
            {
                return self.nonlinear_solution(
                    &node_indices,
                    &voltage_source_rows,
                    dimension,
                    &state,
                    residual.maximum_componentwise,
                    entries.len(),
                );
            }
        }

        Err(CircuitError::DcNewtonDidNotConverge {
            iterations: options.max_iterations,
            backward_error: residual.maximum_componentwise,
            diagnostics: DcNewtonFailureDiagnostics::from_options(
                options,
                last_accepted_updates,
                None,
                self.nonlinear_worst_residual_row(
                    &current_rows,
                    node_count,
                    &voltage_source_rows,
                    DcNewtonResidualEvaluation::CurrentIterate,
                )?
                .map(Box::new),
            ),
        })
    }

    fn assemble_nonlinear_tangent(
        &self,
        node_indices: &BTreeMap<NodeId, usize>,
        voltage_source_rows: &BTreeMap<&str, usize>,
        state: &[f64],
    ) -> Result<MnaSystem, CircuitError> {
        let node_count = node_indices.len();
        let dimension = state.len();
        let mut coefficients = BTreeMap::<(usize, usize), f64>::new();
        let mut rhs_sums = vec![CompensatedSum::default(); dimension];
        for element in &self.elements {
            match element {
                Element::Resistor {
                    positive,
                    negative,
                    resistance,
                    id,
                } => {
                    let positive = node_index(positive, node_indices);
                    let negative = node_index(negative, node_indices);
                    stamp_conductance(
                        &mut coefficients,
                        positive,
                        negative,
                        1.0 / resistance.get(),
                        id,
                    )?;
                }
                Element::CurrentSource {
                    positive,
                    negative,
                    current,
                    ..
                } => {
                    if let Some(positive) = node_index(positive, node_indices) {
                        if !rhs_sums[positive].add(-current.get()) {
                            return Err(CircuitError::NonFiniteAssembledSystem);
                        }
                    }
                    if let Some(negative) = node_index(negative, node_indices) {
                        if !rhs_sums[negative].add(current.get()) {
                            return Err(CircuitError::NonFiniteAssembledSystem);
                        }
                    }
                }
                Element::VoltageSource {
                    positive,
                    negative,
                    voltage,
                    id,
                } => {
                    let row = voltage_source_rows[id.as_str()];
                    stamp_incidence(
                        &mut coefficients,
                        node_index(positive, node_indices),
                        row,
                        1.0,
                        id,
                    )?;
                    stamp_incidence(
                        &mut coefficients,
                        node_index(negative, node_indices),
                        row,
                        -1.0,
                        id,
                    )?;
                    if !rhs_sums[row].add(voltage.get()) {
                        return Err(CircuitError::NonFiniteAssembledSystem);
                    }
                }
                Element::ShockleyDiode {
                    anode, cathode, id, ..
                } => {
                    let anode_index = node_index(anode, node_indices);
                    let cathode_index = node_index(cathode, node_indices);
                    let voltage = terminal_voltage_from_state(anode_index, cathode_index, state);
                    let evaluation = shockley_terminal_evaluation(element, voltage)?;
                    let current = evaluation.current;
                    let conductance = evaluation.conductance;
                    stamp_conductance(
                        &mut coefficients,
                        anode_index,
                        cathode_index,
                        conductance,
                        id,
                    )?;
                    if let Some(reverse_terms) =
                        shockley_reverse_terms(element, voltage, evaluation)?
                    {
                        // For reverse x, split the saturation current from
                        // the small exponential/tangent correction until the
                        // complete MNA row is accumulated. With Rs>0 the
                        // correction is Is*exp(x)-g_terminal*V_terminal.
                        if let Some(anode) = anode_index {
                            if !rhs_sums[anode].add(reverse_terms.saturation_current)
                                || !rhs_sums[anode].add(-reverse_terms.tangent_correction)
                            {
                                return Err(CircuitError::NonFiniteAssembledSystem);
                            }
                        }
                        if let Some(cathode) = cathode_index {
                            if !rhs_sums[cathode].add(-reverse_terms.saturation_current)
                                || !rhs_sums[cathode].add(reverse_terms.tangent_correction)
                            {
                                return Err(CircuitError::NonFiniteAssembledSystem);
                            }
                        }
                    } else {
                        let equivalent_current = current - conductance * voltage;
                        if !equivalent_current.is_finite() {
                            return Err(CircuitError::NonFiniteDiodeEvaluation(id.clone()));
                        }
                        if let Some(anode) = anode_index {
                            if !rhs_sums[anode].add(-equivalent_current) {
                                return Err(CircuitError::NonFiniteAssembledSystem);
                            }
                        }
                        if let Some(cathode) = cathode_index {
                            if !rhs_sums[cathode].add(equivalent_current) {
                                return Err(CircuitError::NonFiniteAssembledSystem);
                            }
                        }
                    }
                }
            }
        }
        let rhs: Vec<_> = rhs_sums.into_iter().map(CompensatedSum::total).collect();
        if rhs.iter().any(|value| !value.is_finite()) {
            return Err(CircuitError::NonFiniteAssembledSystem);
        }
        let entries: Vec<_> = coefficients
            .into_iter()
            .filter_map(|((row, col), value)| (value != 0.0).then_some((row, col, value)))
            .collect();
        if state.len() != node_count + voltage_source_rows.len() {
            return Err(CircuitError::NonFiniteSolution);
        }
        Ok((entries, rhs))
    }

    fn nonlinear_residual_rows(
        &self,
        node_indices: &BTreeMap<NodeId, usize>,
        voltage_source_rows: &BTreeMap<&str, usize>,
        state: &[f64],
    ) -> Result<Vec<NonlinearResidualRow>, CircuitError> {
        if state.iter().any(|value| !value.is_finite()) {
            return Err(CircuitError::NonFiniteSolution);
        }
        let dimension = state.len();
        let mut row_sum = vec![CompensatedSum::default(); dimension];
        let mut row_magnitude = vec![0.0; dimension];
        let mut rhs_values = vec![CompensatedSum::default(); dimension];

        let mut add_term = |row: usize, term: f64, scale_term: f64| -> Result<(), CircuitError> {
            if !row_sum[row].add(term) {
                return Err(CircuitError::NonFiniteAssembledSystem);
            }
            row_magnitude[row] += scale_term;
            if !row_magnitude[row].is_finite() {
                return Err(CircuitError::NonFiniteAssembledSystem);
            }
            Ok(())
        };
        for element in &self.elements {
            match element {
                Element::Resistor {
                    positive,
                    negative,
                    resistance,
                    ..
                } => {
                    let current = terminal_voltage_from_state(
                        node_index(positive, node_indices),
                        node_index(negative, node_indices),
                        state,
                    ) / resistance.get();
                    add_branch_current(
                        node_index(positive, node_indices),
                        node_index(negative, node_indices),
                        current,
                        &mut add_term,
                    )?;
                }
                Element::CurrentSource {
                    positive,
                    negative,
                    current,
                    ..
                } => {
                    // The residual is assembled as A*x - b. A p->n current
                    // source injects -I at p and +I at n in the MNA RHS.
                    if let Some(positive) = node_index(positive, node_indices) {
                        if !rhs_values[positive].add(-current.get()) {
                            return Err(CircuitError::NonFiniteAssembledSystem);
                        }
                    }
                    if let Some(negative) = node_index(negative, node_indices) {
                        if !rhs_values[negative].add(current.get()) {
                            return Err(CircuitError::NonFiniteAssembledSystem);
                        }
                    }
                }
                Element::VoltageSource {
                    positive,
                    negative,
                    voltage,
                    id,
                } => {
                    let row = voltage_source_rows[id.as_str()];
                    add_branch_current(
                        node_index(positive, node_indices),
                        node_index(negative, node_indices),
                        state[row],
                        &mut add_term,
                    )?;
                    let positive_voltage =
                        node_voltage_index(node_index(positive, node_indices), state);
                    let negative_voltage =
                        node_voltage_index(node_index(negative, node_indices), state);
                    add_term(row, positive_voltage, positive_voltage.abs())?;
                    add_term(row, -negative_voltage, negative_voltage.abs())?;
                    if !rhs_values[row].add(voltage.get()) {
                        return Err(CircuitError::NonFiniteAssembledSystem);
                    }
                }
                Element::ShockleyDiode {
                    anode, cathode, id, ..
                } => {
                    let anode_index = node_index(anode, node_indices);
                    let cathode_index = node_index(cathode, node_indices);
                    let voltage = terminal_voltage_from_state(anode_index, cathode_index, state);
                    let evaluation = shockley_terminal_evaluation(element, voltage)?;
                    let current = evaluation.current;
                    if let Some(reverse_terms) =
                        shockley_reverse_terms(element, voltage, evaluation)?
                    {
                        let scale = current.abs();
                        if let Some(anode) = anode_index {
                            add_term(anode, -reverse_terms.saturation_current, scale)?;
                            add_term(anode, reverse_terms.exponential_current, 0.0)?;
                        }
                        if let Some(cathode) = cathode_index {
                            add_term(cathode, reverse_terms.saturation_current, scale)?;
                            add_term(cathode, -reverse_terms.exponential_current, 0.0)?;
                        }
                    } else {
                        add_branch_current(anode_index, cathode_index, current, &mut add_term)
                            .map_err(|error| match error {
                                CircuitError::NonFiniteAssembledSystem => {
                                    CircuitError::NonFiniteDiodeEvaluation(id.clone())
                                }
                                other => other,
                            })?;
                    }
                }
            }
        }

        let mut rows = Vec::with_capacity(dimension);
        for row in 0..dimension {
            let mut equation_residual = row_sum[row];
            if !equation_residual.add(-rhs_values[row].high)
                || !equation_residual.add(-rhs_values[row].low)
            {
                return Err(CircuitError::NonFiniteAssembledSystem);
            }
            let signed_residual = -equation_residual.total();
            let residual = signed_residual.abs();
            let rhs_magnitude = rhs_values[row].total().abs();
            let denominator = row_magnitude[row] + rhs_magnitude;
            if !residual.is_finite() || !denominator.is_finite() {
                return Err(CircuitError::NonFiniteAssembledSystem);
            }
            rows.push(NonlinearResidualRow {
                signed_residual,
                componentwise_scale: denominator,
            });
        }
        Ok(rows)
    }

    fn nonlinear_worst_residual_row(
        &self,
        rows: &[NonlinearResidualRow],
        node_count: usize,
        voltage_source_rows: &BTreeMap<&str, usize>,
        evaluation: DcNewtonResidualEvaluation,
    ) -> Result<Option<DcNewtonWorstResidualRow>, CircuitError> {
        let mut worst: Option<(usize, f64)> = None;
        for (index, row) in rows.iter().enumerate() {
            let eta = if row.componentwise_scale == 0.0 {
                if row.signed_residual == 0.0 {
                    0.0
                } else {
                    f64::INFINITY
                }
            } else {
                row.signed_residual.abs() / row.componentwise_scale
            };
            if eta.is_nan() {
                return Err(CircuitError::NonFiniteAssembledSystem);
            }
            if worst.is_none_or(|(_, current_eta)| eta > current_eta) {
                worst = Some((index, eta));
            }
        }
        let Some((row_index, componentwise_backward_error)) = worst else {
            return Ok(None);
        };

        let (location, kind) = if row_index < node_count {
            let node = self
                .nodes
                .iter()
                .nth(row_index)
                .cloned()
                .ok_or(CircuitError::NonFiniteAssembledSystem)?;
            (DcNewtonResidualLocation::Kcl(node), MnaResidualRowKind::Kcl)
        } else {
            let source_id = voltage_source_rows
                .iter()
                .find_map(|(id, &index)| (index == row_index).then_some((*id).to_owned()))
                .ok_or(CircuitError::NonFiniteAssembledSystem)?;
            (
                DcNewtonResidualLocation::VoltageConstraint(source_id),
                MnaResidualRowKind::VoltageConstraint,
            )
        };
        let row = rows
            .get(row_index)
            .ok_or(CircuitError::NonFiniteAssembledSystem)?;
        let residual = match kind {
            MnaResidualRowKind::Kcl => MnaResidualValue::Amps(
                Amps::new(row.signed_residual)
                    .map_err(|_| CircuitError::NonFiniteAssembledSystem)?,
            ),
            MnaResidualRowKind::VoltageConstraint => MnaResidualValue::Volts(
                Volts::new(row.signed_residual)
                    .map_err(|_| CircuitError::NonFiniteAssembledSystem)?,
            ),
        };
        let scale = match kind {
            MnaResidualRowKind::Kcl => MnaResidualValue::Amps(
                Amps::new(row.componentwise_scale)
                    .map_err(|_| CircuitError::NonFiniteAssembledSystem)?,
            ),
            MnaResidualRowKind::VoltageConstraint => MnaResidualValue::Volts(
                Volts::new(row.componentwise_scale)
                    .map_err(|_| CircuitError::NonFiniteAssembledSystem)?,
            ),
        };
        Ok(Some(DcNewtonWorstResidualRow {
            row: row_index,
            location,
            evaluation,
            residual,
            scale,
            componentwise_backward_error,
        }))
    }

    fn nonlinear_solution(
        &self,
        node_indices: &BTreeMap<NodeId, usize>,
        voltage_source_rows: &BTreeMap<&str, usize>,
        dimension: usize,
        state: &[f64],
        backward_error: f64,
        nonzero_count: usize,
    ) -> Result<DcSolution, CircuitError> {
        let mut node_voltages = BTreeMap::new();
        for (node, index) in node_indices {
            node_voltages.insert(
                node.clone(),
                Volts::new(state[*index]).map_err(|_| CircuitError::NonFiniteSolution)?,
            );
        }
        let mut branch_currents = BTreeMap::new();
        for element in &self.elements {
            let current = match element {
                Element::Resistor {
                    positive,
                    negative,
                    resistance,
                    ..
                } => {
                    (node_voltage(positive, &node_voltages)
                        - node_voltage(negative, &node_voltages))
                        / resistance.get()
                }
                Element::CurrentSource { current, .. } => current.get(),
                Element::VoltageSource { .. } => state[voltage_source_rows[element.id()]],
                Element::ShockleyDiode {
                    anode, cathode, id, ..
                } => {
                    let voltage =
                        node_voltage(anode, &node_voltages) - node_voltage(cathode, &node_voltages);
                    shockley_current_and_conductance(element, voltage)
                        .map_err(|error| match error {
                            CircuitError::NonFiniteDiodeEvaluation(_) => {
                                CircuitError::NonFiniteDiodeEvaluation(id.clone())
                            }
                            other => other,
                        })?
                        .0
                }
            };
            branch_currents.insert(
                element.id().to_owned(),
                Amps::new(current).map_err(|_| CircuitError::NonFiniteSolution)?,
            );
        }
        Ok(DcSolution {
            node_voltages,
            branch_currents,
            componentwise_backward_error: backward_error,
            matrix_order: dimension,
            nonzero_count,
        })
    }

    fn validate_element(
        &self,
        id: &str,
        positive: &NodeId,
        negative: &NodeId,
    ) -> Result<(), CircuitError> {
        if id.is_empty() || id.trim() != id || id.bytes().any(|byte| byte.is_ascii_whitespace()) {
            return Err(CircuitError::InvalidElementId(id.to_owned()));
        }
        if self.element_ids.contains(id) {
            return Err(CircuitError::DuplicateElement(id.to_owned()));
        }
        for node in [positive, negative] {
            if let NodeId::Named(_) = node {
                if !self.nodes.contains(node) {
                    return Err(CircuitError::UnknownNode(node.clone()));
                }
            }
        }
        if positive == negative {
            return Err(CircuitError::SameTerminalNodes {
                element: id.to_owned(),
                node: positive.clone(),
            });
        }
        Ok(())
    }

    fn insert_element(&mut self, id: &str, element: Element) {
        self.element_ids.insert(id.to_owned());
        self.elements.push(element);
    }

    fn validate_ground_reference(&self) -> Result<(), CircuitError> {
        if self.elements.iter().any(|element| {
            let (positive, negative) = element.terminals();
            positive == &NodeId::Ground || negative == &NodeId::Ground
        }) {
            Ok(())
        } else {
            Err(CircuitError::MissingGroundReference)
        }
    }

    fn validate_floating_nodes(&self) -> Result<(), CircuitError> {
        let nodes: Vec<&NodeId> = self.nodes.iter().collect();
        let ground_index = nodes.len();
        let mut sets = DisjointSets::new(nodes.len() + 1);
        let indices: BTreeMap<&NodeId, usize> = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (*node, index))
            .collect();
        for element in &self.elements {
            if matches!(
                element,
                Element::Resistor { .. }
                    | Element::VoltageSource { .. }
                    | Element::ShockleyDiode { .. }
            ) {
                let (positive, negative) = element.terminals();
                let p = terminal_index(positive, &indices, ground_index);
                let n = terminal_index(negative, &indices, ground_index);
                sets.union(p, n);
            }
        }
        let ground_root = sets.find(ground_index);
        let mut floating = Vec::new();
        for (index, node) in nodes.iter().enumerate() {
            if sets.find(index) != ground_root {
                floating.push((*node).clone());
            }
        }
        if floating.is_empty() {
            Ok(())
        } else {
            Err(CircuitError::FloatingNodes(floating))
        }
    }

    fn voltage_source_constraint_sets(&self) -> Result<WeightedDisjointSets, CircuitError> {
        let ground_index = self.nodes.len();
        let indices: BTreeMap<&NodeId, usize> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node, index))
            .collect();
        let mut sets = WeightedDisjointSets::new(ground_index + 1);
        for element in &self.elements {
            if let Element::VoltageSource {
                positive,
                negative,
                voltage,
                id,
            } = element
            {
                let p = terminal_index(positive, &indices, ground_index);
                let n = terminal_index(negative, &indices, ground_index);
                match sets.impose_difference(p, n, voltage.get()) {
                    VoltageConstraintResult::Merged => {}
                    VoltageConstraintResult::Redundant => {
                        return Err(CircuitError::RedundantVoltageConstraint(id.clone()));
                    }
                    VoltageConstraintResult::Inconsistent(residual_volts) => {
                        return Err(CircuitError::InconsistentVoltageConstraints {
                            element: id.clone(),
                            residual_volts,
                        });
                    }
                    VoltageConstraintResult::NonFinite => {
                        return Err(CircuitError::NonFiniteVoltageConstraint(id.clone()));
                    }
                }
            }
        }
        Ok(sets)
    }

    /// Returns initial node potentials only for ideal-source constraint
    /// components that include ground. Nodes in all other source components
    /// retain the zero initial gauge. This does not project subsequent solver
    /// iterates onto the source constraints.
    fn source_referenced_node_potentials(&self) -> Result<BTreeMap<NodeId, f64>, CircuitError> {
        let ground_index = self.nodes.len();
        let mut sets = self.voltage_source_constraint_sets()?;
        let (ground_root, ground_offset) = sets
            .find(ground_index)
            .ok_or(CircuitError::NonFiniteSolution)?;
        let mut potentials = BTreeMap::new();
        for (index, node) in self.nodes.iter().enumerate() {
            let (root, offset) = sets.find(index).ok_or(CircuitError::NonFiniteSolution)?;
            if root == ground_root {
                let potential = offset
                    .sub(ground_offset)
                    .and_then(CompensatedVoltage::to_f64)
                    .ok_or(CircuitError::NonFiniteSolution)?;
                potentials.insert(node.clone(), potential);
            }
        }
        Ok(potentials)
    }

    fn validate_voltage_source_constraints(&self) -> Result<(), CircuitError> {
        self.voltage_source_constraint_sets().map(|_| ())
    }
}

/// Result of a successful DC MNA solve.
#[derive(Clone, Debug, PartialEq)]
pub struct DcSolution {
    node_voltages: BTreeMap<NodeId, Volts>,
    branch_currents: BTreeMap<String, Amps>,
    componentwise_backward_error: f64,
    matrix_order: usize,
    nonzero_count: usize,
}

impl DcSolution {
    /// Returns a solved node potential. Ground is always exactly zero volts.
    pub fn node_voltage(&self, node: &NodeId) -> Option<Volts> {
        if *node == NodeId::Ground {
            Some(Volts::ZERO)
        } else {
            self.node_voltages.get(node).copied()
        }
    }

    /// Returns a branch current, positive from the element's positive terminal
    /// to its negative terminal.
    pub fn branch_current(&self, element_id: &str) -> Option<Amps> {
        self.branch_currents.get(element_id).copied()
    }

    /// Maximum componentwise backward error of the original DC equations.
    ///
    /// For linear circuits this is
    /// `max_i |b_i - (Ax)_i| / (|b_i| + Σ_j |A_ij x_j|)`. When a Shockley diode
    /// is present, the residual reevaluates its nonlinear branch current at the
    /// solved voltage instead of measuring only the final tangent system. The
    /// result is dimensionless and does not by itself guarantee a small
    /// solution error for an ill-conditioned system.
    pub const fn componentwise_backward_error(&self) -> f64 {
        self.componentwise_backward_error
    }

    /// Number of non-ground node-voltage and ideal voltage-source current unknowns.
    pub const fn matrix_order(&self) -> usize {
        self.matrix_order
    }

    /// Number of nonzero coefficients in the assembled sparse matrix.
    pub const fn nonzero_count(&self) -> usize {
        self.nonzero_count
    }
}

/// Invalid input, singular topology, or numerical failure from a DC solve.
#[derive(Clone, Debug, PartialEq)]
pub enum CircuitError {
    InvalidNodeName(String),
    DuplicateNode(NodeId),
    UnknownNode(NodeId),
    InvalidElementId(String),
    DuplicateElement(String),
    SameTerminalNodes {
        element: String,
        node: NodeId,
    },
    InvalidResistance {
        element: String,
        ohms: f64,
    },
    InvalidConductance {
        element: String,
        siemens: f64,
    },
    InvalidDiodeParameter {
        element: String,
        parameter: &'static str,
        value: f64,
    },
    NonFiniteSource {
        element: String,
        value: f64,
    },
    MissingGroundReference,
    FloatingNodes(Vec<NodeId>),
    RedundantVoltageConstraint(String),
    InconsistentVoltageConstraints {
        element: String,
        residual_volts: f64,
    },
    NonFiniteVoltageConstraint(String),
    /// Faer's numeric sparse LU did not find a pivot at this zero-based
    /// elimination index. This outcome does not identify whether the cause is
    /// structural or value-dependent.
    SparsePivotNotFound {
        pivot: usize,
    },
    NonFiniteAssembledSystem,
    NonFiniteSolution,
    SparseBackendFailure(String),
    InvalidDcNewtonOptions(&'static str),
    DiodeCurrentOutOfRange {
        element: String,
        log_current: f64,
    },
    DiodeConductanceOutOfRange {
        element: String,
        log_conductance: f64,
    },
    DiodeSeriesInversionDidNotConverge {
        element: String,
        relative_residual: f64,
        iterations: usize,
    },
    NonFiniteDiodeEvaluation(String),
    DcNewtonDidNotConverge {
        iterations: usize,
        backward_error: f64,
        diagnostics: DcNewtonFailureDiagnostics,
    },
    DcNewtonLineSearchFailed {
        iteration: usize,
        backward_error: f64,
        diagnostics: DcNewtonFailureDiagnostics,
    },
    UnexpectedNonlinearElement(String),
    BackwardErrorTooLarge {
        value: f64,
        tolerance: f64,
    },
}

impl fmt::Display for CircuitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNodeName(name) => write!(f, "invalid node name {name:?}"),
            Self::DuplicateNode(node) => write!(f, "node {node} was declared more than once"),
            Self::UnknownNode(node) => write!(f, "node {node} has not been declared"),
            Self::InvalidElementId(id) => write!(f, "invalid element identifier {id:?}"),
            Self::DuplicateElement(id) => write!(f, "element identifier {id:?} is duplicated"),
            Self::SameTerminalNodes { element, node } => {
                write!(
                    f,
                    "element {element:?} has identical terminals at node {node}"
                )
            }
            Self::InvalidResistance { element, ohms } => write!(
                f,
                "resistor {element:?} requires finite positive resistance, got {ohms} Ω"
            ),
            Self::InvalidConductance { element, siemens } => write!(
                f,
                "resistor {element:?} produced non-finite conductance {siemens} S"
            ),
            Self::InvalidDiodeParameter {
                element,
                parameter,
                value,
            } if *parameter == "series resistance" => write!(
                f,
                "diode {element:?} requires finite nonnegative {parameter}, got {value}"
            ),
            Self::InvalidDiodeParameter {
                element,
                parameter,
                value,
            } => write!(
                f,
                "diode {element:?} requires finite positive {parameter}, got {value}"
            ),
            Self::NonFiniteSource { element, value } => {
                write!(f, "source {element:?} has non-finite value {value}")
            }
            Self::MissingGroundReference => {
                f.write_str("the circuit has no element terminal connected to ground")
            }
            Self::FloatingNodes(nodes) => {
                write!(f, "floating nodes are not referenced to ground: {nodes:?}")
            }
            Self::RedundantVoltageConstraint(id) => write!(
                f,
                "ideal voltage source {id:?} closes a consistent but redundant voltage-constraint loop"
            ),
            Self::InconsistentVoltageConstraints {
                element,
                residual_volts,
            } => write!(
                f,
                "ideal voltage source {element:?} closes an inconsistent voltage-constraint loop (residual {residual_volts:e} V)"
            ),
            Self::NonFiniteVoltageConstraint(element) => write!(
                f,
                "ideal voltage source {element:?} caused non-finite voltage-constraint arithmetic"
            ),
            Self::SparsePivotNotFound { pivot } => write!(
                f,
                "the sparse MNA LU factorization found no pivot at zero-based index {pivot}"
            ),
            Self::NonFiniteAssembledSystem => {
                f.write_str("assembled MNA system contains non-finite values")
            }
            Self::NonFiniteSolution => f.write_str("the MNA solve produced a non-finite solution"),
            Self::SparseBackendFailure(message) => write!(f, "sparse LU backend failed: {message}"),
            Self::InvalidDcNewtonOptions(parameter) => {
                write!(f, "invalid DC Newton option {parameter}")
            }
            Self::DiodeCurrentOutOfRange {
                element,
                log_current,
            } => write!(
                f,
                "Shockley diode {element:?} forward current is outside finite f64 range (log magnitude {log_current:e})"
            ),
            Self::DiodeConductanceOutOfRange {
                element,
                log_conductance,
            } => write!(
                f,
                "Shockley diode {element:?} differential conductance is outside finite f64 range (log magnitude {log_conductance:e})"
            ),
            Self::DiodeSeriesInversionDidNotConverge {
                element,
                relative_residual,
                iterations,
            } => write!(
                f,
                "Shockley diode {element:?} series-resistance inversion did not converge after {iterations} bisection iterations (relative residual {relative_residual:e})"
            ),
            Self::NonFiniteDiodeEvaluation(element) => write!(
                f,
                "Shockley diode {element:?} produced non-finite current or conductance"
            ),
            Self::DcNewtonDidNotConverge {
                iterations,
                backward_error,
                diagnostics,
            } => write!(
                f,
                "DC Newton solve did not converge after {iterations} iterations (componentwise backward error {backward_error:e}; {diagnostics})"
            ),
            Self::DcNewtonLineSearchFailed {
                iteration,
                backward_error,
                diagnostics,
            } => write!(
                f,
                "DC Newton line search failed at iteration {iteration} (componentwise backward error {backward_error:e}; {diagnostics})"
            ),
            Self::UnexpectedNonlinearElement(element) => write!(
                f,
                "nonlinear element {element:?} reached the linear-only DC assembly"
            ),
            Self::BackwardErrorTooLarge { value, tolerance } => write!(
                f,
                "componentwise MNA backward error {value:e} exceeds tolerance {tolerance:e}"
            ),
        }
    }
}

impl std::error::Error for CircuitError {}

#[derive(Clone, Debug)]
enum Element {
    Resistor {
        id: String,
        positive: NodeId,
        negative: NodeId,
        resistance: Ohms,
    },
    VoltageSource {
        id: String,
        positive: NodeId,
        negative: NodeId,
        voltage: Volts,
    },
    CurrentSource {
        id: String,
        positive: NodeId,
        negative: NodeId,
        current: Amps,
    },
    ShockleyDiode {
        id: String,
        anode: NodeId,
        cathode: NodeId,
        saturation_current: Amps,
        emission_coefficient: f64,
        temperature: Kelvins,
        series_resistance: Ohms,
    },
}

impl Element {
    fn id(&self) -> &str {
        match self {
            Self::Resistor { id, .. }
            | Self::VoltageSource { id, .. }
            | Self::CurrentSource { id, .. }
            | Self::ShockleyDiode { id, .. } => id,
        }
    }

    fn terminals(&self) -> (&NodeId, &NodeId) {
        match self {
            Self::Resistor {
                positive, negative, ..
            }
            | Self::VoltageSource {
                positive, negative, ..
            }
            | Self::CurrentSource {
                positive, negative, ..
            } => (positive, negative),
            Self::ShockleyDiode { anode, cathode, .. } => (anode, cathode),
        }
    }
}

fn node_index(node: &NodeId, indices: &BTreeMap<NodeId, usize>) -> Option<usize> {
    match node {
        NodeId::Ground => None,
        NodeId::Named(_) => indices.get(node).copied(),
    }
}

fn node_voltage(node: &NodeId, voltages: &BTreeMap<NodeId, Volts>) -> f64 {
    match node {
        NodeId::Ground => 0.0,
        NodeId::Named(_) => voltages.get(node).map_or(f64::NAN, |value| value.get()),
    }
}

fn stamp_conductance(
    coefficients: &mut BTreeMap<(usize, usize), f64>,
    positive: Option<usize>,
    negative: Option<usize>,
    conductance: f64,
    element: &str,
) -> Result<(), CircuitError> {
    if let Some(p) = positive {
        add_coefficient(coefficients, p, p, conductance, element)?;
    }
    if let Some(n) = negative {
        add_coefficient(coefficients, n, n, conductance, element)?;
    }
    if let (Some(p), Some(n)) = (positive, negative) {
        add_coefficient(coefficients, p, n, -conductance, element)?;
        add_coefficient(coefficients, n, p, -conductance, element)?;
    }
    Ok(())
}

fn stamp_incidence(
    coefficients: &mut BTreeMap<(usize, usize), f64>,
    node: Option<usize>,
    branch: usize,
    value: f64,
    element: &str,
) -> Result<(), CircuitError> {
    if let Some(node) = node {
        add_coefficient(coefficients, node, branch, value, element)?;
        add_coefficient(coefficients, branch, node, value, element)?;
    }
    Ok(())
}

fn add_coefficient(
    coefficients: &mut BTreeMap<(usize, usize), f64>,
    row: usize,
    col: usize,
    value: f64,
    element: &str,
) -> Result<(), CircuitError> {
    let entry = coefficients.entry((row, col)).or_default();
    *entry += value;
    if !entry.is_finite() {
        return Err(CircuitError::NonFiniteAssembledSystem);
    }
    if !value.is_finite() {
        return Err(CircuitError::InvalidConductance {
            element: element.to_owned(),
            siemens: value,
        });
    }
    Ok(())
}

fn node_voltage_index(node: Option<usize>, state: &[f64]) -> f64 {
    node.map_or(0.0, |index| state[index])
}

fn terminal_voltage_from_state(
    positive: Option<usize>,
    negative: Option<usize>,
    state: &[f64],
) -> f64 {
    node_voltage_index(positive, state) - node_voltage_index(negative, state)
}

fn add_branch_current(
    positive: Option<usize>,
    negative: Option<usize>,
    current: f64,
    add_term: &mut impl FnMut(usize, f64, f64) -> Result<(), CircuitError>,
) -> Result<(), CircuitError> {
    if !current.is_finite() {
        return Err(CircuitError::NonFiniteAssembledSystem);
    }
    if let Some(positive) = positive {
        add_term(positive, current, current.abs())?;
    }
    if let Some(negative) = negative {
        add_term(negative, -current, current.abs())?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
struct ShockleyTerminalEvaluation {
    junction_voltage: f64,
    current: f64,
    conductance: f64,
}

/// Returns the Shockley terminal current and its differential conductance.
/// Zero series resistance follows the ideal junction law. No exponential
/// limiting or gmin conductance is added.
fn shockley_current_and_conductance(
    element: &Element,
    terminal_voltage: f64,
) -> Result<(f64, f64), CircuitError> {
    let evaluation = shockley_terminal_evaluation(element, terminal_voltage)?;
    Ok((evaluation.current, evaluation.conductance))
}

#[derive(Clone, Copy, Debug)]
struct ShockleyReverseTerms {
    saturation_current: f64,
    exponential_current: f64,
    tangent_correction: f64,
}

/// Splits the reverse Shockley current and tangent intercept, where rounding
/// `-Is + small correction` can erase the correction. With series resistance,
/// the current correction is evaluated at junction voltage while the tangent
/// correction uses terminal conductance and terminal voltage. Zero bias has
/// an exact `Is` special case; near-zero negative bias stays on direct `expm1`.
fn shockley_reverse_terms(
    element: &Element,
    terminal_voltage: f64,
    evaluation: ShockleyTerminalEvaluation,
) -> Result<Option<ShockleyReverseTerms>, CircuitError> {
    let Element::ShockleyDiode {
        series_resistance, ..
    } = element
    else {
        return Err(CircuitError::UnexpectedNonlinearElement(
            element.id().to_owned(),
        ));
    };
    let (_, saturation_current, _, exponent) =
        shockley_junction_parameters(element, evaluation.junction_voltage)?;
    if exponent == 0.0 {
        // exp(0) and exp(0)*(1-0) are exactly one; preserve the exact Is
        // representation instead of introducing a log/exp round-trip.
        return Ok(Some(ShockleyReverseTerms {
            saturation_current,
            exponential_current: saturation_current,
            tangent_correction: saturation_current,
        }));
    }
    if exponent >= -1.0 {
        // Near zero, subtracting Is from Is*exp(x) is ill-conditioned and
        // adding x to ln(Is) can round x away. Keep the direct expm1 path
        // until the current correction is large enough to resolve safely.
        return Ok(None);
    }
    let log_saturation = saturation_current.ln();
    let exponential_current = if exponent == f64::NEG_INFINITY {
        0.0
    } else {
        (log_saturation + exponent).exp()
    };
    let tangent_correction = if series_resistance.get() == 0.0 {
        // Preserve the ideal-junction expression (and its numerical path)
        // exactly for the established Rs=0 reverse handling.
        if exponent == f64::NEG_INFINITY {
            0.0
        } else {
            (log_saturation + exponent + (-exponent).ln_1p()).exp()
        }
    } else {
        // I - gV = -Is + [Is*exp(x) - g_terminal*V_terminal]. For x < -1,
        // V_terminal is negative, so these two correction terms add rather
        // than cancel. Use the terminal differential conductance, which is
        // the derivative of the terminal law after Rs is included.
        exponential_current - evaluation.conductance * terminal_voltage
    };
    if !exponential_current.is_finite() || !tangent_correction.is_finite() {
        return Err(CircuitError::NonFiniteDiodeEvaluation(
            element.id().to_owned(),
        ));
    }
    Ok(Some(ShockleyReverseTerms {
        saturation_current,
        exponential_current,
        tangent_correction,
    }))
}

fn shockley_terminal_evaluation(
    element: &Element,
    terminal_voltage: f64,
) -> Result<ShockleyTerminalEvaluation, CircuitError> {
    let Element::ShockleyDiode {
        id,
        series_resistance,
        ..
    } = element
    else {
        return Err(CircuitError::UnexpectedNonlinearElement(
            element.id().to_owned(),
        ));
    };
    if !terminal_voltage.is_finite() {
        return Err(CircuitError::NonFiniteDiodeEvaluation(id.clone()));
    }
    if series_resistance.get() == 0.0 {
        let (current, conductance) =
            shockley_junction_current_and_conductance(element, terminal_voltage)?;
        return Ok(ShockleyTerminalEvaluation {
            junction_voltage: terminal_voltage,
            current,
            conductance,
        });
    }

    // Invert V_terminal = V_junction + Rs*I(V_junction). This law is
    // strictly increasing and the root lies between zero and terminal voltage.
    // Bisection avoids overflowing the ideal junction law at the upper end of
    // a forward-biased bracket when the external series resistance limits the
    // actual terminal current to a representable value.
    let (mut lower, mut upper) = if terminal_voltage >= 0.0 {
        (0.0, terminal_voltage)
    } else {
        (terminal_voltage, 0.0)
    };
    // 2200 covers the full finite binary64 exponent range from MAX down to
    // adjacent subnormals. Ordinary engineering voltages stop much earlier
    // when the endpoints become adjacent floats; the larger cap also prevents
    // silently returning a poor bracket for extreme but representable inputs.
    let mut iterations = 0;
    for _ in 0..2200 {
        iterations += 1;
        let midpoint = lower + (upper - lower) * 0.5;
        if midpoint == lower || midpoint == upper {
            break;
        }
        let current = match shockley_junction_current(element, midpoint) {
            Ok(current) => current,
            Err(CircuitError::DiodeCurrentOutOfRange { .. }) if midpoint > 0.0 => {
                upper = midpoint;
                continue;
            }
            // A finite junction voltage divided by a very small thermal
            // voltage can itself overflow the exponent. That is likewise a
            // positive-side bracket point, not evidence that the
            // series-limited terminal current is unrepresentable.
            Err(CircuitError::NonFiniteDiodeEvaluation(_)) if midpoint > 0.0 => {
                upper = midpoint;
                continue;
            }
            Err(error) => return Err(error),
        };
        let residual = midpoint + series_resistance.get() * current - terminal_voltage;
        if residual.is_nan() {
            return Err(CircuitError::NonFiniteDiodeEvaluation(id.clone()));
        }
        if residual <= 0.0 {
            lower = midpoint;
        } else {
            upper = midpoint;
        }
    }
    // Select the endpoint with the smaller original constitutive-equation
    // residual. The midpoint can round to zero when the root is subnormal.
    let mut best: Option<(f64, f64, f64)> = None;
    for junction_voltage in [lower, upper] {
        let current = match shockley_junction_current(element, junction_voltage) {
            Ok(current) => current,
            Err(CircuitError::DiodeCurrentOutOfRange { .. })
            | Err(CircuitError::NonFiniteDiodeEvaluation(_))
                if junction_voltage > 0.0 =>
            {
                continue;
            }
            Err(error) => return Err(error),
        };
        let series_drop = series_resistance.get() * current;
        let reconstructed_terminal_voltage = junction_voltage + series_drop;
        if !series_drop.is_finite() || !reconstructed_terminal_voltage.is_finite() {
            continue;
        }
        let residual = reconstructed_terminal_voltage - terminal_voltage;
        if !residual.is_finite() {
            continue;
        }
        let relative_residual = relative_series_inversion_residual(
            residual,
            junction_voltage,
            series_drop,
            terminal_voltage,
        );
        if best.is_none_or(|(best_residual, _, _)| relative_residual < best_residual) {
            best = Some((relative_residual, junction_voltage, current));
        }
    }
    let Some((relative_residual, junction_voltage, current)) = best else {
        return Err(CircuitError::NonFiniteDiodeEvaluation(id.clone()));
    };
    if relative_residual > MAX_COMPONENTWISE_BACKWARD_ERROR {
        return Err(CircuitError::DiodeSeriesInversionDidNotConverge {
            element: id.clone(),
            relative_residual,
            iterations,
        });
    }
    let conductance =
        shockley_terminal_conductance(element, junction_voltage, series_resistance.get())?;
    Ok(ShockleyTerminalEvaluation {
        junction_voltage,
        current,
        conductance,
    })
}

fn relative_series_inversion_residual(
    residual: f64,
    junction_voltage: f64,
    series_drop: f64,
    terminal_voltage: f64,
) -> f64 {
    let scale = junction_voltage
        .abs()
        .max(series_drop.abs())
        .max(terminal_voltage.abs());
    if scale == 0.0 {
        return if residual == 0.0 { 0.0 } else { f64::INFINITY };
    }
    let normalized_scale =
        junction_voltage.abs() / scale + series_drop.abs() / scale + terminal_voltage.abs() / scale;
    (residual.abs() / scale) / normalized_scale
}

fn shockley_junction_current_and_conductance(
    element: &Element,
    diode_voltage: f64,
) -> Result<(f64, f64), CircuitError> {
    let current = shockley_junction_current(element, diode_voltage)?;
    let conductance = shockley_junction_conductance(element, diode_voltage)?;
    Ok((current, conductance))
}

fn shockley_junction_current(element: &Element, diode_voltage: f64) -> Result<f64, CircuitError> {
    let (id, saturation, _, exponent) = shockley_junction_parameters(element, diode_voltage)?;
    let current = if exponent > 50.0 {
        // For large positive arguments, compute Is*(exp(x)-1) in log space so
        // exp(x) need not fit in f64 when the product still does.
        let log_current = saturation.ln() + exponent + (-(-exponent).exp()).ln_1p();
        if !log_current.is_finite() || log_current > f64::MAX.ln() {
            return Err(CircuitError::DiodeCurrentOutOfRange {
                element: id.to_owned(),
                log_current,
            });
        }
        log_current.exp()
    } else {
        saturation * exponent.exp_m1()
    };
    if !current.is_finite() {
        return Err(CircuitError::DiodeCurrentOutOfRange {
            element: id.to_owned(),
            log_current: saturation.ln() + exponent.exp_m1().abs().ln(),
        });
    }
    Ok(current)
}

fn shockley_junction_conductance(
    element: &Element,
    diode_voltage: f64,
) -> Result<f64, CircuitError> {
    let (id, saturation, emission_voltage, exponent) =
        shockley_junction_parameters(element, diode_voltage)?;
    let log_conductance = saturation.ln() - emission_voltage.ln() + exponent;
    if log_conductance.is_nan() || log_conductance > f64::MAX.ln() {
        return Err(CircuitError::DiodeConductanceOutOfRange {
            element: id.to_owned(),
            log_conductance,
        });
    }
    let conductance = log_conductance.exp();
    if !conductance.is_finite() {
        return Err(CircuitError::NonFiniteDiodeEvaluation(id.to_owned()));
    }
    Ok(conductance)
}

fn shockley_terminal_conductance(
    element: &Element,
    junction_voltage: f64,
    series_resistance: f64,
) -> Result<f64, CircuitError> {
    let (id, saturation, emission_voltage, exponent) =
        shockley_junction_parameters(element, junction_voltage)?;
    let log_junction_conductance = saturation.ln() - emission_voltage.ln() + exponent;
    let log_series_product = series_resistance.ln() + log_junction_conductance;
    // Compute log(g_j / (1 + Rs*g_j)) without forming an overflowing g_j or
    // Rs*g_j. For large forward bias the differential conductance approaches
    // 1/Rs; for reverse bias it remains the Shockley junction conductance.
    let log_conductance = if log_series_product > 0.0 {
        -series_resistance.ln() - (-log_series_product).exp().ln_1p()
    } else {
        log_junction_conductance - log_series_product.exp().ln_1p()
    };
    if log_conductance.is_nan() || log_conductance > f64::MAX.ln() {
        return Err(CircuitError::DiodeConductanceOutOfRange {
            element: id.to_owned(),
            log_conductance,
        });
    }
    let conductance = log_conductance.exp();
    if !conductance.is_finite() {
        return Err(CircuitError::NonFiniteDiodeEvaluation(id.to_owned()));
    }
    Ok(conductance)
}

fn shockley_junction_parameters(
    element: &Element,
    diode_voltage: f64,
) -> Result<(&str, f64, f64, f64), CircuitError> {
    let Element::ShockleyDiode {
        id,
        saturation_current,
        emission_coefficient,
        temperature,
        ..
    } = element
    else {
        return Err(CircuitError::UnexpectedNonlinearElement(
            element.id().to_owned(),
        ));
    };
    if !diode_voltage.is_finite() {
        return Err(CircuitError::NonFiniteDiodeEvaluation(id.clone()));
    }
    let thermal_voltage = BOLTZMANN_OVER_ELEMENTARY_CHARGE_V_PER_K * temperature.get();
    let emission_voltage = emission_coefficient * thermal_voltage;
    if !emission_voltage.is_finite() || emission_voltage <= 0.0 {
        return Err(CircuitError::NonFiniteDiodeEvaluation(id.clone()));
    }
    let exponent = diode_voltage / emission_voltage;
    if exponent.is_nan() {
        return Err(CircuitError::NonFiniteDiodeEvaluation(id.clone()));
    }
    Ok((id, saturation_current.get(), emission_voltage, exponent))
}

/// Thin private boundary around faer's sparse LU backend; the input and output
/// use crate-owned COO/RHS data so another backend can be compared later.
fn solve_sparse_lu(
    dimension: usize,
    entries: &[(usize, usize, f64)],
    rhs: &[f64],
) -> Result<Vec<f64>, CircuitError> {
    let triplets: Vec<Triplet<usize, usize, f64>> = entries
        .iter()
        .map(|&(row, col, val)| Triplet::new(row, col, val))
        .collect();
    let matrix = SparseColMat::<usize, f64>::try_new_from_triplets(dimension, dimension, &triplets)
        .map_err(|error| CircuitError::SparseBackendFailure(error.to_string()))?;
    let factorization = matrix.sp_lu().map_err(|error| match error {
        faer::sparse::linalg::LuError::SymbolicSingular { index } => {
            CircuitError::SparsePivotNotFound { pivot: index }
        }
        faer::sparse::linalg::LuError::Generic(error) => {
            CircuitError::SparseBackendFailure(error.to_string())
        }
    })?;
    let right_hand_side = Col::from_fn(dimension, |index| rhs[index]);
    let solution = factorization.solve(&right_hand_side);
    let solution: Vec<f64> = (0..dimension).map(|index| solution[index]).collect();
    if solution.iter().any(|value| !value.is_finite()) {
        return Err(CircuitError::NonFiniteSolution);
    }
    Ok(solution)
}

fn componentwise_backward_error(
    dimension: usize,
    entries: &[(usize, usize, f64)],
    rhs: &[f64],
    solution: &[f64],
) -> f64 {
    let mut maximum = 0.0_f64;
    let result = visit_mna_residual_rows::<false>(
        dimension,
        entries,
        rhs,
        solution,
        |_, residual, scale| {
            let error = if scale == 0.0 {
                if residual == 0.0 {
                    0.0
                } else {
                    f64::INFINITY
                }
            } else {
                residual.abs() / scale
            };
            maximum = maximum.max(error);
            Ok(())
        },
    );
    if result.is_err() {
        f64::INFINITY
    } else {
        maximum
    }
}

fn visit_mna_residual_rows<const VALIDATE_INPUTS: bool>(
    dimension: usize,
    entries: &[(usize, usize, f64)],
    rhs: &[f64],
    solution: &[f64],
    mut visit: impl FnMut(usize, f64, f64) -> Result<(), MnaResidualDiagnosticError>,
) -> Result<(), MnaResidualDiagnosticError> {
    if rhs.len() != dimension {
        return Err(MnaResidualDiagnosticError::DimensionMismatch {
            input: "right-hand side",
            expected: dimension,
            actual: rhs.len(),
        });
    }
    if solution.len() != dimension {
        return Err(MnaResidualDiagnosticError::DimensionMismatch {
            input: "solution",
            expected: dimension,
            actual: solution.len(),
        });
    }
    if VALIDATE_INPUTS {
        if let Some(index) = rhs.iter().position(|value| !value.is_finite()) {
            return Err(MnaResidualDiagnosticError::NonFiniteInput {
                input: "right-hand side",
                index,
            });
        }
        if let Some(index) = solution.iter().position(|value| !value.is_finite()) {
            return Err(MnaResidualDiagnosticError::NonFiniteInput {
                input: "solution",
                index,
            });
        }
    }

    let mut product = vec![0.0; dimension];
    let mut row_product_magnitudes = vec![0.0; dimension];
    for (entry, &(row, column, value)) in entries.iter().enumerate() {
        if VALIDATE_INPUTS {
            if row >= dimension || column >= dimension {
                return Err(MnaResidualDiagnosticError::EntryOutOfBounds {
                    entry,
                    row,
                    column,
                    dimension,
                });
            }
            if !value.is_finite() {
                return Err(MnaResidualDiagnosticError::NonFiniteInput {
                    input: "matrix entry",
                    index: entry,
                });
            }
        }
        let term = value * solution[column];
        if !term.is_finite() {
            return Err(MnaResidualDiagnosticError::NonFiniteArithmetic {
                row,
                operation: "matrix product",
            });
        }
        product[row] += term;
        row_product_magnitudes[row] += term.abs();
        if !product[row].is_finite() || !row_product_magnitudes[row].is_finite() {
            return Err(MnaResidualDiagnosticError::NonFiniteArithmetic {
                row,
                operation: "row product accumulation",
            });
        }
    }
    for row in 0..dimension {
        let residual = rhs[row] - product[row];
        let scale = rhs[row].abs() + row_product_magnitudes[row];
        if !residual.is_finite() || !scale.is_finite() {
            return Err(MnaResidualDiagnosticError::NonFiniteArithmetic {
                row,
                operation: "residual and scale",
            });
        }
        visit(row, residual, scale)?;
    }
    Ok(())
}

fn terminal_index(node: &NodeId, indices: &BTreeMap<&NodeId, usize>, ground_index: usize) -> usize {
    match node {
        NodeId::Ground => ground_index,
        NodeId::Named(_) => indices[node],
    }
}

#[derive(Debug)]
struct DisjointSets {
    parent: Vec<usize>,
    rank: Vec<u8>,
}

impl DisjointSets {
    fn new(count: usize) -> Self {
        Self {
            parent: (0..count).collect(),
            rank: vec![0; count],
        }
    }

    fn find(&mut self, item: usize) -> usize {
        if self.parent[item] != item {
            self.parent[item] = self.find(self.parent[item]);
        }
        self.parent[item]
    }

    fn union(&mut self, left: usize, right: usize) -> bool {
        let mut left_root = self.find(left);
        let mut right_root = self.find(right);
        if left_root == right_root {
            return false;
        }
        if self.rank[left_root] < self.rank[right_root] {
            std::mem::swap(&mut left_root, &mut right_root);
        }
        self.parent[right_root] = left_root;
        if self.rank[left_root] == self.rank[right_root] {
            self.rank[left_root] += 1;
        }
        true
    }
}

#[derive(Debug)]
struct WeightedDisjointSets {
    parent: Vec<usize>,
    rank: Vec<u8>,
    /// Compensated `V(item) - V(parent[item])`, in volts.
    potential_to_parent: Vec<CompensatedVoltage>,
}

/// A two-component expansion that preserves low-order voltage terms when
/// large ideal-source offsets cancel along a constraint path.
#[derive(Clone, Copy, Debug, Default)]
struct CompensatedVoltage {
    high: f64,
    low: f64,
    /// Conservative absolute bound on arithmetic lost while forming `high + low`.
    error_bound: f64,
}

impl CompensatedVoltage {
    fn from_f64(value: f64) -> Self {
        Self {
            high: value,
            low: 0.0,
            error_bound: 0.0,
        }
    }

    fn add(self, other: Self) -> Option<Self> {
        let (sum, error) = two_sum(self.high, other.high)?;
        let low_sum = self.low + other.low;
        if !low_sum.is_finite() {
            return None;
        }
        let correction = error + low_sum;
        if !correction.is_finite() {
            return None;
        }
        let (high, low) = two_sum(sum, correction)?;
        let inherited_error = add_upper_bound(self.error_bound, other.error_bound)?;
        let low_addition_error = addition_roundoff_bound(self.low, other.low)?;
        let correction_addition_error = addition_roundoff_bound(error, low_sum)?;
        let error_bound = add_upper_bound(
            add_upper_bound(inherited_error, low_addition_error)?,
            correction_addition_error,
        )?;
        Some(Self {
            high,
            low,
            error_bound,
        })
    }

    fn sub(self, other: Self) -> Option<Self> {
        self.add(Self {
            high: -other.high,
            low: -other.low,
            error_bound: other.error_bound,
        })
    }

    fn to_f64(self) -> Option<f64> {
        let rounded = self.high + self.low;
        rounded.is_finite().then_some(rounded)
    }

    fn is_abs_at_most(self, limit: f64) -> bool {
        let high_magnitude = self.high.abs();
        if high_magnitude > limit {
            return false;
        }
        let low_magnitude = self.low.abs();
        low_magnitude <= limit - high_magnitude
    }
}

fn addition_roundoff_bound(left: f64, right: f64) -> Option<f64> {
    let magnitude_sum = left.abs() + right.abs();
    if !magnitude_sum.is_finite() {
        return None;
    }
    let bound = f64::EPSILON * magnitude_sum + f64::from_bits(1);
    bound.is_finite().then_some(bound)
}

fn add_upper_bound(left: f64, right: f64) -> Option<f64> {
    let sum = left + right;
    if !sum.is_finite() {
        return None;
    }
    let padding = f64::EPSILON * sum + f64::from_bits(1);
    let upper_bound = sum + padding;
    upper_bound.is_finite().then_some(upper_bound)
}

/// Knuth's error-free transform for adding two finite binary64 values.
fn two_sum(left: f64, right: f64) -> Option<(f64, f64)> {
    let sum = left + right;
    if !sum.is_finite() {
        return None;
    }
    let right_virtual = sum - left;
    let left_virtual = sum - right_virtual;
    let right_roundoff = right - right_virtual;
    let left_roundoff = left - left_virtual;
    let error = left_roundoff + right_roundoff;
    error.is_finite().then_some((sum, error))
}

enum VoltageConstraintResult {
    Merged,
    Redundant,
    Inconsistent(f64),
    NonFinite,
}

impl WeightedDisjointSets {
    fn new(count: usize) -> Self {
        Self {
            parent: (0..count).collect(),
            rank: vec![0; count],
            potential_to_parent: vec![CompensatedVoltage::default(); count],
        }
    }

    /// Adds the relation `V(left) - V(right) = difference` or classifies its
    /// cycle residual. Path weights remain SI volts.
    fn impose_difference(
        &mut self,
        left: usize,
        right: usize,
        difference: f64,
    ) -> VoltageConstraintResult {
        if !difference.is_finite() {
            return VoltageConstraintResult::NonFinite;
        }
        let Some((left_root, left_offset)) = self.find(left) else {
            return VoltageConstraintResult::NonFinite;
        };
        let Some((right_root, right_offset)) = self.find(right) else {
            return VoltageConstraintResult::NonFinite;
        };
        if left_root == right_root {
            let Some(residual) = left_offset
                .sub(right_offset)
                .and_then(|offset| offset.sub(CompensatedVoltage::from_f64(difference)))
            else {
                return VoltageConstraintResult::NonFinite;
            };
            let Some(residual_value) = residual.to_f64() else {
                return VoltageConstraintResult::NonFinite;
            };
            let arithmetic_tolerance = residual.error_bound;
            // Voltage values are stored in SI, so this is an absolute
            // 64-epsilon-at-1 V allowance; large source magnitudes do not
            // widen the physical loop-consistency tolerance.
            let source_tolerance = 64.0 * f64::EPSILON;
            let Some(tolerance) = add_upper_bound(source_tolerance, arithmetic_tolerance) else {
                return VoltageConstraintResult::NonFinite;
            };
            if residual.is_abs_at_most(tolerance) {
                VoltageConstraintResult::Redundant
            } else {
                VoltageConstraintResult::Inconsistent(residual_value)
            }
        } else if self.rank[left_root] < self.rank[right_root] {
            let Some(potential) = CompensatedVoltage::from_f64(difference)
                .sub(left_offset)
                .and_then(|offset| offset.add(right_offset))
            else {
                return VoltageConstraintResult::NonFinite;
            };
            self.parent[left_root] = right_root;
            self.potential_to_parent[left_root] = potential;
            VoltageConstraintResult::Merged
        } else {
            let Some(potential) = CompensatedVoltage::from_f64(-difference)
                .add(left_offset)
                .and_then(|offset| offset.sub(right_offset))
            else {
                return VoltageConstraintResult::NonFinite;
            };
            self.parent[right_root] = left_root;
            self.potential_to_parent[right_root] = potential;
            if self.rank[left_root] == self.rank[right_root] {
                self.rank[left_root] += 1;
            }
            VoltageConstraintResult::Merged
        }
    }

    fn find(&mut self, item: usize) -> Option<(usize, CompensatedVoltage)> {
        let parent = self.parent[item];
        if parent == item {
            return Some((item, CompensatedVoltage::default()));
        }
        let edge_potential = self.potential_to_parent[item];
        let (root, parent_potential) = self.find(parent)?;
        let potential = edge_potential.add(parent_potential)?;
        self.parent[item] = root;
        self.potential_to_parent[item] = potential;
        Some((root, potential))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volts(value: f64) -> Volts {
        Volts::new(value).unwrap()
    }

    fn amps(value: f64) -> Amps {
        Amps::new(value).unwrap()
    }

    fn ohms(value: f64) -> Ohms {
        Ohms::new(value).unwrap()
    }

    fn kelvins(value: f64) -> Kelvins {
        Kelvins::new(value).unwrap()
    }

    fn close(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "actual {actual:.16e}, expected {expected:.16e}, tolerance {tolerance:.2e}"
        );
    }

    #[test]
    fn nonlinear_rms_merit_allows_row_tradeoff_but_not_false_convergence() {
        let before = NonlinearResidualMetrics::from_row_errors([1.0, 0.2]);
        let after = NonlinearResidualMetrics::from_row_errors([0.1, 0.9]);

        assert!(after.rms_componentwise < before.rms_componentwise);
        assert!(after.maximum_componentwise > 0.2);
        assert!(!after.meets_componentwise_tolerance(MAX_COMPONENTWISE_BACKWARD_ERROR));
        assert!(!after.merit_decreases_from(after));
    }

    #[test]
    fn frozen_nonlinear_merit_scales_zero_rows_by_equation_units() {
        let rows = [
            NonlinearResidualRow {
                signed_residual: 0.01,
                componentwise_scale: 0.1,
            },
            NonlinearResidualRow {
                signed_residual: 0.0,
                componentwise_scale: 0.0,
            },
            NonlinearResidualRow {
                signed_residual: 0.0,
                componentwise_scale: 0.5,
            },
            NonlinearResidualRow {
                signed_residual: 0.0,
                componentwise_scale: 0.0,
            },
        ];
        let scales = frozen_nonlinear_merit_scales(&rows, 2).unwrap();
        assert_eq!(scales, [0.1, 0.1, 0.5, 0.5]);

        let all_zero = [NonlinearResidualRow {
            signed_residual: 0.0,
            componentwise_scale: 0.0,
        }];
        assert_eq!(frozen_nonlinear_merit_scales(&all_zero, 1).unwrap(), [1.0]);
        assert!(matches!(
            frozen_nonlinear_merit_scales(&rows, 5),
            Err(CircuitError::NonFiniteAssembledSystem)
        ));
    }

    #[test]
    fn nonlinear_merit_rms_and_scaling_reject_non_finite_results() {
        assert_eq!(stable_rms(&[1.0e300, 1.0e300]), 1.0e300);
        assert_eq!(stable_rms(&[f64::MAX, f64::MAX]), f64::MAX);
        assert!(stable_rms(&[f64::INFINITY]).is_infinite());

        let metrics = NonlinearResidualMetrics::from_row_errors([0.0]);
        assert!(matches!(
            metrics.with_scaled_residual([f64::MAX], &[f64::MIN_POSITIVE]),
            Err(CircuitError::NonFiniteAssembledSystem)
        ));
    }

    fn synthetic_series_diode() -> (Circuit, NodeId, f64, f64, f64, f64) {
        synthetic_series_diode_with_order(false)
    }

    fn synthetic_series_diode_with_order(
        reverse_elements: bool,
    ) -> (Circuit, NodeId, f64, f64, f64, f64) {
        let supply_voltage = 0.7;
        let resistance = 1_000.0;
        let saturation_current = 1.0e-12;
        let emission_coefficient = 1.0;
        let temperature_k = 300.0;
        let mut circuit = Circuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let diode_node = circuit.add_node("diode").unwrap();
        let add_source = |circuit: &mut Circuit| {
            circuit
                .add_voltage_source(
                    "V1",
                    supply.clone(),
                    NodeId::ground(),
                    volts(supply_voltage),
                )
                .unwrap();
        };
        let add_resistor = |circuit: &mut Circuit| {
            circuit
                .add_resistor("R1", supply.clone(), diode_node.clone(), ohms(resistance))
                .unwrap();
        };
        let add_diode = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode(
                    "D1",
                    diode_node.clone(),
                    NodeId::ground(),
                    amps(saturation_current),
                    emission_coefficient,
                    kelvins(temperature_k),
                )
                .unwrap();
        };
        if reverse_elements {
            add_diode(&mut circuit);
            add_resistor(&mut circuit);
            add_source(&mut circuit);
        } else {
            add_source(&mut circuit);
            add_resistor(&mut circuit);
            add_diode(&mut circuit);
        }
        (
            circuit,
            diode_node,
            supply_voltage,
            resistance,
            saturation_current,
            temperature_k,
        )
    }

    fn bisect_series_diode_voltage(
        supply_voltage: f64,
        resistance: f64,
        saturation_current: f64,
        emission_coefficient: f64,
        temperature_k: f64,
        upper_bracket_voltage: f64,
    ) -> f64 {
        // Independent scalar reference for KCL in the series circuit:
        // (Vs - Vd)/R = Is * expm1(Vd/(n*k*T/q)). The test uses bisection,
        // not the circuit Newton implementation.
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let residual = |voltage: f64| {
            saturation_current * (voltage / (emission_coefficient * thermal_voltage)).exp_m1()
                - (supply_voltage - voltage) / resistance
        };
        let mut lower = 0.0;
        let mut upper = upper_bracket_voltage;
        assert!(upper.is_finite() && upper > 0.0 && upper <= supply_voltage);
        assert!(residual(lower) < 0.0 && residual(upper) > 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if residual(midpoint) > 0.0 {
                upper = midpoint;
            } else {
                lower = midpoint;
            }
        }
        lower + 0.5 * (upper - lower)
    }

    fn bisect_floating_source_diode_voltage(
        source_voltage: f64,
        positive_resistance: f64,
        negative_resistance: f64,
        saturation_current: f64,
        emission_coefficient: f64,
        temperature_k: f64,
    ) -> f64 {
        // The source positive and negative terminals are related by
        // Vp - Vn = Vs, while both terminals connect to ground through
        // resistors. A diode from ground (anode) to the negative terminal
        // (cathode) gives the scalar supernode KCL:
        // (Vn + Vs)/Rp + Vn/Rn - Is*expm1(-Vn/(n*VT)) = 0.
        // This bisection is independent of MNA assembly/Newton iteration.
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let residual = |negative_voltage: f64| {
            (negative_voltage + source_voltage) / positive_resistance
                + negative_voltage / negative_resistance
                - saturation_current
                    * (-negative_voltage / (emission_coefficient * thermal_voltage)).exp_m1()
        };
        let mut lower = -source_voltage;
        let mut upper = 0.0;
        assert!(source_voltage.is_finite() && source_voltage > 0.0);
        assert!(positive_resistance.is_finite() && positive_resistance > 0.0);
        assert!(negative_resistance.is_finite() && negative_resistance > 0.0);
        assert!(residual(lower).is_finite() && residual(upper).is_finite());
        assert!(residual(lower) < 0.0 && residual(upper) > 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if residual(midpoint) > 0.0 {
                upper = midpoint;
            } else {
                lower = midpoint;
            }
        }
        lower + 0.5 * (upper - lower)
    }

    fn bisect_floating_source_series_diode_junction_voltage(
        source_voltage: f64,
        resistances: [f64; 2],
        diode: (f64, f64),
        temperature_k: f64,
        series_resistance: f64,
        junction_bracket: [f64; 2],
    ) -> f64 {
        // Independent scalar reference in diode junction voltage. For a
        // ground-to-negative-node diode, Vterminal = -Vn = Vj + Rs*Id.
        // Supernode KCL is then (Vs - Vterminal)/Rp - Vterminal/Rn - Id=0.
        let [positive_resistance, negative_resistance] = resistances;
        let (saturation_current, emission_coefficient) = diode;
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let residual = |junction_voltage: f64| {
            let current = saturation_current
                * (junction_voltage / (emission_coefficient * thermal_voltage)).exp_m1();
            let terminal_voltage = junction_voltage + series_resistance * current;
            (source_voltage - terminal_voltage) / positive_resistance
                - terminal_voltage / negative_resistance
                - current
        };
        let mut lower = junction_bracket[0];
        let mut upper = junction_bracket[1];
        assert!(lower.is_finite() && upper.is_finite() && lower < upper);
        assert!(residual(lower).is_finite() && residual(upper).is_finite());
        assert!(residual(lower) > 0.0 && residual(upper) < 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if midpoint == lower || midpoint == upper {
                break;
            }
            if residual(midpoint) > 0.0 {
                lower = midpoint;
            } else {
                upper = midpoint;
            }
        }
        lower + 0.5 * (upper - lower)
    }

    fn synthetic_floating_source_diode_circuit(reverse_elements: bool) -> Circuit {
        let mut circuit = Circuit::new();
        let positive = circuit.add_node("floating_positive").unwrap();
        let negative = circuit.add_node("floating_negative").unwrap();
        let add_diode = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode(
                    "FD1",
                    NodeId::ground(),
                    negative.clone(),
                    amps(1.0e-12),
                    1.0,
                    kelvins(300.0),
                )
                .unwrap();
        };
        if reverse_elements {
            add_diode(&mut circuit);
            circuit
                .add_resistor("FR2", negative.clone(), NodeId::ground(), ohms(1_000.0))
                .unwrap();
            circuit
                .add_resistor("FR1", positive.clone(), NodeId::ground(), ohms(1_000.0))
                .unwrap();
            circuit
                .add_voltage_source("FV1", positive, negative, volts(0.7))
                .unwrap();
        } else {
            circuit
                .add_voltage_source("FV1", positive.clone(), negative.clone(), volts(0.7))
                .unwrap();
            circuit
                .add_resistor("FR1", positive, NodeId::ground(), ohms(1_000.0))
                .unwrap();
            circuit
                .add_resistor("FR2", negative.clone(), NodeId::ground(), ohms(1_000.0))
                .unwrap();
            add_diode(&mut circuit);
        }
        circuit
    }

    fn bisect_two_series_diode_current(
        supply_voltage: f64,
        resistance: f64,
        diode_parameters: [(f64, f64); 2],
        temperature_k: f64,
    ) -> f64 {
        // Invert each ideal Shockley relation and solve the series loop in
        // current: R*I + Σ n_i*VT*ln(1 + I/Is_i) = Vs. This scalar bisection
        // is independent of the circuit's MNA assembly and Newton iteration.
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let loop_voltage = |current: f64| {
            resistance * current
                + diode_parameters
                    .iter()
                    .map(|(saturation_current, emission_coefficient)| {
                        emission_coefficient
                            * thermal_voltage
                            * (current / saturation_current).ln_1p()
                    })
                    .sum::<f64>()
                - supply_voltage
        };
        let mut lower = 0.0;
        let mut upper = supply_voltage / resistance;
        assert!(supply_voltage.is_finite() && supply_voltage > 0.0);
        assert!(resistance.is_finite() && resistance > 0.0);
        assert!(loop_voltage(lower) < 0.0 && loop_voltage(upper) > 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if loop_voltage(midpoint) > 0.0 {
                upper = midpoint;
            } else {
                lower = midpoint;
            }
        }
        lower + 0.5 * (upper - lower)
    }

    fn synthetic_series_diode_circuit(
        supply_voltage: f64,
        resistance: f64,
        diode_parameters: [(f64, f64); 2],
        temperature_k: f64,
        reverse_elements: bool,
    ) -> Circuit {
        let mut circuit = Circuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let junction_1 = circuit.add_node("junction_1").unwrap();
        let junction_2 = circuit.add_node("junction_2").unwrap();
        let add_diode_1 = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode(
                    "D1",
                    junction_1.clone(),
                    junction_2.clone(),
                    amps(diode_parameters[0].0),
                    diode_parameters[0].1,
                    kelvins(temperature_k),
                )
                .unwrap();
        };
        let add_diode_2 = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode(
                    "D2",
                    junction_2.clone(),
                    NodeId::ground(),
                    amps(diode_parameters[1].0),
                    diode_parameters[1].1,
                    kelvins(temperature_k),
                )
                .unwrap();
        };
        if reverse_elements {
            add_diode_2(&mut circuit);
            add_diode_1(&mut circuit);
            circuit
                .add_resistor("R1", supply.clone(), junction_1, ohms(resistance))
                .unwrap();
            circuit
                .add_voltage_source("V1", supply, NodeId::ground(), volts(supply_voltage))
                .unwrap();
        } else {
            circuit
                .add_voltage_source(
                    "V1",
                    supply.clone(),
                    NodeId::ground(),
                    volts(supply_voltage),
                )
                .unwrap();
            circuit
                .add_resistor("R1", supply, junction_1.clone(), ohms(resistance))
                .unwrap();
            add_diode_1(&mut circuit);
            add_diode_2(&mut circuit);
        }
        circuit
    }

    fn bisect_current_driven_series_diode_current(
        source_current: f64,
        resistance: f64,
        diode_parameters: [(f64, f64); 2],
        temperature_k: f64,
    ) -> f64 {
        // Invert the ideal Shockley relation for each series diode. The
        // parallel network KCL is I_diode + V_string(I_diode)/R = I_source.
        // Its residual is strictly increasing for I >= 0, so this finite
        // current bracket has one solution independent of MNA/Newton.
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let string_voltage = |current: f64| {
            diode_parameters
                .iter()
                .map(|(saturation_current, emission_coefficient)| {
                    emission_coefficient * thermal_voltage * (current / saturation_current).ln_1p()
                })
                .sum::<f64>()
        };
        let residual =
            |current: f64| current + string_voltage(current) / resistance - source_current;
        assert!(source_current.is_finite() && source_current > 0.0);
        assert!(resistance.is_finite() && resistance > 0.0);
        assert!(temperature_k.is_finite() && temperature_k > 0.0);
        assert!(diode_parameters
            .iter()
            .all(|(saturation_current, n)| saturation_current.is_finite()
                && *saturation_current > 0.0
                && n.is_finite()
                && *n > 0.0));
        let mut lower = 0.0;
        let mut upper = source_current;
        assert!(residual(lower) < 0.0 && residual(upper) > 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if residual(midpoint) > 0.0 {
                upper = midpoint;
            } else {
                lower = midpoint;
            }
        }
        lower + 0.5 * (upper - lower)
    }

    fn bisect_current_source_parallel_series_diode_strings(
        source_current: f64,
        resistance: f64,
        diode_parameters: [[(f64, f64); 2]; 2],
        temperature_k: f64,
    ) -> (f64, [f64; 2], [[f64; 2]; 2]) {
        // Invert each two-diode string in current, then solve the shunt KCL
        // in the common voltage. This reference uses scalar monotone
        // bisections and does not call the MNA/Newton path.
        assert!(source_current.is_finite() && source_current > 0.0);
        assert!(resistance.is_finite() && resistance > 0.0);
        assert!(temperature_k.is_finite() && temperature_k > 0.0);
        assert!(diode_parameters
            .iter()
            .flatten()
            .all(|(is, n)| { is.is_finite() && *is > 0.0 && n.is_finite() && *n > 0.0 }));

        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let string_voltage = |current: f64, parameters: &[(f64, f64); 2]| {
            parameters
                .iter()
                .map(|(saturation_current, emission_coefficient)| {
                    emission_coefficient * thermal_voltage * (current / saturation_current).ln_1p()
                })
                .sum::<f64>()
        };
        let string_current = |voltage: f64, parameters: &[(f64, f64); 2]| {
            assert!(voltage.is_finite() && voltage >= 0.0);
            if voltage == 0.0 {
                return 0.0;
            }

            let mut lower = 0.0;
            let mut upper = source_current;
            assert!(string_voltage(upper, parameters) >= voltage);
            for _ in 0..200 {
                let midpoint = lower + 0.5 * (upper - lower);
                if midpoint == lower || midpoint == upper {
                    break;
                }
                if string_voltage(midpoint, parameters) > voltage {
                    upper = midpoint;
                } else {
                    lower = midpoint;
                }
            }
            lower + 0.5 * (upper - lower)
        };

        let mut lower_voltage = 0.0;
        let mut upper_voltage = diode_parameters
            .iter()
            .map(|parameters| string_voltage(source_current, parameters))
            .fold(f64::INFINITY, f64::min);
        let common_kcl_residual = |voltage: f64| {
            voltage / resistance
                + diode_parameters
                    .iter()
                    .map(|parameters| string_current(voltage, parameters))
                    .sum::<f64>()
                - source_current
        };
        assert!(common_kcl_residual(lower_voltage) < 0.0);
        assert!(common_kcl_residual(upper_voltage) > 0.0);
        for _ in 0..200 {
            let midpoint = lower_voltage + 0.5 * (upper_voltage - lower_voltage);
            if midpoint == lower_voltage || midpoint == upper_voltage {
                break;
            }
            if common_kcl_residual(midpoint) > 0.0 {
                upper_voltage = midpoint;
            } else {
                lower_voltage = midpoint;
            }
        }
        let common_voltage = lower_voltage + 0.5 * (upper_voltage - lower_voltage);
        let string_currents =
            diode_parameters.map(|parameters| string_current(common_voltage, &parameters));
        let diode_drops = std::array::from_fn(|string_index| {
            diode_parameters[string_index].map(|(saturation_current, emission_coefficient)| {
                emission_coefficient
                    * thermal_voltage
                    * (string_currents[string_index] / saturation_current).ln_1p()
            })
        });
        (common_voltage, string_currents, diode_drops)
    }

    fn synthetic_current_source_parallel_series_diode_strings_circuit(
        source_current: f64,
        resistance: f64,
        diode_parameters: [[(f64, f64); 2]; 2],
        temperature_k: f64,
        reverse_elements: bool,
    ) -> Circuit {
        let mut circuit = Circuit::new();
        let common = circuit.add_node("common").unwrap();
        let string_a_mid = circuit.add_node("string_a_mid").unwrap();
        let string_b_mid = circuit.add_node("string_b_mid").unwrap();
        let add_source = |circuit: &mut Circuit| {
            circuit
                .add_current_source("I1", NodeId::ground(), common.clone(), amps(source_current))
                .unwrap();
        };
        let add_resistor = |circuit: &mut Circuit| {
            circuit
                .add_resistor("R1", common.clone(), NodeId::ground(), ohms(resistance))
                .unwrap();
        };
        let add_diode =
            |circuit: &mut Circuit, id: &str, from: NodeId, to: NodeId, parameters: (f64, f64)| {
                circuit
                    .add_shockley_diode(
                        id,
                        from,
                        to,
                        amps(parameters.0),
                        parameters.1,
                        kelvins(temperature_k),
                    )
                    .unwrap();
            };
        let add_string_a = |circuit: &mut Circuit, reverse: bool| {
            if reverse {
                add_diode(
                    circuit,
                    "D_A2",
                    string_a_mid.clone(),
                    NodeId::ground(),
                    diode_parameters[0][1],
                );
                add_diode(
                    circuit,
                    "D_A1",
                    common.clone(),
                    string_a_mid.clone(),
                    diode_parameters[0][0],
                );
            } else {
                add_diode(
                    circuit,
                    "D_A1",
                    common.clone(),
                    string_a_mid.clone(),
                    diode_parameters[0][0],
                );
                add_diode(
                    circuit,
                    "D_A2",
                    string_a_mid.clone(),
                    NodeId::ground(),
                    diode_parameters[0][1],
                );
            }
        };
        let add_string_b = |circuit: &mut Circuit, reverse: bool| {
            if reverse {
                add_diode(
                    circuit,
                    "D_B2",
                    string_b_mid.clone(),
                    NodeId::ground(),
                    diode_parameters[1][1],
                );
                add_diode(
                    circuit,
                    "D_B1",
                    common.clone(),
                    string_b_mid.clone(),
                    diode_parameters[1][0],
                );
            } else {
                add_diode(
                    circuit,
                    "D_B1",
                    common.clone(),
                    string_b_mid.clone(),
                    diode_parameters[1][0],
                );
                add_diode(
                    circuit,
                    "D_B2",
                    string_b_mid.clone(),
                    NodeId::ground(),
                    diode_parameters[1][1],
                );
            }
        };

        if reverse_elements {
            add_string_b(&mut circuit, true);
            add_string_a(&mut circuit, true);
            add_resistor(&mut circuit);
            add_source(&mut circuit);
        } else {
            add_source(&mut circuit);
            add_resistor(&mut circuit);
            add_string_a(&mut circuit, false);
            add_string_b(&mut circuit, false);
        }
        circuit
    }

    fn bisect_series_resistance_diode_current_at_terminal_voltage(
        terminal_voltage: f64,
        diode_parameters: (f64, f64, f64),
        temperature_k: f64,
    ) -> f64 {
        // Independent scalar inverse of the fixed-temperature Shockley
        // terminal law: Vt(I) = n*VT*ln(1 + I/Is) + Rs*I. This reference does
        // not call the production junction-voltage inversion.
        let (saturation_current, emission_coefficient, series_resistance) = diode_parameters;
        assert!(terminal_voltage.is_finite() && terminal_voltage >= 0.0);
        assert!(saturation_current.is_finite() && saturation_current > 0.0);
        assert!(emission_coefficient.is_finite() && emission_coefficient > 0.0);
        assert!(series_resistance.is_finite() && series_resistance > 0.0);
        assert!(temperature_k.is_finite() && temperature_k > 0.0);
        if terminal_voltage == 0.0 {
            return 0.0;
        }

        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let terminal_voltage_at_current = |current: f64| {
            emission_coefficient * thermal_voltage * (current / saturation_current).ln_1p()
                + series_resistance * current
        };
        let mut lower = 0.0;
        let mut upper = terminal_voltage / series_resistance;
        assert!(upper.is_finite() && upper > 0.0);
        assert!(terminal_voltage_at_current(lower) < terminal_voltage);
        assert!(terminal_voltage_at_current(upper) > terminal_voltage);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if midpoint == lower || midpoint == upper {
                break;
            }
            if terminal_voltage_at_current(midpoint) > terminal_voltage {
                upper = midpoint;
            } else {
                lower = midpoint;
            }
        }
        lower + 0.5 * (upper - lower)
    }

    fn bisect_reverse_series_resistance_diode_current_at_terminal_voltage(
        terminal_voltage: f64,
        saturation_current: f64,
        temperature_k: f64,
        series_resistance: f64,
    ) -> f64 {
        // Independent scalar inversion of the reverse-side terminal law
        // V = VT*ln1p(I/Is) + Rs*I. The finite current bracket stays above
        // the ideal Shockley asymptote at I = -Is.
        assert!(terminal_voltage.is_finite() && terminal_voltage < 0.0);
        assert!(saturation_current.is_finite() && saturation_current > 0.0);
        assert!(temperature_k.is_finite() && temperature_k > 0.0);
        assert!(series_resistance.is_finite() && series_resistance > 0.0);
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let terminal_at_current = |current: f64| {
            thermal_voltage * (current / saturation_current).ln_1p() + series_resistance * current
        };
        let mut lower = -saturation_current * (1.0 - 1.0e-6);
        let mut upper = 0.0;
        assert!(terminal_at_current(lower) < terminal_voltage);
        assert!(terminal_at_current(upper) > terminal_voltage);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if midpoint == lower || midpoint == upper {
                break;
            }
            if terminal_at_current(midpoint) < terminal_voltage {
                lower = midpoint;
            } else {
                upper = midpoint;
            }
        }
        lower + 0.5 * (upper - lower)
    }

    fn bisect_floating_source_reverse_series_diode_negative_voltage(
        source_voltage: f64,
        resistance: f64,
        saturation_current: f64,
        temperature_k: f64,
        series_resistance: f64,
        sink_current: f64,
        voltage_bracket: [f64; 2],
    ) -> f64 {
        // Independent scalar supernode KCL. The source constraint gives
        // Vp = Vn + Vs; diode current is obtained by the separate terminal
        // law inversion above, rather than the production MNA/Newton path.
        let residual = |negative_voltage: f64| {
            (2.0 * negative_voltage + source_voltage) / resistance
                + bisect_reverse_series_resistance_diode_current_at_terminal_voltage(
                    negative_voltage,
                    saturation_current,
                    temperature_k,
                    series_resistance,
                )
                + sink_current
        };
        let mut lower = voltage_bracket[0];
        let mut upper = voltage_bracket[1];
        assert!(source_voltage.is_finite() && source_voltage > 0.0);
        assert!(resistance.is_finite() && resistance > 0.0);
        assert!(lower.is_finite() && upper.is_finite() && lower < upper);
        assert!(residual(lower).is_finite() && residual(upper).is_finite());
        assert!(residual(lower) < 0.0 && residual(upper) > 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if midpoint == lower || midpoint == upper {
                break;
            }
            if residual(midpoint) < 0.0 {
                lower = midpoint;
            } else {
                upper = midpoint;
            }
        }
        lower + 0.5 * (upper - lower)
    }

    fn bisect_current_source_parallel_series_resistance_diode_voltage(
        source_current: f64,
        load_resistance: f64,
        diode_parameters: [(f64, f64, f64); 2],
        temperature_k: f64,
    ) -> (f64, [f64; 2]) {
        // Outer independent monotone KCL solve at the shared node:
        // V/R + I_D1(V) + I_D2(V) = I_source. Each diode current is obtained
        // by a separate scalar bisection of its inverse terminal law above.
        // The finite bracket [0, I_source*R] has a negative residual at 0 and
        // a positive residual at its upper endpoint because the resistor
        // alone consumes the source current there.
        assert!(source_current.is_finite() && source_current > 0.0);
        assert!(load_resistance.is_finite() && load_resistance > 0.0);
        assert!(temperature_k.is_finite() && temperature_k > 0.0);
        let mut lower = 0.0;
        let mut upper = source_current * load_resistance;
        assert!(upper.is_finite() && upper > 0.0);
        let residual = |voltage: f64| {
            voltage / load_resistance
                + diode_parameters
                    .map(|parameters| {
                        bisect_series_resistance_diode_current_at_terminal_voltage(
                            voltage,
                            parameters,
                            temperature_k,
                        )
                    })
                    .iter()
                    .sum::<f64>()
                - source_current
        };
        assert!(residual(lower) < 0.0 && residual(upper) > 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if midpoint == lower || midpoint == upper {
                break;
            }
            if residual(midpoint) > 0.0 {
                upper = midpoint;
            } else {
                lower = midpoint;
            }
        }
        let voltage = lower + 0.5 * (upper - lower);
        let currents = diode_parameters.map(|parameters| {
            bisect_series_resistance_diode_current_at_terminal_voltage(
                voltage,
                parameters,
                temperature_k,
            )
        });
        (voltage, currents)
    }

    fn synthetic_current_driven_series_diode_circuit(
        source_current: f64,
        resistance: f64,
        diode_parameters: [(f64, f64); 2],
        temperature_k: f64,
        reverse_elements: bool,
    ) -> Circuit {
        let mut circuit = Circuit::new();
        let drive = circuit.add_node("drive").unwrap();
        let junction = circuit.add_node("junction").unwrap();
        let add_source = |circuit: &mut Circuit| {
            circuit
                .add_current_source("I1", NodeId::ground(), drive.clone(), amps(source_current))
                .unwrap();
        };
        let add_resistor = |circuit: &mut Circuit| {
            circuit
                .add_resistor("R1", drive.clone(), NodeId::ground(), ohms(resistance))
                .unwrap();
        };
        let add_first_diode = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode(
                    "D1",
                    drive.clone(),
                    junction.clone(),
                    amps(diode_parameters[0].0),
                    diode_parameters[0].1,
                    kelvins(temperature_k),
                )
                .unwrap();
        };
        let add_second_diode = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode(
                    "D2",
                    junction.clone(),
                    NodeId::ground(),
                    amps(diode_parameters[1].0),
                    diode_parameters[1].1,
                    kelvins(temperature_k),
                )
                .unwrap();
        };
        if reverse_elements {
            add_second_diode(&mut circuit);
            add_first_diode(&mut circuit);
            add_resistor(&mut circuit);
            add_source(&mut circuit);
        } else {
            add_source(&mut circuit);
            add_resistor(&mut circuit);
            add_first_diode(&mut circuit);
            add_second_diode(&mut circuit);
        }
        circuit
    }

    fn synthetic_current_source_parallel_series_resistance_diode_circuit(
        source_current: f64,
        load_resistance: f64,
        diode_parameters: [(f64, f64, f64); 2],
        temperature_k: f64,
        reverse_elements: bool,
    ) -> Circuit {
        let mut circuit = Circuit::new();
        let drive = circuit.add_node("drive").unwrap();
        let add_source = |circuit: &mut Circuit| {
            circuit
                .add_current_source("I1", NodeId::ground(), drive.clone(), amps(source_current))
                .unwrap();
        };
        let add_load = |circuit: &mut Circuit| {
            circuit
                .add_resistor("R1", drive.clone(), NodeId::ground(), ohms(load_resistance))
                .unwrap();
        };
        let add_diode = |circuit: &mut Circuit, index: usize| {
            let (saturation_current, emission_coefficient, series_resistance) =
                diode_parameters[index];
            circuit
                .add_shockley_diode_with_series_resistance(
                    if index == 0 { "D1" } else { "D2" },
                    drive.clone(),
                    NodeId::ground(),
                    amps(saturation_current),
                    emission_coefficient,
                    kelvins(temperature_k),
                    ohms(series_resistance),
                )
                .unwrap();
        };
        if reverse_elements {
            add_diode(&mut circuit, 1);
            add_diode(&mut circuit, 0);
            add_load(&mut circuit);
            add_source(&mut circuit);
        } else {
            add_source(&mut circuit);
            add_load(&mut circuit);
            add_diode(&mut circuit, 0);
            add_diode(&mut circuit, 1);
        }
        circuit
    }

    fn bisect_parallel_diode_voltage(
        supply_voltage: f64,
        resistance: f64,
        diode_parameters: [(f64, f64); 2],
        temperature_k: f64,
        upper_bracket_voltage: f64,
    ) -> f64 {
        // Independent scalar KCL reference for the shared junction:
        // sum(Is_i * expm1(Vd/(n_i*VT))) = (Vs - Vd)/R. This bisection does
        // not use the circuit's Newton or MNA implementation.
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let residual = |voltage: f64| {
            diode_parameters
                .iter()
                .map(|(saturation_current, emission_coefficient)| {
                    saturation_current
                        * (voltage / (emission_coefficient * thermal_voltage)).exp_m1()
                })
                .sum::<f64>()
                - (supply_voltage - voltage) / resistance
        };
        let mut lower = 0.0;
        let mut upper = upper_bracket_voltage;
        assert!(upper.is_finite() && upper > 0.0 && upper <= supply_voltage);
        assert!(residual(lower) < 0.0 && residual(upper) > 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if residual(midpoint) > 0.0 {
                upper = midpoint;
            } else {
                lower = midpoint;
            }
        }
        lower + 0.5 * (upper - lower)
    }

    fn bisect_antiparallel_diode_voltage(
        supply_voltage: f64,
        resistance: f64,
        forward_diode: (f64, f64),
        reverse_diode: (f64, f64),
        temperature_k: f64,
        upper_bracket_voltage: f64,
    ) -> f64 {
        // Signed Shockley KCL for opposing diode orientations:
        // I_D1(V) - I_D2(-V) = (Vs - V)/R. This scalar bisection is
        // independent of the circuit's MNA assembly and Newton iteration.
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let diode_current = |voltage: f64, (saturation_current, n): (f64, f64)| {
            saturation_current * (voltage / (n * thermal_voltage)).exp_m1()
        };
        let residual = |voltage: f64| {
            diode_current(voltage, forward_diode)
                - diode_current(-voltage, reverse_diode)
                - (supply_voltage - voltage) / resistance
        };
        let mut lower = 0.0;
        let mut upper = upper_bracket_voltage;
        assert!(upper.is_finite() && upper > 0.0 && upper <= supply_voltage);
        assert!(residual(lower) < 0.0 && residual(upper) > 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if residual(midpoint) > 0.0 {
                upper = midpoint;
            } else {
                lower = midpoint;
            }
        }
        lower + 0.5 * (upper - lower)
    }

    fn bisect_shockley_series_resistance_current(
        terminal_voltage: f64,
        diode: (f64, f64, f64),
        temperature_k: f64,
    ) -> f64 {
        // Independently invert Vterminal = Vjunction + Rs*I(Vjunction) by
        // scalar bisection. The bracket covers the complete outer reference
        // interval [-1 V, 1 V] for the parameter sets used below.
        let (saturation_current, emission_coefficient, series_resistance) = diode;
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let current_at_junction = |junction_voltage: f64| {
            saturation_current
                * (junction_voltage / (emission_coefficient * thermal_voltage)).exp_m1()
        };
        let terminal_at_junction = |junction_voltage: f64| {
            junction_voltage + series_resistance * current_at_junction(junction_voltage)
        };
        let mut lower = -2.0;
        let mut upper = 1.0;
        assert!(terminal_at_junction(lower) < terminal_voltage);
        assert!(terminal_at_junction(upper) > terminal_voltage);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if midpoint == lower || midpoint == upper {
                break;
            }
            if terminal_at_junction(midpoint) < terminal_voltage {
                lower = midpoint;
            } else {
                upper = midpoint;
            }
        }
        current_at_junction(lower + 0.5 * (upper - lower))
    }

    fn bisect_antiparallel_series_resistance_voltage(
        supply_voltage: f64,
        resistance: f64,
        forward_diode: (f64, f64, f64),
        reverse_diode: (f64, f64, f64),
        temperature_k: f64,
    ) -> f64 {
        // The terminal currents are independently obtained from scalar
        // junction-voltage inversion above. This outer scalar bisection
        // solves I_D1(V)-I_D2(-V)=(Vs-V)/R without MNA/Newton code.
        let residual = |voltage: f64| {
            bisect_shockley_series_resistance_current(voltage, forward_diode, temperature_k)
                - bisect_shockley_series_resistance_current(-voltage, reverse_diode, temperature_k)
                - (supply_voltage - voltage) / resistance
        };
        let (mut lower, mut upper) = if supply_voltage > 0.0 {
            (0.0, 1.0)
        } else {
            (-1.0, 0.0)
        };
        assert!(residual(lower) < 0.0 && residual(upper) > 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if midpoint == lower || midpoint == upper {
                break;
            }
            if residual(midpoint) > 0.0 {
                upper = midpoint;
            } else {
                lower = midpoint;
            }
        }
        lower + 0.5 * (upper - lower)
    }

    fn synthetic_antiparallel_series_resistance_diode_circuit(
        supply_voltage: f64,
        reverse_elements: bool,
    ) -> Circuit {
        let mut circuit = Circuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let junction = circuit.add_node("junction").unwrap();
        let temperature = kelvins(300.0);
        let add_forward_diode = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode_with_series_resistance(
                    "D1",
                    junction.clone(),
                    NodeId::ground(),
                    amps(1.0e-12),
                    1.0,
                    temperature,
                    ohms(18.0),
                )
                .unwrap();
        };
        let add_reverse_diode = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode_with_series_resistance(
                    "D2",
                    NodeId::ground(),
                    junction.clone(),
                    amps(2.0e-11),
                    1.5,
                    temperature,
                    ohms(27.0),
                )
                .unwrap();
        };
        if reverse_elements {
            add_reverse_diode(&mut circuit);
            add_forward_diode(&mut circuit);
            circuit
                .add_resistor("R1", supply.clone(), junction, ohms(1_000.0))
                .unwrap();
            circuit
                .add_voltage_source("V1", supply, NodeId::ground(), volts(supply_voltage))
                .unwrap();
        } else {
            circuit
                .add_voltage_source(
                    "V1",
                    supply.clone(),
                    NodeId::ground(),
                    volts(supply_voltage),
                )
                .unwrap();
            circuit
                .add_resistor("R1", supply, junction.clone(), ohms(1_000.0))
                .unwrap();
            add_forward_diode(&mut circuit);
            add_reverse_diode(&mut circuit);
        }
        circuit
    }

    fn synthetic_antiparallel_diode_circuit(reverse_elements: bool) -> Circuit {
        let mut circuit = Circuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let junction = circuit.add_node("junction").unwrap();
        let add_forward_diode = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode(
                    "D1",
                    junction.clone(),
                    NodeId::ground(),
                    amps(1.0e-12),
                    1.0,
                    kelvins(300.0),
                )
                .unwrap();
        };
        let add_reverse_diode = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode(
                    "D2",
                    NodeId::ground(),
                    junction.clone(),
                    amps(2.0e-11),
                    1.5,
                    kelvins(300.0),
                )
                .unwrap();
        };
        if reverse_elements {
            add_reverse_diode(&mut circuit);
            add_forward_diode(&mut circuit);
            circuit
                .add_resistor("R1", supply.clone(), junction, ohms(1_000.0))
                .unwrap();
            circuit
                .add_voltage_source("V1", supply, NodeId::ground(), volts(5.0))
                .unwrap();
        } else {
            circuit
                .add_voltage_source("V1", supply.clone(), NodeId::ground(), volts(5.0))
                .unwrap();
            circuit
                .add_resistor("R1", supply, junction.clone(), ohms(1_000.0))
                .unwrap();
            add_forward_diode(&mut circuit);
            add_reverse_diode(&mut circuit);
        }
        circuit
    }

    fn bisect_reverse_diode_current_source_voltage(
        source_current: f64,
        resistance: f64,
        saturation_current: f64,
        emission_coefficient: f64,
        temperature_k: f64,
        bracket: [f64; 2],
    ) -> f64 {
        // Independent scalar KCL reference for a current sink, resistor, and
        // reverse-biased Shockley diode in parallel. The node equation is
        // V/R + Is*expm1(V/(n*VT)) + Isink = 0. Its derivative is positive,
        // so the finite bracket contains a unique solution. This bisection
        // is separate from MNA assembly and the safeguarded-Newton solver.
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let residual = |voltage: f64| {
            voltage / resistance
                + saturation_current * (voltage / (emission_coefficient * thermal_voltage)).exp_m1()
                + source_current
        };
        let [mut lower, mut upper] = bracket;
        assert!(lower.is_finite() && upper.is_finite() && lower < upper);
        assert!(residual(lower) < 0.0 && residual(upper) > 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if residual(midpoint) > 0.0 {
                upper = midpoint;
            } else {
                lower = midpoint;
            }
        }
        lower + 0.5 * (upper - lower)
    }

    fn synthetic_reverse_diode_current_source_circuit(reverse_elements: bool) -> Circuit {
        let mut circuit = Circuit::new();
        let node = circuit.add_node("junction").unwrap();
        let add_source = |circuit: &mut Circuit| {
            circuit
                .add_current_source("I1", node.clone(), NodeId::ground(), amps(1.0e-3))
                .unwrap();
        };
        let add_resistor = |circuit: &mut Circuit| {
            circuit
                .add_resistor("R1", node.clone(), NodeId::ground(), ohms(1_000.0))
                .unwrap();
        };
        let add_diode = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode(
                    "D1",
                    node.clone(),
                    NodeId::ground(),
                    amps(1.0e-12),
                    1.0,
                    kelvins(300.0),
                )
                .unwrap();
        };
        if reverse_elements {
            add_diode(&mut circuit);
            add_resistor(&mut circuit);
            add_source(&mut circuit);
        } else {
            add_source(&mut circuit);
            add_resistor(&mut circuit);
            add_diode(&mut circuit);
        }
        circuit
    }

    fn synthetic_stiff_diode_current_source_circuit(
        reverse_elements: bool,
        saturation_current: f64,
    ) -> Circuit {
        let mut circuit = Circuit::new();
        let node = circuit.add_node("junction").unwrap();
        let add_source = |circuit: &mut Circuit| {
            // Positive source current is directed from ground into the node.
            circuit
                .add_current_source("I1", NodeId::ground(), node.clone(), amps(1.0e-3))
                .unwrap();
        };
        let add_diode = |circuit: &mut Circuit| {
            // Positive diode current is directed from the node to ground.
            circuit
                .add_shockley_diode(
                    "D1",
                    node.clone(),
                    NodeId::ground(),
                    amps(saturation_current),
                    1.0,
                    kelvins(300.0),
                )
                .unwrap();
        };
        if reverse_elements {
            add_diode(&mut circuit);
            add_source(&mut circuit);
        } else {
            add_source(&mut circuit);
            add_diode(&mut circuit);
        }
        circuit
    }

    fn bisect_two_source_parallel_diode_voltage(
        source_voltages: [f64; 2],
        resistances: [f64; 2],
        diode_parameters: [(f64, f64); 2],
        temperature_k: f64,
        bracket: [f64; 2],
    ) -> f64 {
        // Independent scalar junction KCL reference for two ideal source /
        // resistor branches feeding two parallel Shockley diodes. This uses
        // direct scalar bisection, not circuit MNA or its Newton iteration.
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let residual = |voltage: f64| {
            let source_current = source_voltages
                .iter()
                .zip(resistances)
                .map(|(source, resistance)| (source - voltage) / resistance)
                .sum::<f64>();
            let diode_current = diode_parameters
                .iter()
                .map(|(saturation_current, emission_coefficient)| {
                    saturation_current
                        * (voltage / (emission_coefficient * thermal_voltage)).exp_m1()
                })
                .sum::<f64>();
            diode_current - source_current
        };
        let [mut lower, mut upper] = bracket;
        assert!(lower.is_finite() && upper.is_finite() && lower < upper);
        assert!(residual(lower) < 0.0 && residual(upper) > 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if residual(midpoint) > 0.0 {
                upper = midpoint;
            } else {
                lower = midpoint;
            }
        }
        lower + 0.5 * (upper - lower)
    }

    fn bisect_two_source_parallel_series_resistance_diode_voltage(
        source_voltages: [f64; 2],
        resistances: [f64; 2],
        diode_parameters: [(f64, f64, f64); 2],
        temperature_k: f64,
        bracket: [f64; 2],
    ) -> (f64, [f64; 2]) {
        // Independent scalar shared-node KCL reference. Each diode's current
        // comes from bisecting its terminal Shockley-plus-Rs law, not from the
        // production diode inversion or circuit Newton solve.
        let residual = |voltage: f64| {
            let source_current = source_voltages
                .iter()
                .zip(resistances)
                .map(|(source, resistance)| (source - voltage) / resistance)
                .sum::<f64>();
            let diode_current = diode_parameters
                .map(|parameters| {
                    bisect_series_resistance_diode_current_at_terminal_voltage(
                        voltage,
                        parameters,
                        temperature_k,
                    )
                })
                .iter()
                .sum::<f64>();
            source_current - diode_current
        };
        let [mut lower, mut upper] = bracket;
        assert!(lower.is_finite() && upper.is_finite() && lower < upper);
        assert!(residual(lower) > 0.0 && residual(upper) < 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if residual(midpoint) > 0.0 {
                lower = midpoint;
            } else {
                upper = midpoint;
            }
        }
        let voltage = lower + 0.5 * (upper - lower);
        let currents = diode_parameters.map(|parameters| {
            bisect_series_resistance_diode_current_at_terminal_voltage(
                voltage,
                parameters,
                temperature_k,
            )
        });
        (voltage, currents)
    }

    fn synthetic_two_source_parallel_diode_circuit(reverse_elements: bool) -> Circuit {
        let mut circuit = Circuit::new();
        let source_1 = circuit.add_node("source_1").unwrap();
        let source_2 = circuit.add_node("source_2").unwrap();
        let junction = circuit.add_node("junction").unwrap();
        let add_diode_2 = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode(
                    "D2",
                    junction.clone(),
                    NodeId::ground(),
                    amps(2.0e-11),
                    1.5,
                    kelvins(300.0),
                )
                .unwrap();
        };
        let add_diode_1 = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode(
                    "D1",
                    junction.clone(),
                    NodeId::ground(),
                    amps(1.0e-12),
                    1.0,
                    kelvins(300.0),
                )
                .unwrap();
        };
        let add_resistor_2 = |circuit: &mut Circuit| {
            circuit
                .add_resistor("R2", source_2.clone(), junction.clone(), ohms(2_000.0))
                .unwrap();
        };
        let add_resistor_1 = |circuit: &mut Circuit| {
            circuit
                .add_resistor("R1", source_1.clone(), junction.clone(), ohms(1_000.0))
                .unwrap();
        };
        let add_source_2 = |circuit: &mut Circuit| {
            circuit
                .add_voltage_source("V2", source_2.clone(), NodeId::ground(), volts(0.35))
                .unwrap();
        };
        let add_source_1 = |circuit: &mut Circuit| {
            circuit
                .add_voltage_source("V1", source_1.clone(), NodeId::ground(), volts(0.7))
                .unwrap();
        };
        if reverse_elements {
            add_diode_2(&mut circuit);
            add_diode_1(&mut circuit);
            add_resistor_2(&mut circuit);
            add_resistor_1(&mut circuit);
            add_source_2(&mut circuit);
            add_source_1(&mut circuit);
        } else {
            add_source_1(&mut circuit);
            add_source_2(&mut circuit);
            add_resistor_1(&mut circuit);
            add_resistor_2(&mut circuit);
            add_diode_1(&mut circuit);
            add_diode_2(&mut circuit);
        }
        circuit
    }

    fn synthetic_two_source_parallel_series_resistance_diode_circuit(
        reverse_elements: bool,
    ) -> Circuit {
        let mut circuit = Circuit::new();
        let source_1 = circuit.add_node("source_1").unwrap();
        let source_2 = circuit.add_node("source_2").unwrap();
        let junction = circuit.add_node("junction").unwrap();
        let add_diode_2 = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode_with_series_resistance(
                    "D2",
                    junction.clone(),
                    NodeId::ground(),
                    amps(2.0e-11),
                    1.5,
                    kelvins(300.0),
                    ohms(47.0),
                )
                .unwrap();
        };
        let add_diode_1 = |circuit: &mut Circuit| {
            circuit
                .add_shockley_diode_with_series_resistance(
                    "D1",
                    junction.clone(),
                    NodeId::ground(),
                    amps(1.0e-12),
                    1.0,
                    kelvins(300.0),
                    ohms(18.0),
                )
                .unwrap();
        };
        let add_resistor_2 = |circuit: &mut Circuit| {
            circuit
                .add_resistor("R2", source_2.clone(), junction.clone(), ohms(2_000.0))
                .unwrap();
        };
        let add_resistor_1 = |circuit: &mut Circuit| {
            circuit
                .add_resistor("R1", source_1.clone(), junction.clone(), ohms(1_000.0))
                .unwrap();
        };
        let add_source_2 = |circuit: &mut Circuit| {
            circuit
                .add_voltage_source("V2", source_2.clone(), NodeId::ground(), volts(0.35))
                .unwrap();
        };
        let add_source_1 = |circuit: &mut Circuit| {
            circuit
                .add_voltage_source("V1", source_1.clone(), NodeId::ground(), volts(0.7))
                .unwrap();
        };
        if reverse_elements {
            add_diode_2(&mut circuit);
            add_diode_1(&mut circuit);
            add_resistor_2(&mut circuit);
            add_resistor_1(&mut circuit);
            add_source_2(&mut circuit);
            add_source_1(&mut circuit);
        } else {
            add_source_1(&mut circuit);
            add_source_2(&mut circuit);
            add_resistor_1(&mut circuit);
            add_resistor_2(&mut circuit);
            add_diode_1(&mut circuit);
            add_diode_2(&mut circuit);
        }
        circuit
    }

    fn synthetic_stiff_two_source_parallel_diode_circuit(reverse_elements: bool) -> Circuit {
        let mut circuit = Circuit::new();
        let source_1 = circuit.add_node("stiff_source_1").unwrap();
        let source_2 = circuit.add_node("stiff_source_2").unwrap();
        let junction = circuit.add_node("stiff_junction").unwrap();
        let add_components = |circuit: &mut Circuit| {
            circuit
                .add_voltage_source("SV1", source_1.clone(), NodeId::ground(), volts(6.0))
                .unwrap();
            circuit
                .add_voltage_source("SV2", source_2.clone(), NodeId::ground(), volts(2.0))
                .unwrap();
            circuit
                .add_resistor("SR1", source_1.clone(), junction.clone(), ohms(1_000.0))
                .unwrap();
            circuit
                .add_resistor("SR2", source_2.clone(), junction.clone(), ohms(1_500.0))
                .unwrap();
            circuit
                .add_shockley_diode(
                    "SD1",
                    junction.clone(),
                    NodeId::ground(),
                    amps(1.0e-15),
                    0.7,
                    kelvins(300.0),
                )
                .unwrap();
            circuit
                .add_shockley_diode(
                    "SD2",
                    junction.clone(),
                    NodeId::ground(),
                    amps(3.0e-15),
                    0.8,
                    kelvins(300.0),
                )
                .unwrap();
        };
        if reverse_elements {
            // Reverse both component class and within-class insertion order.
            circuit
                .add_shockley_diode(
                    "SD2",
                    junction.clone(),
                    NodeId::ground(),
                    amps(3.0e-15),
                    0.8,
                    kelvins(300.0),
                )
                .unwrap();
            circuit
                .add_shockley_diode(
                    "SD1",
                    junction.clone(),
                    NodeId::ground(),
                    amps(1.0e-15),
                    0.7,
                    kelvins(300.0),
                )
                .unwrap();
            circuit
                .add_resistor("SR2", source_2.clone(), junction.clone(), ohms(1_500.0))
                .unwrap();
            circuit
                .add_resistor("SR1", source_1.clone(), junction.clone(), ohms(1_000.0))
                .unwrap();
            circuit
                .add_voltage_source("SV2", source_2, NodeId::ground(), volts(2.0))
                .unwrap();
            circuit
                .add_voltage_source("SV1", source_1, NodeId::ground(), volts(6.0))
                .unwrap();
        } else {
            add_components(&mut circuit);
        }
        circuit
    }

    #[test]
    fn solves_multi_source_shockley_junction_against_independent_bisection() {
        // Synthetic fixed-300 K junction: 0.7 V / 1 kΩ and 0.35 V / 2 kΩ
        // ideal-source branches feed unequal parallel Shockley diodes. The
        // finite [0 V, 0.9 V] bracket has opposite-sign scalar KCL residuals.
        // This characterizes this topology only; the ideal diode model has no
        // breakdown, charge storage, series resistance, or self-heating.
        let source_voltages = [0.7, 0.35];
        let resistances = [1_000.0, 2_000.0];
        let diode_parameters = [(1.0e-12, 1.0), (2.0e-11, 1.5)];
        let temperature_k = 300.0;
        let expected_voltage = bisect_two_source_parallel_diode_voltage(
            source_voltages,
            resistances,
            diode_parameters,
            temperature_k,
            [0.0, 0.9],
        );
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let expected_diode_currents = diode_parameters.map(|(saturation_current, n)| {
            saturation_current * (expected_voltage / (n * thermal_voltage)).exp_m1()
        });
        let expected_resistor_currents = source_voltages
            .iter()
            .zip(resistances)
            .map(|(source, resistance)| (source - expected_voltage) / resistance)
            .collect::<Vec<_>>();
        let expected_source_currents = expected_resistor_currents
            .iter()
            .map(|current| -*current)
            .collect::<Vec<_>>();

        let forward = synthetic_two_source_parallel_diode_circuit(false);
        let reverse = synthetic_two_source_parallel_diode_circuit(true);
        close(expected_voltage, 0.485_226_314_524_073_3, 2.0e-15);
        close(
            expected_diode_currents[0],
            1.417_239_712_589_890_5e-4,
            2.0e-15,
        );
        close(
            expected_diode_currents[1],
            5.436_556_954_901_537e-6,
            2.0e-15,
        );
        close(
            expected_resistor_currents[0],
            2.147_736_854_759_266_7e-4,
            2.0e-15,
        );
        close(
            expected_resistor_currents[1],
            -6.761_315_726_203_665e-5,
            2.0e-15,
        );
        close(
            expected_source_currents[0],
            -2.147_736_854_759_266_7e-4,
            2.0e-15,
        );
        close(
            expected_source_currents[1],
            6.761_315_726_203_665e-5,
            2.0e-15,
        );
        assert!(expected_source_currents[0] < 0.0 && expected_source_currents[1] > 0.0);
        close(
            expected_diode_currents.iter().sum(),
            expected_resistor_currents.iter().sum(),
            2.0e-18,
        );

        // At this independently derived root, source branch currents are the
        // negatives of each source-to-junction resistor current. Thus V1
        // supplies current and V2 absorbs current. The scalar root residual
        // divided by the sum of magnitudes is the only nonzero original MNA
        // row error; bisection reaches a fixture-specific eta below 5e-15.
        let junction_residual = (expected_diode_currents.iter().sum::<f64>()
            - expected_resistor_currents.iter().sum::<f64>())
        .abs();
        let junction_scale = expected_diode_currents
            .iter()
            .chain(&expected_resistor_currents)
            .map(|current| current.abs())
            .sum::<f64>();
        let junction_eta = junction_residual / junction_scale;
        let source_kcl_eta = expected_resistor_currents
            .iter()
            .zip(&expected_source_currents)
            .map(|(resistor_current, source_current)| {
                (resistor_current + source_current).abs()
                    / (resistor_current.abs() + source_current.abs())
            })
            .fold(0.0_f64, f64::max);
        // Source node potentials are the exact declared source voltages, so
        // each voltage-constraint row has zero residual at this reference.
        let source_voltage_eta = 0.0_f64;
        let reference_eta = junction_eta.max(source_kcl_eta).max(source_voltage_eta);
        assert!(reference_eta <= 5.0e-15, "reference eta {reference_eta:e}");

        let explicit_50 = forward
            .solve_dc_with_options(DcNewtonOptions {
                max_iterations: 50,
                ..DcNewtonOptions::default()
            })
            .unwrap();
        let default_result = forward.solve_dc().unwrap();
        let reversed_result = reverse.solve_dc().unwrap();
        for result in [&explicit_50, &default_result, &reversed_result] {
            close(
                result
                    .node_voltage(&NodeId::new("junction").unwrap())
                    .unwrap()
                    .get(),
                expected_voltage,
                2.0e-15,
            );
            for (id, expected) in ["D1", "D2"].into_iter().zip(expected_diode_currents) {
                close(result.branch_current(id).unwrap().get(), expected, 2.0e-15);
            }
            for (id, expected) in ["R1", "R2"]
                .into_iter()
                .zip(expected_resistor_currents.iter().copied())
            {
                close(result.branch_current(id).unwrap().get(), expected, 2.0e-15);
            }
            for (id, expected) in ["V1", "V2"]
                .into_iter()
                .zip(expected_source_currents.iter().copied())
            {
                close(result.branch_current(id).unwrap().get(), expected, 2.0e-15);
            }
            assert!(result.componentwise_backward_error() <= 1.0e-12);
            assert_eq!(result.matrix_order(), 5);
        }
        close(
            default_result
                .node_voltage(&NodeId::new("junction").unwrap())
                .unwrap()
                .get(),
            reversed_result
                .node_voltage(&NodeId::new("junction").unwrap())
                .unwrap()
                .get(),
            2.0e-15,
        );
        for id in ["D1", "D2", "R1", "R2", "V1", "V2"] {
            close(
                default_result.branch_current(id).unwrap().get(),
                reversed_result.branch_current(id).unwrap().get(),
                2.0e-15,
            );
        }

        // One update may make progress in aggregate row error while the
        // maximum row still equals one. It must not be reported as a solution.
        let one_update_options = DcNewtonOptions {
            max_iterations: 1,
            absolute_voltage_tolerance: volts(2.0e-9),
            absolute_current_tolerance: amps(3.0e-10),
            componentwise_backward_error_tolerance: 5.0e-13,
            ..DcNewtonOptions::default()
        };
        let one_update_error = forward
            .solve_dc_with_options(one_update_options)
            .unwrap_err();
        let failure_text = one_update_error.to_string();
        let CircuitError::DcNewtonDidNotConverge {
            iterations: 1,
            backward_error,
            diagnostics,
        } = one_update_error
        else {
            panic!("expected iteration-limit error, got {one_update_error:?}");
        };
        assert!(backward_error > MAX_COMPONENTWISE_BACKWARD_ERROR);
        assert!(diagnostics.last_accepted_max_voltage_update.is_some());
        assert!(diagnostics.last_accepted_max_current_update.is_some());
        assert_eq!(diagnostics.absolute_voltage_tolerance, volts(2.0e-9));
        assert_eq!(diagnostics.absolute_current_tolerance, amps(3.0e-10));
        assert_eq!(diagnostics.componentwise_backward_error_tolerance, 5.0e-13);
        assert_eq!(diagnostics.line_search, None);
        assert!(failure_text.contains("componentwise backward error"));
        assert!(failure_text.contains("ΔV="));
        assert!(failure_text.contains("tolerance 2e-9 V"));
        assert!(failure_text.contains("ΔI="));
        assert!(failure_text.contains("tolerance 3e-10 A"));
    }

    #[test]
    fn dc_newton_line_search_failure_reports_trial_and_tolerance_diagnostics() {
        let options = DcNewtonOptions {
            maximum_voltage_step: volts(1.0e-20),
            absolute_voltage_tolerance: volts(2.0e-9),
            absolute_current_tolerance: amps(3.0e-10),
            componentwise_backward_error_tolerance: 5.0e-13,
            max_backtracking_steps: 1,
            ..DcNewtonOptions::default()
        };
        for reverse_elements in [false, true] {
            let (circuit, _, supply_voltage, resistance, saturation_current, temperature_k) =
                synthetic_series_diode_with_order(reverse_elements);
            let error = circuit.solve_dc_with_options(options).unwrap_err();
            let failure_text = error.to_string();
            let CircuitError::DcNewtonLineSearchFailed {
                iteration,
                backward_error,
                diagnostics,
            } = error
            else {
                panic!("expected deterministic line-search failure, got {error:?}");
            };
            assert_eq!(iteration, 1);
            assert!(backward_error.is_finite() && backward_error >= 0.0);
            assert_eq!(diagnostics.last_accepted_max_voltage_update, None);
            assert_eq!(diagnostics.last_accepted_max_current_update, None);
            assert_eq!(diagnostics.absolute_voltage_tolerance, volts(2.0e-9));
            assert_eq!(diagnostics.absolute_current_tolerance, amps(3.0e-10));
            assert_eq!(diagnostics.componentwise_backward_error_tolerance, 5.0e-13);
            let line_search = diagnostics
                .line_search
                .expect("line-search failure records its candidate trials");
            assert_eq!(line_search.attempted_trials, 2);
            assert_eq!(line_search.maximum_backtracking_steps, 1);
            assert!(line_search.last_attempted_scale.is_finite());
            assert!(line_search.last_attempted_scale > 0.0);
            assert!(line_search.last_attempted_scale <= 1.0);
            let independent_target_voltage = independent_series_diode_zero_bias_target(
                supply_voltage,
                resistance,
                saturation_current,
                temperature_k,
            );
            let independent_final_scale =
                (options.maximum_voltage_step.get() / independent_target_voltage) * 0.5;
            close(
                line_search.last_attempted_scale,
                independent_final_scale,
                independent_final_scale * 1.0e-12,
            );

            let expected_rows = independent_series_diode_failure_rows(
                supply_voltage,
                resistance,
                saturation_current,
                temperature_k,
                line_search.last_attempted_scale,
            );
            let expected_row = if expected_rows[1].2 > expected_rows[0].2 {
                1
            } else {
                0
            };
            let worst = diagnostics
                .worst_original_equation
                .expect("failure includes its worst original-equation row");
            assert_eq!(worst.row, expected_row);
            assert_eq!(
                worst.location,
                DcNewtonResidualLocation::Kcl(
                    NodeId::new(if expected_row == 0 { "diode" } else { "supply" },).unwrap()
                )
            );
            assert_eq!(
                worst.evaluation,
                DcNewtonResidualEvaluation::LineSearchTrial {
                    step_scale: line_search.last_attempted_scale
                }
            );
            let MnaResidualValue::Amps(residual) = worst.residual else {
                panic!("KCL residual must be typed in amperes");
            };
            let MnaResidualValue::Amps(scale) = worst.scale else {
                panic!("KCL scale must be typed in amperes");
            };
            let expected = expected_rows[expected_row];
            close(residual.get(), expected.0, 1.0e-15);
            close(scale.get(), expected.1, 1.0e-15);
            close(worst.componentwise_backward_error, expected.2, 2.0e-12);
            close(backward_error, expected.2, 2.0e-12);
            assert!(failure_text.contains("2 candidate(s)"));
            assert!(failure_text.contains("final scale"));
            assert!(failure_text.contains("ΔV=unavailable V"));
            assert!(failure_text.contains("componentwise backward error"));
            assert!(failure_text.contains("worst original-equation row KCL at node"));
            assert!(failure_text.contains("b-Ax="));
            assert!(failure_text.contains("componentwise eta="));
        }
    }

    #[test]
    fn dc_newton_iteration_limit_reports_original_row_against_independent_step() {
        let options = DcNewtonOptions {
            max_iterations: 1,
            maximum_voltage_step: volts(0.1),
            ..DcNewtonOptions::default()
        };
        for reverse_elements in [false, true] {
            let (circuit, _, supply_voltage, resistance, saturation_current, temperature_k) =
                synthetic_series_diode_with_order(reverse_elements);
            let error = circuit.solve_dc_with_options(options).unwrap_err();
            let failure_text = error.to_string();
            let CircuitError::DcNewtonDidNotConverge {
                iterations: 1,
                backward_error,
                diagnostics,
            } = error
            else {
                panic!("expected one-update iteration limit, got {error:?}");
            };
            let expected_rows = independent_series_diode_failure_rows(
                supply_voltage,
                resistance,
                saturation_current,
                temperature_k,
                (options.maximum_voltage_step.get()
                    / independent_series_diode_zero_bias_target(
                        supply_voltage,
                        resistance,
                        saturation_current,
                        temperature_k,
                    ))
                .min(1.0),
            );
            let expected_row = if expected_rows[1].2 > expected_rows[0].2 {
                1
            } else {
                0
            };
            let worst = diagnostics
                .worst_original_equation
                .expect("iteration limit includes its worst original-equation row");
            assert_eq!(worst.row, expected_row);
            assert_eq!(
                worst.location,
                DcNewtonResidualLocation::Kcl(
                    NodeId::new(if expected_row == 0 { "diode" } else { "supply" },).unwrap()
                )
            );
            assert_eq!(worst.evaluation, DcNewtonResidualEvaluation::CurrentIterate);
            let MnaResidualValue::Amps(residual) = worst.residual else {
                panic!("KCL residual must be typed in amperes");
            };
            let MnaResidualValue::Amps(scale) = worst.scale else {
                panic!("KCL scale must be typed in amperes");
            };
            let expected = expected_rows[expected_row];
            close(residual.get(), expected.0, 1.0e-15);
            close(scale.get(), expected.1, 1.0e-15);
            close(worst.componentwise_backward_error, expected.2, 2.0e-12);
            close(backward_error, expected.2, 2.0e-12);
            assert!(failure_text.contains("worst original-equation row KCL at node"));
            assert!(failure_text.contains("current iterate"));
            assert!(failure_text.contains("b-Ax="));
        }
    }

    #[test]
    fn dc_newton_line_search_reports_voltage_constraint_in_volts() {
        let options = DcNewtonOptions {
            maximum_voltage_step: volts(1.0e-20),
            max_backtracking_steps: 1,
            ..DcNewtonOptions::default()
        };
        let source_voltage = 0.7_f64;
        let resistance = 1_000.0_f64;
        let saturation_current = 1.0e-12_f64;
        let temperature_k = 300.0_f64;
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let diode_conductance = saturation_current / thermal_voltage;
        let target_negative =
            -(source_voltage / resistance) / (2.0 / resistance + diode_conductance);
        let target_positive = target_negative + source_voltage;
        let first_scale =
            options.maximum_voltage_step.get() / target_positive.abs().max(target_negative.abs());
        let expected_final_scale = first_scale * 0.5;

        for reverse_elements in [false, true] {
            let circuit = synthetic_floating_source_diode_circuit(reverse_elements);
            let error = circuit.solve_dc_with_options(options).unwrap_err();
            let failure_text = error.to_string();
            let CircuitError::DcNewtonLineSearchFailed {
                iteration,
                backward_error,
                diagnostics,
            } = error
            else {
                panic!("expected a bounded voltage-constraint line-search failure, got {error:?}");
            };
            assert_eq!(iteration, 1);
            let line_search = diagnostics.line_search.unwrap();
            assert_eq!(line_search.attempted_trials, 2);
            close(
                line_search.last_attempted_scale,
                expected_final_scale,
                expected_final_scale * 1.0e-12,
            );
            let worst = diagnostics.worst_original_equation.unwrap();
            assert_eq!(worst.row, 2);
            assert_eq!(
                worst.location,
                DcNewtonResidualLocation::VoltageConstraint("FV1".to_owned())
            );
            assert_eq!(
                worst.evaluation,
                DcNewtonResidualEvaluation::LineSearchTrial {
                    step_scale: expected_final_scale
                }
            );

            // The independent tangent is the floating-source supernode KCL
            // with diode conductance g(0)=Is/VT. The candidate is the failed
            // line-search fraction of this source-constrained target.
            let trial_negative = expected_final_scale * target_negative;
            let trial_positive = expected_final_scale * target_positive;
            let expected_residual = source_voltage - (trial_positive - trial_negative);
            let expected_scale = source_voltage.abs() + trial_positive.abs() + trial_negative.abs();
            let MnaResidualValue::Volts(residual) = worst.residual else {
                panic!("ideal voltage-constraint residual must be typed in volts");
            };
            let MnaResidualValue::Volts(scale) = worst.scale else {
                panic!("ideal voltage-constraint scale must be typed in volts");
            };
            close(residual.get(), expected_residual, 1.0e-15);
            close(scale.get(), expected_scale, 1.0e-15);
            close(
                worst.componentwise_backward_error,
                expected_residual.abs() / expected_scale,
                2.0e-12,
            );
            close(
                backward_error,
                expected_residual.abs() / expected_scale,
                2.0e-12,
            );
            assert!(failure_text.contains("voltage constraint \"FV1\""));
            assert!(failure_text.contains("b-Ax="));
            assert!(failure_text.contains(" V, scale="));
        }
    }

    fn independent_series_diode_failure_rows(
        supply_voltage: f64,
        resistance: f64,
        saturation_current: f64,
        temperature_k: f64,
        step_scale: f64,
    ) -> [(f64, f64, f64); 2] {
        // The first Newton target is independently reduced to the single
        // diode-node KCL tangent at Vd=0. The supply node is fixed at Vs, the
        // initial diode current is zero, and g(0)=Is/VT. This helper does not
        // assemble MNA or call the production Newton implementation.
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let target_voltage = independent_series_diode_zero_bias_target(
            supply_voltage,
            resistance,
            saturation_current,
            temperature_k,
        );
        let trial_voltage = step_scale * target_voltage;
        let trial_source_current = step_scale * (-(supply_voltage - target_voltage) / resistance);
        let resistor_current = (supply_voltage - trial_voltage) / resistance;
        let diode_current = saturation_current * (trial_voltage / thermal_voltage).exp_m1();
        let diode_signed_residual = resistor_current - diode_current;
        let diode_scale = resistor_current.abs() + diode_current.abs();
        let supply_signed_residual = -(resistor_current + trial_source_current);
        let supply_scale = resistor_current.abs() + trial_source_current.abs();
        [
            (
                diode_signed_residual,
                diode_scale,
                diode_signed_residual.abs() / diode_scale,
            ),
            (
                supply_signed_residual,
                supply_scale,
                supply_signed_residual.abs() / supply_scale,
            ),
        ]
    }

    fn independent_series_diode_zero_bias_target(
        supply_voltage: f64,
        resistance: f64,
        saturation_current: f64,
        temperature_k: f64,
    ) -> f64 {
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let zero_bias_conductance = saturation_current / thermal_voltage;
        (supply_voltage / resistance) / (1.0 / resistance + zero_bias_conductance)
    }

    #[test]
    fn solves_two_source_parallel_series_resistance_diodes_against_bisection() {
        // Synthetic fixed-300 K Shockley branches, not calibrated devices.
        // Unequal voltage-source/resistor branches feed two parallel diodes,
        // each with nonzero series resistance. Breakdown, charge,
        // temperature dependence, and self-heating are excluded.
        let source_voltages = [0.7, 0.35];
        let resistances = [1_000.0, 2_000.0];
        let diode_parameters = [(1.0e-12, 1.0, 18.0), (2.0e-11, 1.5, 47.0)];
        let temperature_k = 300.0;
        let (expected_voltage, expected_diode_currents) =
            bisect_two_source_parallel_series_resistance_diode_voltage(
                source_voltages,
                resistances,
                diode_parameters,
                temperature_k,
                [0.0, 0.9],
            );
        let expected_resistor_currents = source_voltages
            .iter()
            .zip(resistances)
            .map(|(source, resistance)| (source - expected_voltage) / resistance)
            .collect::<Vec<_>>();
        let expected_source_currents = expected_resistor_currents
            .iter()
            .map(|current| -*current)
            .collect::<Vec<_>>();

        // Golden values pin the nested terminal-law/current and shared-node
        // KCL bisections. V1 supplies current; V2 absorbs it from the shared
        // junction. Branch currents are positive in each element's declared
        // terminal order.
        close(expected_voltage, 0.487_146_347_601_765_23, 2.0e-15);
        close(expected_diode_currents[0], 1.386_071_086_683_63e-4, 2.0e-18);
        close(
            expected_diode_currents[1],
            5.673_369_928_988_405e-6,
            2.0e-18,
        );
        close(
            expected_resistor_currents[0],
            2.128_536_523_982_347_7e-4,
            2.0e-18,
        );
        close(
            expected_resistor_currents[1],
            -6.857_317_380_088_262e-5,
            2.0e-18,
        );
        close(
            expected_source_currents[0],
            -2.128_536_523_982_347_7e-4,
            2.0e-18,
        );
        close(
            expected_source_currents[1],
            6.857_317_380_088_262e-5,
            2.0e-18,
        );
        assert!(expected_diode_currents[0] > 0.0 && expected_diode_currents[1] > 0.0);
        assert!(expected_resistor_currents[0] > 0.0 && expected_resistor_currents[1] < 0.0);
        assert!(expected_source_currents[0] < 0.0 && expected_source_currents[1] > 0.0);
        close(
            expected_diode_currents.iter().sum(),
            expected_resistor_currents.iter().sum(),
            2.0e-18,
        );

        // The reference's original-equation residual is limited to the
        // shared-node KCL row; source-node KCL and voltage constraints close
        // algebraically at the declared source voltages.
        let junction_residual = (expected_diode_currents.iter().sum::<f64>()
            - expected_resistor_currents.iter().sum::<f64>())
        .abs();
        let junction_scale = expected_diode_currents
            .iter()
            .chain(&expected_resistor_currents)
            .map(|current| current.abs())
            .sum::<f64>();
        let junction_eta = junction_residual / junction_scale;
        let source_kcl_eta = expected_resistor_currents
            .iter()
            .zip(&expected_source_currents)
            .map(|(resistor_current, source_current)| {
                (resistor_current + source_current).abs()
                    / (resistor_current.abs() + source_current.abs())
            })
            .fold(0.0_f64, f64::max);
        let reference_eta = junction_eta.max(source_kcl_eta);
        assert!(reference_eta <= 5.0e-15, "reference eta {reference_eta:e}");

        let forward = synthetic_two_source_parallel_series_resistance_diode_circuit(false);
        let reversed = synthetic_two_source_parallel_series_resistance_diode_circuit(true);
        let explicit_50 = forward
            .solve_dc_with_options(DcNewtonOptions {
                max_iterations: 50,
                ..DcNewtonOptions::default()
            })
            .unwrap();
        let default_result = forward.solve_dc().unwrap();
        let reversed_result = reversed.solve_dc().unwrap();

        for result in [&explicit_50, &default_result, &reversed_result] {
            close(
                result
                    .node_voltage(&NodeId::new("source_1").unwrap())
                    .unwrap()
                    .get(),
                source_voltages[0],
                0.0,
            );
            close(
                result
                    .node_voltage(&NodeId::new("source_2").unwrap())
                    .unwrap()
                    .get(),
                source_voltages[1],
                0.0,
            );
            close(
                result
                    .node_voltage(&NodeId::new("junction").unwrap())
                    .unwrap()
                    .get(),
                expected_voltage,
                2.0e-12,
            );
            for (id, expected) in ["D1", "D2"].into_iter().zip(expected_diode_currents) {
                close(result.branch_current(id).unwrap().get(), expected, 2.0e-15);
            }
            for (id, expected) in ["R1", "R2"]
                .into_iter()
                .zip(expected_resistor_currents.iter().copied())
            {
                close(result.branch_current(id).unwrap().get(), expected, 2.0e-15);
            }
            for (id, expected) in ["V1", "V2"]
                .into_iter()
                .zip(expected_source_currents.iter().copied())
            {
                close(result.branch_current(id).unwrap().get(), expected, 2.0e-15);
            }
            assert!(result.branch_current("D1").unwrap().get() > 0.0);
            assert!(result.branch_current("D2").unwrap().get() > 0.0);
            assert!(result.branch_current("R1").unwrap().get() > 0.0);
            assert!(result.branch_current("R2").unwrap().get() < 0.0);
            assert!(result.branch_current("V1").unwrap().get() < 0.0);
            assert!(result.branch_current("V2").unwrap().get() > 0.0);
            close(
                result.branch_current("R1").unwrap().get()
                    + result.branch_current("R2").unwrap().get()
                    - result.branch_current("D1").unwrap().get()
                    - result.branch_current("D2").unwrap().get(),
                0.0,
                2.0e-15,
            );
            for (resistor, source) in [("R1", "V1"), ("R2", "V2")] {
                close(
                    result.branch_current(resistor).unwrap().get()
                        + result.branch_current(source).unwrap().get(),
                    0.0,
                    2.0e-15,
                );
            }
            assert!(result.componentwise_backward_error() <= 1.0e-12);
            assert_eq!(result.matrix_order(), 5);
        }
        assert_eq!(default_result, explicit_50);
        for id in ["D1", "D2", "R1", "R2", "V1", "V2"] {
            close(
                default_result.branch_current(id).unwrap().get(),
                reversed_result.branch_current(id).unwrap().get(),
                2.0e-15,
            );
        }
    }

    #[test]
    fn stiff_multi_source_shockley_junction_matches_finite_bracket_reference() {
        // Synthetic fixed-300 K ideal Shockley fixture: 6 V/1 kΩ and
        // 2 V/1.5 kΩ supplies feed a shared junction through parallel diodes
        // with small Is and n below one. The finite [0, 1] V bracket is
        // checked by the independent scalar bisection helper. This is a
        // solver stress reference, not a calibrated physical device model.
        let source_voltages = [6.0, 2.0];
        let resistances = [1_000.0, 1_500.0];
        let diode_parameters = [(1.0e-15, 0.7), (3.0e-15, 0.8)];
        let temperature_k = 300.0;
        let scalar_kcl = |voltage: f64| {
            let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
            diode_parameters
                .iter()
                .map(|(saturation_current, n)| {
                    saturation_current * (voltage / (n * thermal_voltage)).exp_m1()
                })
                .sum::<f64>()
                - source_voltages
                    .iter()
                    .zip(resistances)
                    .map(|(source, resistance)| (source - voltage) / resistance)
                    .sum::<f64>()
        };
        assert!(scalar_kcl(0.0).is_finite() && scalar_kcl(1.0).is_finite());
        assert!(scalar_kcl(0.0) < 0.0 && scalar_kcl(1.0) > 0.0);
        let expected_voltage = bisect_two_source_parallel_diode_voltage(
            source_voltages,
            resistances,
            diode_parameters,
            temperature_k,
            [0.0, 1.0],
        );
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let expected_diode_currents = diode_parameters.map(|(saturation_current, n)| {
            saturation_current * (expected_voltage / (n * thermal_voltage)).exp_m1()
        });
        let expected_resistor_currents = source_voltages
            .iter()
            .zip(resistances)
            .map(|(source, resistance)| (source - expected_voltage) / resistance)
            .collect::<Vec<_>>();
        let expected_source_currents = expected_resistor_currents
            .iter()
            .map(|current| -*current)
            .collect::<Vec<_>>();

        // The independent reference KCL has a strict sign change at the
        // finite bracket endpoints; the helper asserts this before bisecting.
        assert!(expected_voltage > 0.0 && expected_voltage < 1.0);
        close(expected_voltage, 0.532_420_853_551_306, 2.0e-15);
        close(
            expected_diode_currents[0],
            5.991_535_132_340_906e-3,
            2.0e-15,
        );
        close(
            expected_diode_currents[1],
            4.544_301_117_402_948e-4,
            2.0e-15,
        );
        close(
            expected_resistor_currents[0],
            5.467_579_146_448_694e-3,
            2.0e-15,
        );
        close(
            expected_resistor_currents[1],
            9.783_860_976_324_626e-4,
            2.0e-15,
        );
        assert!(expected_diode_currents.iter().all(|current| *current > 0.0));
        assert!(expected_source_currents
            .iter()
            .all(|current| *current < 0.0));
        close(
            expected_diode_currents.iter().sum(),
            expected_resistor_currents.iter().sum(),
            1.0e-16,
        );

        // Compute the original KCL row's dimensionless backward error from
        // the scalar reference. Each source-node KCL and voltage-constraint
        // row is separately represented by its signed branch equations.
        let junction_residual = (expected_diode_currents.iter().sum::<f64>()
            - expected_resistor_currents.iter().sum::<f64>())
        .abs();
        let junction_scale = expected_diode_currents
            .iter()
            .chain(&expected_resistor_currents)
            .map(|current| current.abs())
            .sum::<f64>();
        let junction_eta = junction_residual / junction_scale;
        let source_kcl_eta = expected_resistor_currents
            .iter()
            .zip(&expected_source_currents)
            .map(|(resistor_current, source_current)| {
                (resistor_current + source_current).abs()
                    / (resistor_current.abs() + source_current.abs())
            })
            .fold(0.0_f64, f64::max);
        let source_voltage_eta = source_voltages
            .iter()
            .zip(source_voltages)
            .map(|(node_potential, source_voltage)| {
                (node_potential - source_voltage).abs()
                    / (node_potential.abs() + source_voltage.abs())
            })
            .fold(0.0_f64, f64::max);
        let reference_eta = junction_eta.max(source_kcl_eta).max(source_voltage_eta);
        assert!(reference_eta <= 5.0e-15, "reference eta {reference_eta:e}");

        let forward = synthetic_stiff_two_source_parallel_diode_circuit(false);
        let reverse = synthetic_stiff_two_source_parallel_diode_circuit(true);
        let explicit_50 = forward
            .solve_dc_with_options(DcNewtonOptions {
                max_iterations: 50,
                ..DcNewtonOptions::default()
            })
            .unwrap();
        let default_result = forward.solve_dc().unwrap();
        let reversed_result = reverse.solve_dc().unwrap();
        for result in [&explicit_50, &default_result, &reversed_result] {
            close(
                result
                    .node_voltage(&NodeId::new("stiff_junction").unwrap())
                    .unwrap()
                    .get(),
                expected_voltage,
                2.0e-13,
            );
            for (id, expected) in ["SD1", "SD2"].into_iter().zip(expected_diode_currents) {
                close(result.branch_current(id).unwrap().get(), expected, 2.0e-12);
            }
            for (id, expected) in ["SR1", "SR2"]
                .into_iter()
                .zip(expected_resistor_currents.iter().copied())
            {
                close(result.branch_current(id).unwrap().get(), expected, 2.0e-13);
            }
            for (id, expected) in ["SV1", "SV2"]
                .into_iter()
                .zip(expected_source_currents.iter().copied())
            {
                close(result.branch_current(id).unwrap().get(), expected, 2.0e-13);
            }
            assert!(result.componentwise_backward_error() <= 1.0e-12);
            assert_eq!(result.matrix_order(), 5);
        }
        for id in ["SD1", "SD2", "SR1", "SR2", "SV1", "SV2"] {
            close(
                default_result.branch_current(id).unwrap().get(),
                reversed_result.branch_current(id).unwrap().get(),
                2.0e-13,
            );
        }
    }

    #[test]
    fn solves_ungrounded_voltage_source_constraint_with_a_shockley_diode() {
        // Synthetic fixed-300 K ideal Shockley reference. The ideal source
        // connects two ungrounded nodes (Vp - Vn = 0.7 V); separate 1 kΩ
        // resistors connect each node to ground, and a diode is oriented from
        // ground to the source-negative node. The diode is forward-biased.
        // This checks a voltage-source constraint component which the
        // source-aware initial seed does not anchor directly to ground. It is
        // not a calibrated part model and excludes breakdown, charge,
        // temperature-dependent Is, series resistance, and self-heating.
        let source_voltage = 0.7;
        let resistance = 1_000.0;
        let saturation_current = 1.0e-12;
        let emission_coefficient = 1.0;
        let temperature_k = 300.0;
        let expected_negative_voltage = bisect_floating_source_diode_voltage(
            source_voltage,
            resistance,
            resistance,
            saturation_current,
            emission_coefficient,
            temperature_k,
        );
        let expected_positive_voltage = expected_negative_voltage + source_voltage;
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let expected_diode_current = saturation_current
            * (-expected_negative_voltage / (emission_coefficient * thermal_voltage)).exp_m1();
        let expected_positive_resistor_current = expected_positive_voltage / resistance;
        let expected_negative_resistor_current = expected_negative_voltage / resistance;
        // The source branch current is positive from its positive terminal to
        // its negative terminal; KCL at the positive node therefore gives
        // this negative value while the source supplies the network.
        let expected_source_current = -expected_positive_resistor_current;

        // Golden values pin the scalar supernode bisection independently of
        // the circuit MNA/Newton solve. A 2e-12 V node tolerance maps to
        // 2e-15 A through either 1 kΩ resistor; the diode-current tolerance
        // is a separate absolute check. These are numerical fixture bounds,
        // not physical uncertainty claims.
        close(expected_negative_voltage, -0.349_626_376_621_824_7, 2.0e-15);
        close(expected_positive_voltage, 0.350_373_623_378_175_24, 2.0e-15);
        close(expected_diode_current, 7.472_467_563_503_805e-7, 2.0e-19);
        close(
            expected_positive_resistor_current,
            3.503_736_233_781_752e-4,
            2.0e-18,
        );
        close(
            expected_negative_resistor_current,
            -3.496_263_766_218_247e-4,
            2.0e-18,
        );
        close(expected_source_current, -3.503_736_233_781_752e-4, 2.0e-18);
        close(
            expected_positive_resistor_current + expected_negative_resistor_current
                - expected_diode_current,
            0.0,
            5.0e-16,
        );
        close(
            expected_negative_resistor_current - expected_diode_current - expected_source_current,
            0.0,
            5.0e-16,
        );
        assert!(expected_diode_current > 0.0);
        assert!(expected_source_current < 0.0);

        let forward = synthetic_floating_source_diode_circuit(false);
        let reversed = synthetic_floating_source_diode_circuit(true);
        let explicit_50 = forward
            .solve_dc_with_options(DcNewtonOptions {
                max_iterations: 50,
                ..DcNewtonOptions::default()
            })
            .unwrap();
        let default_result = forward.solve_dc().unwrap();
        let reversed_result = reversed.solve_dc().unwrap();
        for result in [&explicit_50, &default_result, &reversed_result] {
            close(
                result
                    .node_voltage(&NodeId::new("floating_positive").unwrap())
                    .unwrap()
                    .get(),
                expected_positive_voltage,
                2.0e-12,
            );
            close(
                result
                    .node_voltage(&NodeId::new("floating_negative").unwrap())
                    .unwrap()
                    .get(),
                expected_negative_voltage,
                2.0e-12,
            );
            close(
                result.branch_current("FD1").unwrap().get(),
                expected_diode_current,
                2.0e-15,
            );
            close(
                result.branch_current("FR1").unwrap().get(),
                expected_positive_resistor_current,
                2.0e-15,
            );
            close(
                result.branch_current("FR2").unwrap().get(),
                expected_negative_resistor_current,
                2.0e-15,
            );
            close(
                result.branch_current("FV1").unwrap().get(),
                expected_source_current,
                2.0e-15,
            );
            assert!(result.componentwise_backward_error() <= 1.0e-12);
            assert_eq!(result.matrix_order(), 3);
        }
        for id in ["FD1", "FR1", "FR2", "FV1"] {
            close(
                default_result.branch_current(id).unwrap().get(),
                reversed_result.branch_current(id).unwrap().get(),
                2.0e-15,
            );
        }
    }

    #[test]
    fn solves_floating_source_constraint_with_series_shockley_diode_against_bisection() {
        // Synthetic fixed-300 K ideal Shockley topology. An ungrounded 0.7 V
        // source spans two nodes, each returned to ground through 1 kΩ. A
        // ground-to-negative-node diode has 18 Ω lumped series resistance.
        // The root is derived by scalar supernode-KCL bisection in junction
        // voltage, independently of MNA assembly/Newton iteration.
        let source_voltage = 0.7;
        let resistance = 1_000.0;
        let saturation_current = 1.0e-12;
        let emission_coefficient = 1.0;
        let temperature_k = 300.0;
        let series_resistance = 18.0;
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let expected_junction_voltage = bisect_floating_source_series_diode_junction_voltage(
            source_voltage,
            [resistance, resistance],
            (saturation_current, emission_coefficient),
            temperature_k,
            series_resistance,
            [0.0, 1.0],
        );
        let expected_diode_current = saturation_current
            * (expected_junction_voltage / (emission_coefficient * thermal_voltage)).exp_m1();
        let expected_terminal_voltage =
            expected_junction_voltage + series_resistance * expected_diode_current;
        let expected_negative_voltage = -expected_terminal_voltage;
        let expected_positive_voltage = source_voltage + expected_negative_voltage;
        let expected_positive_resistor_current = expected_positive_voltage / resistance;
        let expected_negative_resistor_current = expected_negative_voltage / resistance;
        let expected_source_current = -expected_positive_resistor_current;

        // Golden values pin this independent scalar reference. The 2e-12 V
        // solver bound also corresponds to 2e-15 A through either resistor.
        close(expected_junction_voltage, 0.349_613_124_548_729_4, 2.0e-15);
        close(expected_diode_current, 7.468_638_055_416_836e-7, 2.0e-19);
        close(expected_terminal_voltage, 0.349_626_568_097_229_14, 2.0e-15);
        close(expected_positive_voltage, 0.350_373_431_902_770_8, 2.0e-15);
        close(
            expected_negative_voltage,
            -0.349_626_568_097_229_14,
            2.0e-15,
        );
        close(
            expected_positive_voltage - expected_negative_voltage,
            source_voltage,
            2.0e-15,
        );
        close(
            expected_positive_resistor_current + expected_negative_resistor_current
                - expected_diode_current,
            0.0,
            2.0e-16,
        );
        assert!(expected_positive_voltage > 0.0);
        assert!(expected_negative_voltage < 0.0);
        assert!(expected_diode_current > 0.0);
        assert!(expected_source_current < 0.0);

        let make_circuit = |reverse_elements: bool| {
            let mut circuit = Circuit::new();
            let positive = circuit.add_node("floating_positive").unwrap();
            let negative = circuit.add_node("floating_negative").unwrap();
            let add_source = |circuit: &mut Circuit| {
                circuit
                    .add_voltage_source(
                        "FV1",
                        positive.clone(),
                        negative.clone(),
                        volts(source_voltage),
                    )
                    .unwrap();
            };
            let add_positive_resistor = |circuit: &mut Circuit| {
                circuit
                    .add_resistor("FR1", positive.clone(), NodeId::ground(), ohms(resistance))
                    .unwrap();
            };
            let add_negative_resistor = |circuit: &mut Circuit| {
                circuit
                    .add_resistor("FR2", negative.clone(), NodeId::ground(), ohms(resistance))
                    .unwrap();
            };
            let add_diode = |circuit: &mut Circuit| {
                circuit
                    .add_shockley_diode_with_series_resistance(
                        "FD1",
                        NodeId::ground(),
                        negative.clone(),
                        amps(saturation_current),
                        emission_coefficient,
                        kelvins(temperature_k),
                        ohms(series_resistance),
                    )
                    .unwrap();
            };
            if reverse_elements {
                add_diode(&mut circuit);
                add_negative_resistor(&mut circuit);
                add_positive_resistor(&mut circuit);
                add_source(&mut circuit);
            } else {
                add_source(&mut circuit);
                add_positive_resistor(&mut circuit);
                add_negative_resistor(&mut circuit);
                add_diode(&mut circuit);
            }
            (circuit, positive, negative)
        };

        let (forward, positive, negative) = make_circuit(false);
        let (reversed, _, _) = make_circuit(true);
        let explicit_50 = forward
            .solve_dc_with_options(DcNewtonOptions {
                max_iterations: 50,
                ..DcNewtonOptions::default()
            })
            .unwrap();
        let default_result = forward.solve_dc().unwrap();
        let reversed_result = reversed.solve_dc().unwrap();
        let reversed_explicit_50 = reversed
            .solve_dc_with_options(DcNewtonOptions {
                max_iterations: 50,
                ..DcNewtonOptions::default()
            })
            .unwrap();
        for result in [
            &explicit_50,
            &default_result,
            &reversed_result,
            &reversed_explicit_50,
        ] {
            let actual_positive_voltage = result.node_voltage(&positive).unwrap().get();
            let actual_negative_voltage = result.node_voltage(&negative).unwrap().get();
            close(actual_positive_voltage, expected_positive_voltage, 2.0e-12);
            close(actual_negative_voltage, expected_negative_voltage, 2.0e-12);
            close(
                actual_positive_voltage - actual_negative_voltage,
                source_voltage,
                2.0e-12,
            );
            close(
                result.branch_current("FD1").unwrap().get(),
                expected_diode_current,
                3.0e-15,
            );
            close(
                result.branch_current("FR1").unwrap().get(),
                expected_positive_resistor_current,
                3.0e-15,
            );
            close(
                result.branch_current("FR2").unwrap().get(),
                expected_negative_resistor_current,
                3.0e-15,
            );
            close(
                result.branch_current("FV1").unwrap().get(),
                expected_source_current,
                3.0e-15,
            );
            close(
                result.branch_current("FR1").unwrap().get()
                    + result.branch_current("FV1").unwrap().get(),
                0.0,
                3.0e-15,
            );
            close(
                result.branch_current("FR1").unwrap().get()
                    + result.branch_current("FR2").unwrap().get()
                    - result.branch_current("FD1").unwrap().get(),
                0.0,
                3.0e-15,
            );
            close(
                result.branch_current("FR2").unwrap().get()
                    - result.branch_current("FV1").unwrap().get()
                    - result.branch_current("FD1").unwrap().get(),
                0.0,
                3.0e-15,
            );
            assert!(result.componentwise_backward_error() <= 1.0e-12);
            assert_eq!(result.matrix_order(), 3);
        }
        assert_eq!(default_result, explicit_50);
        assert_eq!(reversed_result, reversed_explicit_50);
    }

    #[test]
    fn solves_floating_source_near_reverse_saturation_diode_with_series_resistance() {
        // Synthetic fixed-300 K Shockley reference combining an ungrounded
        // source constraint with a reverse-biased diode close to, but not at,
        // the ideal no-breakdown current asymptote. This exercises one source
        // topology and operating point; it is not a general convergence claim
        // or a reverse-breakdown model.
        let source_voltage = 0.7;
        let resistance = 1.0e16;
        let saturation_current = 1.0e-12;
        let temperature_k = 300.0;
        let series_resistance = 18.0;
        let target_junction_voltage: f64 = -0.3;
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let target_diode_current =
            saturation_current * (target_junction_voltage / thermal_voltage).exp_m1();
        let target_negative_voltage =
            target_junction_voltage + series_resistance * target_diode_current;
        let target_positive_voltage = target_negative_voltage + source_voltage;
        let sink_current = -(target_positive_voltage / resistance
            + target_negative_voltage / resistance
            + target_diode_current);

        // The reference independently inverts the reverse-side terminal law
        // by bisection, then solves supernode KCL on the caller-supplied finite
        // bracket. The current sink is selected from the target junction
        // voltage above, independently of the circuit solver.
        let expected_negative_voltage =
            bisect_floating_source_reverse_series_diode_negative_voltage(
                source_voltage,
                resistance,
                saturation_current,
                temperature_k,
                series_resistance,
                sink_current,
                [-0.31, -0.29],
            );
        let expected_diode_current =
            bisect_reverse_series_resistance_diode_current_at_terminal_voltage(
                expected_negative_voltage,
                saturation_current,
                temperature_k,
                series_resistance,
            );
        let expected_positive_voltage = expected_negative_voltage + source_voltage;
        let expected_positive_resistor_current = expected_positive_voltage / resistance;
        let expected_negative_resistor_current = expected_negative_voltage / resistance;
        let expected_source_current = -expected_positive_resistor_current;

        close(target_diode_current, -9.999_908_752_323_474e-13, 2.0e-27);
        close(target_negative_voltage, -0.300_000_000_017_999_8, 2.0e-15);
        close(target_positive_voltage, 0.399_999_999_982_000_16, 2.0e-15);
        close(sink_current, 9.999_808_752_323_51e-13, 2.0e-27);
        close(expected_negative_voltage, target_negative_voltage, 2.0e-12);
        close(expected_diode_current, target_diode_current, 2.0e-24);
        close(
            expected_positive_resistor_current,
            3.999_999_999_820_001_6e-17,
            2.0e-28,
        );
        close(
            expected_negative_resistor_current,
            -3.000_000_000_179_998_4e-17,
            2.0e-28,
        );
        close(
            expected_source_current,
            -3.999_999_999_820_001_6e-17,
            2.0e-28,
        );
        assert!(expected_positive_voltage > 0.0);
        assert!(expected_negative_voltage < 0.0);
        assert!(expected_positive_resistor_current > 0.0);
        assert!(expected_negative_resistor_current < 0.0);
        assert!(expected_diode_current < 0.0);
        assert!(sink_current > 0.0);
        assert!(expected_source_current < 0.0);

        let make_circuit = |reverse_elements: bool| {
            let mut circuit = Circuit::new();
            let positive = circuit.add_node("floating_positive").unwrap();
            let negative = circuit.add_node("floating_negative").unwrap();
            let add_source = |circuit: &mut Circuit| {
                circuit
                    .add_voltage_source(
                        "FV1",
                        positive.clone(),
                        negative.clone(),
                        volts(source_voltage),
                    )
                    .unwrap();
            };
            let add_positive_resistor = |circuit: &mut Circuit| {
                circuit
                    .add_resistor("FR1", positive.clone(), NodeId::ground(), ohms(resistance))
                    .unwrap();
            };
            let add_negative_resistor = |circuit: &mut Circuit| {
                circuit
                    .add_resistor("FR2", negative.clone(), NodeId::ground(), ohms(resistance))
                    .unwrap();
            };
            let add_diode = |circuit: &mut Circuit| {
                circuit
                    .add_shockley_diode_with_series_resistance(
                        "FD1",
                        negative.clone(),
                        NodeId::ground(),
                        amps(saturation_current),
                        1.0,
                        kelvins(temperature_k),
                        ohms(series_resistance),
                    )
                    .unwrap();
            };
            let add_sink = |circuit: &mut Circuit| {
                circuit
                    .add_current_source(
                        "FI1",
                        negative.clone(),
                        NodeId::ground(),
                        amps(sink_current),
                    )
                    .unwrap();
            };
            if reverse_elements {
                add_sink(&mut circuit);
                add_diode(&mut circuit);
                add_negative_resistor(&mut circuit);
                add_source(&mut circuit);
                add_positive_resistor(&mut circuit);
            } else {
                add_source(&mut circuit);
                add_positive_resistor(&mut circuit);
                add_negative_resistor(&mut circuit);
                add_diode(&mut circuit);
                add_sink(&mut circuit);
            }
            (circuit, positive, negative)
        };

        let (forward, positive, negative) = make_circuit(false);
        let (reversed, _, _) = make_circuit(true);
        let explicit_50 = forward
            .solve_dc_with_options(DcNewtonOptions {
                max_iterations: 50,
                ..DcNewtonOptions::default()
            })
            .unwrap();
        let default_result = forward.solve_dc().unwrap();
        let reversed_result = reversed.solve_dc().unwrap();
        let reversed_explicit_50 = reversed
            .solve_dc_with_options(DcNewtonOptions {
                max_iterations: 50,
                ..DcNewtonOptions::default()
            })
            .unwrap();
        for result in [
            &explicit_50,
            &default_result,
            &reversed_result,
            &reversed_explicit_50,
        ] {
            let actual_positive_voltage = result.node_voltage(&positive).unwrap().get();
            let actual_negative_voltage = result.node_voltage(&negative).unwrap().get();
            let positive_resistor_current = result.branch_current("FR1").unwrap().get();
            let negative_resistor_current = result.branch_current("FR2").unwrap().get();
            let diode_current = result.branch_current("FD1").unwrap().get();
            let actual_sink_current = result.branch_current("FI1").unwrap().get();
            let source_current = result.branch_current("FV1").unwrap().get();
            close(actual_positive_voltage, expected_positive_voltage, 2.0e-12);
            close(actual_negative_voltage, expected_negative_voltage, 2.0e-12);
            close(
                actual_positive_voltage - actual_negative_voltage,
                source_voltage,
                2.0e-12,
            );
            close(
                positive_resistor_current,
                expected_positive_resistor_current,
                2.0e-28,
            );
            close(
                negative_resistor_current,
                expected_negative_resistor_current,
                2.0e-28,
            );
            close(diode_current, expected_diode_current, 2.0e-24);
            close(actual_sink_current, sink_current, 2.0e-28);
            close(source_current, expected_source_current, 2.0e-28);
            close(positive_resistor_current + source_current, 0.0, 2.0e-28);
            close(
                negative_resistor_current + diode_current + actual_sink_current - source_current,
                0.0,
                3.0e-24,
            );
            close(
                positive_resistor_current
                    + negative_resistor_current
                    + diode_current
                    + actual_sink_current,
                0.0,
                3.0e-24,
            );
            assert!(positive_resistor_current > 0.0);
            assert!(negative_resistor_current < 0.0);
            assert!(diode_current < 0.0);
            assert!(actual_sink_current > 0.0);
            assert!(source_current < 0.0);
            assert!(result.componentwise_backward_error() <= 1.0e-12);
            assert_eq!(result.matrix_order(), 3);
        }
        assert_eq!(default_result, explicit_50);
        assert_eq!(reversed_result, reversed_explicit_50);
    }

    #[test]
    fn solves_fixed_temperature_shockley_diode_against_independent_bisection() {
        // Synthetic moderate-forward-bias fixture, not a calibrated part:
        // Is=1 pA at 300 K, n=1, 1 kΩ and a 0.7 V ideal supply. The model
        // excludes breakdown, stored charge, series resistance and self-heating.
        let (circuit, diode_node, supply, resistance, saturation, temperature) =
            synthetic_series_diode();
        let expected_voltage =
            bisect_series_diode_voltage(supply, resistance, saturation, 1.0, temperature, supply);
        let expected_current = (supply - expected_voltage) / resistance;

        let result = circuit.solve_dc().unwrap();
        close(
            result.node_voltage(&diode_node).unwrap().get(),
            expected_voltage,
            2.0e-12,
        );
        close(
            result.branch_current("D1").unwrap().get(),
            expected_current,
            2.0e-15,
        );
        close(
            result.branch_current("R1").unwrap().get(),
            expected_current,
            2.0e-15,
        );
        close(
            result.branch_current("V1").unwrap().get(),
            -expected_current,
            2.0e-15,
        );
        assert!(result.componentwise_backward_error() <= 1.0e-12);
        assert_eq!(result.matrix_order(), 3);
    }

    #[test]
    fn shockley_series_resistance_matches_junction_bisection_and_zero_resistance_compatibility() {
        // Synthetic 48 V fixed-temperature model. This checks the overflow-aware
        // junction inversion at a terminal voltage where the ideal junction law
        // itself is far beyond f64 range. It is not a calibrated diode model.
        let saturation_current = 1.0e-12;
        let temperature_k = 300.0;
        let series_resistance = 10.0;
        let supply_voltage = 48.0;
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let junction_current = |junction_voltage: f64| {
            saturation_current * (junction_voltage / thermal_voltage).exp_m1()
        };
        let residual = |junction_voltage: f64| {
            junction_voltage + series_resistance * junction_current(junction_voltage)
                - supply_voltage
        };
        let mut lower = 0.0;
        let mut upper = 1.0;
        assert!(residual(lower) < 0.0 && residual(upper) > 0.0);
        for _ in 0..200 {
            let midpoint = lower + (upper - lower) * 0.5;
            if residual(midpoint) > 0.0 {
                upper = midpoint;
            } else {
                lower = midpoint;
            }
        }
        let expected_junction_voltage = lower + (upper - lower) * 0.5;
        let expected_current = junction_current(expected_junction_voltage);
        let expected_terminal_voltage =
            expected_junction_voltage + series_resistance * expected_current;

        let mut circuit = Circuit::new();
        let supply = circuit.add_node("supply").unwrap();
        circuit
            .add_voltage_source(
                "V1",
                supply.clone(),
                NodeId::ground(),
                volts(supply_voltage),
            )
            .unwrap();
        circuit
            .add_shockley_diode_with_series_resistance(
                "D1",
                supply.clone(),
                NodeId::ground(),
                amps(saturation_current),
                1.0,
                kelvins(temperature_k),
                ohms(series_resistance),
            )
            .unwrap();
        let result = circuit.solve_dc().unwrap();
        let actual_current = result.branch_current("D1").unwrap().get();
        close(
            result.node_voltage(&supply).unwrap().get(),
            expected_terminal_voltage,
            2.0e-12,
        );
        close(actual_current, expected_current, 2.0e-12);
        close(
            result.branch_current("V1").unwrap().get(),
            -expected_current,
            2.0e-12,
        );
        close(
            result.node_voltage(&supply).unwrap().get() - series_resistance * actual_current,
            expected_junction_voltage,
            2.0e-12,
        );
        close(
            result.branch_current("V1").unwrap().get() + actual_current,
            0.0,
            2.0e-12,
        );
        assert!(actual_current > 0.0);
        assert!(result.componentwise_backward_error() <= 1.0e-12);

        // The additive API with Rs=0 must be bit-for-bit equivalent to the
        // long-standing ideal-diode API on the same circuit topology.
        let make_zero_resistance_circuit = |explicit_series_api: bool| {
            let mut circuit = Circuit::new();
            let supply = circuit.add_node("supply").unwrap();
            let diode = circuit.add_node("diode").unwrap();
            circuit
                .add_voltage_source("V1", supply.clone(), NodeId::ground(), volts(0.7))
                .unwrap();
            circuit
                .add_resistor("R1", supply, diode.clone(), ohms(1_000.0))
                .unwrap();
            if explicit_series_api {
                circuit
                    .add_shockley_diode_with_series_resistance(
                        "D1",
                        diode,
                        NodeId::ground(),
                        amps(1.0e-12),
                        1.0,
                        kelvins(300.0),
                        ohms(0.0),
                    )
                    .unwrap();
            } else {
                circuit
                    .add_shockley_diode(
                        "D1",
                        diode,
                        NodeId::ground(),
                        amps(1.0e-12),
                        1.0,
                        kelvins(300.0),
                    )
                    .unwrap();
            }
            circuit
        };
        let original_api = make_zero_resistance_circuit(false).solve_dc().unwrap();
        let explicit_zero = make_zero_resistance_circuit(true).solve_dc().unwrap();
        assert_eq!(original_api, explicit_zero);
    }

    #[test]
    fn solves_48v_shockley_diode_against_finite_bracket_bisection_at_50_iterations() {
        // Synthetic 48 V source, 1 kΩ series resistor, and ideal fixed-300 K
        // diode with Is=1 pA and n=1. The finite 1 V bisection bracket avoids
        // evaluating the independent exponential near the 48 V source value.
        // Breakdown, charge storage, series resistance, temperature-dependent
        // parameters, and self-heating are excluded.
        let supply_voltage = 48.0;
        let resistance = 1_000.0;
        let saturation_current = 1.0e-12;
        let temperature_k = 300.0;
        let mut circuit = Circuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let junction = circuit.add_node("junction").unwrap();
        circuit
            .add_voltage_source(
                "V1",
                supply.clone(),
                NodeId::ground(),
                volts(supply_voltage),
            )
            .unwrap();
        circuit
            .add_resistor("R1", supply, junction.clone(), ohms(resistance))
            .unwrap();
        circuit
            .add_shockley_diode(
                "D1",
                junction.clone(),
                NodeId::ground(),
                amps(saturation_current),
                1.0,
                kelvins(temperature_k),
            )
            .unwrap();

        let expected_voltage = bisect_series_diode_voltage(
            supply_voltage,
            resistance,
            saturation_current,
            1.0,
            temperature_k,
            1.0,
        );
        let expected_current = (supply_voltage - expected_voltage) / resistance;
        let explicit_50 = circuit
            .solve_dc_with_options(DcNewtonOptions {
                max_iterations: 50,
                ..DcNewtonOptions::default()
            })
            .unwrap();
        let default_result = circuit.solve_dc().unwrap();
        for result in [&explicit_50, &default_result] {
            close(
                result.node_voltage(&junction).unwrap().get(),
                expected_voltage,
                2.0e-12,
            );
            close(
                result.node_voltage(&NodeId::ground()).unwrap().get(),
                0.0,
                0.0,
            );
            close(
                result.branch_current("D1").unwrap().get(),
                expected_current,
                2.0e-15,
            );
            close(
                result.branch_current("R1").unwrap().get(),
                expected_current,
                2.0e-15,
            );
            close(
                result.branch_current("V1").unwrap().get(),
                -expected_current,
                2.0e-15,
            );
            assert!(result.componentwise_backward_error() <= 1.0e-12);
            assert_eq!(result.matrix_order(), 3);
        }
    }

    #[test]
    fn solves_two_unequal_series_shockley_diodes_against_current_bisection() {
        // Synthetic fixed-300 K ideal Shockley devices, not calibrated parts.
        // The series topology checks two distinct junction drops and the
        // intermediate-node equation. Breakdown, charge storage, series
        // resistance, temperature-dependent Is, and self-heating are excluded.
        let supply_voltage = 0.7;
        let resistance = 1_000.0;
        let temperature_k = 300.0;
        let diode_parameters = [(1.0e-12, 1.0), (1.01e-12, 1.0)];
        let expected_current = bisect_two_series_diode_current(
            supply_voltage,
            resistance,
            diode_parameters,
            temperature_k,
        );
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let expected_diode_drops = diode_parameters.map(|(saturation_current, n)| {
            n * thermal_voltage * (expected_current / saturation_current).ln_1p()
        });
        let expected_junction_1 = supply_voltage - expected_current * resistance;
        let expected_junction_2 = expected_diode_drops[1];

        // Golden scalar values independently pin the inverse-law bisection
        // and catch accidental changes to the fixture parameters.
        close(expected_current, 7.509_203_408_683_398e-7, 2.0e-19);
        close(expected_diode_drops[0], 0.349_753_157_632_976_15, 2.0e-12);
        close(expected_diode_drops[1], 0.349_495_922_026_155_54, 2.0e-12);
        close(expected_junction_1, 0.699_249_079_659_131_6, 2.0e-12);

        for reverse_elements in [false, true] {
            let circuit = synthetic_series_diode_circuit(
                supply_voltage,
                resistance,
                diode_parameters,
                temperature_k,
                reverse_elements,
            );
            let default_result = circuit.solve_dc().unwrap();
            let explicit_50 = circuit
                .solve_dc_with_options(DcNewtonOptions {
                    max_iterations: 50,
                    ..DcNewtonOptions::default()
                })
                .unwrap();

            for result in [&default_result, &explicit_50] {
                close(
                    result
                        .node_voltage(&NodeId::new("supply").unwrap())
                        .unwrap()
                        .get(),
                    supply_voltage,
                    0.0,
                );
                close(
                    result
                        .node_voltage(&NodeId::new("junction_1").unwrap())
                        .unwrap()
                        .get(),
                    expected_junction_1,
                    2.0e-12,
                );
                close(
                    result
                        .node_voltage(&NodeId::new("junction_2").unwrap())
                        .unwrap()
                        .get(),
                    expected_junction_2,
                    2.0e-12,
                );
                close(
                    result.branch_current("R1").unwrap().get(),
                    expected_current,
                    2.0e-16,
                );
                close(
                    result.branch_current("D1").unwrap().get(),
                    expected_current,
                    2.0e-16,
                );
                close(
                    result.branch_current("D2").unwrap().get(),
                    expected_current,
                    2.0e-16,
                );
                close(
                    result.branch_current("V1").unwrap().get(),
                    -expected_current,
                    2.0e-16,
                );
                assert!(result.componentwise_backward_error() <= 1.0e-12);
                assert_eq!(result.matrix_order(), 4);
            }
            for id in ["R1", "D1", "D2", "V1"] {
                close(
                    default_result.branch_current(id).unwrap().get(),
                    explicit_50.branch_current(id).unwrap().get(),
                    2.0e-16,
                );
            }
            assert_eq!(default_result, explicit_50);
        }
    }

    #[test]
    fn solves_current_source_split_between_resistor_and_series_shockley_diodes() {
        // Synthetic fixed-300 K ideal Shockley devices, not calibrated parts.
        // A current source feeds a parallel resistor and two unequal diodes
        // in series. Breakdown/avalanche, charge, series resistance,
        // temperature dependence, and self-heating are excluded.
        let source_current = 1.0e-3;
        let resistance = 1_000.0;
        let temperature_k = 300.0;
        let diode_parameters = [(1.0e-12, 1.0), (1.01e-12, 1.0)];
        let expected_diode_current = bisect_current_driven_series_diode_current(
            source_current,
            resistance,
            diode_parameters,
            temperature_k,
        );
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let expected_diode_drops = diode_parameters.map(|(saturation_current, n)| {
            n * thermal_voltage * (expected_diode_current / saturation_current).ln_1p()
        });
        let expected_drive_voltage = expected_diode_drops.iter().sum::<f64>();
        let expected_junction_voltage = expected_diode_drops[1];
        let expected_resistor_current = expected_drive_voltage / resistance;

        // Golden scalar values independently pin the inverse-law current
        // split and catch accidental changes to the fixture parameters.
        close(expected_diode_current, 6.787_204_285_553_386e-5, 2.0e-19);
        close(expected_drive_voltage, 0.932_127_957_144_466_3, 2.0e-12);
        close(expected_junction_voltage, 0.465_935_360_598_592, 2.0e-12);
        close(expected_resistor_current, 9.321_279_571_444_662e-4, 2.0e-15);

        for reverse_elements in [false, true] {
            let circuit = synthetic_current_driven_series_diode_circuit(
                source_current,
                resistance,
                diode_parameters,
                temperature_k,
                reverse_elements,
            );
            let default_result = circuit.solve_dc().unwrap();
            let explicit_50 = circuit
                .solve_dc_with_options(DcNewtonOptions {
                    max_iterations: 50,
                    ..DcNewtonOptions::default()
                })
                .unwrap();
            for result in [&default_result, &explicit_50] {
                let drive_voltage = result
                    .node_voltage(&NodeId::new("drive").unwrap())
                    .unwrap()
                    .get();
                let junction_voltage = result
                    .node_voltage(&NodeId::new("junction").unwrap())
                    .unwrap()
                    .get();
                let source_branch_current = result.branch_current("I1").unwrap().get();
                let resistor_current = result.branch_current("R1").unwrap().get();
                let first_diode_current = result.branch_current("D1").unwrap().get();
                let second_diode_current = result.branch_current("D2").unwrap().get();

                close(drive_voltage, expected_drive_voltage, 2.0e-12);
                close(junction_voltage, expected_junction_voltage, 2.0e-12);
                close(
                    drive_voltage - junction_voltage,
                    expected_diode_drops[0],
                    2.0e-12,
                );
                close(source_branch_current, source_current, 1.0e-15);
                close(resistor_current, expected_resistor_current, 2.0e-15);
                close(first_diode_current, expected_diode_current, 2.0e-16);
                close(second_diode_current, expected_diode_current, 2.0e-16);
                assert!(source_branch_current > 0.0);
                assert!(resistor_current > 0.0);
                assert!(first_diode_current > 0.0 && second_diode_current > 0.0);
                close(
                    resistor_current + first_diode_current - source_branch_current,
                    0.0,
                    2.0e-15,
                );
                close(first_diode_current - second_diode_current, 0.0, 2.0e-16);
                assert!(result.componentwise_backward_error() <= 1.0e-12);
                assert_eq!(result.matrix_order(), 2);
            }
            assert_eq!(default_result, explicit_50);
        }
    }

    #[test]
    fn solves_current_source_split_between_resistor_and_parallel_series_diode_strings() {
        // Synthetic fixed-300 K ideal Shockley devices, not calibrated parts.
        // A current source feeds a shunt resistor and two unequal parallel
        // branches, each a series string of two diodes. Breakdown/avalanche,
        // charge, series resistance, temperature dependence, and
        // self-heating are excluded.
        let source_current = 10.0e-3;
        let resistance = 1_000.0;
        let temperature_k = 300.0;
        let diode_parameters = [
            [(1.0e-12, 1.0), (5.0e-13, 1.2)],
            [(2.0e-11, 1.5), (1.0e-10, 1.3)],
        ];
        let (expected_common_voltage, expected_string_currents, expected_diode_drops) =
            bisect_current_source_parallel_series_diode_strings(
                source_current,
                resistance,
                diode_parameters,
                temperature_k,
            );
        let expected_resistor_current = expected_common_voltage / resistance;
        let expected_string_midpoints = [expected_diode_drops[0][1], expected_diode_drops[1][1]];

        // Golden scalar values independently pin the nested bisection
        // reference to this synthetic parameter set.
        close(expected_common_voltage, 1.301_755_178_629_594_7, 2.0e-14);
        close(
            expected_resistor_current,
            1.301_755_178_629_594_8e-3,
            2.0e-17,
        );
        close(
            expected_string_currents[0],
            5.970_905_977_116_681e-3,
            2.0e-15,
        );
        close(
            expected_string_currents[1],
            2.727_338_844_253_731_3e-3,
            2.0e-15,
        );
        close(expected_diode_drops[0][0], 0.581_932_768_052_558_1, 2.0e-14);
        close(expected_diode_drops[0][1], 0.719_822_410_577_036_7, 2.0e-14);
        close(expected_diode_drops[1][0], 0.726_345_280_062_258, 2.0e-14);
        close(expected_diode_drops[1][1], 0.575_409_898_567_336_8, 2.0e-14);
        close(
            expected_resistor_current + expected_string_currents.iter().sum::<f64>()
                - source_current,
            0.0,
            2.0e-17,
        );

        for reverse_elements in [false, true] {
            let circuit = synthetic_current_source_parallel_series_diode_strings_circuit(
                source_current,
                resistance,
                diode_parameters,
                temperature_k,
                reverse_elements,
            );
            let default_result = circuit.solve_dc().unwrap();
            let explicit_50 = circuit
                .solve_dc_with_options(DcNewtonOptions {
                    max_iterations: 50,
                    ..DcNewtonOptions::default()
                })
                .unwrap();

            for result in [&default_result, &explicit_50] {
                let common_voltage = result
                    .node_voltage(&NodeId::new("common").unwrap())
                    .unwrap()
                    .get();
                let string_midpoints = ["string_a_mid", "string_b_mid"].map(|name| {
                    result
                        .node_voltage(&NodeId::new(name).unwrap())
                        .unwrap()
                        .get()
                });
                let source_branch_current = result.branch_current("I1").unwrap().get();
                let resistor_current = result.branch_current("R1").unwrap().get();
                let diode_currents = [
                    result.branch_current("D_A1").unwrap().get(),
                    result.branch_current("D_A2").unwrap().get(),
                    result.branch_current("D_B1").unwrap().get(),
                    result.branch_current("D_B2").unwrap().get(),
                ];

                close(common_voltage, expected_common_voltage, 2.0e-12);
                close(source_branch_current, source_current, 2.0e-15);
                close(resistor_current, expected_resistor_current, 2.0e-15);
                assert!(source_branch_current > 0.0 && resistor_current > 0.0);
                for (index, current) in diode_currents.iter().copied().enumerate() {
                    close(current, expected_string_currents[index / 2], 2.0e-15);
                    assert!(current > 0.0);
                }
                for string_index in 0..2 {
                    close(
                        string_midpoints[string_index],
                        expected_string_midpoints[string_index],
                        2.0e-12,
                    );
                    close(
                        common_voltage - string_midpoints[string_index],
                        expected_diode_drops[string_index][0],
                        2.0e-12,
                    );
                    close(
                        string_midpoints[string_index],
                        expected_diode_drops[string_index][1],
                        2.0e-12,
                    );
                    close(
                        diode_currents[string_index * 2] - diode_currents[string_index * 2 + 1],
                        0.0,
                        2.0e-15,
                    );
                }
                close(
                    source_branch_current
                        - resistor_current
                        - diode_currents[0]
                        - diode_currents[2],
                    0.0,
                    2.0e-15,
                );
                assert!(result.componentwise_backward_error() <= 1.0e-12);
                assert_eq!(result.matrix_order(), 3);
            }
            assert_eq!(default_result, explicit_50);
        }
    }

    #[test]
    fn solves_current_source_split_between_resistor_and_parallel_series_resistance_diodes() {
        // Synthetic fixed-300 K Shockley devices, not calibrated parts. A
        // source feeds a resistor and two unequal diode branches in parallel;
        // both diodes have nonzero lumped series resistance. Reverse
        // breakdown/avalanche, charge, temperature dependence, and
        // self-heating are excluded.
        let source_current = 1.0e-3;
        let load_resistance = 1_000.0;
        let temperature_k = 300.0;
        let diode_parameters = [(1.0e-12, 1.0, 18.0), (2.0e-11, 1.5, 47.0)];
        let (expected_voltage, expected_diode_currents) =
            bisect_current_source_parallel_series_resistance_diode_voltage(
                source_current,
                load_resistance,
                diode_parameters,
                temperature_k,
            );
        let expected_load_current = expected_voltage / load_resistance;

        // Golden values independently pin the nested terminal-law and
        // shared-node KCL bisections to this synthetic parameter set.
        close(expected_voltage, 0.524_047_960_800_441_8, 2.0e-15);
        close(
            expected_diode_currents[0],
            4.614_156_472_443_999_6e-4,
            2.0e-18,
        );
        close(
            expected_diode_currents[1],
            1.453_639_195_515_814e-5,
            2.0e-18,
        );
        close(expected_load_current, 5.240_479_608_004_418e-4, 2.0e-18);

        for reverse_elements in [false, true] {
            let circuit = synthetic_current_source_parallel_series_resistance_diode_circuit(
                source_current,
                load_resistance,
                diode_parameters,
                temperature_k,
                reverse_elements,
            );
            let default_result = circuit.solve_dc().unwrap();
            let explicit_50 = circuit
                .solve_dc_with_options(DcNewtonOptions {
                    max_iterations: 50,
                    ..DcNewtonOptions::default()
                })
                .unwrap();

            for result in [&default_result, &explicit_50] {
                let drive_voltage = result
                    .node_voltage(&NodeId::new("drive").unwrap())
                    .unwrap()
                    .get();
                let source_branch_current = result.branch_current("I1").unwrap().get();
                let load_current = result.branch_current("R1").unwrap().get();
                let diode_currents = [
                    result.branch_current("D1").unwrap().get(),
                    result.branch_current("D2").unwrap().get(),
                ];

                close(drive_voltage, expected_voltage, 2.0e-12);
                close(source_branch_current, source_current, 2.0e-15);
                close(load_current, expected_load_current, 2.0e-15);
                for (index, current) in diode_currents.iter().copied().enumerate() {
                    close(current, expected_diode_currents[index], 2.0e-15);
                    assert!(current > 0.0);
                }
                assert!(load_current > 0.0);
                close(
                    load_current + diode_currents.iter().sum::<f64>() - source_branch_current,
                    0.0,
                    2.0e-15,
                );
                assert!(result.componentwise_backward_error() <= 1.0e-12);
                assert_eq!(result.matrix_order(), 1);
            }
            assert_eq!(default_result, explicit_50);
        }
    }

    #[test]
    fn solves_mismatched_series_shockley_strings_against_current_bisection() {
        // Synthetic fixed-300 K ideal Shockley devices. The more mismatched
        // low-Is pair exercises zero-bias intermediate-row globalization; it
        // excludes breakdown, charge, series resistance, temperature
        // dependence, and self-heating.
        let temperature_k = 300.0;
        let diode_parameters = [(1.0e-12, 1.0), (2.0e-12, 1.1)];
        let cases = [
            (1.5, 1.0e3, 4.393_164_343_134_727e-4),
            (0.7, 1.0e5, 3.182_854_034_631_714_6e-7),
            (48.0, 1.0e6, 4.706_058_678_396_212e-5),
            (48.0, 1.0e7, 4.718_544_841_986_736e-6),
        ];
        for (case_index, (supply_voltage, resistance, golden_current)) in
            cases.into_iter().enumerate()
        {
            let expected_current = bisect_two_series_diode_current(
                supply_voltage,
                resistance,
                diode_parameters,
                temperature_k,
            );
            close(expected_current, golden_current, 2.0e-19);
            let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
            let expected_drops = diode_parameters.map(|(saturation_current, n)| {
                n * thermal_voltage * (expected_current / saturation_current).ln_1p()
            });
            let expected_junction_1 = supply_voltage - expected_current * resistance;
            let expected_junction_2 = expected_drops[1];

            for reverse_elements in [false, true] {
                let circuit = synthetic_series_diode_circuit(
                    supply_voltage,
                    resistance,
                    diode_parameters,
                    temperature_k,
                    reverse_elements,
                );
                let default_result = circuit.solve_dc().unwrap();
                let explicit_50 = circuit
                    .solve_dc_with_options(DcNewtonOptions {
                        max_iterations: 50,
                        ..DcNewtonOptions::default()
                    })
                    .unwrap();
                for result in [&default_result, &explicit_50] {
                    close(
                        result
                            .node_voltage(&NodeId::new("junction_1").unwrap())
                            .unwrap()
                            .get(),
                        expected_junction_1,
                        2.0e-12,
                    );
                    close(
                        result
                            .node_voltage(&NodeId::new("junction_2").unwrap())
                            .unwrap()
                            .get(),
                        expected_junction_2,
                        2.0e-12,
                    );
                    for id in ["R1", "D1", "D2"] {
                        close(
                            result.branch_current(id).unwrap().get(),
                            expected_current,
                            2.0e-16,
                        );
                    }
                    close(
                        result.branch_current("V1").unwrap().get(),
                        -expected_current,
                        2.0e-16,
                    );
                    assert!(result.componentwise_backward_error() <= 1.0e-12);
                    assert_eq!(result.matrix_order(), 4);
                }
                assert_eq!(default_result, explicit_50);

                if case_index == 0 {
                    let one_update = circuit.solve_dc_with_options(DcNewtonOptions {
                        max_iterations: 1,
                        ..DcNewtonOptions::default()
                    });
                    assert!(matches!(
                        one_update,
                        Err(CircuitError::DcNewtonDidNotConverge { iterations: 1, .. })
                    ));
                }
            }
        }
    }

    #[test]
    fn solves_reverse_shockley_diode_with_current_source_against_bisection() {
        // Synthetic fixed-temperature ideal Shockley device at 300 K: a
        // 1 mA current sink drives a 1 kΩ resistor and reverse-biased diode
        // in parallel. The diode's negative current is ideal-model reverse
        // leakage only; reverse breakdown/avalanche are not modeled. Charge,
        // series resistance, temperature dependence, and self-heating are
        // also excluded.
        let source_current = 1.0e-3;
        let resistance = 1_000.0;
        let saturation_current = 1.0e-12;
        let emission_coefficient = 1.0;
        let temperature_k = 300.0;
        let expected_voltage = bisect_reverse_diode_current_source_voltage(
            source_current,
            resistance,
            saturation_current,
            emission_coefficient,
            temperature_k,
            [-2.0, 0.0],
        );
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let expected_diode_current = saturation_current
            * (expected_voltage / (emission_coefficient * thermal_voltage)).exp_m1();
        let expected_resistor_current = expected_voltage / resistance;

        // The independent bracketed solution is close to the ohmic value
        // -(I_source-Is)*R because expm1(V/VT) rounds to -1 at this reverse
        // voltage. The tolerance allows the final f64 bisection midpoint.
        close(expected_voltage, -0.999_999_999, 2.0e-15);
        close(expected_diode_current, -1.0e-12, 1.0e-24);
        close(expected_resistor_current, -0.000_999_999_999, 2.0e-18);

        for reverse_elements in [false, true] {
            let circuit = synthetic_reverse_diode_current_source_circuit(reverse_elements);
            let default_result = circuit.solve_dc().unwrap();
            let explicit_50 = circuit
                .solve_dc_with_options(DcNewtonOptions {
                    max_iterations: 50,
                    ..DcNewtonOptions::default()
                })
                .unwrap();
            for result in [&default_result, &explicit_50] {
                let voltage = result
                    .node_voltage(&NodeId::new("junction").unwrap())
                    .unwrap()
                    .get();
                let diode_current = result.branch_current("D1").unwrap().get();
                let resistor_current = result.branch_current("R1").unwrap().get();
                let reported_source_current = result.branch_current("I1").unwrap().get();

                close(voltage, expected_voltage, 2.0e-12);
                close(diode_current, expected_diode_current, 2.0e-20);
                close(resistor_current, expected_resistor_current, 2.0e-12);
                close(reported_source_current, source_current, 1.0e-15);
                assert!(voltage < 0.0);
                assert!(diode_current < 0.0);
                assert!(resistor_current < 0.0);
                assert!(reported_source_current > 0.0);

                // Recheck the one original nonlinear KCL row using the
                // reported branch values, in amperes, as well as the solver's
                // componentwise backward error against its original system.
                close(
                    diode_current + resistor_current + reported_source_current,
                    0.0,
                    1.0e-15,
                );
                assert!(result.componentwise_backward_error() <= 1.0e-12);
                assert_eq!(result.matrix_order(), 1);
            }
            assert_eq!(default_result, explicit_50);
        }
    }

    #[test]
    fn solves_stiff_shockley_diode_with_current_source_against_inverse_law() {
        // Synthetic ideal Shockley diodes at a fixed 300 K. Sweeping Is from
        // 1e-3 A to 1e-18 A changes the root-to-initial tangent-conductance
        // ratio from 2 to about 1e15. This is an algorithm/reference sweep,
        // not a calibrated material or device envelope, and excludes reverse
        // breakdown, junction charge, series resistance, temperature
        // dependence, and self-heating.
        let source_current: f64 = 1.0e-3;
        let emission_coefficient: f64 = 1.0;
        let temperature_k: f64 = 300.0;
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;

        // Pinned values are evaluated from the stable inverse law
        // V = n*VT*ln1p(I/Is), independently of MNA/Newton.
        let cases = [
            (1.0e-3, 0.017_919_240_763_804_1, 2.0),
            (1.0e-6, 0.178_605_127_079_392_55, 1_001.0),
            (1.0e-12, 0.535_737_864_016_837_4, 1_000_000_001.0),
            (1.0e-18, 0.892_896_439_984_975_7, 1_000_000_000_000_001.0),
        ];

        for (saturation_current, golden_voltage, golden_tangent_ratio) in cases {
            let expected_voltage = emission_coefficient
                * thermal_voltage
                * (source_current / saturation_current).ln_1p();
            let expected_diode_current = saturation_current
                * (expected_voltage / (emission_coefficient * thermal_voltage)).exp_m1();
            let initial_tangent = saturation_current / (emission_coefficient * thermal_voltage);
            // exp(V/VT)=1+I/Is at the reference root. Using this identity
            // keeps the independent root tangent finite and well-scaled.
            let expected_tangent_ratio = 1.0 + source_current / saturation_current;
            let root_tangent = initial_tangent * expected_tangent_ratio;
            close(expected_voltage, golden_voltage, 2.0e-15);
            close(expected_diode_current, source_current, 2.0e-15);
            close(
                expected_tangent_ratio,
                golden_tangent_ratio,
                golden_tangent_ratio * 2.0e-14,
            );
            close(
                root_tangent / initial_tangent,
                golden_tangent_ratio,
                golden_tangent_ratio * 2.0e-14,
            );

            for reverse_elements in [false, true] {
                let circuit = synthetic_stiff_diode_current_source_circuit(
                    reverse_elements,
                    saturation_current,
                );
                let default_result = circuit.solve_dc().unwrap();
                let explicit_50 = circuit
                    .solve_dc_with_options(DcNewtonOptions {
                        max_iterations: 50,
                        ..DcNewtonOptions::default()
                    })
                    .unwrap();
                for result in [&default_result, &explicit_50] {
                    let voltage = result
                        .node_voltage(&NodeId::new("junction").unwrap())
                        .unwrap()
                        .get();
                    let diode_current = result.branch_current("D1").unwrap().get();
                    let reported_source_current = result.branch_current("I1").unwrap().get();

                    close(voltage, expected_voltage, 2.0e-12);
                    close(diode_current, expected_diode_current, 2.0e-15);
                    close(reported_source_current, source_current, 2.0e-15);
                    assert!(voltage > 0.0);
                    assert!(diode_current > 0.0);
                    assert!(reported_source_current > 0.0);

                    // The source is ground-to-node and the diode is node-to-
                    // ground, so their positive reference currents cancel at
                    // this one-node KCL equation.
                    close(diode_current - reported_source_current, 0.0, 2.0e-15);
                    assert!(result.componentwise_backward_error() <= 1.0e-12);
                    assert_eq!(result.matrix_order(), 1);
                }
                assert_eq!(default_result, explicit_50);
            }
        }
    }

    #[test]
    fn solves_reverse_saturation_current_source_shockley_against_inverse_law() {
        // Synthetic fixed-300 K ideal Shockley behavior near the reverse
        // saturation-current asymptote. A current sink and diode both point
        // node-to-ground; for 0 < f < 1 the finite KCL root is
        // V = VT*ln1p(-f). Reverse breakdown and other non-ideal effects are
        // not included.
        let saturation_current = 1.0e-12;
        let temperature_k = 300.0;
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let cases: [(f64, f64); 3] = [
            (0.9, -0.059_526_429_332_331_7),
            (0.99, -0.119_052_858_664_663),
            (0.999, -0.178_579_287_996_995),
        ];

        for (fraction, golden_voltage) in cases {
            let expected_voltage = thermal_voltage * (-fraction).ln_1p();
            let expected_source_current = fraction * saturation_current;
            let expected_diode_current =
                saturation_current * (expected_voltage / thermal_voltage).exp_m1();
            let expected_tangent_ratio = (expected_voltage / thermal_voltage).exp();

            // These pinned roots and tangent ratios independently identify
            // the inverse Shockley reference and its approach to the finite-
            // root limit. At f=1 the ideal law has no finite root.
            close(expected_voltage, golden_voltage, 2.0e-15);
            close(expected_diode_current, -expected_source_current, 3.0e-24);
            close(expected_tangent_ratio, 1.0 - fraction, 2.0e-15);

            for reverse_elements in [false, true] {
                let mut circuit = Circuit::new();
                let node = circuit.add_node("junction").unwrap();
                let add_diode = |circuit: &mut Circuit| {
                    circuit
                        .add_shockley_diode(
                            "D1",
                            node.clone(),
                            NodeId::ground(),
                            amps(saturation_current),
                            1.0,
                            kelvins(temperature_k),
                        )
                        .unwrap();
                };
                let add_sink = |circuit: &mut Circuit| {
                    circuit
                        .add_current_source(
                            "I1",
                            node.clone(),
                            NodeId::ground(),
                            amps(expected_source_current),
                        )
                        .unwrap();
                };
                if reverse_elements {
                    add_sink(&mut circuit);
                    add_diode(&mut circuit);
                } else {
                    add_diode(&mut circuit);
                    add_sink(&mut circuit);
                }

                let default_result = circuit.solve_dc().unwrap();
                let explicit_50 = circuit
                    .solve_dc_with_options(DcNewtonOptions {
                        max_iterations: 50,
                        ..DcNewtonOptions::default()
                    })
                    .unwrap();
                for result in [&default_result, &explicit_50] {
                    let voltage = result.node_voltage(&node).unwrap().get();
                    let diode_current = result.branch_current("D1").unwrap().get();
                    let sink_current = result.branch_current("I1").unwrap().get();

                    close(voltage, expected_voltage, 2.0e-12);
                    // 3e-24 A is 3e-12 relative to the 1e-12 A Is scale:
                    // tight enough to resolve these pA branches while
                    // allowing binary64 exponential/current-rounding noise.
                    close(diode_current, expected_diode_current, 3.0e-24);
                    close(sink_current, expected_source_current, 3.0e-24);
                    assert!(voltage < 0.0);
                    assert!(diode_current < 0.0);
                    assert!(sink_current > 0.0);

                    // Both reported references are node-to-ground, so their
                    // signed currents sum to the original one-node KCL row.
                    close(diode_current + sink_current, 0.0, 3.0e-24);
                    assert!(result.componentwise_backward_error() <= 1.0e-12);
                    assert_eq!(result.matrix_order(), 1);
                }
                assert_eq!(default_result, explicit_50);
            }
        }
    }

    #[test]
    fn reverse_saturation_current_endpoint_does_not_have_a_finite_root() {
        // At an exact Is sink, KCL reduces to Is*exp(V/VT)=0, which has no
        // finite real root. The current binary64 solve must report clear
        // nonconvergence rather than treating expm1(V/VT) == -1 as a root.
        let saturation_current = 1.0e-12;
        let temperature_k = 300.0;
        let mut circuit = Circuit::new();
        let node = circuit.add_node("junction").unwrap();
        circuit
            .add_shockley_diode(
                "D1",
                node.clone(),
                NodeId::ground(),
                amps(saturation_current),
                1.0,
                kelvins(temperature_k),
            )
            .unwrap();
        circuit
            .add_current_source(
                "I1",
                node.clone(),
                NodeId::ground(),
                amps(saturation_current),
            )
            .unwrap();

        let result = circuit.solve_dc();
        let error = result.expect_err("the exact reverse endpoint has no finite root");
        let failure_text = error.to_string();
        let CircuitError::DcNewtonDidNotConverge {
            iterations,
            backward_error,
            diagnostics,
        } = error
        else {
            panic!("expected iteration-limit diagnostic, got {error:?}");
        };
        assert_eq!(iterations, 50);
        assert!(backward_error.is_finite() && backward_error >= 0.0);
        assert!(diagnostics.last_accepted_max_voltage_update.is_some());
        assert!(diagnostics.last_accepted_max_current_update.is_some());
        assert_eq!(diagnostics.line_search, None);
        // The mathematical no-finite-root conclusion comes from the ideal
        // Shockley equation above, not from the generic Newton error payload.
        assert!(failure_text.contains("did not converge"));
        assert!(!failure_text.contains("no finite root"));
        assert!(!failure_text.contains("singular"));
    }

    #[test]
    fn solves_series_resistance_reverse_root_near_saturation_asymptote() {
        let saturation_current: f64 = 1.0e-12;
        let sink_current = saturation_current * (1.0 - 1.0e-12);
        let current_gap = saturation_current - sink_current;
        let temperature_k = 300.0;
        let thermal_voltage = BOLTZMANN_OVER_ELEMENTARY_CHARGE_V_PER_K * temperature_k;
        let series_resistance = 1.0e9;
        // Derive the reference from the values actually stored in the model.
        // In particular, do not recover this tiny gap as 1 - Isink / Is.
        let expected_junction_voltage = thermal_voltage * (current_gap / saturation_current).ln();
        let expected_terminal_voltage =
            expected_junction_voltage - series_resistance * sink_current;
        let current_tolerance = 1.0e-3 * current_gap;

        for reverse_elements in [false, true] {
            let mut circuit = Circuit::new();
            let node = circuit.add_node("junction").unwrap();
            let add_diode = |circuit: &mut Circuit| {
                circuit
                    .add_shockley_diode_with_series_resistance(
                        "D1",
                        node.clone(),
                        NodeId::ground(),
                        amps(saturation_current),
                        1.0,
                        kelvins(temperature_k),
                        ohms(series_resistance),
                    )
                    .unwrap();
            };
            let add_sink = |circuit: &mut Circuit| {
                circuit
                    .add_current_source("I1", node.clone(), NodeId::ground(), amps(sink_current))
                    .unwrap();
            };
            if reverse_elements {
                add_sink(&mut circuit);
                add_diode(&mut circuit);
            } else {
                add_diode(&mut circuit);
                add_sink(&mut circuit);
            }

            let default_result = circuit.solve_dc().unwrap();
            let explicit_50 = circuit
                .solve_dc_with_options(DcNewtonOptions {
                    max_iterations: 50,
                    ..DcNewtonOptions::default()
                })
                .unwrap();
            for result in [&default_result, &explicit_50] {
                let voltage = result.node_voltage(&node).unwrap().get();
                let diode_current = result.branch_current("D1").unwrap().get();
                let reported_sink_current = result.branch_current("I1").unwrap().get();
                close(voltage, expected_terminal_voltage, 2.0e-12);
                close(diode_current, -sink_current, current_tolerance);
                close(reported_sink_current, sink_current, current_tolerance);
                close(
                    diode_current + reported_sink_current,
                    0.0,
                    current_tolerance,
                );
                assert!(voltage < 0.0);
                assert!(diode_current < 0.0);
                assert!(reported_sink_current > 0.0);
                assert!(result.componentwise_backward_error() <= 1.0e-12);
                assert_eq!(result.matrix_order(), 1);
            }
            assert_eq!(default_result, explicit_50);
        }
    }

    #[test]
    fn shockley_series_resistance_preserves_zero_and_tiny_reverse_bias_roots() {
        let saturation_current: f64 = 1.0e-12;
        let temperature_k = 300.0;
        let series_resistance = 1.0e9;
        let thermal_voltage = BOLTZMANN_OVER_ELEMENTARY_CHARGE_V_PER_K * temperature_k;

        // With no source and a grounded diode terminal, zero is the exact
        // equilibrium for every positive series resistance.
        let make_zero_bias_circuit = || {
            let mut circuit = Circuit::new();
            let node = circuit.add_node("junction").unwrap();
            circuit
                .add_shockley_diode_with_series_resistance(
                    "D1",
                    node.clone(),
                    NodeId::ground(),
                    amps(saturation_current),
                    1.0,
                    kelvins(temperature_k),
                    ohms(series_resistance),
                )
                .unwrap();
            (circuit, node)
        };
        let (zero_circuit, zero_node) = make_zero_bias_circuit();
        let zero_default = zero_circuit.solve_dc().unwrap();
        let zero_explicit_50 = zero_circuit
            .solve_dc_with_options(DcNewtonOptions {
                max_iterations: 50,
                ..DcNewtonOptions::default()
            })
            .unwrap();
        for result in [&zero_default, &zero_explicit_50] {
            assert_eq!(result.node_voltage(&zero_node).unwrap().get(), 0.0);
            assert_eq!(result.branch_current("D1").unwrap().get(), 0.0);
            assert!(result.componentwise_backward_error() <= 1.0e-12);
            assert_eq!(result.matrix_order(), 1);
        }
        assert_eq!(zero_default, zero_explicit_50);

        // This fraction is too small for `1 - fraction` to retain the
        // difference. ln1p keeps the independent inverse-law reference
        // meaningful while the nonzero Rs contributes a separate terminal
        // voltage drop.
        let sink_current = saturation_current * 1.0e-17;
        let sink_fraction = sink_current / saturation_current;
        let expected_terminal_voltage =
            thermal_voltage * (-sink_fraction).ln_1p() - series_resistance * sink_current;
        let current_tolerance = 1.0e-3 * sink_current;
        let voltage_tolerance = 1.0e-33;

        for reverse_elements in [false, true] {
            let mut circuit = Circuit::new();
            let node = circuit.add_node("junction").unwrap();
            let add_diode = |circuit: &mut Circuit| {
                circuit
                    .add_shockley_diode_with_series_resistance(
                        "D1",
                        node.clone(),
                        NodeId::ground(),
                        amps(saturation_current),
                        1.0,
                        kelvins(temperature_k),
                        ohms(series_resistance),
                    )
                    .unwrap();
            };
            let add_sink = |circuit: &mut Circuit| {
                circuit
                    .add_current_source("I1", node.clone(), NodeId::ground(), amps(sink_current))
                    .unwrap();
            };
            if reverse_elements {
                add_sink(&mut circuit);
                add_diode(&mut circuit);
            } else {
                add_diode(&mut circuit);
                add_sink(&mut circuit);
            }

            let default_result = circuit.solve_dc().unwrap();
            let explicit_50 = circuit
                .solve_dc_with_options(DcNewtonOptions {
                    max_iterations: 50,
                    ..DcNewtonOptions::default()
                })
                .unwrap();
            for result in [&default_result, &explicit_50] {
                let voltage = result.node_voltage(&node).unwrap().get();
                let diode_current = result.branch_current("D1").unwrap().get();
                let reported_sink_current = result.branch_current("I1").unwrap().get();

                close(voltage, expected_terminal_voltage, voltage_tolerance);
                close(diode_current, -sink_current, current_tolerance);
                close(reported_sink_current, sink_current, current_tolerance);
                close(
                    diode_current + reported_sink_current,
                    0.0,
                    current_tolerance,
                );
                assert!(voltage < 0.0);
                assert!(diode_current < 0.0);
                assert!(reported_sink_current > 0.0);
                assert!(result.componentwise_backward_error() <= 1.0e-12);
                assert_eq!(result.matrix_order(), 1);
            }
            assert_eq!(default_result, explicit_50);
        }
    }

    #[test]
    fn shockley_series_resistance_exact_reverse_endpoint_has_no_finite_root() {
        // For exact Isink=Is, KCL requires exp(Vj/VT)=0. The junction
        // voltage has no finite solution, regardless of finite positive Rs.
        let saturation_current = 1.0e-12;
        let temperature_k = 300.0;
        let series_resistance = 1.0e9;

        for reverse_elements in [false, true] {
            let mut circuit = Circuit::new();
            let node = circuit.add_node("junction").unwrap();
            let add_diode = |circuit: &mut Circuit| {
                circuit
                    .add_shockley_diode_with_series_resistance(
                        "D1",
                        node.clone(),
                        NodeId::ground(),
                        amps(saturation_current),
                        1.0,
                        kelvins(temperature_k),
                        ohms(series_resistance),
                    )
                    .unwrap();
            };
            let add_sink = |circuit: &mut Circuit| {
                circuit
                    .add_current_source(
                        "I1",
                        node.clone(),
                        NodeId::ground(),
                        amps(saturation_current),
                    )
                    .unwrap();
            };
            if reverse_elements {
                add_sink(&mut circuit);
                add_diode(&mut circuit);
            } else {
                add_diode(&mut circuit);
                add_sink(&mut circuit);
            }

            let default_result = circuit.solve_dc();
            let explicit_50 = circuit.solve_dc_with_options(DcNewtonOptions {
                max_iterations: 50,
                ..DcNewtonOptions::default()
            });
            for result in [&default_result, &explicit_50] {
                assert!(
                    matches!(
                        result,
                        Err(CircuitError::DcNewtonDidNotConverge { .. }
                            | CircuitError::DcNewtonLineSearchFailed { .. })
                    ),
                    "exact Rs>0 reverse endpoint has no finite root; solver returned {result:?}"
                );
            }
            assert_eq!(default_result, explicit_50);
        }
    }

    #[test]
    fn solves_finite_roots_near_reverse_saturation_limit() {
        // The current sink values are chosen below Is, then the reference gap
        // is recomputed from the exact stored f64 values. Near Is, forming
        // `1.0 - Isink / Is` loses relative precision; `(Is - Isink) / Is`
        // retains the representable current difference.
        let saturation_current: f64 = 1.0e-12;
        let temperature_k = 300.0;
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let mut cases = vec![
            saturation_current * (1.0 - 1.0e-6),
            saturation_current * (1.0 - 1.0e-9),
            saturation_current * (1.0 - 1.0e-12),
            saturation_current * (1.0 - 1.0e-14),
        ];
        cases.push(f64::from_bits(saturation_current.to_bits() - 1));

        for sink_current in cases {
            assert!(sink_current > 0.0 && sink_current < saturation_current);
            let current_gap = saturation_current - sink_current;
            let relative_gap = current_gap / saturation_current;
            let expected_voltage = thermal_voltage * relative_gap.ln();
            assert!(expected_voltage.is_finite() && expected_voltage < 0.0);
            // A quarter of the input current gap keeps branch/KCL checks
            // informative even when Isink is the adjacent f64 below Is.
            let kcl_tolerance = 0.25 * current_gap;

            for reverse_elements in [false, true] {
                let mut circuit = Circuit::new();
                let node = circuit.add_node("junction").unwrap();
                let add_diode = |circuit: &mut Circuit| {
                    circuit
                        .add_shockley_diode(
                            "D1",
                            node.clone(),
                            NodeId::ground(),
                            amps(saturation_current),
                            1.0,
                            kelvins(temperature_k),
                        )
                        .unwrap();
                };
                let add_sink = |circuit: &mut Circuit| {
                    circuit
                        .add_current_source(
                            "I1",
                            node.clone(),
                            NodeId::ground(),
                            amps(sink_current),
                        )
                        .unwrap();
                };
                if reverse_elements {
                    add_sink(&mut circuit);
                    add_diode(&mut circuit);
                } else {
                    add_diode(&mut circuit);
                    add_sink(&mut circuit);
                }

                let default_result = circuit.solve_dc().unwrap();
                let explicit_50 = circuit
                    .solve_dc_with_options(DcNewtonOptions {
                        max_iterations: 50,
                        ..DcNewtonOptions::default()
                    })
                    .unwrap();
                for result in [&default_result, &explicit_50] {
                    let voltage = result.node_voltage(&node).unwrap().get();
                    let diode_current = result.branch_current("D1").unwrap().get();
                    let reported_sink_current = result.branch_current("I1").unwrap().get();
                    close(voltage, expected_voltage, 2.0e-12);
                    close(reported_sink_current, sink_current, kcl_tolerance);
                    close(diode_current, -sink_current, kcl_tolerance);
                    close(diode_current + reported_sink_current, 0.0, kcl_tolerance);
                    assert!(voltage < 0.0);
                    assert!(diode_current < 0.0);
                    assert!(reported_sink_current > 0.0);
                    assert!(result.componentwise_backward_error() <= 1.0e-12);
                    assert_eq!(result.matrix_order(), 1);
                }
                assert_eq!(default_result, explicit_50);
            }
        }
    }

    #[test]
    fn reverse_shockley_residual_and_tangent_preserve_sub_ulp_kcl_residual() {
        let saturation_current: f64 = 1.0e-12;
        let temperature_k = 300.0;
        let thermal_voltage = BOLTZMANN_OVER_ELEMENTARY_CHARGE_V_PER_K * temperature_k;
        let sink_current = saturation_current * (1.0 - 1.0e-12);
        let current_gap = saturation_current - sink_current;
        let expected_root = thermal_voltage * (current_gap / saturation_current).ln();
        let probe_voltage = expected_root + 1.0e-6;
        let exponent = probe_voltage / thermal_voltage;
        let exponential_current = saturation_current * exponent.exp();
        let expected_residual = exponential_current - current_gap;
        assert!(expected_residual > 0.0);
        let current_ulp = saturation_current - f64::from_bits(saturation_current.to_bits() - 1);
        let naive_residual = saturation_current * exponent.exp_m1() + sink_current;

        let mut circuit = Circuit::new();
        let node = circuit.add_node("junction").unwrap();
        circuit
            .add_shockley_diode(
                "D1",
                node.clone(),
                NodeId::ground(),
                amps(saturation_current),
                1.0,
                kelvins(temperature_k),
            )
            .unwrap();
        circuit
            .add_current_source("I1", node.clone(), NodeId::ground(), amps(sink_current))
            .unwrap();
        let node_indices = BTreeMap::from([(node, 0)]);
        let voltage_source_rows = BTreeMap::new();
        let state = [probe_voltage];

        // A plain `Is*expm1(x) + Isink` cannot resolve this sub-half-ulp KCL
        // residual, while the rearranged equation `Is*exp(x) - (Is-Isink)`
        // retains its sign and scale. The naive result may round either way
        // across libm implementations, but must stay within one Is ulp.
        assert!(expected_residual.abs() < 0.5 * current_ulp);
        assert!(naive_residual.abs() <= current_ulp);
        let rows = circuit
            .nonlinear_residual_rows(&node_indices, &voltage_source_rows, &state)
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].signed_residual.abs() > 0.0);
        close(
            rows[0].signed_residual.abs(),
            expected_residual.abs(),
            8.0 * f64::EPSILON * exponential_current,
        );

        let (entries, rhs) = circuit
            .assemble_nonlinear_tangent(&node_indices, &voltage_source_rows, &state)
            .unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!((entries[0].0, entries[0].1), (0, 0));
        let conductance = entries[0].2;
        let expected_tangent_target = probe_voltage - expected_residual / conductance;
        let actual_tangent_target = rhs[0] / conductance;
        close(actual_tangent_target, expected_tangent_target, 2.0e-12);
        assert!((actual_tangent_target - expected_root).abs() < 1.0e-9);
    }

    #[test]
    fn reverse_shockley_zero_bias_keeps_exact_zero_state() {
        let saturation_current: f64 = 1.0e-12;
        let mut circuit = Circuit::new();
        let node = circuit.add_node("junction").unwrap();
        circuit
            .add_shockley_diode(
                "D1",
                node.clone(),
                NodeId::ground(),
                amps(saturation_current),
                1.0,
                kelvins(300.0),
            )
            .unwrap();

        let zero_evaluation = shockley_terminal_evaluation(&circuit.elements[0], 0.0).unwrap();
        let terms = shockley_reverse_terms(&circuit.elements[0], 0.0, zero_evaluation)
            .unwrap()
            .unwrap();
        assert_eq!(terms.exponential_current, saturation_current);
        assert_eq!(terms.tangent_correction, saturation_current);

        // With no source or load, zero bias is an exact equilibrium. The
        // decomposition must not create a logarithm/exponential round-trip
        // offset in either the original KCL row or tangent RHS.
        let solution = circuit.solve_dc().unwrap();
        assert_eq!(solution.node_voltage(&node).unwrap().get(), 0.0);
        assert_eq!(solution.branch_current("D1").unwrap().get(), 0.0);
        assert_eq!(solution.componentwise_backward_error(), 0.0);
    }

    #[test]
    fn reverse_shockley_tiny_negative_bias_uses_cancellation_safe_expm1() {
        let saturation_current: f64 = 1.0e-12;
        let temperature_k = 300.0;
        let thermal_voltage = BOLTZMANN_OVER_ELEMENTARY_CHARGE_V_PER_K * temperature_k;
        let probe_exponent = -1.0e-17;
        let probe_voltage = probe_exponent * thermal_voltage;

        let mut circuit = Circuit::new();
        let node = circuit.add_node("junction").unwrap();
        circuit
            .add_shockley_diode(
                "D1",
                node.clone(),
                NodeId::ground(),
                amps(saturation_current),
                1.0,
                kelvins(temperature_k),
            )
            .unwrap();
        let actual_exponent = probe_voltage / thermal_voltage;
        assert!(actual_exponent < 0.0 && actual_exponent > -1.0);
        let evaluation = shockley_terminal_evaluation(&circuit.elements[0], probe_voltage).unwrap();
        assert!(
            shockley_reverse_terms(&circuit.elements[0], probe_voltage, evaluation)
                .unwrap()
                .is_none()
        );

        // Near zero, log(Is)+x can round back to log(Is), producing a
        // positive correction larger than the true negative Shockley current.
        // Keep the direct expm1 evaluation for this cancellation-sensitive
        // region.
        let expected_current = saturation_current * actual_exponent.exp_m1();
        let node_indices = BTreeMap::from([(node, 0)]);
        let voltage_source_rows = BTreeMap::new();
        let rows = circuit
            .nonlinear_residual_rows(&node_indices, &voltage_source_rows, &[probe_voltage])
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert!(expected_current < 0.0);
        assert!(rows[0].signed_residual.abs() > 0.0);
        assert!(rows[0].signed_residual.abs() < 1.0e-28);
        close(
            rows[0].signed_residual.abs(),
            expected_current.abs(),
            1.0e-42,
        );
    }

    #[test]
    fn reverse_shockley_resolves_tiny_negative_current_sink_near_zero_bias() {
        let saturation_current: f64 = 1.0e-12;
        let temperature_k = 300.0;
        let thermal_voltage = BOLTZMANN_OVER_ELEMENTARY_CHARGE_V_PER_K * temperature_k;
        let sink_current = saturation_current * 1.0e-17;
        let sink_fraction = sink_current / saturation_current;
        let expected_voltage = thermal_voltage * (-sink_fraction).ln_1p();
        let kcl_tolerance = 0.25 * sink_current;

        for reverse_elements in [false, true] {
            let mut circuit = Circuit::new();
            let node = circuit.add_node("junction").unwrap();
            let add_diode = |circuit: &mut Circuit| {
                circuit
                    .add_shockley_diode(
                        "D1",
                        node.clone(),
                        NodeId::ground(),
                        amps(saturation_current),
                        1.0,
                        kelvins(temperature_k),
                    )
                    .unwrap();
            };
            let add_sink = |circuit: &mut Circuit| {
                circuit
                    .add_current_source("I1", node.clone(), NodeId::ground(), amps(sink_current))
                    .unwrap();
            };
            if reverse_elements {
                add_sink(&mut circuit);
                add_diode(&mut circuit);
            } else {
                add_diode(&mut circuit);
                add_sink(&mut circuit);
            }

            let default_result = circuit.solve_dc().unwrap();
            let explicit_50 = circuit
                .solve_dc_with_options(DcNewtonOptions {
                    max_iterations: 50,
                    ..DcNewtonOptions::default()
                })
                .unwrap();
            for result in [&default_result, &explicit_50] {
                let voltage = result.node_voltage(&node).unwrap().get();
                let diode_current = result.branch_current("D1").unwrap().get();
                let reported_sink_current = result.branch_current("I1").unwrap().get();
                close(voltage, expected_voltage, 1.0e-33);
                close(diode_current, -sink_current, kcl_tolerance);
                close(reported_sink_current, sink_current, kcl_tolerance);
                close(diode_current + reported_sink_current, 0.0, kcl_tolerance);
                assert!(voltage < 0.0);
                assert!(diode_current < 0.0);
                assert!(reported_sink_current > 0.0);
                assert!(result.componentwise_backward_error() <= 1.0e-12);
            }
            assert_eq!(default_result, explicit_50);
        }
    }

    #[test]
    fn solves_antiparallel_shockley_diodes_and_reverse_leakage_against_bisection() {
        // Synthetic 5 V, 1 kΩ source with ideal fixed-300 K Shockley diodes
        // in opposite orientations. D1 is forward biased; D2 is reverse
        // biased. Its negative branch current is the model's no-breakdown
        // leakage, not a Zener/clamp or calibrated device prediction.
        // Junction charge, series resistance, temperature dependence, and
        // self-heating are excluded.
        let supply_voltage = 5.0;
        let resistance = 1_000.0;
        let temperature_k = 300.0;
        let forward_diode = (1.0e-12, 1.0);
        let reverse_diode = (2.0e-11, 1.5);
        let expected_voltage = bisect_antiparallel_diode_voltage(
            supply_voltage,
            resistance,
            forward_diode,
            reverse_diode,
            temperature_k,
            1.0,
        );
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let expected_forward_current =
            forward_diode.0 * (expected_voltage / (forward_diode.1 * thermal_voltage)).exp_m1();
        let expected_reverse_current =
            reverse_diode.0 * (-expected_voltage / (reverse_diode.1 * thermal_voltage)).exp_m1();
        let expected_resistor_current = (supply_voltage - expected_voltage) / resistance;

        close(expected_voltage, 0.574_191_497_849_298_1, 2.0e-15);
        close(expected_forward_current, 4.425_808_482_150_736e-3, 2.0e-15);
        close(
            expected_reverse_current,
            -1.999_999_258_060_913_3e-11,
            2.0e-25,
        );
        close(expected_resistor_current, 4.425_808_502_150_701e-3, 2.0e-15);
        close(
            expected_resistor_current - (expected_forward_current - expected_reverse_current),
            0.0,
            5.0e-17,
        );

        for reverse_elements in [false, true] {
            let circuit = synthetic_antiparallel_diode_circuit(reverse_elements);
            let default_result = circuit.solve_dc().unwrap();
            let explicit_50 = circuit
                .solve_dc_with_options(DcNewtonOptions {
                    max_iterations: 50,
                    ..DcNewtonOptions::default()
                })
                .unwrap();
            for result in [&default_result, &explicit_50] {
                close(
                    result
                        .node_voltage(&NodeId::new("junction").unwrap())
                        .unwrap()
                        .get(),
                    expected_voltage,
                    2.0e-12,
                );
                close(
                    result.branch_current("D1").unwrap().get(),
                    expected_forward_current,
                    2.0e-12,
                );
                close(
                    result.branch_current("D2").unwrap().get(),
                    expected_reverse_current,
                    2.0e-19,
                );
                close(
                    result.branch_current("R1").unwrap().get(),
                    expected_resistor_current,
                    2.0e-12,
                );
                close(
                    result.branch_current("V1").unwrap().get(),
                    -expected_resistor_current,
                    2.0e-12,
                );
                assert!(result.branch_current("D1").unwrap().get() > 0.0);
                assert!(result.branch_current("D2").unwrap().get() < 0.0);
                assert!(result.branch_current("V1").unwrap().get() < 0.0);
                assert!(result.componentwise_backward_error() <= 1.0e-12);
                assert_eq!(result.matrix_order(), 3);
            }
            assert_eq!(default_result, explicit_50);
        }
    }

    #[test]
    fn solves_antiparallel_series_resistance_diodes_in_both_source_polarities() {
        let resistance = 1_000.0;
        let temperature_k = 300.0;
        let forward_diode = (1.0e-12, 1.0, 18.0);
        let reverse_diode = (2.0e-11, 1.5, 27.0);

        for supply_voltage in [5.0, -5.0] {
            let expected_voltage = bisect_antiparallel_series_resistance_voltage(
                supply_voltage,
                resistance,
                forward_diode,
                reverse_diode,
                temperature_k,
            );
            let expected_forward_current = bisect_shockley_series_resistance_current(
                expected_voltage,
                forward_diode,
                temperature_k,
            );
            let expected_reverse_current = bisect_shockley_series_resistance_current(
                -expected_voltage,
                reverse_diode,
                temperature_k,
            );
            let expected_resistor_current = (supply_voltage - expected_voltage) / resistance;
            let expected_source_current = -expected_resistor_current;
            let (
                golden_voltage,
                golden_forward_current,
                golden_reverse_current,
                golden_resistor_current,
            ) = if supply_voltage > 0.0 {
                (
                    0.651_997_031_523_722_5,
                    4.348_002_948_476_262e-3,
                    -1.999_999_900_233_524e-11,
                    4.348_002_968_476_278e-3,
                )
            } else {
                (
                    -0.854_509_662_984_591_9,
                    -9.999_999_999_999_955e-13,
                    4.145_490_336_015_425e-3,
                    -4.145_490_337_015_409e-3,
                )
            };
            close(expected_voltage, golden_voltage, 2.0e-15);
            let (forward_golden_tolerance, reverse_golden_tolerance) = if supply_voltage > 0.0 {
                (3.0e-18, 3.0e-25)
            } else {
                (3.0e-25, 3.0e-18)
            };
            close(
                expected_forward_current,
                golden_forward_current,
                forward_golden_tolerance,
            );
            close(
                expected_reverse_current,
                golden_reverse_current,
                reverse_golden_tolerance,
            );
            close(expected_resistor_current, golden_resistor_current, 3.0e-15);
            close(
                expected_resistor_current - expected_forward_current + expected_reverse_current,
                0.0,
                1.0e-14,
            );
            assert_eq!(
                expected_voltage.is_sign_positive(),
                supply_voltage.is_sign_positive()
            );
            assert_eq!(
                expected_forward_current.is_sign_positive(),
                supply_voltage.is_sign_positive()
            );
            assert_eq!(
                expected_reverse_current.is_sign_positive(),
                !supply_voltage.is_sign_positive()
            );
            assert_eq!(
                expected_resistor_current.is_sign_positive(),
                supply_voltage.is_sign_positive()
            );
            assert_eq!(
                expected_source_current.is_sign_positive(),
                !supply_voltage.is_sign_positive()
            );

            for reverse_elements in [false, true] {
                let circuit = synthetic_antiparallel_series_resistance_diode_circuit(
                    supply_voltage,
                    reverse_elements,
                );
                let default_result = circuit.solve_dc().unwrap();
                let explicit_50 = circuit
                    .solve_dc_with_options(DcNewtonOptions {
                        max_iterations: 50,
                        ..DcNewtonOptions::default()
                    })
                    .unwrap();
                let (forward_tolerance, reverse_tolerance) = if supply_voltage > 0.0 {
                    (3.0e-12, 2.0e-19)
                } else {
                    (2.0e-19, 3.0e-12)
                };
                for result in [&default_result, &explicit_50] {
                    assert_eq!(
                        result
                            .node_voltage(&NodeId::new("supply").unwrap())
                            .unwrap()
                            .get(),
                        supply_voltage
                    );
                    close(
                        result
                            .node_voltage(&NodeId::new("junction").unwrap())
                            .unwrap()
                            .get(),
                        expected_voltage,
                        2.0e-12,
                    );
                    close(
                        result.branch_current("D1").unwrap().get(),
                        expected_forward_current,
                        forward_tolerance,
                    );
                    close(
                        result.branch_current("D2").unwrap().get(),
                        expected_reverse_current,
                        reverse_tolerance,
                    );
                    close(
                        result.branch_current("R1").unwrap().get(),
                        expected_resistor_current,
                        3.0e-15,
                    );
                    close(
                        result.branch_current("V1").unwrap().get(),
                        expected_source_current,
                        3.0e-15,
                    );
                    close(
                        result.branch_current("R1").unwrap().get()
                            - result.branch_current("D1").unwrap().get()
                            + result.branch_current("D2").unwrap().get(),
                        0.0,
                        3.0e-12,
                    );
                    close(
                        result.branch_current("R1").unwrap().get()
                            + result.branch_current("V1").unwrap().get(),
                        0.0,
                        3.0e-15,
                    );
                    assert!(result.componentwise_backward_error() <= 1.0e-12);
                    assert_eq!(result.matrix_order(), 3);
                }
                assert_eq!(default_result, explicit_50);
            }
        }
    }

    #[test]
    fn solves_parallel_shockley_diodes_at_5v_and_48v_against_bisection() {
        // Synthetic 5 V and 48 V, 1 kΩ sources feed two ideal fixed-temperature
        // Shockley branches in parallel. Distinct Is/n values ensure this
        // checks current sharing, not just duplicate stamps. The 48 V case
        // uses a finite 1 V reference bracket to avoid overflow in the
        // independent exponential. Both junctions are held at 300 K;
        // breakdown, charge storage, series resistance and self-heating are
        // excluded.
        let resistance = 1_000.0;
        let temperature_k = 300.0;
        let diode_parameters = [(1.0e-12, 1.0), (2.0e-11, 1.5)];
        for (supply_voltage, upper_bracket_voltage) in [(5.0, 5.0), (48.0, 1.0)] {
            let mut circuit = Circuit::new();
            let supply = circuit.add_node("supply").unwrap();
            let junction = circuit.add_node("junction").unwrap();
            circuit
                .add_voltage_source(
                    "V1",
                    supply.clone(),
                    NodeId::ground(),
                    volts(supply_voltage),
                )
                .unwrap();
            circuit
                .add_resistor("R1", supply, junction.clone(), ohms(resistance))
                .unwrap();
            for (index, (saturation_current, emission_coefficient)) in
                diode_parameters.into_iter().enumerate()
            {
                circuit
                    .add_shockley_diode(
                        if index == 0 { "D1" } else { "D2" },
                        junction.clone(),
                        NodeId::ground(),
                        amps(saturation_current),
                        emission_coefficient,
                        kelvins(temperature_k),
                    )
                    .unwrap();
            }

            let expected_voltage = bisect_parallel_diode_voltage(
                supply_voltage,
                resistance,
                diode_parameters,
                temperature_k,
                upper_bracket_voltage,
            );
            let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
            let expected_currents =
                diode_parameters.map(|(saturation_current, emission_coefficient)| {
                    saturation_current
                        * (expected_voltage / (emission_coefficient * thermal_voltage)).exp_m1()
                });
            let expected_resistor_current = (supply_voltage - expected_voltage) / resistance;

            let explicit_50 = circuit
                .solve_dc_with_options(DcNewtonOptions {
                    max_iterations: 50,
                    ..DcNewtonOptions::default()
                })
                .unwrap();
            let default_result = circuit.solve_dc().unwrap();
            for result in [&explicit_50, &default_result] {
                close(
                    result.node_voltage(&junction).unwrap().get(),
                    expected_voltage,
                    2.0e-12,
                );
                close(
                    result.branch_current("D1").unwrap().get(),
                    expected_currents[0],
                    2.0e-12,
                );
                close(
                    result.branch_current("D2").unwrap().get(),
                    expected_currents[1],
                    2.0e-12,
                );
                close(
                    result.branch_current("R1").unwrap().get(),
                    expected_resistor_current,
                    2.0e-12,
                );
                close(
                    result.branch_current("V1").unwrap().get(),
                    -expected_resistor_current,
                    2.0e-12,
                );
                close(
                    result.branch_current("D1").unwrap().get()
                        + result.branch_current("D2").unwrap().get(),
                    result.branch_current("R1").unwrap().get(),
                    2.0e-12,
                );
                close(
                    expected_currents.iter().sum(),
                    expected_resistor_current,
                    2.0e-12,
                );
                assert!(result.componentwise_backward_error() <= 1.0e-12);
                assert_eq!(result.matrix_order(), 3);
            }
        }
    }

    #[test]
    fn solves_two_divider_shockley_bridge_across_source_polarities() {
        check_two_divider_shockley_bridge(0.0);
    }

    #[test]
    fn solves_two_divider_shockley_bridge_with_series_resistance() {
        check_two_divider_shockley_bridge(1_000.0);
    }

    fn check_two_divider_shockley_bridge(series_ohms: f64) {
        // Test-only DC reference for two grounded 1 kΩ / 1 kΩ dividers joined
        // by one fixed-300 K Shockley diode oriented A -> B. Each
        // divider reduces to a 500 Ω Thevenin resistance and a source voltage
        // equal to half its ideal-source voltage. The scalar bisection below
        // does not use Circuit, MNA assembly, or Newton iteration.
        let resistance = 1_000.0;
        let divider_thevenin_resistance = 500.0;
        let saturation_current = 1.0e-12;
        let temperature_k = 300.0;
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;

        for (source_a, source_b, bracket) in [(1.4, 0.2, [0.0, 0.6]), (0.2, 1.4, [-0.6, 0.0])] {
            let thevenin_a = source_a * 0.5;
            let thevenin_b = source_b * 0.5;
            let delta = thevenin_a - thevenin_b;
            let residual = |junction_voltage: f64| {
                saturation_current * (junction_voltage / thermal_voltage).exp_m1()
                    - (delta - junction_voltage) / (2.0 * divider_thevenin_resistance + series_ohms)
            };
            let [mut lower, mut upper] = bracket;
            assert!(residual(lower) < 0.0 && residual(upper) > 0.0);
            for _ in 0..200 {
                let midpoint = lower + 0.5 * (upper - lower);
                if residual(midpoint) > 0.0 {
                    upper = midpoint;
                } else {
                    lower = midpoint;
                }
            }
            let expected_junction_voltage = lower + 0.5 * (upper - lower);
            let expected_diode_current =
                saturation_current * (expected_junction_voltage / thermal_voltage).exp_m1();
            let expected_a = thevenin_a - expected_diode_current * divider_thevenin_resistance;
            let expected_b = thevenin_b + expected_diode_current * divider_thevenin_resistance;
            let expected_top_a = (source_a - expected_a) / resistance;
            let expected_bottom_a = expected_a / resistance;
            let expected_top_b = (source_b - expected_b) / resistance;
            let expected_bottom_b = expected_b / resistance;

            // Pin the independent reference values as well as the topology
            // relations, so a shared sign or reduction error cannot self-pass.
            // Nonzero-Rs pins use 55-digit decimal bisection of
            // Vj + 2000 Ω * I(Vj) = Δ. Allow f64 rounding in exp_m1
            // and the bracket endpoints, including reverse saturation.
            if series_ohms > 0.0 {
                if delta > 0.0 {
                    close(expected_junction_voltage, 0.465_881_198_707_452_7, 2.0e-15);
                    close(expected_diode_current, 6.705_940_064_627_367e-5, 2.0e-18);
                } else {
                    close(expected_junction_voltage, -0.599_999_998, 2.0e-15);
                    close(expected_diode_current, -9.999_999_999_167_386e-13, 1.0e-24);
                }
            } else if delta > 0.0 {
                close(expected_junction_voltage, 0.480_760_461_630_360_7, 2.0e-15);
                close(expected_diode_current, 1.192_395_383_696_39e-4, 2.0e-18);
                close(expected_a, 0.640_380_230_815_180_5, 2.0e-15);
                close(expected_b, 0.159_619_769_184_819_5, 2.0e-15);
            } else {
                close(expected_junction_voltage, -0.599_999_999, 2.0e-15);
                close(expected_diode_current, -9.999_999_999_17e-13, 1.0e-24);
                close(expected_a, 0.100_000_000_5, 2.0e-15);
                close(expected_b, 0.699_999_999_5, 2.0e-15);
            }

            for reverse_elements in [false, true] {
                let mut circuit = Circuit::new();
                let source_node_a = circuit.add_node("source_a").unwrap();
                let node_a = circuit.add_node("a").unwrap();
                let source_node_b = circuit.add_node("source_b").unwrap();
                let node_b = circuit.add_node("b").unwrap();

                let add_sources = |circuit: &mut Circuit| {
                    circuit
                        .add_voltage_source(
                            "VA",
                            source_node_a.clone(),
                            NodeId::ground(),
                            volts(source_a),
                        )
                        .unwrap();
                    circuit
                        .add_voltage_source(
                            "VB",
                            source_node_b.clone(),
                            NodeId::ground(),
                            volts(source_b),
                        )
                        .unwrap();
                };
                let add_resistors = |circuit: &mut Circuit| {
                    circuit
                        .add_resistor(
                            "RAtop",
                            source_node_a.clone(),
                            node_a.clone(),
                            ohms(resistance),
                        )
                        .unwrap();
                    circuit
                        .add_resistor(
                            "RAbottom",
                            node_a.clone(),
                            NodeId::ground(),
                            ohms(resistance),
                        )
                        .unwrap();
                    circuit
                        .add_resistor(
                            "RBtop",
                            source_node_b.clone(),
                            node_b.clone(),
                            ohms(resistance),
                        )
                        .unwrap();
                    circuit
                        .add_resistor(
                            "RBbottom",
                            node_b.clone(),
                            NodeId::ground(),
                            ohms(resistance),
                        )
                        .unwrap();
                };
                let add_diode = |circuit: &mut Circuit| {
                    if series_ohms > 0.0 {
                        circuit
                            .add_shockley_diode_with_series_resistance(
                                "DAB",
                                node_a.clone(),
                                node_b.clone(),
                                amps(saturation_current),
                                1.0,
                                kelvins(temperature_k),
                                ohms(series_ohms),
                            )
                            .unwrap();
                        return;
                    }
                    circuit
                        .add_shockley_diode(
                            "DAB",
                            node_a.clone(),
                            node_b.clone(),
                            amps(saturation_current),
                            1.0,
                            kelvins(temperature_k),
                        )
                        .unwrap();
                };
                if reverse_elements {
                    add_diode(&mut circuit);
                    add_resistors(&mut circuit);
                    add_sources(&mut circuit);
                } else {
                    add_sources(&mut circuit);
                    add_resistors(&mut circuit);
                    add_diode(&mut circuit);
                }

                let default_result = circuit.solve_dc().unwrap();
                let explicit_50 = circuit
                    .solve_dc_with_options(DcNewtonOptions {
                        max_iterations: 50,
                        ..DcNewtonOptions::default()
                    })
                    .unwrap();
                for result in [&default_result, &explicit_50] {
                    let actual_a = result.node_voltage(&node_a).unwrap().get();
                    let actual_b = result.node_voltage(&node_b).unwrap().get();
                    let actual_diode_current = result.branch_current("DAB").unwrap().get();
                    let r_top_a = result.branch_current("RAtop").unwrap().get();
                    let r_bottom_a = result.branch_current("RAbottom").unwrap().get();
                    let r_top_b = result.branch_current("RBtop").unwrap().get();
                    let r_bottom_b = result.branch_current("RBbottom").unwrap().get();
                    let source_current_a = result.branch_current("VA").unwrap().get();
                    let source_current_b = result.branch_current("VB").unwrap().get();

                    close(actual_a, expected_a, 2.0e-12);
                    close(actual_b, expected_b, 2.0e-12);
                    // Allow 2 pV for node subtraction and Newton rounding,
                    // equivalent to 2 fA across the 1 kΩ divider pair.
                    let junction_voltage = actual_a - actual_b - actual_diode_current * series_ohms;
                    close(junction_voltage, expected_junction_voltage, 2.0e-12);
                    close(actual_diode_current, expected_diode_current, 2.0e-15);
                    close(r_top_a, expected_top_a, 2.0e-12);
                    close(r_bottom_a, expected_bottom_a, 2.0e-12);
                    close(r_top_b, expected_top_b, 2.0e-12);
                    close(r_bottom_b, expected_bottom_b, 2.0e-12);
                    close(source_current_a, -expected_top_a, 2.0e-12);
                    close(source_current_b, -expected_top_b, 2.0e-12);

                    assert!(r_top_a > 0.0 && r_bottom_a > 0.0);
                    assert!(r_top_b > 0.0 && r_bottom_b > 0.0);
                    assert!(source_current_a < 0.0 && source_current_b < 0.0);
                    assert_eq!(actual_diode_current.is_sign_positive(), delta > 0.0);

                    // Independently restate the two midpoint KCL equations
                    // from signed reported branch currents, and both source
                    // terminal KCL equations.
                    close(r_top_a - r_bottom_a - actual_diode_current, 0.0, 2.0e-15);
                    close(r_top_b + actual_diode_current - r_bottom_b, 0.0, 2.0e-15);
                    close(source_current_a + r_top_a, 0.0, 2.0e-15);
                    close(source_current_b + r_top_b, 0.0, 2.0e-15);

                    assert!(result.componentwise_backward_error() <= 1.0e-12);
                    assert_eq!(result.matrix_order(), 6);
                }
                assert_eq!(default_result, explicit_50);
            }
        }
    }

    #[test]
    fn shockley_diode_supports_zero_and_reverse_bias_without_breakdown() {
        let mut zero = Circuit::new();
        let node = zero.add_node("zero").unwrap();
        zero.add_voltage_source("V0", node.clone(), NodeId::ground(), volts(0.0))
            .unwrap();
        zero.add_shockley_diode(
            "D0",
            node.clone(),
            NodeId::ground(),
            amps(1.0e-12),
            1.0,
            kelvins(300.0),
        )
        .unwrap();
        let zero_result = zero.solve_dc().unwrap();
        assert_eq!(zero_result.node_voltage(&node).unwrap().get(), 0.0);
        assert_eq!(zero_result.branch_current("D0").unwrap().get(), 0.0);

        let supply = 0.7;
        let mut reverse = Circuit::new();
        let source = reverse.add_node("source").unwrap();
        let cathode = reverse.add_node("cathode").unwrap();
        reverse
            .add_voltage_source("V1", source.clone(), NodeId::ground(), volts(supply))
            .unwrap();
        reverse
            .add_resistor("R1", source, cathode.clone(), ohms(1_000.0))
            .unwrap();
        reverse
            .add_shockley_diode(
                "D1",
                NodeId::ground(),
                cathode.clone(),
                amps(1.0e-6),
                1.0,
                kelvins(300.0),
            )
            .unwrap();
        let reverse_result = reverse.solve_dc().unwrap();
        close(
            reverse_result.node_voltage(&cathode).unwrap().get(),
            supply - 1.0e-3,
            2.0e-12,
        );
        close(
            reverse_result.branch_current("D1").unwrap().get(),
            -1.0e-6,
            3.0e-18,
        );

        let diode = Element::ShockleyDiode {
            id: "Dfar".into(),
            anode: NodeId::ground(),
            cathode: NodeId::ground(),
            saturation_current: amps(1.0e-12),
            emission_coefficient: 1.0,
            temperature: kelvins(300.0),
            series_resistance: ohms(0.0),
        };
        let (reverse_current, underflowed_tangent) =
            shockley_current_and_conductance(&diode, -48.0).unwrap();
        assert_eq!(reverse_current, -1.0e-12);
        // At this bias the exact positive derivative is below the smallest
        // representable f64; the full nonlinear current remains available.
        assert_eq!(underflowed_tangent, 0.0);
    }

    #[test]
    fn shockley_series_inversion_brackets_extreme_terminal_to_near_zero_root() {
        // Extreme but finite SI inputs exercise the full binary64 bracketing
        // range: the terminal scale is 1e308 V while the junction root remains
        // near a volt because Rs is also 1e308 Ω. This is a numerical-range
        // regression, not a physically meaningful operating point.
        let diode = Element::ShockleyDiode {
            id: "Dwide".into(),
            anode: NodeId::ground(),
            cathode: NodeId::ground(),
            saturation_current: amps(1.0e-12),
            emission_coefficient: 1.0,
            temperature: kelvins(300.0),
            series_resistance: ohms(1.0e308),
        };
        let evaluation = shockley_terminal_evaluation(&diode, 1.0e308).unwrap();
        close(evaluation.current, 1.0, 1.0e-12);
        assert!(evaluation.conductance.is_finite() && evaluation.conductance > 0.0);
        assert!((evaluation.conductance / 1.0e-308 - 1.0).abs() < 1.0e-12);
        let thermal_voltage = BOLTZMANN_OVER_ELEMENTARY_CHARGE_V_PER_K * 300.0;
        close(
            evaluation.junction_voltage,
            thermal_voltage * (1.0_f64 / 1.0e-12).ln_1p(),
            2.0e-12,
        );

        let (reverse_current, reverse_conductance) =
            shockley_current_and_conductance(&diode, -1.0e308).unwrap();
        assert_eq!(reverse_current, -1.0e-12);
        assert_eq!(reverse_conductance, 0.0);

        // This finite parameter set places the real junction voltage between
        // adjacent positive subnormals. The solver must report that the
        // constitutive inversion cannot meet its error tolerance rather than
        // silently returning the zero-voltage endpoint.
        let subnormal_root = Element::ShockleyDiode {
            id: "Dsubnormal".into(),
            anode: NodeId::ground(),
            cathode: NodeId::ground(),
            saturation_current: amps(1.0e308),
            emission_coefficient: 2.0e-14,
            temperature: kelvins(300.0),
            series_resistance: ohms(1.0e308),
        };
        assert!(matches!(
            shockley_terminal_evaluation(&subnormal_root, 1.0e308),
            Err(CircuitError::DiodeSeriesInversionDidNotConverge {
                iterations,
                ..
            }) if iterations > 2048
        ));
    }

    #[test]
    fn shockley_diode_respects_current_source_rhs_and_branch_signs() {
        // A 1 mA source directed from ground into the anode must create
        // positive anode-to-cathode diode current.
        let mut circuit = Circuit::new();
        let node = circuit.add_node("anode").unwrap();
        circuit
            .add_current_source("I1", NodeId::ground(), node.clone(), amps(1.0e-3))
            .unwrap();
        circuit
            .add_shockley_diode(
                "D1",
                node.clone(),
                NodeId::ground(),
                amps(1.0e-12),
                1.0,
                kelvins(300.0),
            )
            .unwrap();

        let thermal_voltage = BOLTZMANN_OVER_ELEMENTARY_CHARGE_V_PER_K * 300.0;
        let expected_voltage = thermal_voltage * (1.0_f64 + 1.0e-3 / 1.0e-12).ln();
        let result = circuit.solve_dc().unwrap();
        close(
            result.node_voltage(&node).unwrap().get(),
            expected_voltage,
            2.0e-12,
        );
        close(result.branch_current("D1").unwrap().get(), 1.0e-3, 2.0e-15);
        close(result.branch_current("I1").unwrap().get(), 1.0e-3, 0.0);
    }

    #[test]
    fn validates_diode_domains_and_reports_bounded_newton_failure() {
        let mut circuit = Circuit::new();
        let node = circuit.add_node("n").unwrap();
        assert!(matches!(
            circuit.add_shockley_diode(
                "D0",
                node.clone(),
                NodeId::ground(),
                amps(0.0),
                1.0,
                kelvins(300.0),
            ),
            Err(CircuitError::InvalidDiodeParameter {
                parameter: "saturation current",
                ..
            })
        ));
        assert!(matches!(
            circuit.add_shockley_diode(
                "D0",
                node.clone(),
                NodeId::ground(),
                amps(1.0e-12),
                f64::NAN,
                kelvins(300.0),
            ),
            Err(CircuitError::InvalidDiodeParameter {
                parameter: "emission coefficient",
                ..
            })
        ));
        assert!(matches!(
            circuit.add_shockley_diode(
                "D0",
                node.clone(),
                NodeId::ground(),
                amps(1.0e-12),
                1.0,
                kelvins(0.0),
            ),
            Err(CircuitError::InvalidDiodeParameter {
                parameter: "absolute temperature",
                ..
            })
        ));
        let invalid_series_resistance = circuit
            .add_shockley_diode_with_series_resistance(
                "D0",
                node.clone(),
                NodeId::ground(),
                amps(1.0e-12),
                1.0,
                kelvins(300.0),
                ohms(-1.0),
            )
            .unwrap_err();
        assert!(matches!(
            &invalid_series_resistance,
            CircuitError::InvalidDiodeParameter {
                parameter: "series resistance",
                value,
                ..
            } if *value == -1.0
        ));
        assert!(invalid_series_resistance
            .to_string()
            .contains("finite nonnegative series resistance"));

        let (limited_circuit, _, _, _, _, _) = synthetic_series_diode();
        let limited = DcNewtonOptions {
            max_iterations: 1,
            ..DcNewtonOptions::default()
        };
        assert!(matches!(
            limited_circuit.solve_dc_with_options(limited),
            Err(CircuitError::DcNewtonDidNotConverge { iterations: 1, .. })
        ));

        let mut overrange = Circuit::new();
        let source = overrange.add_node("source").unwrap();
        let anode = overrange.add_node("anode").unwrap();
        overrange
            .add_voltage_source("V1", source.clone(), NodeId::ground(), volts(1_000.0))
            .unwrap();
        overrange
            .add_resistor("R1", source, anode.clone(), ohms(1_000.0))
            .unwrap();
        overrange
            .add_shockley_diode(
                "D1",
                anode,
                NodeId::ground(),
                amps(1.0e-12),
                1.0,
                kelvins(300.0),
            )
            .unwrap();
        let overrange_options = DcNewtonOptions {
            maximum_voltage_step: volts(1_000.0),
            max_backtracking_steps: 1,
            ..DcNewtonOptions::default()
        };
        assert!(matches!(
            overrange.solve_dc_with_options(overrange_options),
            Err(CircuitError::DiodeCurrentOutOfRange { .. })
        ));
    }

    #[test]
    fn solves_resistor_divider_and_voltage_source_current_sign() {
        // 12 V source, 1 kΩ upper resistor, 2 kΩ lower resistor.
        // Vout = 12 * 2/(1+2) = 8 V; loop current = 12/3000 = 4 mA.
        // Source branch current is -4 mA because its positive reference is
        // from the source's + terminal into its - terminal.
        let mut circuit = Circuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let output = circuit.add_node("output").unwrap();
        circuit
            .add_voltage_source("V1", supply.clone(), NodeId::ground(), volts(12.0))
            .unwrap();
        circuit
            .add_resistor("R1", supply, output.clone(), ohms(1_000.0))
            .unwrap();
        circuit
            .add_resistor("R2", output.clone(), NodeId::ground(), ohms(2_000.0))
            .unwrap();

        let result = circuit.solve_dc().unwrap();
        close(result.node_voltage(&output).unwrap().get(), 8.0, 1.0e-12);
        close(result.branch_current("R1").unwrap().get(), 0.004, 1.0e-15);
        close(result.branch_current("R2").unwrap().get(), 0.004, 1.0e-15);
        close(result.branch_current("V1").unwrap().get(), -0.004, 1.0e-15);
        assert!(result.componentwise_backward_error() <= MAX_COMPONENTWISE_BACKWARD_ERROR);
    }

    #[test]
    fn solves_two_leg_resistor_bridge_against_rational_reference_and_permutation() {
        fn bridge_circuit(reverse_element_order: bool) -> (Circuit, NodeId, NodeId) {
            let mut circuit = Circuit::new();
            let supply = circuit.add_node("supply").unwrap();
            let node_a = circuit.add_node("A").unwrap();
            let node_b = circuit.add_node("B").unwrap();
            let order = if reverse_element_order {
                [5, 4, 3, 2, 1, 0]
            } else {
                [0, 1, 2, 3, 4, 5]
            };
            for element in order {
                match element {
                    0 => circuit
                        .add_voltage_source("V1", supply.clone(), NodeId::ground(), volts(12.0))
                        .unwrap(),
                    1 => circuit
                        .add_resistor("Rsa", supply.clone(), node_a.clone(), ohms(1_000.0))
                        .unwrap(),
                    2 => circuit
                        .add_resistor("Rag", node_a.clone(), NodeId::ground(), ohms(2_000.0))
                        .unwrap(),
                    3 => circuit
                        .add_resistor("Rsb", supply.clone(), node_b.clone(), ohms(1_500.0))
                        .unwrap(),
                    4 => circuit
                        .add_resistor("Rbg", node_b.clone(), NodeId::ground(), ohms(1_000.0))
                        .unwrap(),
                    5 => circuit
                        .add_resistor("Rab", node_a.clone(), node_b.clone(), ohms(1_000.0))
                        .unwrap(),
                    _ => unreachable!("bridge fixture has six elements"),
                }
            }
            (circuit, node_a, node_b)
        }

        // Independent nodal analysis gives VA=120/17 V and VB=96/17 V.
        // The exact branch currents follow from those voltages and declared
        // positive-terminal-to-negative-terminal branch directions.
        let reference = [
            ("V1", -39.0 / 4_250.0),
            ("Rsa", 21.0 / 4_250.0),
            ("Rag", 3.0 / 850.0),
            ("Rsb", 18.0 / 4_250.0),
            ("Rbg", 24.0 / 4_250.0),
            ("Rab", 6.0 / 4_250.0),
        ];
        for reverse_order in [false, true] {
            let (circuit, node_a, node_b) = bridge_circuit(reverse_order);
            let result = circuit.solve_dc().unwrap();
            let current_tolerance_a = 5.0e-15;

            close(
                result.node_voltage(&node_a).unwrap().get(),
                120.0 / 17.0,
                1.0e-12,
            );
            close(
                result.node_voltage(&node_b).unwrap().get(),
                96.0 / 17.0,
                1.0e-12,
            );
            for (element, expected_current_a) in reference {
                close(
                    result.branch_current(element).unwrap().get(),
                    expected_current_a,
                    current_tolerance_a,
                );
            }

            let current = |element: &str| result.branch_current(element).unwrap().get();
            close(
                current("Rsa") - current("Rag") - current("Rab"),
                0.0,
                current_tolerance_a,
            );
            close(
                current("Rsb") + current("Rab") - current("Rbg"),
                0.0,
                current_tolerance_a,
            );
            close(
                current("V1") + current("Rsa") + current("Rsb"),
                0.0,
                current_tolerance_a,
            );
            assert!(result.componentwise_backward_error() <= 1.0e-12);
            assert_eq!(result.matrix_order(), 4);
        }
    }

    #[test]
    fn solves_series_voltage_sources_with_declared_polarity() {
        // Series source constraints give Vmid = 5 V and Vout = 12 V.
        // A 1 kΩ load draws 12 mA, supplied by the second source; the source
        // current references both point from + to -, so both report -12 mA.
        let mut circuit = Circuit::new();
        let mid = circuit.add_node("mid").unwrap();
        let out = circuit.add_node("out").unwrap();
        circuit
            .add_voltage_source("Vlow", mid.clone(), NodeId::ground(), volts(5.0))
            .unwrap();
        circuit
            .add_voltage_source("Vhigh", out.clone(), mid.clone(), volts(7.0))
            .unwrap();
        circuit
            .add_resistor("Rload", out.clone(), NodeId::ground(), ohms(1_000.0))
            .unwrap();

        let result = circuit.solve_dc().unwrap();
        close(result.node_voltage(&mid).unwrap().get(), 5.0, 1.0e-12);
        close(result.node_voltage(&out).unwrap().get(), 12.0, 1.0e-12);
        close(
            result.branch_current("Rload").unwrap().get(),
            0.012,
            1.0e-15,
        );
        close(
            result.branch_current("Vhigh").unwrap().get(),
            -0.012,
            1.0e-15,
        );
        close(
            result.branch_current("Vlow").unwrap().get(),
            -0.012,
            1.0e-15,
        );
    }

    #[test]
    fn solves_current_source_with_source_direction_as_positive() {
        // A 2 A source directed from node to ground in parallel with 4 Ω
        // requires V = -I R = -8 V; the resistor reference current is -2 A.
        let mut circuit = Circuit::new();
        let node = circuit.add_node("n").unwrap();
        circuit
            .add_current_source("I1", node.clone(), NodeId::ground(), amps(2.0))
            .unwrap();
        circuit
            .add_resistor("R1", node.clone(), NodeId::ground(), ohms(4.0))
            .unwrap();

        let result = circuit.solve_dc().unwrap();
        close(result.node_voltage(&node).unwrap().get(), -8.0, 1.0e-12);
        close(result.branch_current("I1").unwrap().get(), 2.0, 0.0);
        close(result.branch_current("R1").unwrap().get(), -2.0, 1.0e-15);
    }

    #[test]
    fn diagnoses_missing_ground_and_floating_nodes() {
        let mut unreferenced = Circuit::new();
        let a = unreferenced.add_node("a").unwrap();
        let b = unreferenced.add_node("b").unwrap();
        unreferenced.add_resistor("R1", a, b, ohms(10.0)).unwrap();
        assert_eq!(
            unreferenced.solve_dc(),
            Err(CircuitError::MissingGroundReference)
        );

        let mut floating = Circuit::new();
        let anchored = floating.add_node("anchored").unwrap();
        let c = floating.add_node("c").unwrap();
        let d = floating.add_node("d").unwrap();
        floating
            .add_resistor("Rground", anchored.clone(), NodeId::ground(), ohms(1.0))
            .unwrap();
        floating
            .add_resistor("Rfloat", c.clone(), d.clone(), ohms(1.0))
            .unwrap();
        assert_eq!(
            floating.solve_dc(),
            Err(CircuitError::FloatingNodes(vec![c, d]))
        );
    }

    #[test]
    fn diagnoses_redundant_voltage_constraints() {
        let mut circuit = Circuit::new();
        let a = circuit.add_node("a").unwrap();
        circuit
            .add_voltage_source("V1", a.clone(), NodeId::ground(), volts(5.0))
            .unwrap();
        circuit
            .add_voltage_source("V2", a.clone(), NodeId::ground(), volts(5.0))
            .unwrap();
        assert_eq!(
            circuit.solve_dc(),
            Err(CircuitError::RedundantVoltageConstraint("V2".into()))
        );
    }

    fn voltage_constraint_loop(source_voltages: [f64; 4]) -> Circuit {
        let mut circuit = Circuit::new();
        let a = circuit.add_node("a").unwrap();
        let b = circuit.add_node("b").unwrap();
        let c = circuit.add_node("c").unwrap();
        let d = circuit.add_node("d").unwrap();
        circuit
            .add_voltage_source("V1", a.clone(), b.clone(), volts(source_voltages[0]))
            .unwrap();
        circuit
            .add_voltage_source("V2", b.clone(), c.clone(), volts(source_voltages[1]))
            .unwrap();
        circuit
            .add_voltage_source("V3", c.clone(), d.clone(), volts(source_voltages[2]))
            .unwrap();
        circuit
            .add_voltage_source("V4", d, a, volts(source_voltages[3]))
            .unwrap();
        circuit
    }

    #[test]
    fn compensated_voltage_path_accepts_exact_cancellation_but_rejects_one_volt_error() {
        // Exact summation of these four supplied f64 voltages is zero, though
        // a plain left-to-right f64 sum drops the +1 V term at large scales.
        for source_scale in [1.0e16, 1.0e30] {
            assert!(matches!(
                voltage_constraint_loop([source_scale, 1.0, -source_scale, -1.0])
                    .validate_voltage_source_constraints(),
                Err(CircuitError::RedundantVoltageConstraint(id)) if id == "V4"
            ));

            // Changing only the closing source to -2 V gives an exact +1 V
            // loop residual; the compensated error bound must not hide it
            // behind the much larger path source magnitudes.
            let inconsistent_result =
                voltage_constraint_loop([source_scale, 1.0, -source_scale, -2.0])
                    .validate_voltage_source_constraints();
            match inconsistent_result {
                Err(CircuitError::InconsistentVoltageConstraints {
                    element,
                    residual_volts,
                }) => {
                    assert_eq!(element, "V4");
                    assert_eq!(residual_volts, 1.0);
                }
                result => panic!("unexpected classification/residual: {result:?}"),
            }

            // The closing source is itself large here. The exact path sum is
            // `+(scale + 1 V)` and the closing source is `+scale`, so this is
            // still a +1 V inconsistency rather than a rounding-sized loop.
            let large_closing_mismatch =
                voltage_constraint_loop([-source_scale, -1.0, 0.0, source_scale])
                    .validate_voltage_source_constraints();
            assert!(matches!(
                large_closing_mismatch,
                Err(CircuitError::InconsistentVoltageConstraints {
                    element,
                    residual_volts: 1.0,
                }) if element == "V4"
            ));
        }

        // The absolute 64 ε·1 V floor continues to accept a typical decimal
        // cycle whose f64 input values differ in their exact real sum by a
        // few 1e-17 V.
        assert!(matches!(
            voltage_constraint_loop([0.1, 0.2, 0.0, -0.3]).validate_voltage_source_constraints(),
            Err(CircuitError::RedundantVoltageConstraint(id)) if id == "V4"
        ));
    }

    #[test]
    fn seeds_ground_referenced_voltage_source_components_with_signed_offsets() {
        let mut circuit = Circuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let midpoint = circuit.add_node("midpoint").unwrap();
        let load = circuit.add_node("load").unwrap();
        let negative = circuit.add_node("negative").unwrap();
        circuit
            .add_voltage_source("V1", supply.clone(), NodeId::ground(), volts(48.0))
            .unwrap();
        circuit
            .add_voltage_source("V2", supply.clone(), midpoint.clone(), volts(12.0))
            .unwrap();
        circuit
            .add_voltage_source("V3", midpoint.clone(), load.clone(), volts(4.0))
            .unwrap();
        circuit
            .add_voltage_source("V4", NodeId::ground(), negative.clone(), volts(7.0))
            .unwrap();

        let seeded = circuit.source_referenced_node_potentials().unwrap();
        close(seeded[&supply], 48.0, 0.0);
        close(seeded[&midpoint], 36.0, 0.0);
        close(seeded[&load], 32.0, 0.0);
        close(seeded[&negative], -7.0, 0.0);
    }

    #[test]
    fn does_not_seed_ungrounded_source_components_connected_by_a_resistor() {
        let mut circuit = Circuit::new();
        let resistor_node = circuit.add_node("resistor_node").unwrap();
        let source_low = circuit.add_node("source_low").unwrap();
        let source_high = circuit.add_node("source_high").unwrap();
        circuit
            .add_resistor(
                "Rground",
                resistor_node.clone(),
                NodeId::ground(),
                ohms(1_000.0),
            )
            .unwrap();
        circuit
            .add_resistor(
                "Rlink",
                resistor_node.clone(),
                source_low.clone(),
                ohms(1_000.0),
            )
            .unwrap();
        circuit
            .add_voltage_source(
                "Vfloating",
                source_high.clone(),
                source_low.clone(),
                volts(3.0),
            )
            .unwrap();

        let seeded = circuit.source_referenced_node_potentials().unwrap();
        // The full nonlinear unknown vector starts at zero, so neither node
        // in this ungrounded source graph receives an arbitrary root gauge.
        assert!(!seeded.contains_key(&source_low));
        assert!(!seeded.contains_key(&source_high));
        assert!(!seeded.contains_key(&resistor_node));
    }

    #[test]
    fn diagnoses_inconsistent_voltage_source_loop() {
        let mut circuit = Circuit::new();
        let a = circuit.add_node("a").unwrap();
        circuit
            .add_voltage_source("V1", a.clone(), NodeId::ground(), volts(5.0))
            .unwrap();
        circuit
            .add_voltage_source("V2", a, NodeId::ground(), volts(6.0))
            .unwrap();
        assert_eq!(
            circuit.solve_dc(),
            Err(CircuitError::InconsistentVoltageConstraints {
                element: "V2".into(),
                residual_volts: -1.0,
            })
        );
    }

    #[test]
    fn rejects_non_finite_voltage_loop_residual_diagnostic() {
        // Each source is finite, but the implied path potential difference
        // overflows f64 when the loop closes. The diagnostic must remain a
        // typed finite-safe error rather than carrying inf/NaN volts.
        let mut circuit = Circuit::new();
        let a = circuit.add_node("a").unwrap();
        let b = circuit.add_node("b").unwrap();
        circuit
            .add_voltage_source("V1", a.clone(), NodeId::ground(), volts(1.0e308))
            .unwrap();
        circuit
            .add_voltage_source("V2", b.clone(), a, volts(1.0e308))
            .unwrap();
        circuit
            .add_voltage_source("V3", b, NodeId::ground(), volts(1.0e308))
            .unwrap();

        assert_eq!(
            circuit.solve_dc(),
            Err(CircuitError::NonFiniteVoltageConstraint("V3".into()))
        );
    }

    #[test]
    fn reports_missing_sparse_lu_pivot_for_structurally_deficient_pattern() {
        // The second column has no entries, so the pattern is structurally
        // deficient at zero-based pivot 1. The API reports only the backend's
        // no-pivot outcome; it does not expose a general rank diagnosis.
        let entries = [(0, 0, 1.0)];
        let result = solve_sparse_lu(2, &entries, &[1.0, 0.0]);
        assert_eq!(result, Err(CircuitError::SparsePivotNotFound { pivot: 1 }));
    }

    #[test]
    fn reports_non_finite_rank_deficient_sparse_lu_result_as_non_finite_solution() {
        // This matrix has a full sparsity pattern but is numerically rank one.
        // Faer does not report structural singularity; it returns non-finite
        // solution values, which the boundary must reject without claiming a
        // numerical-rank diagnosis.
        let entries = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 2.0), (1, 1, 2.0)];
        let result = solve_sparse_lu(2, &entries, &[1.0, 2.0]);
        assert_eq!(result, Err(CircuitError::NonFiniteSolution));
    }

    #[test]
    fn dense_svd_effective_rank_depends_on_declared_relative_cutoff() {
        // A two-node resistor network has edge conductance G and equal shunts
        // epsilon*G to ground. Its nodal KCL conductance matrix has units S
        // (A/V); divide by G to make the test matrix dimensionless before
        // comparing singular values. This small dense study is a reference
        // only, not a production sparse-MNA rank diagnostic.
        let normalized_matrix = |nominal_shunt_fraction: f64| {
            let stored_diagonal = 1.0 + nominal_shunt_fraction;
            faer::Mat::from_fn(
                2,
                2,
                |row, column| {
                    if row == column {
                        stored_diagonal
                    } else {
                        -1.0
                    }
                },
            )
        };
        let effective_rank = |singular_values: &[f64], relative_cutoff: f64| {
            assert!(relative_cutoff.is_finite() && relative_cutoff >= 0.0);
            let largest = singular_values[0];
            singular_values
                .iter()
                .filter(|&&value| value > relative_cutoff * largest)
                .count()
        };

        // For A=[[a,-1],[-1,a]], a>=1, analytic singular values are a+1 and
        // a-1. An exact stored zero shunt therefore has effective rank 1.
        let exact_matrix = normalized_matrix(0.0);
        let exact_values = exact_matrix.singular_values().unwrap();
        close(exact_values[0], 2.0, 2.0e-15);
        assert!(exact_values[1] <= 2.0e-15);
        assert_eq!(effective_rank(&exact_values, 1.0e-12), 1);

        // The stored 1e-8 shunt is nonzero. Its smallest singular value is
        // above a 1e-10 relative cutoff and below a 1e-8 cutoff, so effective
        // rank is 2 or 1 solely according to the selected diagnostic cutoff.
        let nominal_shunt_fraction = 1.0e-8;
        let stored_diagonal = 1.0 + nominal_shunt_fraction;
        let stored_gap = stored_diagonal - 1.0;
        assert!(stored_gap > 0.0);
        let near_matrix = normalized_matrix(nominal_shunt_fraction);
        let near_values = near_matrix.singular_values().unwrap();
        close(near_values[0], stored_diagonal + 1.0, 2.0e-15);
        close(near_values[1], stored_gap, 2.0e-15);
        let relative_small_value = near_values[1] / near_values[0];
        assert!(relative_small_value > 1.0e-10);
        assert!(relative_small_value < 1.0e-8);
        assert_eq!(effective_rank(&near_values, 1.0e-10), 2);
        assert_eq!(effective_rank(&near_values, 1.0e-8), 1);

        // A nominal input smaller than half an ulp at one rounds out while
        // constructing the diagonal. Rank decisions must use the stored
        // matrix rather than the requested epsilon.
        let rounded_nominal_shunt_fraction = 1.0e-16;
        let rounded_diagonal = 1.0 + rounded_nominal_shunt_fraction;
        assert_eq!(rounded_diagonal, 1.0);
        let rounded_gap = rounded_diagonal - 1.0;
        assert_eq!(rounded_gap, 0.0);
        let rounded_matrix = normalized_matrix(rounded_nominal_shunt_fraction);
        let rounded_values = rounded_matrix.singular_values().unwrap();
        close(rounded_values[0], 2.0, 2.0e-15);
        assert!(rounded_values[1] <= 2.0e-15);
        assert_eq!(effective_rank(&rounded_values, 1.0e-12), 1);
    }

    #[test]
    fn componentwise_error_rejects_small_mna_block_error_hidden_by_large_block() {
        // First block is a 1 Ω load driven by a 1e12 V ideal source:
        // [1 1] [v] = [0]
        // [1 0] [i]   [1e12]
        // A separate 1 Ω/current-source node should solve to 1 mV, but this
        // deliberately perturbed value is 1.1 mV. The old global normwise
        // metric is about 3.3e-17 and would accept it under 1e-12. The
        // componentwise backward error is about 4.76e-2 and must reject it.
        let entries = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 1.0), (2, 2, 1.0)];
        let rhs = [0.0, 1.0e12, 1.0e-3];
        let perturbed_solution = [1.0e12, -1.0e12, 1.1e-3];

        let old_global_eta = 1.0e-4 / (2.0 * 1.0e12 + 1.0e12);
        assert!(old_global_eta < MAX_COMPONENTWISE_BACKWARD_ERROR);

        let error = componentwise_backward_error(3, &entries, &rhs, &perturbed_solution);
        close(error, 1.0e-4 / (1.0e-3 + 1.1e-3), 1.0e-15);
        assert!(error > MAX_COMPONENTWISE_BACKWARD_ERROR);
    }

    #[test]
    fn componentwise_error_handles_zero_denominator_rows() {
        assert_eq!(componentwise_backward_error(1, &[], &[0.0], &[0.0]), 0.0);
    }

    fn residual_tolerances(
        kcl_absolute: f64,
        voltage_absolute: f64,
        relative: f64,
    ) -> MnaResidualTolerances {
        MnaResidualTolerances::new(amps(kcl_absolute), volts(voltage_absolute), relative).unwrap()
    }

    #[test]
    fn residual_diagnostic_reports_exact_zero_rows_and_units() {
        let tolerances = residual_tolerances(0.0, 0.0, 0.0);
        for kind in [
            MnaResidualRowKind::Kcl,
            MnaResidualRowKind::VoltageConstraint,
        ] {
            let assessment =
                evaluate_mna_residuals(&[], &[0.0], &[0.0], &[kind], tolerances).unwrap();
            assert!(assessment.mixed_tolerances_passed);
            assert_eq!(assessment.maximum_componentwise_backward_error, 0.0);
            assert_eq!(assessment.rows.len(), 1);
            assert_eq!(assessment.rows[0].row, 0);
            assert_eq!(assessment.rows[0].kind, kind);
            assert_eq!(assessment.rows[0].residual.get(), 0.0);
            assert_eq!(assessment.rows[0].scale.get(), 0.0);
            assert_eq!(assessment.rows[0].allowed_residual.get(), 0.0);
            assert_eq!(assessment.rows[0].componentwise_backward_error, 0.0);
            assert!(assessment.rows[0].mixed_tolerance_passed);
            match (kind, assessment.rows[0].residual) {
                (MnaResidualRowKind::Kcl, MnaResidualValue::Amps(_))
                | (MnaResidualRowKind::VoltageConstraint, MnaResidualValue::Volts(_)) => {}
                _ => panic!("row residual did not retain its equation unit"),
            }
        }
    }

    #[test]
    fn mixed_voltage_tolerance_does_not_hide_zero_source_eta_failure() {
        // The row is the zero-volt ideal-source constraint `Vsource = 0`. A
        // small nonzero source-node value yields eta=1 because it is both the
        // residual and the entire row scale. The configured 1e-12 V absolute
        // limit is a fixture regression threshold, not a production default.
        let source_node_residual_v = 1.734_723_476e-15;
        let entries = [(0, 0, 1.0)];
        let rhs = [0.0];
        let solution = [source_node_residual_v];
        let kinds = [MnaResidualRowKind::VoltageConstraint];
        let tolerances = residual_tolerances(1.0e-12, 1.0e-12, 1.0e-12);
        let assessment =
            evaluate_mna_residuals(&entries, &rhs, &solution, &kinds, tolerances).unwrap();

        assert_eq!(assessment.maximum_componentwise_backward_error, 1.0);
        assert_eq!(assessment.rows[0].componentwise_backward_error, 1.0);
        assert!(assessment.rows[0].mixed_tolerance_passed);
        assert!(assessment.mixed_tolerances_passed);
        assert_eq!(
            assessment.rows[0].kind,
            MnaResidualRowKind::VoltageConstraint
        );
        assert_eq!(
            assessment.rows[0].residual,
            MnaResidualValue::Volts(volts(-source_node_residual_v))
        );
        close(assessment.rows[0].scale.get(), source_node_residual_v, 0.0);
        assert!(assessment.rows[0].allowed_residual.get() >= 1.0e-12);

        // Tightening only the configured absolute diagnostic makes the mixed
        // result fail, while the original componentwise eta stays exactly 1.
        let strict_tolerances = residual_tolerances(0.0, 0.0, 0.0);
        let strict =
            evaluate_mna_residuals(&entries, &rhs, &solution, &kinds, strict_tolerances).unwrap();
        assert!(!strict.mixed_tolerances_passed);
        assert_eq!(strict.maximum_componentwise_backward_error, 1.0);
        assert_eq!(
            componentwise_backward_error(1, &entries, &rhs, &solution),
            1.0
        );
    }

    #[test]
    fn mixed_tolerance_is_typed_per_row_and_scale_relative() {
        let relative = 1.0e-6;
        let fraction = 4.0e-6;
        let tolerances = residual_tolerances(0.0, 0.0, relative);

        for (kind, scale, expected_kind) in [
            (
                MnaResidualRowKind::VoltageConstraint,
                1.0,
                MnaResidualRowKind::VoltageConstraint,
            ),
            (
                MnaResidualRowKind::VoltageConstraint,
                1_000.0,
                MnaResidualRowKind::VoltageConstraint,
            ),
            (MnaResidualRowKind::Kcl, 1.0e-3, MnaResidualRowKind::Kcl),
            (MnaResidualRowKind::Kcl, 1.0, MnaResidualRowKind::Kcl),
        ] {
            let entries = [(0, 0, 1.0)];
            let rhs = [scale];
            let solution = [scale * (1.0 + fraction)];
            let assessment =
                evaluate_mna_residuals(&entries, &rhs, &solution, &[kind], tolerances).unwrap();
            let row = assessment.rows[0];

            assert_eq!(row.kind, expected_kind);
            assert!(!row.mixed_tolerance_passed);
            assert!(
                (row.componentwise_backward_error - fraction / (2.0 + fraction)).abs() < 1.0e-15
            );
            close(
                row.scale.get(),
                scale * (2.0 + fraction),
                scale.abs() * 1.0e-14,
            );
            close(
                row.allowed_residual.get(),
                scale * (2.0 + fraction) * relative,
                scale.abs() * relative * 1.0e-14,
            );
            assert!(
                row.residual.get().is_sign_negative(),
                "residual convention is b - A*x"
            );
            match (kind, row.residual) {
                (MnaResidualRowKind::Kcl, MnaResidualValue::Amps(_))
                | (MnaResidualRowKind::VoltageConstraint, MnaResidualValue::Volts(_)) => {}
                _ => panic!("residual metric has the wrong physical unit"),
            }
        }
    }

    #[test]
    fn mixed_absolute_term_changes_only_its_typed_row_result() {
        let entries = [(0, 0, 1.0), (1, 1, 1.0)];
        let rhs = [1.0e-3, 1.0];
        let solution = [1.0e-3 + 1.0e-9, 1.0 + 1.0e-9];
        let kinds = [
            MnaResidualRowKind::Kcl,
            MnaResidualRowKind::VoltageConstraint,
        ];
        let strict = residual_tolerances(0.0, 0.0, 0.0);
        let relaxed_kcl = residual_tolerances(2.0e-9, 0.0, 0.0);
        let strict_assessment =
            evaluate_mna_residuals(&entries, &rhs, &solution, &kinds, strict).unwrap();
        let relaxed_assessment =
            evaluate_mna_residuals(&entries, &rhs, &solution, &kinds, relaxed_kcl).unwrap();

        assert!(!strict_assessment.mixed_tolerances_passed);
        assert!(relaxed_assessment.rows[0].mixed_tolerance_passed);
        assert!(!relaxed_assessment.rows[1].mixed_tolerance_passed);
        assert_eq!(
            strict_assessment.maximum_componentwise_backward_error,
            relaxed_assessment.maximum_componentwise_backward_error
        );
        assert_eq!(
            strict_assessment.rows[0].componentwise_backward_error,
            relaxed_assessment.rows[0].componentwise_backward_error
        );
        assert_eq!(
            strict_assessment.rows[1].componentwise_backward_error,
            relaxed_assessment.rows[1].componentwise_backward_error
        );
        assert_eq!(relaxed_assessment.rows[0].kind, MnaResidualRowKind::Kcl);
        assert!(matches!(
            relaxed_assessment.rows[0].residual,
            MnaResidualValue::Amps(_)
        ));
        assert_eq!(
            relaxed_assessment.rows[1].kind,
            MnaResidualRowKind::VoltageConstraint
        );
        assert!(matches!(
            relaxed_assessment.rows[1].residual,
            MnaResidualValue::Volts(_)
        ));
    }

    #[test]
    fn residual_diagnostic_rejects_invalid_dimensions_tolerances_and_inputs() {
        let valid = residual_tolerances(0.0, 0.0, 0.0);
        assert!(matches!(
            evaluate_mna_residuals(&[], &[0.0], &[], &[MnaResidualRowKind::Kcl], valid),
            Err(MnaResidualDiagnosticError::DimensionMismatch {
                input: "solution",
                ..
            })
        ));
        assert!(matches!(
            evaluate_mna_residuals(&[], &[0.0], &[0.0], &[], valid),
            Err(MnaResidualDiagnosticError::DimensionMismatch {
                input: "row-kind",
                ..
            })
        ));
        assert!(matches!(
            evaluate_mna_residuals(
                &[(1, 0, 1.0)],
                &[0.0],
                &[0.0],
                &[MnaResidualRowKind::Kcl],
                valid
            ),
            Err(MnaResidualDiagnosticError::EntryOutOfBounds { .. })
        ));
        assert!(matches!(
            evaluate_mna_residuals(
                &[(0, 0, f64::NAN)],
                &[0.0],
                &[0.0],
                &[MnaResidualRowKind::Kcl],
                valid
            ),
            Err(MnaResidualDiagnosticError::NonFiniteInput {
                input: "matrix entry",
                ..
            })
        ));
        assert!(matches!(
            evaluate_mna_residuals(
                &[],
                &[f64::INFINITY],
                &[0.0],
                &[MnaResidualRowKind::Kcl],
                valid
            ),
            Err(MnaResidualDiagnosticError::NonFiniteInput {
                input: "right-hand side",
                ..
            })
        ));
        assert!(matches!(
            evaluate_mna_residuals(&[], &[0.0], &[f64::NAN], &[MnaResidualRowKind::Kcl], valid),
            Err(MnaResidualDiagnosticError::NonFiniteInput {
                input: "solution",
                ..
            })
        ));
        for (amps_abs, volts_abs, relative) in [
            (-1.0, 0.0, 0.0),
            (0.0, -1.0, 0.0),
            (0.0, 0.0, -1.0),
            (0.0, 0.0, f64::NAN),
            (0.0, 0.0, f64::INFINITY),
            (0.0, 0.0, 1.0 + f64::EPSILON),
        ] {
            assert!(matches!(
                MnaResidualTolerances::new(amps(amps_abs), volts(volts_abs), relative),
                Err(MnaResidualDiagnosticError::InvalidTolerance { .. })
            ));
        }
    }

    #[test]
    fn residual_diagnostic_rejects_overflowed_intermediate_and_bound_arithmetic() {
        let unit_tolerances = residual_tolerances(0.0, 0.0, 0.0);
        for (entries, rhs, solution, operation) in [
            (
                vec![(0, 0, f64::MAX)],
                vec![0.0],
                vec![2.0],
                "matrix product",
            ),
            (
                vec![(0, 0, f64::MAX), (0, 0, f64::MAX)],
                vec![0.0],
                vec![1.0],
                "row product accumulation",
            ),
            (
                vec![(0, 0, -f64::MAX)],
                vec![f64::MAX],
                vec![1.0],
                "residual and scale",
            ),
            (
                vec![(0, 0, f64::MAX)],
                vec![f64::MAX],
                vec![1.0],
                "residual and scale",
            ),
        ] {
            let error = evaluate_mna_residuals(
                &entries,
                &rhs,
                &solution,
                &[MnaResidualRowKind::VoltageConstraint],
                unit_tolerances,
            )
            .unwrap_err();
            assert!(matches!(
                error,
                MnaResidualDiagnosticError::NonFiniteArithmetic {
                    operation: found,
                    ..
                } if found == operation
            ));
        }

        let bound_overflow = evaluate_mna_residuals(
            &[],
            &[f64::MAX],
            &[0.0],
            &[MnaResidualRowKind::VoltageConstraint],
            residual_tolerances(0.0, f64::MAX, 1.0),
        );
        assert!(matches!(
            bound_overflow,
            Err(MnaResidualDiagnosticError::NonFiniteArithmetic {
                operation: "absolute-plus-relative bound",
                ..
            })
        ));
    }

    #[test]
    fn validates_duplicate_nodes_unknown_nodes_and_resistance_domain() {
        let mut circuit = Circuit::new();
        let node = circuit.add_node("n").unwrap();
        assert_eq!(
            circuit.add_node("n"),
            Err(CircuitError::DuplicateNode(node.clone()))
        );
        assert!(matches!(
            NodeId::new("gnd"),
            Err(CircuitError::InvalidNodeName(_))
        ));
        assert!(matches!(
            circuit.add_resistor("Rbad", node.clone(), NodeId::ground(), ohms(0.0)),
            Err(CircuitError::InvalidResistance { .. })
        ));
        assert!(matches!(
            circuit.add_resistor("Rnegative", node.clone(), NodeId::ground(), ohms(-1.0)),
            Err(CircuitError::InvalidResistance { .. })
        ));
        assert!(matches!(
            circuit.add_resistor(
                "Runknown",
                NodeId::new("missing").unwrap(),
                NodeId::ground(),
                ohms(1.0)
            ),
            Err(CircuitError::UnknownNode(_))
        ));
    }
}
