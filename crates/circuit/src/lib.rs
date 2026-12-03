//! Headless DC circuit analysis using modified nodal analysis (MNA).
//!
//! The DC solver supports ideal independent voltage and current sources,
//! positive resistors, a fixed-temperature ideal Shockley diode, and an
//! explicit ground reference. The isolated
//! [`transient`] module adds fixed-step backward-Euler RC/RL/RLC analysis for
//! linear elements. This is not a general nonlinear solver or SPICE netlist
//! implementation.

mod transient;

pub use transient::{
    LinearRcCircuit, LinearRlcCircuit, TransientEnergyBalance, TransientError, TransientSample,
};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use electrocad_units::{Amps, Kelvins, Ohms, Volts};
use faer::col::Col;
use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};

/// Maximum accepted componentwise backward error for the assembled system.
/// The dimensionless per-equation check prevents a large-scale row from hiding
/// an inaccurate smaller row. Poorly conditioned systems may still have a
/// small backward error.
pub const MAX_COMPONENTWISE_BACKWARD_ERROR: f64 = 1.0e-12;

type MnaEntries = Vec<(usize, usize, f64)>;
type MnaSystem = (MnaEntries, Vec<f64>);

/// Boltzmann constant divided by elementary charge in V/K.
///
/// Both SI defining constants are exact after the 2019 SI revision. The
/// rounded ratio is sufficient for this explicitly idealized junction model.
const BOLTZMANN_OVER_ELEMENTARY_CHARGE_V_PER_K: f64 = 8.617_333_262_145_179e-5;

/// Safeguards for the fixed-temperature nonlinear DC solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DcNewtonOptions {
    /// Maximum Newton updates before returning a convergence error.
    pub max_iterations: usize,
    /// Maximum node-voltage change allowed in one accepted update.
    pub maximum_voltage_step: Volts,
    /// Absolute node-voltage update required for convergence.
    pub absolute_voltage_tolerance: Volts,
    /// Absolute voltage-source branch-current update required for convergence.
    pub absolute_current_tolerance: Amps,
    /// Maximum componentwise residual of the original nonlinear equations.
    pub componentwise_backward_error_tolerance: f64,
    /// Maximum backtracking halvings for a residual-decreasing Newton update.
    pub max_backtracking_steps: usize,
}

impl Default for DcNewtonOptions {
    fn default() -> Self {
        Self {
            max_iterations: 50,
            maximum_voltage_step: Volts::new(0.1).expect("finite default voltage step"),
            absolute_voltage_tolerance: Volts::new(1.0e-12).expect("finite default tolerance"),
            absolute_current_tolerance: Amps::new(1.0e-12).expect("finite default tolerance"),
            componentwise_backward_error_tolerance: MAX_COMPONENTWISE_BACKWARD_ERROR,
            max_backtracking_steps: 24,
        }
    }
}

impl DcNewtonOptions {
    fn validate(self) -> Result<(), CircuitError> {
        if self.max_iterations == 0 {
            return Err(CircuitError::InvalidDcNewtonOptions("max_iterations"));
        }
        if self.max_backtracking_steps == 0 {
            return Err(CircuitError::InvalidDcNewtonOptions(
                "max_backtracking_steps",
            ));
        }
        for (name, value) in [
            ("maximum_voltage_step", self.maximum_voltage_step.get()),
            (
                "absolute_voltage_tolerance",
                self.absolute_voltage_tolerance.get(),
            ),
            (
                "absolute_current_tolerance",
                self.absolute_current_tolerance.get(),
            ),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(CircuitError::InvalidDcNewtonOptions(name));
            }
        }
        if !self.componentwise_backward_error_tolerance.is_finite()
            || self.componentwise_backward_error_tolerance <= 0.0
            || self.componentwise_backward_error_tolerance > 1.0
        {
            return Err(CircuitError::InvalidDcNewtonOptions(
                "componentwise_backward_error_tolerance",
            ));
        }
        Ok(())
    }
}

/// Circuit node, with ground represented explicitly.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeId {
    /// The global reference node, at exactly 0 V.
    Ground,
    /// A named non-ground node.
    Named(String),
}

impl NodeId {
    /// Returns the ground node.
    pub const fn ground() -> Self {
        Self::Ground
    }

    /// Creates a non-ground node identifier.
    ///
    /// Names must be nonempty, have no surrounding whitespace, and contain no
    /// ASCII whitespace. Ground aliases are reserved and must use
    /// [`NodeId::ground`].
    pub fn new(name: impl AsRef<str>) -> Result<Self, CircuitError> {
        let name = name.as_ref();
        let lower = name.to_ascii_lowercase();
        if name.is_empty()
            || name.trim() != name
            || name.bytes().any(|byte| byte.is_ascii_whitespace())
            || matches!(lower.as_str(), "0" | "gnd" | "ground")
        {
            return Err(CircuitError::InvalidNodeName(name.to_owned()));
        }
        Ok(Self::Named(name.to_owned()))
    }

