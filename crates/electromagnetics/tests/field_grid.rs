//! Experiment 3. Independent vacuum filament references for the same paths
//! and observation grids used by time-dependent quasistatic sampling.
//! Prescribed currents exclude circuit feedback, return leads and core effects.

use std::f64::consts::{PI, TAU};

use electrocad_electromagnetics::{
    grid::observation_grid, polyline_current_field, sample_polyline_current_field,
    sample_quasistatic_magnetic_field_frames, FieldError,
    VACUUM_PERMEABILITY_HENRY_PER_METER as MU,
};
use electrocad_geometry::{
    winding::{circular_loop, helical_coil},
    Point3, Polyline3,
};
use electrocad_units::{Amps, Meters, Seconds};

fn m(value: f64) -> Meters {
    Meters::new(value).unwrap()
}

fn a(value: f64) -> Amps {
    Amps::new(value).unwrap()
}

fn axis(z: f64) -> Point3 {
    Point3::from_meters(0.0, 0.0, z).unwrap()
}

#[test]
fn wire_grid_matches_finite_distance_law_and_long_wire_limit() {
    // Midplane of a straight segment from −h to +h along Z. At x>0,
    // B_y = μ₀I/(2πx) h/√(h²+x²). Y reverses when I reverses.
    let probes = observation_grid(axis(0.0), [m(0.125); 3], [5, 1, 1]).unwrap();
    let times = [Seconds::ZERO, Seconds::new(1.0).unwrap()];
    let currents = [a(3.0), a(-3.0)];
    for h in [1.0, 1e4] {
        let path = Polyline3::new([axis(-h), axis(h)]).unwrap();
        let frames =
            sample_quasistatic_magnetic_field_frames(&[(&path, &currents)], &times, &probes)
                .unwrap();
        let mut max_finite = 0.0_f64;
        let mut max_infinite = 0.0_f64;
        for (frame, current) in frames.iter().zip(currents) {
            assert_eq!(
                frame.samples[0].field,
                Err(FieldError::ObservationOnWireSegment)
            );
            for sample in &frame.samples[1..] {
                let x = sample.observation.x().get();
                let b = sample.field.unwrap();
                let infinite = MU * current.get() / (TAU * x);
                let finite = infinite * h / h.hypot(x);
                // Axis-aligned cross products give exact transverse zeros.
                assert_eq!([b.x.get(), b.z.get()], [0.0, 0.0]);
                max_finite = max_finite.max((b.y.get() / finite - 1.0).abs());
                max_infinite = max_infinite.max((b.y.get() / infinite - 1.0).abs());
            }
        }
        println!(
            "wire h={h} m, max relative error finite={max_finite:e} infinite={max_infinite:e}"
        );
        // 1e−13 allows binary64 vector normalization and evaluation roundoff.
        assert!(max_finite < 1e-13);
        if h == 1e4 {
            // Finite-end deficit ≤ x²/(2h²), plus the same roundoff margin.
            assert!(max_infinite <= 0.5_f64.powi(2) / (2.0 * h * h) + 1e-13);
        }
    }
}

fn assert_second_order(errors: &[f64]) {
    // Inscribed chords perturb a smooth path by O(Δθ²) away from a
    // filament. Allow 5% on the ideal fourfold reduction for higher orders.
    for pair in errors.windows(2) {
        assert!((3.8..4.2).contains(&(pair[0] / pair[1])), "{errors:?}");
    }
}

