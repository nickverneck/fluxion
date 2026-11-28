//! Fixed-step backward-Euler simulation for linear RC networks.
//!
//! This is a deliberately limited transient path. Resistors and independent
//! sources share the DC circuit model; capacitors add a backward-Euler
//! companion conductance and history term at each step. Inductors, source
//! waveforms, adaptive stepping, and energy closure are not implemented here.

use std::collections::BTreeMap;
use std::fmt;

use electrocad_units::{Amps, Farads, Joules, Ohms, Seconds, Volts};

use super::{
    componentwise_backward_error, node_index, node_voltage, solve_sparse_lu, stamp_conductance,
    stamp_incidence, terminal_index, Circuit, CircuitError, DisjointSets, Element, NodeId,
    VoltageConstraintResult, WeightedDisjointSets, MAX_COMPONENTWISE_BACKWARD_ERROR,
};

/// A linear circuit design with resistor/source elements and capacitors.
///
/// The underlying circuit is private so every element identifier and node is
/// validated across both the static and reactive elements. Use
/// [`LinearRcCircuit::run_backward_euler`] to advance simulation time.
#[derive(Clone, Debug, Default)]
pub struct LinearRcCircuit {
    network: Circuit,
    capacitors: Vec<Capacitor>,
}

impl LinearRcCircuit {
    /// Creates an empty RC circuit. A grounded path is required before it can
    /// be simulated.
    pub fn new() -> Self {
        Self::default()
    }

    /// Declares a unique non-ground node.
    pub fn add_node(&mut self, name: impl AsRef<str>) -> Result<NodeId, CircuitError> {
        self.network.add_node(name)
    }

    /// Adds a positive resistor. Its reported branch current is positive from
    /// `positive` to `negative`.
    pub fn add_resistor(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        resistance: Ohms,
    ) -> Result<(), CircuitError> {
        self.network
            .add_resistor(id, positive, negative, resistance)
    }

    /// Adds an ideal voltage source with constraint
    /// `V(positive) - V(negative) = voltage`. Its solved branch current is
    /// positive from positive to negative.
    pub fn add_voltage_source(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        voltage: Volts,
    ) -> Result<(), CircuitError> {
        self.network
            .add_voltage_source(id, positive, negative, voltage)
    }

    /// Adds an ideal current source. Positive current flows from positive to
    /// negative.
    pub fn add_current_source(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        current: Amps,
    ) -> Result<(), CircuitError> {
        self.network
            .add_current_source(id, positive, negative, current)
    }

    /// Adds a capacitor with an explicit initial terminal voltage.
    ///
    /// Capacitance must be finite and positive. The initial voltage uses the
    /// same polarity as `V(positive) - V(negative)`. Capacitor energy at the
    /// initial state must also be representable as finite `f64` joules.
    pub fn add_capacitor(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        capacitance: Farads,
        initial_voltage: Volts,
    ) -> Result<(), TransientError> {
        let id = id.as_ref();
        self.network
            .validate_element(id, &positive, &negative)
            .map_err(TransientError::Circuit)?;
        let farads = capacitance.get();
        if !farads.is_finite() || farads <= 0.0 {
            return Err(TransientError::InvalidCapacitance {
                element: id.to_owned(),
                farads,
            });
        }
        let energy = capacitor_energy(farads, initial_voltage.get());
        if !energy.is_finite() {
            return Err(TransientError::NonFiniteStoredEnergy(id.to_owned()));
        }

        // Reserve the identifier in the shared static network so later
        // resistor/source additions cannot collide with this capacitor.
        self.network.element_ids.insert(id.to_owned());
        self.capacitors.push(Capacitor {
            id: id.to_owned(),
            positive,
            negative,
            capacitance,
            initial_voltage,
        });
        Ok(())
    }

