//! Versioned, headless project-file persistence for ElectroCAD's lumped
//! battery, two-conductor, and resistive-load design.
//!
//! The JSON DTO is deliberately separate from solver structs. It stores design
//! inputs only: no evolving state, history, reports, or cached results. Every
//! decoded configuration is passed through [`SimulationModel::new`] before a
//! [`Project`] is returned.

use std::{collections::HashSet, fmt};

use electrocad_geometry::{GeometryError, Point3, Polyline3};
use electrocad_simulation::{
    BatteryConfig, BatteryPolarizationConfig, Material, SimError, SimulationConfig,
    SimulationModel, WireConfig,
};
pub use electrocad_simulation::{ALUMINUM_1350_EC_H1X_PROFILE_ID, COPPER_IACS_PROFILE_ID};
use electrocad_units::{
    AmpHours, Celsius, Farads, Meters, Ohms, QuantityError, Volts, WattsPerSquareMeterKelvin,
};
use serde::{Deserialize, Serialize};

/// Top-level discriminator for ElectroCAD project files.
pub const PROJECT_FORMAT: &str = "electrocad-project";
/// Latest supported serialized document schema version.
pub const SCHEMA_VERSION: u32 = 7;
/// Flat OCV with an optional polarization branch.
pub const POLARIZATION_SCHEMA_VERSION: u32 = 6;
/// Previous document schema retained for length-only projects.
pub const LEGACY_SCHEMA_VERSION: u32 = 1;
/// Previous routed document schema.
pub const ROUTED_SCHEMA_VERSION: u32 = 2;
/// Previous project schema with persistent component instance IDs.
pub const COMPONENT_IDS_SCHEMA_VERSION: u32 = 3;
/// Previous project schema with symbolic route-to-terminal attachments.
pub const ROUTE_ATTACHMENTS_SCHEMA_VERSION: u32 = 4;
/// Previous project schema with explicit terminal locations.
pub const TERMINAL_LOCATIONS_SCHEMA_VERSION: u32 = 5;
/// Physics-model identifier supported by this project schema.
pub const MODEL_KIND: &str = "lumped_resistive_discharge";
/// Physics assumption revision supported by this project schema.
pub const MODEL_REVISION: u32 = 3;
const POLARIZATION_MODEL_REVISION: u32 = 2;
const LEGACY_MODEL_REVISION: u32 = 1;

/// A project name and validated immutable design model.
#[derive(Clone, Debug)]
pub struct Project {
    name: String,
    model: SimulationModel,
    geometry: Option<ProjectGeometry>,
    component_ids: ProjectComponentIds,
    route_attachments: Vec<RouteAttachment>,
    terminal_locations: Vec<TerminalLocation>,
}

/// One end of a saved conductor route.
///
/// This identifies the first or last stored route vertex only. It does not
/// establish a conventional-current direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RouteEndpoint {
    #[serde(rename = "start")]
    Start,
    #[serde(rename = "end")]
    End,
}

/// Stable terminal names for the current fixed battery/load roles.
///
/// These are symbolic ports without spatial poses or contact geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ComponentTerminalId {
    #[serde(rename = "battery_positive")]
    BatteryPositive,
    #[serde(rename = "battery_negative")]
    BatteryNegative,
    #[serde(rename = "load_a")]
    LoadA,
    #[serde(rename = "load_b")]
    LoadB,
}

/// Explicit reference to one named terminal on a project component instance.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerminalRef {
    component_id: ComponentInstanceId,
    terminal_id: ComponentTerminalId,
}

impl TerminalRef {
    pub fn new(component_id: ComponentInstanceId, terminal_id: ComponentTerminalId) -> Self {
        Self {
            component_id,
            terminal_id,
        }
    }

    pub fn component_id(&self) -> &ComponentInstanceId {
        &self.component_id
    }

    pub fn terminal_id(&self) -> ComponentTerminalId {
        self.terminal_id
    }
}

/// Explicit world-space location for one named battery or load terminal.
///
/// The point is expressed in project-global SI meters. It is an authored
/// anchor only; it has no terminal surface, orientation, size, or contact
/// semantics and does not affect the lumped simulation model.
#[derive(Clone, Debug, PartialEq)]
pub struct TerminalLocation {
    terminal: TerminalRef,
    position: Point3,
}

impl TerminalLocation {
    pub fn new(terminal: TerminalRef, position: Point3) -> Self {
        Self { terminal, position }
    }

    pub fn terminal(&self) -> &TerminalRef {
        &self.terminal
    }

    pub fn position(&self) -> Point3 {
        self.position
    }
}

/// Explicit symbolic relation between a saved route endpoint and a component
/// terminal. This does not imply geometric contact or current direction.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteAttachment {
    conductor_id: ComponentInstanceId,
    endpoint: RouteEndpoint,
    terminal: TerminalRef,
}

/// Result of measuring the Euclidean point separation between one saved route
/// endpoint and its explicitly attached terminal's saved anchor point.
///
/// A measured value describes two points only. It does not validate contact,
/// electrical connectivity, current direction, or terminal surfaces; zero
/// separation does not imply physical contact.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RouteEndpointSeparation {
    Measured(Meters),
    Unavailable(RouteEndpointSeparationUnavailable),
}

/// Why a saved route endpoint has no representable point-separation value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteEndpointSeparationUnavailable {
    RouteUnavailable,
    AttachmentUnavailable,
    TerminalAnchorUnavailable,
    DistanceUnrepresentable,
}

/// Measures the point separation from a saved route endpoint to the anchor
/// point of its explicit symbolic terminal attachment.
///
/// This reads only saved project geometry, attachments, and terminal
/// locations. It never infers missing associations or anchors. The result is
/// a point-to-point distance, not a contact, connectivity, current-direction,
/// or terminal-surface check; zero separation does not imply physical contact.
/// Inputs must come from one validated project state.
pub fn measure_route_endpoint_terminal_separation(
    geometry: Option<&ProjectGeometry>,
    component_ids: &ProjectComponentIds,
    route_attachments: &[RouteAttachment],
    terminal_locations: &[TerminalLocation],
    conductor_id: &ComponentInstanceId,
    endpoint: RouteEndpoint,
) -> RouteEndpointSeparation {
    let Some(geometry) = geometry else {
        return RouteEndpointSeparation::Unavailable(
            RouteEndpointSeparationUnavailable::RouteUnavailable,
        );
    };
    let route = if conductor_id == component_ids.outbound_conductor() {
        geometry.outbound()
    } else if conductor_id == component_ids.return_conductor() {
        geometry.return_conductor()
    } else {
        return RouteEndpointSeparation::Unavailable(
            RouteEndpointSeparationUnavailable::RouteUnavailable,
        );
    };
    let Some(attachment) = route_attachments.iter().find(|attachment| {
        attachment.conductor_id() == conductor_id && attachment.endpoint() == endpoint
    }) else {
        return RouteEndpointSeparation::Unavailable(
            RouteEndpointSeparationUnavailable::AttachmentUnavailable,
        );
    };
    let Some(location) = terminal_locations
        .iter()
        .find(|location| location.terminal() == attachment.terminal())
    else {
        return RouteEndpointSeparation::Unavailable(
            RouteEndpointSeparationUnavailable::TerminalAnchorUnavailable,
        );
    };
    let route_point = match endpoint {
        RouteEndpoint::Start => route.points().first(),
        RouteEndpoint::End => route.points().last(),
    }
    .expect("validated project polylines contain at least two points");
    match route_point.distance_to(location.position()) {
        Ok(distance) => RouteEndpointSeparation::Measured(distance),
        Err(_) => RouteEndpointSeparation::Unavailable(
            RouteEndpointSeparationUnavailable::DistanceUnrepresentable,
        ),
    }
}

impl RouteAttachment {
    pub fn new(
        conductor_id: ComponentInstanceId,
        endpoint: RouteEndpoint,
        terminal: TerminalRef,
    ) -> Self {
        Self {
            conductor_id,
            endpoint,
            terminal,
        }
    }

    pub fn conductor_id(&self) -> &ComponentInstanceId {
        &self.conductor_id
    }

    pub fn endpoint(&self) -> RouteEndpoint {
        self.endpoint
    }

    pub fn terminal(&self) -> &TerminalRef {
        &self.terminal
    }
}

/// Opaque, project-local identity for one physical component instance.
///
/// IDs are case-sensitive ASCII tokens (up to 128 bytes) and must be unique
/// within the containing project. They are persisted independently of role
/// names and storage order so later project formats can add or duplicate
/// instances without treating a vector index as identity.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ComponentInstanceId(String);

impl ComponentInstanceId {
    pub fn new(value: impl Into<String>) -> Result<Self, ComponentInstanceIdError> {
        let value = value.into();
        if value.is_empty() {
            return Err(ComponentInstanceIdError::Empty);
        }
        if value.len() > 128 {
            return Err(ComponentInstanceIdError::TooLong);
        }
        if !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte))
        {
            return Err(ComponentInstanceIdError::InvalidCharacter);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ComponentInstanceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for ComponentInstanceId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ComponentInstanceId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::new(value).map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComponentInstanceIdError {
    Empty,
    TooLong,
    InvalidCharacter,
}

impl fmt::Display for ComponentInstanceIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("component instance ID must not be empty"),
            Self::TooLong => f.write_str("component instance ID must be at most 128 bytes"),
            Self::InvalidCharacter => f.write_str(
                "component instance ID must contain only ASCII letters, digits, - _ . :",
            ),
        }
    }
}

impl std::error::Error for ComponentInstanceIdError {}

/// Stable IDs for the four named instances in the current fixed discharge
/// model. These fields are role-based; conductor array positions are not IDs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectComponentIds {
    battery: ComponentInstanceId,
    outbound_conductor: ComponentInstanceId,
    return_conductor: ComponentInstanceId,
    resistive_load: ComponentInstanceId,
}

impl ProjectComponentIds {
    pub fn new(
        battery: ComponentInstanceId,
        outbound_conductor: ComponentInstanceId,
        return_conductor: ComponentInstanceId,
        resistive_load: ComponentInstanceId,
    ) -> Result<Self, ProjectError> {
        let ids = [
            &battery,
            &outbound_conductor,
            &return_conductor,
            &resistive_load,
        ];
        for (index, id) in ids.iter().enumerate() {
            if ids[..index].contains(id) {
                return Err(ProjectError::DuplicateComponentInstanceId(
                    id.as_str().to_owned(),
                ));
            }
        }
        Ok(Self {
            battery,
            outbound_conductor,
            return_conductor,
            resistive_load,
        })
    }

    /// Deterministic IDs used when creating a new fixed-model project or
    /// migrating a V1/V2 named-role project. They are unique within a project.
    pub fn fixed_model_defaults() -> Self {
        Self::new(
            ComponentInstanceId::new("electrocad:fixed:battery:v1").unwrap(),
            ComponentInstanceId::new("electrocad:fixed:outbound-conductor:v1").unwrap(),
            ComponentInstanceId::new("electrocad:fixed:return-conductor:v1").unwrap(),
            ComponentInstanceId::new("electrocad:fixed:resistive-load:v1").unwrap(),
        )
        .expect("built-in component IDs are distinct")
    }

