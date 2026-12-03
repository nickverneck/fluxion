//! Compare sparse direct solves over a fixed-step RC transient.
//!
//! This dev-only case repeatedly solves the same three-unknown backward-Euler
//! MNA matrix with a history-dependent right-hand side. The discrete voltage
//! has a closed-form reference; the continuous RC step response is reported
//! separately to make backward-Euler truncation visible.

use std::io::{self, Write};
use std::time::{Duration, Instant};

use faer::col::Col;
use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use rsparse::data::Sprs;

const RESISTANCE_OHM: f64 = 1_000.0;
const CAPACITANCE_F: f64 = 1.0e-6;
const SOURCE_VOLTAGE_V: f64 = 12.0;
const FINAL_TIME_S: f64 = 5.0e-3;
const TIME_STEPS_S: [f64; 3] = [5.0e-4, 2.5e-4, 1.25e-4];
const BACKWARD_ERROR_LIMIT: f64 = 1.0e-12;
const MAX_VOLTAGE_ERROR_V: f64 = 1.0e-12;
const MAX_SOURCE_CURRENT_ERROR_A: f64 = 1.0e-15;
const RSPARSE_PIVOT_PREFERENCE: f64 = 1.0e-6;

const FAER_NAME: &str = "faer-0.24.4";
const RSPARSE_NAME: &str = "rsparse-1.2.1";

#[derive(Clone, Debug)]
struct CscMatrix {
    dimension: usize,
    column_pointers: Vec<usize>,
    row_indices: Vec<usize>,
    values: Vec<f64>,
}

#[derive(Clone, Debug)]
struct Fixture {
    dt_s: f64,
    matrix: CscMatrix,
}

#[derive(Clone, Copy, Debug)]
struct RunSummary {
    steps: usize,
    max_backward_error: f64,
    max_discrete_voltage_error_v: f64,
    max_source_current_error_a: f64,
    max_be_truncation_error_v: f64,
    factorization_time: Duration,
    solve_time: Duration,
    workflow_time: Duration,
}

fn fixture(dt_s: f64) -> Result<Fixture, String> {
    if !dt_s.is_finite() || dt_s <= 0.0 {
        return Err("time step must be finite and positive".into());
    }
    let conductance_s = 1.0 / RESISTANCE_OHM;
    let capacitor_conductance_s = CAPACITANCE_F / dt_s;
    let node_diagonal_s = conductance_s + capacitor_conductance_s;
    if !capacitor_conductance_s.is_finite() || !node_diagonal_s.is_finite() {
        return Err("backward-Euler RC matrix is not representable".into());
    }

    // Unknowns are [Vsource_node, Vcapacitor_node, Isource]. The source
    // branch current is positive from the source's positive node to ground.
    // The first two rows are KCL in amperes; the third is the source
    // constraint in volts. The source is ideal and the resistor connects its
    // positive node to the capacitor node.
    let matrix = CscMatrix {
        dimension: 3,
        column_pointers: vec![0, 3, 5, 6],
        row_indices: vec![0, 1, 2, 0, 1, 0],
        values: vec![
            conductance_s,
            -conductance_s,
            1.0,
            -conductance_s,
            node_diagonal_s,
            1.0,
        ],
    };
    validate_csc(&matrix)?;
    Ok(Fixture { dt_s, matrix })
}

fn step_rhs(fixture: &Fixture, previous_voltage_v: f64) -> [f64; 3] {
    let capacitor_conductance_s = CAPACITANCE_F / fixture.dt_s;
    [
        0.0,
        capacitor_conductance_s * previous_voltage_v,
        SOURCE_VOLTAGE_V,
    ]
}

fn discrete_reference(step: usize, dt_s: f64) -> [f64; 3] {
    let beta = 1.0 / (1.0 + dt_s / (RESISTANCE_OHM * CAPACITANCE_F));
    let capacitor_voltage_v = SOURCE_VOLTAGE_V * (1.0 - beta.powi(step as i32));
    let source_current_a = -(SOURCE_VOLTAGE_V - capacitor_voltage_v) / RESISTANCE_OHM;
    [SOURCE_VOLTAGE_V, capacitor_voltage_v, source_current_a]
}