    /// Returns the declared initial capacitor voltage, positive from its
    /// positive terminal to its negative terminal.
    pub fn initial_capacitor_voltage(&self, element_id: &str) -> Option<Volts> {
        self.capacitors
            .iter()
            .find(|capacitor| capacitor.id == element_id)
            .map(|capacitor| capacitor.initial_voltage)
    }

    /// Runs exactly `steps` fixed-size backward-Euler steps from the design's
    /// capacitor initial conditions.
    ///
    /// Each returned sample is at the end of a completed step, beginning at
    /// `time_step`; this method does not synthesize a fully solved `t=0` sample.
    /// Ideal voltage sources are assumed to hold their declared values at
    /// `t=0` and throughout the run. Initial capacitor voltages must be
    /// consistent with those source constraints and one another wherever they
    /// form an ideal voltage loop; inconsistent states are rejected rather
    /// than projected through a timestep-dependent impulse. Source waveforms
    /// and switching events are not supported. All samples are headless and
    /// independent of wall-clock or render time.
    pub fn run_backward_euler(
        &self,
        time_step: Seconds,
        steps: usize,
    ) -> Result<Vec<TransientSample>, TransientError> {
        let dt = time_step.get();
        if !dt.is_finite() || dt <= 0.0 {
            return Err(TransientError::InvalidTimeStep(dt));
        }
        if steps == 0 {
            return Err(TransientError::ZeroSteps);
        }
        if self.capacitors.is_empty() {
            return Err(TransientError::NoCapacitors);
        }
        self.validate_topology()?;
        self.validate_initial_conditions()?;

        let mut capacitor_voltages: BTreeMap<String, f64> = self
            .capacitors
            .iter()
            .map(|capacitor| (capacitor.id.clone(), capacitor.initial_voltage.get()))
            .collect();
        let mut samples = Vec::new();
        samples.try_reserve_exact(steps).map_err(|error| {
            TransientError::SampleAllocationFailed {
                requested_steps: steps,
                reason: error.to_string(),
            }
        })?;
        for step_index in 0..steps {
            let time = dt * (step_index as f64 + 1.0);
            if !time.is_finite() {
                return Err(TransientError::NonFiniteTime);
            }
            let sample = self.solve_step(dt, time, &capacitor_voltages)?;
            for (id, voltage) in &sample.capacitor_voltages {
                capacitor_voltages.insert(id.clone(), voltage.get());
            }
            samples.push(sample);
        }
        Ok(samples)
    }

    fn validate_topology(&self) -> Result<(), CircuitError> {
        let has_ground_terminal = self.network.elements.iter().any(|element| {
            let (positive, negative) = element.terminals();
            positive == &NodeId::Ground || negative == &NodeId::Ground
        }) || self.capacitors.iter().any(|capacitor| {
            capacitor.positive == NodeId::Ground || capacitor.negative == NodeId::Ground
        });
        if !has_ground_terminal {
            return Err(CircuitError::MissingGroundReference);
        }

        let nodes: Vec<&NodeId> = self.network.nodes.iter().collect();
        let ground_index = nodes.len();
        let indices: BTreeMap<&NodeId, usize> = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (*node, index))
            .collect();
        let mut sets = DisjointSets::new(nodes.len() + 1);
        for element in &self.network.elements {
            if matches!(
                element,
                Element::Resistor { .. } | Element::VoltageSource { .. }
            ) {
                let (positive, negative) = element.terminals();
                sets.union(
                    terminal_index(positive, &indices, ground_index),
                    terminal_index(negative, &indices, ground_index),
                );
            }
        }
        for capacitor in &self.capacitors {
            sets.union(
                terminal_index(&capacitor.positive, &indices, ground_index),
                terminal_index(&capacitor.negative, &indices, ground_index),
            );
        }
        let ground_root = sets.find(ground_index);
        let mut floating = Vec::new();
        for (index, node) in nodes.iter().enumerate() {
            if sets.find(index) != ground_root {
                floating.push((*node).clone());
            }
        }
        if !floating.is_empty() {
            return Err(CircuitError::FloatingNodes(floating));
        }

