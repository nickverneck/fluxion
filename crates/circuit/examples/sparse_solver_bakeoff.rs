//! Reproducible one-shot sparse direct-solver comparison for MNA fixtures.
//!
//! The benchmark is intentionally a dev target. `rsparse` is not a production
//! dependency. Both backends are checked against the original unfactored CSC
//! coefficients and RHS outside the timers, including every timed solve.

use std::collections::BTreeMap;
use std::hint::black_box;
use std::io::{self, Write};
use std::time::{Duration, Instant};

#[cfg(feature = "klu-benchmark")]
use electrocad_klu_benchmark_adapter as klu;
use faer::col::Col;
use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use rsparse::data::Sprs;

const FAER_NAME: &str = "faer-0.24.4";
const RSPARSE_NAME: &str = "rsparse-1.2.1";
#[cfg(feature = "klu-benchmark")]
const KLU_NAME: &str = "SuiteSparse-KLU";
const RSPARSE_PIVOT_PREFERENCE: f64 = 1.0e-6;
const BACKWARD_ERROR_LIMIT: f64 = 1.0e-12;
// The manufactured reference state is O(1 V) with a 0.25 A source current.
// These absolute fixture gates preserve 10 decimal places while allowing
// margin for f64 assembly/solve error in the declared coefficient contrast.
// They are not formal forward-error bounds or general solver guarantees.
const MAX_REFERENCE_ERROR_VOLTS: f64 = 1.0e-10;
const MAX_REFERENCE_ERROR_AMPS: f64 = 1.0e-10;

const EDGE_CONDUCTANCE_SIEMENS: f64 = 1.0;
// I = G(V_from - V_to): both endpoint errors contribute to the edge tolerance.
const MAX_EDGE_ERROR_AMPS: f64 = 2.0 * EDGE_CONDUCTANCE_SIEMENS * MAX_REFERENCE_ERROR_VOLTS;

#[derive(Debug)]
struct System {
    entries: Vec<(usize, usize, f64)>,
    rhs: Vec<f64>,
}

/// Canonical f64 CSC source used to construct every backend's input.
#[derive(Debug)]
struct CscMatrix {
    dimension: usize,
    column_pointers: Vec<usize>,
    row_indices: Vec<usize>,
    values: Vec<f64>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    run(std::env::args().skip(1), io::stdout().lock())
}

fn run(
    args: impl Iterator<Item = String>,
    mut output: impl Write,
) -> Result<(), Box<dyn std::error::Error>> {
    let options = Options::parse(args)?;
    check_divider()?;
    check_bridge()?;
    check_vcvs()?;
    eprintln!(
        "Checked 12 V divider, 12 V resistive bridge, and nonsymmetric VCVS fixtures on all configured backends. The divider/bridge require backward error <= 1e-12, node error <= 1e-12 V, and branch-current error <= 1e-15 A; VCVS requires backward error <= 1e-12 and absolute solution error <= 1e-12 SI. Each grid solve requires backward error <= 1e-12, node error <= 1e-10 V, source error <= 1e-10 A and signed 1 S edge error <= 2e-10 A. Contrast is edge/shunt conductance."
    );
    writeln!(
        output,
        "backend,grid_width,dimension,nnz,conductance_contrast,repetitions,convert_ms,setup_ms,one_shot_ms,symbolic_ms,numeric_ms,solve_ms,backward_error,max_voltage_error_v,source_current_error_a"
    )?;

    for &width in &options.widths {
        for &contrast in &options.contrasts {
            let system = make_system(width, contrast)?;
            let csc = canonical_csc(&system)?;
            let (faer_matrix, faer_convert, rsparse_matrix, rsparse_convert) = time_conversions(
                options.repetitions,
                || faer_matrix(&csc),
                || rsparse_matrix(&csc),
            )?;

            let check = |name: &str, solution: &[f64]| {
                checked_grid_quality(name, width, &system.entries, &system.rhs, solution).map_err(
                    |error| format!("grid width {width}, edge/shunt {contrast:e}: {error}"),
                )
            };
            let faer_quality = check(FAER_NAME, &solve_faer(&faer_matrix, &system.rhs)?)?;
            let rsparse_quality =
                check(RSPARSE_NAME, &solve_rsparse(&rsparse_matrix, &system.rhs)?)?;
            let (faer_solve, rsparse_solve) = time_paired_solves(
                options.repetitions,
                || solve_faer(&faer_matrix, &system.rhs),
                || solve_rsparse(&rsparse_matrix, &system.rhs),
                check,
            )?;

            for (name, convert_time, solve_time, quality) in [
                (FAER_NAME, faer_convert, faer_solve, faer_quality),
                (
                    RSPARSE_NAME,
                    rsparse_convert,
                    rsparse_solve,
                    rsparse_quality,
                ),
            ] {
                writeln!(
                    output,
                    "{name},{width},{},{},{contrast:e},{},{:.3},,{:.3},,,,{:.3e},{:.3e},{:.3e}",
                    system.rhs.len(),
                    csc.values.len(),
                    options.repetitions,
                    convert_time.as_secs_f64() * 1.0e3,
                    solve_time.as_secs_f64() * 1.0e3,
                    quality.backward_error,
                    quality.voltage_error,
                    quality.current_error,
                )?;
            }

            #[cfg(feature = "klu-benchmark")]
            {
                let (klu_csc, klu_convert) = time_klu_conversions(options.repetitions, &csc)?;
                let initial = solve_klu(&klu_csc, &system.rhs)?;
                let klu_quality = check(KLU_NAME, &initial.solution)?;
                let (klu_timings, _paired_faer_time) = time_paired_klu_faer(
                    options.repetitions,
                    &klu_csc,
                    &faer_matrix,
                    &system.rhs,
                    check,
                )?;
                writeln!(
                    output,
                    "{KLU_NAME},{width},{},{},{contrast:e},{},{:.3},{:.3},,{:.3},{:.3},{:.3},{:.3e},{:.3e},{:.3e}",
                    system.rhs.len(),
                    csc.values.len(),
                    options.repetitions,
                    klu_convert.as_secs_f64() * 1.0e3,
                    median(klu_timings.setup).as_secs_f64() * 1.0e3,
                    median(klu_timings.symbolic).as_secs_f64() * 1.0e3,
                    median(klu_timings.numeric).as_secs_f64() * 1.0e3,
                    median(klu_timings.solve).as_secs_f64() * 1.0e3,
                    klu_quality.backward_error,
                    klu_quality.voltage_error,
                    klu_quality.current_error,
                )?;
            }
        }
    }
    #[cfg(feature = "klu-benchmark")]
    eprintln!("KLU runtime version: {}", klu_runtime_version()?);
    Ok(())
}

