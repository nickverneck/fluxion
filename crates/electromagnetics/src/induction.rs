//! Faraday induction for an ideal, infinitely long air-core solenoid.
//!
//! The current is linear over a caller-specified time interval. The model
//! evaluates the induced azimuthal electric field from the changing uniform
//! interior magnetic field and the enclosed solenoid flux; it does not model
//! finite solenoid ends, propagation delay, winding details, magnetic cores,
//! eddy currents, or circuit back-reaction.

use electrocad_units::{Amps, AmpsPerSecond, Meters, Seconds, Teslas, VoltsPerMeter};

use crate::{
    ideal_long_air_core_solenoid_field, value_from_log, FieldError,
    VACUUM_PERMEABILITY_HENRY_PER_METER,
};

/// One strictly increasing interval of a piecewise-linear solenoid current.
///
/// The slope applies over the whole interval `[start_time, end_time]`.
/// Adjacent intervals may have different slopes at a shared endpoint; this
/// type does not assign an ambiguous derivative at that knot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolenoidCurrentInterval {
    start_time: Seconds,
    end_time: Seconds,
    start_current: Amps,
    end_current: Amps,
}

impl SolenoidCurrentInterval {
    /// Creates an interval with nonnegative start time and positive duration.
    pub fn new(
        start_time: Seconds,
        end_time: Seconds,
        start_current: Amps,
        end_current: Amps,
    ) -> Result<Self, FieldError> {
        if start_time.get() < 0.0 {
            return Err(FieldError::NegativeInductionStartTime);
        }
        let duration = end_time.get() - start_time.get();
        if !duration.is_finite() || duration <= 0.0 {
            return Err(FieldError::NonIncreasingSolenoidCurrentInterval);
        }
        Ok(Self {
            start_time,
            end_time,
            start_current,
            end_current,
        })
    }

    /// Interval start time in seconds.
    pub const fn start_time(self) -> Seconds {
        self.start_time
    }

    /// Interval end time in seconds.
    pub const fn end_time(self) -> Seconds {
        self.end_time
    }

    /// Current at the interval start in amperes.
    pub const fn start_current(self) -> Amps {
        self.start_current
    }

    /// Current at the interval end in amperes.
    pub const fn end_current(self) -> Amps {
        self.end_current
    }
}

/// Ideal long-solenoid induction result at one observation radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolenoidInductionSample {
    interval: SolenoidCurrentInterval,
    observation_radius: Meters,
    current_slope: AmpsPerSecond,
    magnetic_flux_density_z_at_interval_end: Teslas,
    azimuthal_electric_field: VoltsPerMeter,
}

impl SolenoidInductionSample {
    /// Current interval that defines the constant piecewise-linear slope.
    pub const fn interval(self) -> SolenoidCurrentInterval {
        self.interval
    }

    /// Observation radius in metres.
    pub const fn observation_radius(self) -> Meters {
        self.observation_radius
    }

    /// Current slope over the entire interval in amperes per second.
    pub const fn current_slope(self) -> AmpsPerSecond {
        self.current_slope
    }

    /// Uniform ideal interior Bz field at the interval end, in teslas.
    pub const fn magnetic_flux_density_z_at_interval_end(self) -> Teslas {
        self.magnetic_flux_density_z_at_interval_end
    }

    /// Signed azimuthal induced electric field in volts per metre.
    ///
    /// Negative values correspond to the right-handed azimuthal direction for
    /// an increasing +Z solenoid field (Lenz's law).
    pub const fn azimuthal_electric_field(self) -> VoltsPerMeter {
        self.azimuthal_electric_field
    }
}