        self.network.validate_voltage_source_constraints()
    }

    /// Checks that capacitor initial voltages agree with each other and with
    /// constant ideal voltage sources around every ideal constraint loop.
    /// Resistors do not impose instantaneous voltage constraints and are
    /// intentionally excluded.
    fn validate_initial_conditions(&self) -> Result<(), TransientError> {
        let nodes: Vec<&NodeId> = self.network.nodes.iter().collect();
        let ground_index = nodes.len();
        let indices: BTreeMap<&NodeId, usize> = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (*node, index))
            .collect();
        let mut constraints = WeightedDisjointSets::new(nodes.len() + 1);

        for element in &self.network.elements {
            if let Element::VoltageSource {
                positive,
                negative,
                voltage,
                id,
            } = element
            {
                impose_initial_constraint(
                    &mut constraints,
                    terminal_index(positive, &indices, ground_index),
                    terminal_index(negative, &indices, ground_index),
                    voltage.get(),
                    id,
                )?;
            }
        }
        for capacitor in &self.capacitors {
            impose_initial_constraint(
                &mut constraints,
                terminal_index(&capacitor.positive, &indices, ground_index),
                terminal_index(&capacitor.negative, &indices, ground_index),
                capacitor.initial_voltage.get(),
                &capacitor.id,
            )?;
        }
        Ok(())
    }

    fn solve_step(
        &self,
        dt: f64,
        time: f64,
        previous_capacitor_voltages: &BTreeMap<String, f64>,
    ) -> Result<TransientSample, TransientError> {
        let node_indices: BTreeMap<NodeId, usize> = self
            .network
            .nodes
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, node)| (node, index))
            .collect();
        let voltage_sources: Vec<&Element> = self
            .network
            .elements
            .iter()
            .filter(|element| matches!(element, Element::VoltageSource { .. }))
            .collect();
        let node_count = self.network.nodes.len();
        let dimension = node_count
            .checked_add(voltage_sources.len())
            .ok_or(TransientError::NonFiniteAssembledSystem)?;
        let mut voltage_source_rows = BTreeMap::new();
        for (index, source) in voltage_sources.iter().enumerate() {
            voltage_source_rows.insert(source.id(), node_count + index);
        }

        let mut coefficients = BTreeMap::<(usize, usize), f64>::new();
        let mut rhs = vec![0.0; dimension];
        for element in &self.network.elements {
            match element {
                Element::Resistor {
                    positive,
                    negative,
                    resistance,
                    id,
                } => {
                    let conductance = 1.0 / resistance.get();
                    stamp_conductance(
                        &mut coefficients,
                        node_index(positive, &node_indices),
                        node_index(negative, &node_indices),
                        conductance,
                        id,
                    )?;
                }
                Element::CurrentSource {
                    positive,
                    negative,
                    current,
                    ..
                } => {
                    // Positive current flows p -> n, so it is a negative
                    // current injection at p and positive at n.
                    if let Some(positive) = node_index(positive, &node_indices) {
                        rhs[positive] -= current.get();
                    }
                    if let Some(negative) = node_index(negative, &node_indices) {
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
                        node_index(positive, &node_indices),
                        row,
                        1.0,
                        id,
                    )?;
                    stamp_incidence(
                        &mut coefficients,
                        node_index(negative, &node_indices),
                        row,
                        -1.0,
                        id,
                    )?;
                    rhs[row] = voltage.get();
                }
            }
        }

        for capacitor in &self.capacitors {
            let capacitance = capacitor.capacitance.get();
            let conductance = capacitance / dt;
            if !conductance.is_finite() || conductance <= 0.0 {
                return Err(TransientError::NonFiniteCompanionConductance {
                    element: capacitor.id.clone(),
                    siemens: conductance,
                });
            }
            let previous_voltage = previous_capacitor_voltages[&capacitor.id];
            let history_current = conductance * previous_voltage;
            if !history_current.is_finite() {
                return Err(TransientError::NonFiniteCapacitorState(
                    capacitor.id.clone(),
                ));
            }
            let positive = node_index(&capacitor.positive, &node_indices);
            let negative = node_index(&capacitor.negative, &node_indices);
            stamp_conductance(
                &mut coefficients,
                positive,
                negative,
                conductance,
                &capacitor.id,
            )?;
            // Backward Euler: i_C = (C/dt)(v_new - v_old). Moving the
            // history term to the right adds +g*v_old at p and -g*v_old at n.
            if let Some(positive) = positive {
                rhs[positive] += history_current;
            }
            if let Some(negative) = negative {
                rhs[negative] -= history_current;
            }
        }

        if rhs.iter().any(|value| !value.is_finite()) {
            return Err(TransientError::NonFiniteAssembledSystem);
        }
        let entries: Vec<(usize, usize, f64)> = coefficients
            .into_iter()
            .filter_map(|((row, col), value)| (value != 0.0).then_some((row, col, value)))
            .collect();
        let solution = solve_sparse_lu(dimension, &entries, &rhs)?;
        if solution.iter().any(|value| !value.is_finite()) {
            return Err(TransientError::Circuit(
                CircuitError::SingularOrIllConditioned,
            ));
        }
        let backward_error = componentwise_backward_error(dimension, &entries, &rhs, &solution);
        if !backward_error.is_finite() || backward_error > MAX_COMPONENTWISE_BACKWARD_ERROR {
            return Err(TransientError::Circuit(
                CircuitError::BackwardErrorTooLarge {
                    value: backward_error,
                    tolerance: MAX_COMPONENTWISE_BACKWARD_ERROR,
                },
            ));
        }

        let mut node_voltages = BTreeMap::new();
        for (node, index) in &node_indices {
            node_voltages.insert(
                node.clone(),
                Volts::new(solution[*index])
                    .map_err(|_| TransientError::Circuit(CircuitError::NonFiniteSolution))?,
            );
        }

        let mut branch_currents = BTreeMap::new();
        for element in &self.network.elements {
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
                Element::VoltageSource { .. } => solution[voltage_source_rows[element.id()]],
            };
            branch_currents.insert(
                element.id().to_owned(),
                Amps::new(current)
                    .map_err(|_| TransientError::NonFiniteBranchCurrent(element.id().to_owned()))?,
            );
        }

        let mut capacitor_voltages = BTreeMap::new();
        let mut capacitor_energies = BTreeMap::new();
        let mut total_energy = 0.0;
        for capacitor in &self.capacitors {
            let voltage = node_voltage(&capacitor.positive, &node_voltages)
                - node_voltage(&capacitor.negative, &node_voltages);
            let current = capacitor.capacitance.get()
                * (voltage - previous_capacitor_voltages[&capacitor.id])
                / dt;
            let current = Amps::new(current)
                .map_err(|_| TransientError::NonFiniteBranchCurrent(capacitor.id.clone()))?;
            let voltage = Volts::new(voltage)
                .map_err(|_| TransientError::NonFiniteCapacitorState(capacitor.id.clone()))?;
            let energy = capacitor_energy(capacitor.capacitance.get(), voltage.get());
            if !energy.is_finite() {
                return Err(TransientError::NonFiniteStoredEnergy(capacitor.id.clone()));
            }
            total_energy += energy;
            if !total_energy.is_finite() {
                return Err(TransientError::NonFiniteTotalStoredEnergy);
            }
            capacitor_voltages.insert(capacitor.id.clone(), voltage);
            capacitor_energies.insert(
                capacitor.id.clone(),
                Joules::new(energy)
                    .map_err(|_| TransientError::NonFiniteStoredEnergy(capacitor.id.clone()))?,
            );
            branch_currents.insert(capacitor.id.clone(), current);
        }

        Ok(TransientSample {
            time: Seconds::new(time).map_err(|_| TransientError::NonFiniteTime)?,
            node_voltages,
            branch_currents,
            capacitor_voltages,
            capacitor_energies,
            total_capacitor_energy: Joules::new(total_energy)
                .map_err(|_| TransientError::NonFiniteTotalStoredEnergy)?,
            componentwise_backward_error: backward_error,
        })
    }
}

