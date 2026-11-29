//! Versioned, headless project-file persistence for ElectroCAD's lumped
//! battery, two-conductor, and resistive-load design.
//!
//! The JSON DTO is deliberately separate from solver structs. It stores design
//! inputs only: no evolving state, history, reports, or cached results. Every
//! decoded configuration is passed through [`SimulationModel::new`] before a
//! [`Project`] is returned.

use std::fmt;

use electrocad_simulation::{
    BatteryConfig, Material, SimError, SimulationConfig, SimulationModel, WireConfig,
};
pub use electrocad_simulation::{ALUMINUM_1350_EC_H1X_PROFILE_ID, COPPER_IACS_PROFILE_ID};
use electrocad_units::{
    AmpHours, Celsius, Meters, Ohms, QuantityError, Volts, WattsPerSquareMeterKelvin,
};
use serde::{Deserialize, Serialize};

/// Top-level discriminator for ElectroCAD project files.
pub const PROJECT_FORMAT: &str = "electrocad-project";
/// Current serialized document schema version.
pub const SCHEMA_VERSION: u32 = 1;
/// Physics-model identifier supported by this project schema.
pub const MODEL_KIND: &str = "lumped_resistive_discharge";
/// Physics assumption revision supported by this project schema.
pub const MODEL_REVISION: u32 = 1;

/// A project name and validated immutable design model.
#[derive(Clone, Debug)]
pub struct Project {
    name: String,
    model: SimulationModel,
}

impl Project {
    /// Creates a project from design inputs, validating them with the headless
    /// simulation model before storing them.
    pub fn new(name: impl Into<String>, config: SimulationConfig) -> Result<Self, ProjectError> {
        let name = validate_name(name.into())?;
        let model = SimulationModel::new(config).map_err(ProjectError::InvalidModel)?;
        Ok(Self { name, model })
    }

    /// Loads a strict V1 project document and validates its design inputs.
    pub fn from_json(json: &str) -> Result<Self, ProjectError> {
        let value: serde_json::Value = serde_json::from_str(json).map_err(ProjectError::Json)?;
        let object = value
            .as_object()
            .ok_or(ProjectError::InvalidDocumentHeader)?;

        match object.get("format").and_then(serde_json::Value::as_str) {
            Some(PROJECT_FORMAT) => {}
            _ => return Err(ProjectError::WrongFormat),
        }

        let schema_version = object
            .get("schema_version")
            .and_then(serde_json::Value::as_u64)
            .ok_or(ProjectError::InvalidSchemaVersion)?;
        if schema_version != u64::from(SCHEMA_VERSION) {
            return Err(ProjectError::UnsupportedSchemaVersion(schema_version));
        }

        // Deserialize from the original text after dispatch so Serde can reject
        // duplicate field names as well as unknown names. Building a DTO from
        // `Value` would silently retain only the last duplicate key.
        let document: ProjectFileV1 = serde_json::from_str(json).map_err(ProjectError::Json)?;
        if document.project.model.kind != MODEL_KIND {
            return Err(ProjectError::UnsupportedModelKind(
                document.project.model.kind,
            ));
        }
        if document.project.model.revision != MODEL_REVISION {
            return Err(ProjectError::UnsupportedModelRevision(
                document.project.model.revision,
            ));
        }

        let name = validate_name(document.project.name)?;
        let config = document.project.model.into_config()?;
        let model = SimulationModel::new(config).map_err(ProjectError::InvalidModel)?;
        Ok(Self { name, model })
    }

