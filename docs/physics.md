# Supported physics and model limits

ElectroCAD's current headless vertical slice is a reduced-order battery,
resistive circuit, and lumped wire-thermal model. Its values use SI units and
binary64 arithmetic. It is not SPICE, an electrochemical battery solver, an
electromagnetic field solve, or a spatial thermal analysis. A separate
electromagnetics crate computes filament fields and coaxial loop coupling.
Its field snapshots do not feed back into the discharge solver. The linear
circuit solver supports feedback between coupled inductors.

The [headless experiment report](experiments.md) covers the separate linear
transformer, DC motor and generator on a rigid shaft, and rectangular
planar/annular scalar field models. Those fixtures use independent headless
inputs. The saved discharge project keeps the boundary described below.

## Discharge circuit

The design contains a battery with flat or affine open-circuit voltage, series
internal resistance `R0`, two physical conductors in series, and a resistive
load. Positive current means battery discharge. Without polarization,
`I = U/(R0 + Rload + Rwire1 + Rwire2)` at the wire-temperature sample.
Voltage, current, and power reported for each step are operating observables at
the report endpoint, including wire resistance. Interval integrals use
resistances at the time-average temperatures. V7 linearly interpolates OCV
between user-specified empty and full voltages. See [Experiment 1](experiments.md).

Project V6 optionally enables a single Thevenin polarization `Rp || Cp`
branch in series with `R0`. Its polarization drop begins at zero and follows
`Cp dVp/dt = I - Vp/Rp`; terminal voltage is `U - R0 I - Vp`. For each step,
the engine analytically evolves this state with the sampled total loop
resistance and integrates charge, squared current, and squared polarization
voltage. The branch supports positive discharge only. It has constant nominal
OCV and does not model charging, SOC-dependent OCV, multiple branches,
electrochemical state, cell balancing, aging, or manufacturer curve fitting.
The optional branch's `Rp` and `Cp` are explicit inputs and have no built-in
default or implied provenance.

## Headless circuit-analysis library

The separate electrocad-circuit crate provides linear DC MNA, a fixed-step
backward-Euler linear RLC path with bounded piecewise-linear ideal voltage and
current sources, and an error-controlled backward-Euler path for linear RLC
circuits with constant or bounded PWL sources. The adaptive linear runner uses
step doubling with separate voltage/current tolerances, commits two half-step
samples on acceptance, and stops trials at exact source knots. This local error
estimate is not a global guarantee or general DAE solver. A separate
fixed-temperature Shockley transient path has optional lumped diode series
resistance, fixed-step runners, and the same adaptive constant/PWL runners with
explicit Newton-option variants. It retains separate junction and series-loss
energy terms, and Newton/MNA failures propagate instead of becoming timestep
rejections. Both circuit types retain fixed-step constant-source and
knot-synchronized waveform runners.
LinearRlcCircuit supports scheduled finite-resistance contacts in its
adaptive runner and disjoint mutually coupled inductor pairs. See
[Experiments 4 and 5](experiments.md) for matrix, switch and ledger conventions. PWL source work uses backward-Euler
endpoint power quadrature, which closes each discrete ledger but approximates
continuous work for varying sources. The detailed algorithm and analytical
reference are in [numerical methods](numerical-methods.md#adaptive-linear-backward-euler-stepping).
Initial diode voltage differences must be fixed by ideal
voltage-source or capacitor initial constraints. Per-step energy accounting
separates declared resistor heat, diode junction heat, diode series-resistance
heat, reactive storage change, and backward-Euler numerical dissipation.
Diode capacitance, charge storage, reverse breakdown, temperature dependence,
and electrothermal feedback are not modeled. This is not a general SPICE or
nonlinear DAE solver; the detailed equations and scalar reference checks are in
[numerical methods](numerical-methods.md#fixed-temperature-shockley-backward-euler-transient-slice)
and [adaptive Shockley transients](numerical-methods.md#adaptive-fixed-temperature-shockley-transients).

## Solid round-conductor steady-current preview

`electrocad-electromagnetics::SolidRoundConductor` computes uniform current
density, Ohmic electric field, electron drift, Ampère-law magnetic field, and
interior radial Poynting flux for an infinite round conductor. It requires
caller-supplied material values with a reference temperature, valid range, and
provenance. A fixed-property instance is sampled at its reference temperature.
A table-backed instance assumes a uniform conductor temperature, linearly
interpolates resistivity within the supplied temperature data, and rejects
requests outside both table and source-valid ranges; electron density remains
fixed at its reference value. Positive
conventional current is +Z; electron drift is −Z. External E and Poynting
fields are unspecified without the drive and return path. At the conductor
surface, inward Poynting power per unit length equals Joule heating and
`I²R′`. No thermal state is evolved and the result is not added to the
discharge energy ledger; this remains a steady analytical preview rather than
a finite-conductor or transient Maxwell solve. See
[analytical magnetics](analytical-magnetics.md#solid-round-conductor-steady-current-preview).
The Workbench Results preview applies it locally to the selected report current
and nominal conductor radius. Its reference resistivity stays at 20 °C even
when the separately displayed simulation wire temperature differs; the return
path is omitted and the preview does not change the report or energy ledger.

## Wire temperature

Each conductor is a lumped thermal node with temperature-dependent resistance,
thermal mass, Joule heating, and convection to a fixed ambient. The optional
polarization model supplies exact interval-mean-square current as constant
Joule power to the existing analytic thermal step. Wire resistances use the
resulting average temperatures, iterated with the electrical solve. This is a
within-step sampling approximation; conductor routing is not a spatial
electrical or thermal mesh. The optional electrothermal runner adds ideal end sinks, grey radiation and a
battery heat store. Skin and proximity effects, contact resistance and spatial
temperature variations remain excluded.

## Energy boundary

The ledger includes battery chemical-reservoir decrease, external load energy,
battery internal-resistance heat, optional polarization-resistor heat,
polarization-capacitor stored-energy change when enabled, wire thermal-store
change, and signed wire-to-ambient heat. The polarization capacitor joins the
stored-energy boundary when its branch is enabled. Resistor and load heat leave
the boundary because their thermal stores are not represented. Wire Joule
heating is retained in wire storage or transferred to ambient and is not
counted a second time as an external loss.

The electrothermal system ledger replaces battery resistor losses with
battery heat storage and heat rejected to ambient. The load remains external.

The ledger residual checks arithmetic closure for this declared lumped model.
It does not validate material data, model fidelity, battery electrochemistry,
or spatial physics. The exact step equation and numerical conventions are in
[numerical methods](numerical-methods.md); source-backed material property
limits and provenance are in [material data research](material-data-research.md).
