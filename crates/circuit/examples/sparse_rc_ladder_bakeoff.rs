//! Compare sparse direct solves on a small backward-Euler RC-ladder MNA case.
//!
//! The fixture is a numerical benchmark, not a transient simulation: each row
//! is the first backward-Euler step from zero capacitor voltage after applying
//! a 12 V ideal source. A closed-form solution of the stamped BE equations is
//! used alongside an independent componentwise backward-error check.

use std::io::{self, Write};
use std::time::{Duration, Instant};

#[cfg(feature = "klu-benchmark")]
use electrocad_klu_benchmark_adapter as klu;
use faer::col::Col;
use faer::linalg::solvers::Solve;
use faer::sparse::linalg::solvers::{Lu, SymbolicLu};
use faer::sparse::{SparseColMat, Triplet};
use rsparse::data::Sprs;

const RESISTANCE_OHM: f64 = 1_000.0;
const CAPACITANCE_F: f64 = 1.0e-6;
const SOURCE_VOLTAGE_V: f64 = 12.0;
const INITIAL_DT_S: f64 = 1.0e-3;
const DT_SWEEP_S: [f64; 5] = [1.0e-4, 2.5e-4, 1.0e-3, 4.0e-3, 1.0e-2];
const BACKWARD_ERROR_LIMIT: f64 = 1.0e-12;
const MAX_VOLTAGE_ERROR_V: f64 = 1.0e-10;
const MAX_SOURCE_CURRENT_ERROR_A: f64 = 1.0e-13;
const RSPARSE_PIVOT_PREFERENCE: f64 = 1.0e-6;

const FAER_NAME: &str = "faer-0.24.4";
const RSPARSE_NAME: &str = "rsparse-1.2.1";
#[cfg(feature = "klu-benchmark")]
const KLU_NAME: &str = "SuiteSparse-KLU";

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
    csc: CscMatrix,
    rhs: [f64; 5],
    reference: [f64; 5],
}

#[derive(Clone, Copy, Debug)]
struct Quality {
    backward_error: f64,
    voltage_error_v: f64,
    source_current_error_a: f64,
}

#[derive(Clone, Copy, Debug)]
struct Sample {
    conversion: Duration,
    setup: Duration,
    symbolic: Duration,
    numeric: Duration,
    one_shot: Duration,
    refactor: Duration,
    solve: Duration,
    total: Duration,
    quality: Quality,
    #[cfg(feature = "klu-benchmark")]
    diagnostics: Option<Diagnostics>,
}

#[cfg(feature = "klu-benchmark")]
#[derive(Clone, Copy, Debug)]
struct Diagnostics {
    condition_number_1_norm_estimate: f64,
    reciprocal_u_diagonal_ratio_rcond: f64,
    reciprocal_pivot_growth: f64,
}

fn fixture(dt_s: f64) -> Result<Fixture, String> {
    if !dt_s.is_finite() || dt_s <= 0.0 {
        return Err("time step must be finite and positive".into());
    }

    let conductance_s = 1.0 / RESISTANCE_OHM;
    let capacitor_conductance_s = CAPACITANCE_F / dt_s;
    let alpha = capacitor_conductance_s / conductance_s;
    if !alpha.is_finite() || alpha <= 0.0 {
        return Err("backward-Euler capacitor conductance is not representable".into());
    }

    // Unknowns, in order: [Vsource, V1, V2, V3, Isource]. Source current is
    // positive from the ideal source's positive terminal to ground. Rows 0–3
    // are KCL in A; row 4 is the ideal-source constraint in V. Each of the
    // three capacitors is represented by its backward-Euler companion
    // conductance C/dt to ground; its history-current source is zero because
    // every initial capacitor voltage is zero.
    //
    // CSC columns are sorted by row. This pattern is invariant as dt changes.
    let diagonal_interior_s = 2.0 * conductance_s + capacitor_conductance_s;
    let diagonal_end_s = conductance_s + capacitor_conductance_s;
    let csc = CscMatrix {
        dimension: 5,
        column_pointers: vec![0, 3, 6, 9, 11, 12],
        row_indices: vec![0, 1, 4, 0, 1, 2, 1, 2, 3, 2, 3, 0],
        values: vec![
            conductance_s,
            -conductance_s,
            1.0,
            -conductance_s,
            diagonal_interior_s,
            -conductance_s,
            -conductance_s,
            diagonal_interior_s,
            -conductance_s,
            -conductance_s,
            diagonal_end_s,
            1.0,
        ],
    };
    validate_csc(&csc)?;

    // Let alpha = (C/dt)/G = R C/dt. Eliminating the three ladder node
    // voltages from the BE equations gives:
    //   D = 1 + 6 alpha + 5 alpha^2 + alpha^3
    //   V1 = Vs(1 + 3 alpha + alpha^2)/D
    //   V2 = Vs(1 + alpha)/D
    //   V3 = Vs/D.
    // The ideal source current is negative under the positive-to-ground
    // convention because the source supplies current into the ladder.
    let denominator = 1.0 + 6.0 * alpha + 5.0 * alpha * alpha + alpha * alpha * alpha;
    if !denominator.is_finite() || denominator <= 0.0 {
        return Err("analytic ladder denominator is invalid".into());
    }
    let v1 = SOURCE_VOLTAGE_V * (1.0 + 3.0 * alpha + alpha * alpha) / denominator;
    let v2 = SOURCE_VOLTAGE_V * (1.0 + alpha) / denominator;
    let v3 = SOURCE_VOLTAGE_V / denominator;
    let source_current_a = -conductance_s * (SOURCE_VOLTAGE_V - v1);
    let reference = [SOURCE_VOLTAGE_V, v1, v2, v3, source_current_a];
    if reference.iter().any(|value| !value.is_finite()) {
        return Err("analytic reference contains a non-finite value".into());
    }

    Ok(Fixture {
        dt_s,
        csc,
        rhs: [0.0, 0.0, 0.0, 0.0, SOURCE_VOLTAGE_V],
        reference,
    })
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
    let mut pointers = Vec::with_capacity(csc.column_pointers.len());
    for &pointer in &csc.column_pointers {
        pointers.push(isize::try_from(pointer).map_err(|_| "fixture exceeds rsparse range")?);
    }
    Ok(Sprs {
        nzmax: csc.values.len(),
        m: csc.dimension,
        n: csc.dimension,
        p: pointers,
        i: csc.row_indices.clone(),
        x: csc.values.clone(),
    })
}