    fn label(&self) -> &str {
        match self {
            Self::Ground => "0",
            Self::Named(name) => name,
        }
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// A circuit made from independent sources, positive resistors, and optional
/// fixed-temperature ideal Shockley diodes.
#[derive(Clone, Debug, Default)]
pub struct Circuit {
    nodes: BTreeSet<NodeId>,
    element_ids: BTreeSet<String>,
    elements: Vec<Element>,
}

impl Circuit {
    /// Creates an empty circuit. Ground is available through
    /// [`NodeId::ground`] and does not need declaration.
    pub fn new() -> Self {
        Self::default()
    }

    /// Declares a unique non-ground node and returns its identifier.
    pub fn add_node(&mut self, name: impl AsRef<str>) -> Result<NodeId, CircuitError> {
        let node = NodeId::new(name)?;
        if !self.nodes.insert(node.clone()) {
            return Err(CircuitError::DuplicateNode(node));
        }
        Ok(node)
    }

    /// Adds a positive resistor. Current is reported positive from `positive`
    /// to `negative`.
    pub fn add_resistor(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        resistance: Ohms,
    ) -> Result<(), CircuitError> {
        let id = id.as_ref();
        self.validate_element(id, &positive, &negative)?;
        let value = resistance.get();
        if !value.is_finite() || value <= 0.0 {
            return Err(CircuitError::InvalidResistance {
                element: id.to_owned(),
                ohms: value,
            });
        }
        let conductance = 1.0 / value;
        if !conductance.is_finite() {
            return Err(CircuitError::InvalidConductance {
                element: id.to_owned(),
                siemens: conductance,
            });
        }
        self.insert_element(
            id,
            Element::Resistor {
                id: id.to_owned(),
                positive,
                negative,
                resistance,
            },
        );
        Ok(())
    }

    /// Adds an ideal fixed-temperature Shockley diode.
    ///
    /// Positive diode current flows from `anode` to `cathode`. The saturation
    /// current is the value at the supplied absolute junction temperature;
    /// the solver does not derive its temperature dependence. The emission
    /// coefficient `n` is dimensionless. The model is
    /// `I = Is * expm1(Vd / (n kT/q))`, without reverse breakdown, charge
    /// storage, series resistance, or SPICE limiting/gmin behavior.
    pub fn add_shockley_diode(
        &mut self,
        id: impl AsRef<str>,
        anode: NodeId,
        cathode: NodeId,
        saturation_current: Amps,
        emission_coefficient: f64,
        temperature: Kelvins,
    ) -> Result<(), CircuitError> {
        let id = id.as_ref();
        self.validate_element(id, &anode, &cathode)?;
        let saturation = saturation_current.get();
        if !saturation.is_finite() || saturation <= 0.0 {
            return Err(CircuitError::InvalidDiodeParameter {
                element: id.to_owned(),
                parameter: "saturation current",
                value: saturation,
            });
        }
        if !emission_coefficient.is_finite() || emission_coefficient <= 0.0 {
            return Err(CircuitError::InvalidDiodeParameter {
                element: id.to_owned(),
                parameter: "emission coefficient",
                value: emission_coefficient,
            });
        }
        let temperature_k = temperature.get();
        if !temperature_k.is_finite() || temperature_k <= 0.0 {
            return Err(CircuitError::InvalidDiodeParameter {
                element: id.to_owned(),
                parameter: "absolute temperature",
                value: temperature_k,
            });
        }
        let thermal_voltage = BOLTZMANN_OVER_ELEMENTARY_CHARGE_V_PER_K * temperature_k;
        if !thermal_voltage.is_finite() || thermal_voltage <= 0.0 {
            return Err(CircuitError::InvalidDiodeParameter {
                element: id.to_owned(),
                parameter: "derived thermal voltage",
                value: thermal_voltage,
            });
        }
        let emission_voltage = emission_coefficient * thermal_voltage;
        if !emission_voltage.is_finite() || emission_voltage <= 0.0 {
            return Err(CircuitError::InvalidDiodeParameter {
                element: id.to_owned(),
                parameter: "emission voltage n*k*T/q",
                value: emission_voltage,
            });
        }
        self.insert_element(
            id,
            Element::ShockleyDiode {
                id: id.to_owned(),
                anode,
                cathode,
                saturation_current,
                emission_coefficient,
                temperature,
            },
        );
        Ok(())
    }

    /// Adds an ideal independent voltage source. `voltage` is the prescribed
    /// potential `V(positive) - V(negative)`. Its solved branch current is
    /// positive from `positive` to `negative`.
    pub fn add_voltage_source(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        voltage: Volts,
    ) -> Result<(), CircuitError> {
        let id = id.as_ref();
        self.validate_element(id, &positive, &negative)?;
        let value = voltage.get();
        if !value.is_finite() {
            return Err(CircuitError::NonFiniteSource {
                element: id.to_owned(),
                value,
            });
        }
        self.insert_element(
            id,
            Element::VoltageSource {
                id: id.to_owned(),
                positive,
                negative,
                voltage,
            },
        );
        Ok(())
    }

    /// Adds an ideal independent current source. Positive current flows from
    /// `positive` to `negative`.
    pub fn add_current_source(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        current: Amps,
    ) -> Result<(), CircuitError> {
        let id = id.as_ref();
        self.validate_element(id, &positive, &negative)?;
        let value = current.get();
        if !value.is_finite() {
            return Err(CircuitError::NonFiniteSource {
                element: id.to_owned(),
                value,
            });
        }
        self.insert_element(
            id,
            Element::CurrentSource {
                id: id.to_owned(),
                positive,
                negative,
                current,
            },
        );
        Ok(())
    }

    /// Solves the DC circuit and checks its original equations using an
    /// independent componentwise backward error. Circuits without diodes use
    /// one sparse linear solve; circuits with a Shockley diode use the default
    /// safeguarded Newton limits.
    pub fn solve_dc(&self) -> Result<DcSolution, CircuitError> {
        self.solve_dc_with_options(DcNewtonOptions::default())
    }

    /// Solves the DC circuit with explicit nonlinear iteration limits.
    ///
    /// Linear circuits retain their existing one-shot path. The options are
    /// validated for both linear and nonlinear circuits so callers can safely
    /// prepare one configuration before changing a design.
    pub fn solve_dc_with_options(
        &self,
        options: DcNewtonOptions,
    ) -> Result<DcSolution, CircuitError> {
        options.validate()?;
        if self
            .elements
            .iter()
            .any(|element| matches!(element, Element::ShockleyDiode { .. }))
        {
            self.solve_dc_nonlinear(options)
        } else {
            self.solve_dc_linear()
        }
    }

    fn solve_dc_linear(&self) -> Result<DcSolution, CircuitError> {
        self.validate_ground_reference()?;
        self.validate_floating_nodes()?;
        self.validate_voltage_source_constraints()?;

        let node_indices: BTreeMap<NodeId, usize> = self
            .nodes
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, node)| (node, index))
            .collect();
        let voltage_sources: Vec<&Element> = self
            .elements
            .iter()
            .filter(|element| matches!(element, Element::VoltageSource { .. }))
            .collect();
        let node_count = self.nodes.len();
        let dimension = node_count + voltage_sources.len();
        let mut voltage_source_rows = BTreeMap::new();
        for (index, source) in voltage_sources.iter().enumerate() {
            voltage_source_rows.insert(source.id(), node_count + index);
        }

        let mut coefficients = BTreeMap::<(usize, usize), f64>::new();
        let mut rhs = vec![0.0; dimension];
        for element in &self.elements {
            match element {
                Element::Resistor {
                    positive,
                    negative,
                    resistance,
                    id,
                } => {
                    let conductance = 1.0 / resistance.get();
                    let p = node_index(positive, &node_indices);
                    let n = node_index(negative, &node_indices);
                    stamp_conductance(&mut coefficients, p, n, conductance, id)?;
                }
                Element::CurrentSource {
                    positive,
                    negative,
                    current,
                    ..
                } => {
                    // MNA RHS uses positive current injection into a node.
                    // A source directed p -> n therefore contributes -I at p
                    // and +I at n.
                    if let Some(p) = node_index(positive, &node_indices) {
                        rhs[p] -= current.get();
                    }
                    if let Some(n) = node_index(negative, &node_indices) {
                        rhs[n] += current.get();
                    }
                }
                Element::VoltageSource {
                    positive,
                    negative,
                    voltage,
                    id,
                } => {
                    let row = voltage_source_rows[id.as_str()];
                    let p = node_index(positive, &node_indices);
                    let n = node_index(negative, &node_indices);
                    stamp_incidence(&mut coefficients, p, row, 1.0, id)?;
                    stamp_incidence(&mut coefficients, n, row, -1.0, id)?;
                    rhs[row] = voltage.get();
                }
                Element::ShockleyDiode { id, .. } => {
                    return Err(CircuitError::UnexpectedNonlinearElement(id.clone()));
                }
            }
        }

        if rhs.iter().any(|value| !value.is_finite()) {
            return Err(CircuitError::NonFiniteAssembledSystem);
        }
        let entries: Vec<(usize, usize, f64)> = coefficients
            .into_iter()
            .filter_map(|((row, col), value)| (value != 0.0).then_some((row, col, value)))
            .collect();
        let solution = if dimension == 0 {
            Vec::new()
        } else {
            solve_sparse_lu(dimension, &entries, &rhs)?
        };
        if solution.iter().any(|value| !value.is_finite()) {
            return Err(CircuitError::NonFiniteSolution);
        }

        let backward_error = componentwise_backward_error(dimension, &entries, &rhs, &solution);
        if !backward_error.is_finite() || backward_error > MAX_COMPONENTWISE_BACKWARD_ERROR {
            return Err(CircuitError::BackwardErrorTooLarge {
                value: backward_error,
                tolerance: MAX_COMPONENTWISE_BACKWARD_ERROR,
            });
        }

        let mut node_voltages = BTreeMap::new();
        for (node, index) in &node_indices {
            node_voltages.insert(
                node.clone(),
                Volts::new(solution[*index]).map_err(|_| CircuitError::NonFiniteSolution)?,
            );
        }
        let mut branch_currents = BTreeMap::new();
        for element in &self.elements {
            let current = match element {
                Element::Resistor {
                    positive,
                    negative,
                    resistance,
                    ..
                } => {
                    (node_voltage(positive, &node_voltages)
                        - node_voltage(negative, &node_voltages))
                        / resistance.get()
                }
                Element::CurrentSource { current, .. } => current.get(),
                Element::VoltageSource { .. } => {
                    let row = voltage_source_rows[element.id()];
                    solution[row]
                }
                Element::ShockleyDiode { .. } => {
                    return Err(CircuitError::UnexpectedNonlinearElement(
                        element.id().to_owned(),
                    ));
                }
            };
            branch_currents.insert(
                element.id().to_owned(),
                Amps::new(current).map_err(|_| CircuitError::NonFiniteSolution)?,
            );
        }

        Ok(DcSolution {
            node_voltages,
            branch_currents,
            componentwise_backward_error: backward_error,
            matrix_order: dimension,
            nonzero_count: entries.len(),
        })
    }