struct Options {
    widths: Vec<usize>,
    contrasts: Vec<f64>,
    repetitions: usize,
}

impl Options {
    fn parse(args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut widths = vec![8, 16, 32, 64];
        let mut contrasts: Vec<f64> = vec![1.0, 1.0e6];
        let mut repetitions = 7;
        let mut args = args;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--widths" => widths = parse_list(&args.next().ok_or("missing --widths value")?)?,
                "--contrasts" => {
                    contrasts = parse_list(&args.next().ok_or("missing --contrasts value")?)?
                }
                "--repetitions" => {
                    repetitions = args
                        .next()
                        .ok_or("missing --repetitions value")?
                        .parse()
                        .map_err(|_| "invalid --repetitions value")?;
                }
                "--help" | "-h" => {
                    return Err("usage: sparse_solver_bakeoff [--widths 8,16,32,64] [--contrasts 1,1000000] [--repetitions 7]".into());
                }
                other => return Err(format!("unknown argument {other:?}")),
            }
        }
        if widths.is_empty() || widths.iter().any(|&width| width < 2) {
            return Err("grid widths must be >= 2".into());
        }
        if contrasts.is_empty()
            || contrasts
                .iter()
                .any(|&contrast| !contrast.is_finite() || contrast < 1.0)
        {
            return Err("conductance contrasts must be finite and >= 1".into());
        }
        if repetitions == 0 {
            return Err("repetitions must be >= 1".into());
        }
        Ok(Self {
            widths,
            contrasts,
            repetitions,
        })
    }
}

fn parse_list<T: std::str::FromStr>(value: &str) -> Result<Vec<T>, String> {
    value
        .split(',')
        .map(|item| {
            item.parse()
                .map_err(|_| format!("invalid list item {item:?}"))
        })
        .collect()
}

fn make_system(width: usize, conductance_contrast: f64) -> Result<System, String> {
    let node_count = width.checked_mul(width).ok_or("grid node count overflow")?;
    let dimension = node_count.checked_add(1).ok_or("MNA order overflow")?;
    let source_row = node_count;
    // Contrast is edge-to-shunt conductance; it is not a condition number.
    let edge_g = EDGE_CONDUCTANCE_SIEMENS;
    let shunt_g = edge_g / conductance_contrast;
    if !shunt_g.is_finite() || shunt_g <= 0.0 {
        return Err(format!(
            "grid width {width}, edge/shunt {conductance_contrast:e}: shunt conductance must be finite and positive, got {shunt_g:e} S"
        ));
    }

    let mut coefficients = BTreeMap::<(usize, usize), f64>::new();
    for node in 0..node_count {
        stamp_conductance(&mut coefficients, Some(node), None, shunt_g);
        let x = node % width;
        let y = node / width;
        if x + 1 < width {
            stamp_conductance(&mut coefficients, Some(node), Some(node + 1), edge_g);
        }
        if y + 1 < width {
            stamp_conductance(&mut coefficients, Some(node), Some(node + width), edge_g);
        }
    }

    for node in 0..node_count {
        let x = node % width;
        let y = node / width;
        let degree = usize::from(x > 0)
            + usize::from(x + 1 < width)
            + usize::from(y > 0)
            + usize::from(y + 1 < width);
        let diagonal = coefficients[&(node, node)];
        if diagonal <= degree as f64 * edge_g {
            return Err(format!(
                "grid width {width}, edge/shunt {conductance_contrast:e}: shunt conductance {shunt_g:e} S rounded away in node {node} diagonal ({diagonal:e} S)"
            ));
        }
    }

    // An ideal 1 V source connects node 0 to ground. This adds the standard
    // symmetric-indefinite MNA incidence block [G B; B^T 0].
    add(&mut coefficients, (0, source_row), 1.0);
    add(&mut coefficients, (source_row, 0), 1.0);

    let entries: Vec<_> = coefficients
        .into_iter()
        .filter(|(_, value)| *value != 0.0)
        .map(|((row, col), value)| (row, col, value))
        .collect();

    // A manufactured exact state makes solution error measurable separately
    // from backward error. It represents a valid network with node-to-ground
    // current sources chosen from the assembled KCL equations.
    let mut reference = vec![0.0; dimension];
    for row in 0..width {
        for col in 0..width {
            let node = row * width + col;
            let row_fraction = row as f64 / (width - 1) as f64;
            let col_fraction = col as f64 / (width - 1) as f64;
            reference[node] = 1.0 + 0.1 * row_fraction + 0.2 * col_fraction;
        }
    }
    // Set a nonzero source current, avoiding a trivial augmented row.
    reference[source_row] = 0.25;
    let mut rhs = vec![0.0; dimension];
    for &(row, col, value) in &entries {
        rhs[row] += value * reference[col];
    }
    if rhs.iter().any(|value| !value.is_finite()) {
        return Err("non-finite generated fixture".into());
    }

    Ok(System { entries, rhs })
}

fn stamp_conductance(
    coefficients: &mut BTreeMap<(usize, usize), f64>,
    positive: Option<usize>,
    negative: Option<usize>,
    conductance: f64,
) {
    if let Some(positive) = positive {
        add(coefficients, (positive, positive), conductance);
    }
    if let Some(negative) = negative {
        add(coefficients, (negative, negative), conductance);
    }
    if let (Some(positive), Some(negative)) = (positive, negative) {
        add(coefficients, (positive, negative), -conductance);
        add(coefficients, (negative, positive), -conductance);
    }
}

fn add(coefficients: &mut BTreeMap<(usize, usize), f64>, key: (usize, usize), value: f64) {
    *coefficients.entry(key).or_default() += value;
}

fn canonical_csc(system: &System) -> Result<CscMatrix, String> {
    let dimension = system.rhs.len();
    let mut columns = vec![Vec::<(usize, f64)>::new(); dimension];
    for &(row, column, value) in &system.entries {
        if row >= dimension || column >= dimension || !value.is_finite() {
            return Err("invalid coefficient while building canonical CSC".into());
        }
        columns[column].push((row, value));
    }

    let mut column_pointers = Vec::with_capacity(dimension + 1);
    let mut row_indices = Vec::with_capacity(system.entries.len());
    let mut values = Vec::with_capacity(system.entries.len());
    column_pointers.push(0);
    for column in &mut columns {
        column.sort_by_key(|&(row, _)| row);
        if column.windows(2).any(|pair| pair[0].0 == pair[1].0) {
            return Err("duplicate coefficient in canonical CSC input".into());
        }
        for &(row, value) in column.iter() {
            row_indices.push(row);
            values.push(value);
        }
        column_pointers.push(row_indices.len());
    }
    Ok(CscMatrix {
        dimension,
        column_pointers,
        row_indices,
        values,
    })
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
    let dimension = csc.dimension;
    let mut matrix = Sprs {
        nzmax: csc.values.len(),
        m: dimension,
        n: dimension,
        p: Vec::with_capacity(dimension + 1),
        i: Vec::with_capacity(csc.values.len()),
        x: Vec::with_capacity(csc.values.len()),
    };
    for &pointer in &csc.column_pointers {
        matrix
            .p
            .push(isize::try_from(pointer).map_err(|_| "fixture too large")?);
    }
    matrix.i = csc.row_indices.clone();
    matrix.x = csc.values.clone();
    Ok(matrix)
}

