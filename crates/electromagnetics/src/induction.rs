//! Faraday induction for an ideal, infinitely long air-core solenoid.
//!
//! The current is linear over a caller-specified time interval. The model
//! evaluates the induced azimuthal electric field from the changing uniform
//! interior magnetic field and the enclosed solenoid flux; it does not model
//! finite solenoid ends, propagation delay, winding details, magnetic cores,
//! eddy currents, or circuit back-reaction.

use electrocad_units::{
    Amps, AmpsPerSecond, Henries, Joules, Meters, Seconds, Teslas, Volts, VoltsPerMeter,
};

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

/// Inductance, magnetic storage, and winding EMF for an ideal long air-core
/// solenoid over one linear-current interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolenoidEnergySample {
    interval: SolenoidCurrentInterval,
    inductance: Henries,
    start_magnetic_energy: Joules,
    end_magnetic_energy: Joules,
    magnetic_energy_change: Joules,
    winding_induced_emf: Volts,
}

impl SolenoidEnergySample {
    /// Current interval used to calculate the sample.
    pub const fn interval(self) -> SolenoidCurrentInterval {
        self.interval
    }

    /// Ideal long-solenoid inductance in henries.
    pub const fn inductance(self) -> Henries {
        self.inductance
    }

    /// Magnetic energy at the interval start in joules.
    pub const fn start_magnetic_energy(self) -> Joules {
        self.start_magnetic_energy
    }

    /// Magnetic energy at the interval end in joules.
    pub const fn end_magnetic_energy(self) -> Joules {
        self.end_magnetic_energy
    }

    /// Signed change in magnetic energy, end minus start, in joules.
    pub const fn magnetic_energy_change(self) -> Joules {
        self.magnetic_energy_change
    }

    /// Signed winding-induced EMF in volts, using Faraday/Lenz sign convention.
    ///
    /// This is the line integral of the induced electric field around the
    /// winding, `−L dI/dt`. The passive-sign terminal voltage of an ideal
    /// inductor is the opposite, `+L dI/dt`.
    pub const fn winding_induced_emf(self) -> Volts {
        self.winding_induced_emf
    }
}

/// Computes the ideal inductance, magnetic energy, and winding-induced EMF of
/// a tightly wound, infinitely long air-core solenoid over a linear-current
/// interval.
///
/// For solenoid length `ell`, radius `R`, turn count `N`, and current `I`, the
/// model uses `L = μ₀ N² π R² / ell` and `W = ½ L I²`. The returned signed
/// energy change is evaluated from the factored identity
/// `ΔW = ½ L (I₁−I₀)(I₁+I₀)`, rather than by subtracting rounded endpoint
/// energies. Winding-induced EMF is `−L dI/dt`; the passive-sign terminal
/// voltage of an ideal inductor is `+L dI/dt`.
///
/// This is the ideal long-solenoid approximation: it omits finite-end fields,
/// leakage flux, winding pitch and wire geometry, magnetic cores, losses, and
/// electromagnetic propagation. It is a component-level storage estimate,
/// not a system energy-ledger update. Do not add this magnetic storage again
/// when a lumped inductor model already owns the same stored energy.
pub fn ideal_long_air_core_solenoid_energy_sample(
    length: Meters,
    turns: u32,
    solenoid_radius: Meters,
    interval: SolenoidCurrentInterval,
) -> Result<SolenoidEnergySample, FieldError> {
    validate_solenoid_geometry(length, turns, solenoid_radius)?;

    let inductance = ideal_long_air_core_solenoid_inductance(length, turns, solenoid_radius)?;
    let inductance_value = inductance.get();
    let start_current = interval.start_current.get();
    let end_current = interval.end_current.get();

    let start_magnetic_energy = magnetic_energy(inductance_value, start_current)?;
    let end_magnetic_energy = magnetic_energy(inductance_value, end_current)?;
    let magnetic_energy_change =
        magnetic_energy_change(inductance_value, start_current, end_current)?;
    let winding_induced_emf = winding_induced_emf(inductance_value, interval)?;

    Ok(SolenoidEnergySample {
        interval,
        inductance,
        start_magnetic_energy,
        end_magnetic_energy,
        magnetic_energy_change,
        winding_induced_emf,
    })
}