/// Evaluates Faraday induction from one linear-current interval of an ideal
/// infinitely long, tightly wound air-core solenoid aligned with +Z.
///
/// The returned current slope is constant over `interval`; `Bz` is reported
/// at its end time. For solenoid radius `R`, observation radius `r`, length
/// `L`, turn count `N`, and slope `dI/dt`, the idealized azimuthal field is
///
/// ```text
/// Eφ = −(μ₀ N/L) (r/2)       (dI/dt),   0 ≤ r ≤ R
/// Eφ = −(μ₀ N/L) (R²/(2r))  (dI/dt),   r > R
/// ```
///
/// At `r = 0`, the result is exactly zero. The exterior magnetic field is
/// idealized as zero, while its changing enclosed interior flux still induces
/// an azimuthal electric field. This is a quasistatic infinite-solenoid model,
/// not a finite-length or full-Maxwell solution; it excludes end effects,
/// retardation, winding/core/eddy-current effects, and circuit back-reaction.
pub fn ideal_long_air_core_solenoid_induction_sample(
    length: Meters,
    turns: u32,
    solenoid_radius: Meters,
    interval: SolenoidCurrentInterval,
    observation_radius: Meters,
) -> Result<SolenoidInductionSample, FieldError> {
    if solenoid_radius.get() <= 0.0 {
        return Err(FieldError::InvalidSolenoidRadius);
    }
    if observation_radius.get() < 0.0 {
        return Err(FieldError::InvalidObservationRadius);
    }
    if length.get() <= 0.0 {
        return Err(FieldError::InvalidSolenoidLength);
    }
    if turns == 0 {
        return Err(FieldError::ZeroTurns);
    }

    let current_slope = interval_current_slope(interval)?;
    let magnetic_flux_density_z_at_interval_end =
        ideal_long_air_core_solenoid_field(length, turns, interval.end_current)?.z;
    let azimuthal_electric_field = induced_azimuthal_electric_field(
        length,
        turns,
        solenoid_radius,
        observation_radius,
        current_slope,
    )?;

    Ok(SolenoidInductionSample {
        interval,
        observation_radius,
        current_slope,
        magnetic_flux_density_z_at_interval_end,
        azimuthal_electric_field,
    })
}

fn interval_current_slope(interval: SolenoidCurrentInterval) -> Result<AmpsPerSecond, FieldError> {
    let start = interval.start_current.get();
    let end = interval.end_current.get();
    let duration = interval.end_time.get() - interval.start_time.get();
    let difference = end - start;
    if difference == 0.0 {
        return Ok(AmpsPerSecond::ZERO);
    }

    let direct = difference / duration;
    let slope = if direct.is_finite() && direct != 0.0 {
        direct
    } else {
        let (sign, log_difference) = if difference.is_finite() {
            (difference.signum(), difference.abs().ln())
        } else {
            // Only opposite-sign endpoint currents can overflow this
            // subtraction. Normalize first so their finite mathematical
            // difference can still yield a representable quotient.
            let scale = start.abs().max(end.abs());
            let scaled_difference = end / scale - start / scale;
            if !scaled_difference.is_finite() || scaled_difference == 0.0 {
                return Err(FieldError::FieldOutOfRange("solenoid current slope"));
            }
            let scaled_slope = scaled_difference * (scale / duration);
            if scaled_slope.is_finite() && scaled_slope != 0.0 {
                return AmpsPerSecond::new(scaled_slope)
                    .map_err(|_| FieldError::FieldOutOfRange("solenoid current slope"));
            }
            (
                scaled_difference.signum(),
                scale.ln() + scaled_difference.abs().ln(),
            )
        };
        value_from_log(
            sign,
            log_difference - duration.ln(),
            "solenoid current slope",
        )?
    };
    AmpsPerSecond::new(slope).map_err(|_| FieldError::FieldOutOfRange("solenoid current slope"))
}