#[derive(Clone, Debug)]
struct Capacitor {
    id: String,
    positive: NodeId,
    negative: NodeId,
    capacitance: Farads,
    initial_voltage: Volts,
}

/// State and observables at the end of one backward-Euler step.
#[derive(Clone, Debug, PartialEq)]
pub struct TransientSample {
    time: Seconds,
    node_voltages: BTreeMap<NodeId, Volts>,
    branch_currents: BTreeMap<String, Amps>,
    capacitor_voltages: BTreeMap<String, Volts>,
    capacitor_energies: BTreeMap<String, Joules>,
    total_capacitor_energy: Joules,
    componentwise_backward_error: f64,
}

impl TransientSample {
    /// Simulation time at the end of the completed step.
    pub const fn time(&self) -> Seconds {
        self.time
    }

    /// Solved node voltage. Ground is exactly zero volts.
    pub fn node_voltage(&self, node: &NodeId) -> Option<Volts> {
        if *node == NodeId::Ground {
            Some(Volts::ZERO)
        } else {
            self.node_voltages.get(node).copied()
        }
    }

    /// Branch current, positive from the element's positive terminal to its
    /// negative terminal.
    pub fn branch_current(&self, element_id: &str) -> Option<Amps> {
        self.branch_currents.get(element_id).copied()
    }