fn ideal_long_air_core_solenoid_inductance(
    length: Meters,
    turns: u32,
    solenoid_radius: Meters,
) -> Result<Henries, FieldError> {
    let length = length.get();
    let turns = f64::from(turns);
    let radius = solenoid_radius.get();
    let geometric_factor =
        VACUUM_PERMEABILITY_HENRY_PER_METER * turns * turns * core::f64::consts::PI;
    let radius_squared = radius * radius;
    let numerator = geometric_factor * radius_squared;
    let direct = numerator / length;
    let value = if geometric_factor.is_normal()
        && radius_squared.is_normal()
        && numerator.is_normal()
        && direct.is_normal()
    {
        direct
    } else {
        scaled_product(
            1.0,
            &[
                VACUUM_PERMEABILITY_HENRY_PER_METER,
                turns,
                turns,
                core::f64::consts::PI,
                radius,
                radius,
            ],
            &[length],
            "ideal long solenoid inductance",
        )?
    };
    Henries::new(value).map_err(|_| FieldError::FieldOutOfRange("ideal long solenoid inductance"))
}

fn magnetic_energy(inductance: f64, current: f64) -> Result<Joules, FieldError> {
    if current == 0.0 {
        return Ok(Joules::ZERO);
    }

    let half_inductance = 0.5 * inductance;
    let first_product = half_inductance * current.abs();
    let direct = first_product * current.abs();
    let energy = if half_inductance.is_normal() && first_product.is_normal() && direct.is_normal() {
        direct
    } else {
        scaled_product(
            1.0,
            &[0.5, inductance, current.abs(), current.abs()],
            &[],
            "ideal long solenoid magnetic energy",
        )?
    };
    Joules::new(energy)
        .map_err(|_| FieldError::FieldOutOfRange("ideal long solenoid magnetic energy"))
}

fn magnetic_energy_change(
    inductance: f64,
    start_current: f64,
    end_current: f64,
) -> Result<Joules, FieldError> {
    if start_current == end_current {
        return Ok(Joules::ZERO);
    }

    let difference = end_current - start_current;
    let sum = end_current + start_current;
    if difference == 0.0 || sum == 0.0 {
        return Ok(Joules::ZERO);
    }

    // Direct factors preserve small, exactly representable endpoint changes
    // (including adjacent large floats). Only normalize a factor if its
    // subtraction/addition overflows; in those cases both endpoints have
    // comparable magnitudes, so the scaled factor retains their difference.
    let mut factors = [0.0; 6];
    let mut factor_count = 0;
    factors[factor_count] = 0.5;
    factor_count += 1;
    factors[factor_count] = inductance;
    factor_count += 1;
    let difference_sign = if difference.is_finite() {
        factors[factor_count] = difference.abs();
        factor_count += 1;
        difference.signum()
    } else {
        let scale = start_current.abs().max(end_current.abs());
        let scaled = end_current / scale - start_current / scale;
        if scaled == 0.0 || !scaled.is_finite() {
            return Err(FieldError::FieldOutOfRange(
                "ideal long solenoid magnetic energy change",
            ));
        }
        factors[factor_count] = scale;
        factors[factor_count + 1] = scaled.abs();
        factor_count += 2;
        scaled.signum()
    };
    let sum_sign = if sum.is_finite() {
        factors[factor_count] = sum.abs();
        factor_count += 1;
        sum.signum()
    } else {
        let scale = start_current.abs().max(end_current.abs());
        let scaled = end_current / scale + start_current / scale;
        if scaled == 0.0 || !scaled.is_finite() {
            return Err(FieldError::FieldOutOfRange(
                "ideal long solenoid magnetic energy change",
            ));
        }
        factors[factor_count] = scale;
        factors[factor_count + 1] = scaled.abs();
        factor_count += 2;
        scaled.signum()
    };

    if difference.is_normal() && sum.is_normal() {
        let half_inductance = 0.5 * inductance;
        let first_product = half_inductance * difference;
        let direct = first_product * sum;
        if half_inductance.is_normal() && first_product.is_normal() && direct.is_normal() {
            return Joules::new(direct).map_err(|_| {
                FieldError::FieldOutOfRange("ideal long solenoid magnetic energy change")
            });
        }
    }

    let change = scaled_product(
        difference_sign * sum_sign,
        &factors[..factor_count],
        &[],
        "ideal long solenoid magnetic energy change",
    )?;
    Joules::new(change)
        .map_err(|_| FieldError::FieldOutOfRange("ideal long solenoid magnetic energy change"))
}

