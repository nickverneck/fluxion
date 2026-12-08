//! Piecewise-linear ideal-solenoid samples over a caller-supplied current path.
//!
//! Adjacent samples define independent secant intervals. When the samples
//! come from a circuit transient, these intervals interpolate accepted solver
//! states; they are not continuous-time derivatives or a coupled field solve.

use core::fmt;

use electrocad_units::{Amps, Meters, Seconds};

use crate::{
    ideal_long_air_core_solenoid_energy_sample, ideal_long_air_core_solenoid_induction_sample,
    FieldError, SolenoidCurrentInterval, SolenoidEnergySample, SolenoidInductionSample,
};

/// One caller-supplied current state in an ideal-solenoid trajectory.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolenoidCurrentPoint {
    time: Seconds,
    current: Amps,
}

impl SolenoidCurrentPoint {
    /// Creates a time/current point. Nonnegative and strictly increasing time
    /// are checked when points are sampled as a trajectory.
    pub const fn new(time: Seconds, current: Amps) -> Self {
        Self { time, current }
    }

    /// Caller-supplied simulation time in seconds.
    pub const fn time(self) -> Seconds {
        self.time
    }

    /// Signed conventional current in amperes.
    pub const fn current(self) -> Amps {
        self.current
    }
}

/// A single adjacent-point interval and its ideal induction and energy results.
///
/// Induction and energy failures are preserved independently for this
/// interval. For example, an invalid observation radius affects `induction`
/// while a valid solenoid geometry can still produce `energy`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolenoidTrajectoryFrame {
    interval: SolenoidCurrentInterval,
    induction: Result<SolenoidInductionSample, FieldError>,
    energy: Result<SolenoidEnergySample, FieldError>,
}

impl SolenoidTrajectoryFrame {
    /// The explicitly bounded current interval represented by this frame.
    pub const fn interval(self) -> SolenoidCurrentInterval {
        self.interval
    }

    /// Ideal induction result at this interval's end, or its local error.
    pub const fn induction(self) -> Result<SolenoidInductionSample, FieldError> {
        self.induction
    }

    /// Ideal inductance/storage result for this interval, or its local error.
    pub const fn energy(self) -> Result<SolenoidEnergySample, FieldError> {
        self.energy
    }
}

/// Structural error in a caller-supplied solenoid current trajectory.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SolenoidTrajectoryError {
    /// At least two current points are required to define an interval.
    TooFewCurrentPoints { actual: usize },
    /// A time point precedes simulation time zero.
    NegativeTime { sample_index: usize, time: Seconds },
    /// A time point is not strictly later than its predecessor.
    NonIncreasingTime {
        sample_index: usize,
        previous: Seconds,
        current: Seconds,
    },
}

impl fmt::Display for SolenoidTrajectoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFewCurrentPoints { actual } => write!(
                f,
                "a solenoid current trajectory needs at least two points; got {actual}"
            ),
            Self::NegativeTime { sample_index, time } => write!(
                f,
                "solenoid current point {sample_index} has negative time {} s",
                time.get()
            ),
            Self::NonIncreasingTime {
                sample_index,
                previous,
                current,
            } => write!(
                f,
                "solenoid current point {sample_index} time {} s must be greater than its predecessor {} s",
                current.get(),
                previous.get()
            ),
        }
    }
}

impl std::error::Error for SolenoidTrajectoryError {}

