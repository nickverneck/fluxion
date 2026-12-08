# Analytical magnetic field references

The new `electrocad-electromagnetics` crate provides five headless, SI-unit
models returning magnetic flux density **B** in teslas using `f64` arithmetic.
They are analytical preview/reference models; they are not general field
solvers. Separate APIs can evaluate caller-supplied current samples as
quasistatic field frames and map the two-conductor lumped discharge reports
onto caller-supplied routes. Neither solves transient electromagnetics.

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

### Finite straight current segment

`finite_straight_segment_field` accepts typed XYZ `Meters` for the segment
start, segment end, and observation point, plus a typed `Amps` current. Positive
conventional current flows from start to end. The segment is an ideal
zero-radius filament in vacuum. It contributes to the magnetic field of a
current path and can be summed with other segment contributions; the API does
not require or imply that a single segment is a closed circuit. It does not
model conductor cross-section, material properties, current distribution,
nearby conductors, time-varying retardation, or field visualization.

For segment length `L`, direction unit vector `u`, and observation offset
decomposed into axial coordinate `s` and perpendicular vector `rho`, define
`z1 = -s`, `z2 = L-s`, `r1 = sqrt(|rho|² + z1²)`, and
`r2 = sqrt(|rho|² + z2²)`. Integrating the Biot–Savart law along the finite
segment gives

```text
B = μ₀ I/(4π) (u × rho)/|rho|² * (z2/r2 - z1/r1).
```

