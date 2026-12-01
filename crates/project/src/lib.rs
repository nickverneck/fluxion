//! Versioned, headless project-file persistence for ElectroCAD's lumped
//! battery, two-conductor, and resistive-load design.
//!
//! The JSON DTO is deliberately separate from solver structs. It stores design
//! inputs only: no evolving state, history, reports, or cached results. Every
//! decoded configuration is passed through [`SimulationModel::new`] before a
//! [`Project`] is returned.

use std::fmt;

use electrocad_geometry::{GeometryError, Point3, Polyline3};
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
/// Latest supported serialized document schema version.
pub const SCHEMA_VERSION: u32 = 2;
/// Previous document schema retained for length-only projects.
pub const LEGACY_SCHEMA_VERSION: u32 = 1;
/// Physics-model identifier supported by this project schema.
pub const MODEL_KIND: &str = "lumped_resistive_discharge";
/// Physics assumption revision supported by this project schema.
pub const MODEL_REVISION: u32 = 1;

/// A project name and validated immutable design model.
#[derive(Clone, Debug)]
pub struct Project {
    name: String,
    model: SimulationModel,
    geometry: Option<ProjectGeometry>,
}

/// Physical routes for the fixed outbound and return conductor roles.
///
/// Each solver length is derived from its `Polyline3`. Coordinates and
/// measured lengths are SI meters.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectGeometry {
    outbound: Polyline3,
    return_conductor: Polyline3,
}

impl ProjectGeometry {
    pub fn new(outbound: Polyline3, return_conductor: Polyline3) -> Self {
        Self {
            outbound,
            return_conductor,
        }
    }

    pub fn outbound(&self) -> &Polyline3 {
        &self.outbound
    }

    pub fn return_conductor(&self) -> &Polyline3 {
        &self.return_conductor
    }
}

impl Project {
    /// Creates a project from design inputs, validating them with the headless
    /// simulation model before storing them.
    pub fn new(name: impl Into<String>, config: SimulationConfig) -> Result<Self, ProjectError> {
        let name = validate_name(name.into())?;
        let model = SimulationModel::new(config).map_err(ProjectError::InvalidModel)?;
        Ok(Self {
            name,
            model,
            geometry: None,
        })
    }

    /// Creates a project with physical routes. Both route lengths replace the
    /// input conductor lengths before solver validation.
    pub fn new_with_geometry(
        name: impl Into<String>,
        mut config: SimulationConfig,
        geometry: ProjectGeometry,
    ) -> Result<Self, ProjectError> {
        let name = validate_name(name.into())?;
        config.conductors[0].length = geometry.outbound().total_length();
        config.conductors[1].length = geometry.return_conductor().total_length();
        let model = SimulationModel::new(config).map_err(ProjectError::InvalidModel)?;
        Ok(Self {
            name,
            model,
            geometry: Some(geometry),
        })
    }

