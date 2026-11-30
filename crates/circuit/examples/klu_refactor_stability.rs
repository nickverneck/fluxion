//! Compare KLU same-pattern refactorization with fresh numeric factorization.
//!
//! The fixture is a two-node resistor network with equal weak shunts to ground
//! and a scaled current injection. Sweeping the shunt conductance creates a
//! controlled near-floating system while the CSC pattern stays fixed. Every
//! accepted solution is checked against the original unfactored SI rows.

use electrocad_klu_benchmark_adapter as klu;
use std::io::{self, Write};
use std::time::{Duration, Instant};

const BACKWARD_ERROR_LIMIT: f64 = 1.0e-12;
const FORWARD_ERROR_LIMIT_V: f64 = 1.0e-8;
const EDGE_CONDUCTANCE_S: f64 = 1.0;
const REFERENCE_V1_V: f64 = 1.0;

#[derive(Clone, Debug)]
struct Fixture {
    shunt_conductance_s: f64,
    entries: [(usize, usize, f64); 4],
    column_pointers: [usize; 3],
    row_indices: [usize; 4],
    rhs: [f64; 2],
    reference: [f64; 2],
    matrix: klu::CscMatrix,
}

fn fixture(shunt_conductance_s: f64) -> Result<Fixture, String> {
    if !shunt_conductance_s.is_finite() || shunt_conductance_s <= 0.0 {
        return Err("shunt conductance must be finite and positive".into());
    }

    // Unknowns are node voltages [V0, V1] in volts. The resistors are an edge
    // conductance g between the nodes and equal shunt conductances eps to
    // ground. A current source injects +I into node 0 from ground. KCL is
    // written with conductance currents leaving each node:
    //   (g + eps) V0 - g V1 = I
    //   -g V0 + (g + eps) V1 = 0
    // Matrix rows and RHS are amperes; each matrix coefficient is siemens.
    let g_edge = EDGE_CONDUCTANCE_S;
    let diagonal = g_edge + shunt_conductance_s;
    // Derive the manufactured state from the actual rounded matrix diagonal,
    // not an exact-real interpretation of the f64 sum g + eps.
    let determinant = (diagonal - g_edge) * (diagonal + g_edge);
    // Choose V1 = 1 V, then derive V0 and I from the rounded matrix. This
    // scales the source with eps and avoids a vanishingly small reference
    // voltage that would make an absolute forward-error gate meaningless.
    let v1 = REFERENCE_V1_V;
    let v0 = diagonal / g_edge * v1;
    let injection_current_a = determinant / g_edge * v1;
    let entries = [
        (0, 0, diagonal),
        (1, 0, -g_edge),
        (0, 1, -g_edge),
        (1, 1, diagonal),
    ];
    let column_pointers = [0, 2, 4];
    let row_indices = [0, 1, 0, 1];
    let values = entries.map(|(_, _, value)| value);
    // CSC column order is [V0, V1], with strictly increasing row indices in
    // each column. All four entries remain present as eps changes.
    let matrix = klu::CscMatrix::new(2, &column_pointers, &row_indices, &values)
        .map_err(|error| error.to_string())?;

    Ok(Fixture {
        shunt_conductance_s,
        entries,
        column_pointers,
        row_indices,
        rhs: [injection_current_a, 0.0],
        reference: [v0, v1],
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
    // This dimensionless, row-wise metric is evaluated on original SI rows,
    // avoiding a mixed-unit norm across the circuit equations.
    let mut product = [0.0; 2];
    let mut magnitude = [0.0; 2];
    for &(row, column, value) in &fixture.entries {
        let term = value * solution[column];
        product[row] += term;
        magnitude[row] += term.abs();
    }
    let mut maximum = 0.0_f64;
    for row in 0..2 {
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

fn reference_error(fixture: &Fixture, solution: &[f64]) -> f64 {
    (solution[0] - fixture.reference[0])
        .abs()
        .max((solution[1] - fixture.reference[1]).abs())
}

fn check_reference_error(
    shunt_conductance_s: f64,
    label: &str,
    error_v: f64,
) -> Result<(), String> {
    if shunt_conductance_s >= 1.0e-6 && error_v > FORWARD_ERROR_LIMIT_V {
        return Err(format!(
            "forward-error-gated update eps={shunt_conductance_s:e} S: {label} reference error {error_v:e} V exceeds {FORWARD_ERROR_LIMIT_V:e} V"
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
    let updates = [1.0e-6, 1.0e-9, 1.0e-12, 1.0e-9, 1.0e-6, 1.0e-3];
    writeln!(
        output,
        "g_shunt_s,refactor_status,refactor_failure_reason,refactor_ms,refactor_backward_error,refactor_condest,refactor_rcond,refactor_rgrowth,fresh_setup_ms,fresh_symbolic_ms,fresh_numeric_ms,fresh_solve_ms,fresh_backward_error,fresh_condest,fresh_rcond,fresh_rgrowth,max_delta_v_v,refactor_reference_max_voltage_error_v,fresh_reference_max_voltage_error_v"
    )
    .map_err(|error| error.to_string())?;

    let initial = fixture(1.0e-3)?;
    let (mut refactor_session, _, _, _) = fresh_factor(&initial.matrix)?;

    for &shunt_conductance_s in &updates {
        let changed = fixture(shunt_conductance_s)?;
        if changed.column_pointers != initial.column_pointers
            || changed.row_indices != initial.row_indices
        {
            return Err("fixture update changed its CSC pattern".into());
        }
        let shunt_conductance_s = changed.shunt_conductance_s;
        let (mut fresh_session, fresh_setup, fresh_symbolic, fresh_numeric) =
            fresh_factor(&changed.matrix)?;
        let fresh_solve_started = Instant::now();
        let fresh_solution = fresh_session
            .solve(&changed.rhs)
            .map_err(|error| error.to_string())?;
        let fresh_solve = fresh_solve_started.elapsed();
        let fresh_error = componentwise_backward_error(&changed, &fresh_solution)?;
        let fresh_reference_error = reference_error(&changed, &fresh_solution);
        // Apply the known-state gate to fresh-factor solutions regardless of
        // whether they are the primary solve or the refactor-failure fallback.
        check_reference_error(shunt_conductance_s, "fresh", fresh_reference_error)?;
        let fresh_diag = fresh_session
            .diagnostics(&changed.matrix)
            .map_err(|error| error.to_string())?;
        let refactor_result = refactor_session.refactor_timed(&changed.matrix);

        match refactor_result {
            Ok(refactor_time) => {
                let refactor_solution = refactor_session
                    .solve(&changed.rhs)
                    .map_err(|error| error.to_string())?;
                let refactor_error = componentwise_backward_error(&changed, &refactor_solution)?;
                let refactor_diag = refactor_session
                    .diagnostics(&changed.matrix)
                    .map_err(|error| error.to_string())?;
                let refactor_reference_error = reference_error(&changed, &refactor_solution);
                let max_delta_v = (refactor_solution[0] - fresh_solution[0])
                    .abs()
                    .max((refactor_solution[1] - fresh_solution[1]).abs());

                // The weak-shunt two-node fixture is near-floating at small
                // eps. Gate known-state forward error for eps >= 1e-6 S;
                // report but do not gate it for eps <= 1e-9 S. Backward error
                // is always gated by componentwise_backward_error above.
                check_reference_error(shunt_conductance_s, "refactor", refactor_reference_error)?;
                if shunt_conductance_s >= 1.0e-6 && max_delta_v > FORWARD_ERROR_LIMIT_V {
                    return Err(format!(
                        "forward-error-gated update eps={shunt_conductance_s:e} S: refactor/fresh delta {max_delta_v:e} V exceeds {FORWARD_ERROR_LIMIT_V:e} V"
                    ));
                }

                write_csv_row(
                    &mut output,
                    &[
                        csv_number(shunt_conductance_s),
                        "ok".into(),
                        String::new(),
                        csv_number(refactor_time.as_secs_f64() * 1.0e3),
                        csv_number(refactor_error),
                        csv_number(refactor_diag.condition_number_1_norm_estimate),
                        csv_number(refactor_diag.reciprocal_u_diagonal_ratio_rcond),
                        csv_number(refactor_diag.reciprocal_pivot_growth),
                        csv_number(fresh_setup.as_secs_f64() * 1.0e3),
                        csv_number(fresh_symbolic.as_secs_f64() * 1.0e3),
                        csv_number(fresh_numeric.as_secs_f64() * 1.0e3),
                        csv_number(fresh_solve.as_secs_f64() * 1.0e3),
                        csv_number(fresh_error),
                        csv_number(fresh_diag.condition_number_1_norm_estimate),
                        csv_number(fresh_diag.reciprocal_u_diagonal_ratio_rcond),
                        csv_number(fresh_diag.reciprocal_pivot_growth),
                        csv_number(max_delta_v),
                        csv_number(refactor_reference_error),
                        csv_number(fresh_reference_error),
                    ],
                )?;
            }
            Err(error) => {
                // A failed refactor invalidates its Numeric object in the safe
                // adapter. Record the fresh factorization and start the next
                // update with fresh factors instead of damaged state.
                write_csv_row(
                    &mut output,
                    &[
                        csv_number(shunt_conductance_s),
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
                        csv_number(fresh_error),
                        csv_number(fresh_diag.condition_number_1_norm_estimate),
                        csv_number(fresh_diag.reciprocal_u_diagonal_ratio_rcond),
                        csv_number(fresh_diag.reciprocal_pivot_growth),
                        String::new(),
                        String::new(),
                        csv_number(fresh_reference_error),
                    ],
                )?;
                eprintln!(
                    "eps={shunt_conductance_s:e} S: {error}; using fresh factors for next update"
                );
                // Reuse the already validated fresh factors from this update;
                // no second factorization is needed for the next refactor.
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
    fn parameter_sweep_keeps_same_csc_pattern_and_manufactured_states() {
        let fixtures = [
            fixture(1.0e-12).unwrap(),
            fixture(1.0e-6).unwrap(),
            fixture(1.0e-3).unwrap(),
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
        assert!(fixtures
            .iter()
            .all(|fixture| fixture.reference[1] == REFERENCE_V1_V));
        assert!(fixtures
            .iter()
            .all(|fixture| fixture.rhs[0].is_finite() && fixture.rhs[0] > 0.0));
        assert!(fixtures
            .iter()
            .all(|fixture| fixture.shunt_conductance_s > 0.0));
    }

    #[test]
    fn only_forward_error_gated_subset_has_a_forward_error_gate() {
        assert!(check_reference_error(1.0e-6, "test", 0.9e-8).is_ok());
        assert!(check_reference_error(1.0e-6, "test", 1.1e-8).is_err());
        assert!(check_reference_error(1.0e-9, "test", 1.0).is_ok());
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