This finite-line integral follows the Biot–Savart law in [OpenStax University
Physics, The Biot–Savart Law](https://openstax.org/books/university-physics-volume-2/pages/12-1-the-biot-savart-law)
and the straight-wire evaluation in the [Oregon State finite-wire derivation](https://books.physics.oregonstate.edu/GSF/wire.html).
For positive current along +Z, an observation point on +X has +Y field by the
right-hand rule. Reversing current reverses the vector. A zero-length segment
is rejected. For nonzero current, points on the ideal segment (including
endpoints) are singular and rejected; points on the supporting line beyond
either endpoint have zero segment contribution. Zero current returns zero
after segment geometry is validated.

The routine uses `f64` SI coordinates and computes vector offsets, projections,
perpendicular distance, endpoint distances, and field direction from an
arbitrary 3D segment. It rejects non-finite derived geometry or unrepresentable
field magnitudes. For an observer beyond an endpoint, it evaluates the angular
factor with a rationalized, scaled form of the direction-cosine difference to
reduce cancellation. As with every filament model, accuracy degrades
arbitrarily close to the zero-radius conductor; the function does not
approximate the finite-radius field inside or near a real conductor.

### Ordered polyline current contribution

`polyline_current_field` consumes the geometry crate's ordered `Polyline3`
and a typed observation `Point3`. Positive conventional current flows from
the first vertex to the last. The function sums the finite-segment
Biot–Savart contribution for each adjacent vertex pair using deterministic
`f64` arithmetic with compensated component accumulation. Reversing the
vertex order reverses the field.

This function does not require a closed path, infer electrical terminals, or
add a return conductor. To represent a complete loop, callers must supply and
sum all current-carrying path contributions. The path remains an ideal
zero-radius filament in vacuum with prescribed steady current. It has no
finite conductor radius, material or current-distribution model, skin or
proximity effects, retardation, or field visualization. An observation on
any nonzero-current segment is singular and rejected. If a segment field or
the accumulated vector cannot be represented, the function returns an error
instead of exposing an infinite or NaN field.

The analytic reference test uses a square loop of half-side `a`: each of its
four finite straight sides contributes
`μ₀ I (2a) / (4π a sqrt(a² + a²))` at the center, in +Z for counterclockwise
current. The test sums this independent closed-form value and allows
`64 × f64::EPSILON` relative error for the finite-segment and accumulation
rounding. Other tests compare ordered polyline evaluation with explicit
segment superposition, reverse the vertex order, reject a point on a segment,
and reject a sum whose components exceed the representable `f64` range.

### Ordered polyline field sampling

`sample_polyline_current_field` evaluates the same ordered polyline
contribution for each supplied observation point. Its result has one
`MagneticFieldSample` per input point in stable input order. Each sample
retains its observation point and a `Result<MagneticField, FieldError>`; a
singular or out-of-range sample is reported at that point without being
skipped, replaced, or preventing later observations from being evaluated. An
empty observation slice produces an empty result.

This is an API for sampling the existing steady-current filament model, not a
new physical approximation. Its work is O(number of observation points ×
number of path segments); it does not add a spatial acceleration structure,
parallel reduction, terminal inference, path closure, or return conductor.
Every point retains the polyline model's vacuum, zero-radius, and prescribed
current limits. Tests compare batch entries to scalar calls in input order,
check current reversal and translation/proper-rotation covariance, retain a
singular or unrepresentable sample beside valid neighboring samples, and check
the independent square-loop center result
`Bz = sqrt(2) μ0 I/(πa)` for half-side `a`. The 64 `f64` epsilon relative
tolerance covers formula and summation rounding at ordinary reference scales;
it does not imply physical accuracy beyond the stated model assumptions.

### Ordered multi-polyline field sampling

`sample_polyline_contributions_field` accepts an ordered list of
`(&Polyline3, Amps)` contributions and an ordered list of observation points.
Every path carries its own explicit orientation: positive conventional current
follows its vertex order and negative current reverses it. The sampler
evaluates paths serially in source order for each observation and uses
compensated checked `f64` accumulation for the field components. Results
retain input observation order and contain one `MagneticFieldSample` per point.
A singular or unrepresentable contribution reports the first `FieldError` at
that observation in source order; it does not prevent later observation points
from being evaluated. Every path result and ordered partial sum is checked in
`f64`, so an unrepresentable intermediate sum returns an error even if later
opposite sources could mathematically cancel it. With no sources, each
observation receives zero field. With no observations, the result is empty.

The operation is O(number of observations × total source segments). It adds no
spatial acceleration, parallel reduction, path joining, inferred closure, or
return conductor. Each contribution remains an ideal zero-radius filament in
vacuum with prescribed steady current. Finite conductor cross-section,
material response, current redistribution, skin/proximity effects, and
time-varying retardation are not modeled. This API is a field superposition
operation; it does not establish that the supplied open paths form a physical
closed circuit.

Project geometry does not specify terminal attachments or signed route current
directions. `sample_discharge_magnetic_field_frames` bridges a discharge
`RunSummary` to two caller-supplied routes and requires each route direction
to be supplied explicitly with `StoredRouteCurrentDirection`; it does not
consume project attachments. The separate
`infer_discharge_route_current_directions` helper accepts normalized symbolic
attachments for the fixed discharge model. It returns directions only when
all four route endpoints and all four battery/load terminals are attached
exactly once, with one battery terminal and one load terminal on each route.
On the BatteryPositive route conventional current flows from that battery
endpoint to the load endpoint; on the BatteryNegative route it flows from the
load endpoint to the battery endpoint. LoadA/LoadB are passive and do not
assign polarity. The helper is independent of project IDs and geometry and
does not verify physical contact, route closure, or arbitrary netlist
connectivity. In the Workbench, saved attachment IDs are normalized into this
headless API; complete declared attachments provide default directions, and
manual selections override them. Incomplete or unsupported topology keeps
direction selection manual. The adapter applies the same reported series-
current value to each route and does not validate that route endpoints form a
physically connected circuit.

Tests split a counterclockwise square into two open paths and compare their
superposition to both a single closed polyline and the independent center
formula. They also verify path-reversal/current-sign equivalence,
equal-and-opposite cancellation, stable input order, per-observation singular
and out-of-range errors, aggregate overflow reporting, and empty inputs. The
64 `f64` epsilon relative tolerance is for ordinary-scale formula and
accumulation rounding, not physical model uncertainty.

### Quasistatic magnetic-field frames

`sample_quasistatic_magnetic_field_frames` accepts an ordered list of
`(&Polyline3, &[Amps])` contributions, a shared ordered `&[Seconds]`, and an
ordered list of observation points. Each source's current slice must contain
one sample per time. The function rejects negative or non-increasing times and
trajectory-length mismatches before evaluating any fields. It returns one
`MagneticFieldFrame` per time, retaining the time and one
`MagneticFieldSample` per observation in input order. Singular or
unrepresentable fields remain local to their frame and observation.

Each frame treats its supplied currents as steady and reuses the ideal
zero-radius filament model in vacuum. This is a sequence of independent
magnetostatic snapshots; the API does not interpolate between samples, solve
Faraday induction, model retardation or radiation, or infer current signs from
project-route roles. Changing snapshots do not establish a transient
electromagnetic solution or its energy balance. Empty time input returns no
frames; with no sources, every observation in every frame has zero field.

Tests preserve time and observation order, verify zero/positive/negative
current behavior, linear field scaling, reversed-path equivalence, and keep
singular/out-of-range errors local across frames. Invalid chronology and
current-sample dimensions are rejected before sampling.

### Solid round-conductor steady-current preview

`SolidRoundConductor` models an infinite homogeneous circular conductor with
uniform axial current density. The radial-distance API uses +Z through the
origin; the world-space API accepts a `RoundConductorAxis` with an SI `Point3`
origin and normalized dimensionless direction. Its radius and observation
distance use `Meters`; current is signed conventional `Amps`. The caller must
provide `RoundConductorProperties` with positive free-electron number density
in m⁻³, a reference temperature and source-valid temperature range, plus
nonempty provenance. The fixed-property constructor takes positive `OhmMeters`
resistivity at that reference condition; `sample()` evaluates there. The
table-backed constructor derives reference resistivity from caller-supplied
`TemperatureResistivityTable` data, and `sample_at_temperature()` uses the
requested temperature.

A resistivity table needs at least two positive `(temperature, resistivity)`
points with strictly increasing temperatures. Its endpoints must lie inside
the declared source-valid range and cover the reference temperature. Between
knots, resistivity is linearly interpolated in kelvins; exact knots return the
supplied value. Samples outside either the table bounds or source-valid range
fail rather than extrapolate. A fixed-property instance rejects
temperature-aware samples away from its reference temperature. Each sample
assumes a uniform conductor temperature. Free-electron number density remains
fixed at the reference condition in both paths; this API does not evolve
temperature or derive carrier density from it.

`sample_along_axis` and `sample_along_axis_at_temperature` compute the
perpendicular distance from a world-space observation `p` to an infinite axis
with origin `o` and normalized direction `u`:

```text
r = ||(p − o) × u||.
```

Positive current follows `u`; returned `Jz`, `Ez`, electron drift, `Bθ`, and
radial Poynting flux remain local cylindrical scalar components rather than
world-space vectors. `Bθ` uses the right-handed local basis. The axis constructor
normalizes finite nonzero directions and rejects a direction if scaling cannot
preserve its supplied component ratio. The distance calculation uses
power-of-two scaling of the represented direction and offset, and compensated
differences of products. If scaling loses an offset component or leaves a
product ambiguous, it retries in SI coordinates; if the perpendicular distance still
cannot be resolved or represented, it returns an error instead of substituting
an on-axis zero. This preserves exact on-axis points while resolving
representable near-axis distances.
Changing an axis orientation does not model a finite routed wire: ends, bends,
other conductors, return-path fields, external E/energy flow, and thermal
feedback remain outside this model.

`sample_along_axis_with_vectors` and its temperature-aware counterpart return
both the same local cylindrical scalar sample and typed world-XYZ vectors.
For unit axis direction `u`, outward radial unit vector `eᵣ`, and the
right-handed azimuthal vector `eθ = u × eᵣ`, the conversion is
`J = Jz u`, `E = Ez u`, `ve = ve,z u`, `B = Bθ eθ`, and `S = Sr eᵣ`.
The radial basis comes from the same compensated offset cross product used for
the distance, avoiding a second projection that could erase a small radial
offset beside a large axial displacement. On the axis, the basis is
undefined, so the API returns zero B and S vectors without assigning a radial
direction; axial J, E, and drift retain their direction. Outside the
conductor, J, E, drift, and S remain `None` where the external model is
unspecified, while B remains defined. A vector component that underflows or
cannot be represented returns a range error rather than a silent zero.
The vector path also rejects an extreme radial basis when normalization would
erase a nonzero basis component; this can reject a distance-resolvable sample
even when zero current would make B and S zero. The scalar sampling API remains
available when only the distance is representable.

For radius `a`, observation radius `0 ≤ r`, resistivity `ρ(T)` used at sample
temperature `T`, reference electron density `nₑ,ref`, and signed current `I`,
the returned cylindrical components follow

```text
inside (r ≤ a):  Jz = I/(πa²),  Ez = ρ(T)Jz,  ve,z = −Jz/(nₑ,ref e)
                 Bθ = μ₀ I r/(2πa²),  Sr = −Ez Bθ/μ₀
outside (r > a): Bθ = μ₀ I/(2πr)
at r = 0:        Bθ = 0, Sr = 0
```

For `sample()`, positive current flows along +Z; for the world-space methods it
follows the supplied axis direction `u`. Electron drift points opposite the
chosen current direction, and positive `Bθ` follows the right-hand local
cylindrical basis. `radial_poynting_flux` is a signed outward
component, so its conductor-side value is negative (inward) for either current
polarity. At `r=a`, the API returns the conductor-side values. Outside,
current density and electron drift are not reported, and external `Ez` and
Poynting flux are `None`; their values depend on the omitted source and return
path. `Bθ` is defined on both sides by Ampère's law.

The model returns whole-conductor Joule heating per unit length. At the surface,
its flux identity is independently checked:

```text
-2πa Sr(a) = ρI²/(πa²) = I²R′,  where R′ = ρ/(πa²).
```

The reference fixture uses synthetic caller-supplied values `a=0.05 m`,
`I=±10 A`, `ρ=1.68e-8 Ω·m`, `nₑ=8.5e28 m⁻³`, and `Tref=293.15 K`; these values
exercise the formulas and do not assert a copper material database. Tests cover
the center, interior, surface, exterior, B continuity, electron-drift sign,
current reversal, zero current, surface Poynting/Joule identity, invalid
metadata, out-of-range derived states, and a scaled-arithmetic drift case with
widely separated factors. The `2e-14` relative tolerance bounds arithmetic for
these exact fixtures; it does not represent material or finite-geometry
uncertainty. A separate synthetic linear-resistivity table checks knots,
interpolation, range rejection, and the surface power identity at more than one
temperature; it is a numerical fixture, not experimental material data.
World-space-axis tests compare +Z, translated, and properly rotated samples
against the same local radial references at the same `2e-14` arithmetic
tolerance. A one-ULP near-axis fixture and an exactly collinear arbitrary-axis
fixture validate distance resolution and exact zero. Invalid directions,
offset/radial overflow, and subnormal cross products that remain ambiguous
after the SI retry return errors; representable lost transverse components are
recovered by that retry. The arithmetic bound does not describe material or
geometry uncertainty.
World-vector tests check +Z and translated +X signs, centerline zero B/S without
a radial direction, surface and exterior option behavior, current reversal,
the compensated near-axis frame, and range errors when a nonzero vector
component would underflow. The temperature-aware vector entry point is also
compared with the bounded resistivity table result.

This is a steady local analytical preview. It does not solve a closed drive or
return path, external E or energy flow, finite-length end effects, nonuniform
current, skin/proximity effects, thermal feedback, or transient Maxwell
equations. Drift speeds at or above `c` are rejected as outside the model.

The Workbench Results panel may apply this model to the selected retained
report's current magnitude and the selected wire's nominal AWG radius. It
defines the local +Z axis along conventional current and samples the conductor
surface. The simulation's post-step wire temperature is shown separately but
is not used: the electromagnetic profile supplies resistivity only at 20 °C.
The displayed `Bθ` is the selected conductor's self-field; the other conductor
and return-path contribution is omitted. External E and Poynting flux remain
unspecified. These local values are not the full routed-circuit field and do
not alter the simulation result or energy ledger.

### Lumped-discharge route field frames

`sample_discharge_magnetic_field_frames` accepts a two-conductor discharge
`RunSummary`, the caller's outbound and return `Polyline3` routes, an explicit
stored-vertex current direction for each route, and observation points. It
returns one field frame per completed report, including a localized final
cutoff report. Frame timestamps are the report endpoint times. The current
associated with each endpoint is the report's step operating value, computed
using its time-average conductor temperatures; this adapter treats that value
as steady for the field snapshot. It does not interpolate between reports or
invent a zero-time current sample.

The two routes receive the same series-current value with the caller-selected
orientation. `AlongVertices` means positive conventional current follows the
stored point order; `AgainstVertices` reverses it. No terminal connectivity,
route closure, or sign is inferred or validated. The existing
`sample_quasistatic_magnetic_field_frames` function performs the actual field
calculation, preserving its ordered per-observation errors and ideal
zero-radius filament/vacuum assumptions. This is postprocessing, not a
transient Maxwell solve. It does not calculate magnetic energy, Faraday
induction, retardation, radiation, or energy transfer and must not be treated
as a system energy ledger.

Tests connect a real two-step discharge trajectory to route frames and compare
the center field of two separated length-2 m segments with the independent
finite-segment Biot–Savart midpoint equation. The synthetic geometry uses
`x=±0.05 m`, equal series current, and explicitly opposed vertex directions,
so their center contributions add along +Y. The test's `256 ε` relative
tolerance covers formula and implementation rounding only. Separate cases
check zero current, empty report history, and preservation of a localized
state-of-charge cutoff time.

### Magnetic-field CSV export

`write_magnetic_field_frames_csv` writes a stable long-form table with header:

```csv
frame_index,time_s,observation_index,x_m,y_m,z_m,b_x_t,b_y_t,b_z_t,status,error_code
```

Frame and observation indices start at zero and follow the input order. Times,
coordinates, and field components use SI seconds, metres, and teslas. Numeric
values use shortest round-trip decimal formatting, so parsing a successful
value as `f64` recovers the same binary value. A successful sample has
`status=ok` and an empty `error_code`. A failed point remains in the table
with its coordinates, blank B components, `status=error`, and a stable error
code: `observation_on_wire_axis`, `observation_on_wire_segment`,
`invalid_segment_length`, `invalid_loop_radius`, `invalid_solenoid_length`,
`zero_turns`, `geometry_out_of_range`, or `field_out_of_range`. The code does
not include the model-name detail attached to geometry/field range errors.
A frame with no observations emits an `empty_frame` row containing its frame
index and time; an empty frame slice emits only the header. `Write` failures
are returned to the caller. Export preserves results and does not perform
additional field evaluation or change the steady/quasistatic assumptions.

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

### Faraday induction from a linear solenoid-current interval

`ideal_long_air_core_solenoid_induction_sample` takes an explicitly bounded
interval `[t₀,t₁]` with endpoint currents `I₀` and `I₁`. The current is assumed
linear over the whole interval, so the reported derivative is `(I₁−I₀)/(t₁−t₀)`
for that segment; no derivative is inferred across a piecewise-linear knot.
The returned `Bz` is the ideal interior field at `t₁`, while the induced
azimuthal electric field is constant over the interval for its constant slope.
The axis is +Z and positive azimuth follows the right-hand rule.

With turn density `n=N/L`, solenoid radius `R`, and observation radius `r`,
Faraday's law applied to the changing uniform interior flux gives

```text
Eφ(r) = −(μ₀ n/2) r (dI/dt)          for 0 ≤ r ≤ R
Eφ(r) = −(μ₀ n/2) (R²/r) (dI/dt)    for r > R
```

At the center, `Eφ=0`; the two expressions are continuous at `r=R`. The ideal
exterior magnetic field is set to zero, but the interior flux remains enclosed
by exterior circular paths and induces nonzero `Eφ`. Tests compare
`2πrEφ = −dΦ/dt` independently for interior, surface, and exterior paths and
check current-ramp reversal, zero slope, turn/slope scaling, and representable
range errors. The induced-field equations follow the circular-loop application
of Faraday's law in [MIT OpenCourseWare 8.02, Chapter 10](https://ocw.mit.edu/courses/8-02-physics-ii-electricity-and-magnetism-spring-2007/ce1720fd4b21def8c2189ff4779f27f7_cha10faraday_law.pdf#page=10).
The model excludes finite-end effects, propagation delay,
winding and core effects, eddy currents, back-reaction on the circuit, and a
full Maxwell solution.

### Ideal long-solenoid inductance, energy, and winding EMF

`ideal_long_air_core_solenoid_energy_sample` uses the same explicitly bounded
linear-current interval and ideal geometry as the induction API. For total
turns `N`, length `ell`, radius `R`, and endpoint currents `I₀` and `I₁`, it
returns typed SI inductance, endpoint magnetic energies, signed energy change,
and winding-induced EMF:

```text
L = μ₀ N² π R² / ell
W₀ = ½ L I₀²                 W₁ = ½ L I₁²
ΔW = W₁ − W₀ = ½ L (I₁−I₀)(I₁+I₀)
EMF_winding = −L dI/dt
```

The energy change uses the factored expression directly instead of subtracting
the rounded endpoint energy values. Intermediate products are scaled in binary
when direct evaluation would overflow, underflow, or pass through a subnormal
value; its winding EMF is computed directly from `L (I₁−I₀)/(t₁−t₀)`, so an
unrepresentable intermediate current slope does not prevent a representable
EMF result. A nonzero output that cannot be represented is returned as
`FieldError::FieldOutOfRange`. The winding EMF is the Faraday/Lenz line
integral around all turns and has the opposite sign to the passive-sign
terminal voltage `+L dI/dt` of an ideal inductor.

The inductance expression follows [MIT OpenCourseWare 8.02, Chapter 11,
Example 11.2](https://ocw.mit.edu/courses/8-02t-electricity-and-magnetism-spring-2005/5039d9b38e0e96be41771c5455731e34_chap11inductance.pdf#page=6).
The stored-energy expression and field-energy density follow its [Example
11.5 and Section 11.3](https://ocw.mit.edu/courses/8-02t-electricity-and-magnetism-spring-2005/5039d9b38e0e96be41771c5455731e34_chap11inductance.pdf#page=11).
The API is an ideal long-solenoid estimate with uniform interior `B`, zero
exterior `B`, air treated as vacuum, and no end effects, leakage, winding
geometry, core, losses, or propagation. It is a component-level diagnostic;
it does not update the simulation energy ledger. If a lumped circuit inductor
already owns this magnetic storage, do not account for this value again.

Tests compare the inductance against independently evaluated flux linkage and
compare `½LI²` against the field-volume integral `∫B²/(2μ₀)dV`. They compare
the winding EMF against `N·2πR·Eφ(R)` from the induction API and check the
linear-interval identity `∫EMF·I dt = −ΔW` for increasing, decreasing, and
polarity-crossing ramps. Ordinary analytic references use the documented
`2×10⁻¹⁴` relative arithmetic tolerance; subnormal-factor and extreme-range
cases exercise scaled binary arithmetic and explicit errors. These checks
validate the formulas and implementation arithmetic, not finite-solenoid
accuracy.

### Sampling an ideal solenoid over a current trajectory

`sample_ideal_long_air_core_solenoid_trajectory` accepts at least two
`SolenoidCurrentPoint` values, each with a typed SI time and signed current.
Times must be nonnegative and strictly increasing. A trajectory with `n`
points produces `n−1` ordered frames, one for each adjacent pair. Each pair
is treated as its own linear-current interval; induction and energy errors
remain local to their interval and independent from each other.

This is an adapter over caller-supplied states, not a circuit solver. For a
backward-Euler transient, include the declared initial current explicitly at
`t=0` if the solver report contains only advanced samples. The resulting
`ΔI/Δt` is a secant slope between accepted states under piecewise-linear
interpolation, not the continuous circuit derivative. A slope is never
inferred across a knot. The helper does not feed its winding EMF back into the
circuit and does not update a circuit or system energy ledger; the inductor
that generated the samples remains the owner of its stored magnetic energy.

The RL integration test takes a genuine fixed-step backward-Euler `L1`
trajectory, uses the same inductance for the ideal solenoid, and checks the
surface Faraday integral plus per-interval stored-energy change against the
circuit's reported inductor energy change. This validates data mapping and
sign conventions for the shared ideal inductance; it does not validate
continuous-time error, finite-solenoid effects, or electromagnetic
back-reaction.

## Constants, numerical behavior, and validation

`VACUUM_PERMEABILITY_HENRY_PER_METER` uses the 2022 CODATA recommended value
`μ₀ = 1.256 637 061 27(20) × 10⁻⁶ H/m`, relative standard uncertainty
`1.6 × 10⁻¹⁰`. NIST notes this as a recommended value: since the SI revision,
`μ₀` is no longer exactly `4π × 10⁻⁷ H/m`. The source is the [NIST CODATA
2022 constants database](https://physics.nist.gov/cuu/Constants/) and its
[published 2022 adjustment, Table XXXIII](https://physics.nist.gov/cuu/pdf/RevModPhys.97.025002.pdf).
The model equations and idealization limits follow the Biot–Savart and Ampère
law treatments in [MIT OpenCourseWare 8.02, Chapter 9](https://ocw.mit.edu/courses/8-02t-electricity-and-magnetism-spring-2005/4c84733e3977ba42a930a4c0414f70d0_ch9sourc_b_field.pdf).

Scalar geometric and current inputs use finite typed `Meters` or `Amps` values.
The world-space round-conductor API takes a `Point3` for its axis origin and
observation, plus a finite dimensionless direction `[f64; 3]`. Radius, solenoid
length, and turn count must be positive; the wire's transverse radius must be
nonzero. If a required geometric norm cannot be represented, or a nonzero
field magnitude would overflow or underflow even the smallest subnormal `f64`,
the function returns `FieldError` instead of silently returning infinity or
zero. Ordinary finite evaluations for the steady wire, segment, loop, and
static-solenoid models use direct formulas, with log-domain fallback for
extreme magnitudes. The current-interval induction path uses direct quotient
arithmetic when representable, tries a scaled quotient if `I₁−I₀` overflows,
and uses log-domain fallback if either quotient overflows or underflows.
Nonzero induced `Eφ` is evaluated in the log domain to preserve representable
results across extreme scales; a `10³⁰⁸`-scale reference is checked at
`2×10⁻¹³` relative tolerance.

Reference tests document their assumptions in the test comments. The finite
segment midpoint test uses
`B = μ₀ I L / (4π r sqrt(r² + (L/2)²))`; a 10,000 km segment is compared with
the infinite-wire model at the same transverse point, along with translation
and proper-rotation covariance checks. Ordinary
analytic references are checked at `64 × f64::EPSILON` relative tolerance to
cover a few rounding operations in `f64`; extreme-value log/exp fallback checks
use `2 × 10⁻¹³` relative tolerance. These arithmetic tolerances do not imply
physical accuracy better than the CODATA uncertainty or idealized model
assumptions.

The fixed SI reference values are `1.999 999 999 735 935 × 10⁻⁵ T` for a 3 A
wire observed 3 cm away, `5.026 548 245 08 × 10⁻⁴ T` at the center of a 20-turn,
5 cm-radius loop carrying 2 A, and `5.026 548 245 08 × 10⁻³ T` inside a 1000-turn,
0.5 m ideal solenoid carrying 2 A. These values use the stated CODATA μ₀ and
the ideal model equations above. Tests cover right-hand-rule signs, current
reversal, finite-segment perpendicular-midpoint and long-wire behavior,
translation/rotation covariance, collinear-axis and singular-segment cases,
loop-center/on-axis behavior, solenoid polarity, invalid geometry, and
out-of-range fields.
