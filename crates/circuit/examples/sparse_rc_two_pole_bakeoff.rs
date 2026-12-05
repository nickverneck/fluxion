//! Compare sparse solves over repeated right-hand sides for a two-mode RC ladder.
//!
//! This example-only fixture is a lumped, linear, fixed-temperature RC network,
//! not a production circuit transient model. It uses a 12 mA Norton source
//! injecting current into node 1, a 1 kΩ resistor from node 1 to ground, a 1 kΩ
//! resistor between nodes 1 and 2, and a 1 µF capacitor from each node to
//! ground. Capacitor currents use the backward-Euler companion `C/dt`; initial
//! capacitor voltages are zero. Node voltages are unknowns and KCL currents are
//! positive into each node from the source or prior-step capacitor history.
//!
//! At `dt = 1 ms`, dividing the SI KCL matrix by 1 mS gives
//! `[[3, -1], [-1, 2]]`. Its repeated-step state update has two distinct
//! backward-Euler decay multipliers `(5 ± sqrt(5))/10`. An exact integer
//! recurrence supplies independent rational discrete-time references. The
//! continuous two-mode response is computed separately, so solver error is not
//! conflated with backward-Euler truncation error.

use std::io::{self, Write};

use faer::col::Col;
use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use rsparse::data::Sprs;

const RESISTOR_TO_GROUND_OHM: f64 = 1_000.0;
const RESISTOR_BETWEEN_NODES_OHM: f64 = 1_000.0;
const CAPACITANCE_F: f64 = 1.0e-6;
const SOURCE_CURRENT_A: f64 = 12.0e-3;
const TIME_STEP_S: f64 = 1.0e-3;
const STEPS: usize = 40;
const BACKWARD_ERROR_LIMIT: f64 = 1.0e-12;
const MAX_DISCRETE_VOLTAGE_ERROR_V: f64 = 1.0e-11;
const FAER_NAME: &str = "faer-0.24.4";
const RSPARSE_NAME: &str = "rsparse-1.2.1";

#[derive(Clone, Debug, PartialEq)]
struct CscMatrix {
    dimension: usize,
    column_pointers: Vec<usize>,
    row_indices: Vec<usize>,
    values: Vec<f64>,
}

