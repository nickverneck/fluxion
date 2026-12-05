//! Compare faer and rsparse over repeated right-hand sides for one series RLC
//! backward-Euler trajectory.
//!
//! This example-only fixture is a lumped linear RLC network, not a production
//! transient model. It uses a 1 V ideal source, a 1 ohm resistor, a 1 H
//! inductor, a 1 F capacitor, a 1 s step, and zero initial inductor current
//! and capacitor voltage. Inductor current flows from the resistor/inductor
//! junction toward the inductor/capacitor junction; capacitor current flows
//! from that junction to ground. The ideal-source branch current is positive
//! from its positive terminal to ground and is therefore negative while the
//! source supplies the load.
//!
//! The matrix is held fixed while capacitor-voltage and inductor-current
//! history terms update the right-hand side. A checked-i128 rational recurrence
//! supplies an independent exact discrete backward-Euler reference. The
//! continuous underdamped RLC response is reported separately as time-step
//! truncation, not solver error.

use std::io::{self, Write};

use faer::col::Col;
use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use rsparse::data::Sprs;

const SOURCE_VOLTAGE_V: f64 = 1.0;
const RESISTANCE_OHM: f64 = 1.0;
const INDUCTANCE_H: f64 = 1.0;
const CAPACITANCE_F: f64 = 1.0;
const TIME_STEP_S: f64 = 1.0;
const STEPS: usize = 40;
const BACKWARD_ERROR_LIMIT: f64 = 1.0e-12;
const MAX_DISCRETE_VOLTAGE_ERROR_V: f64 = 1.0e-12;
const MAX_DISCRETE_CURRENT_ERROR_A: f64 = 1.0e-12;
const FAER_NAME: &str = "faer-0.24.4";
const RSPARSE_NAME: &str = "rsparse-1.2.1";

const DIMENSION: usize = 5;
const ROW_COUNT: usize = 5;
const COLUMN_POINTERS: [usize; DIMENSION + 1] = [0, 3, 6, 8, 11, 12];
const ROW_INDICES: [usize; 12] = [0, 1, 4, 0, 1, 3, 2, 3, 1, 2, 3, 0];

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
}

#[derive(Clone, Copy, Debug, Default)]
struct RunSummary {
    max_componentwise_backward_error: f64,
    max_discrete_voltage_error_v: f64,
    max_discrete_current_error_a: f64,
    max_be_truncation_error_v: f64,
    max_be_truncation_error_a: f64,
}

fn fixture() -> Result<CscMatrix, String> {
    if !SOURCE_VOLTAGE_V.is_finite()
        || SOURCE_VOLTAGE_V <= 0.0
        || !RESISTANCE_OHM.is_finite()
        || RESISTANCE_OHM <= 0.0
        || !INDUCTANCE_H.is_finite()
        || INDUCTANCE_H <= 0.0
        || !CAPACITANCE_F.is_finite()
        || CAPACITANCE_F <= 0.0
        || !TIME_STEP_S.is_finite()
        || TIME_STEP_S <= 0.0
    {
        return Err("series RLC parameters must be finite and in their physical domains".into());
    }

    let conductance_s = 1.0 / RESISTANCE_OHM;
    let capacitor_companion_s = CAPACITANCE_F / TIME_STEP_S;
    let inductor_companion_ohm = INDUCTANCE_H / TIME_STEP_S;
    let matrix = CscMatrix {
        dimension: DIMENSION,
        column_pointers: COLUMN_POINTERS.to_vec(),
        row_indices: ROW_INDICES.to_vec(),
        // Unknown order is [Vsource, V_RL, V_LC, I_L, I_source].
        // Rows 0..2 are KCL in A, row 3 is the inductor equation in V,
        // and row 4 is the ideal-source constraint in V.
        values: vec![
            conductance_s,
            -conductance_s,
            1.0,
            -conductance_s,
            conductance_s,
            1.0,
            capacitor_companion_s,
            -1.0,
            1.0,
            -1.0,
            -inductor_companion_ohm,
            1.0,
        ],
    };
    if matrix.values.iter().any(|value| !value.is_finite()) {
        return Err("backward-Euler RLC matrix contains a non-finite coefficient".into());
    }
    validate_csc(&matrix)?;
    Ok(matrix)
}

