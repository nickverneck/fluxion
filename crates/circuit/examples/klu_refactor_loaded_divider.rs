//! Compare KLU same-pattern refactoring with fresh numeric factorization on a
//! conventional voltage-source, series-resistor, and swept-load circuit.
//!
//! The source branch current is an MNA unknown. Every accepted solution is
//! checked against the original SI matrix rows and the closed-form divider.

use electrocad_klu_benchmark_adapter as klu;
use std::io::{self, Write};
use std::time::{Duration, Instant};

const SUPPLY_VOLTAGE_V: f64 = 12.0;
const SERIES_RESISTANCE_OHM: f64 = 1_000.0;
const BACKWARD_ERROR_LIMIT: f64 = 1.0e-12;
const FORWARD_VOLTAGE_LIMIT_V: f64 = 1.0e-10;
const FORWARD_CURRENT_LIMIT_A: f64 = 1.0e-13;

#[derive(Clone, Debug)]
struct Fixture {
    load_resistance_ohm: f64,
    entries: [(usize, usize, f64); 6],
    column_pointers: [usize; 4],
    row_indices: [usize; 6],
    rhs: [f64; 3],
    reference: [f64; 3],
    reference_load_current_a: f64,
    matrix: klu::CscMatrix,
}

fn fixture(load_resistance_ohm: f64) -> Result<Fixture, String> {
    if !load_resistance_ohm.is_finite() || load_resistance_ohm <= 0.0 {
        return Err("load resistance must be finite and positive".into());
    }

    let series_conductance_s = 1.0 / SERIES_RESISTANCE_OHM;
    let load_conductance_s = 1.0 / load_resistance_ohm;
    let output_conductance_s = series_conductance_s + load_conductance_s;

    // MNA unknowns are [Vsupply (V), Vout (V), Isource (A)]. Isource is
    // positive from the ideal source's positive terminal to ground. The first
    // two rows are KCL in amperes; the last row is the ideal source constraint
    // in volts:
    //   Gs*Vsupply - Gs*Vout + Isource = 0 A
    //  -Gs*Vsupply + (Gs+Gl)*Vout = 0 A
    //                 Vsupply = 12 V
    let entries = [
        (0, 0, series_conductance_s),
        (1, 0, -series_conductance_s),
        (2, 0, 1.0),
        (0, 1, -series_conductance_s),
        (1, 1, output_conductance_s),
        (0, 2, 1.0),
    ];
    // CSC columns are Vsupply, Vout, Isource. All structural positions remain
    // present throughout the load sweep; only the numeric load conductance
    // coefficient at (row 1, Vout) changes.
    let column_pointers = [0, 3, 5, 6];
    // The residual oracle and solver matrix share this one CSC-ordered list,
    // preventing a future change from validating a different matrix than KLU
    // factors.
    let row_indices = entries.map(|(row, _, _)| row);
    let values = entries.map(|(_, _, value)| value);
    let matrix = klu::CscMatrix::new(3, &column_pointers, &row_indices, &values)
        .map_err(|error| error.to_string())?;

    // Closed-form ideal divider from the same f64 conductances used in the
    // matrix. Positive resistor current flows from the 12 V source to ground;
    // the source branch current is negative because the ideal source supplies
    // that current under the declared positive-to-ground convention.
    let output_voltage_v = SUPPLY_VOLTAGE_V * series_conductance_s / output_conductance_s;
    let source_current_a = series_conductance_s * (output_voltage_v - SUPPLY_VOLTAGE_V);
    let load_current_a = output_voltage_v / load_resistance_ohm;

    Ok(Fixture {
        load_resistance_ohm,
        entries,
        column_pointers,
        row_indices,
        rhs: [0.0, 0.0, SUPPLY_VOLTAGE_V],
        reference: [SUPPLY_VOLTAGE_V, output_voltage_v, source_current_a],
        reference_load_current_a: load_current_a,
        matrix,
    })
}

