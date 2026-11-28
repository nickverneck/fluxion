//! Headless analytical magnetic-field models for idealized current sources.
//!
//! These functions return magnetic flux density **B** in teslas. They are
//! closed-form reference and preview models, not finite-geometry or material
//! solvers. See [`docs/analytical-magnetics.md`](../../../docs/analytical-magnetics.md)
//! for assumptions, references, numerical tolerances, and limits.

use core::f64::consts::TAU;
use core::fmt;

use electrocad_units::{Amps, Meters, Teslas};

/// 2022 CODATA recommended vacuum permeability in H/m (equivalently N/A²).
///
/// NIST reports `1.256 637 061 27(20) × 10⁻⁶` with relative standard
/// uncertainty `1.6 × 10⁻¹⁰`. This is a measured/recommended value, not the
/// formerly exact `4π × 10⁻⁷` value. See the NIST source in the module docs.
pub const VACUUM_PERMEABILITY_HENRY_PER_METER: f64 = 1.256_637_061_27e-6;

/// Magnetic flux density vector in SI teslas, expressed in a right-handed XYZ
/// frame. Positive current signs follow the model-specific axis documented on
/// each field function.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MagneticField {
    pub x: Teslas,
    pub y: Teslas,
    pub z: Teslas,
}

impl MagneticField {
    /// Returns the components in XYZ order, each in teslas.
    pub const fn components(self) -> [Teslas; 3] {
        [self.x, self.y, self.z]
    }
}

/// Invalid source geometry or a field value outside the representable f64
/// range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldError {
    /// The observation point lies on the singular axis of a nonzero-current
    /// ideal line wire.
    ObservationOnWireAxis,
    /// A loop radius must be strictly positive.
    InvalidLoopRadius,
    /// A solenoid length must be strictly positive.
    InvalidSolenoidLength,
    /// The requested ideal coil must contain at least one turn.
    ZeroTurns,
    /// The norm of finite coordinates cannot be represented as an f64.
    GeometryOutOfRange(&'static str),
    /// A nonzero model result is outside the normal/subnormal f64 range.
    /// Returning an error avoids silently substituting zero/infinity.
    FieldOutOfRange(&'static str),
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ObservationOnWireAxis => {
                f.write_str("the nonzero-current infinite-wire field is singular on its axis")
            }
            Self::InvalidLoopRadius => f.write_str("loop radius must be positive"),
            Self::InvalidSolenoidLength => f.write_str("solenoid length must be positive"),
            Self::ZeroTurns => f.write_str("coil turn count must be positive"),
            Self::GeometryOutOfRange(model) => {
                write!(f, "derived geometry for {model} is outside f64 range")
            }
            Self::FieldOutOfRange(model) => {
                write!(f, "magnetic field for {model} is outside f64 range")
            }
        }
    }
}

impl std::error::Error for FieldError {}

/// Magnetic flux density from an ideal, infinitely long wire parallel to +Z.
///
/// `x` and `y` are the observation point's transverse coordinates in metres,
/// measured from the wire. `current` is signed: positive means conventional
/// current along +Z, negative along −Z. For positive current, the field is
/// azimuthal by the right-hand rule, `B = μ₀ I (-y, x, 0) / (2π r²)`.
///
/// The model excludes wire radius, finite length/end effects, nearby conductors,
/// and magnetic materials. For nonzero current, the point on the wire axis is
/// singular and rejected. Zero current produces zero field at every finite
/// observation point, including the axis.
pub fn infinite_straight_wire_field(
    x: Meters,
    y: Meters,
    current: Amps,
) -> Result<MagneticField, FieldError> {
    let x = x.get();
    let y = y.get();
    let current = current.get();
    if current == 0.0 {
        return Ok(MagneticField::default());
    }

    let radius = x.hypot(y);
    if radius == 0.0 {
        return Err(FieldError::ObservationOnWireAxis);
    }
    if !radius.is_finite() {
        return Err(FieldError::GeometryOutOfRange("infinite straight wire"));
    }
    let bx = wire_component(current, y, radius, -1.0)?;
    let by = wire_component(current, x, radius, 1.0)?;
    Ok(MagneticField {
        x: checked_teslas(bx, "infinite straight wire")?,
        y: checked_teslas(by, "infinite straight wire")?,
        z: Teslas::ZERO,
    })
}

