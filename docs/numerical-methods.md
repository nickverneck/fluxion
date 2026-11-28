# Numerical methods and validation plan

## Rules

- Solver time is simulation time, not frame time. Use `f64` in physics and SI internally.
- Every solver step has an explicit duration, event policy, error/termination status, and model-fidelity metadata.
- Begin with a simple method that can be checked analytically. Add adaptivity or implicit methods when stability or error studies demonstrate a need.
- Numerical tolerances must be stated per observable/problem; do not report a single global “accuracy” number.
- For every energy term, specify the sampled state and integration rule. The reported residual must use consistent quadrature and the same model boundary.

## Phase 1 lumped circuit/thermal slice

The first model is not a general DAE solver. It has an algebraic, linear resistive network at each sample and lumped thermal states for two physical wire instances. A Thevenin battery with internal resistance, two series conductors, and a resistor load provides a transparent reference circuit.

For the MVP network, current is solved at a thermal sample as:

`I = Voc / (R_battery + R_wire_1(T_1) + R_wire_2(T_2) + R_load)`

with all terms positive under discharge. Terminal voltage is `Voc - I R_battery`; each wire drop is `I R_wire`. This relation is a simplified battery plus resistive loop only. It does not model capacitive/inductive transients, electrochemistry, or a generic SPICE netlist.

In `StepReport`, `time` and `conductor_temperatures` are end-of-step values. `conductor_average_temperatures` are the time-average thermal samples used to evaluate wire resistance, current, voltage drops, and conductor power for that step. CSV exports both temperature samples and uses round-trip-safe decimal formatting for `f64` fields.

Wire resistance is evaluated as `R20 = rho20 * L / A` followed by `R(T) = R20 * (1 + alpha_R * (T - 20 °C))`. Here `alpha_R` is an effective wire-resistance coefficient, not a volume-resistivity coefficient. The geometry is calculated from the nominal room-temperature AWG dimensions and is held fixed; no separate thermal-expansion geometry correction is applied. Each material profile identifies `rho20`, `alpha_R`, reference temperature, temperature range, provenance, and assumptions. Reject out-of-range use; do not silently extend a linear coefficient. Copper IACS is bounded to 0–200 °C by current policy, and Aluminum 1350 EC H1x is bounded to 20–100 °C by the cited coefficient source. The current API accepts AWG 0–40 and converts it once to cross-sectional area in SI; direct metric-area input is future work.

Thermal balance for each wire is `C_th dT/dt = I²R(T) - hA_s(T - T_ambient)` for the initial convection-only model. Radiation, conduction to contacts, skin/proximity effects, and distributed temperature are excluded and clearly labeled. The chosen integrator must be stable for the declared timestep. Compare fixed-step convergence and/or a closed-form Newton-cooling reference; do not claim adaptive error control unless actually implemented.

Battery SOC update under positive discharge is `SOC_next = SOC - I*dt/(3600*capacity_Ah)`, bounded to physical limits. A constant-voltage / nominal-energy model is an explicit simplification; report how stored chemical energy is defined. Cutoff is an event, not a post-step display clamp. Detect a crossing and return the event time/state without integrating past the cutoff.

## Energy accounting

Use a documented per-step balance. At minimum distinguish:

- battery modeled stored-energy decrease;
- internal-resistance heat;
- load electrical energy output/dissipation;
- wire Joule heat added to wire thermal state;
- heat leaving to ambient;
- change in wire thermal stored energy;
- signed residual.

Do not count wire Joule heat as both external loss and retained thermal energy. The load is a system output boundary if chosen as “useful output”; otherwise it is a dissipative sink. State the chosen boundary in report metadata. Integrate each contribution with a consistent method (for example midpoint values when using midpoint/implicit thermal state, or a stated first-order method for an Euler reference). The one-step ledger and whole-run residual need regression tests.

## Methods to investigate by phase