    /// Capacitor terminal voltage, positive from its positive to negative
    /// terminal.
    pub fn capacitor_voltage(&self, element_id: &str) -> Option<Volts> {
        self.capacitor_voltages.get(element_id).copied()
    }

    /// Stored energy `½ C V²` in the named capacitor.
    pub fn capacitor_energy(&self, element_id: &str) -> Option<Joules> {
        self.capacitor_energies.get(element_id).copied()
    }

    /// Sum of stored energy in all capacitors at this sample.
    pub const fn total_capacitor_energy(&self) -> Joules {
        self.total_capacitor_energy
    }

    /// Maximum componentwise MNA backward error at this sample.
    pub const fn componentwise_backward_error(&self) -> f64 {
        self.componentwise_backward_error
    }
}

/// Invalid transient input, model topology, or numerical failure.
#[derive(Clone, Debug, PartialEq)]
pub enum TransientError {
    Circuit(CircuitError),
    InvalidCapacitance {
        element: String,
        farads: f64,
    },
    InconsistentInitialVoltage {
        element: String,
        residual_volts: f64,
    },
    NonFiniteInitialVoltageConstraint(String),
    InvalidTimeStep(f64),
    ZeroSteps,
    NoCapacitors,
    SampleAllocationFailed {
        requested_steps: usize,
        reason: String,
    },
    NonFiniteTime,
    NonFiniteCompanionConductance {
        element: String,
        siemens: f64,
    },
    NonFiniteCapacitorState(String),
    NonFiniteAssembledSystem,
    NonFiniteBranchCurrent(String),
    NonFiniteStoredEnergy(String),
    NonFiniteTotalStoredEnergy,
}