fn wire_component(
    current: f64,
    transverse_coordinate: f64,
    radius: f64,
    orientation: f64,
) -> Result<f64, FieldError> {
    if transverse_coordinate == 0.0 {
        return Ok(0.0);
    }

    let normalized_coordinate = transverse_coordinate / radius;
    let direct = (VACUUM_PERMEABILITY_HENRY_PER_METER / TAU)
        * (current / radius)
        * normalized_coordinate
        * orientation;
    if direct.is_finite() && direct != 0.0 {
        return Ok(direct);
    }

    // Log-domain fallback handles extreme finite inputs without intermediate
    // overflow or underflow. Normal engineering-scale values use the direct
    // expression above to retain ordinary floating-point accuracy.
    let log_magnitude = (VACUUM_PERMEABILITY_HENRY_PER_METER / TAU).ln()
        + current.abs().ln()
        + transverse_coordinate.abs().ln()
        - 2.0 * radius.ln();
    let sign = current.signum() * transverse_coordinate.signum() * orientation;
    value_from_log(sign, log_magnitude, "infinite straight wire")
}

/// Magnetic flux density on the symmetry axis of a thin circular loop in the
/// XY plane, centered at the origin. The axis coordinate may be positive,
/// negative, or zero; `z = 0` includes the loop-center result.
///
/// Positive current is counterclockwise when viewed from +Z, producing +Z
/// field on the axis. The signed result is
/// `Bz = μ₀ N I R² / (2 (R² + z²)^(3/2))`.
///
/// This is a filamentary loop in vacuum/air, with no wire cross-section,
/// magnetic core, nearby sources, or off-axis field. `turns` is a positive
/// integer. The model assumes steady current and does not include retardation.
pub fn circular_loop_axis_field(
    radius: Meters,
    axial_position: Meters,
    turns: u32,
    current: Amps,
) -> Result<MagneticField, FieldError> {
    let radius = radius.get();
    let z = axial_position.get();
    let current = current.get();
    if radius <= 0.0 {
        return Err(FieldError::InvalidLoopRadius);
    }
    if turns == 0 {
        return Err(FieldError::ZeroTurns);
    }

    let distance = radius.hypot(z);
    if !distance.is_finite() {
        return Err(FieldError::GeometryOutOfRange("circular loop"));
    }
    if current == 0.0 {
        return Ok(MagneticField::default());
    }

    let normalized_radius = radius / distance;
    let direct = (0.5 * VACUUM_PERMEABILITY_HENRY_PER_METER * f64::from(turns))
        * (current / distance)
        * normalized_radius
        * normalized_radius;
    let field = if direct.is_finite() && direct != 0.0 {
        direct
    } else {
        let log_magnitude =
            VACUUM_PERMEABILITY_HENRY_PER_METER.ln() + f64::from(turns).ln() + current.abs().ln()
                - 2.0_f64.ln()
                + 2.0 * radius.ln()
                - 3.0 * distance.ln();
        value_from_log(current.signum(), log_magnitude, "circular loop")?
    };

    Ok(MagneticField {
        z: checked_teslas(field, "circular loop")?,
        ..MagneticField::default()
    })
}

/// Approximate uniform interior field of an ideal, infinitely long, tightly
/// wound air-core solenoid whose axis is +Z.
///
/// `length` is in metres and `turns` is the total positive integer turn count.
/// For positive current, field points +Z; negative current reverses it. The
/// ideal interior result is `Bz = μ₀ N I / length`.
///
/// This returns the ideal interior field only. It does not model the exterior
/// field, finite-length end effects, winding pitch, leakage, conductor geometry,
/// or magnetic cores. The approximation assumes steady current; air is treated
/// as vacuum (`μᵣ = 1`).
pub fn ideal_long_air_core_solenoid_field(
    length: Meters,
    turns: u32,
    current: Amps,
) -> Result<MagneticField, FieldError> {
    let length = length.get();
    let current = current.get();
    if length <= 0.0 {
        return Err(FieldError::InvalidSolenoidLength);
    }
    if turns == 0 {
        return Err(FieldError::ZeroTurns);
    }
    if current == 0.0 {
        return Ok(MagneticField::default());
    }

    let direct = (VACUUM_PERMEABILITY_HENRY_PER_METER * f64::from(turns)) * (current / length);
    let field = if direct.is_finite() && direct != 0.0 {
        direct
    } else {
        let log_magnitude =
            VACUUM_PERMEABILITY_HENRY_PER_METER.ln() + f64::from(turns).ln() + current.abs().ln()
                - length.ln();
        value_from_log(current.signum(), log_magnitude, "ideal long solenoid")?
    };

    Ok(MagneticField {
        z: checked_teslas(field, "ideal long solenoid")?,
        ..MagneticField::default()
    })
}