fn solve_faer(fixture: &Fixture) -> Result<Sample, String> {
    solve_faer_detailed(fixture).map(|(sample, _)| sample)
}

fn solve_faer_detailed(fixture: &Fixture) -> Result<(Sample, Vec<f64>), String> {
    let started = Instant::now();
    let conversion_started = Instant::now();
    let matrix = faer_matrix(&fixture.csc)?;
    let conversion = conversion_started.elapsed();
    let factor_started = Instant::now();
    let factorization = matrix.sp_lu().map_err(|error| format!("{error:?}"))?;
    let one_shot = factor_started.elapsed();
    let rhs = Col::from_fn(fixture.rhs.len(), |index| fixture.rhs[index]);
    let solve_started = Instant::now();
    let solution = factorization.solve(&rhs);
    let solve = solve_started.elapsed();
    let solution: Vec<f64> = solution.iter().copied().collect();
    let quality = check_solution(fixture, &solution)?;
    let total = started.elapsed();
    let sample = Sample {
        conversion,
        setup: Duration::ZERO,
        symbolic: Duration::ZERO,
        numeric: Duration::ZERO,
        one_shot,
        refactor: Duration::ZERO,
        solve,
        total,
        quality,
        #[cfg(feature = "klu-benchmark")]
        diagnostics: None,
    };
    Ok((sample, solution))
}

fn solve_faer_explicit(fixture: &Fixture) -> Result<(Sample, Vec<f64>), String> {
    let started = Instant::now();
    let conversion_started = Instant::now();
    let matrix = faer_matrix(&fixture.csc)?;
    let conversion = conversion_started.elapsed();
    let symbolic_started = Instant::now();
    let symbolic =
        SymbolicLu::<usize>::try_new(matrix.symbolic()).map_err(|error| format!("{error:?}"))?;
    let symbolic_time = symbolic_started.elapsed();
    let numeric_started = Instant::now();
    let factorization = Lu::try_new_with_symbolic(symbolic, matrix.as_ref())
        .map_err(|error| format!("{error:?}"))?;
    let numeric = numeric_started.elapsed();
    let rhs = Col::from_fn(fixture.rhs.len(), |index| fixture.rhs[index]);
    let solve_started = Instant::now();
    let solution = factorization.solve(&rhs);
    let solve = solve_started.elapsed();
    let solution: Vec<f64> = solution.iter().copied().collect();
    let quality = check_solution(fixture, &solution)?;
    let total = started.elapsed();
    let sample = Sample {
        conversion,
        setup: Duration::ZERO,
        symbolic: symbolic_time,
        numeric,
        one_shot: Duration::ZERO,
        refactor: Duration::ZERO,
        solve,
        total,
        quality,
        #[cfg(feature = "klu-benchmark")]
        diagnostics: None,
    };
    Ok((sample, solution))
}

#[derive(Debug)]
struct FaerReuseSequence {
    steps: Vec<Sample>,
    #[cfg(test)]
    solutions: Vec<Vec<f64>>,
    summary: Sample,
}