fn continuous_voltage(step: usize, dt_s: f64) -> f64 {
    let time_s = step as f64 * dt_s;
    SOURCE_VOLTAGE_V * (1.0 - (-time_s / (RESISTANCE_OHM * CAPACITANCE_F)).exp())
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

fn ensure_same_pattern(left: &CscMatrix, right: &CscMatrix) -> Result<(), String> {
    if left.dimension != right.dimension
        || left.column_pointers != right.column_pointers
        || left.row_indices != right.row_indices
    {
        return Err("RC time-step change altered the CSC pattern".into());
    }
    Ok(())
}

fn faer_matrix(csc: &CscMatrix) -> Result<SparseColMat<usize, f64>, String> {
    let mut triplets = Vec::with_capacity(csc.values.len());
    for column in 0..csc.dimension {
        for index in csc.column_pointers[column]..csc.column_pointers[column + 1] {
            triplets.push(Triplet::new(
                csc.row_indices[index],
                column,
                csc.values[index],
            ));
        }
    }
    SparseColMat::try_new_from_triplets(csc.dimension, csc.dimension, &triplets)
        .map_err(|error| error.to_string())
}

fn rsparse_matrix(csc: &CscMatrix) -> Result<Sprs<f64>, String> {
    let pointers = csc
        .column_pointers
        .iter()
        .map(|&pointer| isize::try_from(pointer).map_err(|_| "fixture exceeds rsparse index range"))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Sprs {
        nzmax: csc.values.len(),
        m: csc.dimension,
        n: csc.dimension,
        p: pointers,
        i: csc.row_indices.clone(),
        x: csc.values.clone(),
    })
}

fn backward_error(matrix: &CscMatrix, rhs: &[f64; 3], solution: &[f64]) -> Result<f64, String> {
    if solution.len() != matrix.dimension || solution.iter().any(|value| !value.is_finite()) {
        return Err("solver returned invalid solution values".into());
    }
    let mut product = [0.0; 3];
    let mut magnitude = [0.0; 3];
    for (column, &unknown) in solution.iter().enumerate() {
        for index in matrix.column_pointers[column]..matrix.column_pointers[column + 1] {
            let row = matrix.row_indices[index];
            let term = matrix.values[index] * unknown;
            product[row] += term;
            magnitude[row] += term.abs();
        }
    }
    let mut maximum = 0.0_f64;
    for row in 0..matrix.dimension {
        let residual = (rhs[row] - product[row]).abs();
        let denominator = rhs[row].abs() + magnitude[row];
        if !residual.is_finite() || !denominator.is_finite() {
            return Err(format!("non-finite backward-error arithmetic in row {row}"));
        }
        if denominator == 0.0 {
            if residual != 0.0 {
                return Err(format!("nonzero residual with zero scale in row {row}"));
            }
            continue;
        }
        maximum = maximum.max(residual / denominator);
    }
    Ok(maximum)
}

fn validate_step(
    fixture: &Fixture,
    step: usize,
    rhs: &[f64; 3],
    solution: &[f64],
    summary: &mut RunSummary,
) -> Result<(), String> {
    if solution.len() != fixture.matrix.dimension {
        return Err(format!(
            "solver returned {} unknowns, expected {}",
            solution.len(),
            fixture.matrix.dimension
        ));
    }
    let reference = discrete_reference(step, fixture.dt_s);
    let error_v = (solution[1] - reference[1]).abs();
    let error_i = (solution[2] - reference[2]).abs();
    let be_error = backward_error(&fixture.matrix, rhs, solution)?;
    summary.max_discrete_voltage_error_v = summary.max_discrete_voltage_error_v.max(error_v);
    summary.max_source_current_error_a = summary.max_source_current_error_a.max(error_i);
    summary.max_backward_error = summary.max_backward_error.max(be_error);
    summary.max_be_truncation_error_v = summary
        .max_be_truncation_error_v
        .max((reference[1] - continuous_voltage(step, fixture.dt_s)).abs());

    if error_v > MAX_VOLTAGE_ERROR_V || error_i > MAX_SOURCE_CURRENT_ERROR_A {
        return Err(format!(
            "step {step} differs from discrete RC reference: voltage error {error_v:e} V, source-current error {error_i:e} A"
        ));
    }
    if be_error > BACKWARD_ERROR_LIMIT {
        return Err(format!(
            "step {step} componentwise backward error {be_error:e} exceeds {BACKWARD_ERROR_LIMIT:e}"
        ));
    }
    Ok(())
}