    fn solve_dc_nonlinear(&self, options: DcNewtonOptions) -> Result<DcSolution, CircuitError> {
        self.validate_ground_reference()?;
        self.validate_floating_nodes()?;
        self.validate_voltage_source_constraints()?;

        let node_indices: BTreeMap<NodeId, usize> = self
            .nodes
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, node)| (node, index))
            .collect();
        let voltage_sources: Vec<&Element> = self
            .elements
            .iter()
            .filter(|element| matches!(element, Element::VoltageSource { .. }))
            .collect();
        let node_count = self.nodes.len();
        let dimension = node_count + voltage_sources.len();
        let mut voltage_source_rows = BTreeMap::new();
        for (index, source) in voltage_sources.iter().enumerate() {
            voltage_source_rows.insert(source.id(), node_count + index);
        }

        // The zero state is deterministic and gives every Shockley junction a
        // finite initial tangent. A bounded update and residual-decreasing
        // backtracking handle the first move toward the source solution.
        let mut state = vec![0.0; dimension];
        let mut residual =
            self.nonlinear_backward_error(&node_indices, &voltage_source_rows, &state)?;

        for iteration in 1..=options.max_iterations {
            let (entries, rhs) =
                self.assemble_nonlinear_tangent(&node_indices, &voltage_source_rows, &state)?;
            let target = solve_sparse_lu(dimension, &entries, &rhs)?;
            let max_voltage_delta = state[..node_count]
                .iter()
                .zip(&target[..node_count])
                .map(|(old, new)| (new - old).abs())
                .fold(0.0_f64, f64::max);
            let max_current_delta = state[node_count..]
                .iter()
                .zip(&target[node_count..])
                .map(|(old, new)| (new - old).abs())
                .fold(0.0_f64, f64::max);
            if !max_voltage_delta.is_finite() || !max_current_delta.is_finite() {
                return Err(CircuitError::NonFiniteSolution);
            }

            let step_limit = options.maximum_voltage_step.get();
            let mut alpha = if max_voltage_delta > step_limit {
                step_limit / max_voltage_delta
            } else {
                1.0
            };
            let mut accepted: Option<(Vec<f64>, f64, f64, f64)> = None;
            let mut last_trial_error = None;
            let mut last_physical_error = None;
            let mut had_valid_trial = false;
            for _ in 0..=options.max_backtracking_steps {
                let trial: Vec<f64> = state
                    .iter()
                    .zip(&target)
                    .map(|(old, new)| old + alpha * (new - old))
                    .collect();
                let trial_voltage_delta = state[..node_count]
                    .iter()
                    .zip(&trial[..node_count])
                    .map(|(old, new)| (new - old).abs())
                    .fold(0.0_f64, f64::max);
                let trial_current_delta = state[node_count..]
                    .iter()
                    .zip(&trial[node_count..])
                    .map(|(old, new)| (new - old).abs())
                    .fold(0.0_f64, f64::max);
                match self.nonlinear_backward_error(&node_indices, &voltage_source_rows, &trial) {
                    Ok(trial_error) => {
                        had_valid_trial = true;
                        if trial_error < residual
                            || (trial_error <= options.componentwise_backward_error_tolerance
                                && trial_voltage_delta <= options.absolute_voltage_tolerance.get()
                                && trial_current_delta <= options.absolute_current_tolerance.get())
                        {
                            accepted = Some((
                                trial,
                                trial_error,
                                trial_voltage_delta,
                                trial_current_delta,
                            ));
                            break;
                        }
                        last_trial_error = Some(trial_error);
                    }
                    Err(error) => {
                        last_trial_error = Some(residual);
                        if matches!(
                            error,
                            CircuitError::DiodeCurrentOutOfRange { .. }
                                | CircuitError::DiodeConductanceOutOfRange { .. }
                        ) {
                            // A smaller Newton fraction may stay inside the
                            // representable region; never alter the diode law.
                            last_physical_error = Some(error);
                            alpha *= 0.5;
                            continue;
                        }
                        return Err(error);
                    }
                }
                alpha *= 0.5;
            }

            let Some((next, next_residual, voltage_update, current_update)) = accepted else {
                if residual <= options.componentwise_backward_error_tolerance
                    && max_voltage_delta <= options.absolute_voltage_tolerance.get()
                    && max_current_delta <= options.absolute_current_tolerance.get()
                {
                    residual =
                        self.nonlinear_backward_error(&node_indices, &voltage_source_rows, &state)?;
                    return self.nonlinear_solution(
                        &node_indices,
                        &voltage_source_rows,
                        dimension,
                        &state,
                        residual,
                        entries.len(),
                    );
                }
                if !had_valid_trial {
                    if let Some(error) = last_physical_error {
                        return Err(error);
                    }
                }
                return Err(CircuitError::DcNewtonLineSearchFailed {
                    iteration,
                    backward_error: last_trial_error.unwrap_or(residual),
                });
            };

            state = next;
            residual = next_residual;
            if residual <= options.componentwise_backward_error_tolerance
                && voltage_update <= options.absolute_voltage_tolerance.get()
                && current_update <= options.absolute_current_tolerance.get()
            {
                return self.nonlinear_solution(
                    &node_indices,
                    &voltage_source_rows,
                    dimension,
                    &state,
                    residual,
                    entries.len(),
                );
            }
        }

        Err(CircuitError::DcNewtonDidNotConverge {
            iterations: options.max_iterations,
            backward_error: residual,
        })
    }

    fn assemble_nonlinear_tangent(
        &self,
        node_indices: &BTreeMap<NodeId, usize>,
        voltage_source_rows: &BTreeMap<&str, usize>,
        state: &[f64],
    ) -> Result<MnaSystem, CircuitError> {
        let node_count = node_indices.len();
        let dimension = state.len();
        let mut coefficients = BTreeMap::<(usize, usize), f64>::new();
        let mut rhs = vec![0.0; dimension];
        for element in &self.elements {
            match element {
                Element::Resistor {
                    positive,
                    negative,
                    resistance,
                    id,
                } => {
                    let positive = node_index(positive, node_indices);
                    let negative = node_index(negative, node_indices);
                    stamp_conductance(
                        &mut coefficients,
                        positive,
                        negative,
                        1.0 / resistance.get(),
                        id,
                    )?;
                }
                Element::CurrentSource {
                    positive,
                    negative,
                    current,
                    ..
                } => {
                    if let Some(positive) = node_index(positive, node_indices) {
                        rhs[positive] -= current.get();
                    }
                    if let Some(negative) = node_index(negative, node_indices) {
                        rhs[negative] += current.get();
                    }
                }
                Element::VoltageSource {
                    positive,
                    negative,
                    voltage,
                    id,
                } => {
                    let row = voltage_source_rows[id.as_str()];
                    stamp_incidence(
                        &mut coefficients,
                        node_index(positive, node_indices),
                        row,
                        1.0,
                        id,
                    )?;
                    stamp_incidence(
                        &mut coefficients,
                        node_index(negative, node_indices),
                        row,
                        -1.0,
                        id,
                    )?;
                    rhs[row] = voltage.get();
                }
                Element::ShockleyDiode {
                    anode, cathode, id, ..
                } => {
                    let anode_index = node_index(anode, node_indices);
                    let cathode_index = node_index(cathode, node_indices);
                    let voltage = terminal_voltage_from_state(anode_index, cathode_index, state);
                    let (current, conductance) =
                        shockley_current_and_conductance(element, voltage)?;
                    let equivalent_current = current - conductance * voltage;
                    if !equivalent_current.is_finite() {
                        return Err(CircuitError::NonFiniteDiodeEvaluation(id.clone()));
                    }
                    stamp_conductance(
                        &mut coefficients,
                        anode_index,
                        cathode_index,
                        conductance,
                        id,
                    )?;
                    if let Some(anode) = anode_index {
                        rhs[anode] -= equivalent_current;
                    }
                    if let Some(cathode) = cathode_index {
                        rhs[cathode] += equivalent_current;
                    }
                }
            }
        }
        if rhs.iter().any(|value| !value.is_finite()) {
            return Err(CircuitError::NonFiniteAssembledSystem);
        }
        let entries: Vec<_> = coefficients
            .into_iter()
            .filter_map(|((row, col), value)| (value != 0.0).then_some((row, col, value)))
            .collect();
        if state.len() != node_count + voltage_source_rows.len() {
            return Err(CircuitError::NonFiniteSolution);
        }
        Ok((entries, rhs))
    }

    fn nonlinear_backward_error(
        &self,
        node_indices: &BTreeMap<NodeId, usize>,
        voltage_source_rows: &BTreeMap<&str, usize>,
        state: &[f64],
    ) -> Result<f64, CircuitError> {
        if state.iter().any(|value| !value.is_finite()) {
            return Err(CircuitError::NonFiniteSolution);
        }
        let dimension = state.len();
        let mut row_sum = vec![0.0; dimension];
        let mut row_magnitude = vec![0.0; dimension];
        let mut rhs_values = vec![0.0; dimension];

        let mut add_term = |row: usize, term: f64| -> Result<(), CircuitError> {
            row_sum[row] += term;
            row_magnitude[row] += term.abs();
            if !row_sum[row].is_finite() || !row_magnitude[row].is_finite() {
                return Err(CircuitError::NonFiniteAssembledSystem);
            }
            Ok(())
        };
        for element in &self.elements {
            match element {
                Element::Resistor {
                    positive,
                    negative,
                    resistance,
                    ..
                } => {
                    let current = terminal_voltage_from_state(
                        node_index(positive, node_indices),
                        node_index(negative, node_indices),
                        state,
                    ) / resistance.get();
                    add_branch_current(
                        node_index(positive, node_indices),
                        node_index(negative, node_indices),
                        current,
                        &mut add_term,
                    )?;
                }
                Element::CurrentSource {
                    positive,
                    negative,
                    current,
                    ..
                } => {
                    // The residual is assembled as A*x - b. A p->n current
                    // source injects -I at p and +I at n in the MNA RHS.
                    if let Some(positive) = node_index(positive, node_indices) {
                        rhs_values[positive] -= current.get();
                    }
                    if let Some(negative) = node_index(negative, node_indices) {
                        rhs_values[negative] += current.get();
                    }
                }
                Element::VoltageSource {
                    positive,
                    negative,
                    voltage,
                    id,
                } => {
                    let row = voltage_source_rows[id.as_str()];
                    add_branch_current(
                        node_index(positive, node_indices),
                        node_index(negative, node_indices),
                        state[row],
                        &mut add_term,
                    )?;
                    let positive_voltage =
                        node_voltage_index(node_index(positive, node_indices), state);
                    let negative_voltage =
                        node_voltage_index(node_index(negative, node_indices), state);
                    add_term(row, positive_voltage)?;
                    add_term(row, -negative_voltage)?;
                    rhs_values[row] = voltage.get();
                }
                Element::ShockleyDiode {
                    anode, cathode, id, ..
                } => {
                    let anode_index = node_index(anode, node_indices);
                    let cathode_index = node_index(cathode, node_indices);
                    let voltage = terminal_voltage_from_state(anode_index, cathode_index, state);
                    let (current, _) = shockley_current_and_conductance(element, voltage)?;
                    add_branch_current(anode_index, cathode_index, current, &mut add_term)
                        .map_err(|error| match error {
                            CircuitError::NonFiniteAssembledSystem => {
                                CircuitError::NonFiniteDiodeEvaluation(id.clone())
                            }
                            other => other,
                        })?;
                }
            }
        }

        let mut maximum = 0.0_f64;
        for row in 0..dimension {
            let residual = (row_sum[row] - rhs_values[row]).abs();
            let denominator = row_magnitude[row] + rhs_values[row].abs();
            if !residual.is_finite() || !denominator.is_finite() {
                return Err(CircuitError::NonFiniteAssembledSystem);
            }
            let error = if denominator == 0.0 {
                if residual == 0.0 {
                    0.0
                } else {
                    f64::INFINITY
                }
            } else {
                residual / denominator
            };
            maximum = maximum.max(error);
        }
        Ok(maximum)
    }

    fn nonlinear_solution(
        &self,
        node_indices: &BTreeMap<NodeId, usize>,
        voltage_source_rows: &BTreeMap<&str, usize>,
        dimension: usize,
        state: &[f64],
        backward_error: f64,
        nonzero_count: usize,
    ) -> Result<DcSolution, CircuitError> {
        let mut node_voltages = BTreeMap::new();
        for (node, index) in node_indices {
            node_voltages.insert(
                node.clone(),
                Volts::new(state[*index]).map_err(|_| CircuitError::NonFiniteSolution)?,
            );
        }
        let mut branch_currents = BTreeMap::new();
        for element in &self.elements {
            let current = match element {
                Element::Resistor {
                    positive,
                    negative,
                    resistance,
                    ..
                } => {
                    (node_voltage(positive, &node_voltages)
                        - node_voltage(negative, &node_voltages))
                        / resistance.get()
                }
                Element::CurrentSource { current, .. } => current.get(),
                Element::VoltageSource { .. } => state[voltage_source_rows[element.id()]],
                Element::ShockleyDiode {
                    anode, cathode, id, ..
                } => {
                    let voltage =
                        node_voltage(anode, &node_voltages) - node_voltage(cathode, &node_voltages);
                    shockley_current_and_conductance(element, voltage)
                        .map_err(|error| match error {
                            CircuitError::NonFiniteDiodeEvaluation(_) => {
                                CircuitError::NonFiniteDiodeEvaluation(id.clone())
                            }
                            other => other,
                        })?
                        .0
                }
            };
            branch_currents.insert(
                element.id().to_owned(),
                Amps::new(current).map_err(|_| CircuitError::NonFiniteSolution)?,
            );
        }
        Ok(DcSolution {
            node_voltages,
            branch_currents,
            componentwise_backward_error: backward_error,
            matrix_order: dimension,
            nonzero_count,
        })
    }

    fn validate_element(
        &self,
        id: &str,
        positive: &NodeId,
        negative: &NodeId,
    ) -> Result<(), CircuitError> {
        if id.is_empty() || id.trim() != id || id.bytes().any(|byte| byte.is_ascii_whitespace()) {
            return Err(CircuitError::InvalidElementId(id.to_owned()));
        }
        if self.element_ids.contains(id) {
            return Err(CircuitError::DuplicateElement(id.to_owned()));
        }
        for node in [positive, negative] {
            if let NodeId::Named(_) = node {
                if !self.nodes.contains(node) {
                    return Err(CircuitError::UnknownNode(node.clone()));
                }
            }
        }
        if positive == negative {
            return Err(CircuitError::SameTerminalNodes {
                element: id.to_owned(),
                node: positive.clone(),
            });
        }
        Ok(())
    }

    fn insert_element(&mut self, id: &str, element: Element) {
        self.element_ids.insert(id.to_owned());
        self.elements.push(element);
    }

    fn validate_ground_reference(&self) -> Result<(), CircuitError> {
        if self.elements.iter().any(|element| {
            let (positive, negative) = element.terminals();
            positive == &NodeId::Ground || negative == &NodeId::Ground
        }) {
            Ok(())
        } else {
            Err(CircuitError::MissingGroundReference)
        }
    }

    fn validate_floating_nodes(&self) -> Result<(), CircuitError> {
        let nodes: Vec<&NodeId> = self.nodes.iter().collect();
        let ground_index = nodes.len();
        let mut sets = DisjointSets::new(nodes.len() + 1);
        let indices: BTreeMap<&NodeId, usize> = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (*node, index))
            .collect();
        for element in &self.elements {
            if matches!(
                element,
                Element::Resistor { .. }
                    | Element::VoltageSource { .. }
                    | Element::ShockleyDiode { .. }
            ) {
                let (positive, negative) = element.terminals();
                let p = terminal_index(positive, &indices, ground_index);
                let n = terminal_index(negative, &indices, ground_index);
                sets.union(p, n);
            }
        }
        let ground_root = sets.find(ground_index);
        let mut floating = Vec::new();
        for (index, node) in nodes.iter().enumerate() {
            if sets.find(index) != ground_root {
                floating.push((*node).clone());
            }
        }
        if floating.is_empty() {
            Ok(())
        } else {
            Err(CircuitError::FloatingNodes(floating))
        }
    }

    fn validate_voltage_source_constraints(&self) -> Result<(), CircuitError> {
        let nodes: Vec<&NodeId> = self.nodes.iter().collect();
        let ground_index = nodes.len();
        let indices: BTreeMap<&NodeId, usize> = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (*node, index))
            .collect();
        let mut sets = WeightedDisjointSets::new(nodes.len() + 1);
        for element in &self.elements {
            if let Element::VoltageSource {
                positive,
                negative,
                voltage,
                id,
            } = element
            {
                let p = terminal_index(positive, &indices, ground_index);
                let n = terminal_index(negative, &indices, ground_index);
                match sets.impose_difference(p, n, voltage.get()) {
                    VoltageConstraintResult::Merged => {}
                    VoltageConstraintResult::Redundant => {
                        return Err(CircuitError::RedundantVoltageConstraint(id.clone()));
                    }
                    VoltageConstraintResult::Inconsistent(residual_volts) => {
                        return Err(CircuitError::InconsistentVoltageConstraints {
                            element: id.clone(),
                            residual_volts,
                        });
                    }
                    VoltageConstraintResult::NonFinite => {
                        return Err(CircuitError::NonFiniteVoltageConstraint(id.clone()));
                    }
                }
            }
        }
        Ok(())
    }
}