fn solve_faer_reuse_sequence(
    base: &Fixture,
    targets: &[Fixture],
) -> Result<FaerReuseSequence, String> {
    if targets.is_empty() {
        return Err("symbolic-reuse sequence requires at least one target".into());
    }
    let started = Instant::now();
    let mut conversion = Duration::ZERO;
    let base_conversion_started = Instant::now();
    let base_matrix = faer_matrix(&base.csc)?;
    conversion += base_conversion_started.elapsed();
    let symbolic_started = Instant::now();
    let symbolic = SymbolicLu::<usize>::try_new(base_matrix.symbolic())
        .map_err(|error| format!("{error:?}"))?;
    let symbolic_time = symbolic_started.elapsed();

    let mut steps = Vec::with_capacity(targets.len());
    #[cfg(test)]
    let mut solutions = Vec::with_capacity(targets.len());
    let mut worst_quality = Quality {
        backward_error: 0.0,
        voltage_error_v: 0.0,
        source_current_error_a: 0.0,
    };
    for target in targets {
        let step_started = Instant::now();
        // faer's safe numeric API requires precisely the pattern used during
        // symbolic analysis. Check the full canonical CSC structure before
        // every numeric factorization, including dimension and both index
        // arrays; equal dimensions and nnz alone are not sufficient.
        ensure_same_pattern(base, target)?;
        let conversion_started = Instant::now();
        let matrix = faer_matrix(&target.csc)?;
        let target_conversion = conversion_started.elapsed();
        conversion += target_conversion;
        let numeric_started = Instant::now();
        // This reuses fill-reducing symbolic analysis only. Faer performs a
        // fresh numeric LU factorization and pivot selection for every target.
        let factorization = Lu::try_new_with_symbolic(symbolic.clone(), matrix.as_ref())
            .map_err(|error| format!("{error:?}"))?;
        let numeric = numeric_started.elapsed();
        let rhs = Col::from_fn(target.rhs.len(), |index| target.rhs[index]);
        let solve_started = Instant::now();
        let solution = factorization.solve(&rhs);
        let solve = solve_started.elapsed();
        let solution: Vec<f64> = solution.iter().copied().collect();
        let quality = check_solution(target, &solution)?;
        let total = step_started.elapsed();
        worst_quality.backward_error = worst_quality.backward_error.max(quality.backward_error);
        worst_quality.voltage_error_v = worst_quality.voltage_error_v.max(quality.voltage_error_v);
        worst_quality.source_current_error_a = worst_quality
            .source_current_error_a
            .max(quality.source_current_error_a);
        steps.push(Sample {
            conversion: target_conversion,
            setup: Duration::ZERO,
            symbolic: Duration::ZERO,
            numeric,
            one_shot: Duration::ZERO,
            refactor: Duration::ZERO,
            solve,
            total,
            quality,
            #[cfg(feature = "klu-benchmark")]
            diagnostics: None,
        });
        #[cfg(test)]
        solutions.push(solution);
    }
    let total = started.elapsed();
    Ok(FaerReuseSequence {
        steps,
        #[cfg(test)]
        solutions,
        summary: Sample {
            conversion,
            setup: Duration::ZERO,
            symbolic: symbolic_time,
            numeric: Duration::ZERO,
            one_shot: Duration::ZERO,
            refactor: Duration::ZERO,
            solve: Duration::ZERO,
            total,
            quality: worst_quality,
            #[cfg(feature = "klu-benchmark")]
            diagnostics: None,
        },
    })
}

fn solve_rsparse(fixture: &Fixture) -> Result<Sample, String> {
    let started = Instant::now();
    let conversion_started = Instant::now();
    let matrix = rsparse_matrix(&fixture.csc)?;
    let conversion = conversion_started.elapsed();
    let mut solution = fixture.rhs.to_vec();
    let solve_started = Instant::now();
    rsparse::lusol(
        &matrix,
        &mut solution,
        1, // Approximate minimum degree ordering of A^T A.
        RSPARSE_PIVOT_PREFERENCE,
    )
    .map_err(|error| error.to_string())?;
    let solve = solve_started.elapsed();
    let total = started.elapsed();
    Ok(Sample {
        conversion,
        setup: Duration::ZERO,
        symbolic: Duration::ZERO,
        numeric: Duration::ZERO,
        one_shot: Duration::ZERO,
        refactor: Duration::ZERO,
        solve,
        total,
        quality: check_solution(fixture, &solution)?,
        #[cfg(feature = "klu-benchmark")]
        diagnostics: None,
    })
}

