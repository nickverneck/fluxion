//! Backward-Euler simulation for linear RLC networks and a bounded
//! fixed-temperature Shockley-diode path.
//!
//! This is a deliberately limited transient path. Resistors and independent
//! sources share the DC circuit model; capacitors and inductors add
//! backward-Euler companion models and history terms at each step. The linear
//! path supports fixed schedules and local error-controlled stepping for
//! constant or bounded piecewise-linear independent voltage/current sources.
//! The same adaptive loop supports the bounded fixed-temperature Shockley
//! path, with explicit Newton controls. Adaptive trials commit two actual
//! half-step samples on acceptance. Each
//! sample exposes its interval energy balance, including backward-Euler
//! numerical dissipation. LinearRlcCircuit remains linear-only. The separate
//! ShockleyRlcCircuit adds fixed-temperature Shockley diodes with optional
//! lumped series resistance, without junction capacitance, reverse breakdown,
//! charge storage, temperature feedback, or thermal coupling.

mod coupling;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use electrocad_units::{Amps, Farads, Henries, Joules, Kelvins, Ohms, Seconds, Volts, Webers};

use super::{
    componentwise_backward_error, node_index, node_voltage, shockley_current_and_conductance,
    shockley_terminal_evaluation, solve_sparse_lu, stamp_conductance, stamp_incidence,
    terminal_index, Circuit, CircuitError, DcNewtonFailureDiagnostics, DcNewtonOptions,
    DisjointSets, Element, NodeId, VoltageConstraintResult, WeightedDisjointSets,
    MAX_COMPONENTWISE_BACKWARD_ERROR,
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
    voltage_waveforms: BTreeMap<String, PiecewiseLinearVoltageWaveform>,
    current_waveforms: BTreeMap<String, PiecewiseLinearCurrentWaveform>,
}

/// Scheduled transition of a resistor to a positive finite on/off resistance.
/// The initial state is the circuit's declared resistance. A sample at the
/// event reports the left limit. The new resistance applies immediately after
/// it, preserving capacitor voltage and inductor current without an impulse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResistanceSwitch<'a> {
    pub time: Seconds,
    pub resistor: &'a str,
    pub resistance: Ohms,
}

/// Explicit controls for adaptive linear backward-Euler integration.
///
/// `initial_step`, `min_trial_step`, and `max_trial_step` describe the span of
/// one step-doubling trial. An accepted trial commits two half-step BE samples.
/// The minimum applies to controller-selected trial spans; a shorter span is
/// permitted only when synchronizing exactly to a switch, PWL knot or the requested
/// end time. Voltage and current absolute tolerances retain their SI units;
/// the relative tolerance is dimensionless. This local estimator does not
/// guarantee global error bounds for every stiff circuit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdaptiveBackwardEulerOptions {
    initial_step: Seconds,
    min_trial_step: Seconds,
    max_trial_step: Seconds,
    voltage_absolute_tolerance: Volts,
    current_absolute_tolerance: Amps,
    relative_tolerance: f64,
    max_rejections_per_trial: usize,
}

impl AdaptiveBackwardEulerOptions {
    /// Creates explicit adaptive BE controls. All timestep and tolerance
    /// quantities must be finite and positive, and
    /// `min_trial_step <= initial_step <= max_trial_step`.
    pub fn new(
        initial_step: Seconds,
        min_trial_step: Seconds,
        max_trial_step: Seconds,
        voltage_absolute_tolerance: Volts,
        current_absolute_tolerance: Amps,
        relative_tolerance: f64,
        max_rejections_per_trial: usize,
    ) -> Result<Self, TransientError> {
        for (name, value) in [
            ("initial_step", initial_step.get()),
            ("min_trial_step", min_trial_step.get()),
            ("max_trial_step", max_trial_step.get()),
            (
                "voltage_absolute_tolerance",
                voltage_absolute_tolerance.get(),
            ),
            (
                "current_absolute_tolerance",
                current_absolute_tolerance.get(),
            ),
            ("relative_tolerance", relative_tolerance),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(TransientError::InvalidAdaptiveOption { name, value });
            }
        }
        if min_trial_step.get() > initial_step.get() || initial_step.get() > max_trial_step.get() {
            return Err(TransientError::InvalidAdaptiveStepOrdering {
                initial_step: initial_step.get(),
                min_trial_step: min_trial_step.get(),
                max_trial_step: max_trial_step.get(),
            });
        }
        if max_rejections_per_trial == 0 {
            return Err(TransientError::InvalidAdaptiveRejectionLimit);
        }
        Ok(Self {
            initial_step,
            min_trial_step,
            max_trial_step,
            voltage_absolute_tolerance,
            current_absolute_tolerance,
            relative_tolerance,
            max_rejections_per_trial,
        })
    }

    /// Initial step-doubling trial span.
    pub const fn initial_step(self) -> Seconds {
        self.initial_step
    }

    /// Smallest controller-selected trial span.
    pub const fn min_trial_step(self) -> Seconds {
        self.min_trial_step
    }

    /// Largest step-doubling trial span.
    pub const fn max_trial_step(self) -> Seconds {
        self.max_trial_step
    }

    /// Absolute voltage error scale in volts.
    pub const fn voltage_absolute_tolerance(self) -> Volts {
        self.voltage_absolute_tolerance
    }

    /// Absolute current error scale in amperes.
    pub const fn current_absolute_tolerance(self) -> Amps {
        self.current_absolute_tolerance
    }

    /// Dimensionless relative error scale.
    pub const fn relative_tolerance(self) -> f64 {
        self.relative_tolerance
    }

    /// Maximum rejected trial spans allowed consecutively at one simulation
    /// time. If a later retry is also rejected, the runner returns an error.
    pub const fn max_rejections_per_trial(self) -> usize {
        self.max_rejections_per_trial
    }
}

/// A continuous, piecewise-linear voltage source waveform.
///
/// Knots use SI seconds and volts. The first knot must be at `t = 0`, later
/// knot times must be strictly increasing, and at least two knots are
/// required. Interpolation is linear between knots; extrapolation and
/// discontinuous steps are not supported.
#[derive(Clone, Debug, PartialEq)]
pub struct PiecewiseLinearVoltageWaveform {
    knots: Vec<(Seconds, Volts)>,
}

impl PiecewiseLinearVoltageWaveform {
    /// Validates and stores an owned sequence of `(time, voltage)` knots.
    pub fn new(knots: Vec<(Seconds, Volts)>) -> Result<Self, TransientError> {
        if knots.len() < 2 {
            return Err(TransientError::InvalidVoltageWaveform(
                "at least two knots are required".to_owned(),
            ));
        }
        for (index, (time, voltage)) in knots.iter().enumerate() {
            let seconds = time.get();
            let volts = voltage.get();
            if !seconds.is_finite() || seconds < 0.0 {
                return Err(TransientError::InvalidVoltageWaveform(format!(
                    "knot {index} time must be finite and nonnegative, got {seconds} s"
                )));
            }
            if !volts.is_finite() {
                return Err(TransientError::InvalidVoltageWaveform(format!(
                    "knot {index} voltage must be finite, got {volts} V"
                )));
            }
            if index == 0 && seconds != 0.0 {
                return Err(TransientError::InvalidVoltageWaveform(format!(
                    "first knot must be at t = 0 s, got {seconds} s"
                )));
            }
            if index > 0 && seconds <= knots[index - 1].0.get() {
                return Err(TransientError::InvalidVoltageWaveform(format!(
                    "knot {index} time {seconds} s must be greater than the previous knot time {} s",
                    knots[index - 1].0.get()
                )));
            }
        }
        Ok(Self { knots })
    }

    /// The validated time/voltage knots, in order.
    pub fn knots(&self) -> &[(Seconds, Volts)] {
        &self.knots
    }

    fn final_time(&self) -> f64 {
        self.knots
            .last()
            .expect("validated waveform has knots")
            .0
            .get()
    }

    fn value_at(&self, time: f64) -> f64 {
        let upper = self
            .knots
            .partition_point(|(knot_time, _)| knot_time.get() < time);
        if upper == 0 {
            return self.knots[0].1.get();
        }
        if upper < self.knots.len() && self.knots[upper].0.get() == time {
            return self.knots[upper].1.get();
        }
        if upper == self.knots.len() {
            return self.knots[self.knots.len() - 1].1.get();
        }
        let (start_time, start_voltage) = self.knots[upper - 1];
        let (end_time, end_voltage) = self.knots[upper];
        if time == start_time.get() {
            return start_voltage.get();
        }
        let fraction = (time - start_time.get()) / (end_time.get() - start_time.get());
        let start = start_voltage.get();
        let end = end_voltage.get();
        // Opposite-sign endpoints can overflow in `end - start`; same-sign
        // endpoints have a finite difference and the usual lerp is stable.
        if start.is_sign_negative() != end.is_sign_negative() {
            (1.0 - fraction) * start + fraction * end
        } else {
            start + fraction * (end - start)
        }
    }
}

/// A continuous, piecewise-linear current source waveform.
///
/// Knots use SI seconds and amperes. The first knot must be at `t = 0`, later
/// knot times must be strictly increasing, and at least two knots are
/// required. Interpolation is linear between knots; extrapolation and
/// discontinuous steps are not supported.
#[derive(Clone, Debug, PartialEq)]
pub struct PiecewiseLinearCurrentWaveform {
    knots: Vec<(Seconds, Amps)>,
}

impl PiecewiseLinearCurrentWaveform {
    /// Validates and stores an owned sequence of `(time, current)` knots.
    pub fn new(knots: Vec<(Seconds, Amps)>) -> Result<Self, TransientError> {
        if knots.len() < 2 {
            return Err(TransientError::InvalidCurrentWaveform(
                "at least two knots are required".to_owned(),
            ));
        }
        for (index, (time, current)) in knots.iter().enumerate() {
            let seconds = time.get();
            let amperes = current.get();
            if !seconds.is_finite() || seconds < 0.0 {
                return Err(TransientError::InvalidCurrentWaveform(format!(
                    "knot {index} time must be finite and nonnegative, got {seconds} s"
                )));
            }
            if !amperes.is_finite() {
                return Err(TransientError::InvalidCurrentWaveform(format!(
                    "knot {index} current must be finite, got {amperes} A"
                )));
            }
            if index == 0 && seconds != 0.0 {
                return Err(TransientError::InvalidCurrentWaveform(format!(
                    "first knot must be at t = 0 s, got {seconds} s"
                )));
            }
            if index > 0 && seconds <= knots[index - 1].0.get() {
                return Err(TransientError::InvalidCurrentWaveform(format!(
                    "knot {index} time {seconds} s must be greater than the previous knot time {} s",
                    knots[index - 1].0.get()
                )));
            }
        }
        Ok(Self { knots })
    }

    /// The validated time/current knots, in order.
    pub fn knots(&self) -> &[(Seconds, Amps)] {
        &self.knots
    }

    fn final_time(&self) -> f64 {
        self.knots
            .last()
            .expect("validated waveform has knots")
            .0
            .get()
    }

    fn value_at(&self, time: f64) -> f64 {
        let upper = self
            .knots
            .partition_point(|(knot_time, _)| knot_time.get() < time);
        if upper == 0 {
            return self.knots[0].1.get();
        }
        if upper < self.knots.len() && self.knots[upper].0.get() == time {
            return self.knots[upper].1.get();
        }
        if upper == self.knots.len() {
            return self.knots[self.knots.len() - 1].1.get();
        }
        let (start_time, start_current) = self.knots[upper - 1];
        let (end_time, end_current) = self.knots[upper];
        let fraction = (time - start_time.get()) / (end_time.get() - start_time.get());
        let start = start_current.get();
        let end = end_current.get();
        if start.is_sign_negative() != end.is_sign_negative() {
            (1.0 - fraction) * start + fraction * end
        } else {
            start + fraction * (end - start)
        }
    }
}

/// Backward-Euler linear transient circuit. The former `LinearRcCircuit` name
/// remains as a source-compatible alias.
pub type LinearRcCircuit = LinearRlcCircuit;

/// A backward-Euler RLC circuit with fixed-temperature Shockley diodes and
/// optional lumped series resistance.
///
/// This separate type preserves the linear-only contract of
/// LinearRlcCircuit. Diode voltage differences at the initial state must be
/// fixed by ideal voltage sources and/or declared capacitor initial voltages.
/// Bounded continuous PWL source waveforms are supported by the waveform
/// runner. It also supports local step-doubled error control; accepted trials
/// emit two backward-Euler half-step samples. Switching events are not
/// supported. The model has no junction capacitance, charge storage, reverse
/// breakdown, or temperature dependence.
#[derive(Clone, Debug, Default)]
pub struct ShockleyRlcCircuit {
    circuit: LinearRlcCircuit,
}

impl ShockleyRlcCircuit {
    /// Creates an empty diode-capable RLC transient circuit.
    pub fn new() -> Self {
        Self::default()
    }

    /// Declares a unique non-ground node.
    pub fn add_node(&mut self, name: impl AsRef<str>) -> Result<NodeId, CircuitError> {
        self.circuit.add_node(name)
    }

    /// Adds a positive resistor. Its reported branch current is positive from
    /// positive to negative.
    pub fn add_resistor(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        resistance: Ohms,
    ) -> Result<(), CircuitError> {
        self.circuit
            .add_resistor(id, positive, negative, resistance)
    }

    /// Adds an ideal voltage source with constraint
    /// V(positive) - V(negative) = voltage. Its branch current is positive
    /// from positive to negative.
    pub fn add_voltage_source(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        voltage: Volts,
    ) -> Result<(), CircuitError> {
        self.circuit
            .add_voltage_source(id, positive, negative, voltage)
    }

    /// Adds an ideal voltage source driven by a bounded piecewise-linear
    /// waveform. Its first knot supplies the initial `t = 0` voltage for
    /// initial voltage constraints. Use
    /// [`Self::run_backward_euler_with_waveforms`] to simulate it; the fixed-
    /// step runner explicitly rejects waveform sources.
    pub fn add_piecewise_linear_voltage_source(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        waveform: PiecewiseLinearVoltageWaveform,
    ) -> Result<(), CircuitError> {
        self.circuit
            .add_piecewise_linear_voltage_source(id, positive, negative, waveform)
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
        self.circuit
            .add_current_source(id, positive, negative, current)
    }

    /// Adds an ideal current source driven by a bounded piecewise-linear
    /// waveform. Positive current flows from `positive` to `negative`; its
    /// first knot supplies the initial `t = 0` KCL value. Use
    /// [`Self::run_backward_euler_with_waveforms`] to simulate it; the fixed-
    /// step runner explicitly rejects waveform sources.
    pub fn add_piecewise_linear_current_source(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        waveform: PiecewiseLinearCurrentWaveform,
    ) -> Result<(), CircuitError> {
        self.circuit
            .add_piecewise_linear_current_source(id, positive, negative, waveform)
    }

    /// Adds a capacitor with an explicit initial terminal voltage.
    pub fn add_capacitor(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        capacitance: Farads,
        initial_voltage: Volts,
    ) -> Result<(), TransientError> {
        self.circuit
            .add_capacitor(id, positive, negative, capacitance, initial_voltage)
    }

    /// Adds an inductor with an explicit initial current, positive from
    /// positive to negative.
    pub fn add_inductor(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        inductance: Henries,
        initial_current: Amps,
    ) -> Result<(), TransientError> {
        self.circuit
            .add_inductor(id, positive, negative, inductance, initial_current)
    }

    /// Adds a zero-series-resistance fixed-temperature Shockley diode with
    /// anode-to-cathode current I = Is * expm1(Vd / (n kT/q)).
    ///
    /// This method sets series resistance to zero. The model excludes reverse
    /// breakdown, junction capacitance, charge storage, temperature dependence,
    /// and self-heating.
    pub fn add_shockley_diode(
        &mut self,
        id: impl AsRef<str>,
        anode: NodeId,
        cathode: NodeId,
        saturation_current: Amps,
        emission_coefficient: f64,
        temperature: Kelvins,
    ) -> Result<(), CircuitError> {
        self.circuit.network.add_shockley_diode(
            id,
            anode,
            cathode,
            saturation_current,
            emission_coefficient,
            temperature,
        )
    }

    /// Adds a fixed-temperature Shockley diode with an ohmic series resistance.
    /// The resistance is lumped in series with the junction and its heat is
    /// reported separately from junction conduction heat.
    #[allow(clippy::too_many_arguments)]
    pub fn add_shockley_diode_with_series_resistance(
        &mut self,
        id: impl AsRef<str>,
        anode: NodeId,
        cathode: NodeId,
        saturation_current: Amps,
        emission_coefficient: f64,
        temperature: Kelvins,
        series_resistance: Ohms,
    ) -> Result<(), CircuitError> {
        self.circuit
            .network
            .add_shockley_diode_with_series_resistance(
                id,
                anode,
                cathode,
                saturation_current,
                emission_coefficient,
                temperature,
                series_resistance,
            )
    }

    /// Returns the declared initial capacitor voltage in the diode-capable
    /// circuit.
    pub fn initial_capacitor_voltage(&self, element_id: &str) -> Option<Volts> {
        self.circuit.initial_capacitor_voltage(element_id)
    }

    /// Returns the declared initial inductor current in the diode-capable
    /// circuit.
    pub fn initial_inductor_current(&self, element_id: &str) -> Option<Amps> {
        self.circuit.initial_inductor_current(element_id)
    }

    /// Runs exactly steps fixed-size backward-Euler steps from the declared
    /// capacitor voltages and inductor currents.
    ///
    /// Each sample is at the end of a completed step. Initial diode terminal
    /// voltage differences must be fixed by the ideal voltage-constraint
    /// graph formed from ideal voltage sources and declared capacitor
    /// voltages; unsupported unconstrained diode initial voltages are rejected
    /// explicitly. This is not general SPICE or a general nonlinear transient
    /// solver.
    pub fn run_backward_euler(
        &self,
        time_step: Seconds,
        steps: usize,
    ) -> Result<Vec<TransientSample>, TransientError> {
        self.circuit
            .run_backward_euler_impl(time_step, steps, DcNewtonOptions::default(), true)
    }

    /// Runs with explicit safeguarded-Newton options for the nonlinear
    /// backward-Euler equations.
    pub fn run_backward_euler_with_options(
        &self,
        time_step: Seconds,
        steps: usize,
        options: DcNewtonOptions,
    ) -> Result<Vec<TransientSample>, TransientError> {
        self.circuit
            .run_backward_euler_impl(time_step, steps, options, true)
    }

    /// Runs Shockley-capable backward-Euler transients with bounded
    /// piecewise-linear source waveforms. Nominal steps are anchored at
    /// integer multiples of `max_step`; every source knot and `end_time` is
    /// inserted as an endpoint, so no step crosses a waveform slope change.
    /// Every waveform must cover the final time. No extrapolation, switching,
    /// or synthesized `t = 0` sample is provided.
    ///
    /// This model retains the fixed-temperature Shockley assumptions: no
    /// junction capacitance or charge storage, reverse breakdown,
    /// temperature dependence, or switching events. Source work uses the
    /// existing backward-Euler endpoint quadrature `-h * v_n * i_n`; it
    /// preserves the discrete energy balance and approximates continuous work
    /// for linearly varying sources.
    pub fn run_backward_euler_with_waveforms(
        &self,
        max_step: Seconds,
        end_time: Seconds,
    ) -> Result<Vec<TransientSample>, TransientError> {
        self.circuit.run_backward_euler_with_waveforms_impl(
            max_step,
            end_time,
            DcNewtonOptions::default(),
            true,
        )
    }

