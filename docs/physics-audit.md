# Physics implementation audit, 2026-12-17

Baseline `7be7992`, before the corrections in [the experiment report](experiments.md).
I traced the design-to-solver and solver-to-report paths and ran
`cargo test --locked --workspace` on Rust 1.97.1. 339 tests passed in 2.95 s
wall time including incremental compilation. Counts include validation of
inputs and I/O. A rating below applies only to the specified reference cases.
File names are relative to `crates/`. The analytical rating means validated
against analytical references. Neither independent field/circuit solver
agreement nor experimental validation was established by this suite.

| Domain | Highest demonstrated fidelity at baseline | Implementation, executed evidence and gaps |
|---|---|---|
| Circuit simulation | Validated against analytical references | `circuit/src/lib.rs` Circuit::solve_dc, faer sparse LU, ideal sources and R, rational two-leg bridge and divider tests. Fixed-temperature Shockley Newton solve checked by scalar bisection. Separate from the hard-wired series loop in `simulation/src/lib.rs`. |
| Transient integration | Validated against analytical references | `circuit/src/transient.rs` LinearRlcCircuit, adaptive step doubling, backward Euler companion models, PWL knots, separate diode path. RC/RL continuous and underdamped RLC refinement tests passed among 108 circuit tests. No topology switching, general DAE or shared multirate driver. |
| Battery | Validated against analytical references for flat OCV only | `simulation/src/lib.rs` advance_battery_polarization, polarization_exponential_matches_closed_form_voltage_and_integrals and Thevenin sag tests. Optional one parallel RC with exact moments at frozen resistance, constant capacity and series R. No OCV(SOC), chemistry, charging or thermal state. |
| Materials | Analytical approximation | `simulation/src/lib.rs` Material::profile, `electromagnetics/src/materials.rs` carrier estimates. Cu 0–200 °C and Al 20–100 °C, tabulated nominal density, constant specific heat, linear wire R around 20 °C. Aluminum coefficient provisional. Source-linked values and conversion tests are not measurements of a specimen. |
| Physical geometry | Validated against analytical references for length and AWG | `geometry/src/lib.rs` Polyline3 (29 tests), `project/src/lib.rs` new_with_geometry/into_parts (38 tests), `simulation/src/lib.rs` awg_12_area_matches_nominal_reference. Polylines replace manual lengths, nominal circular area and lateral surface. No insulation, winding solid or mesh. |
| Electrical conduction | Validated against analytical references for uniform DC | `simulation/src/lib.rs` WireConfig::resistance_at, report_current_density_matches_independent_awg_area_references, `electromagnetics/src/solid_round_conductor.rs` oriented_surface_fields_satisfy_electron_and_energy_identities. Lumped R, average abs(I)/A, ideal carrier density for local drift. No spatial redistribution. |
| Magnetic fields | Validated against analytical references | `electromagnetics/src/lib.rs` exact finite filament superposition, straight-wire, square center, axial loop and ideal solenoid tests. `discharge.rs` feeds sampled currents to routes. CLI two-wire midpoint test passed. No finite-core feedback or general volumetric field solution. |
| Electric fields | Validated against analytical references for local fields | `electromagnetics/src/solid_round_conductor.rs` inside_center_surface_and_outside_match_cylindrical_references. Interior E = ρJ and radial Poynting flux, infinite cylinder only. Exterior E and spatial electrostatics absent. |
| Induction | Validated against analytical references for imposed current | `electromagnetics/src/induction.rs` solenoid_winding_emf_matches_induction_line_integral_and_power_identity and `trajectory.rs` accepted RL samples. Ideal long solenoid, secant dI/dt, one-way sampling. No mutual matrix or secondary response. 81 EM tests across these models. |
| Thermal simulation | Numerical implementation with analytical subcases | `simulation/src/lib.rs` thermal_solution, coupled_wire_heating_and_convection_match_independent_fixed_point and Newton cooling tests. Two uniform nodes, mean power Picard iteration, fixed ambient. Small-convection failure below. No axial transfer, radiation, battery heat capacity or insulation. |
| Mechanical dynamics | Not implemented | No position/velocity, inertia, shaft, torque or work state in SimulationState or circuit transients. Geometry in `geometry/src/lib.rs` is static. |
| Electromechanical coupling | Not implemented | Neither `simulation/src/lib.rs` nor `circuit/src/transient.rs` has back EMF, torque conversion or mechanical feedback. |
| Energy accounting | Numerical implementation with analytical subcases | `simulation/src/lib.rs` EnergyLedger::assess, load and internal heat external, wire Joule heat internal, cumulative residual. `circuit/src/transient.rs` TransientEnergyBalance separates BE damping from physical loss. No integrated field/mechanical ledger. A small residual did not detect the cutoff error. |
| Numerical convergence | Numerical implementation | `simulation/src/lib.rs` smaller_fixed_step_converges_for_one_hour_soc_and_temperature, `circuit/src/transient.rs` adaptive_backward_euler_tracks_rc_reference_and_tightening_tolerance_reduces_error. Fixed discharge step with bisection, bounded polarization scan. No mesh or full-system convergence evidence. |
| Simulation history | Numerical implementation | `simulation/src/lib.rs` run_until, identical_runs_are_bitwise_reproducible, write_csv. In-memory endpoint reports on simulated clock, 3,600 rows in demo. CLI project run repeatability and export tests passed (29 unit and 3 process). No persistent restart. |
| GPU computation | Not implemented | `../prototypes/workbench-ui/src/viewport.rs` wgpu drawing and timing. CPU f64 physical calculations. No science compute dispatch, GPU error, speedup or memory evidence. |