fn induced_azimuthal_electric_field(
    length: Meters,
    turns: u32,
    solenoid_radius: Meters,
    observation_radius: Meters,
    current_slope: AmpsPerSecond,
) -> Result<VoltsPerMeter, FieldError> {
    let observation_radius = observation_radius.get();
    let current_slope = current_slope.get();
    if observation_radius == 0.0 || current_slope == 0.0 {
        return Ok(VoltsPerMeter::ZERO);
    }

    let solenoid_radius = solenoid_radius.get();
    let spatial_log = if observation_radius <= solenoid_radius {
        observation_radius.ln() - core::f64::consts::LN_2
    } else {
        2.0 * solenoid_radius.ln() - core::f64::consts::LN_2 - observation_radius.ln()
    };
    let log_magnitude = VACUUM_PERMEABILITY_HENRY_PER_METER.ln() + f64::from(turns).ln()
        - length.get().ln()
        + spatial_log
        + current_slope.abs().ln();
    let field = value_from_log(
        -current_slope.signum(),
        log_magnitude,
        "ideal long solenoid induced electric field",
    )?;
    VoltsPerMeter::new(field)
        .map_err(|_| FieldError::FieldOutOfRange("ideal long solenoid induced electric field"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VACUUM_PERMEABILITY_HENRY_PER_METER;
    use core::f64::consts::{PI, TAU};

    // Analytic identities pass through direct and log-domain arithmetic; this
    // bound covers accumulated f64 rounding only.
    const TOLERANCE: f64 = 2.0e-14;

    fn meters(value: f64) -> Meters {
        Meters::new(value).unwrap()
    }

    fn seconds(value: f64) -> Seconds {
        Seconds::new(value).unwrap()
    }

    fn amps(value: f64) -> Amps {
        Amps::new(value).unwrap()
    }

    fn interval(t0: f64, t1: f64, i0: f64, i1: f64) -> SolenoidCurrentInterval {
        SolenoidCurrentInterval::new(seconds(t0), seconds(t1), amps(i0), amps(i1)).unwrap()
    }

    fn close(actual: f64, expected: f64) {
        let scale = expected.abs().max(f64::MIN_POSITIVE);
        assert!(
            (actual - expected).abs() <= TOLERANCE * scale,
            "actual={actual:.17e}, expected={expected:.17e}, relative tolerance={TOLERANCE:e}"
        );
    }

    fn expected_induced_field(length: f64, turns: u32, slope: f64, radius: f64) -> f64 {
        let magnetic_field_rate =
            VACUUM_PERMEABILITY_HENRY_PER_METER * f64::from(turns) * slope / length;
        if radius == 0.0 {
            0.0
        } else {
            -magnetic_field_rate * radius / 2.0
        }
    }

    #[test]
    fn faraday_flux_rate_matches_interior_surface_and_exterior_field() {
        let length = 0.5;
        let turns = 1_000;
        let coil_radius = 0.1;
        let slope = 1.0;
        let d_bz_dt = VACUUM_PERMEABILITY_HENRY_PER_METER * f64::from(turns) * slope / length;

        for observation_radius in [0.05, coil_radius, 0.2] {
            let sample = ideal_long_air_core_solenoid_induction_sample(
                meters(length),
                turns,
                meters(coil_radius),
                interval(2.0, 4.0, 1.0, 3.0),
                meters(observation_radius),
            )
            .unwrap();
            close(sample.current_slope().get(), slope);
            close(
                sample.magnetic_flux_density_z_at_interval_end().get(),
                d_bz_dt * 3.0,
            );

            let enclosed_radius = observation_radius.min(coil_radius);
            let flux_rate = PI * enclosed_radius * enclosed_radius * d_bz_dt;
            close(
                TAU * observation_radius * sample.azimuthal_electric_field().get(),
                -flux_rate,
            );
        }
    }

    #[test]
    fn center_is_zero_and_surface_field_is_continuous() {
        let length = meters(0.5);
        let turns = 500;
        let coil_radius = meters(0.1);
        let interval = interval(0.0, 1.0, 0.0, 2.0);
        let center = ideal_long_air_core_solenoid_induction_sample(
            length,
            turns,
            coil_radius,
            interval,
            meters(0.0),
        )
        .unwrap();
        assert_eq!(center.azimuthal_electric_field(), VoltsPerMeter::ZERO);

        let surface = ideal_long_air_core_solenoid_induction_sample(
            length,
            turns,
            coil_radius,
            interval,
            coil_radius,
        )
        .unwrap();
        let just_outside = ideal_long_air_core_solenoid_induction_sample(
            length,
            turns,
            coil_radius,
            interval,
            meters(0.1 * (1.0 + 1.0e-12)),
        )
        .unwrap();
        close(
            surface.azimuthal_electric_field().get(),
            expected_induced_field(0.5, turns, 2.0, 0.1),
        );
        close(
            just_outside.azimuthal_electric_field().get(),
            surface.azimuthal_electric_field().get() / (1.0 + 1.0e-12),
        );
    }

    #[test]
    fn current_ramp_reversal_zero_slope_and_turn_scaling_keep_signs() {
        let parameters = (meters(0.5), meters(0.1), meters(0.05));
        let positive = ideal_long_air_core_solenoid_induction_sample(
            parameters.0,
            100,
            parameters.1,
            interval(0.0, 2.0, 0.0, 2.0),
            parameters.2,
        )
        .unwrap();
        let negative_ramp = ideal_long_air_core_solenoid_induction_sample(
            parameters.0,
            100,
            parameters.1,
            interval(0.0, 2.0, 2.0, 0.0),
            parameters.2,
        )
        .unwrap();
        assert!(positive.azimuthal_electric_field().get() < 0.0);
        assert!(negative_ramp.azimuthal_electric_field().get() > 0.0);
        close(
            negative_ramp.azimuthal_electric_field().get(),
            -positive.azimuthal_electric_field().get(),
        );
        assert_eq!(
            negative_ramp.magnetic_flux_density_z_at_interval_end(),
            Teslas::ZERO
        );

        let zero_slope = ideal_long_air_core_solenoid_induction_sample(
            parameters.0,
            100,
            parameters.1,
            interval(1.0, 4.0, -2.0, -2.0),
            parameters.2,
        )
        .unwrap();
        assert_eq!(zero_slope.current_slope(), AmpsPerSecond::ZERO);
        assert_eq!(zero_slope.azimuthal_electric_field(), VoltsPerMeter::ZERO);
        assert!(zero_slope.magnetic_flux_density_z_at_interval_end().get() < 0.0);

        let doubled_turns = ideal_long_air_core_solenoid_induction_sample(
            parameters.0,
            200,
            parameters.1,
            interval(0.0, 2.0, 0.0, 2.0),
            parameters.2,
        )
        .unwrap();
        close(
            doubled_turns.azimuthal_electric_field().get(),
            2.0 * positive.azimuthal_electric_field().get(),
        );
        close(
            doubled_turns
                .magnetic_flux_density_z_at_interval_end()
                .get(),
            2.0 * positive.magnetic_flux_density_z_at_interval_end().get(),
        );

        let doubled_slope = ideal_long_air_core_solenoid_induction_sample(
            parameters.0,
            100,
            parameters.1,
            interval(0.0, 2.0, 0.0, 4.0),
            parameters.2,
        )
        .unwrap();
        close(
            doubled_slope.azimuthal_electric_field().get(),
            2.0 * positive.azimuthal_electric_field().get(),
        );
    }

    #[test]
    fn representable_extreme_induced_field_meets_log_domain_tolerance() {
        let scale = 1.0e308;
        let sample = ideal_long_air_core_solenoid_induction_sample(
            meters(scale),
            1,
            meters(scale),
            interval(0.0, 1.0, 0.0, scale),
            meters(scale),
        )
        .unwrap();
        let expected = -VACUUM_PERMEABILITY_HENRY_PER_METER * (0.5 * scale);
        let actual = sample.azimuthal_electric_field().get();
        let relative_error = (actual - expected).abs() / expected.abs();
        assert!(
            relative_error <= 2.0e-13,
            "actual={actual:.17e}, expected={expected:.17e}, relative error={relative_error:e}"
        );
        assert!(sample
            .magnetic_flux_density_z_at_interval_end()
            .get()
            .is_finite());
    }

    #[test]
    fn overflowing_current_difference_can_have_a_representable_slope() {
        // The mathematical endpoint difference is 2*MAX, which overflows
        // f64, while division by the equally large interval duration gives
        // the representable slope +2 A/s.
        let positive = ideal_long_air_core_solenoid_induction_sample(
            meters(1.0),
            1,
            meters(1.0),
            interval(0.0, f64::MAX, -f64::MAX, f64::MAX),
            meters(0.5),
        )
        .unwrap();
        close(positive.current_slope().get(), 2.0);
        assert!(positive
            .magnetic_flux_density_z_at_interval_end()
            .get()
            .is_finite());
        assert!(positive.azimuthal_electric_field().get().is_finite());
        close(
            positive.magnetic_flux_density_z_at_interval_end().get(),
            VACUUM_PERMEABILITY_HENRY_PER_METER * f64::MAX,
        );
        close(
            positive.azimuthal_electric_field().get(),
            expected_induced_field(1.0, 1, 2.0, 0.5),
        );

        // Reversing the endpoints preserves the magnitude and reverses both
        // the interval slope and the endpoint solenoid field.
        let negative = ideal_long_air_core_solenoid_induction_sample(
            meters(1.0),
            1,
            meters(1.0),
            interval(0.0, f64::MAX, f64::MAX, -f64::MAX),
            meters(0.5),
        )
        .unwrap();
        close(negative.current_slope().get(), -2.0);
        close(
            negative.magnetic_flux_density_z_at_interval_end().get(),
            -VACUUM_PERMEABILITY_HENRY_PER_METER * f64::MAX,
        );
        close(
            negative.azimuthal_electric_field().get(),
            -positive.azimuthal_electric_field().get(),
        );
    }

    #[test]
    fn interval_and_derived_range_errors_are_explicit() {
        assert_eq!(
            SolenoidCurrentInterval::new(seconds(-1.0), seconds(1.0), amps(0.0), amps(1.0)),
            Err(FieldError::NegativeInductionStartTime)
        );
        for (start, end) in [(1.0, 1.0), (2.0, 1.0), (f64::MAX, f64::MAX)] {
            assert_eq!(
                SolenoidCurrentInterval::new(seconds(start), seconds(end), amps(0.0), amps(1.0)),
                Err(FieldError::NonIncreasingSolenoidCurrentInterval)
            );
        }

        let valid_interval = interval(0.0, 1.0, 0.0, 1.0);
        assert_eq!(
            ideal_long_air_core_solenoid_induction_sample(
                meters(0.0),
                1,
                meters(1.0),
                valid_interval,
                meters(0.5),
            ),
            Err(FieldError::InvalidSolenoidLength)
        );
        assert_eq!(
            ideal_long_air_core_solenoid_induction_sample(
                meters(1.0),
                1,
                meters(0.0),
                valid_interval,
                meters(0.5),
            ),
            Err(FieldError::InvalidSolenoidRadius)
        );
        assert_eq!(
            ideal_long_air_core_solenoid_induction_sample(
                meters(1.0),
                1,
                meters(-1.0),
                valid_interval,
                meters(0.5),
            ),
            Err(FieldError::InvalidSolenoidRadius)
        );
        assert_eq!(
            ideal_long_air_core_solenoid_induction_sample(
                meters(1.0),
                0,
                meters(1.0),
                valid_interval,
                meters(0.5),
            ),
            Err(FieldError::ZeroTurns)
        );
        assert_eq!(
            ideal_long_air_core_solenoid_induction_sample(
                meters(1.0),
                1,
                meters(1.0),
                valid_interval,
                meters(-1.0),
            ),
            Err(FieldError::InvalidObservationRadius)
        );

        let too_fast = SolenoidCurrentInterval::new(
            seconds(0.0),
            seconds(f64::from_bits(1)),
            amps(-f64::MAX),
            amps(f64::MAX),
        )
        .unwrap();
        assert_eq!(
            ideal_long_air_core_solenoid_induction_sample(
                meters(1.0),
                1,
                meters(1.0),
                too_fast,
                meters(0.5),
            ),
            Err(FieldError::FieldOutOfRange("solenoid current slope"))
        );

        let too_slow = SolenoidCurrentInterval::new(
            seconds(0.0),
            seconds(f64::MAX),
            amps(0.0),
            amps(f64::from_bits(1)),
        )
        .unwrap();
        assert_eq!(
            ideal_long_air_core_solenoid_induction_sample(
                meters(1.0),
                1,
                meters(1.0),
                too_slow,
                meters(0.5),
            ),
            Err(FieldError::FieldOutOfRange("solenoid current slope"))
        );

        let unrepresentable_field = interval(0.0, 1.0, 1.0, 0.0);
        assert_eq!(
            ideal_long_air_core_solenoid_induction_sample(
                meters(f64::from_bits(1)),
                1,
                meters(f64::MAX),
                unrepresentable_field,
                meters(1.0),
            ),
            Err(FieldError::FieldOutOfRange(
                "ideal long solenoid induced electric field"
            ))
        );

        // With unit length the endpoint B field is finite and nonzero; only
        // the induced field at this subnormal observation radius is below
        // the representable range.
        let underflowing_field = interval(0.0, 1.0, 0.0, 1.0);
        assert_eq!(
            ideal_long_air_core_solenoid_induction_sample(
                meters(1.0),
                1,
                meters(1.0),
                underflowing_field,
                meters(f64::from_bits(1)),
            ),
            Err(FieldError::FieldOutOfRange(
                "ideal long solenoid induced electric field"
            ))
        );
    }
}