    /// Runs an error-controlled backward-Euler simulation of the bounded
    /// fixed-temperature Shockley model with constant sources. Each accepted
    /// trial commits two real half-step samples, including separate diode
    /// junction and series-resistance heat. The step-doubling estimate is a
    /// local error control, not a global accuracy guarantee or general
    /// nonlinear DAE solver. Newton or MNA failures are returned directly.
    pub fn run_adaptive_backward_euler(
        &self,
        end_time: Seconds,
        options: AdaptiveBackwardEulerOptions,
    ) -> Result<Vec<TransientSample>, TransientError> {
        self.run_adaptive_backward_euler_with_newton_options(
            end_time,
            options,
            DcNewtonOptions::default(),
        )
    }

    /// Runs adaptive backward Euler with explicit safeguarded-Newton options.
    pub fn run_adaptive_backward_euler_with_newton_options(
        &self,
        end_time: Seconds,
        options: AdaptiveBackwardEulerOptions,
        newton_options: DcNewtonOptions,
    ) -> Result<Vec<TransientSample>, TransientError> {
        self.circuit.run_adaptive_backward_euler_impl(
            end_time,
            options,
            false,
            true,
            newton_options,
            &[],
        )
    }

    /// Runs adaptive backward Euler for bounded PWL voltage/current sources
    /// and the fixed-temperature Shockley model. Trials stop at each exact
    /// waveform knot and the requested end time. Every waveform must cover the
    /// run, and source work uses backward-Euler endpoint quadrature on each
    /// accepted half-step.
    pub fn run_adaptive_backward_euler_with_waveforms(
        &self,
        end_time: Seconds,
        options: AdaptiveBackwardEulerOptions,
    ) -> Result<Vec<TransientSample>, TransientError> {
        self.run_adaptive_backward_euler_with_waveforms_and_newton_options(
            end_time,
            options,
            DcNewtonOptions::default(),
        )
    }