fn winding_induced_emf(
    inductance: f64,
    interval: SolenoidCurrentInterval,
) -> Result<Volts, FieldError> {
    let start_current = interval.start_current.get();
    let end_current = interval.end_current.get();
    let current_change = end_current - start_current;
    if current_change == 0.0 {
        return Ok(Volts::ZERO);
    }

    let duration = interval.end_time.get() - interval.start_time.get();
    let (current_change_sign, numerator_factors, factor_count) = if current_change.is_finite() {
        (
            -current_change.signum(),
            [inductance, current_change.abs(), 1.0],
            2,
        )
    } else {
        // Opposite-sign finite endpoints are the only way this
        // subtraction can overflow. Normalize before multiplying so the
        // induced EMF can remain representable even when dI/dt is not.
        let scale = start_current.abs().max(end_current.abs());
        let scaled_change = end_current / scale - start_current / scale;
        if scaled_change == 0.0 || !scaled_change.is_finite() {
            return Err(FieldError::FieldOutOfRange(
                "ideal long solenoid winding induced EMF",
            ));
        }
        (
            -scaled_change.signum(),
            [inductance, scale, scaled_change.abs()],
            3,
        )
    };

    let direct_product = inductance * current_change.abs();
    let direct = direct_product / duration;
    let emf = if factor_count == 2
        && inductance.is_normal()
        && current_change.is_normal()
        && direct_product.is_normal()
        && duration.is_normal()
        && direct.is_normal()
    {
        -current_change.signum() * direct
    } else {
        scaled_product(
            current_change_sign,
            &numerator_factors[..factor_count],
            &[duration],
            "ideal long solenoid winding induced EMF",
        )?
    };
    Volts::new(emf)
        .map_err(|_| FieldError::FieldOutOfRange("ideal long solenoid winding induced EMF"))
}

fn validate_solenoid_geometry(
    length: Meters,
    turns: u32,
    solenoid_radius: Meters,
) -> Result<(), FieldError> {
    if solenoid_radius.get() <= 0.0 {
        return Err(FieldError::InvalidSolenoidRadius);
    }
    if length.get() <= 0.0 {
        return Err(FieldError::InvalidSolenoidLength);
    }
    if turns == 0 {
        return Err(FieldError::ZeroTurns);
    }
    Ok(())
}

/// Multiplies positive finite factors by decomposing them into binary
/// mantissas and exponents. Intermediate products stay near unity, so a
/// subnormal factor can combine with a large factor without being rounded
/// before the final representable result is formed.
fn scaled_product(
    sign: f64,
    numerator_factors: &[f64],
    denominator_factors: &[f64],
    model: &'static str,
) -> Result<f64, FieldError> {
    let mut mantissa = 1.0;
    let mut exponent = 0_i32;
    for &factor in numerator_factors {
        let (factor_mantissa, factor_exponent) = decompose_positive(factor, model)?;
        mantissa *= factor_mantissa;
        exponent += factor_exponent;
        if mantissa >= 2.0 {
            mantissa *= 0.5;
            exponent += 1;
        }
    }
    for &factor in denominator_factors {
        let (factor_mantissa, factor_exponent) = decompose_positive(factor, model)?;
        mantissa /= factor_mantissa;
        exponent -= factor_exponent;
        if mantissa < 1.0 {
            mantissa *= 2.0;
            exponent -= 1;
        }
    }

    if !(-1074..=1023).contains(&exponent) {
        return Err(FieldError::FieldOutOfRange(model));
    }
    let magnitude = if exponent >= -1022 {
        mantissa * 2.0_f64.powi(exponent)
    } else {
        (mantissa * f64::MIN_POSITIVE) * 2.0_f64.powi(exponent + 1022)
    };
    if magnitude.is_finite() && magnitude != 0.0 {
        Ok(sign * magnitude)
    } else {
        Err(FieldError::FieldOutOfRange(model))
    }
}

