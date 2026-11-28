# Analytical magnetic field references

The new `electrocad-electromagnetics` crate provides three headless, SI-unit
models returning magnetic flux density **B** in teslas using `f64` arithmetic.
They are analytical preview/reference models; they are not general field
solvers and do not advance in time.

## Models and sign conventions

All frames are right-handed. Current is conventional current, and a negative
current reverses the resulting field.

### Infinite straight wire

The wire lies on the Z axis and carries positive current along +Z. At a
transverse point `(x, y)` metres, with `r = hypot(x, y) > 0`,

```text
B = μ₀ I (-y, x, 0) / (2π r²)
```

Thus at +X, positive current gives +Y field; at +Y it gives −X field. For
nonzero current, the wire-axis point is singular and rejected; zero current
produces zero field at every finite observation point, including the axis. The
wire is infinitely long and filamentary: finite length, end effects, conductor
radius, nearby conductors, and material boundaries are not modeled.

### Circular loop on its axis

A thin loop of radius `R > 0` lies in the XY plane, centered at the origin. The
axial coordinate `z` may be any finite signed distance. Positive current is
counterclockwise viewed from +Z, giving +Z field:

```text
Bz = μ₀ N I R² / (2 (R² + z²)^(3/2))
```

At the center this reduces to `Bz = μ₀ N I / (2R)`. Only on-axis field is
provided; this is not an off-axis or finite-cross-section loop solver.

### Ideal long air-core solenoid

For an ideal tightly wound solenoid aligned with +Z, with total turns `N > 0`
over `length > 0`, the uniform interior result is

```text
Bz = μ₀ N I / length
```

This is an infinite/long-solenoid interior approximation. It does not calculate
the exterior field, finite-length end effects, leakage, winding pitch, or
conductor geometry. Air is approximated as vacuum (`μᵣ = 1`); no magnetic core
or nonlinear constitutive behavior is included.

## Constants, numerical behavior, and validation

`VACUUM_PERMEABILITY_HENRY_PER_METER` uses the 2022 CODATA recommended value
`μ₀ = 1.256 637 061 27(20) × 10⁻⁶ H/m`, relative standard uncertainty
`1.6 × 10⁻¹⁰`. NIST notes this as a recommended value: since the SI revision,
`μ₀` is no longer exactly `4π × 10⁻⁷ H/m`. The source is the [NIST CODATA
2022 constants database](https://physics.nist.gov/cuu/Constants/) and its
[published 2022 adjustment, Table XXXIII](https://physics.nist.gov/cuu/pdf/RevModPhys.97.025002.pdf).
The model equations and idealization limits follow the Biot–Savart and Ampère
law treatments in [MIT OpenCourseWare 8.02, Chapter 9](https://ocw.mit.edu/courses/8-02t-electricity-and-magnetism-spring-2005/4c84733e3977ba42a930a4c0414f70d0_ch9sourc_b_field.pdf).

Every input is a finite typed `Meters` or `Amps` value. Radius, solenoid
length, and turn count must be positive; the wire's transverse radius must be
nonzero. If a required geometric norm cannot be represented, or a nonzero
field magnitude would overflow or underflow even the smallest subnormal `f64`,
the function returns `FieldError` instead of silently returning infinity or
zero. Ordinary finite engineering-scale evaluations use direct formulas;
log-domain fallback is used only for extreme magnitudes.

Reference tests document their assumptions in the test comments. Ordinary
analytic references are checked at `64 × f64::EPSILON` relative tolerance to
cover a few rounding operations in `f64`; extreme-value log/exp fallback checks
use `2 × 10⁻¹³` relative tolerance. These arithmetic tolerances do not imply
physical accuracy better than the CODATA uncertainty or idealized model
assumptions.

The fixed SI reference values are `1.999 999 999 735 935 × 10⁻⁵ T` for a 3 A
wire observed 3 cm away, `5.026 548 245 08 × 10⁻⁴ T` at the center of a 20-turn,
5 cm-radius loop carrying 2 A, and `5.026 548 245 08 × 10⁻³ T` inside a 1000-turn,
0.5 m ideal solenoid carrying 2 A. These values use the stated CODATA μ₀ and
the ideal model equations above.
Tests cover right-hand-rule signs, current reversal, loop-center/on-axis
behavior, solenoid polarity, invalid geometry, and out-of-range fields.
