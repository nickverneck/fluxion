//! Reproducible one-shot sparse direct-solver comparison for resistor-grid MNA.
//!
//! The benchmark is intentionally a dev target. `rsparse` is not a production
//! dependency and its result is always checked against the original COO
//! coefficients, not its success status alone.

use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::{Duration, Instant};

use faer::col::Col;
use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use rsparse::data::Sprs;

const RSPARSE_PIVOT_PREFERENCE: f64 = 1.0e-6;
const BACKWARD_ERROR_LIMIT: f64 = 1.0e-12;
// The manufactured reference state is O(1 V) with a 0.25 A source current.
// These absolute fixture gates preserve 10 decimal places while allowing
// margin for f64 assembly/solve error in the declared coefficient contrast.
// They are not formal forward-error bounds or general solver guarantees.
const MAX_REFERENCE_ERROR_VOLTS: f64 = 1.0e-10;
const MAX_REFERENCE_ERROR_AMPS: f64 = 1.0e-10;

#[derive(Debug)]
struct System {
    width: usize,
    conductance_contrast: f64,
    dimension: usize,
    entries: Vec<(usize, usize, f64)>,
    rhs: Vec<f64>,
    reference: Vec<f64>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = Options::parse(std::env::args().skip(1))?;
    println!("backend,grid_width,dimension,nnz,conductance_contrast,repetitions,convert_ms,solve_ms,backward_error,max_voltage_error_v,source_current_error_a");

    for &width in &options.widths {
        for &contrast in &options.contrasts {
            let system = make_system(width, contrast)?;
            let (faer_matrix, faer_convert, rsparse_matrix, rsparse_convert) = time_conversions(
                options.repetitions,
                || faer_matrix(&system),
                || rsparse_matrix(&system),
            )?;

            let faer_quality = checked_quality(
                "faer-0.24.4",
                &system,
                &solve_faer(&faer_matrix, &system.rhs)?,
            )?;
            let rsparse_quality = checked_quality(
                "rsparse-1.2.1",
                &system,
                &solve_rsparse(&rsparse_matrix, &system.rhs)?,
            )?;
            let (faer_solve, rsparse_solve) = time_paired_solves(
                options.repetitions,
                || solve_faer(&faer_matrix, &system.rhs),
                || solve_rsparse(&rsparse_matrix, &system.rhs),
            )?;

            report_row(
                "faer-0.24.4",
                &system,
                options.repetitions,
                faer_convert,
                faer_solve,
                faer_quality,
            );
            report_row(
                "rsparse-1.2.1",
                &system,
                options.repetitions,
                rsparse_convert,
                rsparse_solve,
                rsparse_quality,
            );
        }
    }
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
    let edge_g = 1.0;
    let shunt_g = edge_g / conductance_contrast;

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