/// Result of a successful DC MNA solve.
#[derive(Clone, Debug, PartialEq)]
pub struct DcSolution {
    node_voltages: BTreeMap<NodeId, Volts>,
    branch_currents: BTreeMap<String, Amps>,
    componentwise_backward_error: f64,
    matrix_order: usize,
    nonzero_count: usize,
}

impl DcSolution {
    /// Returns a solved node potential. Ground is always exactly zero volts.
    pub fn node_voltage(&self, node: &NodeId) -> Option<Volts> {
        if *node == NodeId::Ground {
            Some(Volts::ZERO)
        } else {
            self.node_voltages.get(node).copied()
        }
    }

    /// Returns a branch current, positive from the element's positive terminal
    /// to its negative terminal.
    pub fn branch_current(&self, element_id: &str) -> Option<Amps> {
        self.branch_currents.get(element_id).copied()
    }

    /// Maximum componentwise backward error of the original DC equations.
    ///
    /// For linear circuits this is
    /// `max_i |b_i - (Ax)_i| / (|b_i| + Σ_j |A_ij x_j|)`. When a Shockley diode
    /// is present, the residual reevaluates its nonlinear branch current at the
    /// solved voltage instead of measuring only the final tangent system. The
    /// result is dimensionless and does not by itself guarantee a small
    /// solution error for an ill-conditioned system.
    pub const fn componentwise_backward_error(&self) -> f64 {
        self.componentwise_backward_error
    }

    /// Number of non-ground node-voltage and ideal voltage-source current unknowns.
    pub const fn matrix_order(&self) -> usize {
        self.matrix_order
    }

    /// Number of nonzero coefficients in the assembled sparse matrix.
    pub const fn nonzero_count(&self) -> usize {
        self.nonzero_count
    }
}