fn run_faer(fixture: &Fixture, steps: usize) -> Result<RunSummary, String> {
    let workflow_started = Instant::now();
    let matrix = faer_matrix(&fixture.matrix)?;
    let factor_started = Instant::now();
    let factorization = matrix.sp_lu().map_err(|error| format!("{error:?}"))?;
    let factorization_time = factor_started.elapsed();
    let mut summary = RunSummary::default_for(steps, factorization_time);
    let mut previous_voltage_v = 0.0;
    let mut solve_time = Duration::ZERO;

    for step in 1..=steps {
        let rhs = step_rhs(fixture, previous_voltage_v);
        let rhs_col = Col::from_fn(rhs.len(), |index| rhs[index]);
        let solve_started = Instant::now();
        let solution = factorization.solve(&rhs_col);
        solve_time += solve_started.elapsed();
        let values: Vec<f64> = solution.iter().copied().collect();
        validate_step(fixture, step, &rhs, &values, &mut summary)?;
        previous_voltage_v = values[1];
    }
    summary.solve_time = solve_time;
    summary.workflow_time = workflow_started.elapsed();
    Ok(summary)
}

fn run_rsparse(fixture: &Fixture, steps: usize) -> Result<RunSummary, String> {
    let workflow_started = Instant::now();
    let matrix = rsparse_matrix(&fixture.matrix)?;
    let mut summary = RunSummary::default_for(steps, Duration::ZERO);
    let mut previous_voltage_v = 0.0;
    let mut solve_time = Duration::ZERO;

    for step in 1..=steps {
        let rhs = step_rhs(fixture, previous_voltage_v);
        let mut solution = rhs.to_vec();
        let solve_started = Instant::now();
        rsparse::lusol(
            &matrix,
            &mut solution,
            1, // Approximate minimum degree ordering of Aᵀ A.
            RSPARSE_PIVOT_PREFERENCE,
        )
        .map_err(|error| error.to_string())?;
        solve_time += solve_started.elapsed();
        validate_step(fixture, step, &rhs, &solution, &mut summary)?;
        previous_voltage_v = solution[1];
    }
    summary.solve_time = solve_time;
    summary.workflow_time = workflow_started.elapsed();
    Ok(summary)
}

impl RunSummary {
    fn default_for(steps: usize, factorization_time: Duration) -> Self {
        Self {
            steps,
            max_backward_error: 0.0,
            max_discrete_voltage_error_v: 0.0,
            max_source_current_error_a: 0.0,
            max_be_truncation_error_v: 0.0,
            factorization_time,
            solve_time: Duration::ZERO,
            workflow_time: Duration::ZERO,
        }
    }
}

fn steps_for(dt_s: f64) -> Result<usize, String> {
    if !dt_s.is_finite() || dt_s <= 0.0 {
        return Err("time step must be finite and positive".into());
    }
    let ratio = FINAL_TIME_S / dt_s;
    let rounded = ratio.round();
    if !ratio.is_finite()
        || rounded < 1.0
        || rounded > usize::MAX as f64
        || (ratio - rounded).abs() > 8.0 * f64::EPSILON * ratio.abs()
    {
        return Err("time step must divide the fixed final time".into());
    }
    Ok(rounded as usize)
}

