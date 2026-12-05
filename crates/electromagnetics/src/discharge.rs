//! Adapter from the bounded lumped discharge model to quasistatic field frames.

use crate::{sample_quasistatic_magnetic_field_frames, FieldFramesError, MagneticFieldFrame};
use electrocad_geometry::{Point3, Polyline3};
use electrocad_simulation::RunSummary;
use electrocad_units::{Amps, Seconds};

/// Orientation used to map the positive discharge-current sample onto a route.
///
/// This is an explicit caller choice. Semantic names such as "outbound" and
/// "return" do not establish the direction of a route's stored vertices or its
/// electrical terminal attachments.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoredRouteCurrentDirection {
    /// Positive current follows the route's stored vertex order.
    AlongVertices,
    /// Positive current follows the reverse of the route's stored vertex order.
    AgainstVertices,
}

impl StoredRouteCurrentDirection {
    fn orient(self, current: Amps) -> Amps {
        let sign = match self {
            Self::AlongVertices => 1.0,
            Self::AgainstVertices => -1.0,
        };
        // `Amps` already rejects non-finite values. Negation preserves every
        // finite f64, including the largest representable magnitude.
        Amps::new(sign * current.get()).expect("sign change preserves finite current")
    }
}

/// Evaluates the two conductor routes using the current samples from a lumped
/// discharge run.
///
/// The same reported series-current value is applied to both routes. Each
/// route's conventional-current direction is selected explicitly with
/// [`StoredRouteCurrentDirection`]; no terminal mapping or direction is
/// inferred from a project role. One frame is returned for each completed
/// `RunSummary` report, at that report's endpoint time. The current is the
/// report's step operating value, evaluated by the discharge model using its
/// time-average wire temperatures; treating it as steady at the endpoint is a
/// quasistatic snapshot convention, not an instantaneous transient solution.
///
/// The samples reuse the ideal zero-radius polyline filament model in vacuum.
/// This adapter does not model conductor radii, material response, current
/// redistribution, induction, retardation, radiation, magnetic energy, or
/// energy transfer. The caller is responsible for supplying physically
/// connected routes and orientations. The route geometry and current samples
/// are not modified.
pub fn sample_discharge_magnetic_field_frames(
    run: &RunSummary,
    outbound_route: &Polyline3,
    outbound_direction: StoredRouteCurrentDirection,
    return_route: &Polyline3,
    return_direction: StoredRouteCurrentDirection,
    observations: &[Point3],
) -> Result<Vec<MagneticFieldFrame>, FieldFramesError> {
    let times: Vec<Seconds> = run.reports.iter().map(|report| report.time).collect();
    let outbound_currents: Vec<Amps> = run
        .reports
        .iter()
        .map(|report| outbound_direction.orient(report.current))
        .collect();
    let return_currents: Vec<Amps> = run
        .reports
        .iter()
        .map(|report| return_direction.orient(report.current))
        .collect();

    sample_quasistatic_magnetic_field_frames(
        &[
            (outbound_route, outbound_currents.as_slice()),
            (return_route, return_currents.as_slice()),
        ],
        &times,
        observations,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VACUUM_PERMEABILITY_HENRY_PER_METER;
    use electrocad_simulation::{demonstration_model, run_until, SimulationModel, StopEvent};
    use electrocad_units::{AmpHours, Teslas};

    fn point(x: f64, y: f64, z: f64) -> Point3 {
        Point3::from_meters(x, y, z).unwrap()
    }

    fn parallel_routes() -> (Polyline3, Polyline3) {
        let outbound =
            Polyline3::new(vec![point(-0.05, 0.0, -1.0), point(-0.05, 0.0, 1.0)]).unwrap();
        let return_route =
            Polyline3::new(vec![point(0.05, 0.0, -1.0), point(0.05, 0.0, 1.0)]).unwrap();
        (outbound, return_route)
    }

    fn demonstration_run() -> (SimulationModel, electrocad_simulation::RunSummary) {
        let model = demonstration_model().unwrap();
        let run = run_until(
            &model,
            model.initial_state(),
            Seconds::new(2.0).unwrap(),
            Seconds::new(1.0).unwrap(),
        )
        .unwrap();
        (model, run)
    }

    fn assert_relative_close(actual: f64, expected: f64, relative_tolerance: f64) {
        let tolerance = relative_tolerance * expected.abs();
        assert!(
            (actual - expected).abs() <= tolerance,
            "actual {actual:.16e}, expected {expected:.16e}, tolerance {tolerance:.3e}"
        );
    }

    #[test]
    fn discharge_reports_drive_oriented_frames_and_match_finite_segment_reference() {
        let (_model, run) = demonstration_run();
        assert_eq!(run.reports.len(), 2);
        let (outbound, return_route) = parallel_routes();
        let observation = point(0.0, 0.0, 0.0);
        let frames = sample_discharge_magnetic_field_frames(
            &run,
            &outbound,
            StoredRouteCurrentDirection::AlongVertices,
            &return_route,
            StoredRouteCurrentDirection::AgainstVertices,
            &[observation],
        )
        .unwrap();

        assert_eq!(frames.len(), run.reports.len());
        for (frame, report) in frames.iter().zip(&run.reports) {
            assert_eq!(frame.time, report.time);
            assert_eq!(frame.samples.len(), 1);
            let field = frame.samples[0].field.unwrap();

            // Independent finite-segment Biot-Savart reference: two length-2 m
            // straight filaments at x=±0.05 m carry equal current in directions
            // that make their center fields add along +Y. This assumes vacuum,
            // zero-radius wires, steady report current, and exact route geometry.
            // The 256 ε relative tolerance covers independent formula and
            // implementation rounding; it is not a physical accuracy claim.
            let length = 2.0;
            let offset = 0.05;
            let expected_y =
                2.0 * VACUUM_PERMEABILITY_HENRY_PER_METER * report.current.get() * length
                    / (4.0 * core::f64::consts::PI * offset * (offset * offset + 1.0).sqrt());
            assert_relative_close(field.x.get(), 0.0, 0.0);
            assert_relative_close(field.y.get(), expected_y, 256.0 * f64::EPSILON);
            assert_relative_close(field.z.get(), 0.0, 0.0);
        }
    }

    #[test]
    fn zero_current_is_zero_and_empty_or_cutoff_runs_keep_frame_cardinality() {
        let (model, run) = demonstration_run();
        let (outbound, return_route) = parallel_routes();
        let observation = point(0.0, 0.0, 0.0);

        let mut zero_current_run = run.clone();
        for report in &mut zero_current_run.reports {
            report.current = Amps::ZERO;
        }
        let zero_frames = sample_discharge_magnetic_field_frames(
            &zero_current_run,
            &outbound,
            StoredRouteCurrentDirection::AlongVertices,
            &return_route,
            StoredRouteCurrentDirection::AgainstVertices,
            &[observation],
        )
        .unwrap();
        for frame in zero_frames {
            assert_eq!(
                frame.samples[0].field.unwrap().components(),
                [Teslas::ZERO, Teslas::ZERO, Teslas::ZERO]
            );
        }

        let empty_run = electrocad_simulation::RunSummary {
            final_state: model.initial_state(),
            reports: Vec::new(),
        };
        assert!(sample_discharge_magnetic_field_frames(
            &empty_run,
            &outbound,
            StoredRouteCurrentDirection::AlongVertices,
            &return_route,
            StoredRouteCurrentDirection::AgainstVertices,
            &[observation],
        )
        .unwrap()
        .is_empty());

        // A very small capacity makes SOC cutoff occur inside the first
        // requested step. The adapter preserves the solver's localized final
        // report time as the last field-frame time.
        let mut config = model.config().clone();
        config.battery.capacity = AmpHours::new(0.001).unwrap();
        config.battery.cutoff_soc = 0.5;
        let cutoff_model = SimulationModel::new(config).unwrap();
        let cutoff_run = run_until(
            &cutoff_model,
            cutoff_model.initial_state(),
            Seconds::new(1.0).unwrap(),
            Seconds::new(1.0).unwrap(),
        )
        .unwrap();
        assert!(matches!(
            cutoff_run.final_state.stop_event(),
            Some(StopEvent::StateOfChargeCutoff { .. })
        ));
        assert!(cutoff_run.reports.last().unwrap().elapsed.get() < 1.0);
        let cutoff_frames = sample_discharge_magnetic_field_frames(
            &cutoff_run,
            &outbound,
            StoredRouteCurrentDirection::AlongVertices,
            &return_route,
            StoredRouteCurrentDirection::AgainstVertices,
            &[observation],
        )
        .unwrap();
        assert_eq!(cutoff_frames.len(), cutoff_run.reports.len());
        assert_eq!(
            cutoff_frames.last().unwrap().time,
            cutoff_run.reports.last().unwrap().time
        );
    }
}