    pub fn battery(&self) -> &ComponentInstanceId {
        &self.battery
    }

    pub fn outbound_conductor(&self) -> &ComponentInstanceId {
        &self.outbound_conductor
    }

    pub fn return_conductor(&self) -> &ComponentInstanceId {
        &self.return_conductor
    }

    pub fn resistive_load(&self) -> &ComponentInstanceId {
        &self.resistive_load
    }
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
            component_ids: ProjectComponentIds::fixed_model_defaults(),
            route_attachments: Vec::new(),
            terminal_locations: Vec::new(),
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
            component_ids: ProjectComponentIds::fixed_model_defaults(),
            route_attachments: Vec::new(),
            terminal_locations: Vec::new(),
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
                    LEGACY_MODEL_REVISION,
                )?;
                let name = validate_name(document.project.name)?;
                let config = document.project.model.into_config()?;
                let model = SimulationModel::new(config).map_err(ProjectError::InvalidModel)?;
                Ok(Self {
                    name,
                    model,
                    geometry: None,
                    component_ids: ProjectComponentIds::fixed_model_defaults(),
                    route_attachments: Vec::new(),
                    terminal_locations: Vec::new(),
                })
            }
            version if version == u64::from(ROUTED_SCHEMA_VERSION) => {
                let document: ProjectFileV2 =
                    serde_json::from_str(json).map_err(ProjectError::Json)?;
                validate_model_identity(
                    &document.project.model.kind,
                    document.project.model.revision,
                    LEGACY_MODEL_REVISION,
                )?;
                let name = validate_name(document.project.name)?;
                let (config, geometry) = document.project.model.into_parts()?;
                let geometry = ProjectGeometry::new(geometry.0, geometry.1);
                let model = SimulationModel::new(config).map_err(ProjectError::InvalidModel)?;
                Ok(Self {
                    name,
                    model,
                    geometry: Some(geometry),
                    component_ids: ProjectComponentIds::fixed_model_defaults(),
                    route_attachments: Vec::new(),
                    terminal_locations: Vec::new(),
                })
            }
            version if version == u64::from(COMPONENT_IDS_SCHEMA_VERSION) => {
                let document: ProjectFileV3 =
                    serde_json::from_str(json).map_err(ProjectError::Json)?;
                validate_model_identity(
                    &document.project.model.kind,
                    document.project.model.revision,
                    LEGACY_MODEL_REVISION,
                )?;
                let name = validate_name(document.project.name)?;
                let (config, geometry, component_ids) = document.project.model.into_parts()?;
                let model = SimulationModel::new(config).map_err(ProjectError::InvalidModel)?;
                Ok(Self {
                    name,
                    model,
                    geometry,
                    component_ids,
                    route_attachments: Vec::new(),
                    terminal_locations: Vec::new(),
                })
            }
            version if version == u64::from(ROUTE_ATTACHMENTS_SCHEMA_VERSION) => {
                let document: ProjectFileV4 =
                    serde_json::from_str(json).map_err(ProjectError::Json)?;
                validate_model_identity(
                    &document.project.model.kind,
                    document.project.model.revision,
                    LEGACY_MODEL_REVISION,
                )?;
                let name = validate_name(document.project.name)?;
                let (config, geometry, component_ids) = document.project.model.into_parts()?;
                let model = SimulationModel::new(config).map_err(ProjectError::InvalidModel)?;
                let project = Self {
                    name,
                    model,
                    geometry,
                    component_ids,
                    route_attachments: document.project.route_attachments,
                    terminal_locations: Vec::new(),
                };
                validate_route_attachments(
                    &project.route_attachments,
                    project.geometry.as_ref(),
                    &project.component_ids,
                )?;
                Ok(project)
            }
            version if version == u64::from(TERMINAL_LOCATIONS_SCHEMA_VERSION) => {
                let document: ProjectFileV5 =
                    serde_json::from_str(json).map_err(ProjectError::Json)?;
                validate_model_identity(
                    &document.project.model.kind,
                    document.project.model.revision,
                    LEGACY_MODEL_REVISION,
                )?;
                let name = validate_name(document.project.name)?;
                let (config, geometry, component_ids) = document.project.model.into_parts()?;
                let model = SimulationModel::new(config).map_err(ProjectError::InvalidModel)?;
                let project = Self {
                    name,
                    model,
                    geometry,
                    component_ids,
                    route_attachments: document.project.route_attachments,
                    terminal_locations: document
                        .project
                        .terminal_locations
                        .into_iter()
                        .map(TerminalLocationFileV5::into_terminal_location)
                        .collect::<Result<_, _>>()?,
                };
                validate_route_attachments(
                    &project.route_attachments,
                    project.geometry.as_ref(),
                    &project.component_ids,
                )?;
                validate_terminal_locations(&project.terminal_locations, &project.component_ids)?;
                Ok(project)
            }
            version
                if version == u64::from(POLARIZATION_SCHEMA_VERSION)
                    || version == u64::from(SCHEMA_VERSION) =>
            {
                let document: ProjectFileV6OrV7 =
                    serde_json::from_str(json).map_err(ProjectError::Json)?;
                validate_model_identity(
                    &document.project.model.kind,
                    document.project.model.revision,
                    if version == u64::from(SCHEMA_VERSION) {
                        MODEL_REVISION
                    } else {
                        POLARIZATION_MODEL_REVISION
                    },
                )?;
                if document.project.model.battery.empty_voltage_v.is_some()
                    != (version == u64::from(SCHEMA_VERSION))
                {
                    return Err(ProjectError::InvalidModel(SimError::InvalidConfiguration(
                        "empty_voltage_v is required in V7 and unsupported in V6",
                    )));
                }
                let name = validate_name(document.project.name)?;
                let (config, geometry, component_ids) = document.project.model.into_parts()?;
                let model = SimulationModel::new(config).map_err(ProjectError::InvalidModel)?;
                let project = Self {
                    name,
                    model,
                    geometry,
                    component_ids,
                    route_attachments: document.project.route_attachments,
                    terminal_locations: document
                        .project
                        .terminal_locations
                        .into_iter()
                        .map(TerminalLocationFileV5::into_terminal_location)
                        .collect::<Result<_, _>>()?,
                };
                validate_route_attachments(
                    &project.route_attachments,
                    project.geometry.as_ref(),
                    &project.component_ids,
                )?;
                validate_terminal_locations(&project.terminal_locations, &project.component_ids)?;
                Ok(project)
            }
            _ => Err(ProjectError::UnsupportedSchemaVersion(schema_version)),
        }
    }

    /// Encodes the current design, route attachments, and terminal locations
    /// as V7 for SOC-dependent OCV, preserving V6 for flat OCV.
    /// Both geometry-free and routed designs use the same deterministic DTO.
    pub fn to_json_pretty(&self) -> Result<String, ProjectError> {
        serde_json::to_string_pretty(&ProjectFileV6OrV7::from_project(self))
            .map_err(ProjectError::Json)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn model(&self) -> &SimulationModel {
        &self.model
    }

    /// Physical routes, when this project carries routed conductor geometry.
    pub fn geometry(&self) -> Option<&ProjectGeometry> {
        self.geometry.as_ref()
    }

    /// Persistent, project-local IDs for the current four named component
    /// instances.
    pub fn component_ids(&self) -> &ProjectComponentIds {
        &self.component_ids
    }

    /// Explicit symbolic endpoint-to-terminal attachments, in authored list
    /// order. Empty and partial lists are valid, including for routed designs.
    pub fn route_attachments(&self) -> &[RouteAttachment] {
        &self.route_attachments
    }

    /// Explicit project-space SI anchor points for named battery/load
    /// terminals, in authored order. These do not imply contact or change
    /// simulation behavior.
    pub fn terminal_locations(&self) -> &[TerminalLocation] {
        &self.terminal_locations
    }

    /// Returns a project with an explicit list of route attachments after
    /// validating all references atomically. No connection is inferred from
    /// route order or coincident coordinates.
    pub fn with_route_attachments(
        mut self,
        route_attachments: Vec<RouteAttachment>,
    ) -> Result<Self, ProjectError> {
        validate_route_attachments(
            &route_attachments,
            self.geometry.as_ref(),
            &self.component_ids,
        )?;
        self.route_attachments = route_attachments;
        Ok(self)
    }

    /// Replaces the explicit terminal-location list after validating terminal
    /// references atomically. Locations are allowed without saved routes.
    pub fn with_terminal_locations(
        mut self,
        terminal_locations: Vec<TerminalLocation>,
    ) -> Result<Self, ProjectError> {
        validate_terminal_locations(&terminal_locations, &self.component_ids)?;
        self.terminal_locations = terminal_locations;
        Ok(self)
    }

    /// Replaces the fixed-model instance IDs. IDs must already be valid and
    /// unique; [`ProjectComponentIds::new`] enforces that invariant. Existing
    /// route and terminal references are remapped by their fixed semantic role
    /// so this builder cannot leave stale references.
    pub fn with_component_ids(mut self, component_ids: ProjectComponentIds) -> Self {
        let previous = &self.component_ids;
        for attachment in &mut self.route_attachments {
            if attachment.conductor_id == previous.outbound_conductor {
                attachment.conductor_id = component_ids.outbound_conductor.clone();
            } else if attachment.conductor_id == previous.return_conductor {
                attachment.conductor_id = component_ids.return_conductor.clone();
            }

            if attachment.terminal.component_id == previous.battery {
                attachment.terminal.component_id = component_ids.battery.clone();
            } else if attachment.terminal.component_id == previous.resistive_load {
                attachment.terminal.component_id = component_ids.resistive_load.clone();
            }
        }
        for location in &mut self.terminal_locations {
            if location.terminal.component_id == previous.battery {
                location.terminal.component_id = component_ids.battery.clone();
            } else if location.terminal.component_id == previous.resistive_load {
                location.terminal.component_id = component_ids.resistive_load.clone();
            }
        }
        self.component_ids = component_ids;
        self
    }

    /// Consumes the project while preserving its optional physical routes.
    /// Component IDs, route attachments, and terminal locations are discarded
    /// for compatibility; callers preserving a complete V6 design should use
    /// [`Self::into_all_parts`].
    pub fn into_parts(self) -> (String, SimulationModel, Option<ProjectGeometry>) {
        (self.name, self.model, self.geometry)
    }

    /// Consumes the project and returns all design data, including persistent
    /// IDs, physical routes, route attachments, and terminal locations.
    pub fn into_all_parts(
        self,
    ) -> (
        String,
        SimulationModel,
        Option<ProjectGeometry>,
        ProjectComponentIds,
        Vec<RouteAttachment>,
        Vec<TerminalLocation>,
    ) {
        (
            self.name,
            self.model,
            self.geometry,
            self.component_ids,
            self.route_attachments,
            self.terminal_locations,
        )
    }

    /// Consumes the project and returns its simulation model.
    ///
    /// This legacy convenience method discards optional physical geometry,
    /// component IDs, route attachments, and terminal locations; callers
    /// preserving all project data should use [`Self::into_all_parts`].
    pub fn into_model(self) -> SimulationModel {
        self.model
    }
}