fn check_solution(fixture: &Fixture, solution: &[f64]) -> Result<Quality, String> {
    if solution.len() != fixture.rhs.len() {
        return Err(format!(
            "solver returned {} unknowns, expected {}",
            solution.len(),
            fixture.rhs.len()
        ));
    }
    if solution.iter().any(|value| !value.is_finite()) {
        return Err("solver returned a non-finite unknown".into());
    }

    // eta = max_i |b_i - (Ax)_i| / (|b_i| + sum_j |A_ij*x_j|).
    // Every original CSC row is checked separately. KCL rows have A units;
    // the ideal-source constraint row has V units, so a single mixed-unit
    // norm is not meaningful.
    let mut product = vec![0.0; fixture.rhs.len()];
    let mut magnitude = vec![0.0; fixture.rhs.len()];
    for (column, &unknown) in solution.iter().enumerate() {
        for index in fixture.csc.column_pointers[column]..fixture.csc.column_pointers[column + 1] {
            let row = fixture.csc.row_indices[index];
            let term = fixture.csc.values[index] * unknown;
            product[row] += term;
            magnitude[row] += term.abs();
        }
    }
    let mut backward_error = 0.0_f64;
    for row in 0..fixture.rhs.len() {
        let residual = (fixture.rhs[row] - product[row]).abs();
        let denominator = fixture.rhs[row].abs() + magnitude[row];
        if !residual.is_finite() || !denominator.is_finite() {
            return Err(format!("non-finite residual arithmetic in row {row}"));
        }
        if residual == 0.0 && denominator == 0.0 {
            continue;
        }
        let row_error = residual / denominator;
        if !row_error.is_finite() || row_error > BACKWARD_ERROR_LIMIT {
            return Err(format!(
                "row {row} componentwise backward error {row_error:e} exceeds {BACKWARD_ERROR_LIMIT:e}"
            ));
        }
        backward_error = backward_error.max(row_error);
    }

    let voltage_error_v = solution[..4]
        .iter()
        .zip(&fixture.reference[..4])
        .map(|(actual, expected)| (actual - expected).abs())
        .fold(0.0, f64::max);
    let source_current_error_a = (solution[4] - fixture.reference[4]).abs();
    if voltage_error_v > MAX_VOLTAGE_ERROR_V {
        return Err(format!(
            "node voltage error {voltage_error_v:e} V exceeds {MAX_VOLTAGE_ERROR_V:e} V"
        ));
    }
    if source_current_error_a > MAX_SOURCE_CURRENT_ERROR_A {
        return Err(format!(
            "source current error {source_current_error_a:e} A exceeds {MAX_SOURCE_CURRENT_ERROR_A:e} A"
        ));
    }
    Ok(Quality {
        backward_error,
        voltage_error_v,
        source_current_error_a,
    })
}

#[cfg(feature = "klu-benchmark")]
fn klu_matrix(csc: &CscMatrix) -> Result<klu::CscMatrix, String> {
    klu::CscMatrix::new(
        csc.dimension,
        &csc.column_pointers,
        &csc.row_indices,
        &csc.values,
    )
    .map_err(|error| error.to_string())
}

#[cfg(feature = "klu-benchmark")]
fn solve_klu_fresh(fixture: &Fixture) -> Result<Sample, String> {
    let started = Instant::now();
    let conversion_started = Instant::now();
    let matrix = klu_matrix(&fixture.csc)?;
    let conversion = conversion_started.elapsed();
    let setup_started = Instant::now();
    let mut session =
        klu::KluSession::new(matrix.dimension()).map_err(|error| error.to_string())?;
    let setup = setup_started.elapsed();
    let symbolic = session
        .analyze_timed(&matrix)
        .map_err(|error| error.to_string())?;
    let numeric = session
        .factor_timed(&matrix)
        .map_err(|error| error.to_string())?;
    let solve_started = Instant::now();
    let solution = session
        .solve(&fixture.rhs)
        .map_err(|error| error.to_string())?;
    let solve = solve_started.elapsed();
    let total = started.elapsed();
    let quality = check_solution(fixture, &solution)?;
    let diagnostics = diagnostics(session.diagnostics(&matrix).map_err(|e| e.to_string())?);
    Ok(Sample {
        conversion,
        setup,
        symbolic,
        numeric,
        one_shot: Duration::ZERO,
        refactor: Duration::ZERO,
        solve,
        total,
        quality,
        diagnostics: Some(diagnostics),
    })
}