    /// Encodes the validated design as deterministic, pretty-printed V1 JSON.
    pub fn to_json_pretty(&self) -> Result<String, ProjectError> {
        let document = ProjectFileV1::from_project(self);
        serde_json::to_string_pretty(&document).map_err(ProjectError::Json)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn model(&self) -> &SimulationModel {
        &self.model
    }

    pub fn into_model(self) -> SimulationModel {
        self.model
    }
}

fn validate_name(name: String) -> Result<String, ProjectError> {
    if name.trim().is_empty() {
        return Err(ProjectError::InvalidProjectName);
    }
    if name.chars().any(char::is_control) {
        return Err(ProjectError::InvalidProjectName);
    }
    Ok(name)
}

/// Errors from parsing, decoding, or validating an ElectroCAD project file.
#[derive(Debug)]
pub enum ProjectError {
    Json(serde_json::Error),
    InvalidDocumentHeader,
    WrongFormat,
    InvalidSchemaVersion,
    UnsupportedSchemaVersion(u64),
    UnsupportedModelKind(String),
    UnsupportedModelRevision(u32),
    UnknownMaterialProfile(String),
    InvalidProjectName,
    InvalidQuantity(QuantityError),
    InvalidModel(SimError),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "invalid project JSON: {error}"),
            Self::InvalidDocumentHeader => write!(f, "project document must be a JSON object"),
            Self::WrongFormat => write!(f, "project format must be {PROJECT_FORMAT:?}"),
            Self::InvalidSchemaVersion => write!(f, "schema_version must be an unsigned integer"),
            Self::UnsupportedSchemaVersion(version) => {
                write!(f, "unsupported project schema version {version}")
            }
            Self::UnsupportedModelKind(kind) => {
                write!(f, "unsupported simulation model kind {kind:?}")
            }
            Self::UnsupportedModelRevision(revision) => {
                write!(f, "unsupported simulation model revision {revision}")
            }
            Self::UnknownMaterialProfile(profile_id) => {
                write!(f, "unknown material profile ID {profile_id:?}")
            }
            Self::InvalidProjectName => write!(
                f,
                "project name must be non-empty and contain no control characters"
            ),
            Self::InvalidQuantity(error) => write!(f, "invalid project quantity: {error}"),
            Self::InvalidModel(error) => write!(f, "invalid project model: {error}"),
        }
    }
}

