# Physics-first experiment roadmap

Start from the [implementation audit](physics-audit.md) and the
[reproducible experiment results](experiments.md). The product goal is to
trace energy through a physical system over time. The previous
[phase history](roadmap-history.md) records earlier work. Open UI work
is [deferred](backlog.md).

Run each experiment headlessly and validate the prerequisite before
progressing. Existing isolated work on later experiments does not qualify
as an integrated result. Each case must specify physical parameters, initial
and boundary conditions, equations, regime, solver, time series and known
limits. Require automated independent references, refinement, interval
and cumulative energy checks with justified tolerances, measured errors,
runtime and a repeatable command. Report failures and unresolved limits.

| Order | Physical experiment | Evidence needed to advance |
|---|---|---|
| 1 | Battery, two routed or specified AWG conductors and resistor | Validate OCV(SOC), capacity, internal loss, terminal voltage, KVL, both wire drops, current density, SOC and first cutoff. Compare accumulated energies with the OCV integral and a continuous reference. |
| 2 | Electrothermal discharge | Close the temperature → resistance → current → heat loop. Resolve wire mass and specific heat, thermal conductivity, ambient exchange, convection, radiation and battery heat. Check analytic heating/cooling, equilibrium and step refinement. |
| 3 | Geometry-dependent magnetic field | Compute vector B on configurable observation regions from oriented paths, circular loops and windings. Compare Biot–Savart with infinite and finite wire, loop and long-solenoid results including direction and refinement. Inspect computed samples in the existing renderer. |
| 4 | Switched RC, RL and RLC | Validate stiff integration, initial constraints, switch events, charge/discharge, damping and oscillation against closed forms and ngspice where available. Distinguish stored electric/magnetic energy, physical losses and integration damping. |
| 5 | Coupled coils | Validate self and mutual inductance, flux linkage, Faraday/Lenz signs, secondary load feedback and passive inductance matrix. Start with analytical models, then derive coupling from geometry. |
| 6 | Transformer | Check ideal ratios, then equivalent circuit with winding geometry, core, leakage, magnetization, copper loss, supported core losses, temperature and efficiency. Separate ideal, approximate and field predictions. |
| 7 | Battery-driven DC motor | Check torque/back EMF reciprocity, inertia, acceleration, load, friction, thermal feedback, SOC and efficiency against motor equations under load changes. |
| 8 | Battery → wires → controller → motor → shaft → generator → load | Show generator back torque changes motor current and battery depletion. Reconcile shaft work, kinetic storage, thermal storage, dissipation and rejected heat. |
| 9 | Spatial numerical physics | Evaluate existing libraries and established solvers first. Begin in 2D and axisymmetry with electrostatics, conduction, magnetostatics, magnetoquasistatics and heat. Add nonlinear media, eddy currents, skin and proximity effects with appropriate elements and mesh convergence against FEMM, Elmer or equivalent. |

## Current evidence and next priority

The [measured CPU cases](experiments.md) cover the reduced models for
1–8 and a planar/axisymmetric electrostatics and conduction subset of 9.
Keep these as regression gates. The next field experiment is a 2D
magnetostatic material interface with a known solution, independent solver
comparison, magnetic energy and mesh refinement. Spatial thermal diffusion,
magnetoquasistatics, nonlinear materials and conductor current redistribution
remain open. Longer-term work includes common project persistence, state
restart, multirate error control and measured calibration. The examples
do not establish arbitrary assembly or experimental accuracy.

## Shared requirements

- Derive lengths, cross sections, volume, surfaces, paths and thermal
  interfaces from the authoritative design. Add insulation, winding/core
  geometry, chemistry and material profiles as their experiments require.
  Preserve ranges, sources and assumptions with results.
- Keep the simulation clock independent of rendering. Introduce adaptive
  integration, events, DAE and stiff solvers, multirate coupling, convergence
  diagnostics, checkpoints and deterministic replay against the cases above.
- Track chemical, electric, magnetic, kinetic and thermal stores as they
  become active. Verify input minus output minus storage change at every
  interval. Quantify any artificial dissipation separately.
- Defer GPU work until CPU accuracy is established. On RTX 3080 compare
  matched CPU and wgpu or CUDA workloads for field sampling, sweeps, sparse
  solves, assembly and thermal computation. Include transfer cost, execution
  time, peak memory, numerical error, energy residual and size scaling.
- Each task must enable a named experiment and measurable physical check.
  Preserve the workbench. Defer polish, new frameworks and nonessential
  interaction changes. Correct misleading model labels only when needed for
  accurate inspection of a specific experiment.