/// Invalid input, singular topology, or numerical failure from a DC solve.
#[derive(Clone, Debug, PartialEq)]
pub enum CircuitError {
    InvalidNodeName(String),
    DuplicateNode(NodeId),
    UnknownNode(NodeId),
    InvalidElementId(String),
    DuplicateElement(String),
    SameTerminalNodes {
        element: String,
        node: NodeId,
    },
    InvalidResistance {
        element: String,
        ohms: f64,
    },
    InvalidConductance {
        element: String,
        siemens: f64,
    },
    InvalidDiodeParameter {
        element: String,
        parameter: &'static str,
        value: f64,
    },
    NonFiniteSource {
        element: String,
        value: f64,
    },
    MissingGroundReference,
    FloatingNodes(Vec<NodeId>),
    RedundantVoltageConstraint(String),
    InconsistentVoltageConstraints {
        element: String,
        residual_volts: f64,
    },
    NonFiniteVoltageConstraint(String),
    /// Faer's symbolic analysis could not find a pivot in the matrix sparsity pattern.
    /// This is a structural-pattern diagnostic, not an estimate of numerical rank.
    StructurallySingular {
        pivot: usize,
    },
    NonFiniteAssembledSystem,
    NonFiniteSolution,
    SparseBackendFailure(String),
    InvalidDcNewtonOptions(&'static str),
    DiodeCurrentOutOfRange {
        element: String,
        log_current: f64,
    },
    DiodeConductanceOutOfRange {
        element: String,
        log_conductance: f64,
    },
    NonFiniteDiodeEvaluation(String),
    DcNewtonDidNotConverge {
        iterations: usize,
        backward_error: f64,
    },
    DcNewtonLineSearchFailed {
        iteration: usize,
        backward_error: f64,
    },
    UnexpectedNonlinearElement(String),
    BackwardErrorTooLarge {
        value: f64,
        tolerance: f64,
    },
}

impl fmt::Display for CircuitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNodeName(name) => write!(f, "invalid node name {name:?}"),
            Self::DuplicateNode(node) => write!(f, "node {node} was declared more than once"),
            Self::UnknownNode(node) => write!(f, "node {node} has not been declared"),
            Self::InvalidElementId(id) => write!(f, "invalid element identifier {id:?}"),
            Self::DuplicateElement(id) => write!(f, "element identifier {id:?} is duplicated"),
            Self::SameTerminalNodes { element, node } => {
                write!(
                    f,
                    "element {element:?} has identical terminals at node {node}"
                )
            }
            Self::InvalidResistance { element, ohms } => write!(
                f,
                "resistor {element:?} requires finite positive resistance, got {ohms} Ω"
            ),
            Self::InvalidConductance { element, siemens } => write!(
                f,
                "resistor {element:?} produced non-finite conductance {siemens} S"
            ),
            Self::InvalidDiodeParameter {
                element,
                parameter,
                value,
            } => write!(
                f,
                "diode {element:?} requires finite positive {parameter}, got {value}"
            ),
            Self::NonFiniteSource { element, value } => {
                write!(f, "source {element:?} has non-finite value {value}")
            }
            Self::MissingGroundReference => {
                f.write_str("the circuit has no element terminal connected to ground")
            }
            Self::FloatingNodes(nodes) => {
                write!(f, "floating nodes are not referenced to ground: {nodes:?}")
            }
            Self::RedundantVoltageConstraint(id) => write!(
                f,
                "ideal voltage source {id:?} closes a consistent but redundant voltage-constraint loop"
            ),
            Self::InconsistentVoltageConstraints { element, residual_volts } => write!(
                f,
                "ideal voltage source {element:?} closes an inconsistent voltage-constraint loop (residual {residual_volts:e} V)"
            ),
            Self::NonFiniteVoltageConstraint(element) => write!(
                f,
                "ideal voltage source {element:?} caused non-finite voltage-constraint arithmetic"
            ),
            Self::StructurallySingular { pivot } => write!(
                f,
                "the sparse MNA matrix pattern has no structural pivot at zero-based index {pivot}"
            ),
            Self::NonFiniteAssembledSystem => {
                f.write_str("assembled MNA system contains non-finite values")
            }
            Self::NonFiniteSolution => f.write_str("the MNA solve produced a non-finite solution"),
            Self::SparseBackendFailure(message) => write!(f, "sparse LU backend failed: {message}"),
            Self::InvalidDcNewtonOptions(parameter) => {
                write!(f, "invalid DC Newton option {parameter}")
            }
            Self::DiodeCurrentOutOfRange {
                element,
                log_current,
            } => write!(
                f,
                "Shockley diode {element:?} forward current is outside finite f64 range (log magnitude {log_current:e})"
            ),
            Self::DiodeConductanceOutOfRange {
                element,
                log_conductance,
            } => write!(
                f,
                "Shockley diode {element:?} differential conductance is outside finite f64 range (log magnitude {log_conductance:e})"
            ),
            Self::NonFiniteDiodeEvaluation(element) => write!(
                f,
                "Shockley diode {element:?} produced non-finite current or conductance"
            ),
            Self::DcNewtonDidNotConverge {
                iterations,
                backward_error,
            } => write!(
                f,
                "DC Newton solve did not converge after {iterations} iterations (componentwise residual {backward_error:e})"
            ),
            Self::DcNewtonLineSearchFailed {
                iteration,
                backward_error,
            } => write!(
                f,
                "DC Newton line search failed at iteration {iteration} (componentwise residual {backward_error:e})"
            ),
            Self::UnexpectedNonlinearElement(element) => write!(
                f,
                "nonlinear element {element:?} reached the linear-only DC assembly"
            ),
            Self::BackwardErrorTooLarge { value, tolerance } => write!(
                f,
                "componentwise MNA backward error {value:e} exceeds tolerance {tolerance:e}"
            ),
        }
    }
}

impl std::error::Error for CircuitError {}

#[derive(Clone, Debug)]
enum Element {
    Resistor {
        id: String,
        positive: NodeId,
        negative: NodeId,
        resistance: Ohms,
    },
    VoltageSource {
        id: String,
        positive: NodeId,
        negative: NodeId,
        voltage: Volts,
    },
    CurrentSource {
        id: String,
        positive: NodeId,
        negative: NodeId,
        current: Amps,
    },
    ShockleyDiode {
        id: String,
        anode: NodeId,
        cathode: NodeId,
        saturation_current: Amps,
        emission_coefficient: f64,
        temperature: Kelvins,
    },
}

impl Element {
    fn id(&self) -> &str {
        match self {
            Self::Resistor { id, .. }
            | Self::VoltageSource { id, .. }
            | Self::CurrentSource { id, .. }
            | Self::ShockleyDiode { id, .. } => id,
        }
    }

    fn terminals(&self) -> (&NodeId, &NodeId) {
        match self {
            Self::Resistor {
                positive, negative, ..
            }
            | Self::VoltageSource {
                positive, negative, ..
            }
            | Self::CurrentSource {
                positive, negative, ..
            } => (positive, negative),
            Self::ShockleyDiode { anode, cathode, .. } => (anode, cathode),
        }
    }
}

fn node_index(node: &NodeId, indices: &BTreeMap<NodeId, usize>) -> Option<usize> {
    match node {
        NodeId::Ground => None,
        NodeId::Named(_) => indices.get(node).copied(),
    }
}

fn node_voltage(node: &NodeId, voltages: &BTreeMap<NodeId, Volts>) -> f64 {
    match node {
        NodeId::Ground => 0.0,
        NodeId::Named(_) => voltages.get(node).map_or(f64::NAN, |value| value.get()),
    }
}

fn stamp_conductance(
    coefficients: &mut BTreeMap<(usize, usize), f64>,
    positive: Option<usize>,
    negative: Option<usize>,
    conductance: f64,
    element: &str,
) -> Result<(), CircuitError> {
    if let Some(p) = positive {
        add_coefficient(coefficients, p, p, conductance, element)?;
    }
    if let Some(n) = negative {
        add_coefficient(coefficients, n, n, conductance, element)?;
    }
    if let (Some(p), Some(n)) = (positive, negative) {
        add_coefficient(coefficients, p, n, -conductance, element)?;
        add_coefficient(coefficients, n, p, -conductance, element)?;
    }
    Ok(())
}

fn stamp_incidence(
    coefficients: &mut BTreeMap<(usize, usize), f64>,
    node: Option<usize>,
    branch: usize,
    value: f64,
    element: &str,
) -> Result<(), CircuitError> {
    if let Some(node) = node {
        add_coefficient(coefficients, node, branch, value, element)?;
        add_coefficient(coefficients, branch, node, value, element)?;
    }
    Ok(())
}

fn add_coefficient(
    coefficients: &mut BTreeMap<(usize, usize), f64>,
    row: usize,
    col: usize,
    value: f64,
    element: &str,
) -> Result<(), CircuitError> {
    let entry = coefficients.entry((row, col)).or_default();
    *entry += value;
    if !entry.is_finite() {
        return Err(CircuitError::NonFiniteAssembledSystem);
    }
    if !value.is_finite() {
        return Err(CircuitError::InvalidConductance {
            element: element.to_owned(),
            siemens: value,
        });
    }
    Ok(())
}

fn node_voltage_index(node: Option<usize>, state: &[f64]) -> f64 {
    node.map_or(0.0, |index| state[index])
}

fn terminal_voltage_from_state(
    positive: Option<usize>,
    negative: Option<usize>,
    state: &[f64],
) -> f64 {
    node_voltage_index(positive, state) - node_voltage_index(negative, state)
}

fn add_branch_current(
    positive: Option<usize>,
    negative: Option<usize>,
    current: f64,
    add_term: &mut impl FnMut(usize, f64) -> Result<(), CircuitError>,
) -> Result<(), CircuitError> {
    if !current.is_finite() {
        return Err(CircuitError::NonFiniteAssembledSystem);
    }
    if let Some(positive) = positive {
        add_term(positive, current)?;
    }
    if let Some(negative) = negative {
        add_term(negative, -current)?;
    }
    Ok(())
}