/// Builds the five-row original-SI MNA right-hand side for one BE step.
/// State order is `[inductor_current_A, capacitor_voltage_V]`.
fn step_rhs(previous_state: [f64; 2]) -> Result<[f64; ROW_COUNT], String> {
    if previous_state.iter().any(|value| !value.is_finite()) {
        return Err("previous inductor current and capacitor voltage must be finite".into());
    }
    let capacitor_companion_s = CAPACITANCE_F / TIME_STEP_S;
    let inductor_companion_ohm = INDUCTANCE_H / TIME_STEP_S;
    let rhs = [
        0.0,
        0.0,
        capacitor_companion_s * previous_state[1],
        -inductor_companion_ohm * previous_state[0],
        SOURCE_VOLTAGE_V,
    ];
    if rhs.iter().any(|value| !value.is_finite()) {
        return Err("backward-Euler RLC right-hand side is non-finite".into());
    }
    Ok(rhs)
}

/// Exact discrete BE current and capacitor-voltage states from checked i128
/// arithmetic. For this 1 V/1 ohm/1 H/1 F/1 s fixture,
/// `i_n = (1 + i_(n-1) - v_(n-1))/3` and `v_n = v_(n-1) + i_n`.
/// Starting from zero, write both states over a shared denominator `3^n`.
fn exact_discrete_references(steps: usize) -> Result<Vec<[f64; 2]>, String> {
    if steps == 0 || steps > STEPS {
        return Err(format!("reference step count must be in 1..={STEPS}"));
    }

    let mut current_numerator = 0_i128;
    let mut voltage_numerator = 0_i128;
    let mut denominator = 1_i128;
    let mut references = Vec::with_capacity(steps);

    for _step in 1..=steps {
        let next_current_numerator = denominator
            .checked_add(current_numerator)
            .and_then(|value| value.checked_sub(voltage_numerator))
            .ok_or_else(|| "integer RLC current reference overflowed".to_owned())?;
        let next_voltage_numerator = denominator
            .checked_add(current_numerator)
            .and_then(|value| {
                voltage_numerator
                    .checked_mul(2)
                    .and_then(|twice_voltage| value.checked_add(twice_voltage))
            })
            .ok_or_else(|| "integer RLC voltage reference overflowed".to_owned())?;
        let next_denominator = denominator
            .checked_mul(3)
            .ok_or_else(|| "integer RLC reference denominator overflowed".to_owned())?;

        current_numerator = next_current_numerator;
        voltage_numerator = next_voltage_numerator;
        denominator = next_denominator;
        let state = [
            current_numerator as f64 / denominator as f64,
            voltage_numerator as f64 / denominator as f64,
        ];
        if state.iter().any(|value| !value.is_finite()) {
            return Err("exact discrete RLC reference conversion is non-finite".into());
        }
        references.push(state);
    }
    Ok(references)
}