| Need | Candidate method | Gate for adoption |
|---|---|---|
| reference ODE test | Forward Euler | Only a low-order baseline, with timestep convergence documented |
| simple smooth thermal dynamics | midpoint / RK methods | Compare to analytic cooling and energy residual |
| stiff lumped thermal or larger RC circuit | backward Euler / trapezoidal | Demonstrate stability and convergence; document numerical damping |
| generic transient circuit | MNA + nonlinear Newton solve; implicit capacitor/inductor companion models | Test KCL/KVL, RC/RL/RLC against analytic and trusted SPICE references |
| eventful switching | root/event localization and discontinuity-aware stepping | Bound event time error and avoid advancing beyond switching/cutoff events |
| multirate coupling | synchronized substeps / iterative coupling | Demonstrate error and energy consistency over domain boundary |

Do not select a general DAE library or GPU precision strategy until a reference circuit suite and sparse backend test exist.

## Validation matrix

Each numerical regression must document expected result, assumptions, tolerance, and source/derivation. Initial tests should cover:

1. Ohm's law and series loop voltage drop.
2. Resistance from material resistivity, geometry, and AWG conversion.
3. Linear temperature coefficient around its declared reference point.
4. `I²R` power and energy accumulation.
5. Newton cooling with zero generated power.
6. Constant-load SOC decrement and battery voltage sag for the Thevenin model.
7. Cutoff crossing time/event result.
8. Closed-loop energy accounting over one step and a long run.
9. Convergence under a decreasing timestep; runtime for one simulated hour.

The current headless slice includes these independent checks:

| Test | Reference and assumptions | Tolerance |
|---|---|---|
| AWG 12 area | AWG diameter definition `d = 0.127 mm × 92^((36−gauge)/39)` and circle area; bare round conductor | 0.002 mm² around 3.3088 mm² |
| Series current / KVL | Thevenin source plus two series conductors and resistive load, using the named profile values | 1e-11 A current; 1e-9 V loop balance |
| Thevenin sag / Joule heating | 48 V source, 0.08 Ω internal resistance, 1 Ω external load, two 2 m AWG 12 copper wires, 1 s step, zero convection; independently expand each wire's AWG area and geometry-derived `R20` resistance law at its reported average temperature, then derive series current, `Voc − I R_internal`, and each `I²R` power | 1e-8 A current; 1e-8 V terminal voltage; 1e-9 W load/wire power; 1e-8 J wire heat stored versus integrated Joule input |
| Linear resistance | `R(100 °C) = R(20 °C)[1 + 0.00393×80]` for the Copper IACS effective wire-resistance coefficient | 1e-12 Ω |
| Aluminum profile resistance | Independently expanded AWG 12 geometry, `rho20 = 28.2e-9 Ω·m`, and `alpha_R = 0.00408 K^-1` at 80 °C within the declared 20–100 °C range; verifies implementation consistency, not source accuracy | 1e-12 Ω |
| Newton cooling | `T(t)=Ta+(T0−Ta)e^(−hA t/C)` with zero generation; a 100 J/K node, 5 W/K conductance, 100 °C initial, 20 °C ambient, and 10 s step | 1e-12 °C endpoint/average and 1e-12 J integrated heat |
| SOC decrement | Independently expanded AWG area and Copper IACS `R20` resistance equation, with nearly constant current over 1 µs | 1e-8 A and 1e-15 SOC |
| Fixed-step convergence | One-hour reduced model at 20 s and 5 s maximum steps; comparison is a convergence check, not absolute accuracy | 1e-6 SOC and 1e-4 K endpoint temperature |
| Repeatability | Identical material/configuration, initial state, end time, and fixed step | Exact equality of the resulting Rust state/report values |
| Energy closure | A step with changing wire temperature and resistance, plus a one-hour run | 1e-8 J one-step residual; 1e-7 J one-hour residual |

These tests use source-linked named profiles, but they validate implementation consistency against the declared reference equations, not lot-specific material accuracy or the complete thermal model. The aluminum temperature coefficient combines a Kanthal coefficient magnitude with the positive sign inferred from NIST's rounded positive absolute slope; this remains a provisional profile assumption. The one-hour CLI run is also measured manually; wall-clock timing is not asserted in a unit test because that would be machine-dependent.

The later generic circuit solver adds RC, RL, and RLC transient references, floating nodes, singular matrix, KCL/KVL, and comparison with a named external SPICE result. A plot that “looks right” does not pass a reference test.
