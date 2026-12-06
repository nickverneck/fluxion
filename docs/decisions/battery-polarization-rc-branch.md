# ADR: Optional one-branch Thevenin battery polarization

## Status

Accepted for the Phase 1 lumped discharge model; implementation complete and
independent review pending.

## Context

The MVP used a flat nominal battery OCV and series internal resistance. That
model could not represent a time-dependent terminal-voltage sag and recovery
without implying an electrochemical cell model. The extension must keep
default project behavior unchanged, provide deterministic SI inputs, and close
the energy ledger.

## Decision

Add one optional, default-off first-order Thevenin `Rp || Cp` polarization
branch in series with `R0`. Positive current is discharge, `Vp >= 0` is a
voltage drop, and `Vp(0) = 0`:

```text
Vterminal = U - R0 I - Vp
Cp dVp/dt = I - Vp/Rp
```

For a step, total resistance is frozen from `R0 + Rload + ΣRwire(Tavg)`.
The RC response and its charge, squared-current, and squared-polarization-
voltage integrals use a closed-form exponential with stable small-step
moments. The wire thermal solver receives `∫I²dt / dt` as constant average
Joule power. It continues to use the existing analytic thermal step and
resistance sampled at time-average conductor temperature; this is a stated
within-step electrothermal approximation.

SOC events use integrated charge. Voltage events test endpoint terminal voltage
and re-solve each candidate duration from the original step state. The energy
ledger adds polarization-resistor heat and signed capacitor stored-energy
change, so the branch balance is
`U∫I = R0∫I² + Rload∫I² + ΣRwire∫I² + ∫Vp²/Rp + Δ(0.5 Cp Vp²)`.

Project V6 writes a required `polarization_branch` field (`null` or
`resistance_ohm`/`capacitance_f`) and model revision 2. Strict V1–V5 DTOs and
their revision-1 identity remain unchanged; they migrate with the branch
disabled. The Workbench shows model settings and limits without editing them;
CSV distinguishes endpoint observables from interval-integrated energy.

## Consequences and limits

The no-branch solver path is preserved. The branch supports one discharge-only
RC mode with flat nominal OCV. Charging/current reversal, SOC-dependent OCV,
multiple branches, manufacturer fitting, battery thermal nodes, and
electrochemistry remain unsupported. The parameters are explicit user inputs,
not inferred cell properties. Exact RC evolution applies only while the total
series resistance is frozen for a step; it does not make wire coupling spatial
or fully implicit.

Reference tests cover exponential endpoint state and moments, event
localization, default-off compatibility, invalid/overflow parameters, energy
closure, CSV semantics, and project migration/persistence. Detailed equations
and assumptions are in [numerical methods](../numerical-methods.md),
[physics scope](../physics.md), and [Project V6](../project-format.md).