/// Continuous state `[inductor_current_A, capacitor_voltage_V]` for the same
/// ideal series RLC circuit driven by a source step at t=0.
fn continuous_reference(time_s: f64) -> Result<[f64; 2], String> {
    if !time_s.is_finite() || time_s < 0.0 {
        return Err("continuous RLC reference time must be finite and nonnegative".into());
    }
    let damping_rate = RESISTANCE_OHM / (2.0 * INDUCTANCE_H);
    let natural_frequency_squared = 1.0 / (INDUCTANCE_H * CAPACITANCE_F);
    let damped_frequency_squared = natural_frequency_squared - damping_rate * damping_rate;
    if !damped_frequency_squared.is_finite() || damped_frequency_squared <= 0.0 {
        return Err("continuous RLC fixture is not underdamped".into());
    }
    let damped_frequency = damped_frequency_squared.sqrt();
    let decay = (-damping_rate * time_s).exp();
    let phase = damped_frequency * time_s;
    let current_a = (SOURCE_VOLTAGE_V / (INDUCTANCE_H * damped_frequency)) * decay * phase.sin();
    let voltage_v = SOURCE_VOLTAGE_V
        * (1.0 - decay * (phase.cos() + damping_rate / damped_frequency * phase.sin()));
    let state = [current_a, voltage_v];
    if state.iter().any(|value| !value.is_finite()) {
        return Err("continuous RLC reference is non-finite".into());
    }
    Ok(state)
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
    rhs: &[f64; ROW_COUNT],
    solution: &[f64; DIMENSION],
) -> Result<RowError, String> {
    if rhs.iter().any(|value| !value.is_finite()) || solution.iter().any(|value| !value.is_finite())
    {
        return Err("MNA row diagnostic received a non-finite vector".into());
    }
    let mut product = [0.0; ROW_COUNT];
    let mut magnitude = [0.0; ROW_COUNT];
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
    for row in 0..ROW_COUNT {
        let residual = rhs[row] - product[row];
        let scale = rhs[row].abs() + magnitude[row];
        if !residual.is_finite() || !scale.is_finite() {
            return Err(format!("non-finite residual arithmetic in MNA row {row}"));
        }
        let eta = if scale == 0.0 {
            if residual != 0.0 {
                return Err(format!("nonzero residual with zero scale in MNA row {row}"));
            }
            0.0
        } else {
            residual.abs() / scale
        };
        if !eta.is_finite() {
            return Err(format!("non-finite componentwise error in MNA row {row}"));
        }
        if eta > maximum_eta {
            maximum_eta = eta;
            maximum_row = row;
        }
    }
    Ok(RowError {
        eta: maximum_eta,
        maximum_row,
    })
}

fn validate_step(
    matrix: &CscMatrix,
    step: usize,
    rhs: &[f64; ROW_COUNT],
    solution: &[f64; DIMENSION],
    discrete_reference: [f64; 2],
    summary: &mut RunSummary,
) -> Result<(), String> {
    let row_error = componentwise_backward_error(matrix, rhs, solution)?;
    let reference_voltage_nodes = [
        SOURCE_VOLTAGE_V,
        SOURCE_VOLTAGE_V - RESISTANCE_OHM * discrete_reference[0],
        discrete_reference[1],
    ];
    let voltage_error_v = (solution[0] - reference_voltage_nodes[0])
        .abs()
        .max((solution[1] - reference_voltage_nodes[1]).abs())
        .max((solution[2] - reference_voltage_nodes[2]).abs());
    let resistor_current_a = (solution[0] - solution[1]) / RESISTANCE_OHM;
    let current_error_a = (resistor_current_a - discrete_reference[0])
        .abs()
        .max((solution[3] - discrete_reference[0]).abs())
        .max((solution[4] + discrete_reference[0]).abs());
    let continuous = continuous_reference(step as f64 * TIME_STEP_S)?;
    let truncation_voltage_v = (discrete_reference[1] - continuous[1]).abs();
    let truncation_current_a = (discrete_reference[0] - continuous[0]).abs();
    if [
        voltage_error_v,
        current_error_a,
        truncation_voltage_v,
        truncation_current_a,
    ]
    .iter()
    .any(|value| !value.is_finite())
    {
        return Err(format!("non-finite accuracy metric at step {step}"));
    }

    summary.max_componentwise_backward_error =
        summary.max_componentwise_backward_error.max(row_error.eta);
    summary.max_discrete_voltage_error_v =
        summary.max_discrete_voltage_error_v.max(voltage_error_v);
    summary.max_discrete_current_error_a =
        summary.max_discrete_current_error_a.max(current_error_a);
    summary.max_be_truncation_error_v = summary.max_be_truncation_error_v.max(truncation_voltage_v);
    summary.max_be_truncation_error_a = summary.max_be_truncation_error_a.max(truncation_current_a);

    if row_error.eta > BACKWARD_ERROR_LIMIT {
        return Err(format!(
            "step {step} componentwise backward error {:e} in original MNA row {} exceeds {:e}",
            row_error.eta, row_error.maximum_row, BACKWARD_ERROR_LIMIT
        ));
    }
    if voltage_error_v > MAX_DISCRETE_VOLTAGE_ERROR_V {
        return Err(format!(
            "step {step} maximum node-voltage error {:e} V against exact discrete BE reference exceeds {:e} V",
            voltage_error_v, MAX_DISCRETE_VOLTAGE_ERROR_V
        ));
    }
    if current_error_a > MAX_DISCRETE_CURRENT_ERROR_A {
        return Err(format!(
            "step {step} maximum inductor/source current error {:e} A against exact discrete BE reference exceeds {:e} A",
            current_error_a, MAX_DISCRETE_CURRENT_ERROR_A
        ));
    }
    Ok(())
}

