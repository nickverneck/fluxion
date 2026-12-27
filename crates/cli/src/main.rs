use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use electrocad_electromagnetics::{
    discharge_field_frames, write_magnetic_field_stream_csv, StoredRouteCurrentDirection,
};
use electrocad_geometry::Point3;
use electrocad_project::Project;
use electrocad_simulation::{run_until, write_csv, StopEvent};
use electrocad_units::Seconds;
mod output_transaction;

use output_transaction::{publish_outputs, OutputRequest};

type CliResult<T> = Result<T, Box<dyn Error>>;

#[derive(Debug, PartialEq)]
struct Options {
    project: PathBuf,
    duration_seconds: f64,
    step_seconds: f64,
    output: PathBuf,
    magnetic_field_output: Option<PathBuf>,
    field_probes: Vec<Point3>,
    outbound_current_direction: Option<StoredRouteCurrentDirection>,
    return_current_direction: Option<StoredRouteCurrentDirection>,
}

enum ParseResult {
    Help,
    Run(Options),
}

fn main() {
    match parse_args(std::env::args().skip(1)) {
        Ok(ParseResult::Help) => {
            if let Err(error) = print_help(io::stdout().lock()) {
                eprintln!("electrocad: {error}");
                std::process::exit(2);
            }
        }
        Ok(ParseResult::Run(options)) => {
            if let Err(error) = execute(options, &mut io::stdout().lock(), &mut io::stderr().lock())
            {
                eprintln!("electrocad: {error}");
                std::process::exit(2);
            }
        }
        Err(error) => {
            eprintln!("electrocad: {error}");
            eprintln!("try --help for usage");
            std::process::exit(2);
        }
    }
}

fn parse_args(args: impl IntoIterator<Item = String>) -> CliResult<ParseResult> {
    let mut project = None;
    let mut duration_seconds = 3_600.0;
    let mut step_seconds = 1.0;
    let mut output = PathBuf::from("simulation.csv");
    let mut magnetic_field_output = None;
    let mut field_probes = Vec::new();
    let mut outbound_current_direction = None;
    let mut return_current_direction = None;
    let mut seen_duration = false;
    let mut seen_step = false;
    let mut seen_output = false;
    let mut seen_magnetic_field_output = false;
    let mut seen_outbound_direction = false;
    let mut seen_return_direction = false;
    let mut args = args.into_iter();

    while let Some(flag) = args.next() {
        if flag == "--help" || flag == "-h" {
            return Ok(ParseResult::Help);
        }
        let value = args
            .next()
            .ok_or_else(|| format!("missing value after {flag}"))?;
        match flag.as_str() {
            "--project" => {
                if project.replace(PathBuf::from(value)).is_some() {
                    return Err("--project may be specified only once".into());
                }
            }
            "--duration-seconds" => {
                if seen_duration {
                    return Err("--duration-seconds may be specified only once".into());
                }
                duration_seconds = parse_value(&flag, &value)?;
                seen_duration = true;
            }
            "--step-seconds" => {
                if seen_step {
                    return Err("--step-seconds may be specified only once".into());
                }
                step_seconds = parse_value(&flag, &value)?;
                seen_step = true;
            }
            "--output" => {
                if seen_output {
                    return Err("--output may be specified only once".into());
                }
                output = PathBuf::from(value);
                seen_output = true;
            }
            "--magnetic-field-output" => {
                if seen_magnetic_field_output {
                    return Err("--magnetic-field-output may be specified only once".into());
                }
                if value == "-" {
                    return Err("--magnetic-field-output must name a file path, not '-'".into());
                }
                magnetic_field_output = Some(PathBuf::from(value));
                seen_magnetic_field_output = true;
            }
            "--field-probe" => field_probes.push(parse_probe(&value)?),
            "--field-grid" => field_probes.extend(parse_grid(&value)?),
            "--outbound-current-direction" => {
                if seen_outbound_direction {
                    return Err("--outbound-current-direction may be specified only once".into());
                }
                outbound_current_direction = Some(parse_direction(&flag, &value)?);
                seen_outbound_direction = true;
            }
            "--return-current-direction" => {
                if seen_return_direction {
                    return Err("--return-current-direction may be specified only once".into());
                }
                return_current_direction = Some(parse_direction(&flag, &value)?);
                seen_return_direction = true;
            }
            _ => return Err(format!("unknown option '{flag}'").into()),
        }
    }

    let project = project.ok_or("required option --project is missing")?;
    // Validate scalar domains before any output file is opened. Simulation
    // performs the positive duration/step checks before advancing state.
    Seconds::new(duration_seconds)?;
    Seconds::new(step_seconds)?;

    let any_field_option = !field_probes.is_empty()
        || outbound_current_direction.is_some()
        || return_current_direction.is_some();
    if magnetic_field_output.is_none() && any_field_option {
        return Err(
            "--field-probe, --field-grid and current-direction options require --magnetic-field-output".into(),
        );
    }
    if magnetic_field_output.is_some() {
        if field_probes.is_empty() {
            return Err(
                "magnetic-field export requires at least one --field-probe or --field-grid".into(),
            );
        }
        if outbound_current_direction.is_none() {
            return Err(
                "magnetic-field export requires --outbound-current-direction along|against".into(),
            );
        }
        if return_current_direction.is_none() {
            return Err(
                "magnetic-field export requires --return-current-direction along|against".into(),
            );
        }
    }

    Ok(ParseResult::Run(Options {
        project,
        duration_seconds,
        step_seconds,
        output,
        magnetic_field_output,
        field_probes,
        outbound_current_direction,
        return_current_direction,
    }))
}

fn parse_direction(flag: &str, value: &str) -> CliResult<StoredRouteCurrentDirection> {
    match value {
        "along" => Ok(StoredRouteCurrentDirection::AlongVertices),
        "against" => Ok(StoredRouteCurrentDirection::AgainstVertices),
        _ => Err(format!("invalid value for {flag}: expected 'along' or 'against'").into()),
    }
}