fn componentwise_backward_error(fixture: &Fixture, solution: &[f64]) -> Result<f64, String> {
    if solution.len() != fixture.rhs.len() {
        return Err(format!(
            "got {} unknowns, expected {}",
            solution.len(),
            fixture.rhs.len()
        ));
    }
    if solution.iter().any(|value| !value.is_finite()) {
        return Err("solver returned a non-finite unknown".into());
    }

    // eta = max_i |b_i - (A*x)_i| / (|b_i| + sum_j |A_ij*x_j|).
    // Evaluate each original SI row independently so mixed KCL/constraint
    // units do not get combined into a single dimensional norm.
    let mut product = [0.0; 3];
    let mut magnitude = [0.0; 3];
    for &(row, column, value) in &fixture.entries {
        let term = value * solution[column];
        product[row] += term;
        magnitude[row] += term.abs();
    }
    let mut maximum = 0.0_f64;
    for row in 0..3 {
        let residual = (fixture.rhs[row] - product[row]).abs();
        let denominator = fixture.rhs[row].abs() + magnitude[row];
        if !residual.is_finite() || !denominator.is_finite() {
            return Err(format!("non-finite residual arithmetic in row {row}"));
        }
        if residual == 0.0 && denominator == 0.0 {
            continue;
        }
        let ratio = residual / denominator;
        if !ratio.is_finite() {
            return Err(format!("non-finite backward error in row {row}"));
        }
        maximum = maximum.max(ratio);
    }
    if maximum > BACKWARD_ERROR_LIMIT {
        return Err(format!(
            "componentwise backward error {maximum:e} exceeds {BACKWARD_ERROR_LIMIT:e}"
        ));
    }
    Ok(maximum)
}

fn voltage_error(fixture: &Fixture, solution: &[f64]) -> f64 {
    (solution[0] - fixture.reference[0])
        .abs()
        .max((solution[1] - fixture.reference[1]).abs())
}

fn source_current_error(fixture: &Fixture, solution: &[f64]) -> f64 {
    (solution[2] - fixture.reference[2]).abs()
}

fn load_current_error(fixture: &Fixture, solution: &[f64]) -> f64 {
    (solution[1] / fixture.load_resistance_ohm - fixture.reference_load_current_a).abs()
}

fn check_reference_errors(
    load_resistance_ohm: f64,
    label: &str,
    voltage_error_v: f64,
    source_current_error_a: f64,
    load_current_error_a: f64,
) -> Result<(), String> {
    if !voltage_error_v.is_finite()
        || !source_current_error_a.is_finite()
        || !load_current_error_a.is_finite()
    {
        return Err(format!(
            "load={load_resistance_ohm:e} ohm: {label} produced a non-finite reference error"
        ));
    }
    if voltage_error_v > FORWARD_VOLTAGE_LIMIT_V {
        return Err(format!(
            "load={load_resistance_ohm:e} ohm: {label} voltage error {voltage_error_v:e} V exceeds {FORWARD_VOLTAGE_LIMIT_V:e} V"
        ));
    }
    if source_current_error_a > FORWARD_CURRENT_LIMIT_A {
        return Err(format!(
            "load={load_resistance_ohm:e} ohm: {label} source-current error {source_current_error_a:e} A exceeds {FORWARD_CURRENT_LIMIT_A:e} A"
        ));
    }
    if load_current_error_a > FORWARD_CURRENT_LIMIT_A {
        return Err(format!(
            "load={load_resistance_ohm:e} ohm: {label} load-current error {load_current_error_a:e} A exceeds {FORWARD_CURRENT_LIMIT_A:e} A"
        ));
    }
    Ok(())
}