    /// Loads a strict supported project document and validates its design inputs.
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
        // Deserialize from the original text after dispatch so Serde rejects
        // duplicate as well as unknown field names. Building a DTO from Value
        // would silently retain only the last duplicate key.
        match schema_version {
            version if version == u64::from(LEGACY_SCHEMA_VERSION) => {
                let document: ProjectFileV1 =
                    serde_json::from_str(json).map_err(ProjectError::Json)?;
                validate_model_identity(
                    &document.project.model.kind,
                    document.project.model.revision,
                )?;
                let name = validate_name(document.project.name)?;
                let config = document.project.model.into_config()?;
                let model = SimulationModel::new(config).map_err(ProjectError::InvalidModel)?;
                Ok(Self {
                    name,
                    model,
                    geometry: None,
                })
            }
            version if version == u64::from(SCHEMA_VERSION) => {
                let document: ProjectFileV2 =
                    serde_json::from_str(json).map_err(ProjectError::Json)?;
                validate_model_identity(
                    &document.project.model.kind,
                    document.project.model.revision,
                )?;
                let name = validate_name(document.project.name)?;
                let (config, geometry) = document.project.model.into_parts()?;
                let geometry = ProjectGeometry::new(geometry.0, geometry.1);
                let model = SimulationModel::new(config).map_err(ProjectError::InvalidModel)?;
                Ok(Self {
                    name,
                    model,
                    geometry: Some(geometry),
                })
            }
            _ => Err(ProjectError::UnsupportedSchemaVersion(schema_version)),
        }
    }

    /// Encodes a geometry-free design as V1 JSON, or a routed design as V2.
    /// Both encodings are deterministic and pretty-printed.
    pub fn to_json_pretty(&self) -> Result<String, ProjectError> {
        match self.geometry.as_ref() {
            None => serde_json::to_string_pretty(&ProjectFileV1::from_project(self)),
            Some(geometry) => {
                serde_json::to_string_pretty(&ProjectFileV2::from_project(self, geometry))
            }
        }
        .map_err(ProjectError::Json)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn model(&self) -> &SimulationModel {
        &self.model
    }

    /// Physical routes, when this project carries schema V2 geometry.
    pub fn geometry(&self) -> Option<&ProjectGeometry> {
        self.geometry.as_ref()
    }

    /// Consumes the project while preserving its optional physical routes.
    pub fn into_parts(self) -> (String, SimulationModel, Option<ProjectGeometry>) {
        (self.name, self.model, self.geometry)
    }

    /// Consumes the project and returns its simulation model.
    ///
    /// This legacy convenience method discards optional physical geometry;
    /// callers that must preserve all project data should use [`Self::into_parts`].
    pub fn into_model(self) -> SimulationModel {
        self.model
    }
}

fn validate_model_identity(kind: &str, revision: u32) -> Result<(), ProjectError> {
    if kind != MODEL_KIND {
        return Err(ProjectError::UnsupportedModelKind(kind.to_owned()));
    }
    if revision != MODEL_REVISION {
        return Err(ProjectError::UnsupportedModelRevision(revision));
    }
    Ok(())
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
    InvalidGeometry(GeometryError),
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
            Self::InvalidGeometry(error) => write!(f, "invalid project geometry: {error}"),
            Self::InvalidModel(error) => write!(f, "invalid project model: {error}"),
        }
    }
}

