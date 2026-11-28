//! Headless, linear circuit analysis using modified nodal analysis (MNA).
//!
//! The DC solver supports ideal independent voltage and current sources,
//! positive resistors, and an explicit ground reference. The isolated
//! [`transient`] module adds fixed-step backward-Euler RC/RL/RLC analysis for
//! linear elements. Neither path supports nonlinear components, adaptive
//! stepping, or SPICE netlist compatibility.

mod transient;

pub use transient::{
    LinearRcCircuit, LinearRlcCircuit, TransientEnergyBalance, TransientError, TransientSample,
};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use electrocad_units::{Amps, Ohms, Volts};
use faer::col::Col;
use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};

/// Maximum accepted componentwise backward error for the assembled system.
/// The dimensionless per-equation check prevents a large-scale row from hiding
/// an inaccurate smaller row. Poorly conditioned systems may still have a
/// small backward error.
pub const MAX_COMPONENTWISE_BACKWARD_ERROR: f64 = 1.0e-12;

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

/// A circuit made from independent sources and linear resistors.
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

    /// Solves the linear DC circuit and checks the result against the original
    /// pre-factorization equations using an independent componentwise backward
    /// error.
    pub fn solve_dc(&self) -> Result<DcSolution, CircuitError> {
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
            return Err(CircuitError::SingularOrIllConditioned);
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
                Element::Resistor { .. } | Element::VoltageSource { .. }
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

    /// Maximum per-equation backward error
    /// `max_i |b_i - (Ax)_i| / (|b_i| + Σ_j |A_ij x_j|)`.
    ///
    /// This is dimensionless and cannot be dominated by the voltage/current
    /// scale of unrelated MNA rows. It does not by itself guarantee a small
    /// solution error for an ill-conditioned matrix.
    pub const fn componentwise_backward_error(&self) -> f64 {
        self.componentwise_backward_error
    }

    /// Number of voltage and non-ground node unknowns.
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
    SingularOrIllConditioned,
    NonFiniteAssembledSystem,
    NonFiniteSolution,
    SparseBackendFailure(String),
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
            Self::SingularOrIllConditioned => {
                f.write_str("the sparse MNA system is singular or numerically ill-conditioned")
            }
            Self::NonFiniteAssembledSystem => {
                f.write_str("assembled MNA system contains non-finite values")
            }
            Self::NonFiniteSolution => f.write_str("the MNA solve produced a non-finite solution"),
            Self::SparseBackendFailure(message) => write!(f, "sparse LU backend failed: {message}"),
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
}

impl Element {
    fn id(&self) -> &str {
        match self {
            Self::Resistor { id, .. }
            | Self::VoltageSource { id, .. }
            | Self::CurrentSource { id, .. } => id,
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
        faer::sparse::linalg::LuError::SymbolicSingular { .. } => {
            CircuitError::SingularOrIllConditioned
        }
        faer::sparse::linalg::LuError::Generic(error) => {
            CircuitError::SparseBackendFailure(error.to_string())
        }
    })?;
    let right_hand_side = Col::from_fn(dimension, |index| rhs[index]);
    let solution = factorization.solve(&right_hand_side);
    let solution: Vec<f64> = (0..dimension).map(|index| solution[index]).collect();
    if solution.iter().any(|value| !value.is_finite()) {
        return Err(CircuitError::SingularOrIllConditioned);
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

    fn close(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "actual {actual:.16e}, expected {expected:.16e}, tolerance {tolerance:.2e}"
        );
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
    fn reports_non_finite_rank_deficient_sparse_lu_result_as_singular() {
        let entries = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 2.0), (1, 1, 2.0)];
        let result = solve_sparse_lu(2, &entries, &[1.0, 2.0]);
        assert_eq!(result, Err(CircuitError::SingularOrIllConditioned));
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