fn validate_model_identity(
    kind: &str,
    revision: u32,
    expected_revision: u32,
) -> Result<(), ProjectError> {
    if kind != MODEL_KIND {
        return Err(ProjectError::UnsupportedModelKind(kind.to_owned()));
    }
    if revision != expected_revision {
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

fn validate_route_attachments(
    attachments: &[RouteAttachment],
    geometry: Option<&ProjectGeometry>,
    component_ids: &ProjectComponentIds,
) -> Result<(), ProjectError> {
    let mut endpoints = HashSet::with_capacity(attachments.len());
    let mut terminals = HashSet::with_capacity(attachments.len());

    for attachment in attachments {
        let conductor_is_routed = attachment.conductor_id == component_ids.outbound_conductor
            || attachment.conductor_id == component_ids.return_conductor;
        if !conductor_is_routed {
            return Err(ProjectError::UnknownAttachmentConductor(
                attachment.conductor_id.as_str().to_owned(),
            ));
        }
        if geometry.is_none() {
            return Err(ProjectError::AttachmentRequiresSavedRoute(
                attachment.conductor_id.as_str().to_owned(),
            ));
        }

        let terminal = &attachment.terminal;
        let terminal_role_is_valid = if terminal.component_id == component_ids.battery {
            matches!(
                terminal.terminal_id,
                ComponentTerminalId::BatteryPositive | ComponentTerminalId::BatteryNegative
            )
        } else if terminal.component_id == component_ids.resistive_load {
            matches!(
                terminal.terminal_id,
                ComponentTerminalId::LoadA | ComponentTerminalId::LoadB
            )
        } else {
            return Err(ProjectError::UnknownAttachmentComponent(
                terminal.component_id.as_str().to_owned(),
            ));
        };
        if !terminal_role_is_valid {
            return Err(ProjectError::InvalidAttachmentTerminal {
                component_id: terminal.component_id.as_str().to_owned(),
                terminal_id: terminal.terminal_id,
            });
        }

        if !endpoints.insert((attachment.conductor_id.clone(), attachment.endpoint)) {
            return Err(ProjectError::DuplicateAttachmentEndpoint {
                conductor_id: attachment.conductor_id.as_str().to_owned(),
                endpoint: attachment.endpoint,
            });
        }
        if !terminals.insert((terminal.component_id.clone(), terminal.terminal_id)) {
            return Err(ProjectError::DuplicateAttachmentTerminal {
                component_id: terminal.component_id.as_str().to_owned(),
                terminal_id: terminal.terminal_id,
            });
        }
    }

    Ok(())
}

fn validate_terminal_locations(
    locations: &[TerminalLocation],
    component_ids: &ProjectComponentIds,
) -> Result<(), ProjectError> {
    let mut terminals = HashSet::with_capacity(locations.len());

    for location in locations {
        let terminal = &location.terminal;
        let terminal_role_is_valid = if terminal.component_id == component_ids.battery {
            matches!(
                terminal.terminal_id,
                ComponentTerminalId::BatteryPositive | ComponentTerminalId::BatteryNegative
            )
        } else if terminal.component_id == component_ids.resistive_load {
            matches!(
                terminal.terminal_id,
                ComponentTerminalId::LoadA | ComponentTerminalId::LoadB
            )
        } else {
            return Err(ProjectError::UnknownTerminalLocationComponent(
                terminal.component_id.as_str().to_owned(),
            ));
        };
        if !terminal_role_is_valid {
            return Err(ProjectError::InvalidTerminalLocationTerminal {
                component_id: terminal.component_id.as_str().to_owned(),
                terminal_id: terminal.terminal_id,
            });
        }

        if !terminals.insert((terminal.component_id.clone(), terminal.terminal_id)) {
            return Err(ProjectError::DuplicateTerminalLocation {
                component_id: terminal.component_id.as_str().to_owned(),
                terminal_id: terminal.terminal_id,
            });
        }
    }

    Ok(())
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
    DuplicateComponentInstanceId(String),
    UnknownAttachmentConductor(String),
    AttachmentRequiresSavedRoute(String),
    UnknownAttachmentComponent(String),
    InvalidAttachmentTerminal {
        component_id: String,
        terminal_id: ComponentTerminalId,
    },
    DuplicateAttachmentEndpoint {
        conductor_id: String,
        endpoint: RouteEndpoint,
    },
    DuplicateAttachmentTerminal {
        component_id: String,
        terminal_id: ComponentTerminalId,
    },
    UnknownTerminalLocationComponent(String),
    InvalidTerminalLocationTerminal {
        component_id: String,
        terminal_id: ComponentTerminalId,
    },
    DuplicateTerminalLocation {
        component_id: String,
        terminal_id: ComponentTerminalId,
    },
    InvalidConductorGeometryEncoding,
    InconsistentConductorGeometry,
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
            Self::DuplicateComponentInstanceId(id) => {
                write!(f, "duplicate component instance ID {id:?}")
            }
            Self::UnknownAttachmentConductor(id) => {
                write!(f, "route attachment references unknown conductor ID {id:?}")
            }
            Self::AttachmentRequiresSavedRoute(id) => write!(
                f,
                "route attachment for conductor ID {id:?} requires saved route geometry"
            ),
            Self::UnknownAttachmentComponent(id) => {
                write!(f, "route attachment references unknown component ID {id:?}")
            }
            Self::InvalidAttachmentTerminal {
                component_id,
                terminal_id,
            } => write!(
                f,
                "terminal {terminal_id:?} is not defined for component ID {component_id:?}"
            ),
            Self::DuplicateAttachmentEndpoint {
                conductor_id,
                endpoint,
            } => write!(
                f,
                "conductor ID {conductor_id:?} has more than one attachment at its {endpoint:?} endpoint"
            ),
            Self::DuplicateAttachmentTerminal {
                component_id,
                terminal_id,
            } => write!(
                f,
                "component ID {component_id:?} terminal {terminal_id:?} is attached more than once"
            ),
            Self::UnknownTerminalLocationComponent(id) => write!(
                f,
                "terminal location references unknown component ID {id:?}"
            ),
            Self::InvalidTerminalLocationTerminal {
                component_id,
                terminal_id,
            } => write!(
                f,
                "terminal {terminal_id:?} is not defined for component ID {component_id:?}"
            ),
            Self::DuplicateTerminalLocation {
                component_id,
                terminal_id,
            } => write!(
                f,
                "component ID {component_id:?} terminal {terminal_id:?} has more than one location"
            ),
            Self::InvalidConductorGeometryEncoding => write!(
                f,
                "each conductor must contain exactly one of length_m or route"
            ),
            Self::InconsistentConductorGeometry => write!(
                f,
                "outbound and return conductors must either both have routes or both be length-only"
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
struct ProjectFileV3 {
    format: String,
    schema_version: u32,
    project: ProjectBodyV3,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectFileV4 {
    format: String,
    schema_version: u32,
    project: ProjectBodyV4,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectFileV5 {
    format: String,
    schema_version: u32,
    project: ProjectBodyV5,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectFileV6OrV7 {
    format: String,
    schema_version: u32,
    project: ProjectBodyV6OrV7,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectBodyV2 {
    name: String,
    model: ModelV2,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectBodyV3 {
    name: String,
    model: ModelV3,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectBodyV4 {
    name: String,
    model: ModelV3,
    route_attachments: Vec<RouteAttachment>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectBodyV5 {
    name: String,
    model: ModelV3,
    route_attachments: Vec<RouteAttachment>,
    terminal_locations: Vec<TerminalLocationFileV5>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectBodyV6OrV7 {
    name: String,
    model: ModelV6OrV7,
    route_attachments: Vec<RouteAttachment>,
    terminal_locations: Vec<TerminalLocationFileV5>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TerminalLocationFileV5 {
    terminal: TerminalRef,
    position_m: PointV2,
}

impl TerminalLocationFileV5 {
    fn from_terminal_location(location: &TerminalLocation) -> Self {
        Self {
            terminal: location.terminal.clone(),
            position_m: PointV2 {
                x_m: location.position.x().get(),
                y_m: location.position.y().get(),
                z_m: location.position.z().get(),
            },
        }
    }

    fn into_terminal_location(self) -> Result<TerminalLocation, ProjectError> {
        let position = Point3::from_meters(
            self.position_m.x_m,
            self.position_m.y_m,
            self.position_m.z_m,
        )
        .map_err(ProjectError::InvalidGeometry)?;
        Ok(TerminalLocation::new(self.terminal, position))
    }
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
struct ModelV3 {
    kind: String,
    revision: u32,
    battery: BatteryV3,
    conductors: ConductorsV3,
    resistive_load: ResistiveLoadV3,
    ambient_temperature_c: f64,
    convection_coefficient_w_m2_k: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelV6OrV7 {
    kind: String,
    revision: u32,
    battery: BatteryV6OrV7,
    conductors: ConductorsV3,
    resistive_load: ResistiveLoadV3,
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
struct ConductorsV3 {
    outbound: ConductorV3,
    return_conductor: ConductorV3,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BatteryV3 {
    instance_id: ComponentInstanceId,
    nominal_voltage_v: f64,
    capacity_ah: f64,
    internal_resistance_ohm: f64,
    cutoff_voltage_v: f64,
    cutoff_soc: f64,
    initial_soc: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BatteryV6OrV7 {
    instance_id: ComponentInstanceId,
    nominal_voltage_v: f64,
    capacity_ah: f64,
    internal_resistance_ohm: f64,
    cutoff_voltage_v: f64,
    cutoff_soc: f64,
    initial_soc: f64,
    /// Only present in V7. Reject null rather than treating it as omitted.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_empty_voltage"
    )]
    empty_voltage_v: Option<f64>,
    /// Required in V6 and V7 even when the branch is disabled (`null`).
    #[serde(deserialize_with = "deserialize_required_option")]
    polarization_branch: Option<PolarizationBranchV6>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PolarizationBranchV6 {
    resistance_ohm: f64,
    capacitance_f: f64,
}

fn deserialize_empty_voltage<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<f64>, D::Error> {
    f64::deserialize(deserializer).map(Some)
}

fn deserialize_required_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConductorV3 {
    instance_id: ComponentInstanceId,
    material_profile_id: String,
    awg: u8,
    /// Exactly one of `length_m` or `route` is present. Geometry-free legacy
    /// designs migrate without inventing route coordinates.
    #[serde(skip_serializing_if = "Option::is_none")]
    length_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    route: Option<RouteV2>,
    initial_temperature_c: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ResistiveLoadV3 {
    instance_id: ComponentInstanceId,
    resistance_ohm: f64,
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

impl ConductorV1 {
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

impl ProjectFileV6OrV7 {
    fn from_project(project: &Project) -> Self {
        let config = project.model.config();
        let geometry = project.geometry.as_ref();
        let (schema_version, revision) = if config.battery.empty_voltage.is_some() {
            (SCHEMA_VERSION, MODEL_REVISION)
        } else {
            (POLARIZATION_SCHEMA_VERSION, POLARIZATION_MODEL_REVISION)
        };
        Self {
            format: PROJECT_FORMAT.to_owned(),
            schema_version,
            project: ProjectBodyV6OrV7 {
                name: project.name.clone(),
                model: ModelV6OrV7 {
                    kind: MODEL_KIND.to_owned(),
                    revision,
                    battery: BatteryV6OrV7 {
                        instance_id: project.component_ids.battery.clone(),
                        nominal_voltage_v: config.battery.nominal_voltage.get(),
                        capacity_ah: config.battery.capacity.get(),
                        internal_resistance_ohm: config.battery.internal_resistance.get(),
                        cutoff_voltage_v: config.battery.cutoff_voltage.get(),
                        cutoff_soc: config.battery.cutoff_soc,
                        initial_soc: config.battery.initial_soc,
                        empty_voltage_v: config.battery.empty_voltage.map(Volts::get),
                        polarization_branch: config.battery.polarization.map(|branch| {
                            PolarizationBranchV6 {
                                resistance_ohm: branch.resistance.get(),
                                capacitance_f: branch.capacitance.get(),
                            }
                        }),
                    },
                    conductors: ConductorsV3 {
                        outbound: ConductorV3::from_config(
                            config.conductors[0],
                            config.initial_wire_temperatures[0],
                            geometry.map(ProjectGeometry::outbound),
                            project.component_ids.outbound_conductor.clone(),
                        ),
                        return_conductor: ConductorV3::from_config(
                            config.conductors[1],
                            config.initial_wire_temperatures[1],
                            geometry.map(ProjectGeometry::return_conductor),
                            project.component_ids.return_conductor.clone(),
                        ),
                    },
                    resistive_load: ResistiveLoadV3 {
                        instance_id: project.component_ids.resistive_load.clone(),
                        resistance_ohm: config.load_resistance.get(),
                    },
                    ambient_temperature_c: config.ambient_temperature.get(),
                    convection_coefficient_w_m2_k: config.convection_coefficient.get(),
                },
                route_attachments: project.route_attachments.clone(),
                terminal_locations: project
                    .terminal_locations
                    .iter()
                    .map(TerminalLocationFileV5::from_terminal_location)
                    .collect(),
            },
        }
    }
}

impl ConductorV3 {
    fn from_config(
        wire: WireConfig,
        initial_temperature: Celsius,
        route: Option<&Polyline3>,
        instance_id: ComponentInstanceId,
    ) -> Self {
        Self {
            instance_id,
            material_profile_id: wire.material.profile().stable_id.to_owned(),
            awg: wire.awg,
            length_m: route.is_none().then(|| wire.length.get()),
            route: route.map(RouteV2::from_polyline),
            initial_temperature_c: initial_temperature.get(),
        }
    }

    fn into_parts(
        self,
    ) -> Result<(ComponentInstanceId, WireConfig, Celsius, Option<Polyline3>), ProjectError> {
        let material = material_from_profile_id(&self.material_profile_id)?;
        let initial_temperature =
            Celsius::new(self.initial_temperature_c).map_err(ProjectError::InvalidQuantity)?;
        let (length, route) = match (self.length_m, self.route) {
            (Some(length), None) => (
                Meters::new(length).map_err(ProjectError::InvalidQuantity)?,
                None,
            ),
            (None, Some(route)) => {
                let route = route.into_polyline()?;
                (route.total_length(), Some(route))
            }
            _ => return Err(ProjectError::InvalidConductorGeometryEncoding),
        };
        Ok((
            self.instance_id,
            WireConfig::from_awg(material, self.awg, length),
            initial_temperature,
            route,
        ))
    }
}

impl ModelV3 {
    fn into_parts(
        self,
    ) -> Result<
        (
            SimulationConfig,
            Option<ProjectGeometry>,
            ProjectComponentIds,
        ),
        ProjectError,
    > {
        let (outbound_id, outbound, outbound_initial_temperature, outbound_route) =
            self.conductors.outbound.into_parts()?;
        let (return_id, return_conductor, return_initial_temperature, return_route) =
            self.conductors.return_conductor.into_parts()?;
        let geometry = match (outbound_route, return_route) {
            (Some(outbound), Some(return_conductor)) => {
                Some(ProjectGeometry::new(outbound, return_conductor))
            }
            (None, None) => None,
            _ => return Err(ProjectError::InconsistentConductorGeometry),
        };
        let component_ids = ProjectComponentIds::new(
            self.battery.instance_id,
            outbound_id,
            return_id,
            self.resistive_load.instance_id,
        )?;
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
                empty_voltage: None,
                polarization: None,
            },
            conductors: [outbound, return_conductor],
            load_resistance: Ohms::new(self.resistive_load.resistance_ohm)
                .map_err(ProjectError::InvalidQuantity)?,
            ambient_temperature: Celsius::new(self.ambient_temperature_c)
                .map_err(ProjectError::InvalidQuantity)?,
            initial_wire_temperatures: [outbound_initial_temperature, return_initial_temperature],
            convection_coefficient: WattsPerSquareMeterKelvin::new(
                self.convection_coefficient_w_m2_k,
            )
            .map_err(ProjectError::InvalidQuantity)?,
        };
        Ok((config, geometry, component_ids))
    }
}

impl ModelV6OrV7 {
    fn into_parts(
        self,
    ) -> Result<
        (
            SimulationConfig,
            Option<ProjectGeometry>,
            ProjectComponentIds,
        ),
        ProjectError,
    > {
        let polarization = self
            .battery
            .polarization_branch
            .map(|branch| {
                Ok(BatteryPolarizationConfig {
                    resistance: Ohms::new(branch.resistance_ohm)
                        .map_err(ProjectError::InvalidQuantity)?,
                    capacitance: Farads::new(branch.capacitance_f)
                        .map_err(ProjectError::InvalidQuantity)?,
                })
            })
            .transpose()?;
        let legacy_model = ModelV3 {
            kind: self.kind,
            revision: self.revision,
            battery: BatteryV3 {
                instance_id: self.battery.instance_id,
                nominal_voltage_v: self.battery.nominal_voltage_v,
                capacity_ah: self.battery.capacity_ah,
                internal_resistance_ohm: self.battery.internal_resistance_ohm,
                cutoff_voltage_v: self.battery.cutoff_voltage_v,
                cutoff_soc: self.battery.cutoff_soc,
                initial_soc: self.battery.initial_soc,
            },
            conductors: self.conductors,
            resistive_load: self.resistive_load,
            ambient_temperature_c: self.ambient_temperature_c,
            convection_coefficient_w_m2_k: self.convection_coefficient_w_m2_k,
        };
        let (mut config, geometry, component_ids) = legacy_model.into_parts()?;
        config.battery.polarization = polarization;
        config.battery.empty_voltage = self
            .battery
            .empty_voltage_v
            .map(Volts::new)
            .transpose()
            .map_err(ProjectError::InvalidQuantity)?;
        Ok((config, geometry, component_ids))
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
                empty_voltage: None,
                polarization: None,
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
                empty_voltage: None,
                polarization: None,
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
    use electrocad_units::Seconds;

    fn full_config() -> SimulationConfig {
        SimulationConfig {
            battery: BatteryConfig {
                nominal_voltage: Volts::new(51.2).unwrap(),
                capacity: AmpHours::new(31.75).unwrap(),
                internal_resistance: Ohms::new(0.071).unwrap(),
                cutoff_voltage: Volts::new(42.0).unwrap(),
                cutoff_soc: 0.12,
                initial_soc: 0.93,
                empty_voltage: None,
                polarization: None,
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

    fn terminal_ref(
        component_id: &ComponentInstanceId,
        terminal_id: ComponentTerminalId,
    ) -> TerminalRef {
        TerminalRef::new(component_id.clone(), terminal_id)
    }

    fn location(
        component_id: &ComponentInstanceId,
        terminal_id: ComponentTerminalId,
        x_m: f64,
        y_m: f64,
        z_m: f64,
    ) -> TerminalLocation {
        TerminalLocation::new(
            terminal_ref(component_id, terminal_id),
            point(x_m, y_m, z_m),
        )
    }

    fn attachment(
        conductor_id: &ComponentInstanceId,
        endpoint: RouteEndpoint,
        terminal: TerminalRef,
    ) -> RouteAttachment {
        RouteAttachment::new(conductor_id.clone(), endpoint, terminal)
    }

    fn route_endpoint_separation_project() -> Project {
        let geometry = ProjectGeometry::new(
            Polyline3::new(vec![point(0.0, 0.0, 0.0), point(0.0, 10.0, 0.0)]).unwrap(),
            Polyline3::new(vec![point(20.0, 0.0, 0.0), point(20.0, 10.0, 0.0)]).unwrap(),
        );
        let project =
            Project::new_with_geometry("Endpoint separation", full_config(), geometry).unwrap();
        let ids = project.component_ids().clone();
        project
            .with_route_attachments(vec![
                attachment(
                    ids.outbound_conductor(),
                    RouteEndpoint::Start,
                    terminal_ref(ids.battery(), ComponentTerminalId::BatteryPositive),
                ),
                attachment(
                    ids.outbound_conductor(),
                    RouteEndpoint::End,
                    terminal_ref(ids.resistive_load(), ComponentTerminalId::LoadA),
                ),
                attachment(
                    ids.return_conductor(),
                    RouteEndpoint::Start,
                    terminal_ref(ids.battery(), ComponentTerminalId::BatteryNegative),
                ),
                attachment(
                    ids.return_conductor(),
                    RouteEndpoint::End,
                    terminal_ref(ids.resistive_load(), ComponentTerminalId::LoadB),
                ),
            ])
            .unwrap()
            .with_terminal_locations(vec![
                location(
                    ids.battery(),
                    ComponentTerminalId::BatteryPositive,
                    3.0,
                    4.0,
                    12.0,
                ),
                location(
                    ids.resistive_load(),
                    ComponentTerminalId::LoadA,
                    3.0,
                    14.0,
                    12.0,
                ),
                location(
                    ids.battery(),
                    ComponentTerminalId::BatteryNegative,
                    23.0,
                    4.0,
                    12.0,
                ),
                location(
                    ids.resistive_load(),
                    ComponentTerminalId::LoadB,
                    23.0,
                    14.0,
                    12.0,
                ),
            ])
            .unwrap()
    }

    #[test]
    fn route_endpoint_terminal_separation_is_13_m_for_both_roles_and_endpoints() {
        let project = route_endpoint_separation_project();
        let ids = project.component_ids();
        let close_to_13_m = |result| match result {
            RouteEndpointSeparation::Measured(distance) => {
                // Reference: the point offset is (3, 4, 12) m, whose Euclidean
                // norm is exactly 13 m. Eight f64 epsilons allow the nested
                // hypot operations their rounding while remaining negligible
                // at the displayed metre precision.
                let tolerance = 8.0 * f64::EPSILON * 13.0;
                assert!((distance.get() - 13.0).abs() <= tolerance);
            }
            unavailable => panic!("expected a measured point separation, got {unavailable:?}"),
        };

        for (conductor_id, endpoint) in [
            (ids.outbound_conductor(), RouteEndpoint::Start),
            (ids.outbound_conductor(), RouteEndpoint::End),
            (ids.return_conductor(), RouteEndpoint::Start),
            (ids.return_conductor(), RouteEndpoint::End),
        ] {
            close_to_13_m(measure_route_endpoint_terminal_separation(
                project.geometry(),
                ids,
                project.route_attachments(),
                project.terminal_locations(),
                conductor_id,
                endpoint,
            ));
        }
    }

    #[test]
    fn route_endpoint_terminal_separation_reports_missing_attachment_and_anchor() {
        let project = route_endpoint_separation_project();
        let ids = project.component_ids();
        let outbound = ids.outbound_conductor();
        let attachments = project.route_attachments();
        let locations = project.terminal_locations();

        assert_eq!(
            measure_route_endpoint_terminal_separation(
                project.geometry(),
                ids,
                &[],
                locations,
                outbound,
                RouteEndpoint::Start,
            ),
            RouteEndpointSeparation::Unavailable(
                RouteEndpointSeparationUnavailable::AttachmentUnavailable
            )
        );

        assert_eq!(
            measure_route_endpoint_terminal_separation(
                project.geometry(),
                ids,
                attachments,
                &[],
                outbound,
                RouteEndpoint::Start,
            ),
            RouteEndpointSeparation::Unavailable(
                RouteEndpointSeparationUnavailable::TerminalAnchorUnavailable
            )
        );

        assert_eq!(
            measure_route_endpoint_terminal_separation(
                None,
                ids,
                attachments,
                locations,
                outbound,
                RouteEndpoint::Start,
            ),
            RouteEndpointSeparation::Unavailable(
                RouteEndpointSeparationUnavailable::RouteUnavailable
            )
        );
    }

    #[test]
    fn route_endpoint_terminal_separation_rejects_non_finite_and_unrepresentable_values() {
        assert!(Point3::from_meters(f64::INFINITY, 0.0, 0.0).is_err());
        assert!(Point3::from_meters(f64::NAN, 0.0, 0.0).is_err());

        // The saved line itself is representable, but the separation to the
        // opposite-sign terminal anchor overflows f64 during subtraction.
        let geometry = ProjectGeometry::new(
            Polyline3::new(vec![
                point(-1.0e308, 0.0, 0.0),
                point(-9.999_999_999_999_998e307, 0.0, 0.0),
            ])
            .unwrap(),
            Polyline3::new(vec![point(0.0, 0.0, 0.0), point(1.0, 0.0, 0.0)]).unwrap(),
        );
        let ids = ProjectComponentIds::fixed_model_defaults();
        let attachment = attachment(
            ids.outbound_conductor(),
            RouteEndpoint::Start,
            terminal_ref(ids.battery(), ComponentTerminalId::BatteryPositive),
        );
        let location = location(
            ids.battery(),
            ComponentTerminalId::BatteryPositive,
            1.0e308,
            0.0,
            0.0,
        );

        assert_eq!(
            measure_route_endpoint_terminal_separation(
                Some(&geometry),
                &ids,
                &[attachment],
                &[location],
                ids.outbound_conductor(),
                RouteEndpoint::Start,
            ),
            RouteEndpointSeparation::Unavailable(
                RouteEndpointSeparationUnavailable::DistanceUnrepresentable
            )
        );
    }

    fn mark_as_legacy_model(value: &mut serde_json::Value) {
        let model = value["project"]["model"].as_object_mut().unwrap();
        model.insert("revision".to_owned(), LEGACY_MODEL_REVISION.into());
        model["battery"]
            .as_object_mut()
            .unwrap()
            .remove("polarization_branch");
    }

    fn legacy_v1_value() -> serde_json::Value {
        let mut value: serde_json::Value =
            serde_json::from_str(&project().to_json_pretty().unwrap()).unwrap();
        value["schema_version"] = LEGACY_SCHEMA_VERSION.into();
        mark_as_legacy_model(&mut value);
        value["project"]
            .as_object_mut()
            .unwrap()
            .remove("route_attachments");
        value["project"]
            .as_object_mut()
            .unwrap()
            .remove("terminal_locations");
        let model = value["project"]["model"].as_object_mut().unwrap();
        let load_resistance = model["resistive_load"]["resistance_ohm"].clone();
        model.insert("load_resistance_ohm".to_owned(), load_resistance);
        model.remove("resistive_load");
        model["battery"]
            .as_object_mut()
            .unwrap()
            .remove("instance_id");
        for role in ["outbound", "return_conductor"] {
            model["conductors"][role]
                .as_object_mut()
                .unwrap()
                .remove("instance_id");
        }
        value
    }

    fn legacy_v2_value() -> serde_json::Value {
        let mut value: serde_json::Value =
            serde_json::from_str(&routed_project().to_json_pretty().unwrap()).unwrap();
        value["schema_version"] = ROUTED_SCHEMA_VERSION.into();
        mark_as_legacy_model(&mut value);
        value["project"]
            .as_object_mut()
            .unwrap()
            .remove("route_attachments");
        value["project"]
            .as_object_mut()
            .unwrap()
            .remove("terminal_locations");
        let model = value["project"]["model"].as_object_mut().unwrap();
        let load_resistance = model["resistive_load"]["resistance_ohm"].clone();
        model.insert("load_resistance_ohm".to_owned(), load_resistance);
        model.remove("resistive_load");
        model["battery"]
            .as_object_mut()
            .unwrap()
            .remove("instance_id");
        for role in ["outbound", "return_conductor"] {
            model["conductors"][role]
                .as_object_mut()
                .unwrap()
                .remove("instance_id");
        }
        value
    }

    fn legacy_v3_value(project: &Project) -> serde_json::Value {
        let mut value: serde_json::Value =
            serde_json::from_str(&project.to_json_pretty().unwrap()).unwrap();
        value["schema_version"] = COMPONENT_IDS_SCHEMA_VERSION.into();
        mark_as_legacy_model(&mut value);
        value["project"]
            .as_object_mut()
            .unwrap()
            .remove("route_attachments");
        value["project"]
            .as_object_mut()
            .unwrap()
            .remove("terminal_locations");
        value
    }

    fn legacy_v4_value(project: &Project) -> serde_json::Value {
        let mut value: serde_json::Value =
            serde_json::from_str(&project.to_json_pretty().unwrap()).unwrap();
        value["schema_version"] = ROUTE_ATTACHMENTS_SCHEMA_VERSION.into();
        mark_as_legacy_model(&mut value);
        value["project"]
            .as_object_mut()
            .unwrap()
            .remove("terminal_locations");
        value
    }

    fn legacy_v5_value(project: &Project) -> serde_json::Value {
        let mut value: serde_json::Value =
            serde_json::from_str(&project.to_json_pretty().unwrap()).unwrap();
        value["schema_version"] = TERMINAL_LOCATIONS_SCHEMA_VERSION.into();
        mark_as_legacy_model(&mut value);
        value
    }

    fn v3_geometry_free_project() -> Project {
        let ids = ProjectComponentIds::new(
            ComponentInstanceId::new("battery-v3").unwrap(),
            ComponentInstanceId::new("outbound-v3").unwrap(),
            ComponentInstanceId::new("return-v3").unwrap(),
            ComponentInstanceId::new("load-v3").unwrap(),
        )
        .unwrap();
        project().with_component_ids(ids)
    }

    fn v3_routed_project() -> Project {
        let ids = ProjectComponentIds::new(
            ComponentInstanceId::new("battery-v3").unwrap(),
            ComponentInstanceId::new("outbound-v3").unwrap(),
            ComponentInstanceId::new("return-v3").unwrap(),
            ComponentInstanceId::new("load-v3").unwrap(),
        )
        .unwrap();
        routed_project().with_component_ids(ids)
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
        assert_eq!(value["schema_version"], POLARIZATION_SCHEMA_VERSION);
        assert_eq!(
            value["project"]["terminal_locations"],
            serde_json::json!([])
        );
        assert_eq!(
            loaded.component_ids().battery().as_str(),
            "electrocad:fixed:battery:v1"
        );
    }

    #[test]
    fn migrates_v1_named_roles_to_v5_without_fabricating_geometry_or_metadata() {
        let v1 = serde_json::to_string(&legacy_v1_value()).unwrap();
        let loaded = Project::from_json(&v1).unwrap();
        assert!(loaded.geometry().is_none());
        assert_eq!(loaded.model().config(), project().model().config());
        assert_eq!(
            loaded.component_ids(),
            &ProjectComponentIds::fixed_model_defaults()
        );
        assert!(loaded.route_attachments().is_empty());
        assert!(loaded.terminal_locations().is_empty());

        let migrated: serde_json::Value =
            serde_json::from_str(&loaded.to_json_pretty().unwrap()).unwrap();
        assert_eq!(migrated["schema_version"], POLARIZATION_SCHEMA_VERSION);
        assert_eq!(
            migrated["project"]["model"]["battery"]["instance_id"],
            "electrocad:fixed:battery:v1"
        );
        assert_eq!(
            migrated["project"]["route_attachments"],
            serde_json::json!([])
        );
        assert_eq!(
            migrated["project"]["terminal_locations"],
            serde_json::json!([])
        );
        assert!(migrated["project"]["model"]["conductors"]["outbound"]
            .get("route")
            .is_none());
        assert_eq!(
            migrated["project"]["model"]["conductors"]["outbound"]["length_m"],
            3.25
        );
    }

    #[test]
    fn migrates_v2_named_routes_to_v5_and_preserves_coordinates_without_metadata() {
        let v2 = serde_json::to_string(&legacy_v2_value()).unwrap();
        let loaded = Project::from_json(&v2).unwrap();
        assert_eq!(loaded.geometry(), Some(&physical_geometry()));
        assert_eq!(
            loaded.component_ids(),
            &ProjectComponentIds::fixed_model_defaults()
        );
        assert!(loaded.route_attachments().is_empty());
        assert!(loaded.terminal_locations().is_empty());

        let migrated: serde_json::Value =
            serde_json::from_str(&loaded.to_json_pretty().unwrap()).unwrap();
        assert_eq!(migrated["schema_version"], POLARIZATION_SCHEMA_VERSION);
        assert_eq!(
            migrated["project"]["model"]["conductors"]["outbound"]["route"]["points"][1]["z_m"],
            12.0
        );
        assert_eq!(
            migrated["project"]["route_attachments"],
            serde_json::json!([])
        );
        assert_eq!(
            migrated["project"]["terminal_locations"],
            serde_json::json!([])
        );
        assert!(migrated["project"]["model"]["conductors"]["outbound"]
            .get("length_m")
            .is_none());
    }

    #[test]
    fn migrates_v3_geometry_free_and_routed_projects_without_inventing_metadata() {
        let geometry_free = v3_geometry_free_project();
        let geometry_free_v3 = serde_json::to_string(&legacy_v3_value(&geometry_free)).unwrap();
        let migrated_geometry_free = Project::from_json(&geometry_free_v3).unwrap();
        assert_eq!(
            migrated_geometry_free.model().config(),
            geometry_free.model().config()
        );
        assert_eq!(migrated_geometry_free.geometry(), None);
        assert_eq!(
            migrated_geometry_free.component_ids(),
            geometry_free.component_ids()
        );
        assert!(migrated_geometry_free.route_attachments().is_empty());
        assert!(migrated_geometry_free.terminal_locations().is_empty());

        let routed = v3_routed_project();
        // The fixture's two route starts are coincident, but V3 contains no
        // terminal metadata and the migration must not infer a connection.
        assert_eq!(
            routed.geometry().unwrap().outbound().points()[0],
            routed.geometry().unwrap().return_conductor().points()[0]
        );
        let routed_v3 = serde_json::to_string(&legacy_v3_value(&routed)).unwrap();
        let migrated_routed = Project::from_json(&routed_v3).unwrap();
        assert_eq!(migrated_routed.model().config(), routed.model().config());
        assert_eq!(migrated_routed.geometry(), routed.geometry());
        assert_eq!(migrated_routed.component_ids(), routed.component_ids());
        assert!(migrated_routed.route_attachments().is_empty());
        assert!(migrated_routed.terminal_locations().is_empty());

        for migrated in [migrated_geometry_free, migrated_routed] {
            let value: serde_json::Value =
                serde_json::from_str(&migrated.to_json_pretty().unwrap()).unwrap();
            assert_eq!(value["schema_version"], POLARIZATION_SCHEMA_VERSION);
            assert_eq!(value["project"]["route_attachments"], serde_json::json!([]));
            assert_eq!(
                value["project"]["terminal_locations"],
                serde_json::json!([])
            );
        }
    }

    #[test]
    fn custom_component_ids_are_named_unique_and_persist_across_round_trip() {
        let ids = ProjectComponentIds::new(
            ComponentInstanceId::new("battery-red").unwrap(),
            ComponentInstanceId::new("wire-out-17").unwrap(),
            ComponentInstanceId::new("wire-return-29").unwrap(),
            ComponentInstanceId::new("load-main").unwrap(),
        )
        .unwrap();
        let original = project().with_component_ids(ids.clone());
        let value: serde_json::Value =
            serde_json::from_str(&original.to_json_pretty().unwrap()).unwrap();
        assert_eq!(
            value["project"]["model"]["conductors"]["outbound"]["instance_id"],
            "wire-out-17"
        );
        assert_eq!(
            value["project"]["model"]["conductors"]["return_conductor"]["instance_id"],
            "wire-return-29"
        );

        let loaded = Project::from_json(&original.to_json_pretty().unwrap()).unwrap();
        assert_eq!(loaded.component_ids(), &ids);
    }

    #[test]
    fn rejects_invalid_or_duplicate_component_ids() {
        assert!(matches!(
            ComponentInstanceId::new(""),
            Err(ComponentInstanceIdError::Empty)
        ));
        assert!(matches!(
            ComponentInstanceId::new("has whitespace"),
            Err(ComponentInstanceIdError::InvalidCharacter)
        ));
        assert!(matches!(
            ComponentInstanceId::new("x".repeat(129)),
            Err(ComponentInstanceIdError::TooLong)
        ));

        let repeated = ComponentInstanceId::new("duplicate").unwrap();
        assert!(matches!(
            ProjectComponentIds::new(
                repeated.clone(),
                repeated.clone(),
                ComponentInstanceId::new("return").unwrap(),
                ComponentInstanceId::new("load").unwrap(),
            ),
            Err(ProjectError::DuplicateComponentInstanceId(id)) if id == "duplicate"
        ));

        let mut invalid = json_value();
        invalid["project"]["model"]["battery"]["instance_id"] = "bad id".into();
        assert!(matches!(
            parse_modified(invalid),
            Err(ProjectError::Json(_))
        ));

        let mut duplicate = json_value();
        duplicate["project"]["model"]["resistive_load"]["instance_id"] =
            duplicate["project"]["model"]["battery"]["instance_id"].clone();
        assert!(matches!(
            parse_modified(duplicate),
            Err(ProjectError::DuplicateComponentInstanceId(_))
        ));
    }

    #[test]
    fn serialization_is_deterministic_and_pretty() {
        let project = project();
        let first = project.to_json_pretty().unwrap();
        let second = project.to_json_pretty().unwrap();
        assert_eq!(first, second);
        assert!(first.contains("\n  \"format\": \"electrocad-project\""));
        assert!(!first.ends_with('\n'));
        assert!(first.contains("\"schema_version\": 6"));
        assert!(first.contains("\"polarization_branch\": null"));
    }

    #[test]
    fn routed_v6_is_deterministic_and_round_trips_geometry_and_derived_lengths() {
        let original = routed_project();
        let first = original.to_json_pretty().unwrap();
        let second = original.to_json_pretty().unwrap();
        assert_eq!(first, second);
        assert!(first.contains("\"schema_version\": 6"));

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
    fn v5_round_trips_ordered_explicit_terminal_attachments_with_stable_spellings() {
        let mut original = routed_project();
        let ids = original.component_ids().clone();
        let attachments = vec![
            attachment(
                ids.outbound_conductor(),
                RouteEndpoint::Start,
                terminal_ref(ids.battery(), ComponentTerminalId::BatteryPositive),
            ),
            attachment(
                ids.outbound_conductor(),
                RouteEndpoint::End,
                terminal_ref(ids.resistive_load(), ComponentTerminalId::LoadA),
            ),
            attachment(
                ids.return_conductor(),
                RouteEndpoint::Start,
                terminal_ref(ids.resistive_load(), ComponentTerminalId::LoadB),
            ),
            attachment(
                ids.return_conductor(),
                RouteEndpoint::End,
                terminal_ref(ids.battery(), ComponentTerminalId::BatteryNegative),
            ),
        ];
        original = original
            .with_route_attachments(attachments.clone())
            .unwrap();

        let json = original.to_json_pretty().unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            value["project"]["route_attachments"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        assert_eq!(
            value["project"]["route_attachments"][0],
            serde_json::json!({
                "conductor_id": "electrocad:fixed:outbound-conductor:v1",
                "endpoint": "start",
                "terminal": {
                    "component_id": "electrocad:fixed:battery:v1",
                    "terminal_id": "battery_positive"
                }
            })
        );
        assert_eq!(value["project"]["route_attachments"][1]["endpoint"], "end");
        assert_eq!(
            value["project"]["route_attachments"][2]["terminal"]["terminal_id"],
            "load_b"
        );
        assert_eq!(
            value["project"]["route_attachments"][3]["terminal"]["terminal_id"],
            "battery_negative"
        );

        let loaded = Project::from_json(&json).unwrap();
        assert_eq!(loaded.route_attachments(), attachments);
        assert_eq!(loaded.to_json_pretty().unwrap(), json);
    }

    #[test]
    fn v5_round_trips_ordered_terminal_locations_with_exact_f64_si_coordinates() {
        let mut original = routed_project();
        let ids = original.component_ids().clone();
        let attachments = vec![attachment(
            ids.outbound_conductor(),
            RouteEndpoint::Start,
            terminal_ref(ids.battery(), ComponentTerminalId::BatteryPositive),
        )];
        let locations = vec![
            location(
                ids.battery(),
                ComponentTerminalId::BatteryPositive,
                0.123_456_789_012_345_66,
                -0.234_567_890_123_456_78,
                1.0e100,
            ),
            location(
                ids.resistive_load(),
                ComponentTerminalId::LoadB,
                -4.25,
                5.5,
                0.0,
            ),
        ];
        original = original
            .with_route_attachments(attachments.clone())
            .unwrap()
            .with_terminal_locations(locations.clone())
            .unwrap();

        let json = original.to_json_pretty().unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["schema_version"], POLARIZATION_SCHEMA_VERSION);
        assert_eq!(
            value["project"]["route_attachments"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            value["project"]["terminal_locations"][0],
            serde_json::json!({
                "terminal": {
                    "component_id": "electrocad:fixed:battery:v1",
                    "terminal_id": "battery_positive"
                },
                "position_m": {
                    "x_m": 0.123_456_789_012_345_66,
                    "y_m": -0.234_567_890_123_456_78,
                    "z_m": 1.0e100
                }
            })
        );
        assert_eq!(
            value["project"]["terminal_locations"][1]["terminal"]["terminal_id"],
            "load_b"
        );

        let loaded = Project::from_json(&json).unwrap();
        assert_eq!(loaded.terminal_locations(), locations);
        assert_eq!(loaded.route_attachments(), attachments);
        assert_eq!(loaded.to_json_pretty().unwrap(), json);

        let geometry_free = project()
            .with_terminal_locations(vec![location(
                ids.battery(),
                ComponentTerminalId::BatteryNegative,
                0.0,
                0.0,
                0.0,
            )])
            .unwrap();
        let loaded_geometry_free =
            Project::from_json(&geometry_free.to_json_pretty().unwrap()).unwrap();
        assert!(loaded_geometry_free.geometry().is_none());
        assert_eq!(
            loaded_geometry_free.terminal_locations(),
            geometry_free.terminal_locations()
        );
    }

    #[test]
    fn migrates_v4_attachments_to_v5_without_inventing_terminal_locations() {
        let mut original = routed_project();
        let ids = original.component_ids().clone();
        original = original
            .with_route_attachments(vec![attachment(
                ids.outbound_conductor(),
                RouteEndpoint::Start,
                terminal_ref(ids.battery(), ComponentTerminalId::BatteryPositive),
            )])
            .unwrap();
        let v4 = serde_json::to_string(&legacy_v4_value(&original)).unwrap();
        let loaded = Project::from_json(&v4).unwrap();
        assert_eq!(loaded.route_attachments(), original.route_attachments());
        assert!(loaded.terminal_locations().is_empty());

        let migrated: serde_json::Value =
            serde_json::from_str(&loaded.to_json_pretty().unwrap()).unwrap();
        assert_eq!(migrated["schema_version"], POLARIZATION_SCHEMA_VERSION);
        assert_eq!(
            migrated["project"]["route_attachments"],
            serde_json::to_value(original.route_attachments()).unwrap()
        );
        assert_eq!(
            migrated["project"]["terminal_locations"],
            serde_json::json!([])
        );
    }

    #[test]
    fn v1_through_v5_migrations_leave_polarization_disabled() {
        let fixtures = [
            legacy_v1_value(),
            legacy_v2_value(),
            legacy_v3_value(&project()),
            legacy_v4_value(&project()),
            legacy_v5_value(&project()),
        ];
        for fixture in fixtures {
            let loaded = Project::from_json(&serde_json::to_string(&fixture).unwrap()).unwrap();
            assert!(loaded.model().config().battery.polarization.is_none());
        }
    }

    #[test]
    fn affine_ocv_round_trip_preserves_routes_and_enforces_physics_revision() {
        let (name, model, geometry) = routed_project().into_parts();
        let mut config = model.config().clone();
        config.battery.empty_voltage = Some(Volts::new(20.0).unwrap());
        let project = Project::new_with_geometry(name, config, geometry.unwrap()).unwrap();
        let json = project.to_json_pretty().unwrap();
        let loaded = Project::from_json(&json).unwrap();
        assert_eq!(loaded.model().config(), project.model().config());
        assert_eq!(loaded.geometry(), project.geometry());
        assert_eq!(json, loaded.to_json_pretty().unwrap());
        let input: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(input["schema_version"], SCHEMA_VERSION);
        assert_eq!(input["project"]["model"]["revision"], MODEL_REVISION);
        let mut legacy = input.clone();
        legacy["schema_version"] = 6.into();
        legacy["project"]["model"]["revision"] = 2.into();
        assert!(parse_modified(legacy).is_err());
        let mut missing = input.clone();
        missing["project"]["model"]["battery"]
            .as_object_mut()
            .unwrap()
            .remove("empty_voltage_v");
        assert!(parse_modified(missing).is_err());
        for invalid in [serde_json::Value::Null, 0.into(), (-1).into(), 1000.into()] {
            let mut value = input.clone();
            value["project"]["model"]["battery"]["empty_voltage_v"] = invalid;
            assert!(parse_modified(value).is_err());
        }
    }

    #[test]
    fn v6_persists_the_optional_typed_polarization_branch() {
        let mut config = full_config();
        config.battery.polarization = Some(BatteryPolarizationConfig {
            resistance: Ohms::new(0.08).unwrap(),
            capacitance: Farads::new(12_500.0).unwrap(),
        });
        let original = Project::new("Polarized battery", config).unwrap();
        let json = original.to_json_pretty().unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["schema_version"], 6);
        assert_eq!(
            value["project"]["model"]["revision"],
            POLARIZATION_MODEL_REVISION
        );
        assert_eq!(
            value["project"]["model"]["battery"]["polarization_branch"],
            serde_json::json!({"resistance_ohm": 0.08, "capacitance_f": 12_500.0})
        );
        let loaded = Project::from_json(&json).unwrap();
        assert_eq!(loaded.model().config(), original.model().config());
        assert_eq!(loaded.to_json_pretty().unwrap(), json);

        let mut missing_branch = value.clone();
        missing_branch["project"]["model"]["battery"]
            .as_object_mut()
            .unwrap()
            .remove("polarization_branch");
        assert!(matches!(
            parse_modified(missing_branch),
            Err(ProjectError::Json(_))
        ));

        let mut unknown_branch_field = value.clone();
        unknown_branch_field["project"]["model"]["battery"]["polarization_branch"]
            ["inductance_h"] = 0.0.into();
        assert!(matches!(
            parse_modified(unknown_branch_field),
            Err(ProjectError::Json(_))
        ));

        for field in ["resistance_ohm", "capacitance_f"] {
            let mut invalid = value.clone();
            invalid["project"]["model"]["battery"]["polarization_branch"][field] = 0.into();
            assert!(matches!(
                parse_modified(invalid),
                Err(ProjectError::InvalidQuantity(_)) | Err(ProjectError::InvalidModel(_))
            ));
        }
    }

    #[test]
    fn v5_terminal_location_validation_rejects_unknown_invalid_and_duplicate_targets() {
        let project = project();
        let ids = project.component_ids().clone();

        let unknown = location(
            &ComponentInstanceId::new("unknown-component").unwrap(),
            ComponentTerminalId::BatteryPositive,
            0.0,
            0.0,
            0.0,
        );
        assert!(matches!(
            project.clone().with_terminal_locations(vec![unknown]),
            Err(ProjectError::UnknownTerminalLocationComponent(_))
        ));

        let conductor_target = location(
            ids.outbound_conductor(),
            ComponentTerminalId::BatteryPositive,
            0.0,
            0.0,
            0.0,
        );
        assert!(matches!(
            project
                .clone()
                .with_terminal_locations(vec![conductor_target]),
            Err(ProjectError::UnknownTerminalLocationComponent(_))
        ));

        let invalid_role = location(ids.battery(), ComponentTerminalId::LoadA, 0.0, 0.0, 0.0);
        assert!(matches!(
            project.clone().with_terminal_locations(vec![invalid_role]),
            Err(ProjectError::InvalidTerminalLocationTerminal { .. })
        ));

        let duplicate = location(
            ids.battery(),
            ComponentTerminalId::BatteryPositive,
            1.0,
            2.0,
            3.0,
        );
        assert!(matches!(
            project.clone().with_terminal_locations(vec![
                duplicate.clone(),
                location(
                    ids.battery(),
                    ComponentTerminalId::BatteryPositive,
                    4.0,
                    5.0,
                    6.0,
                ),
            ]),
            Err(ProjectError::DuplicateTerminalLocation { .. })
        ));

        let non_finite = project
            .to_json_pretty()
            .unwrap()
            .replace(
                "\"terminal_locations\": []",
                "\"terminal_locations\": [{\"terminal\":{\"component_id\":\"electrocad:fixed:battery:v1\",\"terminal_id\":\"battery_positive\"},\"position_m\":{\"x_m\":1e999,\"y_m\":0.0,\"z_m\":0.0}}]",
            );
        assert!(matches!(
            Project::from_json(&non_finite),
            Err(ProjectError::Json(_)) | Err(ProjectError::InvalidGeometry(_))
        ));
    }

    #[test]
    fn v5_requires_strict_terminal_location_list_and_records() {
        let mut missing = json_value();
        missing["project"]
            .as_object_mut()
            .unwrap()
            .remove("terminal_locations");
        assert!(matches!(
            parse_modified(missing),
            Err(ProjectError::Json(_))
        ));

        let mut missing_attachments = json_value();
        missing_attachments["project"]
            .as_object_mut()
            .unwrap()
            .remove("route_attachments");
        assert!(matches!(
            parse_modified(missing_attachments),
            Err(ProjectError::Json(_))
        ));

        for (record, error) in [
            (
                serde_json::json!({
                    "terminal": {
                        "component_id": "electrocad:fixed:battery:v1",
                        "terminal_id": "battery_positive"
                    },
                    "position_m": { "x_m": 0.0, "y_m": 0.0, "z_m": 0.0 },
                    "unexpected": true
                }),
                "record field",
            ),
            (
                serde_json::json!({
                    "terminal": {
                        "component_id": "electrocad:fixed:battery:v1",
                        "terminal_id": "battery_positive"
                    },
                    "position_m": { "x_m": 0.0, "y_m": 0.0, "z_m": 0.0, "unexpected": 1 }
                }),
                "coordinate field",
            ),
            (
                serde_json::json!({
                    "terminal": {
                        "component_id": "electrocad:fixed:battery:v1",
                        "terminal_id": "battery_positive"
                    },
                    "position_m": { "x_m": 0.0, "y_m": 0.0 }
                }),
                "missing coordinate",
            ),
        ] {
            let mut value = json_value();
            value["project"]["terminal_locations"] = serde_json::json!([record]);
            assert!(
                matches!(parse_modified(value), Err(ProjectError::Json(_))),
                "unexpected acceptance of {error}"
            );
        }
    }

    #[test]
    fn attachment_validation_rejects_invalid_references_and_duplicates() {
        let routed = routed_project();
        let ids = routed.component_ids().clone();
        let valid_attachment = || {
            attachment(
                ids.outbound_conductor(),
                RouteEndpoint::Start,
                terminal_ref(ids.battery(), ComponentTerminalId::BatteryPositive),
            )
        };

        let unknown_conductor = attachment(
            &ComponentInstanceId::new("unknown-wire").unwrap(),
            RouteEndpoint::Start,
            terminal_ref(ids.battery(), ComponentTerminalId::BatteryPositive),
        );
        assert!(matches!(
            routed
                .clone()
                .with_route_attachments(vec![unknown_conductor]),
            Err(ProjectError::UnknownAttachmentConductor(_))
        ));

        let unknown_component = attachment(
            ids.outbound_conductor(),
            RouteEndpoint::Start,
            terminal_ref(
                &ComponentInstanceId::new("unknown-component").unwrap(),
                ComponentTerminalId::BatteryPositive,
            ),
        );
        assert!(matches!(
            routed
                .clone()
                .with_route_attachments(vec![unknown_component]),
            Err(ProjectError::UnknownAttachmentComponent(_))
        ));

        let conductor_as_terminal_target = attachment(
            ids.outbound_conductor(),
            RouteEndpoint::Start,
            terminal_ref(ids.return_conductor(), ComponentTerminalId::BatteryPositive),
        );
        assert!(matches!(
            routed
                .clone()
                .with_route_attachments(vec![conductor_as_terminal_target]),
            Err(ProjectError::UnknownAttachmentComponent(_))
        ));

        let invalid_terminal_role = attachment(
            ids.outbound_conductor(),
            RouteEndpoint::Start,
            terminal_ref(ids.battery(), ComponentTerminalId::LoadA),
        );
        assert!(matches!(
            routed
                .clone()
                .with_route_attachments(vec![invalid_terminal_role]),
            Err(ProjectError::InvalidAttachmentTerminal { .. })
        ));

        let second_endpoint_use = attachment(
            ids.outbound_conductor(),
            RouteEndpoint::Start,
            terminal_ref(ids.battery(), ComponentTerminalId::BatteryNegative),
        );
        assert!(matches!(
            routed
                .clone()
                .with_route_attachments(vec![valid_attachment(), second_endpoint_use]),
            Err(ProjectError::DuplicateAttachmentEndpoint { .. })
        ));

        let second_terminal_use = attachment(
            ids.outbound_conductor(),
            RouteEndpoint::End,
            terminal_ref(ids.battery(), ComponentTerminalId::BatteryPositive),
        );
        assert!(matches!(
            routed
                .clone()
                .with_route_attachments(vec![valid_attachment(), second_terminal_use]),
            Err(ProjectError::DuplicateAttachmentTerminal { .. })
        ));

        let geometry_free = project();
        let free_ids = geometry_free.component_ids();
        let route_without_geometry = attachment(
            free_ids.outbound_conductor(),
            RouteEndpoint::End,
            terminal_ref(free_ids.resistive_load(), ComponentTerminalId::LoadA),
        );
        assert!(matches!(
            geometry_free.with_route_attachments(vec![route_without_geometry]),
            Err(ProjectError::AttachmentRequiresSavedRoute(_))
        ));
    }

    #[test]
    fn v4_requires_a_strict_attachment_list_and_strict_attachment_fields() {
        let mut missing = legacy_v4_value(&project());
        missing["project"]
            .as_object_mut()
            .unwrap()
            .remove("route_attachments");
        assert!(matches!(
            parse_modified(missing),
            Err(ProjectError::Json(_))
        ));

        let mut unknown_attachment = legacy_v4_value(&project());
        unknown_attachment["project"]["route_attachments"] = serde_json::json!([{
            "conductor_id": "electrocad:fixed:outbound-conductor:v1",
            "endpoint": "start",
            "terminal": {
                "component_id": "electrocad:fixed:battery:v1",
                "terminal_id": "battery_positive",
                "unexpected": true
            }
        }]);
        assert!(matches!(
            parse_modified(unknown_attachment),
            Err(ProjectError::Json(_))
        ));

        let mut invalid_endpoint = legacy_v4_value(&project());
        invalid_endpoint["project"]["route_attachments"] = serde_json::json!([{
            "conductor_id": "electrocad:fixed:outbound-conductor:v1",
            "endpoint": "middle",
            "terminal": {
                "component_id": "electrocad:fixed:battery:v1",
                "terminal_id": "battery_positive"
            }
        }]);
        assert!(matches!(
            parse_modified(invalid_endpoint),
            Err(ProjectError::Json(_))
        ));

        let mut invalid_terminal = legacy_v4_value(&project());
        invalid_terminal["project"]["route_attachments"] = serde_json::json!([{
            "conductor_id": "electrocad:fixed:outbound-conductor:v1",
            "endpoint": "start",
            "terminal": {
                "component_id": "electrocad:fixed:battery:v1",
                "terminal_id": "battery_case"
            }
        }]);
        assert!(matches!(
            parse_modified(invalid_terminal),
            Err(ProjectError::Json(_))
        ));
    }

    #[test]
    fn with_component_ids_remaps_existing_terminal_references_by_role() {
        let mut project = routed_project();
        let original_ids = project.component_ids().clone();
        project = project
            .with_route_attachments(vec![attachment(
                original_ids.outbound_conductor(),
                RouteEndpoint::Start,
                terminal_ref(&original_ids.battery, ComponentTerminalId::BatteryPositive),
            )])
            .unwrap()
            .with_terminal_locations(vec![location(
                &original_ids.battery,
                ComponentTerminalId::BatteryNegative,
                0.25,
                -0.5,
                0.75,
            )])
            .unwrap();

        let new_ids = ProjectComponentIds::new(
            ComponentInstanceId::new("custom-battery").unwrap(),
            ComponentInstanceId::new("custom-outbound").unwrap(),
            ComponentInstanceId::new("custom-return").unwrap(),
            ComponentInstanceId::new("custom-load").unwrap(),
        )
        .unwrap();
        project = project.with_component_ids(new_ids.clone());
        let attachment = &project.route_attachments()[0];
        assert_eq!(attachment.conductor_id(), new_ids.outbound_conductor());
        assert_eq!(attachment.terminal().component_id(), new_ids.battery());
        let location = &project.terminal_locations()[0];
        assert_eq!(location.terminal().component_id(), new_ids.battery());
        assert_eq!(
            location.terminal().terminal_id(),
            ComponentTerminalId::BatteryNegative
        );
        assert_eq!(
            Project::from_json(&project.to_json_pretty().unwrap())
                .unwrap()
                .route_attachments(),
            project.route_attachments()
        );
        assert_eq!(
            Project::from_json(&project.to_json_pretty().unwrap())
                .unwrap()
                .terminal_locations(),
            project.terminal_locations()
        );
    }

    #[test]
    fn passive_attachments_and_terminal_locations_do_not_change_solver_reports_or_ledger() {
        let unattached = routed_project();
        let ids = unattached.component_ids().clone();
        let attached = unattached
            .clone()
            .with_route_attachments(vec![attachment(
                ids.outbound_conductor(),
                RouteEndpoint::Start,
                terminal_ref(ids.battery(), ComponentTerminalId::BatteryPositive),
            )])
            .unwrap()
            .with_terminal_locations(vec![location(
                ids.battery(),
                ComponentTerminalId::BatteryPositive,
                10.0,
                -20.0,
                30.0,
            )])
            .unwrap();
        assert_eq!(attached.model().config(), unattached.model().config());

        let end_time = Seconds::new(3.0).unwrap();
        let max_step = Seconds::new(1.0).unwrap();
        let unattached_run = electrocad_simulation::run_until(
            unattached.model(),
            unattached.model().initial_state(),
            end_time,
            max_step,
        )
        .unwrap();
        let attached_run = electrocad_simulation::run_until(
            attached.model(),
            attached.model().initial_state(),
            end_time,
            max_step,
        )
        .unwrap();
        assert_eq!(attached_run, unattached_run);
        let reloaded = Project::from_json(&attached.to_json_pretty().unwrap()).unwrap();
        let reloaded_run = electrocad_simulation::run_until(
            reloaded.model(),
            reloaded.model().initial_state(),
            end_time,
            max_step,
        )
        .unwrap();
        assert_eq!(reloaded_run, unattached_run);
    }

    #[test]
    fn v5_routed_conductors_have_no_duplicate_scalar_length() {
        let value: serde_json::Value =
            serde_json::from_str(&routed_project().to_json_pretty().unwrap()).unwrap();
        for role in ["outbound", "return_conductor"] {
            let conductor = &value["project"]["model"]["conductors"][role];
            assert!(conductor.get("route").is_some());
            assert!(conductor.get("length_m").is_none());
            assert!(conductor["instance_id"].as_str().is_some());
        }
        assert_eq!(
            value["project"]["model"]["conductors"]["outbound"]["route"]["points"][1]["z_m"],
            12.0
        );
    }

    #[test]
    fn v5_geometry_free_conductors_serialize_only_scalar_length() {
        let value: serde_json::Value =
            serde_json::from_str(&project().to_json_pretty().unwrap()).unwrap();
        for role in ["outbound", "return_conductor"] {
            let conductor = &value["project"]["model"]["conductors"][role];
            assert!(conductor.get("route").is_none());
            assert!(conductor["length_m"].is_number());
            assert!(conductor["instance_id"].as_str().is_some());
        }
    }

    #[test]
    fn rejects_v5_missing_or_conflicting_conductor_geometry_representations() {
        let mut value: serde_json::Value =
            serde_json::from_str(&project().to_json_pretty().unwrap()).unwrap();
        value["project"]["model"]["conductors"]["outbound"]
            .as_object_mut()
            .unwrap()
            .remove("length_m");
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::InvalidConductorGeometryEncoding)
        ));

        let mut value: serde_json::Value =
            serde_json::from_str(&routed_project().to_json_pretty().unwrap()).unwrap();
        value["project"]["model"]["conductors"]["outbound"]["length_m"] = 13.0.into();
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::InvalidConductorGeometryEncoding)
        ));

        let mut value: serde_json::Value =
            serde_json::from_str(&routed_project().to_json_pretty().unwrap()).unwrap();
        let return_conductor = &mut value["project"]["model"]["conductors"]["return_conductor"];
        return_conductor.as_object_mut().unwrap().remove("route");
        return_conductor["length_m"] = 5.0.into();
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::InconsistentConductorGeometry)
        ));
    }

    #[test]
    fn into_all_parts_preserves_component_ids_attachments_and_terminal_locations() {
        let ids = ProjectComponentIds::new(
            ComponentInstanceId::new("battery-1").unwrap(),
            ComponentInstanceId::new("wire-out-1").unwrap(),
            ComponentInstanceId::new("wire-return-1").unwrap(),
            ComponentInstanceId::new("load-1").unwrap(),
        )
        .unwrap();
        let project = routed_project()
            .with_component_ids(ids.clone())
            .with_route_attachments(vec![attachment(
                ids.outbound_conductor(),
                RouteEndpoint::Start,
                terminal_ref(ids.battery(), ComponentTerminalId::BatteryPositive),
            )])
            .unwrap()
            .with_terminal_locations(vec![location(
                ids.battery(),
                ComponentTerminalId::BatteryPositive,
                0.1,
                0.2,
                0.3,
            )])
            .unwrap();
        let (_, _, _, returned_ids, returned_attachments, returned_locations) =
            project.into_all_parts();
        assert_eq!(returned_ids, ids);
        assert_eq!(returned_attachments.len(), 1);
        assert_eq!(returned_locations.len(), 1);
    }

    #[test]
    fn legacy_consuming_accessors_intentionally_drop_v5_optional_design_metadata() {
        let project_with_attachment = || {
            let project = routed_project();
            let ids = project.component_ids().clone();
            project
                .with_route_attachments(vec![attachment(
                    ids.outbound_conductor(),
                    RouteEndpoint::Start,
                    terminal_ref(ids.battery(), ComponentTerminalId::BatteryPositive),
                )])
                .unwrap()
        };

        let project = project_with_attachment();
        assert_eq!(project.route_attachments().len(), 1);
        let (name, model, geometry) = project.into_parts();
        assert_eq!(name, "Validation fixture");
        assert_eq!(geometry, Some(physical_geometry()));
        assert_eq!(model.config().conductors[0].length.get(), 13.0);

        let project = project_with_attachment();
        assert_eq!(project.route_attachments().len(), 1);
        let model = project.into_model();
        assert_eq!(model.config().conductors[0].length.get(), 13.0);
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
            "\"schema_version\": 6,",
            "\"schema_version\": 2,\n  \"schema_version\": 6,",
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

        for version in [0, 8, u64::MAX] {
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
        value["project"]["model"]["revision"] = 3.into();
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::UnsupportedModelRevision(3))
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
            &["project", "model", "resistive_load", "resistance_ohm"],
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
            let mut value: serde_json::Value = legacy_v2_value();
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

        let mut value: serde_json::Value = legacy_v2_value();
        set(
            &mut value,
            &["project", "model", "conductors", "outbound", "length_m"],
            13.into(),
        );
        assert!(matches!(parse_modified(value), Err(ProjectError::Json(_))));
    }

    #[test]
    fn rejects_v2_unknown_fields_and_unsupported_versions() {
        let mut value: serde_json::Value = legacy_v2_value();
        value["project"]["model"]["conductors"]["outbound"]["length_m"] = 13.into();
        assert!(matches!(parse_modified(value), Err(ProjectError::Json(_))));

        let mut value: serde_json::Value =
            serde_json::from_str(&routed_project().to_json_pretty().unwrap()).unwrap();
        value["project"]["unexpected"] = true.into();
        assert!(matches!(parse_modified(value), Err(ProjectError::Json(_))));

        let mut value: serde_json::Value =
            serde_json::from_str(&routed_project().to_json_pretty().unwrap()).unwrap();
        value["schema_version"] = 8.into();
        assert!(matches!(
            parse_modified(value),
            Err(ProjectError::UnsupportedSchemaVersion(8))
        ));

        let mut value: serde_json::Value =
            serde_json::from_str(&routed_project().to_json_pretty().unwrap()).unwrap();
        set(
            &mut value,
            &["project", "model", "resistive_load", "resistance_ohm"],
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