#[test]
fn loop_grid_converges_to_axial_field_on_both_sides_of_the_loop() {
    let radius = 0.1;
    let probes = observation_grid(axis(-0.2), [m(radius); 3], [1, 1, 5]).unwrap();
    let errors = [16, 32, 64, 128].map(|n| {
        let path = circular_loop(axis(0.0), m(radius), n).unwrap();
        let mut max_error = 0.0_f64;
        for sample in sample_polyline_current_field(&path, &probes, a(3.0)) {
            let z = sample.observation.z().get();
            let b = sample.field.unwrap();
            let expected = MU * 3.0 * radius.powi(2) / (2.0 * radius.hypot(z).powi(3));
            // CCW current has positive axial B. Symmetry cancels X,Y even
            // for a regular polygon. Allow 1e−13 relative for roundoff.
            assert!(b.x.get().hypot(b.y.get()) < 1e-13 * expected);
            if z == 0.0 {
                // Exact center field of an inscribed polygon from n segments.
                let half_angle = PI / n as f64;
                let polygon = expected * half_angle.tan() / half_angle;
                assert!((b.z.get() / polygon - 1.0).abs() < 1e-13);
            }
            max_error = max_error.max((b.z.get() / expected - 1.0).abs());
        }
        println!("loop segments={n}, max relative Bz error={max_error:e}");
        max_error
    });
    assert_second_order(&errors);
    // Leading relative error ≤ 2π²/(3n²) on the axis. Allow 8/n²
    // including higher orders at the finest resolution.
    assert!(errors[3] < 8.0 / 128.0_f64.powi(2));
}

// For an open helix r=(R cos θ,R sin θ,p θ/2π), the axial component of
// dℓ × (observer−r) is R² dθ. Integrating exactly from 0 to 2πN gives
// this Bz. A finite open helix can have nonzero transverse components.
fn helix_bz(z: f64, radius: f64, pitch: f64, length: f64, current: f64) -> f64 {
    let projection = |d: f64| d / radius.hypot(d);
    MU * current / (2.0 * pitch) * (projection(z) + projection(length - z))
}

#[test]
fn finite_helix_refines_to_exact_axial_component_inside_and_beyond_the_ends() {
    let (radius, pitch, turns) = (0.02, 0.002, 20);
    let probes = observation_grid(axis(-0.02), [m(0.02); 3], [1, 1, 5]).unwrap();
    let errors = [16, 32, 64, 128].map(|n| {
        let path = helical_coil(axis(0.0), m(radius), m(pitch), turns, n).unwrap();
        let mut max_error = 0.0_f64;
        for sample in sample_polyline_current_field(&path, &probes, a(-3.0)) {
            let expected = helix_bz(
                sample.observation.z().get(),
                radius,
                pitch,
                pitch * turns as f64,
                -3.0,
            );
            max_error = max_error.max((sample.field.unwrap().z.get() / expected - 1.0).abs());
        }
        println!("helix segments/turn={n}, max relative Bz error={max_error:e}");
        max_error
    });
    assert_second_order(&errors);
    // At 128 chords/turn the radial sagitta/R ≤ π²/(2·128²).
    // Allow twice that scale for field sensitivity at these axial points.
    assert!(errors[3] < (PI / 128.0).powi(2));
}

#[test]
fn long_helix_center_approaches_ideal_solenoid_from_below() {
    let (radius, pitch, turns) = (0.01, 0.002, 400);
    let length = pitch * turns as f64;
    let center = axis(length / 2.0);
    let path = helical_coil(axis(0.0), m(radius), m(pitch), turns, 64).unwrap();
    let actual = polyline_current_field(&path, center, a(3.0))
        .unwrap()
        .z
        .get();
    let finite = helix_bz(length / 2.0, radius, pitch, length, 3.0);
    let ideal = MU * 3.0 * turns as f64 / length;
    let deficit = 1.0 - actual / ideal;
    println!(
        "long helix Bz={actual:e} T, ideal deficit={deficit:e}, relative finite error={:e}",
        actual / finite - 1.0
    );
    // For length/radius=80, center end correction is 1−1/√(1+(2R/ℓ)²).
    // Allow 1% of that deficit for chord error (64 segments/turn put
    // the maximum fractional radius perturbation below 0.0013).
    assert!(deficit > 0.0);
    assert!((actual - finite).abs() < 0.01 * (ideal - finite));
}