fn solve_faer(matrix: &SparseColMat<usize, f64>, rhs: &[f64]) -> Result<Vec<f64>, String> {
    let factorization = matrix.sp_lu().map_err(|error| format!("{error:?}"))?;
    let b = Col::from_fn(rhs.len(), |index| rhs[index]);
    let x = factorization.solve(&b);
    Ok(x.iter().copied().collect())
}

fn solve_rsparse(matrix: &Sprs<f64>, rhs: &[f64]) -> Result<Vec<f64>, String> {
    let mut solution = rhs.to_vec();
    rsparse::lusol(
        matrix,
        &mut solution,
        1, // Approximate minimum degree ordering of A^T A.
        RSPARSE_PIVOT_PREFERENCE,
    )
    .map_err(|error| error.to_string())?;
    Ok(solution)
}

fn time_conversions<F, R>(
    repetitions: usize,
    mut convert_faer: impl FnMut() -> Result<F, String>,
    mut convert_rsparse: impl FnMut() -> Result<R, String>,
) -> Result<(F, Duration, R, Duration), String> {
    let mut faer_samples = timing_samples(repetitions)?;
    let mut rsparse_samples = timing_samples(repetitions)?;
    let mut faer_last = None;
    let mut rsparse_last = None;
    for iteration in 0..repetitions {
        if iteration % 2 == 0 {
            let start = Instant::now();
            let converted = black_box(convert_faer()?);
            let elapsed = start.elapsed();
            drop(faer_last.replace(converted));
            faer_samples.push(elapsed);

            let start = Instant::now();
            let converted = black_box(convert_rsparse()?);
            let elapsed = start.elapsed();
            drop(rsparse_last.replace(converted));
            rsparse_samples.push(elapsed);
        } else {
            let start = Instant::now();
            let converted = black_box(convert_rsparse()?);
            let elapsed = start.elapsed();
            drop(rsparse_last.replace(converted));
            rsparse_samples.push(elapsed);

            let start = Instant::now();
            let converted = black_box(convert_faer()?);
            let elapsed = start.elapsed();
            drop(faer_last.replace(converted));
            faer_samples.push(elapsed);
        }
    }
    Ok((
        faer_last.expect("repetitions checked"),
        median(faer_samples),
        rsparse_last.expect("repetitions checked"),
        median(rsparse_samples),
    ))
}

fn time_paired_solves(
    repetitions: usize,
    mut solve_faer: impl FnMut() -> Result<Vec<f64>, String>,
    mut solve_rsparse: impl FnMut() -> Result<Vec<f64>, String>,
    check: impl Fn(&str, &[f64]) -> Result<Quality, String>,
) -> Result<(Duration, Duration), String> {
    let mut faer_samples = timing_samples(repetitions)?;
    let mut rsparse_samples = timing_samples(repetitions)?;
    for iteration in 0..repetitions {
        let ((faer_elapsed, faer_solution), (rsparse_elapsed, rsparse_solution)) =
            if iteration % 2 == 0 {
                (
                    time_solve(&mut solve_faer)?,
                    time_solve(&mut solve_rsparse)?,
                )
            } else {
                let rsparse_result = time_solve(&mut solve_rsparse)?;
                (time_solve(&mut solve_faer)?, rsparse_result)
            };
        check(FAER_NAME, &faer_solution)?;
        check(RSPARSE_NAME, &rsparse_solution)?;
        faer_samples.push(faer_elapsed);
        rsparse_samples.push(rsparse_elapsed);
    }
    Ok((median(faer_samples), median(rsparse_samples)))
}

fn timing_samples(repetitions: usize) -> Result<Vec<Duration>, String> {
    let mut samples = Vec::new();
    samples
        .try_reserve_exact(repetitions)
        .map_err(|error| format!("could not reserve {repetitions} timing samples: {error}"))?;
    Ok(samples)
}

fn time_solve(
    solve: impl FnOnce() -> Result<Vec<f64>, String>,
) -> Result<(Duration, Vec<f64>), String> {
    let start = Instant::now();
    let solution = solve()?;
    let elapsed = start.elapsed();
    Ok((elapsed, black_box(solution)))
}

#[derive(Clone, Copy, Debug)]
struct Quality {
    backward_error: f64,
    voltage_error: f64,
    current_error: f64,
}

fn checked_grid_quality(
    name: &str,
    width: usize,
    entries: &[(usize, usize, f64)],
    rhs: &[f64],
    solution: &[f64],
) -> Result<Quality, String> {
    let backward_error = checked_backward_error(name, entries, rhs, solution)?;
    let intervals = (width - 1) as f64;
    let expected_right_amps = -0.2 / intervals;
    let expected_down_amps = -0.1 / intervals;
    let mut voltage_error = 0.0_f64;
    let mut edge_error = 0.0_f64;
    for row in 0..width {
        for col in 0..width {
            let node = row * width + col;
            let voltage = solution[node];
            let expected = 1.0 + (0.1 * row as f64 + 0.2 * col as f64) / intervals;
            voltage_error = voltage_error.max((voltage - expected).abs());
            if col + 1 < width {
                let right = EDGE_CONDUCTANCE_SIEMENS * (voltage - solution[node + 1]);
                edge_error = edge_error.max((right - expected_right_amps).abs());
            }
            if row + 1 < width {
                let down = EDGE_CONDUCTANCE_SIEMENS * (voltage - solution[node + width]);
                edge_error = edge_error.max((down - expected_down_amps).abs());
            }
        }
    }
    let current_error = (solution[width * width] - 0.25).abs();
    if voltage_error > MAX_REFERENCE_ERROR_VOLTS
        || current_error > MAX_REFERENCE_ERROR_AMPS
        || edge_error > MAX_EDGE_ERROR_AMPS
    {
        return Err(format!(
            "{name} grid width {width}: maximum node error {voltage_error:e} V, source error {current_error:e} A, maximum edge error {edge_error:e} A"
        ));
    }
    Ok(Quality {
        backward_error,
        voltage_error,
        current_error,
    })
}