## Reproduced failures and controls

Use `cargo run --locked -q --bin electrocad-sim --` with the following
arguments on the baseline. Send CSV to stdout with `--output -`.

- Default 48 V, 20 Ah example, 3,600 s in 1 s steps gave SOC
  0.9004202176678894, 25.32723361 °C and −2.97606e−8 J residual.
  These are computed results for authored demonstration inputs.
- `--duration-seconds 100 --step-seconds 100 --load-ohm 1 --wire-length-m 10`
  gave 39.972598 A labeled instantaneous. Reconstructing R from 89.973986 °C
  gives 39.575473 A. Both discharge paths used interval temperatures.
- `--duration-seconds 1 --step-seconds 1 --convection-w-m2-k 1e-16`
  lost 0.08429656 J versus −4.89e−14 J residual for h = 0. Subtraction
  of near-unit exponential terms erased temperature rise.
- The hot-wire fixture in `voltage_cutoff_is_localized_inside_a_thermal_step`
  passed at 312.504423 s for a 1,000 s trial, reporting 42 V at a physical
  endpoint of 41.610279 V. Independent quadrature and SciPy DOP853
  gave 93.2374254782 s. A 1 s step still gave 93.47495227 s.
- `--duration-seconds 1000 --step-seconds 1000 --load-ohm 0.5 --cutoff-voltage-v 0 --capacity-ah 0.01`
  evaluated inadmissible post-cutoff temperatures before finding depletion.
  A 1 s step stopped near 0.42843 s.

The geometry-free workbench layout is illustrative. The workbench's
local infinite-cylinder preview and ideal filament probes have distinct
assumptions. Synthetic reports in chart test fixtures and authored startup
values in `demonstration_model` are demonstration data, excluded from
reference evidence. Experiment 1 is the first failed prerequisite.

## Additional baseline controls

- The route-length and circuit checks in `geometry/src/lib.rs`,
  `project/src/lib.rs` and `simulation/src/lib.rs` were also exercised with
  outbound lengths 5 and 13 m (3–4–12 route), 5 m return, Cu AWG 12 at 20 °C,
  48 V, 0.08 Ω internal and 24 Ω load. Outbound resistance rose from
  0.02605347 to 0.06773901 Ω and the starting current fell from 1.98905136
  to 1.98562141 A, matching the series calculation.