    /// Runs adaptive waveform transients with explicit safeguarded-Newton
    /// options. Newton/MNA failures propagate and are not reclassified as
    /// timestep rejections.
    pub fn run_adaptive_backward_euler_with_waveforms_and_newton_options(
        &self,
        end_time: Seconds,
        options: AdaptiveBackwardEulerOptions,
        newton_options: DcNewtonOptions,
    ) -> Result<Vec<TransientSample>, TransientError> {
        self.circuit.run_adaptive_backward_euler_impl(
            end_time,
            options,
            true,
            true,
            newton_options,
            &[],
        )
    }
}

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

    /// Adds an ideal voltage source driven by a bounded piecewise-linear
    /// waveform. The first knot supplies the source's initial `t = 0` voltage,
    /// so existing initial capacitor/source consistency checks still apply.
    /// Waveforms are transient-only and cannot be run through the fixed-step
    /// [`Self::run_backward_euler`] method.
    pub fn add_piecewise_linear_voltage_source(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        waveform: PiecewiseLinearVoltageWaveform,
    ) -> Result<(), CircuitError> {
        let id = id.as_ref();
        let initial_voltage = waveform.knots[0].1;
        self.network
            .add_voltage_source(id, positive, negative, initial_voltage)?;
        self.voltage_waveforms.insert(id.to_owned(), waveform);
        Ok(())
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

    /// Adds an ideal current source driven by a bounded piecewise-linear
    /// waveform. Positive current flows from `positive` to `negative`. The
    /// first knot supplies the initial `t = 0` value, so existing initial-state
    /// KCL checks use the declared starting current. Waveforms are transient-
    /// only and cannot be run through the fixed-step [`Self::run_backward_euler`]
    /// method.
    pub fn add_piecewise_linear_current_source(
        &mut self,
        id: impl AsRef<str>,
        positive: NodeId,
        negative: NodeId,
        waveform: PiecewiseLinearCurrentWaveform,
    ) -> Result<(), CircuitError> {
        let id = id.as_ref();
        let initial_current = waveform.knots[0].1;
        self.network
            .add_current_source(id, positive, negative, initial_current)?;
        self.current_waveforms.insert(id.to_owned(), waveform);
        Ok(())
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
            partner: None,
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
    /// underdetermined states are rejected before stepping. This fixed-step
    /// runner does not support waveform sources; use
    /// [`Self::run_backward_euler_with_waveforms`] for bounded PWL sources.
    /// Switching events are not supported. All samples are headless and
    /// independent of wall-clock or render time.
    pub fn run_backward_euler(
        &self,
        time_step: Seconds,
        steps: usize,
    ) -> Result<Vec<TransientSample>, TransientError> {
        self.run_backward_euler_impl(time_step, steps, DcNewtonOptions::default(), false)
    }

    /// Runs linear backward-Euler transient simulation using a bounded
    /// piecewise-linear source waveform schedule.
    ///
    /// Nominal steps are anchored at integer multiples of `max_step` from
    /// `t = 0`. Every source knot and `end_time` is inserted as an additional
    /// endpoint, so no step crosses a waveform slope change. The actual
    /// interval length is used in each backward-Euler companion and energy
    /// balance. The final time must be covered by every source waveform; no
    /// extrapolation is performed. Each returned sample is at one scheduled
    /// endpoint and there is no synthesized `t = 0` sample.
    ///
    /// The source work uses the existing backward-Euler endpoint quadrature
    /// `-h * v_n * i_n`, which preserves the discrete energy balance but only
    /// approximates continuous work for a linearly varying source.
    pub fn run_backward_euler_with_waveforms(
        &self,
        max_step: Seconds,
        end_time: Seconds,
    ) -> Result<Vec<TransientSample>, TransientError> {
        self.run_backward_euler_with_waveforms_impl(
            max_step,
            end_time,
            DcNewtonOptions::default(),
            false,
        )
    }

    /// Runs an error-controlled linear backward-Euler simulation with
    /// constant independent sources. Each trial compares one full BE step
    /// with two half steps using a dimensionless max norm over node voltages
    /// and branch currents. Accepted trials commit the two half-step samples,
    /// preserving each interval's BE energy ledger. The estimator is local
    /// step control, not a global error guarantee or a general DAE solver.
    pub fn run_adaptive_backward_euler(
        &self,
        end_time: Seconds,
        options: AdaptiveBackwardEulerOptions,
    ) -> Result<Vec<TransientSample>, TransientError> {
        self.run_adaptive_backward_euler_impl(
            end_time,
            options,
            false,
            false,
            DcNewtonOptions::default(),
            &[],
        )
    }

    /// Runs adaptive linear backward Euler with bounded piecewise-linear
    /// sources. Trials stop exactly at the next source knot and at `end_time`;
    /// source values are sampled at each committed half-step endpoint. Every
    /// waveform must cover the requested run. Source work retains the BE
    /// endpoint quadrature `-h * v_n * i_n`, which closes the discrete ledger
    /// but approximates continuous work for changing sources.
    pub fn run_adaptive_backward_euler_with_waveforms(
        &self,
        end_time: Seconds,
        options: AdaptiveBackwardEulerOptions,
    ) -> Result<Vec<TransientSample>, TransientError> {
        self.run_adaptive_backward_euler_impl(
            end_time,
            options,
            true,
            false,
            DcNewtonOptions::default(),
            &[],
        )
    }

    /// Adaptive BE with finite-resistance switches and optional PWL sources.
    /// Events must be ordered, strictly inside the run, and unique per
    /// resistor and time. Different resistors may switch simultaneously.
    /// Heat includes both on-state dissipation and off-state leakage.
    /// The ideal external switch controls draw no energy in this model.
    pub fn run_adaptive_backward_euler_with_switches(
        &self,
        end_time: Seconds,
        options: AdaptiveBackwardEulerOptions,
        switches: &[ResistanceSwitch<'_>],
    ) -> Result<Vec<TransientSample>, TransientError> {
        self.run_adaptive_backward_euler_impl(
            end_time,
            options,
            true,
            false,
            DcNewtonOptions::default(),
            switches,
        )
    }

    fn switch_targets(
        &self,
        switches: &[ResistanceSwitch<'_>],
        end: f64,
    ) -> Result<Vec<usize>, TransientError> {
        let mut last = 0.0;
        let mut simultaneous = BTreeSet::new();
        let mut targets = Vec::with_capacity(switches.len());
        for event in switches {
            let time = event.time.get();
            let invalid = |reason| TransientError::InvalidSwitch {
                time,
                element: event.resistor.to_owned(),
                reason,
            };
            if !(time > 0.0 && time < end && time >= last) {
                return Err(invalid("expected ordered events strictly inside the run"));
            }
            if time != last {
                simultaneous.clear();
            }
            if !simultaneous.insert(event.resistor) {
                return Err(invalid("duplicate resistance at one switch time"));
            }
            super::validate_resistance(event.resistor, event.resistance)?;
            let target = self
                .network
                .elements
                .iter()
                .position(
                    |element| matches!(element, Element::Resistor {id, ..} if id == event.resistor),
                )
                .ok_or_else(|| invalid("expected an existing resistor"))?;
            targets.push(target);
            last = time;
        }
        Ok(targets)
    }

    fn run_adaptive_backward_euler_impl(
        &self,
        end_time: Seconds,
        options: AdaptiveBackwardEulerOptions,
        allow_waveforms: bool,
        allow_shockley: bool,
        nonlinear_options: DcNewtonOptions,
        switches: &[ResistanceSwitch<'_>],
    ) -> Result<Vec<TransientSample>, TransientError> {
        let end_time = end_time.get();
        if !end_time.is_finite() || end_time <= 0.0 {
            return Err(TransientError::InvalidEndTime(end_time));
        }
        if !allow_waveforms
            && (!self.voltage_waveforms.is_empty() || !self.current_waveforms.is_empty())
        {
            return Err(TransientError::AdaptiveRunnerRequiresWaveformRunner);
        }
        if allow_waveforms {
            if let Some(waveform_end) = self
                .voltage_waveforms
                .values()
                .map(PiecewiseLinearVoltageWaveform::final_time)
                .chain(
                    self.current_waveforms
                        .values()
                        .map(PiecewiseLinearCurrentWaveform::final_time),
                )
                .find(|waveform_end| end_time > *waveform_end)
            {
                return Err(TransientError::RunEndsBeyondWaveform {
                    end_time,
                    waveform_end,
                });
            }
        }
        if self.capacitors.is_empty() && self.inductors.is_empty() {
            return Err(TransientError::NoReactiveElements);
        }
        self.validate_topology(allow_shockley)?;
        self.validate_initial_run_state(allow_shockley)?;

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
        let mut time = 0.0;
        let mut proposed_span = options.initial_step.get();
        let mut rejected_trials = 0usize;

        let targets = self.switch_targets(switches, end_time)?;
        let mut network = std::borrow::Cow::Borrowed(self);
        let mut pending = switches.iter().zip(targets).peekable();
        while time < end_time {
            // Only committed times can trigger switches. Retrying a rejected
            // trial neither consumes a future event nor repeats a transition.
            while let Some((event, index)) = pending.next_if(|(e, _)| e.time.get() == time) {
                let Element::Resistor { resistance, .. } =
                    &mut network.to_mut().network.elements[index]
                else {
                    unreachable!("switch target validated on the same network");
                };
                *resistance = event.resistance;
            }
            let switch_time = pending.peek().map_or(end_time, |(e, _)| e.time.get());
            let boundary = self
                .next_waveform_knot_after(time)
                .filter(|knot| *knot < end_time)
                .unwrap_or(end_time)
                .min(switch_time);
            let controller_span = proposed_span
                .min(options.max_trial_step.get())
                .min(end_time - time);
            let proposed_endpoint = time + controller_span;
            if !proposed_endpoint.is_finite() || proposed_endpoint <= time {
                return Err(TransientError::AdaptiveStepUnderflow {
                    time,
                    trial_span: controller_span,
                });
            }
            // Compare the span against the boundary distance before forming
            // `time + span`; that addition may round just short of an exact
            // PWL knot or end time.
            let event_limited = boundary - time <= controller_span || proposed_endpoint >= boundary;
            let endpoint = if event_limited {
                boundary
            } else {
                proposed_endpoint
            };
            let span = endpoint - time;
            if !span.is_finite() || span <= 0.0 {
                return Err(TransientError::AdaptiveStepUnderflow {
                    time,
                    trial_span: span,
                });
            }
            let midpoint = time + span * 0.5;
            if !midpoint.is_finite() || midpoint <= time || midpoint >= endpoint {
                return Err(TransientError::AdaptiveStepUnderflow {
                    time,
                    trial_span: span,
                });
            }

            let source_values_at = |sample_time: f64| {
                let voltages = self
                    .voltage_waveforms
                    .iter()
                    .map(|(id, waveform)| (id.clone(), waveform.value_at(sample_time)))
                    .collect::<BTreeMap<_, _>>();
                let currents = self
                    .current_waveforms
                    .iter()
                    .map(|(id, waveform)| (id.clone(), waveform.value_at(sample_time)))
                    .collect::<BTreeMap<_, _>>();
                (voltages, currents)
            };
            let (coarse_voltages, coarse_currents) = source_values_at(endpoint);
            let coarse = network.solve_step(
                span,
                endpoint,
                &capacitor_voltages,
                &inductor_currents,
                StepOptions {
                    nonlinear_options,
                    allow_shockley,
                    voltage_source_values: Some(&coarse_voltages),
                    current_source_values: Some(&coarse_currents),
                },
            )?;

            let (midpoint_source_voltages, midpoint_source_currents) = source_values_at(midpoint);
            let first_half = network.solve_step(
                midpoint - time,
                midpoint,
                &capacitor_voltages,
                &inductor_currents,
                StepOptions {
                    nonlinear_options,
                    allow_shockley,
                    voltage_source_values: Some(&midpoint_source_voltages),
                    current_source_values: Some(&midpoint_source_currents),
                },
            )?;
            let (midpoint_capacitor_voltages, midpoint_inductor_currents) =
                state_after_sample(&first_half);
            let (endpoint_source_voltages, endpoint_source_currents) = source_values_at(endpoint);
            let second_half = network.solve_step(
                endpoint - midpoint,
                endpoint,
                &midpoint_capacitor_voltages,
                &midpoint_inductor_currents,
                StepOptions {
                    nonlinear_options,
                    allow_shockley,
                    voltage_source_values: Some(&endpoint_source_voltages),
                    current_source_values: Some(&endpoint_source_currents),
                },
            )?;
            let error_norm = adaptive_error_norm(&coarse, &second_half, options)?;

            if error_norm <= 1.0 {
                samples
                    .try_reserve(2)
                    .map_err(|error| TransientError::SampleAllocationFailed {
                        requested_steps: samples.len().saturating_add(2),
                        reason: error.to_string(),
                    })?;
                let (next_capacitor_voltages, next_inductor_currents) =
                    state_after_sample(&second_half);
                samples.push(first_half);
                samples.push(second_half);
                capacitor_voltages = next_capacitor_voltages;
                inductor_currents = next_inductor_currents;
                time = endpoint;

                let growth = if error_norm == 0.0 {
                    2.0
                } else {
                    (0.9 / error_norm.sqrt()).clamp(0.5, 2.0)
                };
                proposed_span = (span * growth)
                    .clamp(options.min_trial_step.get(), options.max_trial_step.get());
            } else {
                let below_or_at_minimum = span <= options.min_trial_step.get();
                let event_below_minimum = event_limited && span < options.min_trial_step.get();
                if below_or_at_minimum || event_below_minimum {
                    return Err(TransientError::AdaptiveStepRejectedAtMinimum {
                        time,
                        trial_span: span,
                        error_norm,
                        min_trial_step: options.min_trial_step.get(),
                        event_limited,
                    });
                }
                if rejected_trials >= options.max_rejections_per_trial {
                    return Err(TransientError::AdaptiveRejectionLimit {
                        time,
                        max_rejections: options.max_rejections_per_trial,
                    });
                }
                rejected_trials += 1;
                let reduction = (0.9 / error_norm.sqrt()).clamp(0.1, 0.8);
                proposed_span = (span * reduction).max(options.min_trial_step.get());
                if !proposed_span.is_finite() || proposed_span <= 0.0 {
                    return Err(TransientError::AdaptiveStepUnderflow {
                        time,
                        trial_span: proposed_span,
                    });
                }
                continue;
            }
            rejected_trials = 0;
        }
        Ok(samples)
    }

    fn next_waveform_knot_after(&self, time: f64) -> Option<f64> {
        self.voltage_waveforms
            .values()
            .flat_map(|waveform| waveform.knots.iter().map(|(time, _)| time.get()))
            .chain(
                self.current_waveforms
                    .values()
                    .flat_map(|waveform| waveform.knots.iter().map(|(time, _)| time.get())),
            )
            .filter(|knot| *knot > time)
            .min_by(f64::total_cmp)
    }

    fn run_backward_euler_with_waveforms_impl(
        &self,
        max_step: Seconds,
        end_time: Seconds,
        nonlinear_options: DcNewtonOptions,
        allow_shockley: bool,
    ) -> Result<Vec<TransientSample>, TransientError> {
        let max_step = max_step.get();
        let end_time = end_time.get();
        if !max_step.is_finite() || max_step <= 0.0 {
            return Err(TransientError::InvalidTimeStep(max_step));
        }
        if !end_time.is_finite() || end_time <= 0.0 {
            return Err(TransientError::InvalidEndTime(end_time));
        }
        if let Some(waveform_end) = self
            .voltage_waveforms
            .values()
            .map(PiecewiseLinearVoltageWaveform::final_time)
            .chain(
                self.current_waveforms
                    .values()
                    .map(PiecewiseLinearCurrentWaveform::final_time),
            )
            .find(|waveform_end| end_time > *waveform_end)
        {
            return Err(TransientError::RunEndsBeyondWaveform {
                end_time,
                waveform_end,
            });
        }
        if self.capacitors.is_empty() && self.inductors.is_empty() {
            return Err(TransientError::NoReactiveElements);
        }
        self.validate_topology(allow_shockley)?;
        self.validate_initial_run_state(allow_shockley)?;

        let endpoints = self.waveform_endpoint_times(max_step, end_time)?;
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
        samples
            .try_reserve_exact(endpoints.len())
            .map_err(|error| TransientError::SampleAllocationFailed {
                requested_steps: endpoints.len(),
                reason: error.to_string(),
            })?;
        let mut previous_time = 0.0;
        for time in endpoints {
            let dt = time - previous_time;
            if !dt.is_finite() || dt <= 0.0 {
                return Err(TransientError::NonFiniteTime);
            }
            let source_values: BTreeMap<String, f64> = self
                .voltage_waveforms
                .iter()
                .map(|(id, waveform)| (id.clone(), waveform.value_at(time)))
                .collect();
            let current_source_values: BTreeMap<String, f64> = self
                .current_waveforms
                .iter()
                .map(|(id, waveform)| (id.clone(), waveform.value_at(time)))
                .collect();
            let sample = self.solve_step(
                dt,
                time,
                &capacitor_voltages,
                &inductor_currents,
                StepOptions {
                    nonlinear_options,
                    allow_shockley,
                    voltage_source_values: Some(&source_values),
                    current_source_values: Some(&current_source_values),
                },
            )?;
            for (id, voltage) in &sample.capacitor_voltages {
                capacitor_voltages.insert(id.clone(), voltage.get());
            }
            for (id, current) in &sample.inductor_currents {
                inductor_currents.insert(id.clone(), current.get());
            }
            samples.push(sample);
            previous_time = time;
        }
        Ok(samples)
    }

    fn waveform_endpoint_times(
        &self,
        max_step: f64,
        end_time: f64,
    ) -> Result<Vec<f64>, TransientError> {
        let nominal_steps = (end_time / max_step).ceil();
        if !nominal_steps.is_finite() || nominal_steps >= usize::MAX as f64 {
            return Err(TransientError::WaveformSampleCountOverflow);
        }
        let nominal_steps = nominal_steps as usize;
        let knot_count = self
            .voltage_waveforms
            .values()
            .try_fold(0usize, |count, waveform| {
                count.checked_add(waveform.knots.len())
            })
            .and_then(|count| {
                self.current_waveforms
                    .values()
                    .try_fold(count, |count, waveform| {
                        count.checked_add(waveform.knots.len())
                    })
            })
            .ok_or(TransientError::WaveformSampleCountOverflow)?;
        let capacity = nominal_steps
            .checked_add(knot_count)
            .and_then(|count| count.checked_add(1))
            .ok_or(TransientError::WaveformSampleCountOverflow)?;
        let mut endpoints = Vec::new();
        endpoints.try_reserve_exact(capacity).map_err(|error| {
            TransientError::SampleAllocationFailed {
                requested_steps: capacity,
                reason: error.to_string(),
            }
        })?;

        for index in 1..=nominal_steps {
            let time = max_step * index as f64;
            if !time.is_finite() {
                return Err(TransientError::NonFiniteTime);
            }
            if time < end_time {
                endpoints.push(time);
            }
        }
        for waveform in self.voltage_waveforms.values() {
            endpoints.extend(
                waveform
                    .knots
                    .iter()
                    .map(|(time, _)| time.get())
                    .filter(|time| *time > 0.0 && *time < end_time),
            );
        }
        for waveform in self.current_waveforms.values() {
            endpoints.extend(
                waveform
                    .knots
                    .iter()
                    .map(|(time, _)| time.get())
                    .filter(|time| *time > 0.0 && *time < end_time),
            );
        }
        endpoints.push(end_time);
        endpoints.sort_by(f64::total_cmp);
        endpoints.dedup_by(|left, right| *left == *right);
        Ok(endpoints)
    }

    fn validate_initial_run_state(&self, allow_shockley: bool) -> Result<(), TransientError> {
        let (independent_initial_constraints, mut initial_voltage_graph) =
            self.validate_initial_conditions()?;
        let initial_diode_currents = if allow_shockley {
            self.initial_shockley_currents(&mut initial_voltage_graph)?
        } else {
            BTreeMap::new()
        };
        self.validate_initial_kcl(
            &independent_initial_constraints,
            &initial_diode_currents,
            allow_shockley,
        )
    }

    fn run_backward_euler_impl(
        &self,
        time_step: Seconds,
        steps: usize,
        nonlinear_options: DcNewtonOptions,
        allow_shockley: bool,
    ) -> Result<Vec<TransientSample>, TransientError> {
        if !self.voltage_waveforms.is_empty() || !self.current_waveforms.is_empty() {
            return Err(TransientError::LegacyRunnerWithWaveformSources);
        }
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
        self.validate_topology(allow_shockley)?;
        let (independent_initial_constraints, mut initial_voltage_graph) =
            self.validate_initial_conditions()?;
        let initial_diode_currents = if allow_shockley {
            self.initial_shockley_currents(&mut initial_voltage_graph)?
        } else {
            BTreeMap::new()
        };
        self.validate_initial_kcl(
            &independent_initial_constraints,
            &initial_diode_currents,
            allow_shockley,
        )?;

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
            let sample = self.solve_step(
                dt,
                time,
                &capacitor_voltages,
                &inductor_currents,
                StepOptions {
                    nonlinear_options,
                    allow_shockley,
                    voltage_source_values: None,
                    current_source_values: None,
                },
            )?;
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

    fn validate_topology(&self, allow_shockley: bool) -> Result<(), CircuitError> {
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
            ) || (allow_shockley && matches!(element, Element::ShockleyDiode { .. }))
            {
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
    fn validate_initial_conditions(
        &self,
    ) -> Result<(BTreeSet<String>, WeightedDisjointSets), TransientError> {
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
        Ok((independent_constraints, constraints))
    }

    fn initial_shockley_currents(
        &self,
        constraints: &mut WeightedDisjointSets,
    ) -> Result<BTreeMap<String, f64>, TransientError> {
        let nodes: Vec<&NodeId> = self.network.nodes.iter().collect();
        let ground_index = nodes.len();
        let node_indices: BTreeMap<&NodeId, usize> = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (*node, index))
            .collect();
        let mut currents = BTreeMap::new();
        for element in &self.network.elements {
            let Element::ShockleyDiode {
                id, anode, cathode, ..
            } = element
            else {
                continue;
            };
            let anode_index = terminal_index(anode, &node_indices, ground_index);
            let cathode_index = terminal_index(cathode, &node_indices, ground_index);
            let (Some((anode_root, anode_offset)), Some((cathode_root, cathode_offset))) = (
                constraints.find(anode_index),
                constraints.find(cathode_index),
            ) else {
                return Err(TransientError::NonFiniteInitialVoltageConstraint(
                    id.clone(),
                ));
            };
            if anode_root != cathode_root {
                return Err(TransientError::InitialDiodeVoltageUndetermined {
                    element: id.clone(),
                });
            }
            let voltage = anode_offset
                .sub(cathode_offset)
                .and_then(|offset| offset.to_f64())
                .ok_or_else(|| TransientError::NonFiniteInitialVoltageConstraint(id.clone()))?;
            Volts::new(voltage)
                .map_err(|_| TransientError::NonFiniteInitialVoltageConstraint(id.clone()))?;
            let current = shockley_current_and_conductance(element, voltage)
                .map_err(TransientError::Circuit)?
                .0;
            if !current.is_finite() {
                return Err(TransientError::NonFiniteBranchCurrent(id.clone()));
            }
            currents.insert(id.clone(), current);
        }
        Ok(currents)
    }

    /// Solves the algebraic state at t=0 using capacitor initial voltages and
    /// ideal source constraints, while treating initial inductor currents as
    /// fixed branch currents. This rejects states whose initial currents
    /// cannot satisfy KCL before any integration step is taken.
    fn validate_initial_kcl(
        &self,
        independent_constraints: &BTreeSet<String>,
        initial_diode_currents: &BTreeMap<String, f64>,
        allow_shockley: bool,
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
                Element::ShockleyDiode {
                    id, anode, cathode, ..
                } => {
                    let Some(current) = initial_diode_currents.get(id) else {
                        if !allow_shockley {
                            return Err(TransientError::Circuit(
                                CircuitError::UnexpectedNonlinearElement(id.clone()),
                            ));
                        }
                        return Err(TransientError::InitialDiodeVoltageUndetermined {
                            element: id.clone(),
                        });
                    };
                    stamp_fixed_current(
                        &mut rhs,
                        node_index(anode, &node_indices),
                        node_index(cathode, &node_indices),
                        *current,
                    );
                }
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

        let solution = solve_sparse_lu(dimension, &entries, &rhs)
            .map_err(TransientError::InitialStateSolveFailure)?;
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
        options: StepOptions<'_>,
    ) -> Result<TransientSample, TransientError> {
        let StepOptions {
            nonlinear_options,
            allow_shockley,
            voltage_source_values,
            current_source_values,
        } = options;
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
        let branch_start = node_count
            .checked_add(voltage_sources.len())
            .ok_or(TransientError::NonFiniteAssembledSystem)?;
        // For magnetic coupling retain the winding currents as MNA
        // unknowns. This avoids explicitly inverting the inductance matrix.
        let coupled = self.inductors.iter().any(|l| l.partner.is_some());
        let dimension = branch_start
            .checked_add(if coupled { self.inductors.len() } else { 0 })
            .ok_or(TransientError::NonFiniteAssembledSystem)?;
        let mut voltage_source_rows = BTreeMap::new();
        for (index, source) in voltage_sources.iter().enumerate() {
            voltage_source_rows.insert(source.id(), node_count + index);
        }

        let mut coefficients = BTreeMap::<(usize, usize), f64>::new();
        let mut rhs = vec![0.0; dimension];
        let mut equivalent_network = allow_shockley.then(|| self.network.clone());
        if let Some(network) = equivalent_network.as_mut() {
            // The nonlinear solve uses a cloned Circuit containing both the
            // original diode and backward-Euler companions. Apply waveform
            // values to that clone as well as to the linear MNA stamps below;
            // otherwise Shockley-capable runs would silently hold sources at
            // their t=0 values.
            for element in &mut network.elements {
                match element {
                    Element::VoltageSource { id, voltage, .. } => {
                        if let Some(value) = voltage_source_values
                            .and_then(|values| values.get(id))
                            .copied()
                        {
                            *voltage = Volts::new(value).map_err(|_| {
                                TransientError::Circuit(CircuitError::NonFiniteSource {
                                    element: id.clone(),
                                    value,
                                })
                            })?;
                        }
                    }
                    Element::CurrentSource { id, current, .. } => {
                        if let Some(value) = current_source_values
                            .and_then(|values| values.get(id))
                            .copied()
                        {
                            *current = Amps::new(value).map_err(|_| {
                                TransientError::Circuit(CircuitError::NonFiniteSource {
                                    element: id.clone(),
                                    value,
                                })
                            })?;
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut companion_index = 0;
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
                    id,
                    positive,
                    negative,
                    current,
                } => {
                    let source_current = current_source_values
                        .and_then(|values| values.get(id))
                        .copied()
                        .unwrap_or_else(|| current.get());
                    // Positive current flows p -> n, so it is a negative
                    // current injection at p and positive at n.
                    if let Some(positive) = node_index(positive, &node_indices) {
                        rhs[positive] -= source_current;
                    }
                    if let Some(negative) = node_index(negative, &node_indices) {
                        rhs[negative] += source_current;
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
                    rhs[row] = voltage_source_values
                        .and_then(|values| values.get(id))
                        .copied()
                        .unwrap_or_else(|| voltage.get());
                }
                Element::ShockleyDiode { id, .. } if !allow_shockley => {
                    return Err(TransientError::Circuit(
                        CircuitError::UnexpectedNonlinearElement(id.clone()),
                    ));
                }
                Element::ShockleyDiode { .. } => {}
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
            // Backward Euler: i_C = (C/dt)(v_new - v_old). Moving the
            // history term to the right adds +g*v_old at p and -g*v_old at n.
            if let Some(network) = equivalent_network.as_mut() {
                let resistance = 1.0 / conductance;
                if !resistance.is_finite() || resistance <= 0.0 {
                    return Err(TransientError::InvalidCompanionResistance {
                        element: capacitor.id.clone(),
                    });
                }
                add_be_companion(
                    network,
                    &mut companion_index,
                    BeCompanionSpec {
                        kind: "capacitor",
                        positive: &capacitor.positive,
                        negative: &capacitor.negative,
                        resistance,
                        history_current: -history_current,
                        source_element: capacitor.id.as_str(),
                    },
                )?;
            } else {
                stamp_conductance(
                    &mut coefficients,
                    positive,
                    negative,
                    conductance,
                    &capacitor.id,
                )?;
                if let Some(positive) = positive {
                    rhs[positive] += history_current;
                }
                if let Some(negative) = negative {
                    rhs[negative] -= history_current;
                }
            }
        }

        for (index, inductor) in self.inductors.iter().enumerate() {
            if coupled {
                // v_n − Σ_j L_ij i_j,n / h = −Σ_j L_ij i_j,n−1 / h
                let row = branch_start + index;
                for (node, sign) in [(&inductor.positive, 1.), (&inductor.negative, -1.)] {
                    stamp_incidence(
                        &mut coefficients,
                        node_index(node, &node_indices),
                        row,
                        sign,
                        &inductor.id,
                    )?;
                }
                let mut stamp = |j: usize, value: Henries| -> Result<(), TransientError> {
                    let coefficient = -value.get() / dt;
                    if !coefficient.is_finite() || (coefficient == 0. && value.get() != 0.) {
                        return Err(TransientError::NonFiniteAssembledSystem);
                    }
                    super::add_coefficient(
                        &mut coefficients,
                        row,
                        branch_start + j,
                        coefficient,
                        &inductor.id,
                    )?;
                    rhs[row] += coefficient * previous_inductor_currents[&self.inductors[j].id];
                    Ok(())
                };
                stamp(index, inductor.inductance)?;
                if let Some(p) = inductor.partner {
                    stamp(p.index, p.mutual)?;
                }
                continue;
            }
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
            // The history current flows p -> n, so subtract it from the
            // positive-node injection and add it to the negative-node one.
            if let Some(network) = equivalent_network.as_mut() {
                let resistance = 1.0 / conductance;
                if !resistance.is_finite() || resistance <= 0.0 {
                    return Err(TransientError::InvalidCompanionResistance {
                        element: inductor.id.clone(),
                    });
                }
                add_be_companion(
                    network,
                    &mut companion_index,
                    BeCompanionSpec {
                        kind: "inductor",
                        positive: &inductor.positive,
                        negative: &inductor.negative,
                        resistance,
                        history_current,
                        source_element: inductor.id.as_str(),
                    },
                )?;
            } else {
                stamp_conductance(
                    &mut coefficients,
                    positive,
                    negative,
                    conductance,
                    &inductor.id,
                )?;
                if let Some(positive) = positive {
                    rhs[positive] -= history_current;
                }
                if let Some(negative) = negative {
                    rhs[negative] += history_current;
                }
            }
        }

        if rhs.iter().any(|value| !value.is_finite()) {
            return Err(TransientError::NonFiniteAssembledSystem);
        }
        let entries: Vec<(usize, usize, f64)> = coefficients
            .into_iter()
            .filter_map(|((row, col), value)| (value != 0.0).then_some((row, col, value)))
            .collect();
        let (solution, nonlinear_branch_currents, backward_error) = if let Some(network) =
            equivalent_network
        {
            let solved = network
                .solve_dc_with_options(nonlinear_options)
                .map_err(map_shockley_newton_error)?;
            let mut solution = vec![0.0; dimension];
            for (node, index) in &node_indices {
                solution[*index] = solved
                    .node_voltage(node)
                    .ok_or(TransientError::Circuit(CircuitError::NonFiniteSolution))?
                    .get();
            }
            for (index, source) in voltage_sources.iter().enumerate() {
                solution[node_count + index] = solved
                    .branch_current(source.id())
                    .ok_or(TransientError::Circuit(CircuitError::NonFiniteSolution))?
                    .get();
            }
            let currents = self
                .network
                .elements
                .iter()
                .filter_map(|element| {
                    solved
                        .branch_current(element.id())
                        .map(|current| (element.id().to_owned(), current.get()))
                })
                .collect::<BTreeMap<_, _>>();
            (
                solution,
                Some(currents),
                solved.componentwise_backward_error(),
            )
        } else {
            let mut solution = solve_sparse_lu(dimension, &entries, &rhs)?;
            let mut backward_error =
                componentwise_backward_error(dimension, &entries, &rhs, &solution);
            if coupled
                && backward_error.is_finite()
                && backward_error > MAX_COMPONENTWISE_BACKWARD_ERROR
            {
                // Small h puts large L/h terms next to unit KCL coefficients.
                // Try one residual correction A δ = b − A x, then assess
                // the original unscaled equations with the same threshold.
                let mut residual = rhs.clone();
                for &(row, col, value) in &entries {
                    residual[row] = (-value).mul_add(solution[col], residual[row]);
                }
                if residual.iter().all(|v| v.is_finite()) {
                    let correction = solve_sparse_lu(dimension, &entries, &residual)?;
                    for (x, delta) in solution.iter_mut().zip(correction) {
                        *x += delta;
                    }
                    backward_error =
                        componentwise_backward_error(dimension, &entries, &rhs, &solution);
                }
            }
            if solution.iter().any(|value| !value.is_finite()) {
                return Err(TransientError::Circuit(CircuitError::NonFiniteSolution));
            }
            if !backward_error.is_finite() || backward_error > MAX_COMPONENTWISE_BACKWARD_ERROR {
                return Err(TransientError::Circuit(
                    CircuitError::BackwardErrorTooLarge {
                        value: backward_error,
                        tolerance: MAX_COMPONENTWISE_BACKWARD_ERROR,
                    },
                ));
            }
            (solution, None, backward_error)
        };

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
                Element::CurrentSource { id, current, .. } => current_source_values
                    .and_then(|values| values.get(id))
                    .copied()
                    .unwrap_or_else(|| current.get()),
                Element::VoltageSource { .. } => solution[voltage_source_rows[element.id()]],
                Element::ShockleyDiode { id, .. } => nonlinear_branch_currents
                    .as_ref()
                    .and_then(|currents| currents.get(id))
                    .copied()
                    .ok_or_else(|| {
                        TransientError::Circuit(CircuitError::UnexpectedNonlinearElement(
                            id.clone(),
                        ))
                    })?,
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

        for (index, inductor) in self.inductors.iter().enumerate() {
            let voltage = node_voltage(&inductor.positive, &node_voltages)
                - node_voltage(&inductor.negative, &node_voltages);
            let current = if coupled {
                solution[branch_start + index]
            } else {
                previous_inductor_currents[&inductor.id]
                    + (dt / inductor.inductance.get()) * voltage
            };
            let current = Amps::new(current)
                .map_err(|_| TransientError::NonFiniteInductorState(inductor.id.clone()))?;
            let energy = inductor_energy(inductor.inductance.get(), current.get());
            if !energy.is_finite() {
                return Err(TransientError::NonFiniteStoredEnergy(inductor.id.clone()));
            }
            inductor_currents.insert(inductor.id.clone(), current);
            inductor_energies.insert(
                inductor.id.clone(),
                Joules::new(energy)
                    .map_err(|_| TransientError::NonFiniteStoredEnergy(inductor.id.clone()))?,
            );
            branch_currents.insert(inductor.id.clone(), current);
        }

        let total_inductor_energy = self.magnetic_energy(|l| inductor_currents[&l.id].get());
        if !total_inductor_energy.is_finite() {
            return Err(TransientError::NonFiniteTotalStoredEnergy);
        }
        let mut flux_linkages = BTreeMap::new();
        for l in &self.inductors {
            let mut flux = l.inductance.get() * inductor_currents[&l.id].get();
            if let Some(p) = l.partner {
                flux += p.mutual.get() * inductor_currents[&self.inductors[p.index].id].get();
            }
            flux_linkages.insert(
                l.id.clone(),
                Webers::new(flux)
                    .map_err(|_| TransientError::NonFiniteInductorState(l.id.clone()))?,
            );
        }

        // Report energy over this completed interval. With backward Euler,
        // terminal work dt*v_new*i_new exceeds the change in a reactive
        // element's stored energy by 1/2*C*(delta-v)^2 or 1/2*L*(delta-i)^2.
        // Diode terminal work is conduction heat; keep it separate from
        // resistor heat and from numerical dissipation.
        let mut source_energy_delivered = 0.0;
        let mut resistor_energy_dissipated = 0.0;
        let mut diode_conduction_heat = 0.0;
        let mut diode_series_resistance_heat = 0.0;
        for element in &self.network.elements {
            let (positive, negative) = element.terminals();
            let voltage =
                node_voltage(positive, &node_voltages) - node_voltage(negative, &node_voltages);
            let current = branch_currents[element.id()].get();
            let interval_energy = dt * voltage * current;
            if !interval_energy.is_finite() {
                return Err(TransientError::NonFiniteEnergyBalance);
            }
            match element {
                Element::Resistor { .. } => {
                    resistor_energy_dissipated += interval_energy;
                    if !resistor_energy_dissipated.is_finite() {
                        return Err(TransientError::NonFiniteEnergyBalance);
                    }
                }
                Element::CurrentSource { .. } | Element::VoltageSource { .. } => {
                    // Branch current is positive into the element's positive
                    // terminal; negative absorbed work means source delivery.
                    source_energy_delivered -= interval_energy;
                    if !source_energy_delivered.is_finite() {
                        return Err(TransientError::NonFiniteEnergyBalance);
                    }
                }
                Element::ShockleyDiode {
                    id,
                    series_resistance,
                    ..
                } => {
                    let evaluation = shockley_terminal_evaluation(element, voltage)
                        .map_err(TransientError::Circuit)?;
                    let junction_voltage = evaluation.junction_voltage;
                    let current = evaluation.current;
                    let junction_heat_magnitude =
                        checked_nonnegative_product(&[dt, junction_voltage.abs(), current.abs()])
                            .ok_or(TransientError::NonFiniteEnergyBalance)?;
                    let junction_heat =
                        if junction_voltage.is_sign_negative() ^ current.is_sign_negative() {
                            -junction_heat_magnitude
                        } else {
                            junction_heat_magnitude
                        };
                    let series_heat = checked_nonnegative_product(&[
                        dt,
                        series_resistance.get(),
                        current.abs(),
                        current.abs(),
                    ])
                    .ok_or(TransientError::NonFiniteEnergyBalance)?;
                    if junction_heat < 0.0 {
                        return Err(TransientError::NegativeDiodeConductionHeat {
                            element: id.clone(),
                            joules: junction_heat,
                        });
                    }
                    diode_conduction_heat += junction_heat;
                    diode_series_resistance_heat += series_heat;
                    if !diode_conduction_heat.is_finite()
                        || !diode_series_resistance_heat.is_finite()
                    {
                        return Err(TransientError::NonFiniteEnergyBalance);
                    }
                }
            }
        }

        let mut capacitor_energy_change = 0.0;

        let mut backward_euler_numerical_dissipation = 0.0;
        for capacitor in &self.capacitors {
            let old_voltage = previous_capacitor_voltages[&capacitor.id];
            let new_voltage = capacitor_voltages[&capacitor.id].get();
            capacitor_energy_change += capacitor_energies[&capacitor.id].get()
                - capacitor_energy(capacitor.capacitance.get(), old_voltage);
            backward_euler_numerical_dissipation +=
                0.5 * capacitor.capacitance.get() * (new_voltage - old_voltage).powi(2);
        }
        let inductor_energy_change =
            total_inductor_energy - self.magnetic_energy(|l| previous_inductor_currents[&l.id]);
        backward_euler_numerical_dissipation += self.magnetic_energy(|l| {
            inductor_currents[&l.id].get() - previous_inductor_currents[&l.id]
        });
        if !capacitor_energy_change.is_finite()
            || !inductor_energy_change.is_finite()
            || !backward_euler_numerical_dissipation.is_finite()
        {
            return Err(TransientError::NonFiniteEnergyBalance);
        }
        let residual = source_energy_delivered
            - resistor_energy_dissipated
            - diode_conduction_heat
            - diode_series_resistance_heat
            - capacitor_energy_change
            - inductor_energy_change
            - backward_euler_numerical_dissipation;
        if !residual.is_finite() {
            return Err(TransientError::NonFiniteEnergyBalance);
        }
        let energy_balance = TransientEnergyBalance {
            source_energy_delivered: Joules::new(source_energy_delivered)
                .map_err(|_| TransientError::NonFiniteEnergyBalance)?,
            resistor_energy_dissipated: Joules::new(resistor_energy_dissipated)
                .map_err(|_| TransientError::NonFiniteEnergyBalance)?,
            diode_conduction_heat: Joules::new(diode_conduction_heat)
                .map_err(|_| TransientError::NonFiniteEnergyBalance)?,
            diode_series_resistance_heat: Joules::new(diode_series_resistance_heat)
                .map_err(|_| TransientError::NonFiniteEnergyBalance)?,
            capacitor_energy_change: Joules::new(capacitor_energy_change)
                .map_err(|_| TransientError::NonFiniteEnergyBalance)?,
            inductor_energy_change: Joules::new(inductor_energy_change)
                .map_err(|_| TransientError::NonFiniteEnergyBalance)?,
            backward_euler_numerical_dissipation: Joules::new(backward_euler_numerical_dissipation)
                .map_err(|_| TransientError::NonFiniteEnergyBalance)?,
            residual: Joules::new(residual).map_err(|_| TransientError::NonFiniteEnergyBalance)?,
        };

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
            flux_linkages,
            total_inductor_energy: Joules::new(total_inductor_energy)
                .map_err(|_| TransientError::NonFiniteTotalStoredEnergy)?,
            componentwise_backward_error: backward_error,
            energy_balance,
        })
    }
}

struct BeCompanionSpec<'a> {
    kind: &'a str,
    positive: &'a NodeId,
    negative: &'a NodeId,
    resistance: f64,
    history_current: f64,
    source_element: &'a str,
}

fn add_be_companion(
    network: &mut Circuit,
    next_index: &mut usize,
    spec: BeCompanionSpec<'_>,
) -> Result<(), TransientError> {
    let resistor_id = unique_companion_id(network, next_index, spec.kind, "r")?;
    let resistance =
        Ohms::new(spec.resistance).map_err(|_| TransientError::InvalidCompanionResistance {
            element: spec.source_element.to_owned(),
        })?;
    network
        .add_resistor(
            &resistor_id,
            spec.positive.clone(),
            spec.negative.clone(),
            resistance,
        )
        .map_err(TransientError::Circuit)?;

    let history_id = unique_companion_id(network, next_index, spec.kind, "history")?;
    let history_current = Amps::new(spec.history_current)
        .map_err(|_| TransientError::NonFiniteCompanionHistory(spec.source_element.to_owned()))?;
    network
        .add_current_source(
            &history_id,
            spec.positive.clone(),
            spec.negative.clone(),
            history_current,
        )
        .map_err(TransientError::Circuit)
}

fn map_shockley_newton_error(error: CircuitError) -> TransientError {
    match error {
        CircuitError::DcNewtonDidNotConverge {
            iterations,
            backward_error,
            diagnostics,
        } => TransientError::NonlinearDidNotConverge {
            iterations,
            backward_error,
            diagnostics,
        },
        CircuitError::DcNewtonLineSearchFailed {
            iteration,
            backward_error,
            diagnostics,
        } => TransientError::NonlinearLineSearchFailed {
            iteration,
            backward_error,
            diagnostics,
        },
        error @ (CircuitError::NonFiniteAssembledSystem
        | CircuitError::NonFiniteSolution
        | CircuitError::NonFiniteDiodeEvaluation(_)) => {
            TransientError::NonFiniteNonlinearSolve(error)
        }
        error => TransientError::NonlinearSolve(error),
    }
}

fn unique_companion_id(
    network: &Circuit,
    next_index: &mut usize,
    kind: &str,
    role: &str,
) -> Result<String, TransientError> {
    loop {
        let candidate = format!("__electrocad_be_{kind}_{}_{}", *next_index, role);
        *next_index = next_index
            .checked_add(1)
            .ok_or(TransientError::CompanionIdentifierExhausted)?;
        if !network.element_ids.contains(&candidate) {
            return Ok(candidate);
        }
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
    partner: Option<coupling::Partner>,
}

#[derive(Clone, Copy)]
struct StepOptions<'a> {
    nonlinear_options: DcNewtonOptions,
    allow_shockley: bool,
    voltage_source_values: Option<&'a BTreeMap<String, f64>>,
    current_source_values: Option<&'a BTreeMap<String, f64>>,
}

fn state_after_sample(sample: &TransientSample) -> (BTreeMap<String, f64>, BTreeMap<String, f64>) {
    (
        sample
            .capacitor_voltages
            .iter()
            .map(|(id, voltage)| (id.clone(), voltage.get()))
            .collect(),
        sample
            .inductor_currents
            .iter()
            .map(|(id, current)| (id.clone(), current.get()))
            .collect(),
    )
}

fn adaptive_error_norm(
    coarse: &TransientSample,
    fine: &TransientSample,
    options: AdaptiveBackwardEulerOptions,
) -> Result<f64, TransientError> {
    let mut maximum: f64 = 0.0;
    let mut update_max = |coarse_value: f64, fine_value: f64, absolute_tolerance: f64| {
        let scale = coarse_value.abs().max(fine_value.abs());
        if scale == 0.0 {
            return Ok(());
        }
        // Scale before subtracting or adding tolerances. This avoids overflow
        // when two finite state values have opposite large signs, or when a
        // finite absolute-plus-relative denominator exceeds f64::MAX.
        let coarse_scaled = coarse_value / scale;
        let fine_scaled = fine_value / scale;
        let difference_scaled = (fine_scaled - coarse_scaled).abs();
        let absolute_scaled = absolute_tolerance / scale;
        if !difference_scaled.is_finite() || !absolute_scaled.is_finite() {
            if absolute_scaled.is_infinite() {
                return Ok(());
            }
            return Err(TransientError::AdaptiveErrorEstimateNonFinite);
        }
        let denominator_scaled = absolute_scaled + options.relative_tolerance;
        if !denominator_scaled.is_finite() {
            // The requested tolerance exceeds the largest representable
            // normalized state scale, so the finite scaled difference is
            // below it.
            return Ok(());
        }
        if denominator_scaled <= 0.0 {
            return Err(TransientError::AdaptiveErrorEstimateNonFinite);
        }
        let normalized = difference_scaled / denominator_scaled;
        if normalized.is_nan() {
            return Err(TransientError::AdaptiveErrorEstimateNonFinite);
        }
        maximum = maximum.max(normalized);
        Ok(())
    };

    if coarse.node_voltages.len() != fine.node_voltages.len()
        || coarse.branch_currents.len() != fine.branch_currents.len()
        || coarse.capacitor_voltages.len() != fine.capacitor_voltages.len()
    {
        return Err(TransientError::AdaptiveObservableMismatch);
    }
    for ((coarse_node, coarse_voltage), (fine_node, fine_voltage)) in
        coarse.node_voltages.iter().zip(&fine.node_voltages)
    {
        if coarse_node != fine_node {
            return Err(TransientError::AdaptiveObservableMismatch);
        }
        update_max(
            coarse_voltage.get(),
            fine_voltage.get(),
            options.voltage_absolute_tolerance.get(),
        )?;
    }
    for ((coarse_id, coarse_voltage), (fine_id, fine_voltage)) in coarse
        .capacitor_voltages
        .iter()
        .zip(&fine.capacitor_voltages)
    {
        if coarse_id != fine_id {
            return Err(TransientError::AdaptiveObservableMismatch);
        }
        update_max(
            coarse_voltage.get(),
            fine_voltage.get(),
            options.voltage_absolute_tolerance.get(),
        )?;
    }
    for ((coarse_id, coarse_current), (fine_id, fine_current)) in
        coarse.branch_currents.iter().zip(&fine.branch_currents)
    {
        if coarse_id != fine_id {
            return Err(TransientError::AdaptiveObservableMismatch);
        }
        update_max(
            coarse_current.get(),
            fine_current.get(),
            options.current_absolute_tolerance.get(),
        )?;
    }
    Ok(maximum)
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
    flux_linkages: BTreeMap<String, Webers>,
    total_inductor_energy: Joules,
    componentwise_backward_error: f64,
    energy_balance: TransientEnergyBalance,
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

    /// Signed winding flux linkage λ = L i + M i_other in webers.
    /// The induced EMF is −Δλ/Δt. The passive voltage drop is +Δλ/Δt.
    pub fn flux_linkage(&self, element_id: &str) -> Option<Webers> {
        self.flux_linkages.get(element_id).copied()
    }

    /// Self energy `½ L I²`. Excludes mutual energy, which belongs to the pair.
    pub fn inductor_energy(&self, element_id: &str) -> Option<Joules> {
        self.inductor_energies.get(element_id).copied()
    }

    /// Total magnetic energy including M i₁ i₂ once per coupled pair.
    pub const fn total_inductor_energy(&self) -> Joules {
        self.total_inductor_energy
    }

    /// Maximum componentwise MNA backward error at this sample.
    pub const fn componentwise_backward_error(&self) -> f64 {
        self.componentwise_backward_error
    }

    /// Discrete energy balance across the interval ending at this sample. The
    /// first interval begins at the configured initial conditions. Backward
    /// Euler numerical dissipation is shown separately from resistor heat.
    pub const fn energy_balance(&self) -> &TransientEnergyBalance {
        &self.energy_balance
    }
}

/// Signed energy accounting for one completed backward-Euler interval.
///
/// The residual is
/// `source delivery - resistor heat - diode junction heat - diode series
/// resistance heat - stored-energy change - numerical dissipation`. Source
/// delivery is signed, so sources that absorb energy have negative values.
/// The numerical dissipation is the known discrete loss of backward Euler and
/// is not physical heat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransientEnergyBalance {
    source_energy_delivered: Joules,
    resistor_energy_dissipated: Joules,
    diode_conduction_heat: Joules,
    diode_series_resistance_heat: Joules,
    capacitor_energy_change: Joules,
    inductor_energy_change: Joules,
    backward_euler_numerical_dissipation: Joules,
    residual: Joules,
}

impl TransientEnergyBalance {
    /// Net energy delivered by independent sources during this interval.
    pub const fn source_energy_delivered(self) -> Joules {
        self.source_energy_delivered
    }

    /// Energy absorbed by resistors during this interval.
    pub const fn resistor_energy_dissipated(self) -> Joules {
        self.resistor_energy_dissipated
    }

    /// Heat generated in the Shockley junction during this interval.
    ///
    /// This is zero for LinearRlcCircuit samples. It is not diode energy
    /// storage; the model contains no junction capacitance or charge state.
    pub const fn diode_conduction_heat(self) -> Joules {
        self.diode_conduction_heat
    }

    /// Heat generated by the diode's lumped series resistance during this interval.
    /// This is zero for the existing zero-series-resistance diode model.
    pub const fn diode_series_resistance_heat(self) -> Joules {
        self.diode_series_resistance_heat
    }

    /// Change in total capacitor electric-field energy during this interval.
    pub const fn capacitor_energy_change(self) -> Joules {
        self.capacitor_energy_change
    }

    /// Change in total inductor magnetic-field energy during this interval.
    pub const fn inductor_energy_change(self) -> Joules {
        self.inductor_energy_change
    }

    /// Energy numerically dissipated by backward Euler across reactive
    /// elements. This is not physical resistor heat.
    pub const fn backward_euler_numerical_dissipation(self) -> Joules {
        self.backward_euler_numerical_dissipation
    }

    /// Magnitude of the interval residual divided by the sum of the
    /// absolute ledger terms. A quiescent interval has zero residual.
    pub fn normalized_residual(self) -> f64 {
        let terms = [
            self.source_energy_delivered,
            self.resistor_energy_dissipated,
            self.diode_conduction_heat,
            self.diode_series_resistance_heat,
            self.capacitor_energy_change,
            self.inductor_energy_change,
            self.backward_euler_numerical_dissipation,
        ];
        // Scale before summing to avoid overflow when large terms cancel.
        let max = terms.iter().map(|x| x.get().abs()).fold(0., f64::max);
        if max == 0. {
            return 0.;
        }
        (self.residual.get().abs() / max) / terms.iter().map(|x| x.get().abs() / max).sum::<f64>()
    }

    /// Signed energy-accounting residual for this interval.
    pub const fn residual(self) -> Joules {
        self.residual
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
    InitialDiodeVoltageUndetermined {
        element: String,
    },
    InvalidTimeStep(f64),
    InvalidCoupling {
        first: String,
        second: String,
        reason: &'static str,
    },
    InvalidEndTime(f64),
    InvalidSwitch {
        time: f64,
        element: String,
        reason: &'static str,
    },
    InvalidAdaptiveOption {
        name: &'static str,
        value: f64,
    },
    InvalidAdaptiveStepOrdering {
        initial_step: f64,
        min_trial_step: f64,
        max_trial_step: f64,
    },
    InvalidAdaptiveRejectionLimit,
    AdaptiveRunnerRequiresWaveformRunner,
    AdaptiveStepUnderflow {
        time: f64,
        trial_span: f64,
    },
    AdaptiveStepRejectedAtMinimum {
        time: f64,
        trial_span: f64,
        error_norm: f64,
        min_trial_step: f64,
        event_limited: bool,
    },
    AdaptiveRejectionLimit {
        time: f64,
        max_rejections: usize,
    },
    AdaptiveObservableMismatch,
    AdaptiveErrorEstimateNonFinite,
    ZeroSteps,
    NoReactiveElements,
    InvalidVoltageWaveform(String),
    InvalidCurrentWaveform(String),
    RunEndsBeyondWaveform {
        end_time: f64,
        waveform_end: f64,
    },
    LegacyRunnerWithWaveformSources,
    WaveformSampleCountOverflow,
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
    InvalidCompanionResistance {
        element: String,
    },
    NonFiniteCompanionHistory(String),
    CompanionIdentifierExhausted,
    NonlinearSolve(CircuitError),
    NonlinearDidNotConverge {
        iterations: usize,
        backward_error: f64,
        diagnostics: DcNewtonFailureDiagnostics,
    },
    NonlinearLineSearchFailed {
        iteration: usize,
        backward_error: f64,
        diagnostics: DcNewtonFailureDiagnostics,
    },
    NonFiniteNonlinearSolve(CircuitError),
    NegativeDiodeConductionHeat {
        element: String,
        joules: f64,
    },
    NonFiniteCapacitorState(String),
    NonFiniteInductorState(String),
    NonFiniteAssembledSystem,
    NonFiniteBranchCurrent(String),
    NonFiniteStoredEnergy(String),
    NonFiniteTotalStoredEnergy,
    NonFiniteEnergyBalance,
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
            Self::InitialDiodeVoltageUndetermined { element } => write!(
                f,
                "initial voltage across Shockley diode {element:?} is not fixed by ideal voltage sources or capacitor initial voltages"
            ),
            Self::InvalidTimeStep(seconds) => write!(
                f,
                "backward-Euler timestep must be finite and positive, got {seconds} s"
            ),
            Self::InvalidSwitch {time, element, reason} => write!(f, "invalid switch for {element:?} at {time} s, {reason}"),
            Self::InvalidCoupling {first, second, reason} => write!(f, "invalid coupling of {first:?} and {second:?}, {reason}"),
            Self::InvalidEndTime(seconds) => write!(
                f,
                "backward-Euler waveform run end time must be finite and positive, got {seconds} s"
            ),
            Self::InvalidAdaptiveOption { name, value } => write!(
                f,
                "adaptive backward-Euler option {name} must be finite and positive, got {value}"
            ),
            Self::InvalidAdaptiveStepOrdering {
                initial_step,
                min_trial_step,
                max_trial_step,
            } => write!(
                f,
                "adaptive backward-Euler steps require min <= initial <= max, got {min_trial_step} <= {initial_step} <= {max_trial_step} s"
            ),
            Self::InvalidAdaptiveRejectionLimit => {
                f.write_str("adaptive backward-Euler rejection limit must be positive")
            }
            Self::AdaptiveRunnerRequiresWaveformRunner => f.write_str(
                "adaptive run found PWL sources; use run_adaptive_backward_euler_with_waveforms",
            ),
            Self::AdaptiveStepUnderflow { time, trial_span } => write!(
                f,
                "adaptive backward-Euler trial at {time} s cannot advance by {trial_span} s in f64"
            ),
            Self::AdaptiveStepRejectedAtMinimum {
                time,
                trial_span,
                error_norm,
                min_trial_step,
                event_limited,
            } => write!(
                f,
                "adaptive backward-Euler trial at {time} s with span {trial_span} s was rejected at the minimum step {min_trial_step} s (error norm {error_norm:e}, event-limited: {event_limited})"
            ),
            Self::AdaptiveRejectionLimit {
                time,
                max_rejections,
            } => write!(
                f,
                "adaptive backward-Euler exceeded {max_rejections} rejected trials at {time} s"
            ),
            Self::AdaptiveObservableMismatch => f.write_str(
                "adaptive backward-Euler coarse and fine solves produced different observable sets",
            ),
            Self::AdaptiveErrorEstimateNonFinite => {
                f.write_str("adaptive backward-Euler produced a non-finite error estimate")
            }
            Self::ZeroSteps => f.write_str("transient run requires at least one step"),
            Self::NoReactiveElements => {
                f.write_str("transient run requires at least one capacitor or inductor")
            }
            Self::InvalidVoltageWaveform(reason) => {
                write!(f, "invalid piecewise-linear voltage waveform: {reason}")
            }
            Self::InvalidCurrentWaveform(reason) => {
                write!(f, "invalid piecewise-linear current waveform: {reason}")
            }
            Self::RunEndsBeyondWaveform {
                end_time,
                waveform_end,
            } => write!(
                f,
                "waveform run ends at {end_time} s, beyond source waveform coverage ending at {waveform_end} s"
            ),
            Self::LegacyRunnerWithWaveformSources => f.write_str(
                "fixed-step run_backward_euler cannot run piecewise-linear sources; use run_backward_euler_with_waveforms",
            ),
            Self::WaveformSampleCountOverflow => {
                f.write_str("waveform schedule requires an unrepresentable number of samples")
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
            Self::InvalidCompanionResistance { element } => write!(
                f,
                "element {element:?} produced an unrepresentable backward-Euler companion resistance"
            ),
            Self::NonFiniteCompanionHistory(element) => write!(
                f,
                "element {element:?} produced a non-finite backward-Euler history current"
            ),
            Self::CompanionIdentifierExhausted => {
                f.write_str("could not allocate a unique backward-Euler companion identifier")
            }
            Self::NonlinearSolve(error) => {
                write!(f, "nonlinear backward-Euler MNA solve failed: {error}")
            }
            Self::NonlinearDidNotConverge {
                iterations,
                backward_error,
                diagnostics,
            } => write!(
                f,
                "backward-Euler nonlinear solve did not converge after {iterations} updates; componentwise backward error {backward_error:e}; {diagnostics}"
            ),
            Self::NonlinearLineSearchFailed {
                iteration,
                backward_error,
                diagnostics,
            } => write!(
                f,
                "backward-Euler nonlinear line search failed at update {iteration}; componentwise backward error {backward_error:e}; {diagnostics}"
            ),
            Self::NonFiniteNonlinearSolve(error) => {
                write!(f, "backward-Euler nonlinear solve produced non-finite arithmetic: {error}")
            }
            Self::NegativeDiodeConductionHeat { element, joules } => write!(
                f,
                "Shockley diode {element:?} produced negative conduction heat {joules:e} J"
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
            Self::NonFiniteEnergyBalance => {
                f.write_str("transient interval energy balance contains a non-finite, unrepresentable, or under-resolved value")
            }
        }
    }
}

impl std::error::Error for TransientError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Circuit(error)
            | Self::InitialStateSolveFailure(error)
            | Self::NonlinearSolve(error)
            | Self::NonFiniteNonlinearSolve(error) => Some(error),
            _ => None,
        }
    }
}

impl From<CircuitError> for TransientError {
    fn from(value: CircuitError) -> Self {
        Self::Circuit(value)
    }
}

/// Multiplies nonnegative finite factors without losing a representable final
/// product to an intermediate overflow or underflow. If the final result is
/// outside f64's normal finite range, the caller reports an energy error
/// instead of silently accepting a low-precision subnormal energy.
fn checked_nonnegative_product(factors: &[f64]) -> Option<f64> {
    if factors
        .iter()
        .any(|factor| !factor.is_finite() || *factor < 0.0)
    {
        return None;
    }
    if factors.contains(&0.0) {
        return Some(0.0);
    }

    let mut direct = 1.0;
    for (index, factor) in factors.iter().copied().enumerate() {
        direct *= factor;
        if index + 1 < factors.len() && !direct.is_normal() {
            break;
        }
        if index + 1 == factors.len() && direct.is_normal() {
            return Some(direct);
        }
    }

    let log2_product = factors.iter().map(|factor| factor.log2()).sum::<f64>();
    if !log2_product.is_finite() {
        return None;
    }
    let scaled = log2_product.exp2();
    (scaled.is_finite() && scaled.is_normal()).then_some(scaled)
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

    fn close(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "actual {actual:.16e}, expected {expected:.16e}, tolerance {tolerance:.2e}"
        );
    }

    fn ramp_waveform() -> PiecewiseLinearVoltageWaveform {
        PiecewiseLinearVoltageWaveform::new(vec![
            (seconds(0.0), volts(0.0)),
            (seconds(0.5), volts(1.0)),
            (seconds(1.0), volts(0.0)),
        ])
        .unwrap()
    }

    fn current_ramp_waveform() -> PiecewiseLinearCurrentWaveform {
        PiecewiseLinearCurrentWaveform::new(vec![
            (seconds(0.0), amps(0.0)),
            (seconds(0.5), amps(1.0e-3)),
            (seconds(1.0), amps(0.0)),
        ])
        .unwrap()
    }

    fn pwl_rc_circuit() -> (LinearRlcCircuit, NodeId, NodeId) {
        let mut circuit = LinearRlcCircuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let output = circuit.add_node("output").unwrap();
        circuit
            .add_piecewise_linear_voltage_source(
                "V1",
                supply.clone(),
                NodeId::ground(),
                ramp_waveform(),
            )
            .unwrap();
        circuit
            .add_resistor("R1", supply.clone(), output.clone(), ohms(1_000.0))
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
        (circuit, supply, output)
    }

    fn pwl_current_rc_circuit() -> (LinearRlcCircuit, NodeId) {
        let mut circuit = LinearRlcCircuit::new();
        let output = circuit.add_node("output").unwrap();
        circuit
            .add_piecewise_linear_current_source(
                "I1",
                NodeId::ground(),
                output.clone(),
                current_ramp_waveform(),
            )
            .unwrap();
        circuit
            .add_resistor("R1", output.clone(), NodeId::ground(), ohms(1_000.0))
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

    fn adaptive_options(
        initial_step: f64,
        min_trial_step: f64,
        max_trial_step: f64,
        voltage_atol: f64,
        current_atol: f64,
        relative_tolerance: f64,
    ) -> AdaptiveBackwardEulerOptions {
        AdaptiveBackwardEulerOptions::new(
            seconds(initial_step),
            seconds(min_trial_step),
            seconds(max_trial_step),
            volts(voltage_atol),
            amps(current_atol),
            relative_tolerance,
            32,
        )
        .unwrap()
    }

    #[test]
    fn adaptive_backward_euler_tracks_rc_reference_and_tightening_tolerance_reduces_error() {
        // Independent continuous reference: a 12 V ideal source, 1 kΩ series
        // resistor, and 1 µF capacitor have tau = R*C = 1 ms and
        // V_C(t) = 12*(1-exp(-t/tau)). The local step-doubling controller
        // targets its normalized one-step estimate; endpoint error is checked
        // against the analytic solution separately.
        let (circuit, output) = rc_charging_circuit();
        let loose = adaptive_options(3.0e-3, 1.0e-8, 4.0e-3, 5.0e-2, 5.0e-5, 1.0e-2);
        let tight = adaptive_options(3.0e-3, 1.0e-8, 4.0e-3, 5.0e-4, 5.0e-7, 1.0e-4);
        let end_time = 10.0e-3;
        let loose_samples = circuit
            .run_adaptive_backward_euler(seconds(end_time), loose)
            .unwrap();
        let tight_samples = circuit
            .run_adaptive_backward_euler(seconds(end_time), tight)
            .unwrap();
        let reference_voltage = 12.0 * (1.0 - (-end_time / 1.0e-3).exp());
        let loose_error = (loose_samples
            .last()
            .unwrap()
            .node_voltage(&output)
            .unwrap()
            .get()
            - reference_voltage)
            .abs();
        let tight_error = (tight_samples
            .last()
            .unwrap()
            .node_voltage(&output)
            .unwrap()
            .get()
            - reference_voltage)
            .abs();
        assert_eq!(loose_samples.last().unwrap().time().get(), end_time);
        assert_eq!(tight_samples.last().unwrap().time().get(), end_time);
        assert!(
            tight_error < loose_error,
            "tight={tight_error:e} ({} V), loose={loose_error:e} ({} V), reference={reference_voltage} V",
            tight_samples.last().unwrap().node_voltage(&output).unwrap().get(),
            loose_samples.last().unwrap().node_voltage(&output).unwrap().get(),
        );
        assert!(tight_error < 5.0e-3, "endpoint error {tight_error:e} V");
        for samples in [&loose_samples, &tight_samples] {
            let mut previous_time = 0.0;
            for sample in samples.iter() {
                let interval = sample.time().get() - previous_time;
                assert!(interval > 0.0 && interval <= 4.0e-3);
                assert_adaptive_energy_residual(sample.energy_balance());
                previous_time = sample.time().get();
            }
        }
    }

    #[test]
    fn adaptive_waveform_runner_lands_on_voltage_and_current_knots_and_keeps_ledger() {
        let voltage_knot_time = 7.0e-4;
        let current_knot_time = 1.0e-3;
        let end_time = 1.5e-3;
        let mut circuit = LinearRlcCircuit::new();
        let voltage_supply = circuit.add_node("voltage-supply").unwrap();
        let voltage_output = circuit.add_node("voltage-output").unwrap();
        circuit
            .add_piecewise_linear_voltage_source(
                "V1",
                voltage_supply.clone(),
                NodeId::ground(),
                PiecewiseLinearVoltageWaveform::new(vec![
                    (seconds(0.0), volts(0.0)),
                    (seconds(voltage_knot_time), volts(1.0)),
                    (seconds(end_time), volts(0.0)),
                ])
                .unwrap(),
            )
            .unwrap();
        circuit
            .add_resistor("RV1", voltage_supply, voltage_output.clone(), ohms(1_000.0))
            .unwrap();
        circuit
            .add_capacitor(
                "CV1",
                voltage_output,
                NodeId::ground(),
                farads(1.0e-6),
                volts(0.0),
            )
            .unwrap();

        let current_output = circuit.add_node("current-output").unwrap();
        circuit
            .add_piecewise_linear_current_source(
                "I1",
                NodeId::ground(),
                current_output.clone(),
                PiecewiseLinearCurrentWaveform::new(vec![
                    (seconds(0.0), amps(0.0)),
                    (seconds(current_knot_time), amps(1.0e-3)),
                    (seconds(end_time), amps(0.0)),
                ])
                .unwrap(),
            )
            .unwrap();
        circuit
            .add_resistor(
                "RI1",
                current_output.clone(),
                NodeId::ground(),
                ohms(1_000.0),
            )
            .unwrap();
        circuit
            .add_capacitor(
                "CI1",
                current_output,
                NodeId::ground(),
                farads(1.0e-6),
                volts(0.0),
            )
            .unwrap();

        let samples = circuit
            .run_adaptive_backward_euler_with_waveforms(
                seconds(end_time),
                adaptive_options(6.0e-4, 1.0e-8, 8.0e-4, 1.0e-2, 1.0e-5, 1.0e-2),
            )
            .unwrap();
        assert!(samples
            .iter()
            .any(|sample| sample.time().get() == voltage_knot_time));
        assert!(samples
            .iter()
            .any(|sample| sample.time().get() == current_knot_time));
        assert_eq!(samples.last().unwrap().time().get(), end_time);
        let mut previous_time = 0.0;
        for sample in &samples {
            let sample_time = sample.time().get();
            assert!(!(previous_time < voltage_knot_time && sample_time > voltage_knot_time));
            assert!(!(previous_time < current_knot_time && sample_time > current_knot_time));
            assert_energy_residual_within_mna_tolerance(sample.energy_balance());
            previous_time = sample_time;
        }
    }

    #[test]
    fn adaptive_options_and_minimum_step_rejections_are_explicit() {
        assert!(matches!(
            AdaptiveBackwardEulerOptions::new(
                seconds(0.0),
                seconds(1.0e-6),
                seconds(1.0e-3),
                volts(1.0e-3),
                amps(1.0e-6),
                1.0e-3,
                4,
            ),
            Err(TransientError::InvalidAdaptiveOption {
                name: "initial_step",
                ..
            })
        ));
        assert!(matches!(
            AdaptiveBackwardEulerOptions::new(
                seconds(1.0e-3),
                seconds(2.0e-3),
                seconds(1.0e-3),
                volts(1.0e-3),
                amps(1.0e-6),
                1.0e-3,
                4,
            ),
            Err(TransientError::InvalidAdaptiveStepOrdering { .. })
        ));
        assert!(matches!(
            AdaptiveBackwardEulerOptions::new(
                seconds(1.0e-3),
                seconds(1.0e-6),
                seconds(1.0e-3),
                volts(1.0e-3),
                amps(1.0e-6),
                f64::NAN,
                4,
            ),
            Err(TransientError::InvalidAdaptiveOption {
                name: "relative_tolerance",
                ..
            })
        ));

        let (circuit, _) = rc_charging_circuit();
        let strict = AdaptiveBackwardEulerOptions::new(
            seconds(1.0e-3),
            seconds(1.0e-3),
            seconds(1.0e-3),
            volts(1.0e-12),
            amps(1.0e-15),
            1.0e-12,
            4,
        )
        .unwrap();
        assert!(matches!(
            circuit.run_adaptive_backward_euler(seconds(1.0e-3), strict),
            Err(TransientError::AdaptiveStepRejectedAtMinimum { .. })
        ));
    }

    #[test]
    fn adaptive_runner_allows_accepted_final_sync_span_below_minimum() {
        let (circuit, output) = rc_charging_circuit();
        let end_time = 1.0e-6;
        let options = adaptive_options(1.0e-3, 1.0e-3, 1.0e-3, 1.0e-1, 1.0e-3, 1.0e-1);
        let samples = circuit
            .run_adaptive_backward_euler(seconds(end_time), options)
            .unwrap();

        assert_eq!(samples.len(), 2);
        assert_eq!(samples.last().unwrap().time().get(), end_time);
        assert!(samples[0].time().get() > 0.0);
        assert!(samples[0].time().get() < end_time);
        assert!(samples.last().unwrap().node_voltage(&output).unwrap().get() > 0.0);
        for sample in &samples {
            assert_adaptive_energy_residual(sample.energy_balance());
        }
    }

    #[test]
    fn adaptive_constant_source_runner_requires_waveform_api_for_pwl_sources() {
        let (circuit, _, _) = pwl_rc_circuit();
        assert!(matches!(
            circuit.run_adaptive_backward_euler(
                seconds(1.0e-3),
                adaptive_options(1.0e-4, 1.0e-8, 2.0e-4, 1.0e-2, 1.0e-5, 1.0e-2),
            ),
            Err(TransientError::AdaptiveRunnerRequiresWaveformRunner)
        ));
    }

    #[test]
    fn adaptive_error_norm_includes_terminal_capacitor_voltages() {
        let (circuit, _) = rc_charging_circuit();
        let sample = circuit
            .run_backward_euler(seconds(1.0e-4), 1)
            .unwrap()
            .remove(0);
        let mut fine = sample.clone();
        fine.capacitor_voltages.insert(
            "C1".to_owned(),
            volts(sample.capacitor_voltage("C1").unwrap().get() + 1.0),
        );
        let options = adaptive_options(1.0e-4, 1.0e-8, 1.0e-3, 1.0e-3, 1.0e-6, 1.0e-3);
        assert!(adaptive_error_norm(&sample, &fine, options).unwrap() > 1.0);
    }

    #[test]
    fn pwl_rc_run_inserts_knots_and_matches_backward_euler_recurrence_and_energy() {
        // Reference: the backward-Euler RC recurrence is derived directly
        // from KCL and i_C = C * (v_n - v_(n-1)) / h_n. With R=1 kΩ,
        // C=1 µF and source knots (0,0), (0.5,1), (1,0), the schedule is
        // 0.3, 0.5, 0.6, 0.9, 1.0 s and source values are 0.6, 1, 0.8,
        // 0.2, 0 V. Tolerance allows f64 roundoff and the MNA backward error.
        let (circuit, supply, output) = pwl_rc_circuit();
        let samples = circuit
            .run_backward_euler_with_waveforms(seconds(0.3), seconds(1.0))
            .unwrap();
        let expected_times = [0.3, 0.5, 0.6, 0.9, 1.0];
        let expected_sources = [0.6, 1.0, 0.8, 0.2, 0.0];
        assert_eq!(samples.len(), expected_times.len());

        let resistance = 1_000.0;
        let capacitance = 1.0e-6;
        let mut previous_time = 0.0;
        let mut previous_capacitor_voltage = 0.0;
        for (index, sample) in samples.iter().enumerate() {
            let time = sample.time().get();
            let source = expected_sources[index];
            let interval = time - previous_time;
            close(time, expected_times[index], 2.0e-16);
            close(sample.node_voltage(&supply).unwrap().get(), source, 2.0e-16);
            let ratio = resistance * capacitance / interval;
            let expected_capacitor_voltage =
                (source + ratio * previous_capacitor_voltage) / (1.0 + ratio);
            let expected_current = (source - expected_capacitor_voltage) / resistance;
            close(
                sample.node_voltage(&output).unwrap().get(),
                expected_capacitor_voltage,
                2.0e-13,
            );
            close(
                sample.branch_current("V1").unwrap().get(),
                -expected_current,
                2.0e-13,
            );

            let expected_source_work = interval * source * expected_current;
            let expected_resistor_heat =
                interval * resistance * expected_current * expected_current;
            let delta_voltage = expected_capacitor_voltage - previous_capacitor_voltage;
            let expected_capacitor_energy_change = 0.5
                * capacitance
                * (expected_capacitor_voltage * expected_capacitor_voltage
                    - previous_capacitor_voltage * previous_capacitor_voltage);
            let expected_be_dissipation = 0.5 * capacitance * delta_voltage * delta_voltage;
            let balance = sample.energy_balance();
            close(
                balance.source_energy_delivered().get(),
                expected_source_work,
                2.0e-16,
            );
            close(
                balance.resistor_energy_dissipated().get(),
                expected_resistor_heat,
                2.0e-16,
            );
            close(
                balance.capacitor_energy_change().get(),
                expected_capacitor_energy_change,
                2.0e-16,
            );
            close(
                balance.backward_euler_numerical_dissipation().get(),
                expected_be_dissipation,
                2.0e-16,
            );
            assert_energy_residual_within_mna_tolerance(balance);
            previous_time = time;
            previous_capacitor_voltage = expected_capacitor_voltage;
        }
    }

    #[test]
    fn pwl_current_rc_run_matches_backward_euler_recurrence_signs_and_energy() {
        // Reference: KCL gives I_s = V/R + C*(V_n - V_(n-1))/h for a
        // current source oriented ground-to-node. For R=1 kΩ, C=1 µF,
        // knots (0,0), (0.5,1 mA), (1,0), max_step=0.3 s and end=1 s,
        // exact knot insertion yields source values 0.6, 1, 0.8, 0.2, 0 mA
        // at 0.3, 0.5, 0.6, 0.9, 1.0 s. Absolute state tolerance is
        // 2e-13 V and 2e-16 A for MNA/f64 error; energy-term tolerance is
        // 2e-16 J. This validates the declared linear lumped circuit only.
        let (circuit, output) = pwl_current_rc_circuit();
        let samples = circuit
            .run_backward_euler_with_waveforms(seconds(0.3), seconds(1.0))
            .unwrap();
        let expected_times = [0.3, 0.5, 0.6, 0.9, 1.0];
        let expected_source_currents = [0.6e-3, 1.0e-3, 0.8e-3, 0.2e-3, 0.0];
        assert_eq!(samples.len(), expected_times.len());

        let resistance = 1_000.0;
        let capacitance = 1.0e-6;
        let mut previous_time = 0.0;
        let mut previous_voltage = 0.0;
        for (index, sample) in samples.iter().enumerate() {
            let time = sample.time().get();
            let source_current = expected_source_currents[index];
            let interval = time - previous_time;
            close(time, expected_times[index], 2.0e-16);
            let storage_conductance = capacitance / interval;
            let expected_voltage = (source_current + storage_conductance * previous_voltage)
                / (1.0 / resistance + storage_conductance);
            let resistor_current = expected_voltage / resistance;
            let capacitor_current = capacitance * (expected_voltage - previous_voltage) / interval;
            close(
                sample.node_voltage(&output).unwrap().get(),
                expected_voltage,
                2.0e-13,
            );
            close(
                sample.branch_current("I1").unwrap().get(),
                source_current,
                2.0e-16,
            );
            close(
                source_current,
                resistor_current + capacitor_current,
                2.0e-16,
            );

            let expected_source_work = interval * expected_voltage * source_current;
            let expected_resistor_heat =
                interval * resistance * resistor_current * resistor_current;
            let delta_voltage = expected_voltage - previous_voltage;
            let expected_capacitor_energy_change = 0.5
                * capacitance
                * (expected_voltage * expected_voltage - previous_voltage * previous_voltage);
            let expected_be_dissipation = 0.5 * capacitance * delta_voltage * delta_voltage;
            let balance = sample.energy_balance();
            close(
                balance.source_energy_delivered().get(),
                expected_source_work,
                2.0e-16,
            );
            close(
                balance.resistor_energy_dissipated().get(),
                expected_resistor_heat,
                2.0e-16,
            );
            close(
                balance.capacitor_energy_change().get(),
                expected_capacitor_energy_change,
                2.0e-16,
            );
            close(
                balance.backward_euler_numerical_dissipation().get(),
                expected_be_dissipation,
                2.0e-16,
            );
            assert_energy_residual_within_mna_tolerance(balance);
            previous_time = time;
            previous_voltage = expected_voltage;
        }
    }

    #[test]
    fn pwl_current_and_voltage_sources_share_exact_knot_schedule() {
        let mut circuit = LinearRlcCircuit::new();
        let voltage_supply = circuit.add_node("voltage-supply").unwrap();
        let voltage_output = circuit.add_node("voltage-output").unwrap();
        circuit
            .add_piecewise_linear_voltage_source(
                "V1",
                voltage_supply.clone(),
                NodeId::ground(),
                PiecewiseLinearVoltageWaveform::new(vec![
                    (seconds(0.0), volts(0.0)),
                    (seconds(0.4), volts(1.0)),
                    (seconds(1.0), volts(0.0)),
                ])
                .unwrap(),
            )
            .unwrap();
        circuit
            .add_resistor(
                "RV1",
                voltage_supply.clone(),
                voltage_output.clone(),
                ohms(1_000.0),
            )
            .unwrap();
        circuit
            .add_capacitor(
                "CV1",
                voltage_output,
                NodeId::ground(),
                farads(1.0e-6),
                volts(0.0),
            )
            .unwrap();

        let current_output = circuit.add_node("current-output").unwrap();
        circuit
            .add_piecewise_linear_current_source(
                "I1",
                NodeId::ground(),
                current_output.clone(),
                current_ramp_waveform(),
            )
            .unwrap();
        circuit
            .add_resistor(
                "RI1",
                current_output.clone(),
                NodeId::ground(),
                ohms(1_000.0),
            )
            .unwrap();
        circuit
            .add_capacitor(
                "CI1",
                current_output.clone(),
                NodeId::ground(),
                farads(1.0e-6),
                volts(0.0),
            )
            .unwrap();

        let samples = circuit
            .run_backward_euler_with_waveforms(seconds(0.3), seconds(1.0))
            .unwrap();
        let expected_times = [0.3, 0.4, 0.5, 0.6, 0.9, 1.0];
        let expected_voltage_source_values = [0.75, 1.0, 5.0 / 6.0, 2.0 / 3.0, 1.0 / 6.0, 0.0];
        let expected_current_source_values = [0.6e-3, 0.8e-3, 1.0e-3, 0.8e-3, 0.2e-3, 0.0];
        assert_eq!(samples.len(), expected_times.len());
        for (index, sample) in samples.iter().enumerate() {
            close(sample.time().get(), expected_times[index], 2.0e-16);
            close(
                sample.node_voltage(&voltage_supply).unwrap().get(),
                expected_voltage_source_values[index],
                2.0e-15,
            );
            close(
                sample.branch_current("I1").unwrap().get(),
                expected_current_source_values[index],
                2.0e-16,
            );
        }
    }

    #[test]
    fn pwl_voltage_waveform_rejects_invalid_knots() {
        assert!(matches!(
            PiecewiseLinearVoltageWaveform::new(vec![(seconds(0.0), volts(0.0))]),
            Err(TransientError::InvalidVoltageWaveform(_))
        ));
        assert!(matches!(
            PiecewiseLinearVoltageWaveform::new(vec![
                (seconds(0.1), volts(0.0)),
                (seconds(1.0), volts(1.0)),
            ]),
            Err(TransientError::InvalidVoltageWaveform(_))
        ));
        assert!(matches!(
            PiecewiseLinearVoltageWaveform::new(vec![
                (seconds(0.0), volts(0.0)),
                (seconds(0.5), volts(1.0)),
                (seconds(0.5), volts(2.0)),
            ]),
            Err(TransientError::InvalidVoltageWaveform(_))
        ));
        assert!(matches!(
            PiecewiseLinearVoltageWaveform::new(vec![
                (seconds(0.0), volts(0.0)),
                (seconds(0.5), volts(1.0)),
                (seconds(0.4), volts(2.0)),
            ]),
            Err(TransientError::InvalidVoltageWaveform(_))
        ));
        assert!(matches!(
            PiecewiseLinearVoltageWaveform::new(vec![
                (seconds(0.0), volts(0.0)),
                (seconds(-0.1), volts(1.0)),
            ]),
            Err(TransientError::InvalidVoltageWaveform(_))
        ));
    }

    #[test]
    fn pwl_current_waveform_rejects_invalid_knots() {
        assert!(matches!(
            PiecewiseLinearCurrentWaveform::new(vec![(seconds(0.0), amps(0.0))]),
            Err(TransientError::InvalidCurrentWaveform(_))
        ));
        assert!(matches!(
            PiecewiseLinearCurrentWaveform::new(vec![
                (seconds(0.1), amps(0.0)),
                (seconds(1.0), amps(1.0e-3)),
            ]),
            Err(TransientError::InvalidCurrentWaveform(_))
        ));
        assert!(matches!(
            PiecewiseLinearCurrentWaveform::new(vec![
                (seconds(0.0), amps(0.0)),
                (seconds(0.5), amps(1.0e-3)),
                (seconds(0.5), amps(2.0e-3)),
            ]),
            Err(TransientError::InvalidCurrentWaveform(_))
        ));
        assert!(matches!(
            PiecewiseLinearCurrentWaveform::new(vec![
                (seconds(0.0), amps(0.0)),
                (seconds(0.5), amps(1.0e-3)),
                (seconds(0.4), amps(2.0e-3)),
            ]),
            Err(TransientError::InvalidCurrentWaveform(_))
        ));
        assert!(matches!(
            PiecewiseLinearCurrentWaveform::new(vec![
                (seconds(0.0), amps(0.0)),
                (seconds(-0.1), amps(1.0e-3)),
            ]),
            Err(TransientError::InvalidCurrentWaveform(_))
        ));
    }

    #[test]
    fn pwl_current_runner_rejects_out_of_domain_end_time_and_legacy_runner() {
        let (circuit, _) = pwl_current_rc_circuit();
        assert!(matches!(
            circuit.run_backward_euler_with_waveforms(seconds(0.3), seconds(1.1)),
            Err(TransientError::RunEndsBeyondWaveform {
                end_time: 1.1,
                waveform_end: 1.0,
            })
        ));
        assert!(matches!(
            circuit.run_backward_euler(seconds(0.1), 10),
            Err(TransientError::LegacyRunnerWithWaveformSources)
        ));
    }

    #[test]
    fn pwl_runner_rejects_out_of_domain_end_time_and_legacy_runner() {
        let (circuit, _, _) = pwl_rc_circuit();
        assert!(matches!(
            circuit.run_backward_euler_with_waveforms(seconds(0.3), seconds(1.1)),
            Err(TransientError::RunEndsBeyondWaveform {
                end_time: 1.1,
                waveform_end: 1.0,
            })
        ));
        assert!(matches!(
            circuit.run_backward_euler_with_waveforms(seconds(0.3), seconds(0.0)),
            Err(TransientError::InvalidEndTime(0.0))
        ));
        assert!(matches!(
            circuit.run_backward_euler(seconds(0.1), 10),
            Err(TransientError::LegacyRunnerWithWaveformSources)
        ));
    }

    #[test]
    fn checked_energy_product_preserves_finite_products_and_rejects_range_loss() {
        let underflow_then_recover =
            checked_nonnegative_product(&[1.0e-300, 1.0e-300, 1.0e300, 1.0e300]).unwrap();
        close(underflow_then_recover, 1.0, 1.0e-12);
        let overflow_then_recover =
            checked_nonnegative_product(&[1.0e300, 1.0e300, 1.0e-300, 1.0e-300]).unwrap();
        close(overflow_then_recover, 1.0, 1.0e-12);
        assert!(checked_nonnegative_product(&[1.0e-300, 1.0e-300]).is_none());
        assert!(checked_nonnegative_product(&[f64::MAX, 2.0]).is_none());
        assert_eq!(checked_nonnegative_product(&[0.0, f64::MAX]), Some(0.0));
    }

    fn assert_energy_residual_within_mna_tolerance(balance: &TransientEnergyBalance) {
        // Accumulate magnitudes of the balance terms and allow the same
        // relative bound as the componentwise MNA solve. The residual includes
        // the accepted linear-solve error as well as f64 summation error;
        // backward-Euler discretization loss remains a separate exact term.
        let scale = balance.source_energy_delivered().get().abs()
            + balance.resistor_energy_dissipated().get().abs()
            + balance.diode_conduction_heat().get().abs()
            + balance.diode_series_resistance_heat().get().abs()
            + balance.capacitor_energy_change().get().abs()
            + balance.inductor_energy_change().get().abs()
            + balance.backward_euler_numerical_dissipation().get().abs();
        let tolerance = MAX_COMPONENTWISE_BACKWARD_ERROR * scale;
        assert!(
            balance.residual().get().abs() <= tolerance,
            "energy residual {:e} J exceeds MNA relative tolerance × scale {:e} J",
            balance.residual().get(),
            tolerance
        );
    }

    fn assert_adaptive_energy_residual(balance: &TransientEnergyBalance) {
        // Adaptive runs commit two actual BE half steps. Their very short
        // intervals can make the energy residual a few ulps larger relative to
        // the interval's tiny energy terms than the fixed-step helper's strict
        // 1e-12 bound. Keep a tight 16x backward-error envelope; this still
        // checks the signed discrete balance on every committed interval.
        let scale = balance.source_energy_delivered().get().abs()
            + balance.resistor_energy_dissipated().get().abs()
            + balance.diode_conduction_heat().get().abs()
            + balance.diode_series_resistance_heat().get().abs()
            + balance.capacitor_energy_change().get().abs()
            + balance.inductor_energy_change().get().abs()
            + balance.backward_euler_numerical_dissipation().get().abs();
        assert!(
            balance.residual().get().abs() <= 16.0 * MAX_COMPONENTWISE_BACKWARD_ERROR * scale,
            "adaptive energy residual {:e} J exceeds 16× MNA relative tolerance × scale {:e} J",
            balance.residual().get(),
            scale
        );
    }

    #[derive(Clone, Copy)]
    struct ShockleyClampReference {
        dt: f64,
        capacitance: f64,
        source_voltage: f64,
        resistance: f64,
        saturation_current: f64,
        emission_coefficient: f64,
        temperature_k: f64,
        series_resistance: f64,
    }

    fn bisect_be_shockley_clamp_voltage(
        previous_voltage: f64,
        reference: &ShockleyClampReference,
    ) -> f64 {
        let thermal_voltage = 8.617_333_262_145_179e-5 * reference.temperature_k;
        let residual = |junction_voltage: f64| {
            let current = reference.saturation_current
                * (junction_voltage / (reference.emission_coefficient * thermal_voltage)).exp_m1();
            let terminal_voltage = junction_voltage + reference.series_resistance * current;
            reference.capacitance / reference.dt * (terminal_voltage - previous_voltage)
                + (terminal_voltage - reference.source_voltage) / reference.resistance
                + current
        };
        let mut lower = 0.0;
        let mut upper = reference.source_voltage;
        assert!(residual(lower) < 0.0);
        assert!(residual(upper) > 0.0);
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

    fn bisect_shockley_current_for_terminal_voltage(
        terminal_voltage: f64,
        reference: &ShockleyClampReference,
    ) -> (f64, f64) {
        let thermal_voltage = 8.617_333_262_145_179e-5 * reference.temperature_k;
        let current_at_junction = |junction_voltage: f64| {
            reference.saturation_current
                * (junction_voltage / (reference.emission_coefficient * thermal_voltage)).exp_m1()
        };
        let residual = |junction_voltage: f64| {
            junction_voltage + reference.series_resistance * current_at_junction(junction_voltage)
                - terminal_voltage
        };
        let mut lower = 0.0;
        let mut upper = terminal_voltage;
        assert!(terminal_voltage >= 0.0);
        for _ in 0..200 {
            let midpoint = lower + 0.5 * (upper - lower);
            if residual(midpoint) > 0.0 {
                upper = midpoint;
            } else {
                lower = midpoint;
            }
        }
        let junction_voltage = lower + 0.5 * (upper - lower);
        (junction_voltage, current_at_junction(junction_voltage))
    }

    fn bisect_be_shockley_terminal_voltage(
        previous_terminal_voltage: f64,
        reference: &ShockleyClampReference,
    ) -> f64 {
        let residual = |terminal_voltage: f64| {
            let (_, diode_current) =
                bisect_shockley_current_for_terminal_voltage(terminal_voltage, reference);
            reference.capacitance / reference.dt * (terminal_voltage - previous_terminal_voltage)
                + (terminal_voltage - reference.source_voltage) / reference.resistance
                + diode_current
        };
        let mut lower = 0.0;
        let mut upper = reference.source_voltage;
        assert!(residual(lower) < 0.0);
        assert!(residual(upper) > 0.0);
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

    fn bisect_be_shockley_current_source_voltage(
        previous_voltage: f64,
        source_current: f64,
        dt: f64,
    ) -> f64 {
        let capacitance = 1.0e-6;
        let resistance = 1.0e3;
        let saturation_current = 1.0e-12;
        let thermal_voltage = 8.617_333_262_145_179e-5 * 300.0;
        let residual = |voltage: f64| {
            let diode_current = saturation_current * (voltage / thermal_voltage).exp_m1();
            capacitance / dt * (voltage - previous_voltage) + voltage / resistance + diode_current
                - source_current
        };
        let mut lower = 0.0;
        let mut upper = 1.0;
        assert!(residual(lower) < 0.0);
        assert!(residual(upper) > 0.0);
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

    fn bisect_shockley_dc_current_source_voltage(source_current: f64) -> f64 {
        let residual = |voltage: f64| {
            let diode_current = 1.0e-12 * (voltage / (8.617_333_262_145_179e-5 * 300.0)).exp_m1();
            voltage / 1.0e3 + diode_current - source_current
        };
        let mut lower = 0.0;
        let mut upper = 1.0;
        assert!(residual(lower) < 0.0);
        assert!(residual(upper) > 0.0);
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

    fn shockley_rc_clamp(series_resistance: f64) -> (ShockleyRlcCircuit, NodeId, NodeId) {
        let mut circuit = ShockleyRlcCircuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let output = circuit.add_node("output").unwrap();
        circuit
            .add_voltage_source("V1", supply.clone(), NodeId::ground(), volts(1.0))
            .unwrap();
        circuit
            .add_resistor("R1", supply.clone(), output.clone(), ohms(1_000.0))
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
        if series_resistance == 0.0 {
            circuit
                .add_shockley_diode(
                    "D1",
                    output.clone(),
                    NodeId::ground(),
                    amps(1.0e-12),
                    1.0,
                    Kelvins::new(300.0).unwrap(),
                )
                .unwrap();
        } else {
            circuit
                .add_shockley_diode_with_series_resistance(
                    "D1",
                    output.clone(),
                    NodeId::ground(),
                    amps(1.0e-12),
                    1.0,
                    Kelvins::new(300.0).unwrap(),
                    ohms(series_resistance),
                )
                .unwrap();
        }
        (circuit, supply, output)
    }

    fn shockley_pwl_rc_ramp() -> (ShockleyRlcCircuit, NodeId, NodeId) {
        let mut circuit = ShockleyRlcCircuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let output = circuit.add_node("output").unwrap();
        let waveform = PiecewiseLinearVoltageWaveform::new(vec![
            (seconds(0.0), volts(0.0)),
            (seconds(2.5e-4), volts(1.0)),
            (seconds(5.5e-4), volts(1.4)),
            (seconds(1.0e-3), volts(1.4)),
        ])
        .unwrap();
        circuit
            .add_piecewise_linear_voltage_source("V1", supply.clone(), NodeId::ground(), waveform)
            .unwrap();
        circuit
            .add_resistor("R1", supply.clone(), output.clone(), ohms(1_000.0))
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
        circuit
            .add_shockley_diode_with_series_resistance(
                "D1",
                output.clone(),
                NodeId::ground(),
                amps(1.0e-12),
                1.0,
                Kelvins::new(300.0).unwrap(),
                ohms(18.0),
            )
            .unwrap();
        (circuit, supply, output)
    }

    #[test]
    fn shockley_pwl_voltage_ramp_matches_independent_bisection_and_energy() {
        // Independent reference: each endpoint solves scalar backward-Euler
        // KCL by bisection over the Shockley junction voltage, then reconstructs
        // terminal voltage using Rs*I. The bounded source knots are inserted
        // into the nominal schedule (max_step=0.2 ms), and source values are
        // checked at every endpoint. This validates a fixed-temperature,
        // no-junction-capacitance diode with no switching or thermal feedback;
        // endpoint source-work quadrature is the documented BE approximation.
        let (circuit, supply, output) = shockley_pwl_rc_ramp();
        let samples = circuit
            .run_backward_euler_with_waveforms(seconds(2.0e-4), seconds(9.0e-4))
            .unwrap();
        let expected_times = [2.0e-4, 2.5e-4, 4.0e-4, 5.5e-4, 6.0e-4, 8.0e-4, 9.0e-4];
        let expected_sources = [0.8, 1.0, 1.2, 1.4, 1.4, 1.4, 1.4];
        assert_eq!(samples.len(), expected_times.len());

        let resistance = 1.0e3;
        let capacitance = 1.0e-6;
        let saturation_current = 1.0e-12;
        let temperature_k = 300.0;
        let series_resistance = 18.0;
        let mut reference = ShockleyClampReference {
            dt: 0.0,
            capacitance,
            source_voltage: 0.0,
            resistance,
            saturation_current,
            emission_coefficient: 1.0,
            temperature_k,
            series_resistance,
        };
        let mut previous_time = 0.0;
        let mut previous_terminal_voltage = 0.0;
        for (index, sample) in samples.iter().enumerate() {
            let time = expected_times[index];
            let dt = time - previous_time;
            let source_voltage = expected_sources[index];
            reference.dt = dt;
            reference.source_voltage = source_voltage;
            let terminal_voltage =
                bisect_be_shockley_terminal_voltage(previous_terminal_voltage, &reference);
            let (junction_voltage, diode_current) =
                bisect_shockley_current_for_terminal_voltage(terminal_voltage, &reference);
            let resistor_current = (source_voltage - terminal_voltage) / resistance;
            let capacitor_current =
                capacitance * (terminal_voltage - previous_terminal_voltage) / dt;
            let source_energy = source_voltage * resistor_current * dt;
            let resistor_heat = resistor_current * resistor_current * resistance * dt;
            let junction_heat = junction_voltage * diode_current * dt;
            let series_heat = series_resistance * diode_current * diode_current * dt;
            let capacitor_energy_change =
                0.5 * capacitance * (terminal_voltage.powi(2) - previous_terminal_voltage.powi(2));
            let backward_euler_dissipation =
                0.5 * capacitance * (terminal_voltage - previous_terminal_voltage).powi(2);

            close(sample.time().get(), time, 2.0e-18);
            close(
                sample.node_voltage(&supply).unwrap().get(),
                source_voltage,
                2.0e-15,
            );
            close(
                sample.node_voltage(&output).unwrap().get(),
                terminal_voltage,
                2.0e-12,
            );
            close(
                sample.branch_current("R1").unwrap().get(),
                resistor_current,
                2.0e-15,
            );
            close(
                sample.branch_current("D1").unwrap().get(),
                diode_current,
                2.0e-15,
            );
            close(
                sample.branch_current("C1").unwrap().get(),
                capacitor_current,
                2.0e-15,
            );
            close(
                sample.branch_current("V1").unwrap().get(),
                -resistor_current,
                2.0e-15,
            );
            assert!(resistor_current > 0.0 && diode_current > 0.0 && capacitor_current > 0.0);
            // Original nonlinear MNA backward error and independently
            // reconstructed node KCL residual are both checked.
            assert!(sample.componentwise_backward_error() <= MAX_COMPONENTWISE_BACKWARD_ERROR);
            close(
                resistor_current - diode_current - capacitor_current,
                0.0,
                2.0e-15,
            );

            let energy = sample.energy_balance();
            close(
                energy.source_energy_delivered().get(),
                source_energy,
                2.0e-19,
            );
            close(
                energy.resistor_energy_dissipated().get(),
                resistor_heat,
                2.0e-19,
            );
            close(energy.diode_conduction_heat().get(), junction_heat, 2.0e-19);
            close(
                energy.diode_series_resistance_heat().get(),
                series_heat,
                2.0e-19,
            );
            close(
                energy.capacitor_energy_change().get(),
                capacitor_energy_change,
                2.0e-19,
            );
            close(
                energy.backward_euler_numerical_dissipation().get(),
                backward_euler_dissipation,
                2.0e-19,
            );
            assert_energy_residual_within_mna_tolerance(energy);
            previous_time = time;
            previous_terminal_voltage = terminal_voltage;
        }

        assert_eq!(
            circuit.run_backward_euler(seconds(2.0e-4), 1),
            Err(TransientError::LegacyRunnerWithWaveformSources)
        );
        assert_eq!(
            circuit.run_backward_euler_with_waveforms(seconds(0.0), seconds(9.0e-4)),
            Err(TransientError::InvalidTimeStep(0.0))
        );
        assert_eq!(
            circuit.run_backward_euler_with_waveforms(seconds(2.0e-4), seconds(0.0)),
            Err(TransientError::InvalidEndTime(0.0))
        );
        assert_eq!(
            circuit.run_backward_euler_with_waveforms(seconds(2.0e-4), seconds(1.1e-3)),
            Err(TransientError::RunEndsBeyondWaveform {
                end_time: 1.1e-3,
                waveform_end: 1.0e-3,
            })
        );
    }

    #[test]
    fn shockley_pwl_current_source_uses_initial_value_and_fixed_runner_rejects_it() {
        let mut circuit = ShockleyRlcCircuit::new();
        let output = circuit.add_node("output").unwrap();
        circuit
            .add_piecewise_linear_current_source(
                "I1",
                NodeId::ground(),
                output.clone(),
                PiecewiseLinearCurrentWaveform::new(vec![
                    (seconds(0.0), amps(1.0e-3)),
                    (seconds(4.0e-4), amps(0.8e-3)),
                    (seconds(1.0e-3), amps(0.0)),
                ])
                .unwrap(),
            )
            .unwrap();
        circuit
            .add_resistor("R1", output.clone(), NodeId::ground(), ohms(1_000.0))
            .unwrap();
        circuit
            .add_capacitor(
                "C1",
                output.clone(),
                NodeId::ground(),
                farads(1.0e-6),
                volts(bisect_shockley_dc_current_source_voltage(1.0e-3)),
            )
            .unwrap();
        circuit
            .add_shockley_diode(
                "D1",
                output.clone(),
                NodeId::ground(),
                amps(1.0e-12),
                1.0,
                Kelvins::new(300.0).unwrap(),
            )
            .unwrap();

        // The nonzero first source knot is matched by the capacitor's initial
        // voltage, chosen from an independent DC KCL bisection. The transient
        // runner must use the knot value in its initial KCL validation.
        let samples = circuit
            .run_backward_euler_with_waveforms(seconds(3.0e-4), seconds(8.0e-4))
            .unwrap();
        assert_eq!(
            samples
                .iter()
                .map(|sample| sample.time().get())
                .collect::<Vec<_>>(),
            vec![3.0e-4, 4.0e-4, 6.0e-4, 8.0e-4]
        );
        let expected_source_currents =
            [0.85e-3, 0.8e-3, (1.6 / 3.0) * 1.0e-3, (0.8 / 3.0) * 1.0e-3];
        let mut previous_time = 0.0;
        let mut previous_voltage = bisect_shockley_dc_current_source_voltage(1.0e-3);
        for (index, sample) in samples.iter().enumerate() {
            let time = sample.time().get();
            let dt = time - previous_time;
            let source_current = expected_source_currents[index];
            let voltage =
                bisect_be_shockley_current_source_voltage(previous_voltage, source_current, dt);
            let diode_current = 1.0e-12 * (voltage / (8.617_333_262_145_179e-5 * 300.0)).exp_m1();
            let resistor_current = voltage / 1.0e3;
            let capacitor_current = 1.0e-6 * (voltage - previous_voltage) / dt;
            let source_energy = voltage * source_current * dt;
            let resistor_heat = voltage * resistor_current * dt;
            let diode_heat = voltage * diode_current * dt;
            let capacitor_energy_change =
                0.5 * 1.0e-6 * (voltage.powi(2) - previous_voltage.powi(2));
            let backward_euler_dissipation = 0.5 * 1.0e-6 * (voltage - previous_voltage).powi(2);

            close(
                sample.node_voltage(&output).unwrap().get(),
                voltage,
                2.0e-12,
            );
            close(
                sample.branch_current("I1").unwrap().get(),
                source_current,
                2.0e-16,
            );
            close(
                sample.branch_current("R1").unwrap().get(),
                resistor_current,
                2.0e-15,
            );
            close(
                sample.branch_current("D1").unwrap().get(),
                diode_current,
                2.0e-15,
            );
            close(
                sample.branch_current("C1").unwrap().get(),
                capacitor_current,
                2.0e-15,
            );
            assert!(voltage > 0.0 && source_current > 0.0);
            assert!(sample.componentwise_backward_error() <= MAX_COMPONENTWISE_BACKWARD_ERROR);
            close(
                source_current - resistor_current - diode_current - capacitor_current,
                0.0,
                2.0e-15,
            );

            let energy = sample.energy_balance();
            close(
                energy.source_energy_delivered().get(),
                source_energy,
                2.0e-19,
            );
            close(
                energy.resistor_energy_dissipated().get(),
                resistor_heat,
                2.0e-19,
            );
            close(energy.diode_conduction_heat().get(), diode_heat, 2.0e-19);
            close(energy.diode_series_resistance_heat().get(), 0.0, 0.0);
            close(
                energy.capacitor_energy_change().get(),
                capacitor_energy_change,
                2.0e-19,
            );
            close(
                energy.backward_euler_numerical_dissipation().get(),
                backward_euler_dissipation,
                2.0e-19,
            );
            assert_energy_residual_within_mna_tolerance(energy);
            previous_time = time;
            previous_voltage = voltage;
        }
        assert_eq!(
            circuit.run_backward_euler(seconds(3.0e-4), 1),
            Err(TransientError::LegacyRunnerWithWaveformSources)
        );
        assert_eq!(
            circuit.run_backward_euler_with_waveforms(seconds(3.0e-4), seconds(1.1e-3)),
            Err(TransientError::RunEndsBeyondWaveform {
                end_time: 1.1e-3,
                waveform_end: 1.0e-3,
            })
        );
    }

    #[test]
    fn shockley_pwl_voltage_first_knot_participates_in_initial_constraints() {
        let mut circuit = ShockleyRlcCircuit::new();
        let output = circuit.add_node("output").unwrap();
        circuit
            .add_piecewise_linear_voltage_source(
                "V1",
                output.clone(),
                NodeId::ground(),
                PiecewiseLinearVoltageWaveform::new(vec![
                    (seconds(0.0), volts(0.2)),
                    (seconds(1.0e-3), volts(0.3)),
                ])
                .unwrap(),
            )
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
        circuit
            .add_shockley_diode(
                "D1",
                output,
                NodeId::ground(),
                amps(1.0e-12),
                1.0,
                Kelvins::new(300.0).unwrap(),
            )
            .unwrap();

        assert!(matches!(
            circuit.run_backward_euler_with_waveforms(seconds(2.0e-4), seconds(4.0e-4)),
            Err(TransientError::InconsistentInitialVoltage { .. })
        ));
    }

    #[test]
    fn shockley_backward_euler_rc_clamp_matches_stepwise_bisection_and_energy() {
        // This validates the fixed-temperature ideal Shockley branch under
        // repeated backward-Euler steps. It excludes diode capacitance,
        // reverse breakdown, charge storage, temperature dependence, and
        // self-heating. The independent scalar KCL reference checks the
        // discrete equations; this is not a continuous-time convergence claim.
        let (circuit, supply, output) = shockley_rc_clamp(0.0);
        let dt = 1.0e-4;
        let steps = 10;
        let source_voltage = 1.0;
        let resistance = 1.0e3;
        let capacitance = 1.0e-6;
        let saturation_current = 1.0e-12;
        let emission_coefficient = 1.0;
        let temperature_k = 300.0;
        let reference = ShockleyClampReference {
            dt,
            capacitance,
            source_voltage,
            resistance,
            saturation_current,
            emission_coefficient,
            temperature_k,
            series_resistance: 0.0,
        };
        let series_resistance = reference.series_resistance;
        let samples = circuit.run_backward_euler(seconds(dt), steps).unwrap();
        let explicit_50 = circuit
            .run_backward_euler_with_options(
                seconds(dt),
                steps,
                DcNewtonOptions {
                    max_iterations: 50,
                    ..DcNewtonOptions::default()
                },
            )
            .unwrap();
        assert_eq!(samples, explicit_50);
        assert_eq!(samples.len(), steps);

        let mut previous_voltage = 0.0;
        for (index, sample) in samples.iter().enumerate() {
            let expected_junction_voltage =
                bisect_be_shockley_clamp_voltage(previous_voltage, &reference);
            let diode_current = saturation_current
                * (expected_junction_voltage
                    / (emission_coefficient * 8.617_333_262_145_179e-5 * temperature_k))
                    .exp_m1();
            let expected_voltage = expected_junction_voltage + series_resistance * diode_current;
            let resistor_current = (source_voltage - expected_voltage) / resistance;
            let capacitor_current = capacitance * (expected_voltage - previous_voltage) / dt;
            let source_energy = source_voltage * resistor_current * dt;
            let resistor_heat = resistor_current * resistor_current * resistance * dt;
            let diode_heat = expected_junction_voltage * diode_current * dt;
            let diode_series_heat = series_resistance * diode_current * diode_current * dt;
            let capacitor_energy_change = 0.5
                * capacitance
                * (expected_voltage * expected_voltage - previous_voltage.powi(2));
            let backward_euler_dissipation =
                0.5 * capacitance * (expected_voltage - previous_voltage).powi(2);

            assert!((sample.time().get() - dt * (index + 1) as f64).abs() <= 1.0e-18);
            assert!((sample.node_voltage(&supply).unwrap().get() - source_voltage).abs() < 1.0e-14);
            assert!(
                (sample.node_voltage(&output).unwrap().get() - expected_voltage).abs() < 2.0e-12,
                "step {} node voltage mismatch",
                index + 1
            );
            assert!(
                (sample.branch_current("R1").unwrap().get() - resistor_current).abs() < 2.0e-15
            );
            assert!((sample.branch_current("D1").unwrap().get() - diode_current).abs() < 2.0e-15);
            assert!(
                (sample.branch_current("C1").unwrap().get() - capacitor_current).abs() < 2.0e-15
            );
            assert!(
                (sample.branch_current("V1").unwrap().get() + resistor_current).abs() < 2.0e-15
            );
            assert!(resistor_current > 0.0 && diode_current > 0.0 && capacitor_current > 0.0);
            assert!(
                (resistor_current - diode_current - capacitor_current).abs() < 2.0e-15,
                "step {} KCL mismatch",
                index + 1
            );
            assert!(sample.componentwise_backward_error() <= MAX_COMPONENTWISE_BACKWARD_ERROR);

            let energy = sample.energy_balance();
            assert!((energy.source_energy_delivered().get() - source_energy).abs() < 2.0e-19);
            assert!((energy.resistor_energy_dissipated().get() - resistor_heat).abs() < 2.0e-19);
            assert!((energy.diode_conduction_heat().get() - diode_heat).abs() < 2.0e-19);
            assert!(
                (energy.diode_series_resistance_heat().get() - diode_series_heat).abs() < 2.0e-19
            );
            assert!(
                (energy.capacitor_energy_change().get() - capacitor_energy_change).abs() < 2.0e-19
            );
            assert!(
                (energy.backward_euler_numerical_dissipation().get() - backward_euler_dissipation)
                    .abs()
                    < 2.0e-19
            );
            assert_energy_residual_within_mna_tolerance(energy);
            previous_voltage = expected_voltage;
        }
        assert!(samples.last().unwrap().node_voltage(&output).unwrap().get() > 0.5);
    }

    #[test]
    fn shockley_series_resistance_transient_matches_discrete_reference_and_energy_split() {
        // Synthetic fixed-temperature diode with a lumped Rs. The independent
        // recurrence bisects junction voltage for each backward-Euler step;
        // terminal voltage and the two heat terms are then reconstructed from
        // the explicit constitutive equations.
        let series_resistance = 18.0;
        let (circuit, supply, output) = shockley_rc_clamp(series_resistance);
        let dt = 1.0e-4;
        let steps = 12;
        let source_voltage = 1.0;
        let resistance = 1.0e3;
        let capacitance = 1.0e-6;
        let saturation_current = 1.0e-12;
        let temperature_k = 300.0;
        let reference = ShockleyClampReference {
            dt,
            capacitance,
            source_voltage,
            resistance,
            saturation_current,
            emission_coefficient: 1.0,
            temperature_k,
            series_resistance,
        };
        let samples = circuit.run_backward_euler(seconds(dt), steps).unwrap();
        assert_eq!(samples.len(), steps);
        let mut previous_terminal_voltage = 0.0;
        for (index, sample) in samples.iter().enumerate() {
            let junction_voltage =
                bisect_be_shockley_clamp_voltage(previous_terminal_voltage, &reference);
            let diode_current = saturation_current
                * (junction_voltage / (8.617_333_262_145_179e-5 * temperature_k)).exp_m1();
            let terminal_voltage = junction_voltage + series_resistance * diode_current;
            let resistor_current = (source_voltage - terminal_voltage) / resistance;
            let capacitor_current =
                capacitance * (terminal_voltage - previous_terminal_voltage) / dt;
            let source_energy = source_voltage * resistor_current * dt;
            let resistor_heat = resistor_current * resistor_current * resistance * dt;
            let junction_heat = junction_voltage * diode_current * dt;
            let series_heat = series_resistance * diode_current * diode_current * dt;
            let capacitor_energy_change =
                0.5 * capacitance * (terminal_voltage.powi(2) - previous_terminal_voltage.powi(2));
            let backward_euler_dissipation =
                0.5 * capacitance * (terminal_voltage - previous_terminal_voltage).powi(2);

            assert!(
                (sample.node_voltage(&output).unwrap().get() - terminal_voltage).abs() < 2.0e-12,
                "step {} terminal voltage mismatch",
                index + 1
            );
            close(
                sample.node_voltage(&supply).unwrap().get(),
                source_voltage,
                1.0e-14,
            );
            close(
                sample.branch_current("D1").unwrap().get(),
                diode_current,
                2.0e-15,
            );
            close(
                sample.branch_current("R1").unwrap().get(),
                resistor_current,
                2.0e-15,
            );
            close(
                sample.branch_current("C1").unwrap().get(),
                capacitor_current,
                2.0e-15,
            );
            close(
                sample.branch_current("V1").unwrap().get(),
                -resistor_current,
                2.0e-15,
            );
            close(
                resistor_current - diode_current - capacitor_current,
                0.0,
                2.0e-15,
            );
            assert!(sample.componentwise_backward_error() <= MAX_COMPONENTWISE_BACKWARD_ERROR);
            let energy = sample.energy_balance();
            close(
                energy.source_energy_delivered().get(),
                source_energy,
                2.0e-19,
            );
            close(
                energy.resistor_energy_dissipated().get(),
                resistor_heat,
                2.0e-19,
            );
            close(energy.diode_conduction_heat().get(), junction_heat, 2.0e-19);
            close(
                energy.diode_series_resistance_heat().get(),
                series_heat,
                2.0e-19,
            );
            close(
                energy.capacitor_energy_change().get(),
                capacitor_energy_change,
                2.0e-19,
            );
            close(
                energy.backward_euler_numerical_dissipation().get(),
                backward_euler_dissipation,
                2.0e-19,
            );
            assert_energy_residual_within_mna_tolerance(energy);
            previous_terminal_voltage = terminal_voltage;
        }
    }

    #[test]
    fn adaptive_shockley_matches_scalar_be_reference_and_energy_ledger() {
        let series_resistance = 18.0;
        let (circuit, supply, output) = shockley_rc_clamp(series_resistance);
        let end_time = 1.2e-3;
        let loose = adaptive_options(3.0e-4, 2.0e-6, 5.0e-4, 2.0e-2, 2.0e-5, 2.0e-2);
        let tight = adaptive_options(3.0e-4, 5.0e-7, 5.0e-4, 1.0e-3, 5.0e-7, 1.0e-3);
        let loose_samples = circuit
            .run_adaptive_backward_euler(seconds(end_time), loose)
            .unwrap();
        let tight_samples = circuit
            .run_adaptive_backward_euler(seconds(end_time), tight)
            .unwrap();

        // Independent reference: repeatedly bisect scalar backward-Euler KCL
        // at a 0.1 µs fixed interval. This is a fine discrete reference for
        // this nonlinear RC fixture, not a continuous-time solution.
        let reference_step = 1.0e-7;
        let reference_steps = (end_time / reference_step).round() as usize;
        assert_eq!(reference_steps, 12_000);
        let mut reference_voltage = 0.0;
        for _ in 0..reference_steps {
            let reference = ShockleyClampReference {
                dt: reference_step,
                capacitance: 1.0e-6,
                source_voltage: 1.0,
                resistance: 1.0e3,
                saturation_current: 1.0e-12,
                emission_coefficient: 1.0,
                temperature_k: 300.0,
                series_resistance,
            };
            let junction_voltage = bisect_be_shockley_clamp_voltage(reference_voltage, &reference);
            let diode_current = reference.saturation_current
                * (junction_voltage
                    / (reference.emission_coefficient
                        * 8.617_333_262_145_179e-5
                        * reference.temperature_k))
                    .exp_m1();
            reference_voltage = junction_voltage + series_resistance * diode_current;
        }
        let endpoint_error = |samples: &[TransientSample]| {
            (samples.last().unwrap().node_voltage(&output).unwrap().get() - reference_voltage).abs()
        };
        let loose_error = endpoint_error(&loose_samples);
        let tight_error = endpoint_error(&tight_samples);
        assert_eq!(loose_samples.last().unwrap().time().get(), end_time);
        assert_eq!(tight_samples.last().unwrap().time().get(), end_time);
        assert!(
            tight_error < loose_error,
            "tight={tight_error:e}, loose={loose_error:e}"
        );
        assert!(
            tight_error < 1.0e-4,
            "tight endpoint error {tight_error:e} V"
        );
        assert!(
            tight_samples[0].time().get() < tight.initial_step().get() * 0.5,
            "the initial coarse trial should be rejected before committing samples"
        );

        let reference_base = ShockleyClampReference {
            dt: 0.0,
            capacitance: 1.0e-6,
            source_voltage: 1.0,
            resistance: 1.0e3,
            saturation_current: 1.0e-12,
            emission_coefficient: 1.0,
            temperature_k: 300.0,
            series_resistance,
        };
        let mut previous_time = 0.0;
        let mut previous_voltage = 0.0;
        for sample in &tight_samples {
            let dt = sample.time().get() - previous_time;
            let mut reference = reference_base;
            reference.dt = dt;
            let junction_voltage = bisect_be_shockley_clamp_voltage(previous_voltage, &reference);
            let diode_current = reference.saturation_current
                * (junction_voltage
                    / (reference.emission_coefficient
                        * 8.617_333_262_145_179e-5
                        * reference.temperature_k))
                    .exp_m1();
            let terminal_voltage = junction_voltage + series_resistance * diode_current;
            let resistor_current =
                (reference.source_voltage - terminal_voltage) / reference.resistance;
            let capacitor_current =
                reference.capacitance * (terminal_voltage - previous_voltage) / dt;

            close(sample.node_voltage(&supply).unwrap().get(), 1.0, 1.0e-14);
            close(
                sample.node_voltage(&output).unwrap().get(),
                terminal_voltage,
                3.0e-11,
            );
            close(
                sample.branch_current("R1").unwrap().get(),
                resistor_current,
                3.0e-13,
            );
            close(
                sample.branch_current("D1").unwrap().get(),
                diode_current,
                3.0e-13,
            );
            close(
                sample.branch_current("C1").unwrap().get(),
                capacitor_current,
                3.0e-13,
            );
            close(
                sample.branch_current("V1").unwrap().get(),
                -resistor_current,
                3.0e-13,
            );
            assert!((resistor_current - diode_current - capacitor_current).abs() < 1.0e-12);
            assert!(sample.componentwise_backward_error() <= MAX_COMPONENTWISE_BACKWARD_ERROR);

            let energy = sample.energy_balance();
            close(
                energy.source_energy_delivered().get(),
                reference.source_voltage * resistor_current * dt,
                5.0e-19,
            );
            close(
                energy.resistor_energy_dissipated().get(),
                resistor_current.powi(2) * reference.resistance * dt,
                5.0e-19,
            );
            close(
                energy.diode_conduction_heat().get(),
                junction_voltage * diode_current * dt,
                5.0e-19,
            );
            close(
                energy.diode_series_resistance_heat().get(),
                series_resistance * diode_current.powi(2) * dt,
                5.0e-19,
            );
            close(
                energy.capacitor_energy_change().get(),
                0.5 * reference.capacitance * (terminal_voltage.powi(2) - previous_voltage.powi(2)),
                5.0e-19,
            );
            close(
                energy.backward_euler_numerical_dissipation().get(),
                0.5 * reference.capacitance * (terminal_voltage - previous_voltage).powi(2),
                5.0e-19,
            );
            assert_adaptive_energy_residual(energy);
            previous_time = sample.time().get();
            previous_voltage = terminal_voltage;
        }
    }

    #[test]
    fn adaptive_shockley_waveforms_use_distinct_knots_and_reject_insufficient_coverage() {
        let voltage_knot = 4.0e-4;
        let current_knot = 7.0e-4;
        let end_time = 1.2e-3;
        let mut circuit = ShockleyRlcCircuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let voltage_output = circuit.add_node("voltage-output").unwrap();
        circuit
            .add_piecewise_linear_voltage_source(
                "V1",
                supply.clone(),
                NodeId::ground(),
                PiecewiseLinearVoltageWaveform::new(vec![
                    (seconds(0.0), volts(0.0)),
                    (seconds(voltage_knot), volts(1.0)),
                    (seconds(end_time), volts(1.0)),
                ])
                .unwrap(),
            )
            .unwrap();
        circuit
            .add_resistor("R1", supply.clone(), voltage_output.clone(), ohms(1.0e3))
            .unwrap();
        circuit
            .add_capacitor(
                "C1",
                voltage_output.clone(),
                NodeId::ground(),
                farads(1.0e-6),
                volts(0.0),
            )
            .unwrap();
        circuit
            .add_shockley_diode_with_series_resistance(
                "D1",
                voltage_output,
                NodeId::ground(),
                amps(1.0e-12),
                1.0,
                Kelvins::new(300.0).unwrap(),
                ohms(18.0),
            )
            .unwrap();

        let current_output = circuit.add_node("current-output").unwrap();
        circuit
            .add_piecewise_linear_current_source(
                "I1",
                NodeId::ground(),
                current_output.clone(),
                PiecewiseLinearCurrentWaveform::new(vec![
                    (seconds(0.0), amps(0.0)),
                    (seconds(current_knot), amps(5.0e-4)),
                    (seconds(end_time), amps(2.0e-4)),
                ])
                .unwrap(),
            )
            .unwrap();
        circuit
            .add_resistor("R2", current_output.clone(), NodeId::ground(), ohms(1.0e3))
            .unwrap();
        circuit
            .add_capacitor(
                "C2",
                current_output.clone(),
                NodeId::ground(),
                farads(1.0e-6),
                volts(0.0),
            )
            .unwrap();
        circuit
            .add_shockley_diode_with_series_resistance(
                "D2",
                current_output,
                NodeId::ground(),
                amps(1.0e-12),
                1.0,
                Kelvins::new(300.0).unwrap(),
                ohms(18.0),
            )
            .unwrap();

        let options = adaptive_options(2.0e-4, 1.0e-7, 3.0e-4, 2.0e-2, 1.0e-4, 5.0e-2);
        let samples = circuit
            .run_adaptive_backward_euler_with_waveforms(seconds(end_time), options)
            .unwrap();
        assert!(samples
            .iter()
            .any(|sample| sample.time().get() == voltage_knot));
        assert!(samples
            .iter()
            .any(|sample| sample.time().get() == current_knot));
        assert_eq!(samples.last().unwrap().time().get(), end_time);
        close(
            samples
                .iter()
                .find(|sample| sample.time().get() == voltage_knot)
                .unwrap()
                .node_voltage(&supply)
                .unwrap()
                .get(),
            1.0,
            1.0e-14,
        );
        close(
            samples
                .iter()
                .find(|sample| sample.time().get() == current_knot)
                .unwrap()
                .branch_current("I1")
                .unwrap()
                .get(),
            5.0e-4,
            1.0e-15,
        );
        let mut previous_time = 0.0;
        for sample in &samples {
            let sample_time = sample.time().get();
            assert!(!(previous_time < voltage_knot && sample_time > voltage_knot));
            assert!(!(previous_time < current_knot && sample_time > current_knot));
            assert_adaptive_energy_residual(sample.energy_balance());
            previous_time = sample_time;
        }
        assert!(matches!(
            circuit.run_adaptive_backward_euler_with_waveforms(seconds(end_time + 1.0e-4), options),
            Err(TransientError::RunEndsBeyondWaveform { .. })
        ));
    }

    #[test]
    fn adaptive_shockley_returns_newton_and_minimum_step_failures() {
        let (circuit, _, _) = shockley_rc_clamp(18.0);
        let strict = adaptive_options(1.0e-3, 1.0e-3, 1.0e-3, 1.0e-20, 1.0e-22, 1.0e-20);
        assert!(matches!(
            circuit.run_adaptive_backward_euler(seconds(1.0e-3), strict),
            Err(TransientError::AdaptiveStepRejectedAtMinimum { .. })
        ));

        let one_update = DcNewtonOptions {
            max_iterations: 1,
            maximum_voltage_step: volts(1.0e-3),
            ..DcNewtonOptions::default()
        };
        assert!(matches!(
            circuit.run_adaptive_backward_euler_with_newton_options(
                seconds(1.0e-3),
                adaptive_options(1.0e-3, 1.0e-6, 1.0e-3, 1.0, 1.0e-2, 1.0),
                one_update,
            ),
            Err(TransientError::NonlinearDidNotConverge { .. })
                | Err(TransientError::NonlinearLineSearchFailed { .. })
        ));
    }

    #[test]
    fn shockley_transient_rejects_unconstrained_initial_diode_voltage() {
        let mut circuit = ShockleyRlcCircuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let diode_node = circuit.add_node("diode_node").unwrap();
        let capacitor_node = circuit.add_node("capacitor_node").unwrap();
        circuit
            .add_voltage_source("V1", supply.clone(), NodeId::ground(), volts(1.0))
            .unwrap();
        circuit
            .add_resistor("R1", supply, diode_node.clone(), ohms(1_000.0))
            .unwrap();
        circuit
            .add_resistor("R2", diode_node.clone(), NodeId::ground(), ohms(1_000.0))
            .unwrap();
        circuit
            .add_capacitor(
                "C1",
                capacitor_node,
                NodeId::ground(),
                farads(1.0e-6),
                volts(0.0),
            )
            .unwrap();
        circuit
            .add_shockley_diode(
                "D1",
                diode_node,
                NodeId::ground(),
                amps(1.0e-12),
                1.0,
                Kelvins::new(300.0).unwrap(),
            )
            .unwrap();

        assert_eq!(
            circuit.run_backward_euler(seconds(1.0e-4), 1),
            Err(TransientError::InitialDiodeVoltageUndetermined {
                element: "D1".to_owned(),
            })
        );
    }

    #[test]
    fn shockley_transient_reports_iteration_limit_as_transient_error() {
        let (circuit, _, _) = shockley_rc_clamp(0.0);
        let error = circuit
            .run_backward_euler_with_options(
                seconds(1.0e-4),
                1,
                DcNewtonOptions {
                    max_iterations: 1,
                    ..DcNewtonOptions::default()
                },
            )
            .expect_err("one Newton update must not accept the unconverged transient step");
        let failure_text = error.to_string();
        let TransientError::NonlinearDidNotConverge {
            iterations,
            diagnostics,
            ..
        } = &error
        else {
            panic!("expected propagated iteration-limit failure, got {error:?}");
        };
        assert_eq!(*iterations, 1);
        assert_eq!(diagnostics.absolute_voltage_tolerance, volts(1.0e-12));
        assert_eq!(diagnostics.absolute_current_tolerance, amps(1.0e-12));
        assert_eq!(diagnostics.componentwise_backward_error_tolerance, 1.0e-12);
        assert!(failure_text.contains("backward-Euler nonlinear"));
        assert!(failure_text.contains("componentwise backward error"));
        assert!(failure_text.contains("tolerance 1e-12 V"));

        let line_search_error = circuit
            .run_backward_euler_with_options(
                seconds(1.0e-4),
                1,
                DcNewtonOptions {
                    maximum_voltage_step: volts(1.0e-20),
                    max_backtracking_steps: 1,
                    ..DcNewtonOptions::default()
                },
            )
            .expect_err("an unrepresentably small voltage step must reject the line search");
        let failure_text = line_search_error.to_string();
        let TransientError::NonlinearLineSearchFailed {
            iteration,
            backward_error,
            diagnostics,
        } = line_search_error
        else {
            panic!("expected wrapped line-search failure, got {line_search_error:?}");
        };
        assert_eq!(iteration, 1);
        assert!(backward_error.is_finite() && backward_error >= 0.0);
        assert_eq!(diagnostics.last_accepted_max_voltage_update, None);
        let line_search = diagnostics
            .line_search
            .expect("transient wrapper must preserve line-search trial details");
        assert_eq!(line_search.attempted_trials, 2);
        assert_eq!(line_search.maximum_backtracking_steps, 1);
        assert!(failure_text.contains("backward-Euler nonlinear line search failed"));
        assert!(failure_text.contains("2 candidate(s)"));
    }

    #[test]
    fn linear_rlc_transient_still_rejects_shockley_elements() {
        let mut circuit = LinearRlcCircuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let output = circuit.add_node("output").unwrap();
        circuit
            .add_voltage_source("V1", supply.clone(), NodeId::ground(), volts(1.0))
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
        circuit
            .network
            .add_shockley_diode(
                "D1",
                output,
                NodeId::ground(),
                amps(1.0e-12),
                1.0,
                Kelvins::new(300.0).unwrap(),
            )
            .unwrap();

        assert!(matches!(
            circuit.run_backward_euler(seconds(1.0e-4), 1),
            Err(TransientError::Circuit(
                CircuitError::UnexpectedNonlinearElement(id)
            )) if id == "D1"
        ));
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
    fn backward_euler_rc_energy_balance_shows_numerical_dissipation_separately() {
        // One 1 s step of a 1 V, 1 Ω, 1 F charging circuit gives V_C=0.5 V.
        // Source delivery is 0.5 J: 0.25 J resistor heat, 0.125 J stored,
        // and 0.125 J known backward-Euler numerical dissipation.
        let mut circuit = LinearRlcCircuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let output = circuit.add_node("output").unwrap();
        circuit
            .add_voltage_source("V1", supply.clone(), NodeId::ground(), volts(1.0))
            .unwrap();
        circuit
            .add_resistor("R1", supply, output.clone(), ohms(1.0))
            .unwrap();
        circuit
            .add_capacitor("C1", output, NodeId::ground(), farads(1.0), volts(0.0))
            .unwrap();

        let sample = circuit
            .run_backward_euler(seconds(1.0), 1)
            .unwrap()
            .remove(0);
        let balance = sample.energy_balance();

        assert_eq!(sample.capacitor_voltage("C1"), Some(volts(0.5)));
        assert_eq!(balance.source_energy_delivered(), Joules::new(0.5).unwrap());
        assert_eq!(
            balance.resistor_energy_dissipated(),
            Joules::new(0.25).unwrap()
        );
        assert_eq!(
            balance.capacitor_energy_change(),
            Joules::new(0.125).unwrap()
        );
        assert_eq!(balance.inductor_energy_change(), Joules::ZERO);
        assert_eq!(
            balance.backward_euler_numerical_dissipation(),
            Joules::new(0.125).unwrap()
        );
        assert_eq!(balance.residual(), Joules::ZERO);
    }

    #[test]
    fn backward_euler_rl_energy_balance_accounts_for_magnetic_storage() {
        // The same scalar reference as the RC test, with a 1 H inductor:
        // I_L=0.5 A, so the 0.5 J source work divides into 0.25 J resistor
        // heat, 0.125 J magnetic energy, and 0.125 J numerical dissipation.
        let mut circuit = LinearRlcCircuit::new();
        let supply = circuit.add_node("supply").unwrap();
        let output = circuit.add_node("output").unwrap();
        circuit
            .add_voltage_source("V1", supply.clone(), NodeId::ground(), volts(1.0))
            .unwrap();
        circuit
            .add_resistor("R1", supply, output.clone(), ohms(1.0))
            .unwrap();
        circuit
            .add_inductor("L1", output, NodeId::ground(), henries(1.0), amps(0.0))
            .unwrap();

        let sample = circuit
            .run_backward_euler(seconds(1.0), 1)
            .unwrap()
            .remove(0);
        let balance = sample.energy_balance();

        assert_eq!(sample.inductor_current("L1"), Some(amps(0.5)));
        assert_eq!(balance.source_energy_delivered(), Joules::new(0.5).unwrap());
        assert_eq!(
            balance.resistor_energy_dissipated(),
            Joules::new(0.25).unwrap()
        );
        assert_eq!(balance.capacitor_energy_change(), Joules::ZERO);
        assert_eq!(
            balance.inductor_energy_change(),
            Joules::new(0.125).unwrap()
        );
        assert_eq!(
            balance.backward_euler_numerical_dissipation(),
            Joules::new(0.125).unwrap()
        );
        assert_eq!(balance.residual(), Joules::ZERO);
    }

    #[test]
    fn backward_euler_energy_balance_marks_absorbing_current_source_negative() {
        // A 1 F capacitor starts at 1 V and discharges through a 1 Ω resistor
        // and a 0.5 A sink. The sink absorbs 0.125 J over this 1 s step, so
        // signed source delivery is -0.125 J. Binary-exact fixture values make
        // exact comparisons appropriate here; its expected residual is zero.
        let mut circuit = LinearRlcCircuit::new();
        let node = circuit.add_node("node").unwrap();
        circuit
            .add_resistor("R1", node.clone(), NodeId::ground(), ohms(1.0))
            .unwrap();
        circuit
            .add_current_source("I1", node.clone(), NodeId::ground(), amps(0.5))
            .unwrap();
        circuit
            .add_capacitor("C1", node, NodeId::ground(), farads(1.0), volts(1.0))
            .unwrap();

        let sample = circuit
            .run_backward_euler(seconds(1.0), 1)
            .unwrap()
            .remove(0);
        let balance = sample.energy_balance();

        assert_eq!(sample.capacitor_voltage("C1"), Some(volts(0.25)));
        assert_eq!(
            balance.source_energy_delivered(),
            Joules::new(-0.125).unwrap()
        );
        assert_eq!(
            balance.resistor_energy_dissipated(),
            Joules::new(0.0625).unwrap()
        );
        assert_eq!(
            balance.capacitor_energy_change(),
            Joules::new(-0.46875).unwrap()
        );
        assert_eq!(balance.inductor_energy_change(), Joules::ZERO);
        assert_eq!(
            balance.backward_euler_numerical_dissipation(),
            Joules::new(0.28125).unwrap()
        );
        assert_eq!(balance.residual(), Joules::ZERO);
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
            assert_energy_residual_within_mna_tolerance(sample.energy_balance());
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
        let balance = sample.energy_balance();
        assert_eq!(balance.source_energy_delivered(), Joules::ZERO);
        assert!(balance.resistor_energy_dissipated().get() > 0.0);
        assert!(balance.inductor_energy_change().get() < 0.0);
        assert!(balance.backward_euler_numerical_dissipation().get() > 0.0);
        assert_energy_residual_within_mna_tolerance(balance);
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
        for sample in &samples {
            assert_energy_residual_within_mna_tolerance(sample.energy_balance());
        }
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

    fn source_initial_constraint_loop(source_voltages: [f64; 4]) -> LinearRcCircuit {
        let mut circuit = LinearRcCircuit::new();
        let a = circuit.add_node("a").unwrap();
        let b = circuit.add_node("b").unwrap();
        let c = circuit.add_node("c").unwrap();
        let d = circuit.add_node("d").unwrap();
        circuit
            .add_voltage_source("V1", a.clone(), b.clone(), volts(source_voltages[0]))
            .unwrap();
        circuit
            .add_voltage_source("V2", b.clone(), c.clone(), volts(source_voltages[1]))
            .unwrap();
        circuit
            .add_voltage_source("V3", c.clone(), d.clone(), volts(source_voltages[2]))
            .unwrap();
        circuit
            .add_voltage_source("V4", d, a, volts(source_voltages[3]))
            .unwrap();
        circuit
    }

    #[test]
    fn transient_initial_source_loop_uses_compensated_cancellation_classification() {
        for source_scale in [1.0e16, 1.0e30] {
            let consistent =
                source_initial_constraint_loop([source_scale, 1.0, -source_scale, -1.0]);
            assert!(consistent.validate_initial_conditions().is_ok());

            let inconsistent =
                source_initial_constraint_loop([source_scale, 1.0, -source_scale, -2.0]);
            assert!(matches!(
                inconsistent.validate_initial_conditions(),
                Err(TransientError::InconsistentInitialVoltage {
                    element,
                    residual_volts,
                }) if element == "V4" && residual_volts == 1.0
            ));

            let large_closing_mismatch =
                source_initial_constraint_loop([-source_scale, -1.0, 0.0, source_scale]);
            assert!(matches!(
                large_closing_mismatch.validate_initial_conditions(),
                Err(TransientError::InconsistentInitialVoltage {
                    element,
                    residual_volts,
                }) if element == "V4" && residual_volts == 1.0
            ));
        }

        let decimal_cycle = source_initial_constraint_loop([0.1, 0.2, 0.0, -0.3]);
        assert!(decimal_cycle.validate_initial_conditions().is_ok());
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