fn checked_backward_error(
    name: &str,
    entries: &[(usize, usize, f64)],
    rhs: &[f64],
    solution: &[f64],
) -> Result<f64, String> {
    if solution.len() != rhs.len() {
        return Err(format!(
            "{name} returned {} unknowns, expected {}",
            solution.len(),
            rhs.len()
        ));
    }
    if let Some(index) = solution.iter().position(|value| !value.is_finite()) {
        return Err(format!("{name} returned a non-finite unknown at {index}"));
    }

    // eta = max_i |b_i - (Ax)_i| / (|b_i| + (|A||x|)_i), using the original
    // unfactored fixture coefficients and RHS for every solver. Test each row before reducing the maximum
    // because f64::max can silently discard NaN, and finite / infinity is zero.
    let mut product = vec![0.0; rhs.len()];
    let mut magnitude = vec![0.0; rhs.len()];
    for &(row, column, value) in entries {
        let term = value * solution[column];
        product[row] += term;
        magnitude[row] += term.abs();
    }
    let mut error = 0.0_f64;
    for row in 0..rhs.len() {
        let residual = (rhs[row] - product[row]).abs();
        let denominator = rhs[row].abs() + magnitude[row];
        if !residual.is_finite() || !denominator.is_finite() {
            return Err(format!(
                "{name} non-finite residual or denominator in row {row}"
            ));
        }
        if residual == 0.0 && denominator == 0.0 {
            continue;
        }
        let ratio = residual / denominator;
        if !ratio.is_finite() || ratio > BACKWARD_ERROR_LIMIT {
            return Err(format!(
                "{name} row {row} backward error {ratio:e} exceeds {BACKWARD_ERROR_LIMIT:e}"
            ));
        }
        error = error.max(ratio);
    }
    Ok(error)
}

fn check_divider() -> Result<(), String> {
    // Unknowns are supply voltage, output voltage and source current (+ to -).
    // Stamp 1 kΩ from supply to output, 2 kΩ from output to ground and a 12 V
    // source. The two KCL rows have zero external current injection, so this
    // RHS is independent of both the solver and the manufactured grid state.
    let upper = 1.0 / 1_000.0;
    let lower = 1.0 / 2_000.0;
    let system = System {
        entries: vec![
            (0, 0, upper),
            (0, 1, -upper),
            (0, 2, 1.0),
            (1, 0, -upper),
            (1, 1, upper + lower),
            (2, 0, 1.0),
        ],
        rhs: vec![0.0, 0.0, 12.0],
    };
    let csc = canonical_csc(&system)?;
    let matrix = faer_matrix(&csc)?;
    #[allow(unused_mut)]
    let mut solutions = vec![
        (FAER_NAME, solve_faer(&matrix, &system.rhs)?),
        (
            RSPARSE_NAME,
            solve_rsparse(&rsparse_matrix(&csc)?, &system.rhs)?,
        ),
    ];
    #[cfg(feature = "klu-benchmark")]
    solutions.push((KLU_NAME, solve_klu(&klu_csc(&csc)?, &system.rhs)?.solution));
    for (name, solution) in solutions {
        checked_backward_error(name, &system.entries, &system.rhs, &solution)?;
        // An ideal DC series divider gives 12/3000 = 4 mA toward ground and
        // 8 V at the junction. Match the existing well-scaled DC fixture gates.
        for (quantity, actual, expected, tolerance) in [
            ("output voltage (V)", solution[1], 8.0, 1.0e-12),
            (
                "upper current (A)",
                (solution[0] - solution[1]) * upper,
                0.004,
                1.0e-15,
            ),
            ("lower current (A)", solution[1] * lower, 0.004, 1.0e-15),
            ("source current (A)", solution[2], -0.004, 1.0e-15),
        ] {
            if (actual - expected).abs() > tolerance {
                return Err(format!(
                    "{name} divider {quantity}: got {actual:e}, expected {expected:e} within {tolerance:e}"
                ));
            }
        }
    }
    Ok(())
}

fn make_bridge_system() -> System {
    // Unknowns are [v_supply, v_a, v_b, i_source]. The ideal source enforces
    // v_supply = 12 V. The network has two source-to-ground legs (1 kΩ/2 kΩ
    // and 1.5 kΩ/1 kΩ) joined by a 1 kΩ bridge from node A to node B. Source
    // current is positive from the source's positive terminal to ground.
    let upper_a = 1.0 / 1_000.0;
    let lower_a = 1.0 / 2_000.0;
    let upper_b = 1.0 / 1_500.0;
    let lower_b = 1.0 / 1_000.0;
    let bridge = 1.0 / 1_000.0;
    System {
        entries: vec![
            // Supply KCL: upper-leg currents plus source branch current.
            (0, 0, upper_a + upper_b),
            (0, 1, -upper_a),
            (0, 2, -upper_b),
            (0, 3, 1.0),
            // Node A KCL.
            (1, 0, -upper_a),
            (1, 1, upper_a + lower_a + bridge),
            (1, 2, -bridge),
            // Node B KCL.
            (2, 0, -upper_b),
            (2, 1, -bridge),
            (2, 2, upper_b + lower_b + bridge),
            // Ideal source voltage constraint.
            (3, 0, 1.0),
        ],
        rhs: vec![0.0, 0.0, 0.0, 12.0],
    }
}

