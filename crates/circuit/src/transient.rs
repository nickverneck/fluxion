//! Fixed-step backward-Euler simulation for linear RLC networks.
//!
//! This is a deliberately limited transient path. Resistors and independent
//! sources share the DC circuit model; capacitors and inductors add
//! backward-Euler companion models and history terms at each step. Source
//! waveforms, adaptive stepping, and energy closure are not implemented here.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use electrocad_units::{Amps, Farads, Henries, Joules, Ohms, Seconds, Volts};

use super::{
    componentwise_backward_error, node_index, node_voltage, solve_sparse_lu, stamp_conductance,
    stamp_incidence, terminal_index, Circuit, CircuitError, DisjointSets, Element, NodeId,
    VoltageConstraintResult, WeightedDisjointSets, MAX_COMPONENTWISE_BACKWARD_ERROR,
};

/// A linear circuit design with resistor/source elements, capacitors, and inductors.
///
/// The underlying circuit is private so every element identifier and node is
/// validated across both the static and reactive elements. Use
/// [`LinearRlcCircuit::run_backward_euler`] to advance simulation time.
#[derive(Clone, Debug, Default)]
pub struct LinearRlcCircuit {
    network: Circuit,
    capacitors: Vec<Capacitor>,
    inductors: Vec<Inductor>,
}

/// Backward-Euler linear transient circuit. The former `LinearRcCircuit` name
/// remains as a source-compatible alias.
pub type LinearRcCircuit = LinearRlcCircuit;

impl LinearRlcCircuit {
    /// Creates an empty linear transient circuit. A grounded path is required
    /// before it can be simulated.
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

    /// Adds an inductor with an explicit initial current.
    ///
    /// Inductance must be finite and positive. Positive initial current flows
    /// from `positive` to `negative`. Initial magnetic energy
    /// `½ L I²` must be representable as finite `f64` joules.
    pub fn add_inductor(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        inductance: Henries,
        initial_current: Amps,
    ) -> Result<(), TransientError> {
        let id = id.as_ref();
        self.network
            .validate_element(id, &positive, &negative)
            .map_err(TransientError::Circuit)?;
        let henries = inductance.get();
        if !henries.is_finite() || henries <= 0.0 {
            return Err(TransientError::InvalidInductance {
                element: id.to_owned(),
                henries,
            });
        }
        if !inductor_energy(henries, initial_current.get()).is_finite() {
            return Err(TransientError::NonFiniteStoredEnergy(id.to_owned()));
        }

        self.network.element_ids.insert(id.to_owned());
        self.inductors.push(Inductor {
            id: id.to_owned(),
            positive,
            negative,
            inductance,
            initial_current,
        });
        Ok(())
    }