fn value_from_log(sign: f64, log_magnitude: f64, model: &'static str) -> Result<f64, FieldError> {
    let min_subnormal = f64::from_bits(1);
    if !log_magnitude.is_finite()
        || log_magnitude > f64::MAX.ln()
        || log_magnitude < min_subnormal.ln()
    {
        return Err(FieldError::FieldOutOfRange(model));
    }
    let value = sign * log_magnitude.exp();
    if value.is_finite() && value != 0.0 {
        Ok(value)
    } else {
        Err(FieldError::FieldOutOfRange(model))
    }
}

fn checked_teslas(value: f64, model: &'static str) -> Result<Teslas, FieldError> {
    Teslas::new(value).map_err(|_| FieldError::FieldOutOfRange(model))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(value: f64) -> Meters {
        Meters::new(value).unwrap()
    }

    fn a(value: f64) -> Amps {
        Amps::new(value).unwrap()
    }

    fn assert_close(actual: f64, expected: f64) {
        let tolerance = 64.0 * f64::EPSILON * expected.abs().max(f64::MIN_POSITIVE);
        assert!(
            (actual - expected).abs() <= tolerance,
            "actual={actual:.17e}, expected={expected:.17e}, tolerance={tolerance:.3e}"
        );
    }

    #[test]
    fn straight_wire_matches_reference_magnitude_and_right_hand_rule() {
        // Ampere-law reference: at 3 cm from an ideal 3 A infinite wire,
        // |B| = μ0 I/(2πr). Tolerance is 64 f64 eps to cover operation-order
        // rounding; CODATA μ0 itself has 1.6e-10 relative standard uncertainty.
        let expected = 1.999_999_999_735_935e-5;
        let on_positive_x = infinite_straight_wire_field(m(0.03), m(0.0), a(3.0)).unwrap();
        assert_eq!(on_positive_x.x, Teslas::ZERO);
        assert_close(on_positive_x.y.get(), expected);
        assert_eq!(on_positive_x.z, Teslas::ZERO);

        let on_positive_y = infinite_straight_wire_field(m(0.0), m(0.03), a(3.0)).unwrap();
        assert_close(on_positive_y.x.get(), -expected);
        assert_eq!(on_positive_y.y, Teslas::ZERO);

        let reversed = infinite_straight_wire_field(m(0.03), m(0.0), a(-3.0)).unwrap();
        assert_close(reversed.y.get(), -expected);
        let opposite_position = infinite_straight_wire_field(m(-0.03), m(0.0), a(3.0)).unwrap();
        assert_close(opposite_position.y.get(), -expected);

        // At an arbitrary transverse point, the field remains tangent to a
        // circle centered on the wire and has magnitude μ0 I/(2πr).
        let x = 0.03;
        let y = 0.04;
        let radius = 0.05;
        let diagonal = infinite_straight_wire_field(m(x), m(y), a(2.0)).unwrap();
        let diagonal_magnitude =
            VACUUM_PERMEABILITY_HENRY_PER_METER * 2.0 / (2.0 * core::f64::consts::PI * radius);
        assert_close(diagonal.x.get(), -diagonal_magnitude * y / radius);
        assert_close(diagonal.y.get(), diagonal_magnitude * x / radius);
        assert_close(x * diagonal.x.get() + y * diagonal.y.get(), 0.0);
    }

    #[test]
    fn circular_loop_axis_includes_center_and_reverses_with_current() {
        // Biot-Savart reference at the center: Bz = μ0 N I/(2R).
        let radius = 0.05;
        let turns = 20;
        let current = 2.0;
        let center_expected = 5.026_548_245_08e-4;
        let center = circular_loop_axis_field(m(radius), m(0.0), turns, a(current)).unwrap();
        assert_close(center.z.get(), center_expected);
        assert_eq!(center.x, Teslas::ZERO);
        assert_eq!(center.y, Teslas::ZERO);

        // At z=R the ratio to the center field is 1/(2√2).
        let one_radius = circular_loop_axis_field(m(radius), m(radius), turns, a(current)).unwrap();
        assert_close(one_radius.z.get(), center_expected / (2.0 * 2.0_f64.sqrt()));
        let reversed = circular_loop_axis_field(m(radius), m(0.0), turns, a(-current)).unwrap();
        assert_close(reversed.z.get(), -center_expected);
    }

    #[test]
    fn ideal_solenoid_matches_ampere_law_and_signed_axis() {
        // Ampere-law reference: B = μ0 (N/L) I for an ideal long solenoid.
        let expected = 5.026_548_245_08e-3;
        let field = ideal_long_air_core_solenoid_field(m(0.5), 1_000, a(2.0)).unwrap();
        assert_close(field.z.get(), expected);
        assert_eq!(field.x, Teslas::ZERO);
        assert_eq!(field.y, Teslas::ZERO);

        let reversed = ideal_long_air_core_solenoid_field(m(0.5), 1_000, a(-2.0)).unwrap();
        assert_close(reversed.z.get(), -expected);
    }

    #[test]
    fn zero_current_is_zero_for_each_model() {
        assert_eq!(
            infinite_straight_wire_field(m(1.0), m(-2.0), a(0.0)).unwrap(),
            MagneticField::default()
        );
        assert_eq!(
            infinite_straight_wire_field(m(0.0), m(0.0), a(0.0)).unwrap(),
            MagneticField::default()
        );
        assert_eq!(
            circular_loop_axis_field(m(0.2), m(0.0), 4, a(0.0)).unwrap(),
            MagneticField::default()
        );
        assert_eq!(
            ideal_long_air_core_solenoid_field(m(1.0), 4, a(0.0)).unwrap(),
            MagneticField::default()
        );
    }

    #[test]
    fn invalid_geometry_and_turn_counts_are_rejected() {
        assert_eq!(
            infinite_straight_wire_field(m(0.0), m(0.0), a(1.0)),
            Err(FieldError::ObservationOnWireAxis)
        );
        assert_eq!(
            circular_loop_axis_field(m(0.0), m(0.0), 1, a(1.0)),
            Err(FieldError::InvalidLoopRadius)
        );
        assert_eq!(
            circular_loop_axis_field(m(-1.0), m(0.0), 1, a(1.0)),
            Err(FieldError::InvalidLoopRadius)
        );
        assert_eq!(
            ideal_long_air_core_solenoid_field(m(0.0), 1, a(1.0)),
            Err(FieldError::InvalidSolenoidLength)
        );
        assert_eq!(
            ideal_long_air_core_solenoid_field(m(1.0), 0, a(1.0)),
            Err(FieldError::ZeroTurns)
        );
        assert_eq!(
            circular_loop_axis_field(m(1.0), m(0.0), 0, a(1.0)),
            Err(FieldError::ZeroTurns)
        );
        assert!(Meters::new(f64::INFINITY).is_err());
        assert!(Amps::new(f64::NAN).is_err());
    }

    #[test]
    fn unrepresentable_field_outputs_are_reported() {
        let huge_current = a(f64::MAX);
        let tiny_length = m(f64::MIN_POSITIVE);
        assert_eq!(
            ideal_long_air_core_solenoid_field(tiny_length, 1, huge_current),
            Err(FieldError::FieldOutOfRange("ideal long solenoid"))
        );
        assert_eq!(
            circular_loop_axis_field(tiny_length, m(0.0), 1, huge_current),
            Err(FieldError::FieldOutOfRange("circular loop"))
        );
        assert_eq!(
            infinite_straight_wire_field(tiny_length, m(0.0), huge_current),
            Err(FieldError::FieldOutOfRange("infinite straight wire"))
        );
        assert_eq!(
            infinite_straight_wire_field(m(f64::MAX), m(f64::MAX), a(1.0)),
            Err(FieldError::GeometryOutOfRange("infinite straight wire"))
        );
    }

    #[test]
    fn log_domain_fallback_preserves_representable_extreme_fields() {
        // These inputs are finite, and their final fields fit in f64, but the
        // direct current/distance intermediate overflows. The fallback uses
        // logs, so allow 2e-13 relative error for its log/exp rounding.
        let current = 1.0e308;
        let wire_expected = (VACUUM_PERMEABILITY_HENRY_PER_METER / TAU) * current / 0.01;
        let wire = infinite_straight_wire_field(m(0.01), m(0.0), a(current)).unwrap();
        assert!((wire.y.get() - wire_expected).abs() / wire_expected < 2.0e-13);

        let loop_expected = 0.5 * VACUUM_PERMEABILITY_HENRY_PER_METER * current / 0.01;
        let loop_field = circular_loop_axis_field(m(0.01), m(0.0), 1, a(current)).unwrap();
        assert!((loop_field.z.get() - loop_expected).abs() / loop_expected < 2.0e-13);

        let solenoid_expected = VACUUM_PERMEABILITY_HENRY_PER_METER * current / 0.01;
        let solenoid = ideal_long_air_core_solenoid_field(m(0.01), 1, a(current)).unwrap();
        assert!((solenoid.z.get() - solenoid_expected).abs() / solenoid_expected < 2.0e-13);
    }
}