impl std::error::Error for ProjectError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::InvalidQuantity(error) => Some(error),
            Self::InvalidModel(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectFileV1 {
    format: String,
    schema_version: u32,
    project: ProjectBodyV1,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectBodyV1 {
    name: String,
    model: ModelV1,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelV1 {
    kind: String,
    revision: u32,
    battery: BatteryV1,
    conductors: ConductorsV1,
    load_resistance_ohm: f64,
    ambient_temperature_c: f64,
    convection_coefficient_w_m2_k: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BatteryV1 {
    nominal_voltage_v: f64,
    capacity_ah: f64,
    internal_resistance_ohm: f64,
    cutoff_voltage_v: f64,
    cutoff_soc: f64,
    initial_soc: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConductorsV1 {
    outbound: ConductorV1,
    return_conductor: ConductorV1,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConductorV1 {
    material_profile_id: String,
    awg: u8,
    length_m: f64,
    initial_temperature_c: f64,
}

impl ProjectFileV1 {
    fn from_project(project: &Project) -> Self {
        let config = project.model.config();
        Self {
            format: PROJECT_FORMAT.to_owned(),
            schema_version: SCHEMA_VERSION,
            project: ProjectBodyV1 {
                name: project.name.clone(),
                model: ModelV1 {
                    kind: MODEL_KIND.to_owned(),
                    revision: MODEL_REVISION,
                    battery: BatteryV1 {
                        nominal_voltage_v: config.battery.nominal_voltage.get(),
                        capacity_ah: config.battery.capacity.get(),
                        internal_resistance_ohm: config.battery.internal_resistance.get(),
                        cutoff_voltage_v: config.battery.cutoff_voltage.get(),
                        cutoff_soc: config.battery.cutoff_soc,
                        initial_soc: config.battery.initial_soc,
                    },
                    conductors: ConductorsV1 {
                        outbound: ConductorV1::from_config(
                            config.conductors[0],
                            config.initial_wire_temperatures[0],
                        ),
                        return_conductor: ConductorV1::from_config(
                            config.conductors[1],
                            config.initial_wire_temperatures[1],
                        ),
                    },
                    load_resistance_ohm: config.load_resistance.get(),
                    ambient_temperature_c: config.ambient_temperature.get(),
                    convection_coefficient_w_m2_k: config.convection_coefficient.get(),
                },
            },
        }
    }
}

impl ConductorV1 {
    fn from_config(wire: WireConfig, initial_temperature: Celsius) -> Self {
        Self {
            material_profile_id: wire.material.profile().stable_id.to_owned(),
            awg: wire.awg,
            length_m: wire.length.get(),
            initial_temperature_c: initial_temperature.get(),
        }
    }

    fn into_config(self) -> Result<(WireConfig, Celsius), ProjectError> {
        let material = material_from_profile_id(&self.material_profile_id)?;
        let length = Meters::new(self.length_m).map_err(ProjectError::InvalidQuantity)?;
        let initial_temperature =
            Celsius::new(self.initial_temperature_c).map_err(ProjectError::InvalidQuantity)?;
        Ok((
            WireConfig::from_awg(material, self.awg, length),
            initial_temperature,
        ))
    }
}

impl ModelV1 {
    fn into_config(self) -> Result<SimulationConfig, ProjectError> {
        let (outbound, outbound_initial_temperature) = self.conductors.outbound.into_config()?;
        let (return_conductor, return_initial_temperature) =
            self.conductors.return_conductor.into_config()?;
        Ok(SimulationConfig {
            battery: BatteryConfig {
                nominal_voltage: Volts::new(self.battery.nominal_voltage_v)
                    .map_err(ProjectError::InvalidQuantity)?,
                capacity: AmpHours::new(self.battery.capacity_ah)
                    .map_err(ProjectError::InvalidQuantity)?,
                internal_resistance: Ohms::new(self.battery.internal_resistance_ohm)
                    .map_err(ProjectError::InvalidQuantity)?,
                cutoff_voltage: Volts::new(self.battery.cutoff_voltage_v)
                    .map_err(ProjectError::InvalidQuantity)?,
                cutoff_soc: self.battery.cutoff_soc,
                initial_soc: self.battery.initial_soc,
            },
            conductors: [outbound, return_conductor],
            load_resistance: Ohms::new(self.load_resistance_ohm)
                .map_err(ProjectError::InvalidQuantity)?,
            ambient_temperature: Celsius::new(self.ambient_temperature_c)
                .map_err(ProjectError::InvalidQuantity)?,
            initial_wire_temperatures: [outbound_initial_temperature, return_initial_temperature],
            convection_coefficient: WattsPerSquareMeterKelvin::new(
                self.convection_coefficient_w_m2_k,
            )
            .map_err(ProjectError::InvalidQuantity)?,
        })
    }
}

fn material_from_profile_id(profile_id: &str) -> Result<Material, ProjectError> {
    match profile_id {
        id if id == Material::Copper.profile().stable_id => Ok(Material::Copper),
        id if id == Material::Aluminum.profile().stable_id => Ok(Material::Aluminum),
        other => Err(ProjectError::UnknownMaterialProfile(other.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use electrocad_simulation::demonstration_model;

    fn full_config() -> SimulationConfig {
        SimulationConfig {
            battery: BatteryConfig {
                nominal_voltage: Volts::new(51.2).unwrap(),
                capacity: AmpHours::new(31.75).unwrap(),
                internal_resistance: Ohms::new(0.071).unwrap(),
                cutoff_voltage: Volts::new(42.0).unwrap(),
                cutoff_soc: 0.12,
                initial_soc: 0.93,
            },
            conductors: [
                WireConfig::from_awg(Material::Copper, 10, Meters::new(3.25).unwrap()),
                WireConfig::from_awg(Material::Aluminum, 8, Meters::new(4.75).unwrap()),
            ],
            load_resistance: Ohms::new(17.5).unwrap(),
            ambient_temperature: Celsius::new(23.5).unwrap(),
            initial_wire_temperatures: [Celsius::new(28.25).unwrap(), Celsius::new(30.5).unwrap()],
            convection_coefficient: WattsPerSquareMeterKelvin::new(13.75).unwrap(),
        }
    }

    fn project() -> Project {
        Project::new("Validation fixture", full_config()).unwrap()
    }

    fn json_value() -> serde_json::Value {
        serde_json::from_str(&project().to_json_pretty().unwrap()).unwrap()
    }

    fn set(value: &mut serde_json::Value, path: &[&str], replacement: serde_json::Value) {
        let mut cursor = value;
        for key in &path[..path.len() - 1] {
            cursor = &mut cursor[*key];
        }
        cursor[path[path.len() - 1]] = replacement;
    }

    fn parse_modified(value: serde_json::Value) -> Result<Project, ProjectError> {
        Project::from_json(&serde_json::to_string(&value).unwrap())
    }

    #[test]
    fn round_trips_every_design_input_and_both_stable_material_profiles() {
        let original = Project::new("Validation fixture", full_config()).unwrap();
        let json = original.to_json_pretty().unwrap();
        let loaded = Project::from_json(&json).unwrap();

        assert_eq!(loaded.name(), original.name());
        assert_eq!(loaded.model().config(), original.model().config());
        assert_eq!(
            loaded.model().config().conductors[0].material,
            Material::Copper
        );
        assert_eq!(
            loaded.model().config().conductors[1].material,
            Material::Aluminum
        );
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            value["project"]["model"]["conductors"]["outbound"]["material_profile_id"],
            COPPER_IACS_PROFILE_ID
        );
        assert_eq!(
            value["project"]["model"]["conductors"]["return_conductor"]["material_profile_id"],
            ALUMINUM_1350_EC_H1X_PROFILE_ID
        );
    }

    #[test]
    fn serialization_is_deterministic_and_pretty() {
        let project = project();
        let first = project.to_json_pretty().unwrap();
        let second = project.to_json_pretty().unwrap();
        assert_eq!(first, second);
        assert!(first.contains("\n  \"format\": \"electrocad-project\""));
        assert!(!first.ends_with('\n'));
    }

    #[test]
    fn document_contains_design_inputs_but_no_runtime_state_or_history() {
        let value = json_value();
        fn check_keys(value: &serde_json::Value) {
            match value {
                serde_json::Value::Object(object) => {
                    for key in object.keys() {
                        assert!(!matches!(
                            key.as_str(),
                            "state"
                                | "simulation_state"
                                | "time"
                                | "energy"
                                | "history"
                                | "reports"
                                | "results"
                                | "checkpoint"
                                | "runtime"
                        ));
                    }
                    for child in object.values() {
                        check_keys(child);
                    }
                }
                serde_json::Value::Array(values) => {
                    for child in values {
                        check_keys(child);
                    }
                }
                _ => {}
            }
        }
        check_keys(&value);
        assert!(value["project"]["model"]["battery"]["initial_soc"].is_number());
        assert!(
            value["project"]["model"]["conductors"]["outbound"]["initial_temperature_c"]
                .is_number()
        );
    }

    #[test]
    fn rejects_malformed_json_non_object_and_wrong_format() {
        assert!(matches!(
            Project::from_json("{"),
            Err(ProjectError::Json(_))
        ));
        assert!(matches!(
            Project::from_json("[]"),
            Err(ProjectError::InvalidDocumentHeader)
        ));
        let mut value = json_value();
        value["format"] = "other-format".into();
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::WrongFormat)
        ));
    }

    #[test]
    fn rejects_missing_malformed_and_unknown_schema_versions() {
        let mut value = json_value();
        value.as_object_mut().unwrap().remove("schema_version");
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::InvalidSchemaVersion)
        ));

        let mut value = json_value();
        value["schema_version"] = "1".into();
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::InvalidSchemaVersion)
        ));

        let duplicated_header = project().to_json_pretty().unwrap().replacen(
            "\"schema_version\": 1,",
            "\"schema_version\": 2,\n  \"schema_version\": 1,",
            1,
        );
        assert!(matches!(
            Project::from_json(&duplicated_header),
            Err(ProjectError::Json(_))
        ));

        let duplicated_model_field = project().to_json_pretty().unwrap().replacen(
            "\"kind\": \"lumped_resistive_discharge\",",
            "\"kind\": \"unknown\",\n        \"kind\": \"lumped_resistive_discharge\",",
            1,
        );
        assert!(matches!(
            Project::from_json(&duplicated_model_field),
            Err(ProjectError::Json(_))
        ));

        for version in [0, 2, u64::MAX] {
            let mut value = json_value();
            value["schema_version"] = version.into();
            assert!(matches!(
                parse_modified(value),
                Err(ProjectError::UnsupportedSchemaVersion(found)) if found == version
            ));
        }
    }

    #[test]
    fn rejects_unknown_model_kind_revision_material_and_fields() {
        let mut value = json_value();
        value["project"]["model"]["kind"] = "spice".into();
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::UnsupportedModelKind(_))
        ));

        let mut value = json_value();
        value["project"]["model"]["revision"] = 2.into();
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::UnsupportedModelRevision(2))
        ));

        let mut value = json_value();
        value["project"]["model"]["conductors"]["outbound"]["material_profile_id"] =
            "future-copper".into();
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::UnknownMaterialProfile(_))
        ));

        let mut value = json_value();
        value["project"]["unexpected"] = true.into();
        assert!(matches!(parse_modified(value), Err(ProjectError::Json(_))));
    }

    #[test]
    fn rejects_non_finite_and_out_of_range_quantities() {
        let non_finite = r#"{"format":"electrocad-project","schema_version":1,"project":{"name":"bad","model":{"kind":"lumped_resistive_discharge","revision":1,"battery":{"nominal_voltage_v":1e999}}}}"#;
        assert!(matches!(
            Project::from_json(non_finite),
            Err(ProjectError::Json(_))
        ));

        let mut value = json_value();
        set(
            &mut value,
            &["project", "model", "load_resistance_ohm"],
            0.into(),
        );
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::InvalidModel(_))
        ));

        let mut value = json_value();
        set(
            &mut value,
            &["project", "model", "conductors", "outbound", "length_m"],
            (-1).into(),
        );
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::InvalidModel(_))
        ));

        let mut value = json_value();
        set(
            &mut value,
            &["project", "model", "conductors", "outbound", "awg"],
            41.into(),
        );
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::InvalidModel(_))
        ));
    }

    #[test]
    fn rejects_cross_field_and_material_range_constraints_via_model_constructor() {
        let mut value = json_value();
        set(
            &mut value,
            &["project", "model", "battery", "cutoff_voltage_v"],
            51.2.into(),
        );
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::InvalidModel(_))
        ));

        let mut value = json_value();
        set(
            &mut value,
            &["project", "model", "battery", "cutoff_soc"],
            0.95.into(),
        );
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::InvalidModel(_))
        ));

        let mut value = json_value();
        set(
            &mut value,
            &["project", "model", "ambient_temperature_c"],
            10.into(),
        );
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::InvalidModel(_))
        ));
    }

    #[test]
    fn rejects_blank_or_control_character_project_names() {
        assert!(matches!(
            Project::new("  ", full_config()),
            Err(ProjectError::InvalidProjectName)
        ));
        assert!(matches!(
            Project::new("name\nwith newline", full_config()),
            Err(ProjectError::InvalidProjectName)
        ));
    }

    #[test]
    fn demonstration_model_can_be_wrapped_without_mutating_its_inputs() {
        let model = demonstration_model().unwrap();
        let config = model.config().clone();
        let project = Project::new("Demo", config.clone()).unwrap();
        let loaded = Project::from_json(&project.to_json_pretty().unwrap()).unwrap();
        assert_eq!(loaded.model().config(), &config);
    }
}