#[cfg(feature = "klu-benchmark")]
fn solve_klu_refactor(base: &Fixture, target: &Fixture) -> Result<Sample, String> {
    if base.csc.column_pointers != target.csc.column_pointers
        || base.csc.row_indices != target.csc.row_indices
    {
        return Err("RC-ladder update changed its CSC pattern".into());
    }
    let started = Instant::now();
    let base_matrix = klu_matrix(&base.csc)?;
    let target_matrix = klu_matrix(&target.csc)?;
    let conversion = started.elapsed();
    let setup_started = Instant::now();
    let mut session =
        klu::KluSession::new(base_matrix.dimension()).map_err(|error| error.to_string())?;
    let setup = setup_started.elapsed();
    let symbolic = session
        .analyze_timed(&base_matrix)
        .map_err(|error| error.to_string())?;
    let numeric = session
        .factor_timed(&base_matrix)
        .map_err(|error| error.to_string())?;
    let refactor = session
        .refactor_timed(&target_matrix)
        .map_err(|error| error.to_string())?;
    let solve_started = Instant::now();
    let solution = session
        .solve(&target.rhs)
        .map_err(|error| error.to_string())?;
    let solve = solve_started.elapsed();
    let total = started.elapsed();
    let quality = check_solution(target, &solution)?;
    let diagnostics = diagnostics(
        session
            .diagnostics(&target_matrix)
            .map_err(|e| e.to_string())?,
    );
    Ok(Sample {
        conversion,
        setup,
        symbolic,
        numeric,
        one_shot: Duration::ZERO,
        refactor,
        solve,
        total,
        quality,
        diagnostics: Some(diagnostics),
    })
}

#[cfg(feature = "klu-benchmark")]
fn diagnostics(value: klu::KluDiagnostics) -> Diagnostics {
    Diagnostics {
        condition_number_1_norm_estimate: value.condition_number_1_norm_estimate,
        reciprocal_u_diagonal_ratio_rcond: value.reciprocal_u_diagonal_ratio_rcond,
        reciprocal_pivot_growth: value.reciprocal_pivot_growth,
    }
}

fn median(mut values: Vec<Duration>) -> Duration {
    values.sort_unstable();
    values[values.len() / 2]
}

fn median_sample(samples: &[Sample]) -> Sample {
    // Use each phase's own median because short, unrelated operating-system
    // noise can otherwise make summed phases disagree with the total median.
    let median_duration =
        |select: fn(&Sample) -> Duration| median(samples.iter().map(select).collect());
    let quality = Quality {
        backward_error: samples
            .iter()
            .map(|sample| sample.quality.backward_error)
            .fold(0.0, f64::max),
        voltage_error_v: samples
            .iter()
            .map(|sample| sample.quality.voltage_error_v)
            .fold(0.0, f64::max),
        source_current_error_a: samples
            .iter()
            .map(|sample| sample.quality.source_current_error_a)
            .fold(0.0, f64::max),
    };
    #[cfg(feature = "klu-benchmark")]
    let diagnostics = samples.iter().find_map(|sample| sample.diagnostics);
    Sample {
        conversion: median_duration(|sample| sample.conversion),
        setup: median_duration(|sample| sample.setup),
        symbolic: median_duration(|sample| sample.symbolic),
        numeric: median_duration(|sample| sample.numeric),
        one_shot: median_duration(|sample| sample.one_shot),
        refactor: median_duration(|sample| sample.refactor),
        solve: median_duration(|sample| sample.solve),
        total: median_duration(|sample| sample.total),
        quality,
        #[cfg(feature = "klu-benchmark")]
        diagnostics,
    }
}

fn timing_samples<T>(repetitions: usize) -> Result<Vec<T>, String> {
    let mut samples = Vec::new();
    samples
        .try_reserve_exact(repetitions)
        .map_err(|error| format!("could not reserve {repetitions} samples: {error}"))?;
    Ok(samples)
}

fn csv_duration_ms(value: Duration) -> String {
    format!("{:.6}", value.as_secs_f64() * 1.0e3)
}