impl fmt::Display for TransientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Circuit(error) => write!(f, "{error}"),
            Self::InvalidCapacitance { element, farads } => write!(
                f,
                "capacitor {element:?} requires finite positive capacitance, got {farads} F"
            ),
            Self::InconsistentInitialVoltage {
                element,
                residual_volts,
            } => write!(
                f,
                "initial voltage constraint for {element:?} conflicts with the ideal capacitor/source loop by {residual_volts:e} V"
            ),
            Self::NonFiniteInitialVoltageConstraint(element) => write!(
                f,
                "initial voltage constraint for {element:?} caused non-finite voltage arithmetic"
            ),
            Self::InvalidTimeStep(seconds) => write!(
                f,
                "backward-Euler timestep must be finite and positive, got {seconds} s"
            ),
            Self::ZeroSteps => f.write_str("transient run requires at least one step"),
            Self::NoCapacitors => f.write_str("RC transient run requires at least one capacitor"),
            Self::SampleAllocationFailed {
                requested_steps,
                reason,
            } => write!(
                f,
                "cannot reserve transient output for {requested_steps} samples: {reason}"
            ),
            Self::NonFiniteTime => f.write_str("transient time overflowed finite f64 seconds"),
            Self::NonFiniteCompanionConductance { element, siemens } => write!(
                f,
                "capacitor {element:?} produced unrepresentable backward-Euler conductance {siemens} S"
            ),
            Self::NonFiniteCapacitorState(element) => write!(
                f,
                "capacitor {element:?} produced a non-finite voltage or history current"
            ),
            Self::NonFiniteAssembledSystem => {
                f.write_str("assembled transient MNA system contains non-finite values")
            }
            Self::NonFiniteBranchCurrent(element) => {
                write!(f, "element {element:?} produced a non-finite branch current")
            }
            Self::NonFiniteStoredEnergy(element) => {
                write!(f, "capacitor {element:?} stored energy is not finite")
            }
            Self::NonFiniteTotalStoredEnergy => {
                f.write_str("total capacitor stored energy is not finite")
            }
        }
    }
}

impl std::error::Error for TransientError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Circuit(error) => Some(error),
            _ => None,
        }
    }
}

impl From<CircuitError> for TransientError {
    fn from(value: CircuitError) -> Self {
        Self::Circuit(value)
    }
}

fn capacitor_energy(capacitance: f64, voltage: f64) -> f64 {
    0.5 * capacitance * voltage * voltage
}