fn write_csv_row(output: &mut impl Write, fields: &[String]) -> Result<(), String> {
    let escaped = fields
        .iter()
        .map(|field| {
            if field.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", field.replace('"', "\"\""))
            } else {
                field.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(",");
    writeln!(output, "{escaped}").map_err(|error| error.to_string())
}

fn csv_number(value: f64) -> String {
    format!("{value:.6e}")
}

fn fresh_factor(
    matrix: &klu::CscMatrix,
) -> Result<(klu::KluSession, Duration, Duration, Duration), String> {
    let started = Instant::now();
    let mut session =
        klu::KluSession::new(matrix.dimension()).map_err(|error| error.to_string())?;
    let setup = started.elapsed();
    let symbolic = session
        .analyze_timed(matrix)
        .map_err(|error| error.to_string())?;
    let numeric = session
        .factor_timed(matrix)
        .map_err(|error| error.to_string())?;
    Ok((session, setup, symbolic, numeric))
}

fn run(mut output: impl Write) -> Result<(), String> {
    // Load values span a moderate practical range; all cases are explicitly
    // gated against analytic voltages/currents, not merely compared visually.
    let updates = [100.0, 330.0, 1_000.0, 2_000.0, 10_000.0, 100_000.0];
    writeln!(
        output,
        "load_resistance_ohm,refactor_status,refactor_failure_reason,refactor_ms,refactor_backward_error,refactor_condest,refactor_rcond,refactor_rgrowth,fresh_setup_ms,fresh_symbolic_ms,fresh_numeric_ms,fresh_solve_ms,fresh_backward_error,fresh_condest,fresh_rcond,fresh_rgrowth,max_delta_voltage_v,refactor_voltage_error_v,fresh_voltage_error_v,refactor_source_current_error_a,fresh_source_current_error_a,refactor_load_current_error_a,fresh_load_current_error_a"
    )
    .map_err(|error| error.to_string())?;

    let initial = fixture(100_000.0)?;
    let (mut refactor_session, _, _, _) = fresh_factor(&initial.matrix)?;

    for &load_resistance_ohm in &updates {
        let changed = fixture(load_resistance_ohm)?;
        if changed.column_pointers != initial.column_pointers
            || changed.row_indices != initial.row_indices
        {
            return Err("fixture update changed its CSC pattern".into());
        }

        let (mut fresh_session, fresh_setup, fresh_symbolic, fresh_numeric) =
            fresh_factor(&changed.matrix)?;
        let fresh_solve_started = Instant::now();
        let fresh_solution = fresh_session
            .solve(&changed.rhs)
            .map_err(|error| error.to_string())?;
        let fresh_solve = fresh_solve_started.elapsed();
        let fresh_backward_error = componentwise_backward_error(&changed, &fresh_solution)?;
        let fresh_voltage_error = voltage_error(&changed, &fresh_solution);
        let fresh_source_error = source_current_error(&changed, &fresh_solution);
        let fresh_load_error = load_current_error(&changed, &fresh_solution);
        check_reference_errors(
            load_resistance_ohm,
            "fresh",
            fresh_voltage_error,
            fresh_source_error,
            fresh_load_error,
        )?;
        let fresh_diagnostics = fresh_session
            .diagnostics(&changed.matrix)
            .map_err(|error| error.to_string())?;

        let refactor_result = refactor_session.refactor_timed(&changed.matrix);
        match refactor_result {
            Ok(refactor_time) => {
                let refactor_solution = refactor_session
                    .solve(&changed.rhs)
                    .map_err(|error| error.to_string())?;
                let refactor_backward_error =
                    componentwise_backward_error(&changed, &refactor_solution)?;
                let refactor_voltage_error = voltage_error(&changed, &refactor_solution);
                let refactor_source_error = source_current_error(&changed, &refactor_solution);
                let refactor_load_error = load_current_error(&changed, &refactor_solution);
                check_reference_errors(
                    load_resistance_ohm,
                    "refactor",
                    refactor_voltage_error,
                    refactor_source_error,
                    refactor_load_error,
                )?;
                let max_delta_voltage = (refactor_solution[0] - fresh_solution[0])
                    .abs()
                    .max((refactor_solution[1] - fresh_solution[1]).abs());
                let delta_source_current = (refactor_solution[2] - fresh_solution[2]).abs();
                let delta_load_current = (refactor_solution[1] / changed.load_resistance_ohm
                    - fresh_solution[1] / changed.load_resistance_ohm)
                    .abs();
                // The absolute gates are tighter than 1e-11 relative to the
                // 12 V source and 10.9 mA maximum branch current. The 1e-12
                // componentwise residual gate independently checks all three
                // original MNA rows with their own SI scale.
                check_reference_errors(
                    load_resistance_ohm,
                    "refactor/fresh agreement",
                    max_delta_voltage,
                    delta_source_current,
                    delta_load_current,
                )?;
                let refactor_diagnostics = refactor_session
                    .diagnostics(&changed.matrix)
                    .map_err(|error| error.to_string())?;

                write_csv_row(
                    &mut output,
                    &[
                        csv_number(load_resistance_ohm),
                        "ok".into(),
                        String::new(),
                        csv_number(refactor_time.as_secs_f64() * 1.0e3),
                        csv_number(refactor_backward_error),
                        csv_number(refactor_diagnostics.condition_number_1_norm_estimate),
                        csv_number(refactor_diagnostics.reciprocal_u_diagonal_ratio_rcond),
                        csv_number(refactor_diagnostics.reciprocal_pivot_growth),
                        csv_number(fresh_setup.as_secs_f64() * 1.0e3),
                        csv_number(fresh_symbolic.as_secs_f64() * 1.0e3),
                        csv_number(fresh_numeric.as_secs_f64() * 1.0e3),
                        csv_number(fresh_solve.as_secs_f64() * 1.0e3),
                        csv_number(fresh_backward_error),
                        csv_number(fresh_diagnostics.condition_number_1_norm_estimate),
                        csv_number(fresh_diagnostics.reciprocal_u_diagonal_ratio_rcond),
                        csv_number(fresh_diagnostics.reciprocal_pivot_growth),
                        csv_number(max_delta_voltage),
                        csv_number(refactor_voltage_error),
                        csv_number(fresh_voltage_error),
                        csv_number(refactor_source_error),
                        csv_number(fresh_source_error),
                        csv_number(refactor_load_error),
                        csv_number(fresh_load_error),
                    ],
                )?;
            }
            Err(error) => {
                // A failed refactor invalidates its Numeric state. The fresh
                // solution and its analytic/backward-error checks already
                // passed, so it is safe to use its factors for the next sweep.
                write_csv_row(
                    &mut output,
                    &[
                        csv_number(load_resistance_ohm),
                        "fallback-fresh".into(),
                        error.to_string(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        csv_number(fresh_setup.as_secs_f64() * 1.0e3),
                        csv_number(fresh_symbolic.as_secs_f64() * 1.0e3),
                        csv_number(fresh_numeric.as_secs_f64() * 1.0e3),
                        csv_number(fresh_solve.as_secs_f64() * 1.0e3),
                        csv_number(fresh_backward_error),
                        csv_number(fresh_diagnostics.condition_number_1_norm_estimate),
                        csv_number(fresh_diagnostics.reciprocal_u_diagonal_ratio_rcond),
                        csv_number(fresh_diagnostics.reciprocal_pivot_growth),
                        String::new(),
                        String::new(),
                        csv_number(fresh_voltage_error),
                        String::new(),
                        csv_number(fresh_source_error),
                        String::new(),
                        csv_number(fresh_load_error),
                    ],
                )?;
                eprintln!(
                    "load={load_resistance_ohm:e} ohm: {error}; using fresh factors for next update"
                );
                refactor_session = fresh_session;
            }
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    run(io::stdout().lock()).map_err(|error| error.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_sweep_preserves_pattern_and_matches_closed_form_mna_state() {
        let fixtures = [
            fixture(100.0).unwrap(),
            fixture(1_000.0).unwrap(),
            fixture(100_000.0).unwrap(),
        ];
        let first = &fixtures[0];
        for fixture in &fixtures[1..] {
            assert_eq!(fixture.matrix.dimension(), first.matrix.dimension());
            assert_eq!(fixture.column_pointers, first.column_pointers);
            assert_eq!(fixture.row_indices, first.row_indices);
            assert!(
                componentwise_backward_error(fixture, &fixture.reference).unwrap()
                    <= BACKWARD_ERROR_LIMIT
            );
        }
        for sample in &fixtures {
            for (column, start, end) in [(0, 0, 3), (1, 3, 5), (2, 5, 6)] {
                for index in start..end {
                    assert_eq!(sample.entries[index].1, column);
                    assert_eq!(sample.entries[index].0, sample.row_indices[index]);
                }
            }
        }
        assert_eq!(first.reference[0], SUPPLY_VOLTAGE_V);
        assert!(fixtures.iter().all(|fixture| {
            fixture.load_resistance_ohm.is_finite()
                && fixture.load_resistance_ohm > 0.0
                && fixture.reference[0] > fixture.reference[1]
                && fixture.reference[2] < 0.0
                && fixture.reference_load_current_a > 0.0
                && (fixture.reference[2] + fixture.reference_load_current_a).abs() <= 1.0e-15
                && componentwise_backward_error(fixture, &fixture.reference)
                    .is_ok_and(|error| error <= BACKWARD_ERROR_LIMIT)
                && check_reference_errors(
                    fixture.load_resistance_ohm,
                    "manufactured",
                    voltage_error(fixture, &fixture.reference),
                    source_current_error(fixture, &fixture.reference),
                    load_current_error(fixture, &fixture.reference),
                )
                .is_ok()
        }));
    }

    #[test]
    fn forward_gates_cover_voltage_current_and_limit_edges() {
        assert!(check_reference_errors(1_000.0, "test", 0.9e-10, 0.9e-13, 0.9e-13).is_ok());
        assert!(check_reference_errors(1_000.0, "test", 1.1e-10, 0.0, 0.0).is_err());
        assert!(check_reference_errors(1_000.0, "test", 0.0, 1.1e-13, 0.0).is_err());
        assert!(check_reference_errors(1_000.0, "test", 0.0, 0.0, 1.1e-13).is_err());
        assert!(check_reference_errors(1_000.0, "test", f64::NAN, 0.0, 0.0).is_err());
    }

    #[test]
    fn csv_failure_reason_escapes_commas_quotes_and_newlines() {
        let mut csv = Vec::new();
        write_csv_row(&mut csv, &["failed, said \"no\"\nagain".into()]).unwrap();
        assert_eq!(
            String::from_utf8(csv).unwrap(),
            "\"failed, said \"\"no\"\"\nagain\"\n"
        );
    }
}