fn check_bridge() -> Result<(), String> {
    // Solving the two node equations gives
    //   15 v_a - 6 v_b = 72, -6 v_a + 16 v_b = 48,
    // hence v_a = 120/17 V and v_b = 96/17 V. Branch currents follow
    // directly from Ohm's law; the source branch current is negative because
    // its declared positive direction is into the source while it supplies
    // the network.
    const REFERENCE: [f64; 4] = [12.0, 120.0 / 17.0, 96.0 / 17.0, -39.0 / 4_250.0];
    const MAX_VOLTAGE_ERROR: f64 = 1.0e-12;
    const MAX_CURRENT_ERROR: f64 = 1.0e-15;

    let system = make_bridge_system();
    let csc = canonical_csc(&system)?;
    let matrix = faer_matrix(&csc)?;
    #[allow(unused_mut)]
    let mut solutions = vec![
        (FAER_NAME, solve_faer(&matrix, &system.rhs)?),
        (
            RSPARSE_NAME,
            solve_rsparse(&rsparse_matrix(&csc)?, &system.rhs)?,
        ),
    ];
    #[cfg(feature = "klu-benchmark")]
    solutions.push((KLU_NAME, solve_klu(&klu_csc(&csc)?, &system.rhs)?.solution));

    let g_upper_a = 1.0 / 1_000.0;
    let g_lower_a = 1.0 / 2_000.0;
    let g_upper_b = 1.0 / 1_500.0;
    let g_lower_b = 1.0 / 1_000.0;
    let g_bridge = 1.0 / 1_000.0;
    for (name, solution) in solutions {
        checked_backward_error(name, &system.entries, &system.rhs, &solution)?;
        for (quantity, actual, expected, tolerance) in [
            (
                "supply voltage (V)",
                solution[0],
                REFERENCE[0],
                MAX_VOLTAGE_ERROR,
            ),
            (
                "node A voltage (V)",
                solution[1],
                REFERENCE[1],
                MAX_VOLTAGE_ERROR,
            ),
            (
                "node B voltage (V)",
                solution[2],
                REFERENCE[2],
                MAX_VOLTAGE_ERROR,
            ),
            (
                "source current (A)",
                solution[3],
                REFERENCE[3],
                MAX_CURRENT_ERROR,
            ),
            (
                "source-to-A current (A)",
                (solution[0] - solution[1]) * g_upper_a,
                21.0 / 4_250.0,
                MAX_CURRENT_ERROR,
            ),
            (
                "A-to-ground current (A)",
                solution[1] * g_lower_a,
                3.0 / 850.0,
                MAX_CURRENT_ERROR,
            ),
            (
                "source-to-B current (A)",
                (solution[0] - solution[2]) * g_upper_b,
                18.0 / 4_250.0,
                MAX_CURRENT_ERROR,
            ),
            (
                "B-to-ground current (A)",
                solution[2] * g_lower_b,
                24.0 / 4_250.0,
                MAX_CURRENT_ERROR,
            ),
            (
                "A-to-B bridge current (A)",
                (solution[1] - solution[2]) * g_bridge,
                6.0 / 4_250.0,
                MAX_CURRENT_ERROR,
            ),
        ] {
            if (actual - expected).abs() > tolerance {
                return Err(format!(
                    "{name} resistive bridge {quantity}: got {actual:e}, expected {expected:e} within {tolerance:e}"
                ));
            }
        }
    }
    Ok(())
}

fn make_vcvs_system() -> System {
    // Unknowns are [v1 (V), v2 (V), i_v (A)]. The 1 S resistor from node 1
    // to ground and a 1 A current injection into node 1 give v1 = 1 V. At
    // node 2, a 0.5 S shunt and the VCVS output branch current i_v (positive
    // from node 2 to ground) satisfy 0.5*v2 + i_v = 0 A. The dependent source
    // enforces v2 - 2*v1 = 0 V.
    //
    // This is intentionally a nonsymmetric MNA matrix: a VCVS's controlling
    // voltage appears in its constraint row but not in the control node's
    // KCL row. Do not symmetrize it for any backend.
    System {
        entries: vec![
            (0, 0, 1.0),
            (1, 1, 0.5),
            (1, 2, 1.0),
            (2, 0, -2.0),
            (2, 1, 1.0),
        ],
        rhs: vec![1.0, 0.0, 0.0],
    }
}

fn is_nonsymmetric(entries: &[(usize, usize, f64)], dimension: usize) -> bool {
    let coefficient = |row, column| {
        entries
            .iter()
            .find_map(|&(entry_row, entry_column, value)| {
                (entry_row == row && entry_column == column).then_some(value)
            })
            .unwrap_or(0.0)
    };
    (0..dimension).any(|row| {
        (0..dimension).any(|column| coefficient(row, column) != coefficient(column, row))
    })
}

fn check_vcvs() -> Result<(), String> {
    const MAX_REFERENCE_ERROR: f64 = 1.0e-12;
    const REFERENCE: [f64; 3] = [1.0, 2.0, -1.0];

    let system = make_vcvs_system();
    if !is_nonsymmetric(&system.entries, system.rhs.len()) {
        return Err("VCVS fixture unexpectedly has a symmetric MNA matrix".into());
    }
    let csc = canonical_csc(&system)?;
    let faer = faer_matrix(&csc)?;
    let rsparse = rsparse_matrix(&csc)?;
    #[allow(unused_mut)]
    let mut solutions = vec![
        (FAER_NAME, solve_faer(&faer, &system.rhs)?),
        (RSPARSE_NAME, solve_rsparse(&rsparse, &system.rhs)?),
    ];
    #[cfg(feature = "klu-benchmark")]
    solutions.push((KLU_NAME, solve_klu(&klu_csc(&csc)?, &system.rhs)?.solution));

    for (name, solution) in solutions {
        let error = checked_backward_error(name, &system.entries, &system.rhs, &solution)?;
        if error > BACKWARD_ERROR_LIMIT {
            return Err(format!(
                "{name} VCVS backward error {error:e} exceeds {BACKWARD_ERROR_LIMIT:e}"
            ));
        }
        for (index, (&actual, &expected)) in solution.iter().zip(&REFERENCE).enumerate() {
            if (actual - expected).abs() > MAX_REFERENCE_ERROR {
                let quantity = if index < 2 {
                    "voltage (V)"
                } else {
                    "branch current (A)"
                };
                return Err(format!(
                    "{name} VCVS unknown {index} {quantity}: got {actual:e}, expected {expected:e} within {MAX_REFERENCE_ERROR:e}"
                ));
            }
        }
    }
    Ok(())
}

#[cfg(feature = "klu-benchmark")]
#[derive(Debug)]
struct KluCsc {
    inner: klu::CscMatrix,
}

#[cfg(feature = "klu-benchmark")]
fn klu_csc(csc: &CscMatrix) -> Result<KluCsc, String> {
    Ok(KluCsc {
        inner: klu::CscMatrix::new(
            csc.dimension,
            &csc.column_pointers,
            &csc.row_indices,
            &csc.values,
        )
        .map_err(|error| error.to_string())?,
    })
}

#[cfg(feature = "klu-benchmark")]
fn time_klu_conversions(repetitions: usize, csc: &CscMatrix) -> Result<(KluCsc, Duration), String> {
    let mut samples = timing_samples(repetitions)?;
    let mut last = None;
    for _ in 0..repetitions {
        let start = Instant::now();
        let converted = black_box(klu_csc(csc)?);
        samples.push(start.elapsed());
        drop(last.replace(converted));
    }
    Ok((last.expect("repetitions checked"), median(samples)))
}

#[cfg(feature = "klu-benchmark")]
struct KluSample {
    setup: Duration,
    symbolic: Duration,
    numeric: Duration,
    solve: Duration,
    solution: Vec<f64>,
}