- At 3 A, radius 1 mm, resistivity 1.7241e−8 Ω m and 8.5e28 carriers/m³,
  the cylinder gave J = 954930 A/m², E = 0.016464 V/m, electron velocity
  −7.012e−5 m/s and inward power 0.049392 W/m. The ideal long-solenoid
  induction check (1 m, 1000 turns, 1 cm radius, 1 to 4 A over 20 ms)
  gave −0.05921763 V and 0.00296088 J gained. The line-integral discrepancy
  was 4.86e−17 V. Neither check solves a coupled secondary circuit.
- Run the [post-audit cases](experiments.md) for current classifications,
  commands, fixes, comparisons and model limitations.

## Evidence after this cycle

The following updates apply to the tested cases only. Details and commands
are in the [development report](experiments.md). The baseline limitations
still apply outside these cases. No domain has experimental validation.

| Capability | Classification of the new evidence | Measured check and source relative to `crates/` |
|---|---|---|
| Circuit simulation and transient integration | Validated against an independent established solver | Scheduled contacts, RC/RL/RLC, adaptive BE in `circuit/src/transient.rs`, `circuit/tests/switching.rs`. Peak fine RLC disagreements 3.234 mV and 102.75 µA vs ngspice 47. |
| Battery | Validated against analytical references | Affine unloaded voltage, integrated charge and chemical work, `simulation/tests/discharge_reference.rs`. Coupled cutoff within 13.1 ns of SciPy at 0.125 s. |
| Material properties | Analytical approximation | Same nominal profiles. Thermal, surface and core properties in `simulation/src/electrothermal.rs`, `electromagnetics/src/transformer.rs` are explicit assumed inputs. No measured curves. |
| Physical geometry and magnetic fields | Validated against analytical references | `geometry/src/winding.rs`, `electromagnetics/tests/field_grid.rs`. At 128 segments per turn axial errors 2.811e−4 for a ring and 2.150e−4 for a helix. |
| Electric fields and conduction | Validated against analytical references for E and J, independent solver for potential and energy | `circuit/src/sheet.rs`, `circuit/tests/sheet.rs`. At 64², planar E error 0.01205 V/m. Potential within 69.51 µV of scikit-fem 12.0.2. Homogeneous scalar problems only. |
| Electromagnetic induction | Validated against an independent established solver for loaded loop currents | `circuit/src/transient/coupling.rs`, `electromagnetics/tests/coupled_loops.rs`. Peak secondary difference 86.17 µA vs ngspice. Geometry-based self L remains a thin-wire approximation. |
| Thermal simulation | Validated against analytical references | `simulation/tests/thermal_boundary.rs`, `electrothermal_reference.rs`. Analytical heating and equilibrium, continuous ODE check, 30.5 µK transient wire error at 2.5 s steps. |
| Mechanical dynamics and electromechanical coupling | Numerical implementation with analytical work identities and independent ODE integration | `simulation/src/drive.rs`, `simulation/tests/drive_reference.rs`. At 0.5 ms steps peak speed error under 0.001 rad/s vs DOP853. Rigid shaft, forward-only permanent magnet machines. |
| Energy accounting | Validated against analytical references within each boundary | `simulation/src/lib.rs`, `simulation/src/drive.rs`, `circuit/src/transient.rs`. Chain 7.376e−11 J unexplained over 847 J. Discrete damping separate. No single arbitrary composite network. |
| Numerical convergence | Numerical implementation checked against analytical and independent references | `../docs/benchmarks/*_reference.py`. Near quadratic midpoint and smooth spatial convergence, first-order BE, original 1e−12 MNA acceptance after correction. |
| Simulation history | Numerical implementation | `../experiments/run.sh` produced 12 CSVs. 5000 motor and 5000 chain rows with interval and accumulated balances. No shared checkpoint/restart. |
| GPU computation | Not implemented | CPU-only validation. No compute speedup inferred from viewport drawing. |
