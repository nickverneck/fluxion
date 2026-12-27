//! Adapter from the bounded lumped discharge model to quasistatic field frames.

use crate::{sample_polyline_contributions_field, FieldFramesError, MagneticFieldFrame};
use electrocad_geometry::{Point3, Polyline3};
use electrocad_simulation::RunSummary;
use electrocad_units::Amps;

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

/// One of the two saved conductor routes in the fixed lumped-discharge model.
///
/// The role identifies which route's direction is being described; it does
/// not imply a current sign by itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DischargeRouteRole {
    Outbound,
    Return,
}

/// One end of a route's stored vertex sequence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RouteVertexEndpoint {
    Start,
    End,
}

/// One named port in the fixed discharge model's battery and passive load.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DischargeTerminal {
    BatteryPositive,
    BatteryNegative,
    LoadA,
    LoadB,
}

/// Declared symbolic attachment between one route endpoint and one terminal.
///
/// This descriptor contains no geometry or project IDs. It is suitable for a
/// headless inference call but does not establish physical contact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DischargeRouteAttachment {
    pub route: DischargeRouteRole,
    pub endpoint: RouteVertexEndpoint,
    pub terminal: DischargeTerminal,
}

/// Inferred conventional-current directions for both discharge routes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DischargeRouteDirections {
    pub outbound: StoredRouteCurrentDirection,
    pub return_route: StoredRouteCurrentDirection,
}

/// Infers route current signs from a complete declared battery→load→battery
/// series connection.
///
/// Exactly four attachments must assign every route endpoint and every
/// terminal once. Each route must connect one battery terminal to one load
/// terminal, with BatteryPositive on one route and BatteryNegative on the
/// other. The positive-route current flows from BatteryPositive toward its
/// load terminal; the return-route current flows from its load terminal
/// toward BatteryNegative. LoadA and LoadB are passive and do not assign
/// polarity. Attachment order and route ordering have no effect. Incomplete,
/// duplicated, or unsupported topology returns `None`.
///
/// The result describes current relative to stored Start→End vertices based
/// only on declared symbolic topology. It does not verify geometric contact,
/// physical routing, or arbitrary circuit connectivity.
pub fn infer_discharge_route_current_directions(
    attachments: &[DischargeRouteAttachment],
) -> Option<DischargeRouteDirections> {
    if attachments.len() != 4 {
        return None;
    }

    let mut endpoints = [[None; 2]; 2];
    let mut terminals_seen = [false; 4];
    for attachment in attachments {
        let route_index = match attachment.route {
            DischargeRouteRole::Outbound => 0,
            DischargeRouteRole::Return => 1,
        };
        let endpoint_index = match attachment.endpoint {
            RouteVertexEndpoint::Start => 0,
            RouteVertexEndpoint::End => 1,
        };
        let terminal_index = match attachment.terminal {
            DischargeTerminal::BatteryPositive => 0,
            DischargeTerminal::BatteryNegative => 1,
            DischargeTerminal::LoadA => 2,
            DischargeTerminal::LoadB => 3,
        };
        if endpoints[route_index][endpoint_index]
            .replace(attachment.terminal)
            .is_some()
            || core::mem::replace(&mut terminals_seen[terminal_index], true)
        {
            return None;
        }
    }
    if terminals_seen.iter().any(|seen| !seen) || endpoints.iter().flatten().any(Option::is_none) {
        return None;
    }

    let route_pair = |route_index: usize| -> Option<(usize, usize)> {
        let terminals = endpoints[route_index];
        let battery_endpoint = terminals.iter().position(|terminal| {
            matches!(
                terminal,
                Some(DischargeTerminal::BatteryPositive | DischargeTerminal::BatteryNegative)
            )
        })?;
        let load_endpoint = 1 - battery_endpoint;
        if !matches!(
            terminals[load_endpoint],
            Some(DischargeTerminal::LoadA | DischargeTerminal::LoadB)
        ) {
            return None;
        }
        Some((battery_endpoint, load_endpoint))
    };
    let outbound_pair = route_pair(0)?;
    let return_pair = route_pair(1)?;

    let positive_route = endpoints
        .iter()
        .position(|route| route.contains(&Some(DischargeTerminal::BatteryPositive)))?;
    let negative_route = 1 - positive_route;
    if !endpoints[negative_route].contains(&Some(DischargeTerminal::BatteryNegative)) {
        return None;
    }

    let flow_direction = |from_endpoint: usize, to_endpoint: usize| {
        debug_assert_eq!(from_endpoint + to_endpoint, 1);
        if from_endpoint == 0 {
            StoredRouteCurrentDirection::AlongVertices
        } else {
            StoredRouteCurrentDirection::AgainstVertices
        }
    };
    let direction_for_role = |route_index: usize, pair: (usize, usize)| {
        let (battery_endpoint, load_endpoint) = pair;
        let battery_terminal = endpoints[route_index][battery_endpoint]
            .expect("complete topology has a terminal at every endpoint");
        match battery_terminal {
            DischargeTerminal::BatteryPositive => flow_direction(battery_endpoint, load_endpoint),
            DischargeTerminal::BatteryNegative => flow_direction(load_endpoint, battery_endpoint),
            DischargeTerminal::LoadA | DischargeTerminal::LoadB => {
                unreachable!("route_pair selects a battery terminal")
            }
        }
    };

    Some(DischargeRouteDirections {
        outbound: direction_for_role(0, outbound_pair),
        return_route: direction_for_role(1, return_pair),
    })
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
/// instantaneous value evaluated at the endpoint temperatures. Sampling
/// treats each endpoint as steady and omits transient field evolution.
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
    Ok(discharge_field_frames(
        run,
        outbound_route,
        outbound_direction,
        return_route,
        return_direction,
        observations,
    )?
    .collect())
}