fn run(mut output: impl Write) -> Result<(), String> {
    writeln!(
        output,
        "fixture,dt_s,final_time_s,steps,backend,workflow_ms,factorization_ms,solve_ms,max_backward_error,max_discrete_voltage_error_v,max_source_current_error_a,max_be_truncation_error_v"
    )
    .map_err(|error| error.to_string())?;

    let mut previous_pattern: Option<CscMatrix> = None;
    for dt_s in TIME_STEPS_S {
        let fixture = fixture(dt_s)?;
        if let Some(previous) = &previous_pattern {
            ensure_same_pattern(previous, &fixture.matrix)?;
        }
        previous_pattern = Some(fixture.matrix.clone());
        let steps = steps_for(dt_s)?;
        for (backend, summary) in [
            (FAER_NAME, run_faer(&fixture, steps)?),
            (RSPARSE_NAME, run_rsparse(&fixture, steps)?),
        ] {
            writeln!(
                output,
                "rc_single_pole,{dt_s:.9e},{FINAL_TIME_S:.9e},{},{backend},{:.6},{},{:.6},{:.9e},{:.9e},{:.9e},{:.9e}",
                summary.steps,
                summary.workflow_time.as_secs_f64() * 1.0e3,
                if backend == FAER_NAME {
                    format!("{:.6}", summary.factorization_time.as_secs_f64() * 1.0e3)
                } else {
                    String::new()
                },
                summary.solve_time.as_secs_f64() * 1.0e3,
                summary.max_backward_error,
                summary.max_discrete_voltage_error_v,
                summary.max_source_current_error_a,
                summary.max_be_truncation_error_v,
            )
            .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run(io::stdout().lock()) {
        eprintln!("sparse RC transient bakeoff failed: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faer_and_rsparse_match_closed_form_be_steps_with_constant_pattern() {
        let mut pattern = None;
        for dt_s in TIME_STEPS_S {
            let fixture = fixture(dt_s).unwrap();
            if let Some(previous) = &pattern {
                ensure_same_pattern(previous, &fixture.matrix).unwrap();
            }
            pattern = Some(fixture.matrix.clone());
            let steps = steps_for(dt_s).unwrap();
            for summary in [
                run_faer(&fixture, steps).unwrap(),
                run_rsparse(&fixture, steps).unwrap(),
            ] {
                assert_eq!(summary.steps, steps);
                assert!(summary.max_backward_error <= BACKWARD_ERROR_LIMIT);
                assert!(summary.max_discrete_voltage_error_v <= MAX_VOLTAGE_ERROR_V);
                assert!(summary.max_source_current_error_a <= MAX_SOURCE_CURRENT_ERROR_A);
            }
        }
    }

    #[test]
    fn continuous_response_error_decreases_as_be_step_is_refined() {
        let errors = TIME_STEPS_S.map(|dt_s| {
            let fixture = fixture(dt_s).unwrap();
            run_faer(&fixture, steps_for(dt_s).unwrap())
                .unwrap()
                .max_be_truncation_error_v
        });
        assert!(errors[0] > errors[1] && errors[1] > errors[2], "{errors:?}");
    }

    #[test]
    fn reports_non_dividing_and_invalid_time_steps() {
        assert!(steps_for(0.0).is_err());
        assert!(steps_for(f64::NAN).is_err());
        assert!(steps_for(3.0e-4).is_err());
        for dt_s in [0.0, -1.0, f64::INFINITY] {
            assert!(fixture(dt_s).is_err());
        }
    }

    #[test]
    fn csv_run_reports_both_backends_and_be_discretization_separately() {
        let mut output = Vec::new();
        run(&mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(text.starts_with("fixture,dt_s,final_time_s,steps,backend"));
        assert!(text.contains(FAER_NAME));
        assert!(text.contains(RSPARSE_NAME));
        assert!(text.contains("max_be_truncation_error_v"));
        assert_eq!(text.lines().count(), 7);
    }
}