#[derive(Clone, Copy, Debug)]
struct RowError {
    eta: f64,
    maximum_row: usize,
    maximum_absolute_residual_a: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct RunSummary {
    max_componentwise_backward_error: f64,
    max_discrete_voltage_error_v: f64,
    max_be_truncation_error_v: f64,
}

fn fixture() -> Result<CscMatrix, String> {
    if !RESISTOR_TO_GROUND_OHM.is_finite()
        || RESISTOR_TO_GROUND_OHM <= 0.0
        || !RESISTOR_BETWEEN_NODES_OHM.is_finite()
        || RESISTOR_BETWEEN_NODES_OHM <= 0.0
        || !CAPACITANCE_F.is_finite()
        || CAPACITANCE_F <= 0.0
        || !TIME_STEP_S.is_finite()
        || TIME_STEP_S <= 0.0
        || !SOURCE_CURRENT_A.is_finite()
        || SOURCE_CURRENT_A < 0.0
    {
        return Err("RC fixture parameters must be finite and in their physical domains".into());
    }

    let source_conductance_s = 1.0 / RESISTOR_TO_GROUND_OHM;
    let coupling_conductance_s = 1.0 / RESISTOR_BETWEEN_NODES_OHM;
    let capacitor_conductance_s = CAPACITANCE_F / TIME_STEP_S;
    let matrix = CscMatrix {
        dimension: 2,
        column_pointers: vec![0, 2, 4],
        row_indices: vec![0, 1, 0, 1],
        // CSC columns, SI units of siemens. Row 0 is node 1 KCL; row 1 is
        // node 2 KCL. Each capacitor is to ground.
        values: vec![
            source_conductance_s + coupling_conductance_s + capacitor_conductance_s,
            -coupling_conductance_s,
            -coupling_conductance_s,
            coupling_conductance_s + capacitor_conductance_s,
        ],
    };
    if matrix.values.iter().any(|value| !value.is_finite()) {
        return Err("backward-Euler RC matrix contains a non-finite coefficient".into());
    }
    validate_csc(&matrix)?;
    Ok(matrix)
}

fn step_rhs(previous_voltage_v: [f64; 2]) -> Result<[f64; 2], String> {
    if previous_voltage_v.iter().any(|value| !value.is_finite()) {
        return Err("previous capacitor voltages must be finite".into());
    }
    let capacitor_conductance_s = CAPACITANCE_F / TIME_STEP_S;
    let rhs = [
        SOURCE_CURRENT_A + capacitor_conductance_s * previous_voltage_v[0],
        capacitor_conductance_s * previous_voltage_v[1],
    ];
    if rhs.iter().any(|value| !value.is_finite()) {
        return Err("backward-Euler RC right-hand side is non-finite".into());
    }
    Ok(rhs)
}

/// Exact discrete BE voltages using a checked integer recurrence.
///
/// Normalize conductance by 1 mS and current by 1 mA. The KCL matrix becomes
/// `A = [[3,-1],[-1,2]]`; its inverse is `B/5` where
/// `B = [[2,1],[1,3]]`. With `v_0 = 0` and source vector `[12,0]` mA,
/// `v_n = B(v_(n-1)+[12,0])/5`. Thus `v_n = N_n/5^n` with integer `N_n`.
fn exact_discrete_references(steps: usize) -> Result<Vec<[f64; 2]>, String> {
    if steps == 0 || steps > STEPS {
        return Err(format!("reference step count must be in 1..={STEPS}"));
    }
    let mut numerator = [0_i128; 2];
    let mut denominator = 1_i128;
    let mut references = Vec::with_capacity(steps);

    for _step in 1..=steps {
        let source_history = 12_i128
            .checked_mul(denominator)
            .ok_or_else(|| "integer source-history reference overflowed".to_owned())?;
        let shifted_node_1 = numerator[0]
            .checked_add(source_history)
            .ok_or_else(|| "integer node-1 reference overflowed".to_owned())?;
        let next_node_1 = shifted_node_1
            .checked_mul(2)
            .and_then(|value| value.checked_add(numerator[1]))
            .ok_or_else(|| "integer node-1 reference overflowed".to_owned())?;
        let next_node_2 = shifted_node_1
            .checked_add(
                numerator[1]
                    .checked_mul(3)
                    .ok_or_else(|| "integer node-2 reference overflowed".to_owned())?,
            )
            .ok_or_else(|| "integer node-2 reference overflowed".to_owned())?;
        denominator = denominator
            .checked_mul(5)
            .ok_or_else(|| "integer reference denominator overflowed".to_owned())?;
        numerator = [next_node_1, next_node_2];

        let reference = [
            numerator[0] as f64 / denominator as f64,
            numerator[1] as f64 / denominator as f64,
        ];
        if reference.iter().any(|value| !value.is_finite()) {
            return Err("exact discrete reference conversion is non-finite".into());
        }
        references.push(reference);
    }
    Ok(references)
}

/// Exact continuous solution for the same lumped linear network, in volts.
///
/// The normalized conductance matrix is `H = [[2,-1],[-1,1]]` mS and
/// `C = 1 µF I`, so modal rates are `1000 * (3 ± sqrt(5))/2 s^-1`.
fn continuous_reference(time_s: f64) -> Result<[f64; 2], String> {
    if !time_s.is_finite() || time_s < 0.0 {
        return Err("continuous reference time must be finite and nonnegative".into());
    }
    let root_five = 5.0_f64.sqrt();
    let lambda_slow = (3.0 - root_five) / 2.0;
    let lambda_fast = (3.0 + root_five) / 2.0;
    let denominator = lambda_slow - lambda_fast;
    let decay_slow = (-1_000.0 * lambda_slow * time_s).exp();
    let decay_fast = (-1_000.0 * lambda_fast * time_s).exp();

    // Decompose the initial error [12,12] V by the matrix projectors
    // (H-lambda_fast*I)/(lambda_slow-lambda_fast) and its complement.
    let slow_initial = [
        SOURCE_CURRENT_A * 1_000.0 * (1.0 - lambda_fast) / denominator,
        -SOURCE_CURRENT_A * 1_000.0 * lambda_fast / denominator,
    ];
    let fast_initial = [
        SOURCE_CURRENT_A * 1_000.0 - slow_initial[0],
        SOURCE_CURRENT_A * 1_000.0 - slow_initial[1],
    ];
    let decaying_error = [
        slow_initial[0] * decay_slow + fast_initial[0] * decay_fast,
        slow_initial[1] * decay_slow + fast_initial[1] * decay_fast,
    ];
    let steady_state_v = SOURCE_CURRENT_A * RESISTOR_TO_GROUND_OHM;
    let voltage = [
        steady_state_v - decaying_error[0],
        steady_state_v - decaying_error[1],
    ];
    if voltage.iter().any(|value| !value.is_finite()) {
        return Err("continuous RC reference is non-finite".into());
    }
    Ok(voltage)
}

fn validate_csc(matrix: &CscMatrix) -> Result<(), String> {
    if matrix.dimension == 0
        || matrix.column_pointers.len() != matrix.dimension + 1
        || matrix.row_indices.len() != matrix.values.len()
        || matrix.column_pointers.first() != Some(&0)
        || matrix.column_pointers.last().copied() != Some(matrix.values.len())
    {
        return Err("malformed CSC dimensions or pointers".into());
    }
    if matrix.values.iter().any(|value| !value.is_finite()) {
        return Err("CSC matrix contains a non-finite coefficient".into());
    }
    for column in 0..matrix.dimension {
        let start = matrix.column_pointers[column];
        let end = matrix.column_pointers[column + 1];
        if start > end || end > matrix.values.len() {
            return Err("CSC pointers are not nondecreasing".into());
        }
        let rows = &matrix.row_indices[start..end];
        if rows.iter().any(|&row| row >= matrix.dimension)
            || rows.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err("CSC row indices must be in range and strictly increasing".into());
        }
    }
    Ok(())
}