fn decompose_positive(value: f64, model: &'static str) -> Result<(f64, i32), FieldError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(FieldError::FieldOutOfRange(model));
    }
    let bits = value.to_bits();
    let raw_exponent = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1_u64 << 52) - 1);
    if raw_exponent != 0 {
        let mantissa = 1.0 + (fraction as f64) * (1.0 / (1_u64 << 52) as f64);
        Ok((mantissa, raw_exponent - 1023))
    } else {
        let highest_bit = 63 - fraction.leading_zeros() as i32;
        let mantissa = fraction as f64 / 2.0_f64.powi(highest_bit);
        Ok((mantissa, highest_bit - 1074))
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
    fn solenoid_inductance_matches_flux_linkage_and_magnetic_field_energy() {
        let length_value = 0.5;
        let turns = 800;
        let radius_value = 0.04;
        let current = 3.25;
        let length = meters(length_value);
        let radius = meters(radius_value);
        let sample = ideal_long_air_core_solenoid_energy_sample(
            length,
            turns,
            radius,
            interval(0.0, 1.0, current, current),
        )
        .unwrap();

        // Independent flux-linkage definition: L = N Φ / I, with Φ from the
        // existing Ampère-law interior B model and one-turn circular area.
        let b = ideal_long_air_core_solenoid_field(length, turns, amps(current))
            .unwrap()
            .z
            .get();
        let flux_linkage_inductance =
            f64::from(turns) * b * PI * radius_value * radius_value / current;
        close(sample.inductance().get(), flux_linkage_inductance);

        // Independent field-volume integral U = ∫ B²/(2 μ₀) dV for the
        // uniform interior field and zero exterior field of the ideal model.
        let magnetic_volume = PI * radius_value * radius_value * length_value;
        let field_energy = b * b / (2.0 * VACUUM_PERMEABILITY_HENRY_PER_METER) * magnetic_volume;
        close(sample.start_magnetic_energy().get(), field_energy);
        close(sample.end_magnetic_energy().get(), field_energy);
        close(
            sample.start_magnetic_energy().get(),
            0.5 * sample.inductance().get() * current * current,
        );
    }

    #[test]
    fn solenoid_winding_emf_matches_induction_line_integral_and_power_identity() {
        let length = meters(0.5);
        let turns = 400;
        let radius = meters(0.08);
        for (start, end) in [(0.0, 4.0), (4.0, 1.0), (-1.0, -4.0), (-3.0, 2.0)] {
            let interval = interval(0.0, 2.5, start, end);
            let sample =
                ideal_long_air_core_solenoid_energy_sample(length, turns, radius, interval)
                    .unwrap();
            let induction = ideal_long_air_core_solenoid_induction_sample(
                length, turns, radius, interval, radius,
            )
            .unwrap();

            // Integrate E around all N circular turns at the winding radius.
            let winding_line_integral =
                f64::from(turns) * TAU * radius.get() * induction.azimuthal_electric_field().get();
            close(sample.winding_induced_emf().get(), winding_line_integral);
            close(
                sample.winding_induced_emf().get(),
                -sample.inductance().get() * induction.current_slope().get(),
            );

            // E_induced is constant on the interval and I is linear, so the
            // exact interval integral is emf * Δt * (I₀+I₁)/2 = −ΔW.
            let average_current = 0.5 * (start + end);
            let induced_work = sample.winding_induced_emf().get()
                * (interval.end_time().get() - interval.start_time().get())
                * average_current;
            close(induced_work, -sample.magnetic_energy_change().get());
        }
    }

    #[test]
    fn solenoid_energy_signs_zero_cases_and_scaling_are_consistent() {
        let length = meters(0.7);
        let radius = meters(0.03);
        let ramp = interval(0.0, 2.0, 1.0, 3.0);
        let baseline =
            ideal_long_air_core_solenoid_energy_sample(length, 300, radius, ramp).unwrap();
        assert!(baseline.winding_induced_emf().get() < 0.0);
        assert!(baseline.magnetic_energy_change().get() > 0.0);

        let decreasing = ideal_long_air_core_solenoid_energy_sample(
            length,
            300,
            radius,
            interval(0.0, 2.0, 3.0, 1.0),
        )
        .unwrap();
        assert!(decreasing.winding_induced_emf().get() > 0.0);
        assert!(decreasing.magnetic_energy_change().get() < 0.0);

        // Reversing current polarity preserves stored energy while reversing
        // the EMF for an otherwise matching signed ramp.
        let reversed = ideal_long_air_core_solenoid_energy_sample(
            length,
            300,
            radius,
            interval(0.0, 2.0, -1.0, -3.0),
        )
        .unwrap();
        close(
            reversed.magnetic_energy_change().get(),
            baseline.magnetic_energy_change().get(),
        );
        close(
            reversed.winding_induced_emf().get(),
            -baseline.winding_induced_emf().get(),
        );

        let zero = ideal_long_air_core_solenoid_energy_sample(
            length,
            300,
            radius,
            interval(0.0, 2.0, 0.0, 0.0),
        )
        .unwrap();
        assert_eq!(zero.start_magnetic_energy(), Joules::ZERO);
        assert_eq!(zero.end_magnetic_energy(), Joules::ZERO);
        assert_eq!(zero.magnetic_energy_change(), Joules::ZERO);
        assert_eq!(zero.winding_induced_emf(), Volts::ZERO);

        let constant_current = ideal_long_air_core_solenoid_energy_sample(
            length,
            300,
            radius,
            interval(0.0, 2.0, -3.0, -3.0),
        )
        .unwrap();
        assert_eq!(constant_current.magnetic_energy_change(), Joules::ZERO);
        assert_eq!(constant_current.winding_induced_emf(), Volts::ZERO);
        close(
            constant_current.start_magnetic_energy().get(),
            constant_current.end_magnetic_energy().get(),
        );

        let doubled_turns =
            ideal_long_air_core_solenoid_energy_sample(length, 600, radius, ramp).unwrap();
        close(
            doubled_turns.inductance().get(),
            4.0 * baseline.inductance().get(),
        );
        close(
            doubled_turns.end_magnetic_energy().get(),
            4.0 * baseline.end_magnetic_energy().get(),
        );
        close(
            doubled_turns.winding_induced_emf().get(),
            4.0 * baseline.winding_induced_emf().get(),
        );

        let doubled_radius = ideal_long_air_core_solenoid_energy_sample(
            length,
            300,
            meters(2.0 * radius.get()),
            ramp,
        )
        .unwrap();
        close(
            doubled_radius.inductance().get(),
            4.0 * baseline.inductance().get(),
        );
        let doubled_length = ideal_long_air_core_solenoid_energy_sample(
            meters(2.0 * length.get()),
            300,
            radius,
            ramp,
        )
        .unwrap();
        close(
            doubled_length.inductance().get(),
            0.5 * baseline.inductance().get(),
        );
    }

    #[test]
    fn factored_energy_change_avoids_endpoint_energy_subtraction_error() {
        let start: f64 = 1.0e10;
        let end = f64::from_bits(start.to_bits() + 1);
        let sample = ideal_long_air_core_solenoid_energy_sample(
            meters(1.0),
            1,
            meters(1.0),
            interval(0.0, 1.0, start, end),
        )
        .unwrap();
        assert!(sample.magnetic_energy_change().get() > 0.0);
        let factored_reference =
            sample.inductance().get() * (end - start) * (0.5 * start + 0.5 * end);
        close(sample.magnetic_energy_change().get(), factored_reference);

        // Endpoint energies are around 2×10¹⁴ J while their difference is
        // much smaller. Subtracting the rounded endpoints loses a material
        // fraction of the small change even though the factored result is
        // representable.
        let endpoint_subtraction =
            sample.end_magnetic_energy().get() - sample.start_magnetic_energy().get();
        let subtraction_relative_error =
            (endpoint_subtraction - factored_reference).abs() / factored_reference.abs();
        assert!(
            subtraction_relative_error > 0.1,
            "expected severe cancellation, relative error={subtraction_relative_error:e}"
        );
    }

    #[test]
    fn solenoid_energy_reports_domain_and_unrepresentable_results() {
        let valid_interval = interval(0.0, 1.0, 0.0, 1.0);
        assert_eq!(
            ideal_long_air_core_solenoid_energy_sample(meters(0.0), 1, meters(1.0), valid_interval,),
            Err(FieldError::InvalidSolenoidLength)
        );
        assert_eq!(
            ideal_long_air_core_solenoid_energy_sample(meters(1.0), 1, meters(0.0), valid_interval,),
            Err(FieldError::InvalidSolenoidRadius)
        );
        assert_eq!(
            ideal_long_air_core_solenoid_energy_sample(meters(1.0), 0, meters(1.0), valid_interval,),
            Err(FieldError::ZeroTurns)
        );

        assert_eq!(
            ideal_long_air_core_solenoid_energy_sample(
                meters(f64::MAX),
                1,
                meters(f64::from_bits(1)),
                valid_interval,
            ),
            Err(FieldError::FieldOutOfRange(
                "ideal long solenoid inductance"
            ))
        );

        let high_current = interval(0.0, 1.0, f64::MAX, f64::MAX);
        assert_eq!(
            ideal_long_air_core_solenoid_energy_sample(meters(1.0), 1, meters(1.0), high_current,),
            Err(FieldError::FieldOutOfRange(
                "ideal long solenoid magnetic energy"
            ))
        );

        // The endpoint energy stays representable while the induced EMF does
        // not: a very short interval permits a high slope with modest ΔI.
        let short_interval = interval(0.0, 1.0e-200, 0.0, 1.0e108);
        assert_eq!(
            ideal_long_air_core_solenoid_energy_sample(
                meters(3.95e-7),
                1,
                meters(1.0),
                short_interval,
            ),
            Err(FieldError::FieldOutOfRange(
                "ideal long solenoid winding induced EMF"
            ))
        );

        // With subnormal inductance and adjacent unit-scale currents, both
        // endpoint energies are representable but their nonzero difference is
        // below the smallest subnormal and must not be silently rounded to 0.
        let adjacent_currents = interval(0.0, 1.0, 1.0, f64::from_bits(1.0_f64.to_bits() + 1));
        assert_eq!(
            ideal_long_air_core_solenoid_energy_sample(
                meters(1.0),
                1,
                meters(3.2e-159),
                adjacent_currents,
            ),
            Err(FieldError::FieldOutOfRange(
                "ideal long solenoid magnetic energy change"
            ))
        );
    }

    #[test]
    fn subnormal_inductance_factor_does_not_corrupt_representable_energy() {
        let current = 1.0e161;
        let sample = ideal_long_air_core_solenoid_energy_sample(
            meters(1.0),
            1,
            meters(3.2e-159),
            interval(0.0, 1.0, current, current),
        )
        .unwrap();
        let inductance = sample.inductance().get();
        assert!(inductance > 0.0 && inductance < f64::MIN_POSITIVE);

        // Reorder the factors so no intermediate is subnormal: this is an
        // independent f64 reference for ½ L I² using the returned L value.
        let reordered_reference = ((0.5 * current) * inductance) * current;
        close(sample.start_magnetic_energy().get(), reordered_reference);
    }

    #[test]
    fn scaled_energy_products_handle_overflowing_current_sum_and_subnormal_emf() {
        let start = 9.5e307;
        let end = 9.9e307;
        let sample = ideal_long_air_core_solenoid_energy_sample(
            meters(3.95e302),
            1,
            meters(1.0),
            interval(0.0, 1.0e307, start, end),
        )
        .unwrap();
        assert!(sample.inductance().get() < f64::MIN_POSITIVE);
        assert!((start + end).is_infinite());
        assert!(sample.start_magnetic_energy().get().is_normal());
        assert!(sample.end_magnetic_energy().get().is_normal());
        assert!(sample.magnetic_energy_change().get().is_normal());
        assert!(sample.winding_induced_emf().get() != 0.0);
        assert!(sample.winding_induced_emf().get().abs() < f64::MIN_POSITIVE);

        // Rescale the overflowing endpoint sum before evaluating the factored
        // ΔW reference, and rearrange factors so every intermediate is normal.
        let scale = start.max(end);
        let normalized_sum = start / scale + end / scale;
        let reordered_reference =
            ((0.5 * (end - start)) * sample.inductance().get() * scale) * normalized_sum;
        close(sample.magnetic_energy_change().get(), reordered_reference);

        let average_current = 0.5 * start + 0.5 * end;
        let induced_work = sample.winding_induced_emf().get() * 1.0e307 * average_current;
        close(induced_work, -sample.magnetic_energy_change().get());
    }

    #[test]
    fn winding_emf_handles_an_overflowing_current_difference() {
        let duration = f64::MAX;
        let start = -f64::MAX;
        let end = 0.5 * f64::MAX;
        assert!((end - start).is_infinite());

        let sample = ideal_long_air_core_solenoid_energy_sample(
            meters(1.0),
            1,
            meters(1.6e-152),
            interval(0.0, duration, start, end),
        )
        .unwrap();

        // The normalized current change divided by the duration is 1.5 A/s,
        // so EMF = −1.5 L. The unscaled current difference itself overflows.
        let expected_emf = -1.5 * sample.inductance().get();
        assert!(expected_emf != 0.0 && expected_emf.is_finite());
        assert!(sample.winding_induced_emf().get() < 0.0);
        close(sample.winding_induced_emf().get(), expected_emf);
        assert!(sample.start_magnetic_energy().get().is_normal());
        assert!(sample.end_magnetic_energy().get().is_normal());
        assert!(sample.magnetic_energy_change().get().is_normal());

        // ½ L (I₁²−I₀²) = −0.375 L Imax² is finite here. In the interval
        // power identity, EMF·duration and the average current also remain
        // representable when evaluated in this order.
        let average_current = 0.5 * start + 0.5 * end;
        let induced_work = sample.winding_induced_emf().get() * duration * average_current;
        close(induced_work, -sample.magnetic_energy_change().get());
    }

    #[test]
    fn winding_emf_does_not_require_a_representable_intermediate_current_slope() {
        let duration = f64::from_bits(1);
        let length = meters(1.0);
        let turns = 1;
        let radius = meters(5.032_921_210_780_959e-152);
        let increasing_interval = interval(0.0, duration, 0.0, 1.0);
        let increasing =
            ideal_long_air_core_solenoid_energy_sample(length, turns, radius, increasing_interval)
                .unwrap();

        assert!(increasing.inductance().get() > 0.0);
        assert!(increasing.start_magnetic_energy().get() == 0.0);
        assert!(increasing.end_magnetic_energy().get() > 0.0);
        assert!(increasing.magnetic_energy_change().get() > 0.0);
        assert!(increasing.winding_induced_emf().get().is_finite());
        close(
            increasing.winding_induced_emf().get(),
            -increasing.inductance().get() / duration,
        );

        // Reversing the ramp reverses the winding EMF and stored-energy
        // change. The exact interval power identity remains representable
        // despite the unrepresentable instantaneous dI/dt.
        let decreasing_interval = interval(0.0, duration, 1.0, 0.0);
        let decreasing =
            ideal_long_air_core_solenoid_energy_sample(length, turns, radius, decreasing_interval)
                .unwrap();
        assert_eq!(
            decreasing.winding_induced_emf().get(),
            -increasing.winding_induced_emf().get()
        );
        assert_eq!(
            decreasing.magnetic_energy_change().get(),
            -increasing.magnetic_energy_change().get()
        );

        for (sample, sample_interval) in [
            (increasing, increasing_interval),
            (decreasing, decreasing_interval),
        ] {
            let average_current = 0.5 * sample_interval.start_current().get()
                + 0.5 * sample_interval.end_current().get();
            let induced_work = sample.winding_induced_emf().get()
                * (sample_interval.end_time().get() - sample_interval.start_time().get())
                * average_current;
            close(induced_work, -sample.magnetic_energy_change().get());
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
