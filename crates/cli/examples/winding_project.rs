//! Emit a routed experiment as project JSON on stdout. The ideal battery
//! and load are point elements at the joints. The radial and vertical
//! return segments close the path and contribute to both R and B.
use std::error::Error;

use electrocad_geometry::{winding::helical_coil, Point3, Polyline3};
use electrocad_project::{Project, ProjectGeometry};
use electrocad_simulation::demonstration_model;
use electrocad_units::{AmpHours, Meters, Ohms, Volts};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let segments = args.next().map(|s| s.parse()).transpose()?.unwrap_or(64);
    if args.next().is_some() {
        return Err("expected only the optional segment count per turn".into());
    }
    let base = Point3::from_meters(0., 0., 0.)?;
    let coil = helical_coil(base, Meters::new(0.05)?, Meters::new(0.01)?, 10, segments)?;
    let start = coil.points()[0];
    let end = coil.points()[coil.segment_count()];
    let lead = Polyline3::new(vec![
        end,
        Point3::from_meters(0.15, 0., end.z().get())?,
        Point3::from_meters(0.15, 0., start.z().get())?,
        start,
    ])?;
    let mut config = demonstration_model()?.config().clone();
    config.battery.empty_voltage = Some(Volts::new(36.)?);
    config.battery.capacity = AmpHours::new(0.1)?;
    config.load_resistance = Ohms::new(2.)?;
    let project = Project::new_with_geometry(
        "Experiment 3 - ten turns with explicit return",
        config,
        ProjectGeometry::new(coil, lead),
    )?;
    println!("{}", project.to_json_pretty()?);
    Ok(())
}