    Ok(System {
        width,
        conductance_contrast,
        dimension,
        entries,
        rhs,
        reference,
    })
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

fn faer_matrix(system: &System) -> Result<SparseColMat<usize, f64>, String> {
    let triplets: Vec<_> = system
        .entries
        .iter()
        .map(|&(row, col, value)| Triplet::new(row, col, value))
        .collect();
    SparseColMat::try_new_from_triplets(system.dimension, system.dimension, &triplets)
        .map_err(|error| error.to_string())
}

fn rsparse_matrix(system: &System) -> Result<Sprs<f64>, String> {
    let mut columns = vec![Vec::<(usize, f64)>::new(); system.dimension];
    for &(row, col, value) in &system.entries {
        columns[col].push((row, value));
    }
    let mut matrix = Sprs {
        nzmax: system.entries.len(),
        m: system.dimension,
        n: system.dimension,
        p: Vec::with_capacity(system.dimension + 1),
        i: Vec::with_capacity(system.entries.len()),
        x: Vec::with_capacity(system.entries.len()),
    };
    matrix.p.push(0);
    for mut column in columns {
        column.sort_by_key(|&(row, _)| row);
        for (row, value) in column {
            matrix.i.push(row);
            matrix.x.push(value);
        }
        matrix
            .p
            .push(isize::try_from(matrix.i.len()).map_err(|_| "fixture too large")?);
    }
    Ok(matrix)
}

fn solve_faer(matrix: &SparseColMat<usize, f64>, rhs: &[f64]) -> Result<Vec<f64>, String> {
    let factorization = matrix.sp_lu().map_err(|error| format!("{error:?}"))?;
    let b = Col::from_fn(rhs.len(), |index| rhs[index]);
    let x = factorization.solve(&b);
    Ok((0..rhs.len()).map(|index| x[index]).collect())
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
    let mut faer_samples = Vec::with_capacity(repetitions);
    let mut rsparse_samples = Vec::with_capacity(repetitions);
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
) -> Result<(Duration, Duration), String> {
    let mut faer_samples = Vec::with_capacity(repetitions);
    let mut rsparse_samples = Vec::with_capacity(repetitions);
    for iteration in 0..repetitions {
        if iteration % 2 == 0 {
            let start = Instant::now();
            drop(black_box(solve_faer()?));
            faer_samples.push(start.elapsed());

            let start = Instant::now();
            drop(black_box(solve_rsparse()?));
            rsparse_samples.push(start.elapsed());
        } else {
            let start = Instant::now();
            drop(black_box(solve_rsparse()?));
            rsparse_samples.push(start.elapsed());

            let start = Instant::now();
            drop(black_box(solve_faer()?));
            faer_samples.push(start.elapsed());
        }
    }
    Ok((median(faer_samples), median(rsparse_samples)))
}

#[derive(Clone, Copy)]
struct Quality {
    backward_error: f64,
    voltage_error: f64,
    current_error: f64,
}

fn checked_quality(name: &str, system: &System, solution: &[f64]) -> Result<Quality, String> {
    let error = componentwise_backward_error(system, solution);
    let (voltage_error, current_error) = reference_error(system, solution);
    if !error.is_finite() || error > BACKWARD_ERROR_LIMIT {
        return Err(format!(
            "{name} backward error {error:e} exceeds {BACKWARD_ERROR_LIMIT:e}"
        ));
    }
    if voltage_error > MAX_REFERENCE_ERROR_VOLTS || current_error > MAX_REFERENCE_ERROR_AMPS {
        return Err(format!(
            "{name} manufactured-state error exceeds limits: {voltage_error:e} V, {current_error:e} A"
        ));
    }
    Ok(Quality {
        backward_error: error,
        voltage_error,
        current_error,
    })
}

fn report_row(
    name: &str,
    system: &System,
    repetitions: usize,
    conversion_time: Duration,
    solve_time: Duration,
    quality: Quality,
) {
    println!(
        "{name},{},{},{},{:e},{repetitions},{:.3},{:.3},{:.3e},{:.3e},{:.3e}",
        system.width,
        system.dimension,
        system.entries.len(),
        system.conductance_contrast,
        conversion_time.as_secs_f64() * 1.0e3,
        solve_time.as_secs_f64() * 1.0e3,
        quality.backward_error,
        quality.voltage_error,
        quality.current_error,
    );
}

fn componentwise_backward_error(system: &System, solution: &[f64]) -> f64 {
    let mut product = vec![0.0; system.dimension];
    let mut magnitude = vec![0.0; system.dimension];
    for &(row, col, value) in &system.entries {
        let term = value * solution[col];
        product[row] += term;
        magnitude[row] += term.abs();
    }
    (0..system.dimension)
        .map(|row| {
            let residual = (system.rhs[row] - product[row]).abs();
            let denominator = system.rhs[row].abs() + magnitude[row];
            if denominator == 0.0 {
                if residual == 0.0 {
                    0.0
                } else {
                    f64::INFINITY
                }
            } else {
                residual / denominator
            }
        })
        .fold(0.0_f64, f64::max)
}

fn reference_error(system: &System, solution: &[f64]) -> (f64, f64) {
    let voltage_error = solution[..system.dimension - 1]
        .iter()
        .zip(&system.reference[..system.dimension - 1])
        .map(|(actual, expected)| (actual - expected).abs())
        .fold(0.0_f64, f64::max);
    let current_error =
        (solution[system.dimension - 1] - system.reference[system.dimension - 1]).abs();
    (voltage_error, current_error)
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
            let faer_solution = solve_faer(&faer_matrix(&system).unwrap(), &system.rhs).unwrap();
            let rsparse_solution =
                solve_rsparse(&rsparse_matrix(&system).unwrap(), &system.rhs).unwrap();

            for solution in [&faer_solution, &rsparse_solution] {
                assert!(componentwise_backward_error(&system, solution) <= BACKWARD_ERROR_LIMIT);
                let (voltage_error, current_error) = reference_error(&system, solution);
                assert!(
                    voltage_error <= MAX_REFERENCE_ERROR_VOLTS,
                    "{voltage_error:e} V"
                );
                assert!(
                    current_error <= MAX_REFERENCE_ERROR_AMPS,
                    "{current_error:e} A"
                );
            }
        }
    }

    #[test]
    fn resistor_grid_system_is_symmetric_indefinite_and_sparse() {
        let system = make_system(4, 1.0).expect("valid fixture");
        assert_eq!(system.dimension, 17);
        assert!(system.entries.len() < system.dimension * system.dimension / 2);
        for &(row, col, value) in &system.entries {
            let transpose = system
                .entries
                .iter()
                .find(|&&(other_row, other_col, _)| other_row == col && other_col == row)
                .expect("symmetric MNA coefficient");
            assert_eq!(value, transpose.2);
        }
        let source_row = system.dimension - 1;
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