fn faer_matrix(matrix: &CscMatrix) -> Result<SparseColMat<usize, f64>, String> {
    let mut triplets = Vec::with_capacity(matrix.values.len());
    for column in 0..matrix.dimension {
        for index in matrix.column_pointers[column]..matrix.column_pointers[column + 1] {
            triplets.push(Triplet::new(
                matrix.row_indices[index],
                column,
                matrix.values[index],
            ));
        }
    }
    SparseColMat::try_new_from_triplets(matrix.dimension, matrix.dimension, &triplets)
        .map_err(|error| error.to_string())
}

fn rsparse_matrix(matrix: &CscMatrix) -> Result<Sprs<f64>, String> {
    let pointers = matrix
        .column_pointers
        .iter()
        .map(|&pointer| isize::try_from(pointer).map_err(|_| "fixture exceeds rsparse index range"))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Sprs {
        nzmax: matrix.values.len(),
        m: matrix.dimension,
        n: matrix.dimension,
        p: pointers,
        i: matrix.row_indices.clone(),
        x: matrix.values.clone(),
    })
}

fn componentwise_backward_error(
    matrix: &CscMatrix,
    rhs: [f64; 2],
    solution: [f64; 2],
) -> Result<RowError, String> {
    if rhs.iter().any(|value| !value.is_finite()) || solution.iter().any(|value| !value.is_finite())
    {
        return Err("MNA row diagnostic received a non-finite vector".into());
    }
    let mut product = [0.0; 2];
    let mut magnitude = [0.0; 2];
    for (column, &unknown) in solution.iter().enumerate() {
        for index in matrix.column_pointers[column]..matrix.column_pointers[column + 1] {
            let row = matrix.row_indices[index];
            let term = matrix.values[index] * unknown;
            product[row] += term;
            magnitude[row] += term.abs();
        }
    }

    let mut maximum_eta = 0.0_f64;
    let mut maximum_row = 0;
    let mut maximum_absolute_residual_a = 0.0_f64;
    for row in 0..matrix.dimension {
        let residual = rhs[row] - product[row];
        let scale = rhs[row].abs() + magnitude[row];
        if !residual.is_finite() || !scale.is_finite() {
            return Err(format!("non-finite residual arithmetic in KCL row {row}"));
        }
        maximum_absolute_residual_a = maximum_absolute_residual_a.max(residual.abs());
        let eta = if scale == 0.0 {
            if residual != 0.0 {
                return Err(format!("nonzero residual with zero scale in row {row}"));
            }
            0.0
        } else {
            residual.abs() / scale
        };
        if !eta.is_finite() {
            return Err(format!(
                "non-finite componentwise backward error in row {row}"
            ));
        }
        if eta > maximum_eta {
            maximum_eta = eta;
            maximum_row = row;
        }
    }
    Ok(RowError {
        eta: maximum_eta,
        maximum_row,
        maximum_absolute_residual_a,
    })
}