/// Returns the ideal Shockley branch current and its differential conductance.
/// The law is evaluated without exponential limiting or gmin conductance.
fn shockley_current_and_conductance(
    element: &Element,
    diode_voltage: f64,
) -> Result<(f64, f64), CircuitError> {
    let Element::ShockleyDiode {
        id,
        saturation_current,
        emission_coefficient,
        temperature,
        ..
    } = element
    else {
        return Err(CircuitError::UnexpectedNonlinearElement(
            element.id().to_owned(),
        ));
    };
    if !diode_voltage.is_finite() {
        return Err(CircuitError::NonFiniteDiodeEvaluation(id.clone()));
    }
    let thermal_voltage = BOLTZMANN_OVER_ELEMENTARY_CHARGE_V_PER_K * temperature.get();
    let emission_voltage = emission_coefficient * thermal_voltage;
    if !emission_voltage.is_finite() || emission_voltage <= 0.0 {
        return Err(CircuitError::NonFiniteDiodeEvaluation(id.clone()));
    }
    let exponent = diode_voltage / emission_voltage;
    if !exponent.is_finite() {
        return Err(CircuitError::NonFiniteDiodeEvaluation(id.clone()));
    }
    let saturation = saturation_current.get();
    let current = if exponent > 50.0 {
        // For large positive arguments, compute Is*(exp(x)-1) in log space so
        // exp(x) need not fit in f64 when the product still does.
        let log_current = saturation.ln() + exponent + (-(-exponent).exp()).ln_1p();
        if !log_current.is_finite() || log_current > f64::MAX.ln() {
            return Err(CircuitError::DiodeCurrentOutOfRange {
                element: id.clone(),
                log_current,
            });
        }
        log_current.exp()
    } else {
        saturation * exponent.exp_m1()
    };
    if !current.is_finite() {
        return Err(CircuitError::DiodeCurrentOutOfRange {
            element: id.clone(),
            log_current: saturation.ln() + exponent.exp_m1().abs().ln(),
        });
    }
    let log_conductance = saturation.ln() - emission_voltage.ln() + exponent;
    if !log_conductance.is_finite() || log_conductance > f64::MAX.ln() {
        return Err(CircuitError::DiodeConductanceOutOfRange {
            element: id.clone(),
            log_conductance,
        });
    }
    // A zero here is the correctly rounded f64 result only when the exact
    // derivative lies below the representable subnormal range. The current
    // law remains evaluated independently in `expm1`, so KCL does not replace
    // reverse saturation current with this tangent approximation.
    let conductance = log_conductance.exp();
    if !conductance.is_finite() {
        return Err(CircuitError::NonFiniteDiodeEvaluation(id.clone()));
    }
    Ok((current, conductance))
}

/// Thin private boundary around faer's sparse LU backend; the input and output
/// use crate-owned COO/RHS data so another backend can be compared later.
fn solve_sparse_lu(
    dimension: usize,
    entries: &[(usize, usize, f64)],
    rhs: &[f64],
) -> Result<Vec<f64>, CircuitError> {
    let triplets: Vec<Triplet<usize, usize, f64>> = entries
        .iter()
        .map(|&(row, col, val)| Triplet::new(row, col, val))
        .collect();
    let matrix = SparseColMat::<usize, f64>::try_new_from_triplets(dimension, dimension, &triplets)
        .map_err(|error| CircuitError::SparseBackendFailure(error.to_string()))?;
    let factorization = matrix.sp_lu().map_err(|error| match error {
        faer::sparse::linalg::LuError::SymbolicSingular { index } => {
            CircuitError::StructurallySingular { pivot: index }
        }
        faer::sparse::linalg::LuError::Generic(error) => {
            CircuitError::SparseBackendFailure(error.to_string())
        }
    })?;
    let right_hand_side = Col::from_fn(dimension, |index| rhs[index]);
    let solution = factorization.solve(&right_hand_side);
    let solution: Vec<f64> = (0..dimension).map(|index| solution[index]).collect();
    if solution.iter().any(|value| !value.is_finite()) {
        return Err(CircuitError::NonFiniteSolution);
    }
    Ok(solution)
}

fn componentwise_backward_error(
    dimension: usize,
    entries: &[(usize, usize, f64)],
    rhs: &[f64],
    solution: &[f64],
) -> f64 {
    if dimension == 0 {
        return 0.0;
    }
    let mut product = vec![0.0; dimension];
    let mut row_product_magnitudes = vec![0.0; dimension];
    for &(row, col, value) in entries {
        let term = value * solution[col];
        if !term.is_finite() {
            return f64::INFINITY;
        }
        product[row] += term;
        row_product_magnitudes[row] += term.abs();
        if !product[row].is_finite() || !row_product_magnitudes[row].is_finite() {
            return f64::INFINITY;
        }
    }
    let mut maximum = 0.0_f64;
    for row in 0..dimension {
        let row_rhs = rhs[row].abs();
        let residual = (rhs[row] - product[row]).abs();
        let denominator = row_rhs + row_product_magnitudes[row];
        if !residual.is_finite() || !denominator.is_finite() {
            return f64::INFINITY;
        }
        let error = if denominator == 0.0 {
            if residual == 0.0 {
                0.0
            } else {
                f64::INFINITY
            }
        } else {
            residual / denominator
        };
        maximum = maximum.max(error);
    }
    maximum
}

fn terminal_index(node: &NodeId, indices: &BTreeMap<&NodeId, usize>, ground_index: usize) -> usize {
    match node {
        NodeId::Ground => ground_index,
        NodeId::Named(_) => indices[node],
    }
}

#[derive(Debug)]
struct DisjointSets {
    parent: Vec<usize>,
    rank: Vec<u8>,
}

impl DisjointSets {
    fn new(count: usize) -> Self {
        Self {
            parent: (0..count).collect(),
            rank: vec![0; count],
        }
    }

    fn find(&mut self, item: usize) -> usize {
        if self.parent[item] != item {
            self.parent[item] = self.find(self.parent[item]);
        }
        self.parent[item]
    }

    fn union(&mut self, left: usize, right: usize) -> bool {
        let mut left_root = self.find(left);
        let mut right_root = self.find(right);
        if left_root == right_root {
            return false;
        }
        if self.rank[left_root] < self.rank[right_root] {
            std::mem::swap(&mut left_root, &mut right_root);
        }
        self.parent[right_root] = left_root;
        if self.rank[left_root] == self.rank[right_root] {
            self.rank[left_root] += 1;
        }
        true
    }
}

#[derive(Debug)]
struct WeightedDisjointSets {
    parent: Vec<usize>,
    rank: Vec<u8>,
    /// `V(item) - V(parent[item])`, in volts.
    potential_to_parent: Vec<f64>,
}

enum VoltageConstraintResult {
    Merged,
    Redundant,
    Inconsistent(f64),
    NonFinite,
}

impl WeightedDisjointSets {
    fn new(count: usize) -> Self {
        Self {
            parent: (0..count).collect(),
            rank: vec![0; count],
            potential_to_parent: vec![0.0; count],
        }
    }

    /// Adds the relation `V(left) - V(right) = difference` or classifies its
    /// cycle residual. Path weights remain SI volts.
    fn impose_difference(
        &mut self,
        left: usize,
        right: usize,
        difference: f64,
    ) -> VoltageConstraintResult {
        if !difference.is_finite() {
            return VoltageConstraintResult::NonFinite;
        }
        let Some((left_root, left_offset)) = self.find(left) else {
            return VoltageConstraintResult::NonFinite;
        };
        let Some((right_root, right_offset)) = self.find(right) else {
            return VoltageConstraintResult::NonFinite;
        };
        if left_root == right_root {
            let residual = left_offset - right_offset - difference;
            if !residual.is_finite() {
                return VoltageConstraintResult::NonFinite;
            }
            let tolerance = 64.0
                * f64::EPSILON
                * 1.0_f64
                    .max(difference.abs())
                    .max(left_offset.abs())
                    .max(right_offset.abs());
            if residual.abs() <= tolerance {
                VoltageConstraintResult::Redundant
            } else {
                VoltageConstraintResult::Inconsistent(residual)
            }
        } else if self.rank[left_root] < self.rank[right_root] {
            let potential = difference - left_offset + right_offset;
            if !potential.is_finite() {
                return VoltageConstraintResult::NonFinite;
            }
            self.parent[left_root] = right_root;
            self.potential_to_parent[left_root] = potential;
            VoltageConstraintResult::Merged
        } else {
            let potential = -difference + left_offset - right_offset;
            if !potential.is_finite() {
                return VoltageConstraintResult::NonFinite;
            }
            self.parent[right_root] = left_root;
            self.potential_to_parent[right_root] = potential;
            if self.rank[left_root] == self.rank[right_root] {
                self.rank[left_root] += 1;
            }
            VoltageConstraintResult::Merged
        }
    }

    fn find(&mut self, item: usize) -> Option<(usize, f64)> {
        let parent = self.parent[item];
        if parent == item {
            return Some((item, 0.0));
        }
        let edge_potential = self.potential_to_parent[item];
        let (root, parent_potential) = self.find(parent)?;
        let potential = edge_potential + parent_potential;
        if !potential.is_finite() {
            return None;
        }
        self.parent[item] = root;
        self.potential_to_parent[item] = potential;
        Some((root, potential))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volts(value: f64) -> Volts {
        Volts::new(value).unwrap()
    }

    fn amps(value: f64) -> Amps {
        Amps::new(value).unwrap()
    }

    fn ohms(value: f64) -> Ohms {
        Ohms::new(value).unwrap()
    }

    fn kelvins(value: f64) -> Kelvins {
        Kelvins::new(value).unwrap()
    }

    fn close(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "actual {actual:.16e}, expected {expected:.16e}, tolerance {tolerance:.2e}"
        );
    }

    fn synthetic_series_diode() -> (Circuit, NodeId, f64, f64, f64, f64) {
        let supply_voltage = 0.7;
        let resistance = 1_000.0;
        let saturation_current = 1.0e-12;
        let emission_coefficient = 1.0;
        let temperature_k = 300.0;
        let mut circuit = Circuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let diode_node = circuit.add_node("diode").unwrap();
        circuit
            .add_voltage_source(
                "V1",
                supply.clone(),
                NodeId::ground(),
                volts(supply_voltage),
            )
            .unwrap();
        circuit
            .add_resistor("R1", supply, diode_node.clone(), ohms(resistance))
            .unwrap();
        circuit
            .add_shockley_diode(
                "D1",
                diode_node.clone(),
                NodeId::ground(),
                amps(saturation_current),
                emission_coefficient,
                kelvins(temperature_k),
            )
            .unwrap();
        (
            circuit,
            diode_node,
            supply_voltage,
            resistance,
            saturation_current,
            temperature_k,
        )
    }