impl std::error::Error for ProjectError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::InvalidQuantity(error) => Some(error),
            Self::InvalidGeometry(error) => Some(error),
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
struct ProjectFileV2 {
    format: String,
    schema_version: u32,
    project: ProjectBodyV2,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectBodyV2 {
    name: String,
    model: ModelV2,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelV2 {
    kind: String,
    revision: u32,
    battery: BatteryV1,
    conductors: ConductorsV2,
    load_resistance_ohm: f64,
    ambient_temperature_c: f64,
    convection_coefficient_w_m2_k: f64,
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

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConductorsV2 {
    outbound: ConductorV2,
    return_conductor: ConductorV2,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConductorV2 {
    material_profile_id: String,
    awg: u8,
    route: RouteV2,
    initial_temperature_c: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RouteV2 {
    points: Vec<PointV2>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PointV2 {
    x_m: f64,
    y_m: f64,
    z_m: f64,
}

impl ProjectFileV1 {
    fn from_project(project: &Project) -> Self {
        let config = project.model.config();
        Self {
            format: PROJECT_FORMAT.to_owned(),
            schema_version: LEGACY_SCHEMA_VERSION,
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

impl ProjectFileV2 {
    fn from_project(project: &Project, geometry: &ProjectGeometry) -> Self {
        let config = project.model.config();
        Self {
            format: PROJECT_FORMAT.to_owned(),
            schema_version: SCHEMA_VERSION,
            project: ProjectBodyV2 {
                name: project.name.clone(),
                model: ModelV2 {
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
                    conductors: ConductorsV2 {
                        outbound: ConductorV2::from_config(
                            config.conductors[0],
                            config.initial_wire_temperatures[0],
                            geometry.outbound(),
                        ),
                        return_conductor: ConductorV2::from_config(
                            config.conductors[1],
                            config.initial_wire_temperatures[1],
                            geometry.return_conductor(),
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

impl ConductorV2 {
    fn from_config(wire: WireConfig, initial_temperature: Celsius, route: &Polyline3) -> Self {
        Self {
            material_profile_id: wire.material.profile().stable_id.to_owned(),
            awg: wire.awg,
            route: RouteV2::from_polyline(route),
            initial_temperature_c: initial_temperature.get(),
        }
    }

    fn into_config(self) -> Result<(WireConfig, Celsius, Polyline3), ProjectError> {
        let material = material_from_profile_id(&self.material_profile_id)?;
        let initial_temperature =
            Celsius::new(self.initial_temperature_c).map_err(ProjectError::InvalidQuantity)?;
        let route = self.route.into_polyline()?;
        let length = route.total_length();
        Ok((
            WireConfig::from_awg(material, self.awg, length),
            initial_temperature,
            route,
        ))
    }
}

impl RouteV2 {
    fn from_polyline(polyline: &Polyline3) -> Self {
        Self {
            points: polyline
                .points()
                .iter()
                .map(|point| PointV2 {
                    x_m: point.x().get(),
                    y_m: point.y().get(),
                    z_m: point.z().get(),
                })
                .collect(),
        }
    }

    fn into_polyline(self) -> Result<Polyline3, ProjectError> {
        let points = self
            .points
            .into_iter()
            .map(|point| {
                Point3::from_meters(point.x_m, point.y_m, point.z_m)
                    .map_err(ProjectError::InvalidGeometry)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Polyline3::new(points).map_err(ProjectError::InvalidGeometry)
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

impl ModelV2 {
    fn into_parts(self) -> Result<(SimulationConfig, (Polyline3, Polyline3)), ProjectError> {
        let (outbound, outbound_initial_temperature, outbound_route) =
            self.conductors.outbound.into_config()?;
        let (return_conductor, return_initial_temperature, return_route) =
            self.conductors.return_conductor.into_config()?;
        let config = SimulationConfig {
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
        };
        Ok((config, (outbound_route, return_route)))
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

    fn point(x: f64, y: f64, z: f64) -> Point3 {
        Point3::from_meters(x, y, z).unwrap()
    }

    fn physical_geometry() -> ProjectGeometry {
        ProjectGeometry::new(
            Polyline3::new(vec![point(0.0, 0.0, 0.0), point(3.0, 4.0, 12.0)]).unwrap(),
            Polyline3::new(vec![point(0.0, 0.0, 0.0), point(3.0, 4.0, 0.0)]).unwrap(),
        )
    }

    fn routed_project() -> Project {
        Project::new_with_geometry("Validation fixture", full_config(), physical_geometry())
            .unwrap()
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
        assert!(loaded.geometry().is_none());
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
        assert_eq!(value["schema_version"], LEGACY_SCHEMA_VERSION);
    }

    #[test]
    fn serialization_is_deterministic_and_pretty() {
        let project = project();
        let first = project.to_json_pretty().unwrap();
        let second = project.to_json_pretty().unwrap();
        assert_eq!(first, second);
        assert!(first.contains("\n  \"format\": \"electrocad-project\""));
        assert!(!first.ends_with('\n'));
        assert!(first.contains("\"schema_version\": 1"));
    }

    #[test]
    fn routed_v2_is_deterministic_and_round_trips_geometry_and_derived_lengths() {
        let original = routed_project();
        let first = original.to_json_pretty().unwrap();
        let second = original.to_json_pretty().unwrap();
        assert_eq!(first, second);
        assert!(first.contains("\"schema_version\": 2"));

        let loaded = Project::from_json(&first).unwrap();
        assert_eq!(loaded.name(), original.name());
        assert_eq!(loaded.geometry(), original.geometry());
        assert_eq!(loaded.model().config(), original.model().config());
        // The outbound route is the 3-4-12 m segment (13 m); return is a
        // 3-4-0 m segment (5 m). Input config lengths 3.25/4.75 m are replaced.
        assert_eq!(loaded.model().config().conductors[0].length.get(), 13.0);
        assert_eq!(loaded.model().config().conductors[1].length.get(), 5.0);
    }

    #[test]
    fn v2_routed_conductors_have_no_duplicate_scalar_length() {
        let value: serde_json::Value =
            serde_json::from_str(&routed_project().to_json_pretty().unwrap()).unwrap();
        for role in ["outbound", "return_conductor"] {
            let conductor = &value["project"]["model"]["conductors"][role];
            assert!(conductor.get("route").is_some());
            assert!(conductor.get("length_m").is_none());
        }
        assert_eq!(
            value["project"]["model"]["conductors"]["outbound"]["route"]["points"][1]["z_m"],
            12.0
        );
    }

    #[test]
    fn geometry_constructor_always_derives_both_solver_lengths_from_routes() {
        let project =
            Project::new_with_geometry("Geometry wins", full_config(), physical_geometry())
                .unwrap();
        assert_eq!(project.model().config().conductors[0].length.get(), 13.0);
        assert_eq!(project.model().config().conductors[1].length.get(), 5.0);

        let (name, model, geometry) = project.into_parts();
        assert_eq!(name, "Geometry wins");
        assert_eq!(geometry, Some(physical_geometry()));
        assert_eq!(model.config().conductors[0].length.get(), 13.0);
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

        for version in [0, 3, u64::MAX] {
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
    fn rejects_malformed_v2_routes_and_duplicate_route_lengths() {
        for malformed_points in [
            serde_json::json!([]),
            serde_json::json!([{ "x_m": 0.0, "y_m": 0.0, "z_m": 0.0 }]),
            serde_json::json!([
                { "x_m": 0.0, "y_m": 0.0, "z_m": 0.0 },
                { "x_m": 0.0, "y_m": 0.0, "z_m": 0.0 }
            ]),
            serde_json::json!([
                { "x_m": 0.0, "y_m": 0.0, "z_m": 0.0 },
                { "x_m": 1.0e308, "y_m": 0.0, "z_m": 0.0 },
                { "x_m": -1.0e308, "y_m": 0.0, "z_m": 0.0 }
            ]),
            serde_json::json!([
                { "x_m": 0.0, "y_m": 0.0, "z_m": 0.0 },
                { "x_m": 8.0e307, "y_m": 0.0, "z_m": 0.0 },
                { "x_m": -8.0e307, "y_m": 0.0, "z_m": 0.0 }
            ]),
        ] {
            let mut value: serde_json::Value =
                serde_json::from_str(&routed_project().to_json_pretty().unwrap()).unwrap();
            set(
                &mut value,
                &[
                    "project",
                    "model",
                    "conductors",
                    "outbound",
                    "route",
                    "points",
                ],
                malformed_points,
            );
            assert!(matches!(
                parse_modified(value),
                Err(ProjectError::InvalidGeometry(_))
            ));
        }

        let mut value: serde_json::Value =
            serde_json::from_str(&routed_project().to_json_pretty().unwrap()).unwrap();
        set(
            &mut value,
            &["project", "model", "conductors", "outbound", "length_m"],
            13.into(),
        );
        assert!(matches!(parse_modified(value), Err(ProjectError::Json(_))));
    }

    #[test]
    fn rejects_v2_unknown_fields_and_unsupported_versions() {
        let mut value: serde_json::Value =
            serde_json::from_str(&routed_project().to_json_pretty().unwrap()).unwrap();
        value["project"]["model"]["conductors"]["outbound"]["length_m"] = 13.into();
        assert!(matches!(parse_modified(value), Err(ProjectError::Json(_))));

        let mut value: serde_json::Value =
            serde_json::from_str(&routed_project().to_json_pretty().unwrap()).unwrap();
        value["project"]["unexpected"] = true.into();
        assert!(matches!(parse_modified(value), Err(ProjectError::Json(_))));

        let mut value: serde_json::Value =
            serde_json::from_str(&routed_project().to_json_pretty().unwrap()).unwrap();
        value["schema_version"] = 3.into();
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::UnsupportedSchemaVersion(3))
        ));

        let mut value: serde_json::Value =
            serde_json::from_str(&routed_project().to_json_pretty().unwrap()).unwrap();
        set(
            &mut value,
            &["project", "model", "load_resistance_ohm"],
            0.into(),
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