/// Validate the entire time axis, then generate one frame at a time so a
/// large grid export needs space for only one set of observation values.
pub fn discharge_field_frames<'a>(
    run: &'a RunSummary,
    outbound_route: &'a Polyline3,
    outbound_direction: StoredRouteCurrentDirection,
    return_route: &'a Polyline3,
    return_direction: StoredRouteCurrentDirection,
    observations: &'a [Point3],
) -> Result<impl Iterator<Item = MagneticFieldFrame> + 'a, FieldFramesError> {
    crate::validate_frame_times(run.reports.iter().map(|r| r.time))?;
    Ok(run.reports.iter().map(move |report| MagneticFieldFrame {
        time: report.time,
        samples: sample_polyline_contributions_field(
            &[
                (outbound_route, outbound_direction.orient(report.current)),
                (return_route, return_direction.orient(report.current)),
            ],
            observations,
        ),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VACUUM_PERMEABILITY_HENRY_PER_METER;
    use electrocad_simulation::{demonstration_model, run_until, SimulationModel, StopEvent};
    use electrocad_units::{AmpHours, Seconds, Teslas};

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

#[cfg(test)]
mod direction_inference_tests {
    use super::{
        infer_discharge_route_current_directions, DischargeRouteAttachment,
        DischargeRouteDirections, DischargeRouteRole, DischargeTerminal, RouteVertexEndpoint,
        StoredRouteCurrentDirection,
    };
    use electrocad_geometry::{Point3, Polyline3};
    use electrocad_simulation::{demonstration_model, run_until};
    use electrocad_units::Seconds;

    const ENDPOINTS: [(DischargeRouteRole, RouteVertexEndpoint); 4] = [
        (DischargeRouteRole::Outbound, RouteVertexEndpoint::Start),
        (DischargeRouteRole::Outbound, RouteVertexEndpoint::End),
        (DischargeRouteRole::Return, RouteVertexEndpoint::Start),
        (DischargeRouteRole::Return, RouteVertexEndpoint::End),
    ];
    const TERMINALS: [DischargeTerminal; 4] = [
        DischargeTerminal::BatteryPositive,
        DischargeTerminal::BatteryNegative,
        DischargeTerminal::LoadA,
        DischargeTerminal::LoadB,
    ];

    fn permute<T: Copy>(values: &mut [T], index: usize, visit: &mut impl FnMut(&[T])) {
        if index == values.len() {
            visit(values);
            return;
        }
        for next in index..values.len() {
            values.swap(index, next);
            permute(values, index + 1, visit);
            values.swap(index, next);
        }
    }

    fn direction_from_flow(from_endpoint: usize) -> StoredRouteCurrentDirection {
        if from_endpoint == 0 {
            StoredRouteCurrentDirection::AlongVertices
        } else {
            StoredRouteCurrentDirection::AgainstVertices
        }
    }

    fn expected_directions(
        assignment: &[DischargeTerminal; 4],
    ) -> Option<DischargeRouteDirections> {
        let mut by_route = [[None; 2]; 2];
        for (index, terminal) in assignment.iter().copied().enumerate() {
            let route = index / 2;
            let endpoint = index % 2;
            by_route[route][endpoint] = Some(terminal);
        }
        let direction = |route: usize| {
            let battery_endpoint = by_route[route].iter().position(|terminal| {
                matches!(
                    terminal,
                    Some(DischargeTerminal::BatteryPositive | DischargeTerminal::BatteryNegative)
                )
            })?;
            let load_endpoint = 1 - battery_endpoint;
            let from = match by_route[route][battery_endpoint]? {
                DischargeTerminal::BatteryPositive => battery_endpoint,
                DischargeTerminal::BatteryNegative => load_endpoint,
                DischargeTerminal::LoadA | DischargeTerminal::LoadB => return None,
            };
            Some(direction_from_flow(from))
        };
        let outbound = direction(0)?;
        let return_route = direction(1)?;
        Some(DischargeRouteDirections {
            outbound,
            return_route,
        })
    }

    #[test]
    fn complete_topology_and_attachment_order_permutations_match_endpoint_flow() {
        let mut terminals = TERMINALS;
        let mut topology_count = 0;
        permute(&mut terminals, 0, &mut |assignment| {
            let assignment: [DischargeTerminal; 4] = assignment.try_into().unwrap();
            let expected = expected_directions(&assignment);
            let base: Vec<_> = ENDPOINTS
                .iter()
                .zip(assignment)
                .map(|(&(route, endpoint), terminal)| DischargeRouteAttachment {
                    route,
                    endpoint,
                    terminal,
                })
                .collect();
            let mut input = base.clone();
            permute(&mut input, 0, &mut |ordered| {
                assert_eq!(infer_discharge_route_current_directions(ordered), expected);
            });
            if expected.is_some() {
                topology_count += 1;
            }
        });
        assert_eq!(
            topology_count, 16,
            "one battery terminal must be on each route"
        );
    }

    #[test]
    fn incomplete_extra_and_duplicate_attachments_are_unavailable() {
        let complete = [
            DischargeRouteAttachment {
                route: DischargeRouteRole::Outbound,
                endpoint: RouteVertexEndpoint::Start,
                terminal: DischargeTerminal::BatteryPositive,
            },
            DischargeRouteAttachment {
                route: DischargeRouteRole::Outbound,
                endpoint: RouteVertexEndpoint::End,
                terminal: DischargeTerminal::LoadA,
            },
            DischargeRouteAttachment {
                route: DischargeRouteRole::Return,
                endpoint: RouteVertexEndpoint::Start,
                terminal: DischargeTerminal::LoadB,
            },
            DischargeRouteAttachment {
                route: DischargeRouteRole::Return,
                endpoint: RouteVertexEndpoint::End,
                terminal: DischargeTerminal::BatteryNegative,
            },
        ];
        assert!(infer_discharge_route_current_directions(&complete).is_some());
        assert!(infer_discharge_route_current_directions(&complete[..3]).is_none());
        assert!(infer_discharge_route_current_directions(&[]).is_none());
        assert!(infer_discharge_route_current_directions(&[
            complete[0],
            complete[1],
            complete[2],
            complete[3],
            complete[0],
        ])
        .is_none());

        let mut duplicate_endpoint = complete;
        duplicate_endpoint[1].endpoint = RouteVertexEndpoint::Start;
        assert!(infer_discharge_route_current_directions(&duplicate_endpoint).is_none());

        let mut duplicate_terminal = complete;
        duplicate_terminal[1].terminal = DischargeTerminal::BatteryPositive;
        assert!(infer_discharge_route_current_directions(&duplicate_terminal).is_none());
    }

    #[test]
    fn both_battery_terminals_or_both_load_terminals_on_one_route_are_rejected() {
        let make = |terminals: [DischargeTerminal; 4]| {
            ENDPOINTS
                .iter()
                .zip(terminals)
                .map(|(&(route, endpoint), terminal)| DischargeRouteAttachment {
                    route,
                    endpoint,
                    terminal,
                })
                .collect::<Vec<_>>()
        };
        assert!(infer_discharge_route_current_directions(&make([
            DischargeTerminal::BatteryPositive,
            DischargeTerminal::BatteryNegative,
            DischargeTerminal::LoadA,
            DischargeTerminal::LoadB,
        ]))
        .is_none());
        assert!(infer_discharge_route_current_directions(&make([
            DischargeTerminal::LoadA,
            DischargeTerminal::LoadB,
            DischargeTerminal::BatteryPositive,
            DischargeTerminal::BatteryNegative,
        ]))
        .is_none());
    }

    #[test]
    fn inferred_route_directions_match_equivalent_explicit_discharge_sampling() {
        let attachments = [
            DischargeRouteAttachment {
                route: DischargeRouteRole::Outbound,
                endpoint: RouteVertexEndpoint::Start,
                terminal: DischargeTerminal::BatteryPositive,
            },
            DischargeRouteAttachment {
                route: DischargeRouteRole::Outbound,
                endpoint: RouteVertexEndpoint::End,
                terminal: DischargeTerminal::LoadA,
            },
            DischargeRouteAttachment {
                route: DischargeRouteRole::Return,
                endpoint: RouteVertexEndpoint::Start,
                terminal: DischargeTerminal::BatteryNegative,
            },
            DischargeRouteAttachment {
                route: DischargeRouteRole::Return,
                endpoint: RouteVertexEndpoint::End,
                terminal: DischargeTerminal::LoadB,
            },
        ];
        let inferred = infer_discharge_route_current_directions(&attachments).unwrap();
        assert_eq!(
            inferred,
            DischargeRouteDirections {
                outbound: StoredRouteCurrentDirection::AlongVertices,
                return_route: StoredRouteCurrentDirection::AgainstVertices,
            }
        );

        let point = |x, y, z| Point3::from_meters(x, y, z).unwrap();
        let outbound =
            Polyline3::new(vec![point(-0.05, 0.0, -1.0), point(-0.05, 0.0, 1.0)]).unwrap();
        let return_route =
            Polyline3::new(vec![point(0.05, 0.0, -1.0), point(0.05, 0.0, 1.0)]).unwrap();
        let model = demonstration_model().unwrap();
        let run = run_until(
            &model,
            model.initial_state(),
            Seconds::new(2.0).unwrap(),
            Seconds::new(1.0).unwrap(),
        )
        .unwrap();
        let observations = [point(0.0, 0.0, 0.0)];

        let inferred_frames = super::super::sample_discharge_magnetic_field_frames(
            &run,
            &outbound,
            inferred.outbound,
            &return_route,
            inferred.return_route,
            &observations,
        )
        .unwrap();
        let explicitly_oriented_frames = super::super::sample_discharge_magnetic_field_frames(
            &run,
            &outbound,
            StoredRouteCurrentDirection::AlongVertices,
            &return_route,
            StoredRouteCurrentDirection::AgainstVertices,
            &observations,
        )
        .unwrap();

        assert_eq!(inferred_frames, explicitly_oriented_frames);
    }
}