fn impose_initial_constraint(
    constraints: &mut WeightedDisjointSets,
    positive: usize,
    negative: usize,
    voltage: f64,
    element: &str,
) -> Result<(), TransientError> {
    match constraints.impose_difference(positive, negative, voltage) {
        VoltageConstraintResult::Merged | VoltageConstraintResult::Redundant => Ok(()),
        VoltageConstraintResult::Inconsistent(residual_volts) => {
            Err(TransientError::InconsistentInitialVoltage {
                element: element.to_owned(),
                residual_volts,
            })
        }
        VoltageConstraintResult::NonFinite => Err(
            TransientError::NonFiniteInitialVoltageConstraint(element.to_owned()),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(value: f64) -> Seconds {
        Seconds::new(value).unwrap()
    }

    fn volts(value: f64) -> Volts {
        Volts::new(value).unwrap()
    }

    fn ohms(value: f64) -> Ohms {
        Ohms::new(value).unwrap()
    }

    fn farads(value: f64) -> Farads {
        Farads::new(value).unwrap()
    }

    fn rc_charging_circuit() -> (LinearRcCircuit, NodeId) {
        let mut circuit = LinearRcCircuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let output = circuit.add_node("output").unwrap();
        circuit
            .add_voltage_source("V1", supply.clone(), NodeId::ground(), volts(12.0))
            .unwrap();
        circuit
            .add_resistor("R1", supply, output.clone(), ohms(1_000.0))
            .unwrap();
        circuit
            .add_capacitor(
                "C1",
                output.clone(),
                NodeId::ground(),
                farads(1.0e-6),
                volts(0.0),
            )
            .unwrap();
        (circuit, output)
    }

    #[test]
    fn backward_euler_rc_fixture_matches_its_discrete_reference_and_signs() {
        // A constant 12 V source drives a 1 kΩ resistor and 1 µF capacitor;
        // tau=RC=1 ms, the initial capacitor voltage is 0 V, and each sample
        // is after a backward-Euler step. The closed-form discrete update is
        // V_n = V_s * (1 - (1 + dt/tau)^(-n)).
        let (circuit, output) = rc_charging_circuit();
        let dt = 1.0e-4;
        let steps = 50;
        let samples = circuit.run_backward_euler(seconds(dt), steps).unwrap();
        let final_sample = samples.last().unwrap();
        let tau = 1_000.0 * 1.0e-6;
        let expected = 12.0 * (1.0 - (1.0 + dt / tau).powi(-(steps as i32)));

        assert_eq!(samples.len(), steps);
        assert_eq!(circuit.initial_capacitor_voltage("C1"), Some(volts(0.0)));
        assert_eq!(final_sample.time(), seconds(dt * steps as f64));
        assert!((final_sample.node_voltage(&output).unwrap().get() - expected).abs() < 1.0e-11);
        assert!(final_sample.componentwise_backward_error() <= MAX_COMPONENTWISE_BACKWARD_ERROR);

        let capacitor_current = final_sample.branch_current("C1").unwrap().get();
        let resistor_current = final_sample.branch_current("R1").unwrap().get();
        assert!((capacitor_current - resistor_current).abs() < 1.0e-14);
        assert!(
            capacitor_current > 0.0,
            "charging current is positive into C1"
        );
        let voltage = final_sample.capacitor_voltage("C1").unwrap().get();
        let expected_energy = 0.5 * 1.0e-6 * voltage * voltage;
        assert_eq!(
            final_sample.capacitor_energy("C1").unwrap().get(),
            expected_energy
        );
        assert_eq!(final_sample.total_capacitor_energy().get(), expected_energy);
    }

    #[test]
    fn backward_euler_rc_transient_converges_toward_continuous_analytic_solution() {
        // Continuous reference: V(t)=12*(1-exp(-t/RC)). At 10 tau, fixed-step
        // backward Euler is first-order. The BE-vs-continuous errors for
        // dt=tau/10 and tau/100 are respectively below 3.4e-4 V and 3.0e-5 V.
        let (circuit, output) = rc_charging_circuit();
        let tau: f64 = 1_000.0 * 1.0e-6;
        let t_end: f64 = 10.0 * tau;
        let analytic = 12.0 * (1.0 - (-t_end / tau).exp());
        let coarse_dt = tau / 10.0;
        let fine_dt = tau / 100.0;
        // Use the exact intended integer counts: floating-point division of
        // the nominal end time by the fine step rounds just below 1000 here.
        let coarse_steps = 100;
        let fine_steps = 1_000;
        let coarse = circuit
            .run_backward_euler(seconds(coarse_dt), coarse_steps)
            .unwrap();
        let fine = circuit
            .run_backward_euler(seconds(fine_dt), fine_steps)
            .unwrap();
        let coarse_value = coarse.last().unwrap().node_voltage(&output).unwrap().get();
        let fine_value = fine.last().unwrap().node_voltage(&output).unwrap().get();
        let coarse_error = (coarse_value - analytic).abs();
        let fine_error = (fine_value - analytic).abs();

        assert!(coarse_error < 3.4e-4, "coarse error {coarse_error:e} V");
        assert!(fine_error < 3.0e-5, "fine error {fine_error:e} V");
        assert!(fine_error < coarse_error);
    }

    #[test]
    fn rejects_mismatched_parallel_capacitor_initial_voltages() {
        let mut circuit = LinearRcCircuit::new();
        let node = circuit.add_node("n").unwrap();
        circuit
            .add_resistor("R1", node.clone(), NodeId::ground(), ohms(1_000.0))
            .unwrap();
        circuit
            .add_capacitor(
                "C1",
                node.clone(),
                NodeId::ground(),
                farads(1.0e-6),
                volts(1.0),
            )
            .unwrap();
        circuit
            .add_capacitor("C2", node, NodeId::ground(), farads(2.0e-6), volts(2.0))
            .unwrap();

        assert_eq!(
            circuit.run_backward_euler(seconds(1.0e-3), 1),
            Err(TransientError::InconsistentInitialVoltage {
                element: "C2".into(),
                residual_volts: -1.0,
            })
        );
    }

    #[test]
    fn rejects_initial_capacitor_voltage_mismatched_with_ideal_source() {
        let mut circuit = LinearRcCircuit::new();
        let node = circuit.add_node("n").unwrap();
        circuit
            .add_voltage_source("V1", node.clone(), NodeId::ground(), volts(5.0))
            .unwrap();
        circuit
            .add_capacitor("C1", node, NodeId::ground(), farads(1.0e-6), volts(0.0))
            .unwrap();

        assert_eq!(
            circuit.run_backward_euler(seconds(1.0e-3), 1),
            Err(TransientError::InconsistentInitialVoltage {
                element: "C1".into(),
                residual_volts: 5.0,
            })
        );
    }

    #[test]
    fn accepts_consistent_redundant_capacitor_and_source_initial_constraints() {
        let mut circuit = LinearRcCircuit::new();
        let node = circuit.add_node("n").unwrap();
        circuit
            .add_voltage_source("V1", node.clone(), NodeId::ground(), volts(5.0))
            .unwrap();
        circuit
            .add_capacitor(
                "C1",
                node.clone(),
                NodeId::ground(),
                farads(1.0e-6),
                volts(5.0),
            )
            .unwrap();
        circuit
            .add_capacitor("C2", node, NodeId::ground(), farads(2.0e-6), volts(5.0))
            .unwrap();

        let sample = circuit
            .run_backward_euler(seconds(1.0e-3), 1)
            .unwrap()
            .pop()
            .unwrap();
        assert_eq!(sample.capacitor_voltage("C1"), Some(volts(5.0)));
        assert_eq!(sample.capacitor_voltage("C2"), Some(volts(5.0)));
        assert_eq!(sample.branch_current("C1"), Some(Amps::ZERO));
        assert_eq!(sample.branch_current("C2"), Some(Amps::ZERO));
    }

    #[test]
    fn rejects_invalid_transient_inputs_and_floating_topology() {
        let mut circuit = LinearRcCircuit::new();
        let node = circuit.add_node("n").unwrap();
        assert!(matches!(
            circuit.add_capacitor(
                "Cbad",
                node.clone(),
                NodeId::ground(),
                farads(-1.0),
                volts(0.0)
            ),
            Err(TransientError::InvalidCapacitance { .. })
        ));
        circuit
            .add_capacitor(
                "C1",
                node.clone(),
                NodeId::ground(),
                farads(1.0e-6),
                volts(0.0),
            )
            .unwrap();
        assert_eq!(
            circuit.run_backward_euler(seconds(0.0), 1),
            Err(TransientError::InvalidTimeStep(0.0))
        );
        assert_eq!(
            circuit.run_backward_euler(seconds(1.0e-3), 0),
            Err(TransientError::ZeroSteps)
        );

        let mut floating = LinearRcCircuit::new();
        let grounded = floating.add_node("grounded").unwrap();
        let a = floating.add_node("a").unwrap();
        let b = floating.add_node("b").unwrap();
        floating
            .add_resistor("Rground", grounded, NodeId::ground(), ohms(1_000.0))
            .unwrap();
        floating
            .add_capacitor("Cfloat", a.clone(), b.clone(), farads(1.0e-6), volts(0.0))
            .unwrap();
        assert_eq!(
            floating.run_backward_euler(seconds(1.0e-3), 1),
            Err(TransientError::Circuit(CircuitError::FloatingNodes(vec![
                a, b
            ])))
        );
    }

    #[test]
    fn reports_unreservable_sample_count_without_panicking() {
        let (circuit, _) = rc_charging_circuit();
        assert!(matches!(
            circuit.run_backward_euler(seconds(1.0e-4), usize::MAX),
            Err(TransientError::SampleAllocationFailed {
                requested_steps: usize::MAX,
                ..
            })
        ));
    }
}