#[cfg(feature = "klu-benchmark")]
fn solve_klu(matrix: &KluCsc, rhs: &[f64]) -> Result<KluSample, String> {
    if matrix.inner.dimension() != rhs.len() {
        return Err("KLU matrix and RHS dimensions differ".into());
    }
    let start = Instant::now();
    let mut session =
        klu::KluSession::new(matrix.inner.dimension()).map_err(|error| error.to_string())?;
    let setup = start.elapsed();

    let symbolic = session
        .analyze_timed(&matrix.inner)
        .map_err(|error| error.to_string())?;

    let numeric = session
        .factor_timed(&matrix.inner)
        .map_err(|error| error.to_string())?;

    let mut solution = rhs.to_vec();
    let solve = session
        .solve_in_place_timed(&mut solution)
        .map_err(|error| error.to_string())?;
    Ok(KluSample {
        setup,
        symbolic,
        numeric,
        solve,
        solution,
    })
}

#[cfg(feature = "klu-benchmark")]
struct KluTimingSamples {
    setup: Vec<Duration>,
    symbolic: Vec<Duration>,
    numeric: Vec<Duration>,
    solve: Vec<Duration>,
}

#[cfg(feature = "klu-benchmark")]
fn time_paired_klu_faer(
    repetitions: usize,
    klu_matrix: &KluCsc,
    faer_matrix: &SparseColMat<usize, f64>,
    rhs: &[f64],
    check: impl Fn(&str, &[f64]) -> Result<Quality, String>,
) -> Result<(KluTimingSamples, Duration), String> {
    let mut klu_samples = KluTimingSamples {
        setup: timing_samples(repetitions)?,
        symbolic: timing_samples(repetitions)?,
        numeric: timing_samples(repetitions)?,
        solve: timing_samples(repetitions)?,
    };
    let mut faer_samples = timing_samples(repetitions)?;
    for iteration in 0..repetitions {
        let run_klu = || -> Result<KluSample, String> {
            let sample = solve_klu(klu_matrix, rhs)?;
            check(KLU_NAME, &sample.solution)?;
            Ok(sample)
        };
        let run_faer = || -> Result<(Duration, Vec<f64>), String> {
            let (elapsed, solution) = time_solve(|| solve_faer(faer_matrix, rhs))?;
            check(FAER_NAME, &solution)?;
            Ok((elapsed, solution))
        };
        let (klu_sample, faer_elapsed) = if iteration % 2 == 0 {
            let klu_sample = run_klu()?;
            let (faer_elapsed, _) = run_faer()?;
            (klu_sample, faer_elapsed)
        } else {
            let (faer_elapsed, _) = run_faer()?;
            (run_klu()?, faer_elapsed)
        };
        klu_samples.setup.push(klu_sample.setup);
        klu_samples.symbolic.push(klu_sample.symbolic);
        klu_samples.numeric.push(klu_sample.numeric);
        klu_samples.solve.push(klu_sample.solve);
        faer_samples.push(faer_elapsed);
    }
    Ok((klu_samples, median(faer_samples)))
}

#[cfg(feature = "klu-benchmark")]
fn klu_runtime_version() -> Result<String, String> {
    let version = klu::runtime_version();
    if version.iter().any(|part| *part < 0) {
        return Err(format!("invalid KLU runtime version: {version:?}"));
    }
    Ok(format!("{}.{}.{}", version[0], version[1], version[2]))
}