fn write_row(
    output: &mut impl Write,
    fixture: &Fixture,
    backend: &str,
    mode: &str,
    repetitions: usize,
    sample: Sample,
) -> Result<(), String> {
    #[cfg(feature = "klu-benchmark")]
    let (condition, rcond, growth) = sample.diagnostics.map_or_else(
        || (String::new(), String::new(), String::new()),
        |value| {
            (
                format!("{:.6e}", value.condition_number_1_norm_estimate),
                format!("{:.6e}", value.reciprocal_u_diagonal_ratio_rcond),
                format!("{:.6e}", value.reciprocal_pivot_growth),
            )
        },
    );
    #[cfg(not(feature = "klu-benchmark"))]
    let (condition, rcond, growth) = (String::new(), String::new(), String::new());

    // Empty phase fields mean the phase is not separately exposed for this
    // mode. The one-shot faer call includes symbolic and numeric factorization
    // together; its elapsed time is deliberately not labelled `numeric_ms`.
    #[cfg(feature = "klu-benchmark")]
    let klu_backend = backend == KLU_NAME;
    #[cfg(not(feature = "klu-benchmark"))]
    let klu_backend = false;
    let klu_refactor = mode == "same_pattern_refactor_from_1ms";
    let faer_backend = backend == FAER_NAME;
    let faer_one_shot = mode == "one_shot";
    let faer_explicit = mode == "fresh_explicit_phases";
    let faer_reuse_step = mode == "same_pattern_symbolic_reuse_step";
    let reuse_sequence = mode == "same_pattern_symbolic_reuse_sequence";
    let row = [
        "rc_ladder".to_string(),
        format!("{:.9e}", fixture.dt_s),
        fixture.csc.dimension.to_string(),
        fixture.csc.values.len().to_string(),
        backend.to_string(),
        mode.to_string(),
        repetitions.to_string(),
        csv_duration_ms(sample.conversion),
        if klu_backend {
            csv_duration_ms(sample.setup)
        } else {
            String::new()
        },
        if klu_backend || faer_explicit || reuse_sequence {
            csv_duration_ms(sample.symbolic)
        } else {
            String::new()
        },
        if klu_backend || faer_explicit || faer_reuse_step {
            csv_duration_ms(sample.numeric)
        } else {
            String::new()
        },
        if faer_backend && faer_one_shot {
            csv_duration_ms(sample.one_shot)
        } else {
            String::new()
        },
        if klu_refactor {
            csv_duration_ms(sample.refactor)
        } else {
            String::new()
        },
        csv_duration_ms(sample.solve),
        if reuse_sequence {
            String::new()
        } else {
            csv_duration_ms(sample.total)
        },
        format!("{:.6e}", sample.quality.backward_error),
        format!("{:.6e}", sample.quality.voltage_error_v),
        format!("{:.6e}", sample.quality.source_current_error_a),
        condition,
        rcond,
        growth,
    ];
    writeln!(output, "{}", row.join(",")).map_err(|error| error.to_string())
}

fn write_reuse_sequence_summary(
    output: &mut impl Write,
    fixture: &Fixture,
    repetitions: usize,
    sample: Sample,
) -> Result<(), String> {
    let row = [
        "rc_ladder".to_string(),
        "sequence".to_string(),
        fixture.csc.dimension.to_string(),
        fixture.csc.values.len().to_string(),
        FAER_NAME.to_string(),
        "same_pattern_symbolic_reuse_sequence".to_string(),
        repetitions.to_string(),
        csv_duration_ms(sample.conversion),
        String::new(),
        csv_duration_ms(sample.symbolic),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        csv_duration_ms(sample.total),
        format!("{:.6e}", sample.quality.backward_error),
        format!("{:.6e}", sample.quality.voltage_error_v),
        format!("{:.6e}", sample.quality.source_current_error_a),
        String::new(),
        String::new(),
        String::new(),
    ];
    writeln!(output, "{}", row.join(",")).map_err(|error| error.to_string())
}