fn validate_step(
    matrix: &CscMatrix,
    step: usize,
    time_s: f64,
    rhs: [f64; 2],
    solution: [f64; 2],
    discrete_reference_v: [f64; 2],
    summary: &mut RunSummary,
) -> Result<(), String> {
    let row_error = componentwise_backward_error(matrix, rhs, solution)?;
    let solver_error_v = (solution[0] - discrete_reference_v[0])
        .abs()
        .max((solution[1] - discrete_reference_v[1]).abs());
    let continuous = continuous_reference(time_s)?;
    let truncation_error_v = (discrete_reference_v[0] - continuous[0])
        .abs()
        .max((discrete_reference_v[1] - continuous[1]).abs());
    if !solver_error_v.is_finite() || !truncation_error_v.is_finite() {
        return Err(format!("non-finite accuracy metric at step {step}"));
    }

    summary.max_componentwise_backward_error =
        summary.max_componentwise_backward_error.max(row_error.eta);
    summary.max_discrete_voltage_error_v = summary.max_discrete_voltage_error_v.max(solver_error_v);
    summary.max_be_truncation_error_v = summary.max_be_truncation_error_v.max(truncation_error_v);

    if row_error.eta > BACKWARD_ERROR_LIMIT {
        return Err(format!(
            "step {step} componentwise backward error {:e} in KCL row {} exceeds {:e} (absolute residual {:e} A)",
            row_error.eta,
            row_error.maximum_row,
            BACKWARD_ERROR_LIMIT,
            row_error.maximum_absolute_residual_a,
        ));
    }
    if solver_error_v > MAX_DISCRETE_VOLTAGE_ERROR_V {
        return Err(format!(
            "step {step} voltage error {:e} V against exact discrete BE reference exceeds {:e} V",
            solver_error_v, MAX_DISCRETE_VOLTAGE_ERROR_V
        ));
    }
    Ok(())
}

fn run_faer(matrix: &CscMatrix, references: &[[f64; 2]]) -> Result<RunSummary, String> {
    let sparse = faer_matrix(matrix)?;
    let factorization = sparse.sp_lu().map_err(|error| format!("{error:?}"))?;
    let mut summary = RunSummary::default();
    let mut previous_voltage = [0.0; 2];

    for (index, &reference) in references.iter().enumerate() {
        let step = index + 1;
        let rhs = step_rhs(previous_voltage)?;
        let rhs_col = Col::from_fn(2, |row| rhs[row]);
        let solved = factorization.solve(&rhs_col);
        let solution = [solved[0], solved[1]];
        validate_step(
            matrix,
            step,
            step as f64 * TIME_STEP_S,
            rhs,
            solution,
            reference,
            &mut summary,
        )?;
        previous_voltage = solution;
    }
    Ok(summary)
}

fn run_rsparse(matrix: &CscMatrix, references: &[[f64; 2]]) -> Result<RunSummary, String> {
    let sparse = rsparse_matrix(matrix)?;
    let mut summary = RunSummary::default();
    let mut previous_voltage = [0.0; 2];

    for (index, &reference) in references.iter().enumerate() {
        let step = index + 1;
        let rhs = step_rhs(previous_voltage)?;
        let mut solution = rhs;
        // rsparse::lusol factors this same fixed CSC matrix for each RHS; the
        // exercise checks repeated-solve stability, not factorization timing.
        rsparse::lusol(&sparse, &mut solution, 1, 1.0e-6).map_err(|error| error.to_string())?;
        validate_step(
            matrix,
            step,
            step as f64 * TIME_STEP_S,
            rhs,
            solution,
            reference,
            &mut summary,
        )?;
        previous_voltage = solution;
    }
    Ok(summary)
}

fn run(mut output: impl Write) -> Result<(), String> {
    writeln!(
        output,
        "backend,steps,dt_s,final_time_s,max_componentwise_backward_error,max_discrete_voltage_error_v,max_be_truncation_error_v,status"
    )
    .map_err(|error| error.to_string())?;
    let matrix = fixture()?;
    let references = exact_discrete_references(STEPS)?;
    let patterns_before = matrix.clone();
    for (backend, summary) in [
        (FAER_NAME, run_faer(&matrix, &references)?),
        (RSPARSE_NAME, run_rsparse(&matrix, &references)?),
    ] {
        let status = if summary.max_componentwise_backward_error <= BACKWARD_ERROR_LIMIT
            && summary.max_discrete_voltage_error_v <= MAX_DISCRETE_VOLTAGE_ERROR_V
        {
            "PASS"
        } else {
            "FAIL"
        };
        writeln!(
            output,
            "{backend},{STEPS},{TIME_STEP_S:.9e},{:.9e},{:.9e},{:.9e},{:.9e},{status}",
            STEPS as f64 * TIME_STEP_S,
            summary.max_componentwise_backward_error,
            summary.max_discrete_voltage_error_v,
            summary.max_be_truncation_error_v,
        )
        .map_err(|error| error.to_string())?;
        if status != "PASS" {
            return Err(format!(
                "{backend} failed the discrete-reference or backward-error gate"
            ));
        }
    }
    if matrix != patterns_before {
        return Err("repeated RHS exercise changed the fixed CSC matrix".into());
    }
    Ok(())
}