fn run_faer(matrix: &CscMatrix, references: &[[f64; 2]]) -> Result<RunSummary, String> {
    let sparse = faer_matrix(matrix)?;
    let factorization = sparse.sp_lu().map_err(|error| format!("{error:?}"))?;
    let mut summary = RunSummary::default();
    let mut previous_state = [0.0; 2];

    for (index, &reference) in references.iter().enumerate() {
        let step = index + 1;
        let rhs = step_rhs(previous_state)?;
        let rhs_column = Col::from_fn(ROW_COUNT, |row| rhs[row]);
        let solved = factorization.solve(&rhs_column);
        let solution = [solved[0], solved[1], solved[2], solved[3], solved[4]];
        validate_step(matrix, step, &rhs, &solution, reference, &mut summary)?;
        previous_state = [solution[3], solution[2]];
    }
    Ok(summary)
}

fn run_rsparse(matrix: &CscMatrix, references: &[[f64; 2]]) -> Result<RunSummary, String> {
    let sparse = rsparse_matrix(matrix)?;
    let mut summary = RunSummary::default();
    let mut previous_state = [0.0; 2];

    for (index, &reference) in references.iter().enumerate() {
        let step = index + 1;
        let rhs = step_rhs(previous_state)?;
        let mut solution = rhs.to_vec();
        // `lusol` bundles factorization and solve; this example evaluates
        // repeated-RHS accuracy, not backend timing or factor reuse.
        rsparse::lusol(&sparse, &mut solution, 1, 1.0e-6).map_err(|error| error.to_string())?;
        let solution = [
            solution[0],
            solution[1],
            solution[2],
            solution[3],
            solution[4],
        ];
        validate_step(matrix, step, &rhs, &solution, reference, &mut summary)?;
        previous_state = [solution[3], solution[2]];
    }
    Ok(summary)
}

fn run(mut output: impl Write) -> Result<(), String> {
    writeln!(
        output,
        "backend,steps,dt_s,final_time_s,max_componentwise_backward_error,max_discrete_voltage_error_v,max_discrete_current_error_a,max_be_truncation_error_v,max_be_truncation_error_a,status"
    )
    .map_err(|error| error.to_string())?;
    let matrix = fixture()?;
    let references = exact_discrete_references(STEPS)?;
    let pattern_before = matrix.clone();
    for (backend, result) in [
        (FAER_NAME, run_faer(&matrix, &references)?),
        (RSPARSE_NAME, run_rsparse(&matrix, &references)?),
    ] {
        let status = if result.max_componentwise_backward_error <= BACKWARD_ERROR_LIMIT
            && result.max_discrete_voltage_error_v <= MAX_DISCRETE_VOLTAGE_ERROR_V
            && result.max_discrete_current_error_a <= MAX_DISCRETE_CURRENT_ERROR_A
        {
            "PASS"
        } else {
            "FAIL"
        };
        writeln!(
            output,
            "{backend},{STEPS},{TIME_STEP_S:.9e},{:.9e},{:.9e},{:.9e},{:.9e},{:.9e},{:.9e},{status}",
            STEPS as f64 * TIME_STEP_S,
            result.max_componentwise_backward_error,
            result.max_discrete_voltage_error_v,
            result.max_discrete_current_error_a,
            result.max_be_truncation_error_v,
            result.max_be_truncation_error_a,
        )
        .map_err(|error| error.to_string())?;
        if status != "PASS" {
            return Err(format!(
                "{backend} failed the discrete-reference/backward-error gates"
            ));
        }
    }
    if matrix != pattern_before {
        return Err("the repeated-RHS fixture matrix changed during the run".into());
    }
    Ok(())
}