fn run(args: impl Iterator<Item = String>, mut output: impl Write) -> Result<(), String> {
    let repetitions = parse_repetitions(args)?;
    writeln!(
        output,
        "fixture,dt_s,dimension,nnz,backend,mode,repetitions,conversion_ms,setup_ms,symbolic_ms,numeric_ms,one_shot_ms,refactor_ms,solve_ms,workflow_total_ms,backward_error,max_voltage_error_v,source_current_error_a,condition_estimate_1_norm,rcond_u_diagonal,reciprocal_pivot_growth"
    )
    .map_err(|error| error.to_string())?;

    let base = fixture(INITIAL_DT_S)?;
    let targets = DT_SWEEP_S
        .into_iter()
        .map(fixture)
        .collect::<Result<Vec<_>, _>>()?;
    let mut one_shot_samples = Vec::with_capacity(targets.len());
    let mut explicit_samples = Vec::with_capacity(targets.len());
    let mut reuse_step_samples = Vec::with_capacity(targets.len());
    let mut rsparse_samples = Vec::with_capacity(targets.len());
    for _ in &targets {
        one_shot_samples.push(timing_samples(repetitions)?);
        explicit_samples.push(timing_samples(repetitions)?);
        reuse_step_samples.push(timing_samples(repetitions)?);
        rsparse_samples.push(timing_samples(repetitions)?);
    }
    let mut reuse_sequence_samples = timing_samples(repetitions)?;
    #[cfg(feature = "klu-benchmark")]
    let mut klu_fresh_samples = targets
        .iter()
        .map(|_| timing_samples(repetitions))
        .collect::<Result<Vec<_>, _>>()?;
    #[cfg(feature = "klu-benchmark")]
    let mut klu_refactor_samples = targets
        .iter()
        .map(|_| timing_samples(repetitions))
        .collect::<Result<Vec<_>, _>>()?;

    for _ in 0..repetitions {
        for (index, target) in targets.iter().enumerate() {
            ensure_same_pattern(&base, target)?;
            one_shot_samples[index].push(solve_faer(target)?);
            explicit_samples[index].push(solve_faer_explicit(target)?.0);
            rsparse_samples[index].push(solve_rsparse(target)?);

            #[cfg(feature = "klu-benchmark")]
            {
                klu_fresh_samples[index].push(solve_klu_fresh(target)?);
                klu_refactor_samples[index].push(solve_klu_refactor(&base, target)?);
            }
        }
        let sequence = solve_faer_reuse_sequence(&base, &targets)?;
        for (index, sample) in sequence.steps.into_iter().enumerate() {
            reuse_step_samples[index].push(sample);
        }
        reuse_sequence_samples.push(sequence.summary);
    }

    for (index, target) in targets.iter().enumerate() {
        write_row(
            &mut output,
            target,
            FAER_NAME,
            "one_shot",
            repetitions,
            median_sample(&one_shot_samples[index]),
        )?;
        write_row(
            &mut output,
            target,
            FAER_NAME,
            "fresh_explicit_phases",
            repetitions,
            median_sample(&explicit_samples[index]),
        )?;
        write_row(
            &mut output,
            target,
            FAER_NAME,
            "same_pattern_symbolic_reuse_step",
            repetitions,
            median_sample(&reuse_step_samples[index]),
        )?;
        write_row(
            &mut output,
            target,
            RSPARSE_NAME,
            "fresh",
            repetitions,
            median_sample(&rsparse_samples[index]),
        )?;

        #[cfg(feature = "klu-benchmark")]
        {
            write_row(
                &mut output,
                target,
                KLU_NAME,
                "fresh",
                repetitions,
                median_sample(&klu_fresh_samples[index]),
            )?;
            write_row(
                &mut output,
                target,
                KLU_NAME,
                "same_pattern_refactor_from_1ms",
                repetitions,
                median_sample(&klu_refactor_samples[index]),
            )?;
        }
    }
    write_reuse_sequence_summary(
        &mut output,
        &base,
        repetitions,
        median_sample(&reuse_sequence_samples),
    )?;
    Ok(())
}

fn parse_repetitions(args: impl Iterator<Item = String>) -> Result<usize, String> {
    let mut args = args;
    let Some(first) = args.next() else {
        return Ok(7);
    };
    if first == "--help" || first == "-h" {
        return Err("usage: sparse_rc_ladder_bakeoff [--repetitions 7]".into());
    }
    if first != "--repetitions" {
        return Err(format!("unknown argument {first:?}"));
    }
    let value = args
        .next()
        .ok_or_else(|| "missing --repetitions value".to_string())?;
    if args.next().is_some() {
        return Err("unexpected extra argument".into());
    }
    let repetitions = value
        .parse::<usize>()
        .map_err(|_| "invalid --repetitions value".to_string())?;
    if repetitions == 0 {
        return Err("repetitions must be at least 1".into());
    }
    Ok(repetitions)
}

fn ensure_same_pattern(base: &Fixture, target: &Fixture) -> Result<(), String> {
    if base.csc.dimension != target.csc.dimension
        || base.csc.column_pointers != target.csc.column_pointers
        || base.csc.row_indices != target.csc.row_indices
    {
        return Err("RC-ladder time-step change altered the CSC pattern".into());
    }
    Ok(())
}