fn main() {
    if let Err(error) = run(io::stdout().lock()) {
        eprintln!("sparse two-pole RC bakeoff failed: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_rational_reference_matches_first_backward_euler_steps() {
        let references = exact_discrete_references(3).unwrap();
        let expected = [[4.8, 2.4], [7.2, 4.8], [8.64, 6.72]];
        for (actual, expected) in references.into_iter().zip(expected) {
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn sparse_backends_match_two_mode_discrete_reference_over_repeated_rhs() {
        let matrix = fixture().unwrap();
        let references = exact_discrete_references(STEPS).unwrap();
        assert_eq!(matrix.dimension, 2);
        assert_eq!(matrix.column_pointers, [0, 2, 4]);
        assert_eq!(matrix.row_indices, [0, 1, 0, 1]);
        let initial_pattern = matrix.clone();
        for (backend, result) in [
            (FAER_NAME, run_faer(&matrix, &references)),
            (RSPARSE_NAME, run_rsparse(&matrix, &references)),
        ] {
            let summary = result.unwrap_or_else(|error| panic!("{backend}: {error}"));
            assert!(
                summary.max_componentwise_backward_error <= BACKWARD_ERROR_LIMIT,
                "{backend}: eta={:e}",
                summary.max_componentwise_backward_error
            );
            assert!(
                summary.max_discrete_voltage_error_v <= MAX_DISCRETE_VOLTAGE_ERROR_V,
                "{backend}: discrete error={:e} V",
                summary.max_discrete_voltage_error_v
            );
            assert!(
                summary.max_be_truncation_error_v > 1.0e-3,
                "BE truncation remains a separate visible metric"
            );
            assert!(summary.max_discrete_voltage_error_v < summary.max_be_truncation_error_v);
        }
        assert_eq!(
            matrix, initial_pattern,
            "the repeated RHS matrix is invariant"
        );
    }

    #[test]
    fn continuous_reference_has_two_distinct_modes_and_correct_limits() {
        assert_eq!(continuous_reference(0.0).unwrap(), [0.0, 0.0]);
        let final_state = continuous_reference(STEPS as f64 * TIME_STEP_S).unwrap();
        assert!(final_state[0] < 12.0 && final_state[1] < 12.0);
        assert!(final_state[0] > final_state[1]);
        let root_five = 5.0_f64.sqrt();
        let slow = (3.0 - root_five) / 2.0;
        let fast = (3.0 + root_five) / 2.0;
        assert!(slow > 0.0 && fast > slow);
        let be_slow = (5.0 + root_five) / 10.0;
        let be_fast = (5.0 - root_five) / 10.0;
        assert!(be_slow > be_fast && be_fast > 0.0);
    }

    #[test]
    fn rejects_invalid_reference_time_and_non_finite_residual_inputs() {
        assert!(exact_discrete_references(0).is_err());
        assert!(exact_discrete_references(STEPS + 1).is_err());
        assert!(continuous_reference(f64::NAN).is_err());
        assert!(continuous_reference(-1.0).is_err());
        let matrix = fixture().unwrap();
        assert!(componentwise_backward_error(&matrix, [f64::NAN, 0.0], [0.0, 0.0]).is_err());
        assert!(componentwise_backward_error(&matrix, [0.0, 0.0], [f64::INFINITY, 0.0]).is_err());
    }

    #[test]
    fn csv_output_keeps_solver_and_time_discretization_errors_separate() {
        let mut output = Vec::new();
        run(&mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(output.starts_with("backend,steps,dt_s,final_time_s"));
        assert!(output.contains(FAER_NAME));
        assert!(output.contains(RSPARSE_NAME));
        assert!(output.contains("max_componentwise_backward_error"));
        assert!(output.contains("max_discrete_voltage_error_v"));
        assert!(output.contains("max_be_truncation_error_v"));
        assert_eq!(output.lines().count(), 3);
        assert_eq!(
            output
                .lines()
                .filter(|line| line.ends_with(",PASS"))
                .count(),
            2
        );
    }
}