fn parse_grid(value: &str) -> CliResult<Vec<Point3>> {
    use electrocad_units::Meters;
    let parts = value.split(',').collect::<Vec<_>>();
    let [x, y, z, dx, dy, dz, nx, ny, nz] = parts.as_slice() else {
        return Err("--field-grid expects X,Y,Z,DX,DY,DZ,NX,NY,NZ".into());
    };
    let origin = Point3::from_meters(x.parse()?, y.parse()?, z.parse()?)?;
    let spacing = [
        Meters::new(dx.parse()?)?,
        Meters::new(dy.parse()?)?,
        Meters::new(dz.parse()?)?,
    ];
    let counts = [nx.parse()?, ny.parse()?, nz.parse()?];
    Ok(electrocad_electromagnetics::grid::observation_grid(
        origin, spacing, counts,
    )?)
}

fn parse_probe(value: &str) -> CliResult<Point3> {
    let coordinates = value.split(',').collect::<Vec<_>>();
    let [x, y, z] = coordinates.as_slice() else {
        return Err(
            "--field-probe requires exactly three comma-separated SI coordinates X,Y,Z in meters"
                .into(),
        );
    };
    let parse_coordinate = |coordinate: &str| -> CliResult<f64> {
        coordinate
            .parse::<f64>()
            .map_err(|error| format!("invalid --field-probe coordinate: {error}").into())
    };
    Point3::from_meters(
        parse_coordinate(x)?,
        parse_coordinate(y)?,
        parse_coordinate(z)?,
    )
    .map_err(|error| format!("invalid --field-probe coordinate: {error}").into())
}

fn parse_value<T>(flag: &str, value: &str) -> CliResult<T>
where
    T: std::str::FromStr,
    T::Err: Error + 'static,
{
    value
        .parse::<T>()
        .map_err(|error| format!("invalid value for {flag}: {error}").into())
}

fn execute(options: Options, stdout: &mut impl Write, stderr: &mut impl Write) -> CliResult<()> {
    // Load, parse, validate and run the project before touching the output
    // destination. A malformed project or failed simulation cannot truncate a
    // pre-existing CSV file.
    let project_json = fs::read_to_string(&options.project)?;
    let project = Project::from_json(&project_json)?;
    let geometry = if options.magnetic_field_output.is_some() {
        Some(project.geometry().ok_or(
            "magnetic-field export requires routed geometry; length-only projects do not contain routes",
        )?)
    } else {
        None
    };
    let output_destinations = validate_output_paths(&options)?;
    let model = project.model();
    let summary = run_until(
        model,
        model.initial_state(),
        Seconds::new(options.duration_seconds)?,
        Seconds::new(options.step_seconds)?,
    )?;

    let magnetic_frames = match (
        geometry,
        options.outbound_current_direction,
        options.return_current_direction,
    ) {
        (Some(geometry), Some(outbound_direction), Some(return_direction)) => {
            Some(discharge_field_frames(
                &summary,
                geometry.outbound(),
                outbound_direction,
                geometry.return_conductor(),
                return_direction,
                &options.field_probes,
            )?)
        }
        (None, None, None) => None,
        _ => return Err("incomplete magnetic-field export configuration".into()),
    };

    let mut cleanup_warnings = Vec::new();
    let mut destinations = output_destinations.into_iter();
    if options.output == Path::new("-") {
        if let (Some(_path), Some(frames)) = (&options.magnetic_field_output, magnetic_frames) {
            let destination = destinations
                .next()
                .ok_or("missing validated magnetic-field output destination")?;
            cleanup_warnings = publish_outputs(vec![OutputRequest::new(destination, |writer| {
                write_magnetic_field_stream_csv(frames, writer)?;
                Ok(())
            })])?;
        }
        write_csv(&summary.reports, stdout)?;
    } else {
        let simulation_destination = destinations
            .next()
            .ok_or("missing validated simulation output destination")?;
        if let (Some(_path), Some(frames)) = (&options.magnetic_field_output, magnetic_frames) {
            let field_destination = destinations
                .next()
                .ok_or("missing validated magnetic-field output destination")?;
            cleanup_warnings = publish_outputs(vec![
                OutputRequest::new(simulation_destination, |writer| {
                    write_csv(&summary.reports, writer)?;
                    Ok(())
                }),
                OutputRequest::new(field_destination, |writer| {
                    write_magnetic_field_stream_csv(frames, writer)?;
                    Ok(())
                }),
            ])?;
        } else {
            cleanup_warnings =
                publish_outputs(vec![OutputRequest::new(simulation_destination, |writer| {
                    write_csv(&summary.reports, writer)?;
                    Ok(())
                })])?;
        }
    }
    for path in cleanup_warnings {
        writeln!(
            stderr,
            "output_cleanup_warning: committed outputs are complete; cleanup data remains at {}",
            path.display()
        )?;
    }

    let state = &summary.final_state;
    let residual = state.energy().residual()?;
    writeln!(stderr, "project: {}", project.name())?;
    match model.config().battery.polarization {
        Some(branch) => writeln!(
            stderr,
            "battery_polarization_branch: active; resistance_ohm={:.17e}; capacitance_f={:.17e}",
            branch.resistance.get(),
            branch.capacitance.get()
        )?,
        None => writeln!(stderr, "battery_polarization_branch: disabled")?,
    }
    match model.config().battery.empty_voltage {
        Some(empty) => writeln!(
            stderr,
            "battery_model_limits: affine OCV(SOC), empty_v={}, full_v={}; discharge-only; no electrochemical state",
            empty.get(), model.config().battery.nominal_voltage.get()
        )?,
        None => writeln!(
            stderr,
            "battery_model_limits: flat nominal OCV; discharge-only; no electrochemical state"
        )?,
    }
    writeln!(stderr, "final_time_s: {:.17}", state.time().get())?;
    writeln!(stderr, "energy_residual_j: {:.17e}", residual.get())?;
    writeln!(
        stderr,
        "normalized_energy_residual: {:.17e}",
        state.energy().normalized_residual()?
    )?;
    match state.stop_event() {
        Some(event) => writeln!(stderr, "stop_event: {}", stop_event_name(event))?,
        None => writeln!(stderr, "stop_event: none")?,
    }
    if options.output != Path::new("-") {
        writeln!(stderr, "csv: {}", options.output.display())?;
    }
    if let Some(path) = &options.magnetic_field_output {
        writeln!(stderr, "magnetic_field_csv: {}", path.display())?;
        writeln!(
            stderr,
            "magnetic_field_model: quasistatic steady-current snapshots"
        )?;
        writeln!(
            stderr,
            "magnetic_field_geometry: ideal zero-radius filament paths in vacuum"
        )?;
        writeln!(
            stderr,
            "magnetic_field_current: reported discharge current at each report endpoint"
        )?;
        writeln!(stderr, "magnetic_field_limitations: route endpoint connectivity is not validated; no induction or transient Maxwell solution")?;
    }
    Ok(())
}