fn main() {
    if let Err(error) = run(std::env::args().skip(1), io::stdout().lock()) {
        eprintln!("sparse RC-ladder bakeoff failed: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backward_euler_rc_ladder_solution_matches_original_csc_rows() {
        for dt_s in DT_SWEEP_S {
            let fixture = fixture(dt_s).unwrap();
            let quality = check_solution(&fixture, &fixture.reference).unwrap();
            assert!(quality.backward_error <= BACKWARD_ERROR_LIMIT);
            assert!(quality.voltage_error_v == 0.0);
            assert!(quality.source_current_error_a == 0.0);
        }
    }

    #[test]
    fn faer_and_rsparse_recover_closed_form_backward_euler_state() {
        for dt_s in DT_SWEEP_S {
            let fixture = fixture(dt_s).unwrap();
            for sample in [
                solve_faer(&fixture).unwrap(),
                solve_rsparse(&fixture).unwrap(),
            ] {
                assert!(sample.quality.backward_error <= BACKWARD_ERROR_LIMIT);
                assert!(sample.quality.voltage_error_v <= MAX_VOLTAGE_ERROR_V);
                assert!(sample.quality.source_current_error_a <= MAX_SOURCE_CURRENT_ERROR_A);
            }
        }
    }

    #[test]
    fn faer_one_shot_explicit_fresh_and_symbolic_reuse_match_each_reference() {
        let base = fixture(INITIAL_DT_S).unwrap();
        let targets = DT_SWEEP_S.map(|dt_s| fixture(dt_s).unwrap());
        let reused = solve_faer_reuse_sequence(&base, &targets).unwrap();
        assert_eq!(reused.steps.len(), targets.len());
        assert_eq!(reused.solutions.len(), targets.len());

        for (index, target) in targets.iter().enumerate() {
            let (one_shot, one_shot_solution) = solve_faer_detailed(target).unwrap();
            let (explicit, explicit_solution) = solve_faer_explicit(target).unwrap();
            let reused_quality = reused.steps[index].quality;
            for quality in [one_shot.quality, explicit.quality, reused_quality] {
                assert!(quality.backward_error <= BACKWARD_ERROR_LIMIT);
                assert!(quality.voltage_error_v <= MAX_VOLTAGE_ERROR_V);
                assert!(quality.source_current_error_a <= MAX_SOURCE_CURRENT_ERROR_A);
            }
            for (left, right) in [
                (&one_shot_solution, &explicit_solution),
                (&one_shot_solution, &reused.solutions[index]),
                (&explicit_solution, &reused.solutions[index]),
            ] {
                let voltage_difference = left[..4]
                    .iter()
                    .zip(&right[..4])
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0_f64, f64::max);
                let current_difference = (left[4] - right[4]).abs();
                assert!(voltage_difference <= MAX_VOLTAGE_ERROR_V);
                assert!(current_difference <= MAX_SOURCE_CURRENT_ERROR_A);
            }
        }
    }

    #[test]
    fn time_step_sweep_preserves_the_canonical_mna_pattern() {
        let base = fixture(INITIAL_DT_S).unwrap();
        assert_eq!(base.csc.values.len(), 12);
        for dt_s in DT_SWEEP_S {
            let target = fixture(dt_s).unwrap();
            ensure_same_pattern(&base, &target).unwrap();
            assert_eq!(target.csc.dimension, 5);
        }
        assert!(DT_SWEEP_S
            .iter()
            .map(|dt_s| fixture(*dt_s).unwrap())
            .any(|target| target.csc.values != base.csc.values));
    }

    #[test]
    fn faer_symbolic_reuse_rejects_changed_row_pattern_before_numeric_factorization() {
        let base = fixture(INITIAL_DT_S).unwrap();
        let mut changed = fixture(DT_SWEEP_S[0]).unwrap();
        changed.csc.row_indices[1] = 2;
        validate_csc(&changed.csc).unwrap();
        assert_eq!(changed.csc.dimension, base.csc.dimension);
        assert_eq!(changed.csc.values.len(), base.csc.values.len());
        assert_ne!(changed.csc.row_indices, base.csc.row_indices);
        let error = solve_faer_reuse_sequence(&base, &[changed]).unwrap_err();
        assert!(error.contains("altered the CSC pattern"));
    }

    #[test]
    fn rejects_non_positive_or_non_finite_time_steps() {
        for dt_s in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(fixture(dt_s).is_err());
        }
    }

    #[test]
    fn reports_repetition_argument_errors() {
        assert_eq!(parse_repetitions(std::iter::empty()).unwrap(), 7);
        assert_eq!(
            parse_repetitions(["--repetitions".into(), "3".into()].into_iter()).unwrap(),
            3
        );
        assert!(parse_repetitions(["--repetitions".into(), "0".into()].into_iter()).is_err());
    }

    #[test]
    fn oversized_repetitions_report_allocation_failure_without_panicking() {
        let mut output = Vec::new();
        let repetitions = usize::MAX;
        let error = run(
            ["--repetitions".into(), repetitions.to_string()].into_iter(),
            &mut output,
        )
        .unwrap_err();
        assert!(error.contains("could not reserve"));
        assert_eq!(String::from_utf8(output).unwrap().lines().count(), 1);
    }

    #[cfg(feature = "klu-benchmark")]
    #[test]
    fn klu_fresh_and_same_pattern_refactor_recover_reference_state() {
        let base = fixture(INITIAL_DT_S).unwrap();
        for dt_s in DT_SWEEP_S {
            let target = fixture(dt_s).unwrap();
            let fresh = solve_klu_fresh(&target).unwrap();
            let refactor = solve_klu_refactor(&base, &target).unwrap();
            for quality in [fresh.quality, refactor.quality] {
                assert!(quality.backward_error <= BACKWARD_ERROR_LIMIT);
                assert!(quality.voltage_error_v <= MAX_VOLTAGE_ERROR_V);
                assert!(quality.source_current_error_a <= MAX_SOURCE_CURRENT_ERROR_A);
            }
        }
    }
}