/// Samples an ideal infinite air-core solenoid over adjacent current points.
///
/// At least two points are required. Times must be nonnegative and strictly
/// increasing; an invalid sequence is rejected before any interval is
/// evaluated. For `n` input points, the returned vector contains `n - 1`
/// frames in input order. Each adjacent pair is treated as one piecewise-linear
/// current interval, and its induction result is evaluated at the interval end.
/// No derivative is inferred across a current knot. A frame stores induction
/// and energy results independently so one interval's field/range error does
/// not discard other intervals or its independently valid result.
///
/// When input points come from accepted backward-Euler circuit samples, their
/// secant slopes describe the piecewise-linear interpolation between those
/// accepted states. They are not continuous circuit derivatives. This helper
/// does not feed induced voltage back into the circuit, solve a coupled field,
/// or modify any simulation energy ledger. Its magnetic energy is a component
/// diagnostic and must not be counted again if the circuit inductor already
/// owns the same storage.
pub fn sample_ideal_long_air_core_solenoid_trajectory(
    length: Meters,
    turns: u32,
    solenoid_radius: Meters,
    observation_radius: Meters,
    current_points: &[SolenoidCurrentPoint],
) -> Result<Vec<SolenoidTrajectoryFrame>, SolenoidTrajectoryError> {
    if current_points.len() < 2 {
        return Err(SolenoidTrajectoryError::TooFewCurrentPoints {
            actual: current_points.len(),
        });
    }

    for (sample_index, point) in current_points.iter().enumerate() {
        if point.time.get() < 0.0 {
            return Err(SolenoidTrajectoryError::NegativeTime {
                sample_index,
                time: point.time,
            });
        }
        if sample_index > 0 {
            let previous = current_points[sample_index - 1].time;
            if point.time.get() <= previous.get() {
                return Err(SolenoidTrajectoryError::NonIncreasingTime {
                    sample_index,
                    previous,
                    current: point.time,
                });
            }
        }
    }

    let mut frames = Vec::with_capacity(current_points.len() - 1);
    for pair in current_points.windows(2) {
        let interval = SolenoidCurrentInterval::new(
            pair[0].time,
            pair[1].time,
            pair[0].current,
            pair[1].current,
        )
        .expect("trajectory times were validated above");
        frames.push(SolenoidTrajectoryFrame {
            interval,
            induction: ideal_long_air_core_solenoid_induction_sample(
                length,
                turns,
                solenoid_radius,
                interval,
                observation_radius,
            ),
            energy: ideal_long_air_core_solenoid_energy_sample(
                length,
                turns,
                solenoid_radius,
                interval,
            ),
        });
    }
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    use core::f64::consts::{PI, TAU};
    use electrocad_circuit::{LinearRlcCircuit, TransientSample};
    use electrocad_units::{Joules, Ohms, Volts};

    use crate::VACUUM_PERMEABILITY_HENRY_PER_METER;

    fn seconds(value: f64) -> Seconds {
        Seconds::new(value).unwrap()
    }

    fn amps(value: f64) -> Amps {
        Amps::new(value).unwrap()
    }

    fn meters(value: f64) -> Meters {
        Meters::new(value).unwrap()
    }

    fn close(actual: f64, expected: f64, relative_tolerance: f64) {
        let scale = expected.abs().max(f64::MIN_POSITIVE);
        assert!(
            (actual - expected).abs() <= relative_tolerance * scale,
            "actual={actual:.17e}, expected={expected:.17e}, relative tolerance={relative_tolerance:e}"
        );
    }

    #[test]
    fn accepted_rl_samples_map_to_solenoid_induction_and_energy_intervals() {
        let length = meters(0.5);
        let turns = 100;
        let radius = meters(0.02);
        let initial_current = amps(0.0);
        let initial_interval = SolenoidCurrentInterval::new(
            seconds(0.0),
            seconds(1.0),
            initial_current,
            initial_current,
        )
        .unwrap();
        let solenoid_inductance =
            ideal_long_air_core_solenoid_energy_sample(length, turns, radius, initial_interval)
                .unwrap()
                .inductance();

        let mut circuit = LinearRlcCircuit::new();
        let source_node = circuit.add_node("source").unwrap();
        let inductor_node = circuit.add_node("inductor").unwrap();
        circuit
            .add_voltage_source(
                "V1",
                source_node.clone(),
                electrocad_circuit::NodeId::Ground,
                Volts::new(12.0).unwrap(),
            )
            .unwrap();
        circuit
            .add_resistor(
                "R1",
                source_node,
                inductor_node.clone(),
                Ohms::new(2.0).unwrap(),
            )
            .unwrap();
        circuit
            .add_inductor(
                "L1",
                inductor_node,
                electrocad_circuit::NodeId::Ground,
                solenoid_inductance,
                initial_current,
            )
            .unwrap();

        let circuit_samples = circuit.run_backward_euler(seconds(2.0e-6), 24).unwrap();
        assert!(!circuit_samples.is_empty());
        let current_points = accepted_current_points(&circuit_samples, initial_current);
        let frames = sample_ideal_long_air_core_solenoid_trajectory(
            length,
            turns,
            radius,
            radius,
            &current_points,
        )
        .unwrap();

        assert_eq!(frames.len(), circuit_samples.len());
        let relative_tolerance = 2.0e-12;
        let mut previous_circuit_energy = Joules::ZERO;
        for (frame, circuit_sample) in frames.iter().zip(&circuit_samples) {
            let interval = frame.interval();
            let induction = frame.induction().unwrap();
            let energy = frame.energy().unwrap();
            assert_eq!(interval.end_time(), circuit_sample.time());
            assert_eq!(
                interval.end_current(),
                circuit_sample.inductor_current("L1").unwrap()
            );

            let slope = (interval.end_current().get() - interval.start_current().get())
                / (interval.end_time().get() - interval.start_time().get());
            close(induction.current_slope().get(), slope, relative_tolerance);
            assert!(induction.current_slope().get() > 0.0);

            // Independent Faraday reference at the winding surface:
            // dΦ/dt = πR² μ₀(N/ell) dI/dt and 2πR Eφ = −dΦ/dt.
            let flux_rate = PI
                * radius.get()
                * radius.get()
                * VACUUM_PERMEABILITY_HENRY_PER_METER
                * f64::from(turns)
                / length.get()
                * slope;
            close(
                TAU * radius.get() * induction.azimuthal_electric_field().get(),
                -flux_rate,
                relative_tolerance,
            );
            let winding_line_integral =
                f64::from(turns) * TAU * radius.get() * induction.azimuthal_electric_field().get();
            close(
                energy.winding_induced_emf().get(),
                winding_line_integral,
                relative_tolerance,
            );
            close(
                energy.winding_induced_emf().get(),
                -energy.inductance().get() * slope,
                relative_tolerance,
            );
            assert!(energy.winding_induced_emf().get() < 0.0);

            let circuit_energy = circuit_sample.inductor_energy("L1").unwrap();
            close(
                energy.end_magnetic_energy().get(),
                circuit_energy.get(),
                relative_tolerance,
            );
            close(
                energy.magnetic_energy_change().get(),
                circuit_sample
                    .energy_balance()
                    .inductor_energy_change()
                    .get(),
                relative_tolerance,
            );
            close(
                energy.start_magnetic_energy().get(),
                previous_circuit_energy.get(),
                relative_tolerance,
            );
            previous_circuit_energy = circuit_energy;
        }
    }

    fn accepted_current_points(
        circuit_samples: &[TransientSample],
        initial_current: Amps,
    ) -> Vec<SolenoidCurrentPoint> {
        let mut points = Vec::with_capacity(circuit_samples.len() + 1);
        points.push(SolenoidCurrentPoint::new(seconds(0.0), initial_current));
        points.extend(circuit_samples.iter().map(|sample| {
            SolenoidCurrentPoint::new(sample.time(), sample.inductor_current("L1").unwrap())
        }));
        points
    }

    #[test]
    fn trajectory_rejects_structural_time_errors_before_sampling() {
        let point = |time| SolenoidCurrentPoint::new(seconds(time), amps(1.0));
        let geometry = (meters(0.5), 10, meters(0.1), meters(0.05));
        assert_eq!(
            sample_ideal_long_air_core_solenoid_trajectory(
                geometry.0,
                geometry.1,
                geometry.2,
                geometry.3,
                &[],
            ),
            Err(SolenoidTrajectoryError::TooFewCurrentPoints { actual: 0 })
        );
        assert_eq!(
            sample_ideal_long_air_core_solenoid_trajectory(
                geometry.0,
                geometry.1,
                geometry.2,
                geometry.3,
                &[point(-1.0), point(0.0)],
            ),
            Err(SolenoidTrajectoryError::NegativeTime {
                sample_index: 0,
                time: seconds(-1.0),
            })
        );
        assert_eq!(
            sample_ideal_long_air_core_solenoid_trajectory(
                geometry.0,
                geometry.1,
                geometry.2,
                geometry.3,
                &[point(0.0), point(1.0), point(1.0)],
            ),
            Err(SolenoidTrajectoryError::NonIncreasingTime {
                sample_index: 2,
                previous: seconds(1.0),
                current: seconds(1.0),
            })
        );
        assert_eq!(
            sample_ideal_long_air_core_solenoid_trajectory(
                geometry.0,
                geometry.1,
                geometry.2,
                geometry.3,
                &[point(0.0), point(2.0), point(1.0)],
            ),
            Err(SolenoidTrajectoryError::NonIncreasingTime {
                sample_index: 2,
                previous: seconds(2.0),
                current: seconds(1.0),
            })
        );
    }

    #[test]
    fn trajectory_keeps_field_and_energy_errors_local_and_independent() {
        let points = [
            SolenoidCurrentPoint::new(seconds(0.0), amps(1.0)),
            SolenoidCurrentPoint::new(seconds(1.0), amps(2.0)),
            SolenoidCurrentPoint::new(seconds(2.0), amps(3.0)),
        ];
        let frames = sample_ideal_long_air_core_solenoid_trajectory(
            meters(0.5),
            10,
            meters(0.1),
            meters(-1.0),
            &points,
        )
        .unwrap();
        assert_eq!(frames.len(), 2);
        for frame in frames {
            assert_eq!(frame.induction(), Err(FieldError::InvalidObservationRadius));
            assert!(frame.energy().is_ok());
        }

        // A first interval whose secant slope cannot be represented reports
        // a local induction error. The later constant-current interval and
        // both energy results remain available.
        let duration = Seconds::new(f64::from_bits(1)).unwrap();
        let points = [
            SolenoidCurrentPoint::new(seconds(0.0), amps(0.0)),
            SolenoidCurrentPoint::new(duration, amps(1.0)),
            SolenoidCurrentPoint::new(seconds(1.0), amps(1.0)),
        ];
        let frames = sample_ideal_long_air_core_solenoid_trajectory(
            meters(1.0),
            1,
            meters(5.032_921_210_780_959e-152),
            meters(5.032_921_210_780_959e-152),
            &points,
        )
        .unwrap();
        assert!(matches!(
            frames[0].induction(),
            Err(FieldError::FieldOutOfRange("solenoid current slope"))
        ));
        assert!(frames[0].energy().is_ok());
        assert!(frames[1].induction().is_ok());
        assert!(frames[1].energy().is_ok());
    }
}
