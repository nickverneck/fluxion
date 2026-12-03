//! Readable metric labels for lengths already measured and stored in SI meters.
//!
//! This is presentation-only formatting. It does not convert or round values in
//! the project, geometry, simulation, or renderer models.

struct ScaledLength {
    value: f64,
    unit: &'static str,
    scientific_meters: bool,
}

/// Formats a measured length with up to six significant digits. An
/// approximation marker appears when decimal formatting changes the scaled
/// `f64` value beyond a small floating-point tolerance. Invalid negative or
/// non-finite lengths are rejected.
pub(crate) fn format_approximate_metric_length(meters: f64) -> Option<String> {
    let scaled = scale_length(meters)?;
    if meters == 0.0 {
        return Some("0 m".to_owned());
    }

    let value = if scaled.scientific_meters {
        format_significant(meters)
    } else {
        format_significant(scaled.value)
    };
    let displayed_value = value.parse::<f64>().ok()?;
    // Ignore the few ULPs introduced by decimal formatting/parsing; six-digit
    // display rounding is materially larger than this representation noise.
    let rounding_tolerance = scaled.value.abs() * f64::EPSILON * 8.0;
    let approximate = if (displayed_value - scaled.value).abs() <= rounding_tolerance {
        ""
    } else {
        "≈"
    };
    Some(format!("{approximate}{value} {}", scaled.unit))
}

/// Formats a selected metric ruler distance with up to three decimals.
///
/// Ruler lengths are chosen from a discrete set of readable distances, so the
/// label does not add an approximation marker. Invalid negative or non-finite
/// lengths are rejected instead of becoming `NaN` or `inf` labels.
pub(crate) fn format_metric_reference_length(meters: f64) -> Option<String> {
    let scaled = scale_length(meters)?;
    if meters == 0.0 {
        return Some("0 m".to_owned());
    }
    let (value, unit) = if scaled.scientific_meters {
        (format_scientific(scaled.value, 2), scaled.unit)
    } else {
        (format_reference_value(scaled.value), scaled.unit)
    };
    Some(format!("{value} {unit}"))
}

fn scale_length(meters: f64) -> Option<ScaledLength> {
    if !meters.is_finite() || meters < 0.0 {
        return None;
    }

    let magnitude = meters;
    let (scale, unit) = if magnitude >= 1_000.0 {
        (1_000.0, "km")
    } else if magnitude >= 1.0 {
        (1.0, "m")
    } else if magnitude >= 0.01 {
        (0.01, "cm")
    } else if magnitude >= 0.001 {
        (0.001, "mm")
    } else if magnitude >= 1.0e-6 {
        (1.0e-6, "µm")
    } else if magnitude >= 1.0e-9 {
        (1.0e-9, "nm")
    } else {
        return Some(ScaledLength {
            value: magnitude,
            unit: "m",
            scientific_meters: true,
        });
    };

    let value = magnitude / scale;
    value.is_finite().then_some(ScaledLength {
        value,
        unit,
        scientific_meters: false,
    })
}

fn format_significant(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }

    let exponent = value.log10().floor() as i32;
    let mut display = if !(-4..6).contains(&exponent) {
        format_scientific(value, 5)
    } else {
        let fractional_digits = (5 - exponent).max(0) as usize;
        format!("{value:.fractional_digits$}")
    };
    trim_fraction(&mut display);
    display
}

fn format_reference_value(value: f64) -> String {
    if !(1.0e-3..1.0e6).contains(&value) {
        return format_scientific(value, 2);
    }

    let rounded = value.round();
    if (value - rounded).abs() <= value.abs().max(1.0) * 1.0e-10 {
        return format!("{rounded:.0}");
    }

    let mut display = format!("{value:.3}");
    trim_fraction(&mut display);
    display
}

fn format_scientific(value: f64, fractional_digits: usize) -> String {
    let mut display = format!("{value:.fractional_digits$e}");
    if let Some((mantissa, exponent)) = display.split_once('e') {
        let mut mantissa = mantissa.to_owned();
        trim_fraction(&mut mantissa);
        display = format!("{mantissa}e{exponent}");
    }
    display
}

fn trim_fraction(display: &mut String) {
    if !display.contains('.') {
        return;
    }
    while display.ends_with('0') {
        display.pop();
    }
    if display.ends_with('.') {
        display.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::{format_approximate_metric_length, format_metric_reference_length};

    #[test]
    fn measurement_labels_use_metric_units_and_mark_material_rounding() {
        assert_eq!(
            format_approximate_metric_length(13.0).as_deref(),
            Some("13 m")
        );
        assert_eq!(
            format_approximate_metric_length(17.0).as_deref(),
            Some("17 m")
        );
        assert_eq!(
            format_approximate_metric_length(5.162_277_660_168_379).as_deref(),
            Some("≈5.16228 m")
        );
    }

    #[test]
    fn small_lengths_use_readable_metric_prefixes() {
        assert_eq!(
            format_approximate_metric_length(0.2).as_deref(),
            Some("20 cm")
        );
        assert_eq!(
            format_approximate_metric_length(0.005).as_deref(),
            Some("5 mm")
        );
        assert_eq!(
            format_approximate_metric_length(1.2e-6).as_deref(),
            Some("1.2 µm")
        );
        assert_eq!(
            format_approximate_metric_length(1.0e-7).as_deref(),
            Some("100 nm")
        );
        assert_eq!(
            format_approximate_metric_length(1.0e-10).as_deref(),
            Some("1e-10 m")
        );
    }

    #[test]
    fn large_lengths_remain_readable_or_scientific() {
        assert_eq!(
            format_approximate_metric_length(1_000.0).as_deref(),
            Some("1 km")
        );
        assert_eq!(
            format_approximate_metric_length(1.0e6).as_deref(),
            Some("1000 km")
        );
        assert_eq!(
            format_approximate_metric_length(1.0e300).as_deref(),
            Some("1e297 km")
        );
    }

    #[test]
    fn subnormal_lengths_keep_scientific_precision_without_a_false_rounding_marker() {
        let smallest_positive = f64::from_bits(1);
        assert_eq!(
            format_approximate_metric_length(smallest_positive).as_deref(),
            Some("4.94066e-324 m")
        );
    }

    #[test]
    fn invalid_lengths_are_not_formatted_as_measurements() {
        assert_eq!(format_approximate_metric_length(-1.0), None);
        assert_eq!(format_approximate_metric_length(f64::NAN), None);
        assert_eq!(format_approximate_metric_length(f64::INFINITY), None);
        assert_eq!(format_metric_reference_length(-1.0), None);
        assert_eq!(format_metric_reference_length(f64::NAN), None);
        assert_eq!(format_metric_reference_length(f64::INFINITY), None);
        assert_eq!(format_metric_reference_length(f64::NEG_INFINITY), None);
    }

    #[test]
    fn metric_reference_labels_keep_compact_precision() {
        assert_eq!(format_metric_reference_length(1.0).as_deref(), Some("1 m"));
        assert_eq!(format_metric_reference_length(0.0).as_deref(), Some("0 m"));
        assert_eq!(
            format_metric_reference_length(0.2).as_deref(),
            Some("20 cm")
        );
        assert_eq!(
            format_metric_reference_length(0.005).as_deref(),
            Some("5 mm")
        );
        assert_eq!(
            format_metric_reference_length(1.2e-6).as_deref(),
            Some("1.2 µm")
        );
        assert_eq!(
            format_metric_reference_length(1.0e-7).as_deref(),
            Some("100 nm")
        );
        assert_eq!(
            format_metric_reference_length(1.0e300).as_deref(),
            Some("1e297 km")
        );
    }
}