fn median(mut samples: Vec<Duration>) -> Duration {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sparse_lu_backends_recover_manufactured_mna_state() {
        // The generated reference is exactly specified before f64 assembly.
        // At O(1 V) / 0.25 A, absolute 1e-10 SI limits guard ten decimal
        // places across contrasts 1 to 1e6; these are fixture checks, not
        // condition-based forward-error guarantees.
        for contrast in [1.0, 1.0e3, 1.0e6] {
            let system = make_system(8, contrast).expect("valid fixture");
            let csc = canonical_csc(&system).unwrap();
            let matrix = faer_matrix(&csc).unwrap();
            let faer_solution = solve_faer(&matrix, &system.rhs).unwrap();
            let rsparse_solution =
                solve_rsparse(&rsparse_matrix(&csc).unwrap(), &system.rhs).unwrap();
            for solution in [&faer_solution, &rsparse_solution] {
                checked_grid_quality("test", 8, &system.entries, &system.rhs, solution).unwrap();
            }
        }
    }

    #[test]
    fn both_backends_recover_independent_divider() {
        check_divider().unwrap();
    }

    #[test]
    fn both_sparse_lu_backends_recover_hand_derived_resistive_bridge() {
        let system = make_bridge_system();
        assert_eq!(system.rhs, [0.0, 0.0, 0.0, 12.0]);
        assert_eq!(system.entries.len(), 11);
        check_bridge().unwrap();
    }

    #[test]
    fn sparse_lu_backends_recover_hand_stamped_nonsymmetric_vcvs() {
        let system = make_vcvs_system();
        assert_eq!(system.rhs, [1.0, 0.0, 0.0]);
        assert!(is_nonsymmetric(&system.entries, system.rhs.len()));
        assert_eq!(system.entries.len(), 5);
        check_vcvs().unwrap();
    }

    #[test]
    fn weak_shunt_coefficient_contrast_grid_passes_backward_error() {
        // A 1e-12 S shunt stresses coefficient contrast against the 1 S
        // edges. The ideal 1 V source at node 0 anchors the network, so this
        // fixture is not described as near-floating and makes no condition
        // number claim. The original-equation backward error is the gate.
        let system = make_system(4, 1.0e12).expect("finite shunt remains stamped");
        let csc = canonical_csc(&system).unwrap();
        let faer_solution = solve_faer(&faer_matrix(&csc).unwrap(), &system.rhs).unwrap();
        let rsparse_solution = solve_rsparse(&rsparse_matrix(&csc).unwrap(), &system.rhs).unwrap();
        for (name, solution) in [
            (FAER_NAME, faer_solution.as_slice()),
            (RSPARSE_NAME, rsparse_solution.as_slice()),
        ] {
            let error =
                checked_backward_error(name, &system.entries, &system.rhs, solution).unwrap();
            assert!(error <= BACKWARD_ERROR_LIMIT);
        }
    }

    fn near_floating_system(shunt_siemens: f64) -> System {
        assert!(shunt_siemens.is_finite() && shunt_siemens >= 0.0);
        let g = 1.0_f64;
        let diagonal = g + shunt_siemens;
        System {
            // Unknowns are [V0, V1] in volts. Each row is KCL in amperes.
            // The edge resistor contributes the symmetric off-diagonal terms;
            // equal conductance shunts provide the common-mode reference.
            entries: vec![(0, 0, diagonal), (0, 1, -g), (1, 0, -g), (1, 1, diagonal)],
            // Manufacture b = A x* for x* = [1 V, 0 V].
            rhs: vec![diagonal, -g],
        }
    }

    fn singular_backend_outcome(name: &str, result: Result<Vec<f64>, String>, system: &System) {
        match result {
            Err(error) => eprintln!("epsilon=0 S backend={name} outcome=error:{error}"),
            Ok(solution) => match solution.iter().position(|value| !value.is_finite()) {
                Some(index) => eprintln!(
                    "epsilon=0 S backend={name} outcome=nonfinite-unknown:{index}"
                ),
                None => match checked_backward_error(
                    name,
                    &system.entries,
                    &system.rhs,
                    &solution,
                ) {
                    Ok(error) => eprintln!(
                        "epsilon=0 S backend={name} outcome=finite-compatible-nonunique eta={error:.3e}"
                    ),
                    Err(error) => eprintln!(
                        "epsilon=0 S backend={name} outcome=finite-but-not-accepted:{error}"
                    ),
                },
            },
        }
    }

    #[test]
    fn near_floating_two_node_resistors_compare_sparse_backend_quality_without_claiming_rank_detection(
    ) {
        const SHUNTS_SIEMENS: [f64; 4] = [1.0e-6, 1.0e-9, 1.0e-12, 0.0];
        // At the 1 V reference, this keeps eight decimal places and is about
        // 45 * kappa_2 * binary64 unit-roundoff for kappa_2 ~= 2e6. That is a
        // fixture margin, not a formal forward-error bound.
        const MODERATE_CONDITION_FORWARD_TOLERANCE_VOLTS: f64 = 1.0e-8;
        const REFERENCE: [f64; 2] = [1.0, 0.0];
        let g = 1.0_f64;
        let null_mode = [1.0_f64, 1.0];
        let differential_mode = [1.0_f64, -1.0];
        let mut fixed_pattern = None;

        for epsilon in SHUNTS_SIEMENS {
            let system = near_floating_system(epsilon);
            let csc = canonical_csc(&system).unwrap();
            assert_eq!(csc.dimension, 2);
            assert_eq!(csc.values.len(), 4);
            assert!(csc.values.iter().all(|value| *value != 0.0));
            let pattern = (csc.column_pointers.clone(), csc.row_indices.clone());
            if let Some(expected) = &fixed_pattern {
                assert_eq!(&pattern, expected, "the CSC pattern is fixed through sweep");
            } else {
                fixed_pattern = Some(pattern);
            }

            let diagonal = g + epsilon;
            let lambda_common = diagonal - g;
            let lambda_differential = diagonal + g;
            // These are the eigenvalues of the actual f64 matrix, using its
            // rounded assembled diagonal rather than the nominal epsilon.
            let apply_matrix = |state: [f64; 2]| {
                [
                    diagonal * state[0] - g * state[1],
                    -g * state[0] + diagonal * state[1],
                ]
            };
            let common_image = apply_matrix(null_mode);
            let differential_image = apply_matrix(differential_mode);
            assert_eq!(common_image, [lambda_common, lambda_common]);
            assert_eq!(
                differential_image,
                [lambda_differential, -lambda_differential]
            );
            assert_eq!(system.rhs, apply_matrix(REFERENCE));

            if epsilon == 0.0 {
                // The full four-entry pattern remains present, but the exact
                // common-mode nullspace makes this compatible matrix rank 1.
                assert_eq!(lambda_common, 0.0);
                assert_eq!(lambda_differential, 2.0 * g);
                assert_eq!(apply_matrix(null_mode), [0.0, 0.0]);
                assert_eq!(system.rhs, [g, -g]);
                assert_eq!(apply_matrix([2.0, 1.0]), [g, -g]);

                singular_backend_outcome(
                    FAER_NAME,
                    solve_faer(&faer_matrix(&csc).unwrap(), &system.rhs),
                    &system,
                );
                singular_backend_outcome(
                    RSPARSE_NAME,
                    solve_rsparse(&rsparse_matrix(&csc).unwrap(), &system.rhs),
                    &system,
                );
                continue;
            }

            assert!(lambda_common > 0.0);
            let spectral_condition = lambda_differential / lambda_common;
            assert!(spectral_condition.is_finite() && spectral_condition >= 1.0);
            let moderate_condition = epsilon == 1.0e-6;
            if moderate_condition {
                assert!(spectral_condition < 3.0e6);
            }

            let faer_solution = solve_faer(&faer_matrix(&csc).unwrap(), &system.rhs).unwrap();
            let rsparse_solution =
                solve_rsparse(&rsparse_matrix(&csc).unwrap(), &system.rhs).unwrap();
            for (name, solution) in [
                (FAER_NAME, faer_solution.as_slice()),
                (RSPARSE_NAME, rsparse_solution.as_slice()),
            ] {
                assert_eq!(solution.len(), 2);
                assert!(solution.iter().all(|value| value.is_finite()));
                // Retain the bake-off's standard original-row backward-error
                // gate; it does not bound conditioning-sensitive forward error.
                let backward_error =
                    checked_backward_error(name, &system.entries, &system.rhs, solution).unwrap();
                assert!(backward_error <= BACKWARD_ERROR_LIMIT);
                let forward_error = solution
                    .iter()
                    .zip(REFERENCE)
                    .map(|(actual, expected)| (actual - expected).abs())
                    .fold(0.0_f64, f64::max);
                if moderate_condition {
                    assert!(
                        forward_error <= MODERATE_CONDITION_FORWARD_TOLERANCE_VOLTS,
                        "{name} epsilon={epsilon:e} S forward error {forward_error:e} V exceeds fixture tolerance"
                    );
                }
                eprintln!(
                    "epsilon={epsilon:e} S backend={name} reference_rank=2 kappa2={spectral_condition:.6e} eta={backward_error:.6e} forward_error={forward_error:.6e} V forward_gate={}",
                    if moderate_condition {
                        MODERATE_CONDITION_FORWARD_TOLERANCE_VOLTS.to_string()
                    } else {
                        "reported-only".to_owned()
                    }
                );
            }
        }
    }

    #[cfg(feature = "klu-benchmark")]
    #[test]
    fn klu_recovers_manufactured_grid_state_divider_and_resistive_bridge() {
        for contrast in [1.0, 1.0e3, 1.0e6] {
            let system = make_system(8, contrast).expect("valid fixture");
            let csc = canonical_csc(&system).unwrap();
            let solution = solve_klu(&klu_csc(&csc).unwrap(), &system.rhs)
                .unwrap()
                .solution;
            checked_grid_quality(KLU_NAME, 8, &system.entries, &system.rhs, &solution).unwrap();
        }
        check_divider().unwrap();
        check_bridge().unwrap();
    }

    #[cfg(feature = "klu-benchmark")]
    #[test]
    fn klu_weak_shunt_grid_has_finite_diagnostics_and_small_equation_error() {
        let system = make_system(4, 1.0e12).expect("finite shunt remains stamped");
        let csc = canonical_csc(&system).unwrap();
        let matrix = klu_csc(&csc).unwrap();
        let mut session = klu::KluSession::new(matrix.inner.dimension()).unwrap();
        session.analyze(&matrix.inner).unwrap();
        session.factor(&matrix.inner).unwrap();
        let solution = session.solve(&system.rhs).unwrap();
        let error =
            checked_backward_error(KLU_NAME, &system.entries, &system.rhs, &solution).unwrap();
        let diagnostics = session.diagnostics(&matrix.inner).unwrap();
        assert!(error <= BACKWARD_ERROR_LIMIT);
        assert!(diagnostics.condition_number_1_norm_estimate.is_finite());
        assert!(diagnostics.reciprocal_u_diagonal_ratio_rcond.is_finite());
        assert!(diagnostics.reciprocal_pivot_growth.is_finite());
    }

    #[test]
    fn rejects_grid_when_shunt_rounds_away() {
        // Every node of a width-2 grid has two 1 S edges. Adding 1 S or
        // 1e-6 S keeps its diagonal strictly above the exact 2 S edge sum.
        // A 1e-16 S shunt is below half an f64 ULP at 2 S and disappears.
        for contrast in [1.0, 1.0e6] {
            make_system(2, contrast).expect("shunt survives assembly");
        }
        let error = make_system(2, 1.0e16).unwrap_err();
        assert!(error.contains("shunt conductance 1e-16 S rounded away"));
        assert!(error.contains("node 0 diagonal (2e0 S)"));
    }

    #[test]
    fn oversized_repetitions_return_error_without_timing_rows() {
        let repetitions = usize::MAX;
        let args = [
            "--widths".into(),
            "2".into(),
            "--repetitions".into(),
            repetitions.to_string(),
        ];
        let mut output = Vec::new();
        let error = run(args.into_iter(), &mut output).unwrap_err().to_string();
        assert!(error.contains(&format!("could not reserve {repetitions} timing samples")));
        let output = String::from_utf8(output).unwrap();
        assert!(output.starts_with("backend,grid_width,"));
        assert_eq!(output.lines().count(), 1);
    }

    #[test]
    fn rejects_malformed_and_non_finite_solutions_before_residual_evaluation() {
        let system = make_system(2, 1.0).unwrap();
        for len in [system.rhs.len() - 1, system.rhs.len() + 1] {
            let error =
                checked_backward_error("test", &system.entries, &system.rhs, &vec![0.0; len])
                    .unwrap_err();
            assert!(error.contains("unknowns, expected"));
        }
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut solution = vec![0.0; system.rhs.len()];
            *solution.last_mut().unwrap() = invalid;
            let error = checked_backward_error("test", &system.entries, &system.rhs, &solution)
                .unwrap_err();
            assert!(error.contains("non-finite unknown"));
        }
    }

    #[test]
    fn each_timed_sample_is_validated() {
        let system = make_system(2, 1.0).unwrap();
        let csc = canonical_csc(&system).unwrap();
        let matrix = faer_matrix(&csc).unwrap();
        let valid = solve_faer(&matrix, &system.rhs).unwrap();
        // Reproduce a backend that returns a finite result initially and a
        // malformed one when the second pair runs in reversed order.
        let mut samples = [valid.clone(), vec![f64::NAN; valid.len()]].into_iter();
        let error = time_paired_solves(
            2,
            || Ok(valid.clone()),
            || Ok(samples.next().unwrap()),
            |name, solution| checked_grid_quality(name, 2, &system.entries, &system.rhs, solution),
        )
        .unwrap_err();
        assert!(error.contains(RSPARSE_NAME) && error.contains("non-finite unknown"));
    }

    #[test]
    fn backward_error_checks_each_row_at_its_own_scale() {
        // Diagonal [1, 1, 0] with x = b has zero residual, including the
        // empty row's 0/0 convention. Changing x[1] to zero gives row error
        // 1, above 1e-12 even though the 1e15-scale row is solved exactly.
        let system = System {
            entries: vec![(0, 0, 1.0), (1, 1, 1.0)],
            rhs: vec![1.0e15, 1.0, 0.0],
        };
        assert_eq!(
            checked_backward_error("test", &system.entries, &system.rhs, &system.rhs).unwrap(),
            0.0
        );
        let error =
            checked_backward_error("test", &system.entries, &system.rhs, &[1.0e15, 0.0, 0.0])
                .unwrap_err();
        assert!(error.contains("row 1 backward error"));
    }

    #[test]
    fn overflowing_residual_arithmetic_is_rejected() {
        // A = [1], x = b = MAX gives zero residual but |b| + |A||x| overflows.
        let system = System {
            entries: vec![(0, 0, 1.0)],
            rhs: vec![f64::MAX],
        };
        assert!(checked_backward_error("test", &system.entries, &system.rhs, &[f64::MAX]).is_err());
    }

    #[test]
    fn resistor_grid_system_is_symmetric_indefinite_and_sparse() {
        let system = make_system(4, 1.0).expect("valid fixture");
        assert_eq!(system.rhs.len(), 17);
        assert!(system.entries.len() < system.rhs.len() * system.rhs.len() / 2);
        for &(row, col, value) in &system.entries {
            let transpose = system
                .entries
                .iter()
                .find(|&&(other_row, other_col, _)| other_row == col && other_col == row)
                .expect("symmetric MNA coefficient");
            assert_eq!(value, transpose.2);
        }
        let source_row = system.rhs.len() - 1;
        let source_diagonal = system
            .entries
            .iter()
            .find(|&&(row, col, _)| row == source_row && col == source_row);
        let source_incidence = system
            .entries
            .iter()
            .find(|&&(row, col, _)| row == 0 && col == source_row)
            .expect("source incidence");
        assert!(source_diagonal.is_none());
        // The 2x2 principal block [G00, 1; 1, 0] has negative determinant.
        let conductance_at_source = system
            .entries
            .iter()
            .find(|&&(row, col, _)| row == 0 && col == 0)
            .expect("source-node conductance")
            .2;
        assert!(conductance_at_source * 0.0 - source_incidence.2.powi(2) < 0.0);
    }
}