fn validate_output_paths(options: &Options) -> io::Result<Vec<PathBuf>> {
    let mut destinations = Vec::with_capacity(2);
    if options.output != Path::new("-")
        && output_resolves_to_project(&options.output, &options.project)?
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "CSV output path resolves to the input project file",
        ));
    }
    if options.output != Path::new("-") {
        let destination = resolve_output_path(&options.output)?;
        validate_regular_output_destination(&destination)?;
        destinations.push(destination);
    }
    if let Some(field_output) = &options.magnetic_field_output {
        if output_resolves_to_project(field_output, &options.project)? {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "magnetic-field CSV output path resolves to the input project file",
            ));
        }
        if options.output != Path::new("-")
            && output_paths_resolve_to_same_file(&options.output, field_output)?
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "simulation and magnetic-field CSV output paths resolve to the same file",
            ));
        }
        let destination = resolve_output_path(field_output)?;
        validate_regular_output_destination(&destination)?;
        destinations.push(destination);
    }
    Ok(destinations)
}

fn validate_regular_output_destination(destination: &Path) -> io::Result<()> {
    match fs::metadata(destination) {
        Ok(metadata) if metadata.is_file() => {
            drop(OpenOptions::new().write(true).open(destination)?);
            Ok(())
        }
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "CSV output destination is not a regular file: {}",
                destination.display()
            ),
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn output_paths_resolve_to_same_file(first: &Path, second: &Path) -> io::Result<bool> {
    let first_resolved = resolve_output_path(first)?;
    let second_resolved = resolve_output_path(second)?;
    if first_resolved == second_resolved {
        return Ok(true);
    }
    match (
        fs::metadata(&first_resolved),
        fs::metadata(&second_resolved),
    ) {
        (Ok(_), Ok(_)) => same_file_identity(&first_resolved, &second_resolved),
        (Err(error), _) | (_, Err(error)) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(false),
    }
}

fn resolve_output_path(output: &Path) -> io::Result<PathBuf> {
    match fs::canonicalize(output) {
        Ok(path) => Ok(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            if fs::symlink_metadata(output)
                .map(|metadata| metadata.file_type().is_symlink())
                .unwrap_or(false)
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "CSV output path is a dangling symlink and its destination cannot be checked",
                ));
            }
            let parent = output
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            let file_name = output.file_name().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "CSV output path must name a file",
                )
            })?;
            Ok(fs::canonicalize(parent)?.join(file_name))
        }
        Err(error) => Err(error),
    }
}

fn output_resolves_to_project(output: &Path, project: &Path) -> io::Result<bool> {
    let project = fs::canonicalize(project)?;
    let output = resolve_output_path(output)?;
    if output == project {
        return Ok(true);
    }

    match fs::metadata(&output) {
        Ok(_) => same_file_identity(&project, &output),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(unix)]
fn same_file_identity(first: &Path, second: &Path) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;

    let first = fs::metadata(first)?;
    let second = fs::metadata(second)?;
    Ok(first.dev() == second.dev() && first.ino() == second.ino())
}

#[cfg(windows)]
fn same_file_identity(first: &Path, second: &Path) -> io::Result<bool> {
    same_file::is_same_file(first, second)
}

#[cfg(not(any(unix, windows)))]
fn same_file_identity(_first: &Path, _second: &Path) -> io::Result<bool> {
    Ok(false)
}

fn stop_event_name(event: &StopEvent) -> &'static str {
    match event {
        StopEvent::VoltageCutoff { .. } => "voltage_cutoff",
        StopEvent::StateOfChargeCutoff { .. } => "soc_cutoff",
    }
}