#[cfg(test)]
fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        actual.is_finite() && expected.is_finite() && tolerance.is_finite() && tolerance >= 0.0,
        "non-finite value or invalid tolerance"
    );
    assert!(
        (actual - expected).abs() <= tolerance,
        "actual={actual:.17e}, expected={expected:.17e}, tolerance={tolerance:.17e}"
    );
}

fn main() {
    if let Err(error) = run(io::stdout().lock()) {
        eprintln!("sparse series RLC bakeoff failed: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_rational_reference_matches_initial_backward_euler_steps() {
        let references = exact_discrete_references(5).unwrap();
        let expected = [
            [1.0 / 3.0, 1.0 / 3.0],
            [1.0 / 3.0, 2.0 / 3.0],
            [2.0 / 9.0, 8.0 / 9.0],
            [1.0 / 9.0, 1.0],
            [1.0 / 27.0, 28.0 / 27.0],
        ];
        for (actual, expected) in references.into_iter().zip(expected) {
            close(actual[0], expected[0], 2.0e-16);
            close(actual[1], expected[1], 2.0e-16);
        }
    }

    #[test]
    fn faer_and_rsparse_match_all_original_mna_rows_and_discrete_states() {
        let matrix = fixture().unwrap();
        let references = exact_discrete_references(STEPS).unwrap();
        assert_eq!(matrix.dimension, DIMENSION);
        assert_eq!(matrix.column_pointers, COLUMN_POINTERS);
        assert_eq!(matrix.row_indices, ROW_INDICES);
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
                "{backend}: voltage error={:e} V",
                summary.max_discrete_voltage_error_v
            );
            assert!(
                summary.max_discrete_current_error_a <= MAX_DISCRETE_CURRENT_ERROR_A,
                "{backend}: current error={:e} A",
                summary.max_discrete_current_error_a
            );
            assert!(summary.max_be_truncation_error_v > 0.0);
            assert!(summary.max_be_truncation_error_a > 0.0);
            assert!(summary.max_discrete_voltage_error_v < summary.max_be_truncation_error_v);
            assert!(summary.max_discrete_current_error_a < summary.max_be_truncation_error_a);
        }
    }

    #[test]
    fn continuous_reference_has_the_expected_start_and_underdamped_response() {
        assert_eq!(continuous_reference(0.0).unwrap(), [0.0, 0.0]);
        let at_one_second = continuous_reference(1.0).unwrap();
        assert!(at_one_second[0] > 0.0);
        assert!(at_one_second[1] > 0.0 && at_one_second[1] < SOURCE_VOLTAGE_V);
        let final_state = continuous_reference(STEPS as f64 * TIME_STEP_S).unwrap();
        assert!(final_state[0].abs() < 1.0e-8);
        assert!((final_state[1] - SOURCE_VOLTAGE_V).abs() < 1.0e-8);
    }

    #[test]
    fn rejects_invalid_reference_bounds_and_non_finite_mna_vectors() {
        assert!(exact_discrete_references(0).is_err());
        assert!(exact_discrete_references(STEPS + 1).is_err());
        assert!(continuous_reference(f64::NAN).is_err());
        assert!(continuous_reference(-1.0).is_err());
        let matrix = fixture().unwrap();
        let rhs = [0.0; ROW_COUNT];
        assert!(componentwise_backward_error(
            &matrix,
            &[f64::NAN, 0.0, 0.0, 0.0, 0.0],
            &[0.0; DIMENSION]
        )
        .is_err());
        assert!(
            componentwise_backward_error(&matrix, &rhs, &[f64::INFINITY, 0.0, 0.0, 0.0, 0.0])
                .is_err()
        );
    }

    #[test]
    fn csv_separates_discrete_solver_error_from_be_truncation() {
        let mut output = Vec::new();
        run(&mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(output.starts_with("backend,steps,dt_s,final_time_s"));
        assert!(output.contains(FAER_NAME));
        assert!(output.contains(RSPARSE_NAME));
        assert!(output.contains("max_componentwise_backward_error"));
        assert!(output.contains("max_discrete_voltage_error_v"));
        assert!(output.contains("max_discrete_current_error_a"));
        assert!(output.contains("max_be_truncation_error_v"));
        assert!(output.contains("max_be_truncation_error_a"));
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