    fn bisect_series_diode_voltage(
        supply_voltage: f64,
        resistance: f64,
        saturation_current: f64,
        emission_coefficient: f64,
        temperature_k: f64,
    ) -> f64 {
        // Independent scalar reference for KCL in the series circuit:
        // (Vs - Vd)/R = Is * expm1(Vd/(n*k*T/q)). The test uses bisection,
        // not the circuit Newton implementation.
        let thermal_voltage = 8.617_333_262_145_179e-5 * temperature_k;
        let residual = |voltage: f64| {
            saturation_current * (voltage / (emission_coefficient * thermal_voltage)).exp_m1()
                - (supply_voltage - voltage) / resistance
        };
        let mut lower = 0.0;
        let mut upper = supply_voltage;
        assert!(residual(lower) < 0.0 && residual(upper) > 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if residual(midpoint) > 0.0 {
                upper = midpoint;
            } else {
                lower = midpoint;
            }
        }
        lower + 0.5 * (upper - lower)
    }

    #[test]
    fn solves_fixed_temperature_shockley_diode_against_independent_bisection() {
        // Synthetic moderate-forward-bias fixture, not a calibrated part:
        // Is=1 pA at 300 K, n=1, 1 kΩ and a 0.7 V ideal supply. The model
        // excludes breakdown, stored charge, series resistance and self-heating.
        let (circuit, diode_node, supply, resistance, saturation, temperature) =
            synthetic_series_diode();
        let expected_voltage =
            bisect_series_diode_voltage(supply, resistance, saturation, 1.0, temperature);
        let expected_current = (supply - expected_voltage) / resistance;

        let result = circuit.solve_dc().unwrap();
        close(
            result.node_voltage(&diode_node).unwrap().get(),
            expected_voltage,
            2.0e-12,
        );
        close(
            result.branch_current("D1").unwrap().get(),
            expected_current,
            2.0e-15,
        );
        close(
            result.branch_current("R1").unwrap().get(),
            expected_current,
            2.0e-15,
        );
        close(
            result.branch_current("V1").unwrap().get(),
            -expected_current,
            2.0e-15,
        );
        assert!(result.componentwise_backward_error() <= 1.0e-12);
        assert_eq!(result.matrix_order(), 3);
    }

    #[test]
    fn shockley_diode_supports_zero_and_reverse_bias_without_breakdown() {
        let mut zero = Circuit::new();
        let node = zero.add_node("zero").unwrap();
        zero.add_voltage_source("V0", node.clone(), NodeId::ground(), volts(0.0))
            .unwrap();
        zero.add_shockley_diode(
            "D0",
            node.clone(),
            NodeId::ground(),
            amps(1.0e-12),
            1.0,
            kelvins(300.0),
        )
        .unwrap();
        let zero_result = zero.solve_dc().unwrap();
        assert_eq!(zero_result.node_voltage(&node).unwrap().get(), 0.0);
        assert_eq!(zero_result.branch_current("D0").unwrap().get(), 0.0);

        let supply = 0.7;
        let mut reverse = Circuit::new();
        let source = reverse.add_node("source").unwrap();
        let cathode = reverse.add_node("cathode").unwrap();
        reverse
            .add_voltage_source("V1", source.clone(), NodeId::ground(), volts(supply))
            .unwrap();
        reverse
            .add_resistor("R1", source, cathode.clone(), ohms(1_000.0))
            .unwrap();
        reverse
            .add_shockley_diode(
                "D1",
                NodeId::ground(),
                cathode.clone(),
                amps(1.0e-6),
                1.0,
                kelvins(300.0),
            )
            .unwrap();
        let reverse_result = reverse.solve_dc().unwrap();
        close(
            reverse_result.node_voltage(&cathode).unwrap().get(),
            supply - 1.0e-3,
            2.0e-12,
        );
        close(
            reverse_result.branch_current("D1").unwrap().get(),
            -1.0e-6,
            3.0e-18,
        );

        let diode = Element::ShockleyDiode {
            id: "Dfar".into(),
            anode: NodeId::ground(),
            cathode: NodeId::ground(),
            saturation_current: amps(1.0e-12),
            emission_coefficient: 1.0,
            temperature: kelvins(300.0),
        };
        let (reverse_current, underflowed_tangent) =
            shockley_current_and_conductance(&diode, -48.0).unwrap();
        assert_eq!(reverse_current, -1.0e-12);
        // At this bias the exact positive derivative is below the smallest
        // representable f64; the full nonlinear current remains available.
        assert_eq!(underflowed_tangent, 0.0);
    }

    #[test]
    fn shockley_diode_respects_current_source_rhs_and_branch_signs() {
        // A 1 mA source directed from ground into the anode must create
        // positive anode-to-cathode diode current.
        let mut circuit = Circuit::new();
        let node = circuit.add_node("anode").unwrap();
        circuit
            .add_current_source("I1", NodeId::ground(), node.clone(), amps(1.0e-3))
            .unwrap();
        circuit
            .add_shockley_diode(
                "D1",
                node.clone(),
                NodeId::ground(),
                amps(1.0e-12),
                1.0,
                kelvins(300.0),
            )
            .unwrap();

        let thermal_voltage = BOLTZMANN_OVER_ELEMENTARY_CHARGE_V_PER_K * 300.0;
        let expected_voltage = thermal_voltage * (1.0_f64 + 1.0e-3 / 1.0e-12).ln();
        let result = circuit.solve_dc().unwrap();
        close(
            result.node_voltage(&node).unwrap().get(),
            expected_voltage,
            2.0e-12,
        );
        close(result.branch_current("D1").unwrap().get(), 1.0e-3, 2.0e-15);
        close(result.branch_current("I1").unwrap().get(), 1.0e-3, 0.0);
    }

    #[test]
    fn validates_diode_domains_and_reports_bounded_newton_failure() {
        let mut circuit = Circuit::new();
        let node = circuit.add_node("n").unwrap();
        assert!(matches!(
            circuit.add_shockley_diode(
                "D0",
                node.clone(),
                NodeId::ground(),
                amps(0.0),
                1.0,
                kelvins(300.0),
            ),
            Err(CircuitError::InvalidDiodeParameter {
                parameter: "saturation current",
                ..
            })
        ));
        assert!(matches!(
            circuit.add_shockley_diode(
                "D0",
                node.clone(),
                NodeId::ground(),
                amps(1.0e-12),
                f64::NAN,
                kelvins(300.0),
            ),
            Err(CircuitError::InvalidDiodeParameter {
                parameter: "emission coefficient",
                ..
            })
        ));
        assert!(matches!(
            circuit.add_shockley_diode(
                "D0",
                node.clone(),
                NodeId::ground(),
                amps(1.0e-12),
                1.0,
                kelvins(0.0),
            ),
            Err(CircuitError::InvalidDiodeParameter {
                parameter: "absolute temperature",
                ..
            })
        ));

        let (limited_circuit, _, _, _, _, _) = synthetic_series_diode();
        let limited = DcNewtonOptions {
            max_iterations: 1,
            ..DcNewtonOptions::default()
        };
        assert!(matches!(
            limited_circuit.solve_dc_with_options(limited),
            Err(CircuitError::DcNewtonDidNotConverge { iterations: 1, .. })
        ));

        let mut overrange = Circuit::new();
        let source = overrange.add_node("source").unwrap();
        let anode = overrange.add_node("anode").unwrap();
        overrange
            .add_voltage_source("V1", source.clone(), NodeId::ground(), volts(1_000.0))
            .unwrap();
        overrange
            .add_resistor("R1", source, anode.clone(), ohms(1_000.0))
            .unwrap();
        overrange
            .add_shockley_diode(
                "D1",
                anode,
                NodeId::ground(),
                amps(1.0e-12),
                1.0,
                kelvins(300.0),
            )
            .unwrap();
        let overrange_options = DcNewtonOptions {
            maximum_voltage_step: volts(1_000.0),
            max_backtracking_steps: 1,
            ..DcNewtonOptions::default()
        };
        assert!(matches!(
            overrange.solve_dc_with_options(overrange_options),
            Err(CircuitError::DiodeCurrentOutOfRange { .. })
        ));
    }

    #[test]
    fn solves_resistor_divider_and_voltage_source_current_sign() {
        // 12 V source, 1 kΩ upper resistor, 2 kΩ lower resistor.
        // Vout = 12 * 2/(1+2) = 8 V; loop current = 12/3000 = 4 mA.
        // Source branch current is -4 mA because its positive reference is
        // from the source's + terminal into its - terminal.
        let mut circuit = Circuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let output = circuit.add_node("output").unwrap();
        circuit
            .add_voltage_source("V1", supply.clone(), NodeId::ground(), volts(12.0))
            .unwrap();
        circuit
            .add_resistor("R1", supply, output.clone(), ohms(1_000.0))
            .unwrap();
        circuit
            .add_resistor("R2", output.clone(), NodeId::ground(), ohms(2_000.0))
            .unwrap();

        let result = circuit.solve_dc().unwrap();
        close(result.node_voltage(&output).unwrap().get(), 8.0, 1.0e-12);
        close(result.branch_current("R1").unwrap().get(), 0.004, 1.0e-15);
        close(result.branch_current("R2").unwrap().get(), 0.004, 1.0e-15);
        close(result.branch_current("V1").unwrap().get(), -0.004, 1.0e-15);
        assert!(result.componentwise_backward_error() <= MAX_COMPONENTWISE_BACKWARD_ERROR);
    }