fn print_help(mut output: impl Write) -> io::Result<()> {
    writeln!(output, "ElectroCAD headless saved-project runner")?;
    writeln!(output, "Usage: electrocad --project PATH [options]")?;
    writeln!(
        output,
        "  --project PATH             validated ElectroCAD V1–V7 project"
    )?;
    writeln!(
        output,
        "  --duration-seconds N       simulated duration (default 3600)"
    )?;
    writeln!(
        output,
        "  --step-seconds N           maximum step size (default 1)"
    )?;
    writeln!(
        output,
        "  --output PATH              CSV path (default simulation.csv)"
    )?;
    writeln!(
        output,
        "  --output -                 write CSV to stdout; summary goes to stderr"
    )?;
    writeln!(
        output,
        "  --magnetic-field-output PATH write routed-project field samples to CSV"
    )?;
    writeln!(
        output,
        "  --field-probe X,Y,Z         add an SI observation point in meters (repeatable)"
    )?;
    writeln!(
        output,
        "  --field-grid X,Y,Z,DX,DY,DZ,NX,NY,NZ  origin and spacing in m, then counts (X fastest)"
    )?;
    writeln!(output, "  --outbound-current-direction along|against")?;
    writeln!(output, "  --return-current-direction along|against")?;
    writeln!(output, "  -h, --help                 show this help")?;
    writeln!(
        output,
        "Simulation CSV uses the saved lumped resistive-discharge model; it is not a spatial field or thermal solve."
    )?;
    writeln!(
        output,
        "V7 uses a linear OCV(SOC) curve. V6 can enable one discharge-only Thevenin Rp||Cp battery branch with flat nominal OCV; no charging or electrochemical cell state is modeled."
    )?;
    writeln!(
        output,
        "Field export requires routed V2–V7 paths and uses quasistatic zero-radius filaments in vacuum; route connectivity and induction are not modeled."
    )
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::output_resolves_to_project;
    use super::{execute, parse_args, Options, ParseResult};
    use electrocad_electromagnetics::VACUUM_PERMEABILITY_HENRY_PER_METER;
    use electrocad_geometry::{Point3, Polyline3};
    use electrocad_project::Project;
    use electrocad_simulation::{
        demonstration_model, run_until, write_csv, BatteryPolarizationConfig,
    };
    use electrocad_units::{AmpHours, Celsius, Farads, Meters, Ohms, Seconds, Volts};
    use std::fs;
    use std::io::Cursor;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("electrocad-cli-test-{}-{id}", std::process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn v3_project_json() -> String {
        let mut config = demonstration_model().unwrap().config().clone();
        config.battery.nominal_voltage = Volts::new(36.0).unwrap();
        config.battery.capacity = AmpHours::new(8.0).unwrap();
        config.battery.internal_resistance = Ohms::new(0.12).unwrap();
        config.battery.cutoff_voltage = Volts::new(28.0).unwrap();
        config.battery.cutoff_soc = 0.05;
        config.battery.initial_soc = 0.8;
        config.conductors[0].material = electrocad_simulation::Material::Aluminum;
        config.conductors[0].awg = 10;
        config.conductors[0].length = Meters::new(1.5).unwrap();
        config.conductors[1].length = Meters::new(2.75).unwrap();
        config.load_resistance = Ohms::new(18.0).unwrap();
        config.ambient_temperature = Celsius::new(22.0).unwrap();
        config.initial_wire_temperatures = [Celsius::new(22.0).unwrap(); 2];
        let json = Project::new("CLI non-default fixture", config)
            .unwrap()
            .to_json_pretty()
            .unwrap();
        let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
        value["schema_version"] = 3.into();
        value["project"]["model"]["revision"] = 1.into();
        value["project"]["model"]["battery"]
            .as_object_mut()
            .unwrap()
            .remove("polarization_branch");
        value["project"]
            .as_object_mut()
            .unwrap()
            .remove("route_attachments");
        value["project"]
            .as_object_mut()
            .unwrap()
            .remove("terminal_locations");
        serde_json::to_string_pretty(&value).unwrap()
    }

    fn routed_project_json() -> String {
        let config = demonstration_model().unwrap().config().clone();
        let point = |x, y, z| Point3::from_meters(x, y, z).unwrap();
        let outbound =
            Polyline3::new(vec![point(-0.05, 0.0, -1.0), point(-0.05, 0.0, 1.0)]).unwrap();
        let return_route =
            Polyline3::new(vec![point(0.05, 0.0, -1.0), point(0.05, 0.0, 1.0)]).unwrap();
        Project::new_with_geometry(
            "CLI routed fixture",
            config,
            electrocad_project::ProjectGeometry::new(outbound, return_route),
        )
        .unwrap()
        .to_json_pretty()
        .unwrap()
    }

    fn routed_v2_project_json() -> String {
        let mut value: serde_json::Value = serde_json::from_str(&routed_project_json()).unwrap();
        value["schema_version"] = 2.into();
        value["project"]["model"]["revision"] = 1.into();
        value["project"]
            .as_object_mut()
            .unwrap()
            .remove("route_attachments");
        value["project"]
            .as_object_mut()
            .unwrap()
            .remove("terminal_locations");
        let model = value["project"]["model"].as_object_mut().unwrap();
        let resistance = model["resistive_load"]["resistance_ohm"].clone();
        model.insert("load_resistance_ohm".to_owned(), resistance);
        model.remove("resistive_load");
        model["battery"]
            .as_object_mut()
            .unwrap()
            .remove("instance_id");
        model["battery"]
            .as_object_mut()
            .unwrap()
            .remove("polarization_branch");
        for role in ["outbound", "return_conductor"] {
            model["conductors"][role]
                .as_object_mut()
                .unwrap()
                .remove("instance_id");
        }
        serde_json::to_string(&value).unwrap()
    }

    fn args(project: &std::path::Path, output: &str) -> Vec<String> {
        [
            "--project".to_string(),
            project.display().to_string(),
            "--duration-seconds".to_string(),
            "2".to_string(),
            "--step-seconds".to_string(),
            "0.5".to_string(),
            "--output".to_string(),
            output.to_string(),
        ]
        .into()
    }

    fn field_args(project: &std::path::Path, field_output: &std::path::Path) -> Vec<String> {
        [
            "--project".to_string(),
            project.display().to_string(),
            "--duration-seconds".to_string(),
            "2".to_string(),
            "--step-seconds".to_string(),
            "0.5".to_string(),
            "--output".to_string(),
            "-".to_string(),
            "--magnetic-field-output".to_string(),
            field_output.display().to_string(),
            "--field-probe".to_string(),
            "0,0,0".to_string(),
            "--outbound-current-direction".to_string(),
            "along".to_string(),
            "--return-current-direction".to_string(),
            "against".to_string(),
        ]
        .into()
    }

    #[test]
    fn parse_args_requires_project_and_rejects_duplicate_options() {
        assert!(parse_args(Vec::<String>::new()).is_err());
        assert!(parse_args(
            ["--project", "design.json", "--output", "a", "--output", "b"].map(str::to_string)
        )
        .is_err());
        assert!(parse_args(
            ["--project", "design.json", "--step-seconds", "NaN"].map(str::to_string)
        )
        .is_err());
        assert!(matches!(
            parse_args(["--help".to_string()]).unwrap(),
            ParseResult::Help
        ));
    }

    #[test]
    fn execute_csv_matches_project_model_reference_and_is_repeatable() {
        let directory = TempDir::new();
        let project_path = directory.path().join("design.json");
        let json = v3_project_json();
        fs::write(&project_path, &json).unwrap();
        let project = Project::from_json(&json).unwrap();
        let reference = run_until(
            project.model(),
            project.model().initial_state(),
            Seconds::new(2.0).unwrap(),
            Seconds::new(0.5).unwrap(),
        )
        .unwrap();
        let mut expected_csv = Vec::new();
        write_csv(&reference.reports, &mut expected_csv).unwrap();

        let options = match parse_args(args(&project_path, "-")).unwrap() {
            ParseResult::Run(options) => options,
            ParseResult::Help => panic!("expected run options"),
        };
        let mut stdout = Cursor::new(Vec::new());
        let mut stderr = Cursor::new(Vec::new());
        execute(options, &mut stdout, &mut stderr).unwrap();
        assert_eq!(stdout.into_inner(), expected_csv);
        let stderr = String::from_utf8(stderr.into_inner()).unwrap();
        assert!(stderr.contains("project: CLI non-default fixture"));
        assert!(stderr.contains("final_time_s: 2.00000000000000000"));
        assert!(stderr.contains("energy_residual_j:"));
        assert!(stderr.contains("stop_event: none"));

        let options = match parse_args(args(&project_path, "-")).unwrap() {
            ParseResult::Run(options) => options,
            ParseResult::Help => panic!("expected run options"),
        };
        let mut repeated_stdout = Cursor::new(Vec::new());
        execute(options, &mut repeated_stdout, &mut Cursor::new(Vec::new())).unwrap();
        assert_eq!(repeated_stdout.into_inner(), expected_csv);
    }

    #[test]
    fn execute_reports_active_polarization_settings_and_exports_them_in_csv() {
        let directory = TempDir::new();
        let project_path = directory.path().join("polarized.json");
        let mut config = demonstration_model().unwrap().config().clone();
        config.battery.polarization = Some(BatteryPolarizationConfig {
            resistance: Ohms::new(0.075).unwrap(),
            capacitance: Farads::new(8_000.0).unwrap(),
        });
        let project = Project::new("Polarized CLI fixture", config).unwrap();
        fs::write(&project_path, project.to_json_pretty().unwrap()).unwrap();

        let options = match parse_args(args(&project_path, "-")).unwrap() {
            ParseResult::Run(options) => options,
            ParseResult::Help => panic!("expected run options"),
        };
        let mut stdout = Cursor::new(Vec::new());
        let mut stderr = Cursor::new(Vec::new());
        execute(options, &mut stdout, &mut stderr).unwrap();

        let csv = String::from_utf8(stdout.into_inner()).unwrap();
        assert!(csv.starts_with("time_s,elapsed_s,soc,"));
        assert!(csv.contains("battery_polarization_stored_energy_change_j"));
        assert!(csv.contains(",0.075,8000,"));
        assert!(csv.contains("endpoint_instantaneous,cumulative_and_interval_integrals"));
        let summary = String::from_utf8(stderr.into_inner()).unwrap();
        assert!(summary.contains("battery_polarization_branch: active"));
        assert!(summary.contains("resistance_ohm="));
        assert!(summary.contains("capacitance_f="));
        assert!(summary.contains("battery_model_limits: flat nominal OCV; discharge-only"));
    }

    #[test]
    fn execute_writes_file_after_success_and_invalid_project_preserves_it() {
        let directory = TempDir::new();
        let project_path = directory.path().join("design.json");
        fs::write(&project_path, v3_project_json()).unwrap();
        let output_path = directory.path().join("simulation.csv");
        fs::write(&output_path, "preserve this until the run succeeds").unwrap();

        let options = Options {
            project: project_path.clone(),
            duration_seconds: 2.0,
            step_seconds: 0.5,
            output: output_path.clone(),
            magnetic_field_output: None,
            field_probes: Vec::new(),
            outbound_current_direction: None,
            return_current_direction: None,
        };
        execute(options, &mut Vec::new(), &mut Vec::new()).unwrap();
        let written_csv = fs::read(&output_path).unwrap();
        assert!(written_csv.starts_with(b"time_s,elapsed_s,soc,"));

        let invalid_json =
            v3_project_json().replace("\"schema_version\": 3", "\"schema_version\": 99");
        fs::write(&project_path, invalid_json).unwrap();
        fs::write(&output_path, &written_csv).unwrap();
        let options = Options {
            project: project_path,
            duration_seconds: 2.0,
            step_seconds: 0.5,
            output: output_path.clone(),
            magnetic_field_output: None,
            field_probes: Vec::new(),
            outbound_current_direction: None,
            return_current_direction: None,
        };
        assert!(execute(options, &mut Vec::new(), &mut Vec::new()).is_err());
        assert_eq!(fs::read(output_path).unwrap(), written_csv);
    }

    #[test]
    fn invalid_time_step_does_not_truncate_output() {
        let directory = TempDir::new();
        let project_path = directory.path().join("design.json");
        fs::write(&project_path, v3_project_json()).unwrap();
        let output_path = directory.path().join("simulation.csv");
        fs::write(&output_path, "existing output").unwrap();
        let options = Options {
            project: project_path,
            duration_seconds: 2.0,
            step_seconds: 0.0,
            output: output_path.clone(),
            magnetic_field_output: None,
            field_probes: Vec::new(),
            outbound_current_direction: None,
            return_current_direction: None,
        };

        assert!(execute(options, &mut Vec::new(), &mut Vec::new()).is_err());
        assert_eq!(fs::read(output_path).unwrap(), b"existing output");
    }

    #[test]
    fn rejects_output_path_that_resolves_to_the_input_project() {
        let directory = TempDir::new();
        let project_path = directory.path().join("design.json");
        let project_json = v3_project_json();
        fs::write(&project_path, &project_json).unwrap();
        let options = Options {
            project: project_path.clone(),
            duration_seconds: 2.0,
            step_seconds: 0.5,
            output: project_path.clone(),
            magnetic_field_output: None,
            field_probes: Vec::new(),
            outbound_current_direction: None,
            return_current_direction: None,
        };

        let error = execute(options, &mut Vec::new(), &mut Vec::new()).unwrap_err();
        assert!(error.to_string().contains("resolves to the input project"));
        assert_eq!(fs::read(project_path).unwrap(), project_json.as_bytes());
    }

    #[cfg(unix)]
    #[test]
    fn detects_existing_output_symlink_to_input_project() {
        let directory = TempDir::new();
        let project_path = directory.path().join("design.json");
        let output_link = directory.path().join("result.csv");
        fs::write(&project_path, v3_project_json()).unwrap();
        std::os::unix::fs::symlink(&project_path, &output_link).unwrap();

        assert!(output_resolves_to_project(&output_link, &project_path).unwrap());
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn detects_hard_link_output_to_input_project_and_preserves_source() {
        let directory = TempDir::new();
        let project_path = directory.path().join("design.json");
        let output_link = directory.path().join("result.csv");
        let project_json = v3_project_json();
        fs::write(&project_path, &project_json).unwrap();
        fs::hard_link(&project_path, &output_link).unwrap();
        let options = Options {
            project: project_path.clone(),
            duration_seconds: 2.0,
            step_seconds: 0.5,
            output: output_link,
            magnetic_field_output: None,
            field_probes: Vec::new(),
            outbound_current_direction: None,
            return_current_direction: None,
        };

        let error = execute(options, &mut Vec::new(), &mut Vec::new()).unwrap_err();
        assert!(error.to_string().contains("resolves to the input project"));
        assert_eq!(fs::read(project_path).unwrap(), project_json.as_bytes());
    }

    #[test]
    fn parse_args_requires_complete_explicit_field_export_configuration() {
        let parse =
            |arguments: &[&str]| parse_args(arguments.iter().map(|value| (*value).to_string()));
        assert!(parse(&["--project", "p.json", "--field-probe", "0,0,0"]).is_err());
        assert!(parse(&["--project", "p.json", "--magnetic-field-output", "b.csv"]).is_err());
        assert!(parse(&[
            "--project",
            "p.json",
            "--magnetic-field-output",
            "b.csv",
            "--field-probe",
            "0,0,0",
            "--outbound-current-direction",
            "along",
        ])
        .is_err());
        assert!(parse(&[
            "--project",
            "p.json",
            "--magnetic-field-output",
            "b.csv",
            "--field-probe",
            "0,0",
            "--outbound-current-direction",
            "along",
            "--return-current-direction",
            "against",
        ])
        .is_err());
        assert!(parse(&[
            "--project",
            "p.json",
            "--magnetic-field-output",
            "b.csv",
            "--field-probe",
            "0,NaN,0",
            "--outbound-current-direction",
            "along",
            "--return-current-direction",
            "against",
        ])
        .is_err());
        assert!(parse(&[
            "--project",
            "p.json",
            "--magnetic-field-output",
            "b.csv",
            "--field-probe",
            "0,0,0",
            "--outbound-current-direction",
            "forward",
            "--return-current-direction",
            "against",
        ])
        .is_err());
    }

    #[test]
    fn routed_project_field_csv_matches_independent_two_wire_midpoint_reference() {
        let directory = TempDir::new();
        let project_path = directory.path().join("routed-design.json");
        let field_path = directory.path().join("field.csv");
        let json = routed_project_json();
        fs::write(&project_path, &json).unwrap();
        let project = Project::from_json(&json).unwrap();
        let expected_run = run_until(
            project.model(),
            project.model().initial_state(),
            Seconds::new(2.0).unwrap(),
            Seconds::new(0.5).unwrap(),
        )
        .unwrap();
        let mut expected_simulation_csv = Vec::new();
        write_csv(&expected_run.reports, &mut expected_simulation_csv).unwrap();

        let options = match parse_args(field_args(&project_path, &field_path)).unwrap() {
            ParseResult::Run(options) => options,
            ParseResult::Help => panic!("expected run options"),
        };
        let mut simulation_stdout = Cursor::new(Vec::new());
        let mut stderr = Cursor::new(Vec::new());
        execute(options, &mut simulation_stdout, &mut stderr).unwrap();
        assert_eq!(simulation_stdout.into_inner(), expected_simulation_csv);
        assert!(String::from_utf8(stderr.into_inner())
            .unwrap()
            .contains("ideal zero-radius filament paths in vacuum"));

        let csv = fs::read_to_string(field_path).unwrap();
        let rows = csv.lines().collect::<Vec<_>>();
        assert_eq!(rows.len(), expected_run.reports.len() + 1);
        assert_eq!(
            rows[0],
            "frame_index,time_s,observation_index,x_m,y_m,z_m,b_x_t,b_y_t,b_z_t,status,error_code"
        );
        let half_separation = 0.05_f64;
        let route_half_length = 1.0_f64;
        for (index, (line, report)) in rows[1..].iter().zip(&expected_run.reports).enumerate() {
            let columns = line.split(',').collect::<Vec<_>>();
            assert_eq!(columns.len(), 11);
            assert_eq!(columns[0].parse::<usize>().unwrap(), index);
            assert_eq!(columns[1].parse::<f64>().unwrap(), report.time.get());
            assert_eq!(columns[2], "0");
            assert_eq!(&columns[3..6], &["0", "0", "0"]);
            assert_eq!(columns[9], "ok");
            assert_eq!(columns[10], "");

            let measured = [
                columns[6].parse::<f64>().unwrap(),
                columns[7].parse::<f64>().unwrap(),
                columns[8].parse::<f64>().unwrap(),
            ];
            // Independent finite-segment Biot–Savart result: each symmetric
            // 2 m route contributes μ0 I L / (4π a sqrt(a² + h²)) in +Y.
            let expected_y = 2.0
                * VACUUM_PERMEABILITY_HENRY_PER_METER
                * report.current.get()
                * (2.0 * route_half_length)
                / (4.0
                    * std::f64::consts::PI
                    * half_separation
                    * half_separation.hypot(route_half_length));
            let tolerance = expected_y.abs() * 1.0e-12;
            assert!(measured[0].abs() <= tolerance, "Bx was {}", measured[0]);
            assert!(
                (measured[1] - expected_y).abs() <= tolerance,
                "By was {}, expected {expected_y}, tolerance {tolerance}",
                measured[1]
            );
            assert!(measured[2].abs() <= tolerance, "Bz was {}", measured[2]);
        }
    }

    #[test]
    fn execute_publishes_both_csv_files_for_existing_and_missing_destinations() {
        for existing in [false, true] {
            let directory = TempDir::new();
            let project_path = directory.path().join("routed-design.json");
            let simulation_path = directory.path().join("simulation.csv");
            let field_path = directory.path().join("field.csv");
            fs::write(&project_path, routed_project_json()).unwrap();
            if existing {
                fs::write(&simulation_path, b"old simulation").unwrap();
                fs::write(&field_path, b"old field").unwrap();
            }
            let options = Options {
                project: project_path,
                duration_seconds: 2.0,
                step_seconds: 0.5,
                output: simulation_path.clone(),
                magnetic_field_output: Some(field_path.clone()),
                field_probes: vec![Point3::from_meters(0.0, 0.0, 0.0).unwrap()],
                outbound_current_direction: Some(
                    electrocad_electromagnetics::StoredRouteCurrentDirection::AlongVertices,
                ),
                return_current_direction: Some(
                    electrocad_electromagnetics::StoredRouteCurrentDirection::AgainstVertices,
                ),
            };

            execute(options, &mut Vec::new(), &mut Vec::new()).unwrap();
            assert!(fs::read(&simulation_path)
                .unwrap()
                .starts_with(b"time_s,elapsed_s,soc,"));
            assert!(fs::read(&field_path).unwrap().starts_with(
                b"frame_index,time_s,observation_index,x_m,y_m,z_m,b_x_t,b_y_t,b_z_t,status,error_code"
            ));
        }
    }

    #[test]
    fn symmetric_parallel_routes_cancel_when_their_stored_directions_match() {
        let directory = TempDir::new();
        let project_path = directory.path().join("routed-design.json");
        let field_path = directory.path().join("field.csv");
        fs::write(&project_path, routed_project_json()).unwrap();
        let mut arguments = field_args(&project_path, &field_path);
        let return_direction = arguments
            .windows(2)
            .position(|pair| pair[0] == "--return-current-direction")
            .unwrap();
        arguments[return_direction + 1] = "along".to_string();
        let options = match parse_args(arguments).unwrap() {
            ParseResult::Run(options) => options,
            ParseResult::Help => panic!("expected run options"),
        };
        execute(options, &mut Vec::new(), &mut Vec::new()).unwrap();

        for line in fs::read_to_string(field_path).unwrap().lines().skip(1) {
            let columns = line.split(',').collect::<Vec<_>>();
            assert_eq!(columns[9], "ok");
            let b = [
                columns[6].parse::<f64>().unwrap(),
                columns[7].parse::<f64>().unwrap(),
                columns[8].parse::<f64>().unwrap(),
            ];
            assert!(b.into_iter().all(|component| component.abs() < 1.0e-20));
        }
    }

    #[test]
    fn routed_v2_project_exports_multiple_probe_points_in_stored_order() {
        let directory = TempDir::new();
        let project_path = directory.path().join("routed-v2-design.json");
        let field_path = directory.path().join("field.csv");
        fs::write(&project_path, routed_v2_project_json()).unwrap();
        let mut arguments = field_args(&project_path, &field_path);
        let probe = arguments
            .windows(2)
            .position(|pair| pair[0] == "--field-probe")
            .unwrap();
        arguments.splice(
            probe + 2..probe + 2,
            ["--field-probe".to_string(), "0,0.01,0".to_string()],
        );
        let options = match parse_args(arguments).unwrap() {
            ParseResult::Run(options) => options,
            ParseResult::Help => panic!("expected run options"),
        };
        execute(options, &mut Vec::new(), &mut Vec::new()).unwrap();

        let rows = fs::read_to_string(field_path).unwrap();
        let rows = rows.lines().skip(1).collect::<Vec<_>>();
        assert_eq!(rows.len(), 8);
        for frame_rows in rows.chunks_exact(2) {
            let first = frame_rows[0].split(',').collect::<Vec<_>>();
            let second = frame_rows[1].split(',').collect::<Vec<_>>();
            assert_eq!(first[0], second[0]);
            assert_eq!(first[2], "0");
            assert_eq!(second[2], "1");
            assert_eq!(&first[3..6], &["0", "0", "0"]);
            assert_eq!(&second[3..6], &["0", "0.01", "0"]);
            assert_eq!(first[9], "ok");
            assert_eq!(second[9], "ok");
        }
    }

    #[test]
    fn singular_probe_is_preserved_as_a_point_local_csv_error() {
        let directory = TempDir::new();
        let project_path = directory.path().join("routed-design.json");
        let field_path = directory.path().join("field.csv");
        fs::write(&project_path, routed_project_json()).unwrap();
        let mut arguments = field_args(&project_path, &field_path);
        let probe = arguments
            .windows(2)
            .position(|pair| pair[0] == "--field-probe")
            .unwrap();
        arguments[probe + 1] = "-0.05,0,0".to_string();
        let options = match parse_args(arguments).unwrap() {
            ParseResult::Run(options) => options,
            ParseResult::Help => panic!("expected run options"),
        };
        execute(options, &mut Vec::new(), &mut Vec::new()).unwrap();

        let rows = fs::read_to_string(field_path).unwrap();
        for line in rows.lines().skip(1) {
            let columns = line.split(',').collect::<Vec<_>>();
            assert_eq!(&columns[3..6], &["-0.05", "0", "0"]);
            assert_eq!(&columns[6..9], &["", "", ""]);
            assert_eq!(&columns[9..], &["error", "observation_on_wire_segment"]);
        }
    }

    #[test]
    fn field_export_rejects_geometry_free_project_without_truncating_outputs() {
        let directory = TempDir::new();
        let project_path = directory.path().join("design.json");
        let simulation_path = directory.path().join("simulation.csv");
        let field_path = directory.path().join("field.csv");
        fs::write(&project_path, v3_project_json()).unwrap();
        fs::write(&simulation_path, b"keep simulation").unwrap();
        fs::write(&field_path, b"keep field").unwrap();
        let mut arguments = field_args(&project_path, &field_path);
        let output_arg = arguments
            .windows(2)
            .position(|pair| pair[0] == "--output")
            .unwrap();
        arguments[output_arg + 1] = simulation_path.display().to_string();
        let options = match parse_args(arguments).unwrap() {
            ParseResult::Run(options) => options,
            ParseResult::Help => panic!("expected run options"),
        };

        let error = execute(options, &mut Vec::new(), &mut Vec::new()).unwrap_err();
        assert!(error.to_string().contains("requires routed geometry"));
        assert_eq!(fs::read(simulation_path).unwrap(), b"keep simulation");
        assert_eq!(fs::read(field_path).unwrap(), b"keep field");
    }

    #[test]
    fn failed_simulation_does_not_truncate_either_export() {
        let directory = TempDir::new();
        let project_path = directory.path().join("routed-design.json");
        let simulation_path = directory.path().join("simulation.csv");
        let field_path = directory.path().join("field.csv");
        fs::write(&project_path, routed_project_json()).unwrap();
        fs::write(&simulation_path, b"keep simulation").unwrap();
        fs::write(&field_path, b"keep field").unwrap();
        let mut arguments = field_args(&project_path, &field_path);
        let output_arg = arguments
            .windows(2)
            .position(|pair| pair[0] == "--output")
            .unwrap();
        arguments[output_arg + 1] = simulation_path.display().to_string();
        let mut options = match parse_args(arguments).unwrap() {
            ParseResult::Run(options) => options,
            ParseResult::Help => panic!("expected run options"),
        };
        options.step_seconds = 0.0;

        assert!(execute(options, &mut Vec::new(), &mut Vec::new()).is_err());
        assert_eq!(fs::read(simulation_path).unwrap(), b"keep simulation");
        assert_eq!(fs::read(field_path).unwrap(), b"keep field");
    }

    #[test]
    fn output_alias_validation_rejects_identical_paths_without_truncating_the_target() {
        let directory = TempDir::new();
        let project_path = directory.path().join("routed-design.json");
        let shared_output = directory.path().join("shared.csv");
        fs::write(&project_path, routed_project_json()).unwrap();
        fs::write(&shared_output, b"preserve aliased output").unwrap();
        let mut arguments = field_args(&project_path, &shared_output);
        let output_arg = arguments
            .windows(2)
            .position(|pair| pair[0] == "--output")
            .unwrap();
        arguments[output_arg + 1] = shared_output.display().to_string();
        let options = match parse_args(arguments).unwrap() {
            ParseResult::Run(options) => options,
            ParseResult::Help => panic!("expected run options"),
        };

        let error = execute(options, &mut Vec::new(), &mut Vec::new()).unwrap_err();
        assert!(error.to_string().contains("resolve to the same file"));
        assert_eq!(fs::read(shared_output).unwrap(), b"preserve aliased output");
    }

    #[cfg(unix)]
    #[test]
    fn dangling_field_output_symlink_to_absent_simulation_output_is_rejected_before_creation() {
        let directory = TempDir::new();
        let project_path = directory.path().join("routed-design.json");
        let simulation_path = directory.path().join("simulation.csv");
        let field_path = directory.path().join("field.csv");
        fs::write(&project_path, routed_project_json()).unwrap();
        std::os::unix::fs::symlink("simulation.csv", &field_path).unwrap();

        let mut arguments = field_args(&project_path, &field_path);
        let output_arg = arguments
            .windows(2)
            .position(|pair| pair[0] == "--output")
            .unwrap();
        arguments[output_arg + 1] = simulation_path.display().to_string();
        let options = match parse_args(arguments).unwrap() {
            ParseResult::Run(options) => options,
            ParseResult::Help => panic!("expected run options"),
        };

        let error = execute(options, &mut Vec::new(), &mut Vec::new()).unwrap_err();
        assert!(error.to_string().contains("dangling symlink"));
        assert!(!simulation_path.exists());
        assert!(fs::symlink_metadata(field_path)
            .unwrap()
            .file_type()
            .is_symlink());
    }

    #[test]
    fn output_alias_validation_rejects_hard_linked_destinations() {
        let directory = TempDir::new();
        let first = directory.path().join("first.csv");
        let second = directory.path().join("second.csv");
        fs::write(&first, b"shared inode").unwrap();
        fs::hard_link(&first, &second).unwrap();
        assert!(super::output_paths_resolve_to_same_file(&first, &second).unwrap());
    }

    #[test]
    fn field_output_alias_to_project_is_rejected_before_changing_project_bytes() {
        let directory = TempDir::new();
        let project_path = directory.path().join("routed-design.json");
        let project_json = routed_project_json();
        fs::write(&project_path, &project_json).unwrap();
        let mut arguments = field_args(&project_path, &project_path);
        let simulation_output = directory.path().join("simulation.csv");
        let output_arg = arguments
            .windows(2)
            .position(|pair| pair[0] == "--output")
            .unwrap();
        arguments[output_arg + 1] = simulation_output.display().to_string();
        let options = match parse_args(arguments).unwrap() {
            ParseResult::Run(options) => options,
            ParseResult::Help => panic!("expected run options"),
        };

        let error = execute(options, &mut Vec::new(), &mut Vec::new()).unwrap_err();
        assert!(error
            .to_string()
            .contains("magnetic-field CSV output path resolves"));
        assert_eq!(fs::read(project_path).unwrap(), project_json.as_bytes());
        assert!(!simulation_output.exists());
    }
}
