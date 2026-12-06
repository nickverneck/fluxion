use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use electrocad_project::Project;
use electrocad_simulation::{demonstration_model, run_until, write_csv, Material};
use electrocad_units::{AmpHours, Celsius, Meters, Ohms, Seconds, Volts};

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "electrocad-cli-process-test-{}-{id}",
            std::process::id()
        ));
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

fn fixture_json() -> String {
    let mut config = demonstration_model().unwrap().config().clone();
    config.battery.nominal_voltage = Volts::new(36.0).unwrap();
    config.battery.capacity = AmpHours::new(8.0).unwrap();
    config.battery.internal_resistance = Ohms::new(0.12).unwrap();
    config.battery.cutoff_voltage = Volts::new(28.0).unwrap();
    config.battery.cutoff_soc = 0.05;
    config.battery.initial_soc = 0.8;
    config.conductors[0].material = Material::Aluminum;
    config.conductors[0].awg = 10;
    config.conductors[0].length = Meters::new(1.5).unwrap();
    config.conductors[1].length = Meters::new(2.75).unwrap();
    config.load_resistance = Ohms::new(18.0).unwrap();
    config.ambient_temperature = Celsius::new(22.0).unwrap();
    config.initial_wire_temperatures = [Celsius::new(22.0).unwrap(); 2];
    let json = Project::new("CLI process fixture", config)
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

fn command(project_path: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_electrocad"));
    command
        .arg("--project")
        .arg(project_path)
        .arg("--duration-seconds")
        .arg("2")
        .arg("--step-seconds")
        .arg("0.5");
    command
}

#[test]
fn stdout_is_only_csv_and_stderr_contains_summary() {
    let directory = TempDir::new();
    let project_path = directory.path().join("design.json");
    let project_json = fixture_json();
    fs::write(&project_path, &project_json).unwrap();

    let csv_one = command(&project_path)
        .arg("--output")
        .arg("-")
        .output()
        .unwrap();
    let csv_two = command(&project_path)
        .arg("--output")
        .arg("-")
        .output()
        .unwrap();
    assert!(csv_one.status.success());
    assert!(csv_two.status.success());
    assert_eq!(csv_one.stdout, csv_two.stdout);
    assert!(csv_one.stdout.starts_with(b"time_s,elapsed_s,soc,"));
    assert!(!csv_one.stderr.is_empty());
    let summary = String::from_utf8(csv_one.stderr).unwrap();
    assert!(summary.contains("final_time_s: 2.00000000000000000"));
    assert!(summary.contains("energy_residual_j:"));

    let project = Project::from_json(&project_json).unwrap();
    let expected = run_until(
        project.model(),
        project.model().initial_state(),
        Seconds::new(2.0).unwrap(),
        Seconds::new(0.5).unwrap(),
    )
    .unwrap();
    let mut expected_csv = Vec::new();
    write_csv(&expected.reports, &mut expected_csv).unwrap();
    assert_eq!(csv_two.stdout, expected_csv);

    let output_path = directory.path().join("simulation.csv");
    let output = command(&project_path)
        .arg("--output")
        .arg(&output_path)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(fs::read(output_path).unwrap(), expected_csv);
}

#[test]
fn invalid_project_does_not_create_or_truncate_output() {
    let directory = TempDir::new();
    let project_path = directory.path().join("unsupported.json");
    let invalid = fixture_json().replace("\"schema_version\": 3", "\"schema_version\": 99");
    fs::write(&project_path, invalid).unwrap();
    let output_path = directory.path().join("simulation.csv");

    let output = command(&project_path)
        .arg("--output")
        .arg(&output_path)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(!output_path.exists());

    fs::write(&output_path, "existing content").unwrap();
    let output = command(&project_path)
        .arg("--output")
        .arg(&output_path)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(fs::read(&output_path).unwrap(), b"existing content");
}

#[test]
fn output_path_cannot_overwrite_the_input_project() {
    let directory = TempDir::new();
    let project_path = directory.path().join("design.json");
    let json = fixture_json();
    fs::write(&project_path, &json).unwrap();

    let output = command(&project_path)
        .arg("--output")
        .arg(&project_path)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains("resolves to the input project"));
    assert_eq!(fs::read(project_path).unwrap(), json.as_bytes());
}