    #[test]
    fn solves_series_voltage_sources_with_declared_polarity() {
        // Series source constraints give Vmid = 5 V and Vout = 12 V.
        // A 1 kΩ load draws 12 mA, supplied by the second source; the source
        // current references both point from + to -, so both report -12 mA.
        let mut circuit = Circuit::new();
        let mid = circuit.add_node("mid").unwrap();
        let out = circuit.add_node("out").unwrap();
        circuit
            .add_voltage_source("Vlow", mid.clone(), NodeId::ground(), volts(5.0))
            .unwrap();
        circuit
            .add_voltage_source("Vhigh", out.clone(), mid.clone(), volts(7.0))
            .unwrap();
        circuit
            .add_resistor("Rload", out.clone(), NodeId::ground(), ohms(1_000.0))
            .unwrap();

        let result = circuit.solve_dc().unwrap();
        close(result.node_voltage(&mid).unwrap().get(), 5.0, 1.0e-12);
        close(result.node_voltage(&out).unwrap().get(), 12.0, 1.0e-12);
        close(
            result.branch_current("Rload").unwrap().get(),
            0.012,
            1.0e-15,
        );
        close(
            result.branch_current("Vhigh").unwrap().get(),
            -0.012,
            1.0e-15,
        );
        close(
            result.branch_current("Vlow").unwrap().get(),
            -0.012,
            1.0e-15,
        );
    }

    #[test]
    fn solves_current_source_with_source_direction_as_positive() {
        // A 2 A source directed from node to ground in parallel with 4 Ω
        // requires V = -I R = -8 V; the resistor reference current is -2 A.
        let mut circuit = Circuit::new();
        let node = circuit.add_node("n").unwrap();
        circuit
            .add_current_source("I1", node.clone(), NodeId::ground(), amps(2.0))
            .unwrap();
        circuit
            .add_resistor("R1", node.clone(), NodeId::ground(), ohms(4.0))
            .unwrap();

        let result = circuit.solve_dc().unwrap();
        close(result.node_voltage(&node).unwrap().get(), -8.0, 1.0e-12);
        close(result.branch_current("I1").unwrap().get(), 2.0, 0.0);
        close(result.branch_current("R1").unwrap().get(), -2.0, 1.0e-15);
    }

    #[test]
    fn diagnoses_missing_ground_and_floating_nodes() {
        let mut unreferenced = Circuit::new();
        let a = unreferenced.add_node("a").unwrap();
        let b = unreferenced.add_node("b").unwrap();
        unreferenced.add_resistor("R1", a, b, ohms(10.0)).unwrap();
        assert_eq!(
            unreferenced.solve_dc(),
            Err(CircuitError::MissingGroundReference)
        );

        let mut floating = Circuit::new();
        let anchored = floating.add_node("anchored").unwrap();
        let c = floating.add_node("c").unwrap();
        let d = floating.add_node("d").unwrap();
        floating
            .add_resistor("Rground", anchored.clone(), NodeId::ground(), ohms(1.0))
            .unwrap();
        floating
            .add_resistor("Rfloat", c.clone(), d.clone(), ohms(1.0))
            .unwrap();
        assert_eq!(
            floating.solve_dc(),
            Err(CircuitError::FloatingNodes(vec![c, d]))
        );
    }

    #[test]
    fn diagnoses_redundant_voltage_constraints() {
        let mut circuit = Circuit::new();
        let a = circuit.add_node("a").unwrap();
        circuit
            .add_voltage_source("V1", a.clone(), NodeId::ground(), volts(5.0))
            .unwrap();
        circuit
            .add_voltage_source("V2", a.clone(), NodeId::ground(), volts(5.0))
            .unwrap();
        assert_eq!(
            circuit.solve_dc(),
            Err(CircuitError::RedundantVoltageConstraint("V2".into()))
        );
    }

    #[test]
    fn diagnoses_inconsistent_voltage_source_loop() {
        let mut circuit = Circuit::new();
        let a = circuit.add_node("a").unwrap();
        circuit
            .add_voltage_source("V1", a.clone(), NodeId::ground(), volts(5.0))
            .unwrap();
        circuit
            .add_voltage_source("V2", a, NodeId::ground(), volts(6.0))
            .unwrap();
        assert_eq!(
            circuit.solve_dc(),
            Err(CircuitError::InconsistentVoltageConstraints {
                element: "V2".into(),
                residual_volts: -1.0,
            })
        );
    }

    #[test]
    fn rejects_non_finite_voltage_loop_residual_diagnostic() {
        // Each source is finite, but the implied path potential difference
        // overflows f64 when the loop closes. The diagnostic must remain a
        // typed finite-safe error rather than carrying inf/NaN volts.
        let mut circuit = Circuit::new();
        let a = circuit.add_node("a").unwrap();
        let b = circuit.add_node("b").unwrap();
        circuit
            .add_voltage_source("V1", a.clone(), NodeId::ground(), volts(1.0e308))
            .unwrap();
        circuit
            .add_voltage_source("V2", b.clone(), a, volts(1.0e308))
            .unwrap();
        circuit
            .add_voltage_source("V3", b, NodeId::ground(), volts(1.0e308))
            .unwrap();

        assert_eq!(
            circuit.solve_dc(),
            Err(CircuitError::NonFiniteVoltageConstraint("V3".into()))
        );
    }

    #[test]
    fn reports_symbolically_structurally_singular_sparse_pattern() {
        // The second column has no entries, so the symbolic LU phase cannot
        // find a structural pivot for that variable (zero-based pivot 1).
        let entries = [(0, 0, 1.0)];
        let result = solve_sparse_lu(2, &entries, &[1.0, 0.0]);
        assert_eq!(result, Err(CircuitError::StructurallySingular { pivot: 1 }));
    }

    #[test]
    fn reports_non_finite_rank_deficient_sparse_lu_result_as_non_finite_solution() {
        // This matrix has a full sparsity pattern but is numerically rank one.
        // Faer does not report structural singularity; it returns non-finite
        // solution values, which the boundary must reject without claiming a
        // numerical-rank diagnosis.
        let entries = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 2.0), (1, 1, 2.0)];
        let result = solve_sparse_lu(2, &entries, &[1.0, 2.0]);
        assert_eq!(result, Err(CircuitError::NonFiniteSolution));
    }

    #[test]
    fn componentwise_error_rejects_small_mna_block_error_hidden_by_large_block() {
        // First block is a 1 Ω load driven by a 1e12 V ideal source:
        // [1 1] [v] = [0]
        // [1 0] [i]   [1e12]
        // A separate 1 Ω/current-source node should solve to 1 mV, but this
        // deliberately perturbed value is 1.1 mV. The old global normwise
        // metric is about 3.3e-17 and would accept it under 1e-12. The
        // componentwise backward error is about 4.76e-2 and must reject it.
        let entries = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 1.0), (2, 2, 1.0)];
        let rhs = [0.0, 1.0e12, 1.0e-3];
        let perturbed_solution = [1.0e12, -1.0e12, 1.1e-3];

        let old_global_eta = 1.0e-4 / (2.0 * 1.0e12 + 1.0e12);
        assert!(old_global_eta < MAX_COMPONENTWISE_BACKWARD_ERROR);

        let error = componentwise_backward_error(3, &entries, &rhs, &perturbed_solution);
        close(error, 1.0e-4 / (1.0e-3 + 1.1e-3), 1.0e-15);
        assert!(error > MAX_COMPONENTWISE_BACKWARD_ERROR);
    }

    #[test]
    fn componentwise_error_handles_zero_denominator_rows() {
        assert_eq!(componentwise_backward_error(1, &[], &[0.0], &[0.0]), 0.0);
    }

    #[test]
    fn validates_duplicate_nodes_unknown_nodes_and_resistance_domain() {
        let mut circuit = Circuit::new();
        let node = circuit.add_node("n").unwrap();
        assert_eq!(
            circuit.add_node("n"),
            Err(CircuitError::DuplicateNode(node.clone()))
        );
        assert!(matches!(
            NodeId::new("gnd"),
            Err(CircuitError::InvalidNodeName(_))
        ));
        assert!(matches!(
            circuit.add_resistor("Rbad", node.clone(), NodeId::ground(), ohms(0.0)),
            Err(CircuitError::InvalidResistance { .. })
        ));
        assert!(matches!(
            circuit.add_resistor("Rnegative", node.clone(), NodeId::ground(), ohms(-1.0)),
            Err(CircuitError::InvalidResistance { .. })
        ));
        assert!(matches!(
            circuit.add_resistor(
                "Runknown",
                NodeId::new("missing").unwrap(),
                NodeId::ground(),
                ohms(1.0)
            ),
            Err(CircuitError::UnknownNode(_))
        ));
    }
}