    /// Returns the declared initial inductor current, positive from its
    /// positive terminal to its negative terminal.
    pub fn initial_inductor_current(&self, element_id: &str) -> Option<Amps> {
        self.inductors
            .iter()
            .find(|inductor| inductor.id == element_id)
            .map(|inductor| inductor.initial_current)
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
    /// capacitor voltages and inductor currents.
    ///
    /// Each returned sample is at the end of a completed step, beginning at
    /// `time_step`; this method does not synthesize a fully solved `t=0` sample.
    /// Ideal voltage sources are assumed to hold their declared values at
    /// `t=0` and throughout the run. Initial capacitor voltages must be
    /// consistent with those source constraints and one another wherever they
    /// form an ideal voltage loop; inconsistent states are rejected rather
    /// than projected through a timestep-dependent impulse. Initial inductor
    /// currents are included in a zero-time algebraic MNA check; inconsistent or
    /// underdetermined states are rejected before stepping. Source waveforms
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
        if self.capacitors.is_empty() && self.inductors.is_empty() {
            return Err(TransientError::NoReactiveElements);
        }
        self.validate_topology()?;
        let independent_initial_constraints = self.validate_initial_conditions()?;
        self.validate_initial_kcl(&independent_initial_constraints)?;

        let mut capacitor_voltages: BTreeMap<String, f64> = self
            .capacitors
            .iter()
            .map(|capacitor| (capacitor.id.clone(), capacitor.initial_voltage.get()))
            .collect();
        let mut inductor_currents: BTreeMap<String, f64> = self
            .inductors
            .iter()
            .map(|inductor| (inductor.id.clone(), inductor.initial_current.get()))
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
            let sample = self.solve_step(dt, time, &capacitor_voltages, &inductor_currents)?;
            for (id, voltage) in &sample.capacitor_voltages {
                capacitor_voltages.insert(id.clone(), voltage.get());
            }
            for (id, current) in &sample.inductor_currents {
                inductor_currents.insert(id.clone(), current.get());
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
        }) || self.inductors.iter().any(|inductor| {
            inductor.positive == NodeId::Ground || inductor.negative == NodeId::Ground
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
        for inductor in &self.inductors {
            sets.union(
                terminal_index(&inductor.positive, &indices, ground_index),
                terminal_index(&inductor.negative, &indices, ground_index),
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
    fn validate_initial_conditions(&self) -> Result<BTreeSet<String>, TransientError> {
        let nodes: Vec<&NodeId> = self.network.nodes.iter().collect();
        let ground_index = nodes.len();
        let indices: BTreeMap<&NodeId, usize> = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (*node, index))
            .collect();
        let mut constraints = WeightedDisjointSets::new(nodes.len() + 1);
        let mut independent_constraints = BTreeSet::new();

        for element in &self.network.elements {
            if let Element::VoltageSource {
                positive,
                negative,
                voltage,
                id,
            } = element
            {
                let independent = impose_initial_constraint(
                    &mut constraints,
                    terminal_index(positive, &indices, ground_index),
                    terminal_index(negative, &indices, ground_index),
                    voltage.get(),
                    id,
                )?;
                if independent {
                    independent_constraints.insert(id.clone());
                }
            }
        }
        for capacitor in &self.capacitors {
            let independent = impose_initial_constraint(
                &mut constraints,
                terminal_index(&capacitor.positive, &indices, ground_index),
                terminal_index(&capacitor.negative, &indices, ground_index),
                capacitor.initial_voltage.get(),
                &capacitor.id,
            )?;
            if independent {
                independent_constraints.insert(capacitor.id.clone());
            }
        }
        Ok(independent_constraints)
    }

    /// Solves the algebraic state at t=0 using capacitor initial voltages and
    /// ideal source constraints, while treating initial inductor currents as
    /// fixed branch currents. This rejects states whose initial currents
    /// cannot satisfy KCL before any integration step is taken.
    fn validate_initial_kcl(
        &self,
        independent_constraints: &BTreeSet<String>,
    ) -> Result<(), TransientError> {
        let node_indices: BTreeMap<NodeId, usize> = self
            .network
            .nodes
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, node)| (node, index))
            .collect();
        let node_count = node_indices.len();
        let mut voltage_constraints = Vec::new();
        for element in &self.network.elements {
            if let Element::VoltageSource {
                id,
                positive,
                negative,
                voltage,
            } = element
            {
                if independent_constraints.contains(id) {
                    voltage_constraints.push((id.as_str(), positive, negative, voltage.get()));
                }
            }
        }
        for capacitor in &self.capacitors {
            if independent_constraints.contains(&capacitor.id) {
                voltage_constraints.push((
                    capacitor.id.as_str(),
                    &capacitor.positive,
                    &capacitor.negative,
                    capacitor.initial_voltage.get(),
                ));
            }
        }
        let dimension = node_count
            .checked_add(voltage_constraints.len())
            .ok_or(TransientError::InitialStateUnderdetermined)?;
        let voltage_source_rows: BTreeMap<&str, usize> = voltage_constraints
            .iter()
            .enumerate()
            .map(|(index, (id, _, _, _))| (*id, node_count + index))
            .collect();
        let mut coefficients = BTreeMap::<(usize, usize), f64>::new();
        let mut rhs = vec![0.0; dimension];

        for element in &self.network.elements {
            match element {
                Element::Resistor {
                    id,
                    positive,
                    negative,
                    resistance,
                } => stamp_conductance(
                    &mut coefficients,
                    node_index(positive, &node_indices),
                    node_index(negative, &node_indices),
                    1.0 / resistance.get(),
                    id,
                )?,
                Element::CurrentSource {
                    positive,
                    negative,
                    current,
                    ..
                } => stamp_fixed_current(
                    &mut rhs,
                    node_index(positive, &node_indices),
                    node_index(negative, &node_indices),
                    current.get(),
                ),
                Element::VoltageSource {
                    id,
                    positive,
                    negative,
                    voltage,
                } if independent_constraints.contains(id) => {
                    stamp_initial_voltage_constraint(
                        &mut coefficients,
                        &mut rhs,
                        node_index(positive, &node_indices),
                        node_index(negative, &node_indices),
                        voltage.get(),
                        voltage_source_rows[id.as_str()],
                        id,
                    )?;
                }
                Element::VoltageSource { .. } => {}
            }
        }
        for capacitor in &self.capacitors {
            if independent_constraints.contains(&capacitor.id) {
                stamp_initial_voltage_constraint(
                    &mut coefficients,
                    &mut rhs,
                    node_index(&capacitor.positive, &node_indices),
                    node_index(&capacitor.negative, &node_indices),
                    capacitor.initial_voltage.get(),
                    voltage_source_rows[capacitor.id.as_str()],
                    &capacitor.id,
                )?;
            }
        }
        for inductor in &self.inductors {
            stamp_fixed_current(
                &mut rhs,
                node_index(&inductor.positive, &node_indices),
                node_index(&inductor.negative, &node_indices),
                inductor.initial_current.get(),
            );
        }

        if rhs.iter().any(|value| !value.is_finite()) {
            return Err(TransientError::InitialStateSolveFailure(
                CircuitError::NonFiniteAssembledSystem,
            ));
        }
        let entries: Vec<(usize, usize, f64)> = coefficients
            .into_iter()
            .filter_map(|((row, col), value)| (value != 0.0).then_some((row, col, value)))
            .collect();
        let mut row_has_coefficients = vec![false; node_count];
        for &(row, _, _) in &entries {
            if row < node_count {
                row_has_coefficients[row] = true;
            }
        }
        for (node, index) in &node_indices {
            if !row_has_coefficients[*index] && rhs[*index] != 0.0 {
                return Err(TransientError::InitialStateKclViolation {
                    node: node.clone(),
                    residual_amps: -rhs[*index],
                });
            }
        }

        let solution = solve_sparse_lu(dimension, &entries, &rhs).map_err(|error| match error {
            CircuitError::SingularOrIllConditioned => TransientError::InitialStateUnderdetermined,
            other => TransientError::InitialStateSolveFailure(other),
        })?;
        let backward_error = componentwise_backward_error(dimension, &entries, &rhs, &solution);
        if !backward_error.is_finite() || backward_error > MAX_COMPONENTWISE_BACKWARD_ERROR {
            return Err(TransientError::InitialStateSolveFailure(
                CircuitError::BackwardErrorTooLarge {
                    value: backward_error,
                    tolerance: MAX_COMPONENTWISE_BACKWARD_ERROR,
                },
            ));
        }
        Ok(())
    }

    fn solve_step(
        &self,
        dt: f64,
        time: f64,
        previous_capacitor_voltages: &BTreeMap<String, f64>,
        previous_inductor_currents: &BTreeMap<String, f64>,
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

        for inductor in &self.inductors {
            // Backward Euler: v_L = (L/dt) (i_new - i_old), equivalently
            // i_new = (dt/L) v_L + i_old. Stamp its Norton companion.
            let conductance = dt / inductor.inductance.get();
            if !conductance.is_finite() || conductance <= 0.0 {
                return Err(TransientError::NonFiniteInductorCompanionConductance {
                    element: inductor.id.clone(),
                    siemens: conductance,
                });
            }
            let history_current = previous_inductor_currents[&inductor.id];
            if !history_current.is_finite() {
                return Err(TransientError::NonFiniteInductorState(inductor.id.clone()));
            }
            let positive = node_index(&inductor.positive, &node_indices);
            let negative = node_index(&inductor.negative, &node_indices);
            stamp_conductance(
                &mut coefficients,
                positive,
                negative,
                conductance,
                &inductor.id,
            )?;
            // The history current flows p -> n, so subtract it from the
            // positive-node injection and add it to the negative-node one.
            if let Some(positive) = positive {
                rhs[positive] -= history_current;
            }
            if let Some(negative) = negative {
                rhs[negative] += history_current;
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

        let mut inductor_currents = BTreeMap::new();
        let mut inductor_energies = BTreeMap::new();
        let mut total_inductor_energy = 0.0;
        for inductor in &self.inductors {
            let voltage = node_voltage(&inductor.positive, &node_voltages)
                - node_voltage(&inductor.negative, &node_voltages);
            let current = previous_inductor_currents[&inductor.id]
                + (dt / inductor.inductance.get()) * voltage;
            let current = Amps::new(current)
                .map_err(|_| TransientError::NonFiniteInductorState(inductor.id.clone()))?;
            let energy = inductor_energy(inductor.inductance.get(), current.get());
            if !energy.is_finite() {
                return Err(TransientError::NonFiniteStoredEnergy(inductor.id.clone()));
            }
            total_inductor_energy += energy;
            if !total_inductor_energy.is_finite() {
                return Err(TransientError::NonFiniteTotalStoredEnergy);
            }
            inductor_currents.insert(inductor.id.clone(), current);
            inductor_energies.insert(
                inductor.id.clone(),
                Joules::new(energy)
                    .map_err(|_| TransientError::NonFiniteStoredEnergy(inductor.id.clone()))?,
            );
            branch_currents.insert(inductor.id.clone(), current);
        }

        Ok(TransientSample {
            time: Seconds::new(time).map_err(|_| TransientError::NonFiniteTime)?,
            node_voltages,
            branch_currents,
            capacitor_voltages,
            capacitor_energies,
            total_capacitor_energy: Joules::new(total_energy)
                .map_err(|_| TransientError::NonFiniteTotalStoredEnergy)?,
            inductor_currents,
            inductor_energies,
            total_inductor_energy: Joules::new(total_inductor_energy)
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

#[derive(Clone, Debug)]
struct Inductor {
    id: String,
    positive: NodeId,
    negative: NodeId,
    inductance: Henries,
    initial_current: Amps,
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
    inductor_currents: BTreeMap<String, Amps>,
    inductor_energies: BTreeMap<String, Joules>,
    total_inductor_energy: Joules,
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

    /// Inductor current, positive from the inductor's positive to negative
    /// terminal.
    pub fn inductor_current(&self, element_id: &str) -> Option<Amps> {
        self.inductor_currents.get(element_id).copied()
    }

    /// Stored magnetic energy `½ L I²` in the named inductor.
    pub fn inductor_energy(&self, element_id: &str) -> Option<Joules> {
        self.inductor_energies.get(element_id).copied()
    }

    /// Sum of stored magnetic energy in all inductors at this sample.
    pub const fn total_inductor_energy(&self) -> Joules {
        self.total_inductor_energy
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
    InvalidInductance {
        element: String,
        henries: f64,
    },
    InconsistentInitialVoltage {
        element: String,
        residual_volts: f64,
    },
    InitialStateKclViolation {
        node: NodeId,
        residual_amps: f64,
    },
    InitialStateUnderdetermined,
    InitialStateSolveFailure(CircuitError),
    NonFiniteInitialVoltageConstraint(String),
    InvalidTimeStep(f64),
    ZeroSteps,
    NoReactiveElements,
    SampleAllocationFailed {
        requested_steps: usize,
        reason: String,
    },
    NonFiniteTime,
    NonFiniteCompanionConductance {
        element: String,
        siemens: f64,
    },
    NonFiniteInductorCompanionConductance {
        element: String,
        siemens: f64,
    },
    NonFiniteCapacitorState(String),
    NonFiniteInductorState(String),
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
            Self::InvalidInductance { element, henries } => write!(
                f,
                "inductor {element:?} requires finite positive inductance, got {henries} H"
            ),
            Self::InconsistentInitialVoltage {
                element,
                residual_volts,
            } => write!(
                f,
                "initial voltage constraint for {element:?} conflicts with the ideal capacitor/source loop by {residual_volts:e} V"
            ),
            Self::InitialStateKclViolation {
                node,
                residual_amps,
            } => write!(
                f,
                "initial inductor currents violate KCL at node {node} by {residual_amps:e} A"
            ),
            Self::InitialStateUnderdetermined => f.write_str(
                "initial algebraic state is underdetermined; add a resistive or ideal-voltage path that fixes it",
            ),
            Self::InitialStateSolveFailure(error) => {
                write!(f, "initial algebraic state solve failed: {error}")
            }
            Self::NonFiniteInitialVoltageConstraint(element) => write!(
                f,
                "initial voltage constraint for {element:?} caused non-finite voltage arithmetic"
            ),
            Self::InvalidTimeStep(seconds) => write!(
                f,
                "backward-Euler timestep must be finite and positive, got {seconds} s"
            ),
            Self::ZeroSteps => f.write_str("transient run requires at least one step"),
            Self::NoReactiveElements => {
                f.write_str("transient run requires at least one capacitor or inductor")
            }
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
            Self::NonFiniteInductorCompanionConductance { element, siemens } => write!(
                f,
                "inductor {element:?} produced unrepresentable backward-Euler companion conductance {siemens} S"
            ),
            Self::NonFiniteCapacitorState(element) => write!(
                f,
                "capacitor {element:?} produced a non-finite voltage or history current"
            ),
            Self::NonFiniteInductorState(element) => write!(
                f,
                "inductor {element:?} produced a non-finite current or history state"
            ),
            Self::NonFiniteAssembledSystem => {
                f.write_str("assembled transient MNA system contains non-finite values")
            }
            Self::NonFiniteBranchCurrent(element) => {
                write!(f, "element {element:?} produced a non-finite branch current")
            }
            Self::NonFiniteStoredEnergy(element) => {
                write!(f, "reactive element {element:?} stored energy is not finite")
            }
            Self::NonFiniteTotalStoredEnergy => {
                f.write_str("total reactive stored energy is not finite")
            }
        }
    }
}

impl std::error::Error for TransientError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Circuit(error) | Self::InitialStateSolveFailure(error) => Some(error),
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

fn inductor_energy(inductance: f64, current: f64) -> f64 {
    0.5 * inductance * current * current
}

fn impose_initial_constraint(
    constraints: &mut WeightedDisjointSets,
    positive: usize,
    negative: usize,
    voltage: f64,
    element: &str,
) -> Result<bool, TransientError> {
    match constraints.impose_difference(positive, negative, voltage) {
        VoltageConstraintResult::Merged => Ok(true),
        VoltageConstraintResult::Redundant => Ok(false),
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

fn stamp_fixed_current(
    rhs: &mut [f64],
    positive: Option<usize>,
    negative: Option<usize>,
    current: f64,
) {
    if let Some(positive) = positive {
        rhs[positive] -= current;
    }
    if let Some(negative) = negative {
        rhs[negative] += current;
    }
}

fn stamp_initial_voltage_constraint(
    coefficients: &mut BTreeMap<(usize, usize), f64>,
    rhs: &mut [f64],
    positive: Option<usize>,
    negative: Option<usize>,
    voltage: f64,
    branch: usize,
    element: &str,
) -> Result<(), CircuitError> {
    stamp_incidence(coefficients, positive, branch, 1.0, element)?;
    stamp_incidence(coefficients, negative, branch, -1.0, element)?;
    rhs[branch] = voltage;
    Ok(())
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

    fn henries(value: f64) -> Henries {
        Henries::new(value).unwrap()
    }

    fn amps(value: f64) -> Amps {
        Amps::new(value).unwrap()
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

    fn rl_step_circuit() -> (LinearRlcCircuit, NodeId) {
        let mut circuit = LinearRlcCircuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let output = circuit.add_node("output").unwrap();
        circuit
            .add_voltage_source("V1", supply.clone(), NodeId::ground(), volts(12.0))
            .unwrap();
        circuit
            .add_resistor("R1", supply, output.clone(), ohms(2.0))
            .unwrap();
        circuit
            .add_inductor(
                "L1",
                output.clone(),
                NodeId::ground(),
                henries(1.0e-3),
                amps(0.0),
            )
            .unwrap();
        (circuit, output)
    }

    #[test]
    fn backward_euler_rl_fixture_matches_discrete_reference_and_signs() {
        // A constant 12 V ideal source drives 2 Ω in series with 1 mH,
        // initially at 0 A. tau=L/R=0.5 ms and I_inf=6 A. The exact discrete
        // backward-Euler current is I_n=I_inf*(1-(1+dt/tau)^(-n)).
        let (circuit, output) = rl_step_circuit();
        let dt = 5.0e-5;
        let steps = 50;
        let samples = circuit.run_backward_euler(seconds(dt), steps).unwrap();
        let final_sample = samples.last().unwrap();
        let tau = 1.0e-3 / 2.0;
        let expected_current = 6.0 * (1.0 - (1.0 + dt / tau).powi(-(steps as i32)));

        assert_eq!(samples.len(), steps);
        assert_eq!(circuit.initial_inductor_current("L1"), Some(amps(0.0)));
        assert_eq!(final_sample.time(), seconds(dt * steps as f64));
        assert!(
            (final_sample.inductor_current("L1").unwrap().get() - expected_current).abs() < 1.0e-12
        );
        assert!(final_sample.componentwise_backward_error() <= MAX_COMPONENTWISE_BACKWARD_ERROR);

        let inductor_current = final_sample.branch_current("L1").unwrap().get();
        let resistor_current = final_sample.branch_current("R1").unwrap().get();
        let source_current = final_sample.branch_current("V1").unwrap().get();
        assert!((inductor_current - resistor_current).abs() < 1.0e-13);
        assert!((source_current + inductor_current).abs() < 1.0e-13);
        assert!(
            inductor_current > 0.0,
            "inductor current is positive p -> n"
        );
        assert!(
            source_current < 0.0,
            "source supplies current into the circuit"
        );
        let expected_voltage = 12.0 - 2.0 * expected_current;
        assert!(
            (final_sample.node_voltage(&output).unwrap().get() - expected_voltage).abs() < 1.0e-12
        );
        let expected_energy = 0.5 * 1.0e-3 * expected_current * expected_current;
        assert!(
            (final_sample.inductor_energy("L1").unwrap().get() - expected_energy).abs() < 1.0e-15,
            "stored energy error must be within f64 roundoff at this scale"
        );
        assert!((final_sample.total_inductor_energy().get() - expected_energy).abs() < 1.0e-15);
    }

    #[test]
    fn backward_euler_rl_transient_converges_toward_continuous_analytic_solution() {
        // Continuous reference: I(t)=6*(1-exp(-t/tau)) at t=10*tau.
        // Backward Euler is first-order; the stated bounds include its
        // truncation error plus negligible f64 roundoff for this scale.
        let (circuit, _) = rl_step_circuit();
        let tau: f64 = 1.0e-3 / 2.0;
        let t_end: f64 = 10.0 * tau;
        let analytic = 6.0 * (1.0 - (-t_end / tau).exp());
        let coarse_dt = tau / 10.0;
        let fine_dt = tau / 100.0;
        let coarse = circuit.run_backward_euler(seconds(coarse_dt), 100).unwrap();
        let fine = circuit.run_backward_euler(seconds(fine_dt), 1_000).unwrap();
        let coarse_current = coarse.last().unwrap().inductor_current("L1").unwrap().get();
        let fine_current = fine.last().unwrap().inductor_current("L1").unwrap().get();
        let coarse_error = (coarse_current - analytic).abs();
        let fine_error = (fine_current - analytic).abs();

        assert!(coarse_error < 1.1e-3, "coarse error {coarse_error:e} A");
        assert!(fine_error < 1.6e-5, "fine error {fine_error:e} A");
        assert!(fine_error < coarse_error);
    }

    #[test]
    fn backward_euler_series_rlc_current_converges_to_underdamped_reference() {
        // A 1 V step drives series R=1 Ω, L=1 H, C=1 F, with zero initial
        // capacitor voltage and inductor current. It is underdamped with
        // alpha=0.5 s⁻¹ and omega_d=sqrt(0.75) rad/s. The continuous step
        // current is V/(L*omega_d)*exp(-alpha*t)*sin(omega_d*t). This checks
        // first-order timestep convergence; tolerances bound BE truncation at
        // t=0.5 s and leave ample margin for f64 roundoff.
        let mut circuit = LinearRlcCircuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let coil = circuit.add_node("coil").unwrap();
        let output = circuit.add_node("output").unwrap();
        circuit
            .add_voltage_source("V1", supply.clone(), NodeId::ground(), volts(1.0))
            .unwrap();
        circuit
            .add_resistor("R1", supply, coil.clone(), ohms(1.0))
            .unwrap();
        circuit
            .add_inductor("L1", coil.clone(), output.clone(), henries(1.0), amps(0.0))
            .unwrap();
        circuit
            .add_capacitor("C1", output, NodeId::ground(), farads(1.0), volts(0.0))
            .unwrap();

        let alpha: f64 = 0.5;
        let omega_d: f64 = 0.75_f64.sqrt();
        let t_end: f64 = 0.5;
        let analytic = (-alpha * t_end).exp() * (omega_d * t_end).sin() / omega_d;
        let coarse = circuit.run_backward_euler(seconds(1.0e-2), 50).unwrap();
        let fine = circuit.run_backward_euler(seconds(5.0e-3), 100).unwrap();
        let coarse_sample = coarse.last().unwrap();
        let fine_sample = fine.last().unwrap();
        let coarse_current = coarse_sample.inductor_current("L1").unwrap().get();
        let fine_current = fine_sample.inductor_current("L1").unwrap().get();
        let coarse_error = (coarse_current - analytic).abs();
        let fine_error = (fine_current - analytic).abs();

        assert!(coarse_error < 2.5e-3, "coarse error {coarse_error:e} A");
        assert!(fine_error < 1.3e-3, "fine error {fine_error:e} A");
        assert!(fine_error < coarse_error, "fine error must improve");
        for sample in [coarse_sample, fine_sample] {
            let current = sample.inductor_current("L1").unwrap().get();
            assert!((sample.branch_current("R1").unwrap().get() - current).abs() < 2.0e-12);
            assert!((sample.branch_current("C1").unwrap().get() - current).abs() < 2.0e-12);
        }
    }

    #[test]
    fn rl_decay_uses_signed_initial_current_and_stored_energy() {
        // With no source, an initial +2 A inductor current decays through the
        // 4 Ω resistor. The exact BE update is I_n=I_0/(1+dt/tau).
        let mut circuit = LinearRlcCircuit::new();
        let output = circuit.add_node("output").unwrap();
        circuit
            .add_resistor("R1", output.clone(), NodeId::ground(), ohms(4.0))
            .unwrap();
        circuit
            .add_inductor(
                "L1",
                output.clone(),
                NodeId::ground(),
                henries(2.0e-3),
                amps(2.0),
            )
            .unwrap();
        let dt = 2.5e-4;
        let tau = 2.0e-3 / 4.0;
        let sample = circuit
            .run_backward_euler(seconds(dt), 1)
            .unwrap()
            .remove(0);
        let expected = 2.0 / (1.0 + dt / tau);
        assert!((sample.inductor_current("L1").unwrap().get() - expected).abs() < 1.0e-14);
        assert!((sample.branch_current("R1").unwrap().get() + expected).abs() < 1.0e-14);
        let energy = 0.5 * 2.0e-3 * expected * expected;
        assert!(
            (sample.inductor_energy("L1").unwrap().get() - energy).abs() < 1.0e-15,
            "stored energy error must be within f64 roundoff at this scale"
        );
        assert!(sample.node_voltage(&output).unwrap().get() < 0.0);
    }

    #[test]
    fn rejects_isolated_inductor_with_unbalanced_initial_current_before_stepping() {
        // With no resistor or ideal voltage branch, +1 A through this lone
        // inductor leaves its node with no path to balance KCL. A transient
        // companion would otherwise fabricate a -100 V first-step impulse
        // for dt=10 ms and erase the initial magnetic energy.
        let mut circuit = LinearRlcCircuit::new();
        let node = circuit.add_node("n").unwrap();
        circuit
            .add_inductor(
                "L1",
                node.clone(),
                NodeId::ground(),
                henries(1.0),
                amps(1.0),
            )
            .unwrap();

        assert_eq!(
            circuit.run_backward_euler(seconds(1.0e-2), 1),
            Err(TransientError::InitialStateKclViolation {
                node,
                residual_amps: 1.0,
            })
        );
    }

    #[test]
    fn voltage_source_branch_can_balance_closed_inductor_initial_current() {
        // The ideal 5 V source shares the inductor terminals. Its branch
        // current can balance the declared +1 A inductor current at t=0.
        let mut circuit = LinearRlcCircuit::new();
        let node = circuit.add_node("n").unwrap();
        circuit
            .add_voltage_source("V1", node.clone(), NodeId::ground(), volts(5.0))
            .unwrap();
        circuit
            .add_inductor(
                "L1",
                node.clone(),
                NodeId::ground(),
                henries(1.0),
                amps(1.0),
            )
            .unwrap();

        let sample = circuit
            .run_backward_euler(seconds(1.0e-2), 1)
            .unwrap()
            .remove(0);
        assert_eq!(sample.node_voltage(&node), Some(volts(5.0)));
        assert!(
            (sample.branch_current("V1").unwrap().get()
                + sample.branch_current("L1").unwrap().get())
            .abs()
                < 1.0e-14
        );
        assert!(sample.branch_current("L1").unwrap().get() > 1.0);
    }

    #[test]
    fn compatible_current_source_balances_inductor_initial_current() {
        // I1 is referenced n -> ground at -1 A, so its physical current is
        // ground -> n and balances L1's declared +1 A n -> ground current.
        // The parallel resistor gives the zero-time MNA state a determined
        // voltage; because the currents balance, its current and node voltage
        // are both zero. Successful execution demonstrates t=0 acceptance.
        let mut circuit = LinearRlcCircuit::new();
        let node = circuit.add_node("n").unwrap();
        circuit
            .add_resistor("R1", node.clone(), NodeId::ground(), ohms(5.0))
            .unwrap();
        circuit
            .add_current_source("I1", node.clone(), NodeId::ground(), amps(-1.0))
            .unwrap();
        circuit
            .add_inductor(
                "L1",
                node.clone(),
                NodeId::ground(),
                henries(1.0),
                amps(1.0),
            )
            .unwrap();

        let sample = circuit
            .run_backward_euler(seconds(1.0e-3), 1)
            .unwrap()
            .remove(0);
        assert_eq!(sample.branch_current("I1"), Some(amps(-1.0)));
        assert_eq!(sample.branch_current("L1"), Some(amps(1.0)));
        assert!(sample.branch_current("R1").unwrap().get().abs() < 1.0e-14);
        assert!(sample.node_voltage(&node).unwrap().get().abs() < 1.0e-14);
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
        assert!(matches!(
            circuit.add_inductor(
                "Lbad",
                node.clone(),
                NodeId::ground(),
                henries(0.0),
                amps(0.0)
            ),
            Err(TransientError::InvalidInductance { .. })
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

        let mut no_reactive_elements = LinearRlcCircuit::new();
        no_reactive_elements.add_node("n").unwrap();
        assert_eq!(
            no_reactive_elements.run_backward_euler(seconds(1.0e-3), 1),
            Err(TransientError::NoReactiveElements)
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

    #[test]
    fn reports_unrepresentable_inductor_companion_conductance() {
        let mut circuit = LinearRlcCircuit::new();
        let node = circuit.add_node("n").unwrap();
        circuit
            .add_resistor("R1", node.clone(), NodeId::ground(), ohms(1.0))
            .unwrap();
        circuit
            .add_inductor(
                "L1",
                node,
                NodeId::ground(),
                henries(f64::MIN_POSITIVE),
                amps(0.0),
            )
            .unwrap();

        assert_eq!(
            circuit.run_backward_euler(seconds(f64::MAX), 1),
            Err(TransientError::NonFiniteInductorCompanionConductance {
                element: "L1".into(),
                siemens: f64::INFINITY,
            })
        );
    }
}
