use std::error::Error;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use electrocad_project::Project;
use electrocad_simulation::{run_until, write_csv, StopEvent};
use electrocad_units::Seconds;

type CliResult<T> = Result<T, Box<dyn Error>>;

#[derive(Debug, PartialEq)]
struct Options {
    project: PathBuf,
    duration_seconds: f64,
    step_seconds: f64,
    output: PathBuf,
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
    let mut seen_duration = false;
    let mut seen_step = false;
    let mut seen_output = false;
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
            _ => return Err(format!("unknown option '{flag}'").into()),
        }
    }

    let project = project.ok_or("required option --project is missing")?;
    // Validate scalar domains before any output file is opened. Simulation
    // performs the positive duration/step checks before advancing state.
    Seconds::new(duration_seconds)?;
    Seconds::new(step_seconds)?;

    Ok(ParseResult::Run(Options {
        project,
        duration_seconds,
        step_seconds,
        output,
    }))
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
    if options.output != Path::new("-")
        && output_resolves_to_project(&options.output, &options.project)?
    {
        return Err("CSV output path resolves to the input project file".into());
    }
    let model = project.model();
    let summary = run_until(
        model,
        model.initial_state(),
        Seconds::new(options.duration_seconds)?,
        Seconds::new(options.step_seconds)?,
    )?;

    if options.output == Path::new("-") {
        write_csv(&summary.reports, stdout)?;
    } else {
        let file = File::create(&options.output)?;
        write_csv(&summary.reports, file)?;
    }

    let state = &summary.final_state;
    let residual = state.energy().residual()?;
    writeln!(stderr, "project: {}", project.name())?;
    writeln!(stderr, "final_time_s: {:.17}", state.time().get())?;
    writeln!(stderr, "energy_residual_j: {:.17e}", residual.get())?;
    match state.stop_event() {
        Some(event) => writeln!(stderr, "stop_event: {}", stop_event_name(event))?,
        None => writeln!(stderr, "stop_event: none")?,
    }
    if options.output != Path::new("-") {
        writeln!(stderr, "csv: {}", options.output.display())?;
    }
    Ok(())
}

fn output_resolves_to_project(output: &Path, project: &Path) -> io::Result<bool> {
    let project = fs::canonicalize(project)?;
    let output = match fs::canonicalize(output) {
        Ok(output) => output,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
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
            fs::canonicalize(parent)?.join(file_name)
        }
        Err(error) => return Err(error),
    };
    if output == project {
        return Ok(true);
    }

    let project_metadata = fs::metadata(&project)?;
    match fs::metadata(&output) {
        Ok(output_metadata) => Ok(same_file_identity(&project_metadata, &output_metadata)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(unix)]
fn same_file_identity(first: &fs::Metadata, second: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;

    first.dev() == second.dev() && first.ino() == second.ino()
}

#[cfg(windows)]
fn same_file_identity(first: &fs::Metadata, second: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;

    matches!(
        (
            first.volume_serial_number(),
            first.file_index(),
            second.volume_serial_number(),
            second.file_index()
        ),
        (Some(first_volume), Some(first_index), Some(second_volume), Some(second_index))
            if first_volume == second_volume && first_index == second_index
    )
}

#[cfg(not(any(unix, windows)))]
fn same_file_identity(_first: &fs::Metadata, _second: &fs::Metadata) -> bool {
    false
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
        "  --project PATH             validated ElectroCAD V1/V2/V3 project"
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
    writeln!(output, "  -h, --help                 show this help")?;
    writeln!(
        output,
        "Uses the saved lumped resistive-discharge model; it does not simulate project geometry or fields."
    )
}

#[cfg(test)]
mod tests {
    use super::{execute, output_resolves_to_project, parse_args, Options, ParseResult};
    use electrocad_project::Project;
    use electrocad_simulation::{demonstration_model, run_until, write_csv};
    use electrocad_units::{AmpHours, Celsius, Meters, Ohms, Seconds, Volts};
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
        Project::new("CLI non-default fixture", config)
            .unwrap()
            .to_json_pretty()
            .unwrap()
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
        };

        let error = execute(options, &mut Vec::new(), &mut Vec::new()).unwrap_err();
        assert!(error.to_string().contains("resolves to the input project"));
        assert_eq!(fs::read(project_path).unwrap(), project_json.as_bytes());
    }
}
