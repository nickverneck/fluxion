//! Typed SI values used at ElectroCAD's model boundaries.
//!
//! The wrappers intentionally do not implement dimensional algebra. Solvers
//! must spell out conversions and formulas, keeping their units reviewable.

use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuantityError {
    quantity: &'static str,
    value: f64,
}

impl QuantityError {
    pub fn quantity(self) -> &'static str {
        self.quantity
    }

    pub fn value(self) -> f64 {
        self.value
    }
}

impl fmt::Display for QuantityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} must be finite, got {}", self.quantity, self.value)
    }
}

impl std::error::Error for QuantityError {}

macro_rules! si_quantity {
    ($name:ident, $unit:literal) => {
        #[doc = concat!("A typed SI value in ", $unit, ".")]
        #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
        pub struct $name(f64);

        impl $name {
            pub const ZERO: Self = Self(0.0);

            /// Creates a value after rejecting NaN and infinities.
            pub fn new(value: f64) -> Result<Self, QuantityError> {
                if value.is_finite() {
                    Ok(Self(value))
                } else {
                    Err(QuantityError {
                        quantity: stringify!($name),
                        value,
                    })
                }
            }

            /// Returns the scalar in SI units.
            pub const fn get(self) -> f64 {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{} {}", self.0, $unit)
            }
        }
    };
}

si_quantity!(Seconds, "s");
si_quantity!(Volts, "V");
si_quantity!(Amps, "A");
si_quantity!(AmpsPerSecond, "A/s");
si_quantity!(Ohms, "Ω");
si_quantity!(Farads, "F");
si_quantity!(Henries, "H");
si_quantity!(FaradsPerMeter, "F/m");
si_quantity!(SiemensPerMeter, "S/m");
si_quantity!(Webers, "Wb");
si_quantity!(KilogramSquareMeters, "kg·m²");
si_quantity!(NewtonMeters, "N·m");
si_quantity!(NewtonMetersPerAmp, "N·m/A");
si_quantity!(NewtonMeterSecondsPerRadian, "N·m·s/rad");
si_quantity!(RadiansPerSecond, "rad/s");
si_quantity!(RadiansPerSecondSquared, "rad/s²");
si_quantity!(Watts, "W");
si_quantity!(Teslas, "T");
si_quantity!(Joules, "J");
si_quantity!(Celsius, "°C");
si_quantity!(Kelvins, "K");
si_quantity!(Meters, "m");
si_quantity!(SquareMeters, "m²");
si_quantity!(Kilograms, "kg");
si_quantity!(AmpHours, "A·h");
si_quantity!(JoulesPerKelvin, "J/K");
si_quantity!(JoulesPerKilogramKelvin, "J/(kg·K)");
si_quantity!(WattsPerKelvin, "W/K");
si_quantity!(WattsPerMeterKelvin, "W/(m·K)");
si_quantity!(WattsPerSquareMeterKelvin, "W/(m²·K)");
si_quantity!(OhmMeters, "Ω·m");
si_quantity!(PerCubicMeter, "m⁻³");
si_quantity!(AmpsPerSquareMeter, "A/m²");
si_quantity!(MetersPerSecond, "m/s");
si_quantity!(VoltsPerMeter, "V/m");
si_quantity!(WattsPerSquareMeter, "W/m²");
si_quantity!(WattsPerMeter, "W/m");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_preserve_units_and_reject_non_finite_values() {
        let voltage = Volts::new(48.0).unwrap();
        assert_eq!(voltage.get(), 48.0);
        let current_slope = AmpsPerSecond::new(-0.5).unwrap();
        assert_eq!(current_slope.get(), -0.5);
        let capacitance = Farads::new(1.0e-6).unwrap();
        assert_eq!(capacitance.get(), 1.0e-6);
        let inductance = Henries::new(1.0e-3).unwrap();
        assert_eq!(inductance.get(), 1.0e-3);
        let magnetic_flux_density = Teslas::new(2.5e-4).unwrap();
        assert_eq!(magnetic_flux_density.get(), 2.5e-4);
        assert_eq!(OhmMeters::new(1.68e-8).unwrap().get(), 1.68e-8);
        assert_eq!(PerCubicMeter::new(8.5e28).unwrap().get(), 8.5e28);
        assert_eq!(Kelvins::new(300.0).unwrap().get(), 300.0);
        assert!(Kelvins::new(f64::NEG_INFINITY).is_err());
        assert!(Amps::new(f64::NAN).is_err());
        assert!(AmpsPerSecond::new(f64::INFINITY).is_err());
        assert_ne!(Seconds::new(1.0).unwrap().to_string(), voltage.to_string());
    }
}
