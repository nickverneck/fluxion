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

In `StepReport`, `time` and `conductor_temperatures` are end-of-step values. `conductor_average_temperatures` set the resistances for integration over the interval. Reported resistances, currents, voltage drops, powers and voltage event checks use endpoint temperatures. CSV exports both temperature samples and uses round-trip-safe decimal formatting for `f64` fields.

Wire resistance is evaluated as `R20 = rho20 * L / A` followed by `R(T) = R20 * (1 + alpha_R * (T - 20 °C))`. Here `alpha_R` is an effective wire-resistance coefficient, not a volume-resistivity coefficient. The geometry is calculated from the nominal room-temperature AWG dimensions and is held fixed; no separate thermal-expansion geometry correction is applied. Each material profile identifies `rho20`, `alpha_R`, reference temperature, temperature range, provenance, and assumptions. Reject out-of-range use; do not silently extend a linear coefficient. Copper IACS is bounded to 0–200 °C by current policy, and Aluminum 1350 EC H1x is bounded to 20–100 °C by the cited coefficient source. The current API accepts AWG 0–40 and converts it once to cross-sectional area in SI; direct metric-area input is future work.

Thermal balance for each wire is `C_th dT/dt = I²R(T) - hA_s(T - T_ambient)` for the initial convection-only model. The [electrothermal experiment](experiments.md) extends this with grey radiation, ideal end conduction and battery heating. The chosen integrator must be stable for the declared timestep. Compare fixed-step convergence and/or a closed-form Newton-cooling reference; do not claim adaptive error control unless actually implemented.

The symmetric coupled heating reference independently solves one 100 s step
with two identical copper wires. Let `H = h*pi*d*L`,
`x = H*dt/C_th`, and `phi = (1-exp(-x))/x`. For a trial current `I`, each
wire's time-average temperature obeys
`T_avg = T_ambient + (T0-T_ambient)*phi + I²*R(T_avg)*(1-phi)/H`.
The declared linear resistance law makes this equation explicit after
rearrangement: with `R20 = rho20*L/A`, `alpha = alpha_R`,
`base = T_ambient + (T0-T_ambient)*phi`, and
`beta = I²*R20*(1-phi)/H`,
`T_avg = (base + beta*(1-20*alpha))/(1-beta*alpha)`.
Then `R = R20*(1+alpha*(T_avg-20))`, and the scalar circuit equation is
`I = Voc/(R_battery + R_load + 2*R)`. A finite current bisection bracket is
`[0, Voc/(R_battery+R_load)]`; the fixture verifies opposite residual signs
at its endpoints. From `P=I²R`, the independent analytic thermal solution
also calculates end temperature and integrated convection. This is a
consistency reference for the declared symmetric lumped model, not a spatial
thermal validation or material-data accuracy claim.

For the selected 48 V, 0.08 Ω, 1 Ω, 10 m AWG 12 fixture, the scalar solution
is `I ≈ 39.9725982375085 A`, `T_avg ≈ 60.5526296463690 °C`,
`T_end ≈ 89.9739859426181 °C`, `R_wire ≈ 0.0604113082016133 Ω`, and
`P_wire ≈ 96.5257083772788 W`. Per wire, the reference gives
`7,360.06664152579 J` stored and `2,292.50419620209 J` transferred to ambient;
their sum matches `I²R*100 s`. These are interval calculations. The endpoint current recomputed from both hot wires is 39.575473 A.

For affine OCV, integrate the exponential current and its square as in [Experiment 1](experiments.md). For constant current the SOC update is `SOC_next = SOC - I*dt/(3600*capacity_Ah)`, bounded to physical limits. A constant-voltage / nominal-energy model is an explicit simplification; report how stored chemical energy is defined. Cutoff is an event, not a post-step display clamp. Detect a crossing and return the event time/state without integrating past the cutoff.

### Optional first-order battery polarization branch

The V6 battery configuration can enable one Thevenin polarization branch, a
parallel `Rp || Cp` element in series with the existing `R0` internal
resistance. `None` retains the original solver path. The branch is a
discharge-only reduced model with constant nominal OCV `U`, positive discharge
current `I`, and nonnegative polarization drop `Vp`:

```text
Vterminal = U - R0 I - Vp
Cp dVp/dt = I - Vp/Rp
Vp(0) = 0
```

For each step, `Rs = R0 + Rload + Rwire1(Tavg1) + Rwire2(Tavg2)` is frozen
at the existing analytic lumped-wire time-average temperatures. With
`tau = Cp (Rp || Rs)`, `Vp_inf = U Rp/(Rp + Rs)`,
`I_inf = U/(Rp + Rs)`, and `I0 = (U - Vp0)/Rs`, the branch is evolved by its
closed-form exponential. Stable `expm1` expressions and small-argument series
evaluate the step integrals `∫I dt`, `∫I² dt`, and `∫Vp² dt`; no explicit
time-integration approximation is used for the frozen-resistance RC state.
Non-finite derived resistances, time constants, ratios, moments, and results
are rejected.

The coupled wire iteration uses exact `∫I² dt / dt` as constant average Joule
power over each existing analytic lumped-wire thermal step. It re-solves the
electrical branch against wire resistance evaluated at each candidate
time-average wire temperature. Thus RC voltage/current evolution is exact for
the frozen sampled resistance, while the resistance/thermal feedback within a
step remains the current lumped sampling approximation; it is not a distributed
or fully coupled electrothermal solution.

SOC loss uses integrated charge, `∫I dt / (3600 capacity_Ah)`. The enabled
branch voltage-event search samples candidate elapsed times in ascending order
and refines sampled interior terminal-voltage minima before concluding that a
step has no cutoff. Its uniform sample gap is at most one sixteenth of the
smallest of: the fastest polarization RC time constant over the selected
materials' valid wire-resistance ranges, a conservative one-kelvin wire
Joule-heating time, and each finite wire-cooling time constant. This includes
both RC and slower wire thermal evolution without tying event detection to the
rendering rate.

The search has a 65,536 candidate-evaluation budget. If the requested step
cannot be covered at that gap, or minimum refinement exhausts the budget, the
step returns `VoltageEventSearchUnresolved` before changing simulation state.
Once an above-to-below bracket is found, bisection re-solves each candidate
from the original step temperatures and `Vp0`; it returns a localized crossing
from the earliest bracket found by the ascending scan, not a shortened
integration of an already advanced state. This gives a sampling guarantee:
any below-cutoff interval wider than the maximum sample gap contains at least
one sample. It is not a mathematical guarantee for narrower excursions,
tangent touches, or multiple extrema that fit inside one scan gap; in those
cases it cannot certify that a bracket is the globally earliest crossing.
Local-minimum refinement catches valleys represented by scan samples but does
not remove that documented limit. Users should reduce the requested step when
a model needs finer event-time resolution.

SOC event candidates also re-solve from the original step state. The report's
`current`, terminal voltage, `Vp`, power, and temperatures are endpoint or
explicitly named time-average observables; `interval_energy` integrates over
`[time-elapsed, time]` and `energy` is cumulative. CSV distinguishes both.
The two paths share bounded voltage-event search and endpoint conventions.

For the polarized model, the step balance uses
`U∫I dt = R0∫I² dt + Rload∫I² dt + ΣRwire∫I² dt + (1/Rp)∫Vp² dt + Δ(0.5 Cp Vp²)`.
Wire Joule input is split between wire stored heat and signed convection by
the existing analytic thermal solve; it is not also counted as outward heat.
Battery internal-resistance and polarization-resistor heat leave the declared
inner discharge boundary. The electrothermal runner accounts for both within the battery heat store and cooling balance. The capacitor's signed
stored-energy change is inside the boundary. Energy residual and relative
tolerance scale include both branch terms.

This branch does not support charging/current reversal, SOC-dependent OCV,
multiple RC branches, fitting, diffusion, degradation, or electrochemical
state. Its parameters are user-supplied model inputs, not claims of a
manufacturer-validated battery representation.

Simulation time and requested elapsed intervals are binary64 seconds. Before
committing a step, the engine compares the represented clock increment with the
requested interval. The rounding allowance is the smaller of
`8 ε max(|t|, |t + dt|)` (to account for binary64 endpoint-addition rounding)
and `1e-9 |dt|` (a one-part-per-billion cap on relative clock error). This
accepts ordinary endpoint rounding during fractional fixed steps while ensuring
that a large absolute time cannot make a materially oversized represented step
acceptable. A step outside that bound returns `TimeStepBelowClockResolution`
without changing simulation state. A stopped run validates its requested end
time and step bound, then returns the existing stop event without trying to
advance time.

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

`EnergyLedger::assess` accepts a caller-provided absolute tolerance in joules
and dimensionless relative fraction. Its current scale is the sum of the
absolute magnitudes of all signed ledger terms, and its check is
`abs(residual) <= absolute_tolerance + relative_fraction * scale`. It reports
the residual, scale, allowed bound, and boolean result; invalid values or
non-finite derived bounds are errors. There is intentionally no default
tolerance. This evaluates arithmetic closure for the ledger's declared
boundary only: it does not validate model fidelity or correctness of each term.
The current CLI and workbench do not configure or display this assessment yet.

Localized voltage- and SOC-cutoff regressions also check that event accounting
uses the shortened `StepReport.elapsed`, rather than the requested 1000 s step.
Each fixture stops in its first report, so that report ledger is also the
whole-run ledger. The independent references compute battery energy as
`Voc * I * elapsed`, internal-resistance heat as `I² * R_internal * elapsed`,
and load energy as `I² * R_load * elapsed`. For each copper wire, the test
re-expands AWG diameter/area and the named `rho20`/`alpha_R` resistance law at
the report's average wire temperature to calculate Joule input. It separately
computes retained heat from wire mass, specific heat, and endpoint-minus-start
temperature, and ambient heat from `h * pi * diameter * length *
(T_average - T_ambient) * elapsed`. These terms are compared individually
with the ledger, and independent wire Joule input is compared with retained
plus ambient heat. The per-term and whole-run residual tolerance is `1e-7 J`;
this fixture-specific bound covers f64 arithmetic differences in the
independent equations while remaining small relative to the checked energy
transfers. It is not a general ledger acceptance tolerance. Event time must
equal the report and final-state time.

For the SOC fixture, modeled chemical energy is defined as
`Voc * capacity_Ah * 3600 * SOC`. Its initial SOC is 1, cutoff SOC is 0.5,
capacity is 0.1 Ah, and the requested step is 1000 s. The SOC endpoint is set
exactly to cutoff while event localization retains the high side of a
`1e-12 * max(requested_step, 1 s) = 1e-9 s` interval. The test allows at most
`5e-6 J` between ledger chemical decrease and the energy implied by the exact
SOC delta; this exceeds the conservative `48 V * 48 A * 1e-9 s = 2.304e-6 J`
time-bracket estimate plus binary64 arithmetic margin. The voltage fixture
uses a 42 V cutoff, 2 Ω battery resistance, two 100 m AWG 22 copper wires
initially at 190 °C, and a 1 Ω load. It checks the localized terminal voltage
and energy terms from the event's actual elapsed time. These tests validate
ledger interval/accounting consistency for the declared lumped model; they do
not validate battery electrochemistry, material data accuracy, or spatial
thermal physics.

## Quasistatic magnetic-field postprocessing

`electrocad-electromagnetics::sample_discharge_magnetic_field_frames` maps a
two-conductor lumped-discharge `RunSummary` to the existing quasistatic
polyline-field sampler. This is a one-way postprocessing dependency: the
headless electrical/thermal simulation crate does not depend on the
electromagnetics crate. The adapter applies each report's one series-current
sample to both caller-provided conductor routes, with the direction for each
route supplied explicitly as `AlongVertices` or `AgainstVertices`. Route-role
names do not encode electrical terminal orientation, and the adapter does not
validate that routes make a closed path.

The frame timestamp is the report's endpoint time while its current is the
report's step operating value, evaluated using time-average conductor
temperatures. The adapter treats this pair as a steady quasistatic snapshot;
there is no zero-time sample or interpolation between reports. The underlying
field model remains an ideal zero-radius filament in vacuum. No transient
Maxwell solve, induction, retardation, radiation, finite conductor effect, or
magnetic/electrical energy transfer is computed. These postprocessed fields
must not be added to the simulation energy ledger as if field energy had been
solved.

The adapter test runs the real discharge model for two steps and checks each
frame against an independently evaluated center field for two finite straight
segments with explicit, field-adding orientations. Its `256 ε` relative
tolerance covers arithmetic rounding only. Additional cases verify zero
current, no reports, and retention of the discharge solver's localized SOC
cutoff timestamp.

## DC linear MNA baseline

electrocad-circuit implements headless linear DC MNA, fixed-temperature ideal
Shockley DC analysis, fixed-step backward-Euler transient paths, and local
step-doubled error control for linear RLC and fixed-temperature Shockley
circuits. LinearRlcCircuit remains linear-only; ShockleyRlcCircuit is a
separate bounded nonlinear path described below. Neither transient type is a
general DAE solver or a SPICE-compatible netlist implementation.

For non-ground node potentials `v`, ideal voltage-source branch currents `i`,
conductance matrix `G`, source incidence matrix `B`, and current injections
`j`, the assembled system is:

```text
[ G  B ] [v] = [j]
[Bᵀ  0 ] [i]   [e]
```

Every ideal source's branch-current reference points from its positive terminal
to its negative terminal. Its voltage constraint is
`V(positive) - V(negative) = e`. A current source's declared positive current
also flows from positive to negative; in the MNA right-hand side this stamps
`-I` at its positive node and `+I` at its negative node. Ground is exactly
`0 V`. Resistor branch current is reported as
`(V(positive) - V(negative))/R`.

The implementation coalesces stamps in an ordered coordinate map, stores the
matrix as faer's sparse CSC matrix, and uses its sparse LU with partial row
pivoting. The dependency is pinned provisionally to faer `0.24.4` with only
`std` and `sparse-linalg` features enabled; this is a working baseline, not the
backend bake-off or a final solver decision. The private adapter accepts
crate-owned coordinate entries and an SI-valued right-hand side so another
backend can be evaluated without exposing faer matrix types in the circuit
API.

Before factorization, the solver rejects circuits without a ground terminal,
nodes that lack a resistor/ideal-voltage-source path to ground, cycles among
ideal-voltage-source constraints, invalid node labels, duplicate identifiers,
and nonpositive/non-finite resistor values. Weighted source-potential checks
distinguish a consistent redundant voltage loop from an inconsistent loop.
Path offsets use two-component compensated binary64 sums, retaining low-order
terms through large cancellations. A closing-cycle comparison uses the
absolute tolerance `64 ε · 1 V + E_path`; the physical tolerance floor does
not grow with the magnitude of an individual source. `E_path` is a propagated
absolute arithmetic-error bound: high-part additions use the error-free
`TwoSum` transform; each compensated addition bounds its two rounded
low/correction additions by `ε(|a|+|b|)` and adds inherited bounds with
rounding padding. The regressions `[+1e16, +1, −1e16, −1] V` and
`[+1e30, +1, −1e30, −1] V` are classified redundant, while changing the final
source to `−2 V` retains its exact `+1 V` inconsistency. Additional cases keep
a `+1 V` mismatch inconsistent when the closing source is itself `1e16 V` or
`1e30 V`, and accept the ordinary decimal cycle `[+0.1, +0.2, 0, −0.3] V`
within the absolute floor. This classification does not imply that an MNA
solution can represent a `1 V` difference near `1e16 V` or `1e30 V`; the
original equation residual remains the solve acceptance check.
Current sources alone do not establish a voltage reference. If finite source
values overflow the weighted-potential arithmetic, the solver reports
`NonFiniteVoltageConstraint` without placing a non-finite voltage residual in
the diagnostic.

The pinned faer 0.24.4 sparse LU API reports
`LuError::SymbolicSingular { index }` when numeric factorization cannot find a
pivot at that zero-based elimination index. Despite its name, the pinned
source constructs this variant in both the supernodal and simplicial numeric
pivot searches; symbolic analysis returns a separate `FaerError` type.
`SparseColMat::sp_lu` combines symbolic setup with numeric factorization, so
the circuit API reports `CircuitError::SparsePivotNotFound { pivot }` without
claiming the cause is structural or value-dependent. In the known fixture
`[[1,0],[0,0]]`, the represented pattern is structurally deficient and faer
reports pivot 1. For the full-pattern rank-one fixture `[[1,1],[2,2]]`, the
normal `sp_lu` path instead returns non-finite solution values, which the
circuit API rejects as `NonFiniteSolution`. Exploratory all-ones 2×2 and
`[1] ⊕ [[1,1],[1,1]]` full-pattern rank-one matrices also produced
`NonFiniteSolution`; they did not reproduce `SymbolicSingular` through the
normal path. The pivot outcome does not provide a general structural or
numerical-rank diagnosis, and structural rank remains open.

A separate test-only dense SVD reference studies how a declared cutoff changes
an **effective-rank** decision on a two-node resistor conductance matrix. The
edge conductance is `G`; both nodes have shunt conductance `εG` to ground, so
the nodal KCL matrix is `G*[[1+ε,-1],[-1,1+ε]]`. The test divides by `G` and
analyzes the resulting dimensionless matrix; before normalization, the matrix
coefficients are in siemens, KCL rows are in amperes, and node-voltage unknowns
are in volts. For the stored diagonal `a=1+ε`, the analytic singular values
are `a+1` and `a−1`. With nominal `ε=1e−8`, binary64 stores
`a−1=9.9999999392252903e−9`, giving a small-to-large singular-value ratio of
`4.9999999446126456e−9`: the test reports effective rank 2 at a relative cutoff
of `1e−10` and rank 1 at `1e−8`. At nominal `ε=1e−16`, `1+ε` rounds to 1.0,
so the stored matrix is exactly singular and the test reports rank 1 at
`1e−12`. The exact zero-shunt matrix also reports rank 1. These results
illustrate cutoff and stored-coefficient dependence; they are not a formal
rank proof, a general solver diagnostic, or a reason to densify production
MNA matrices.

The solver independently evaluates the preserved pre-LU coordinate entries
and accepts only when the maximum componentwise backward error is at most
`1e-12`:

```text
η = max_i |b_i - (Ax)_i| / (|b_i| + Σ_j |A_ij x_j|)
```

Each equation is scaled by its own right-hand side and product terms, so the
result is dimensionless and a large voltage constraint cannot hide a poor
small-current KCL row. A zero denominator is accepted only for an exactly zero
residual. This backward error checks equation fit, not solution accuracy for an
ill-conditioned matrix, and does not prove uniqueness. Reference probes cover
both a structurally deficient zero-column pattern and a full-pattern rank-one
matrix: the first exercises faer's symbolic missing-pivot classification, and
the second currently yields non-finite solution values. Neither probe
establishes a general numerical-rank or near-singularity diagnostic. The
topology checks cover known structural singular cases for this restricted
component set; broader rank-revealing diagnostics and condition estimates
remain open for the solver bake-off.

### Fixed-temperature Shockley diode DC slice

The DC circuit API has one bounded nonlinear element: a fixed-temperature
Shockley diode with user-supplied saturation current `Is`, dimensionless
emission coefficient `n`, and absolute junction temperature `T`. Its branch
reference is positive from anode to cathode. The existing
`add_shockley_diode(...)` API sets `Rs = 0`; the additive
`add_shockley_diode_with_series_resistance(...)` API accepts a finite,
nonnegative `Ohms` value. For positive series resistance, `Vt` is terminal
voltage and `Vj` is junction voltage:

```text
I_D(Vj) = Is * expm1(Vj / (n * VT))
VT = (k / q) * T
Vt = Vj + Rs * I_D
g_j = Is * exp(Vj / (n * VT)) / (n * VT)
g_terminal = g_j / (1 + Rs * g_j)
I_eq = I_D - g_terminal * Vt
```

The implementation solves the strictly increasing scalar junction equation
`Vj + Rs*I_D(Vj) = Vt` by bounded bisection over the interval between zero and
`Vt`. The upper forward-bias bracket can have an unrepresentable ideal-junction
current even when the series-limited terminal current is representable; such
trial points move the bracket and are not reported as device failures. The
search stops at adjacent binary64 junction voltages, selects the endpoint with
the lower constitutive residual, and requires relative residual `<=1e-12`.
If f64 cannot resolve the junction operating point to that bound, the solver
returns an explicit inversion error instead of accepting a poor current. The
terminal tangent is evaluated in log form to avoid forming an overflowing
`Rs*g_j`. The solver also returns explicit range errors when the actual
terminal current or tangent cannot be represented. This is an ohmic series
resistance, not a full SPICE diode model.

Here `k/q` uses the exact SI defining values of the Boltzmann constant and the
magnitude of the elementary charge, rounded to binary64 as
`8.617333262145179e-5 V/K` ([NIST value of `k`](https://physics.nist.gov/cuu/Constants/Value/k.html), [NIST value of `e`](https://physics.nist.gov/cuu/Constants/Value/e.html)).

The sparse MNA solve stamps the terminal differential conductance between
anode and cathode and puts the linearization current `I_eq` on the right-hand
side with the corresponding anode-to-cathode polarity. The nonlinear
convergence check reevaluates the unmodified terminal relation in the original
KCL and voltage-constraint equations; it does not check only the tangent
system. It uses componentwise backward error
`<= 1e-12`, an absolute node-voltage update of `1e-12 V`, and an absolute
voltage-source branch-current update of `1e-12 A` by default. The default
iteration budget is 50 Newton updates. Before the first tangent assembly, the
solver seeds node potentials in ideal-voltage-source constraint components
that include ground using their weighted source offsets relative to ground.
Nodes outside those source components and ungrounded source components keep
the zero initial guess; voltage-source branch-current unknowns also start at
zero. This is only an initial guess: later iterates and convergence checks
still use the original circuit equations. Updates are limited to `0.1 V` per
node and backtracked until the nonlinear residual decreases. Callers can
configure these limits with `DcNewtonOptions`; a failed solve returns an
iteration, line-search, or diode-range error. The source-aware seed allows all
three documented multi-volt references (the 5 V and 48 V parallel-diode
fixtures and the 48 V single-diode fixture) to converge within 50 updates.
This does not guarantee convergence for other circuits.

`DcNewtonDidNotConverge` and `DcNewtonLineSearchFailed` preserve their
distinct termination classes and carry a `DcNewtonFailureDiagnostics` payload.
It records the last accepted maximum node-voltage update in volts and
maximum voltage-source branch-current update in amperes, or `None` if no
iteration was accepted, alongside the configured update tolerances and
dimensionless componentwise backward-error tolerance. A line-search failure
also records the number of candidate trials, final attempted scale, and
backtracking limit. Iteration-limit errors have no line-search failure record.
Both failure classes also report the row with maximum componentwise backward
error in the original nonlinear equations, its zero-based unpermuted MNA row
and KCL-node or voltage-source identity, signed `b-Ax` residual and
componentwise scale in amperes or volts. For a nonlinear row, the scale sums
the magnitudes of its original equation terms and the right-hand-side
magnitude; it is not a tangent-matrix `|A*x|` scale. Eta is the signed
residual's magnitude divided by this scale. Iteration-limit diagnostics refer
to the final current iterate. A line-search failure refers to its last finite
rejected trial. Recoverable diode range errors are backtracked with decreasing
step fractions toward the current, already evaluable iterate. If no finite
candidate is found, the solver returns the diode-specific range error instead
of a line-search failure; therefore a line-search failure cannot end on an
unevaluable diode trial in the current model. These diagnostics localize a
backward-error failure, but do not estimate forward voltage/current error.
The diagnostics do not expose a failed state as a solution, estimate matrix
rank, prove singularity, or determine whether a finite nonlinear root exists.
Backward-Euler transient wrappers preserve this same DC diagnostic payload.
The solver never clamps the physical exponent and does not add a hidden gmin.
The differential conductance is evaluated in log space, so an intermediate
`exp(Vd/(n*VT))` underflow cannot erase a still-representable derivative. If
the exact derivative itself is below the smallest representable `f64`, its
tangent rounds to zero; this does not replace the nonlinear branch current,
which is still evaluated from `expm1` in each original KCL residual. A reverse
bias check at `-48 V` covers this representable-zero tangent case.

The reference test uses a synthetic `0.7 V` ideal source, `1 kΩ` series
resistor, `Is = 1e-12 A` at `300 K`, and `n = 1`. The junction voltage is
compared with an independent bisection of
`(Vs - Vd)/R = Is * expm1(Vd/(n*VT))`; the voltage tolerance is `2e-12 V` and
branch-current tolerance is `2e-15 A`. The current tolerance corresponds to
the voltage tolerance across the reference `1 kΩ` resistor; both allow for
binary64 rounding in the bisection and Newton solves, and neither represents
physical model accuracy. Separate tests cover zero bias, reverse saturation
polarity, current-source injection signs, invalid parameters, and explicit
nonconvergence/current-or-conductance range failures. At `Rs=0`, the exact law
is the ideal forward/reverse Shockley relation; the implementation is not a
fitted part model or SPICE diode. The optional `Rs` does not add reverse
breakdown, junction charge/capacitance, temperature dependence of `Is`, or
electrothermal self-heating. The chosen `Is` is interpreted at the stated
fixed temperature; the API does not extrapolate it to another temperature.
Ngspice's manual gives the same exponential junction current in its fuller
diode model, which also includes additional effects and numerical limiting
not adopted here: [ngspice user manual, diode equations](https://ngspice.sourceforge.io/docs/ngspice-45-manual.pdf).

A separate synthetic check uses a directly driven `48 V` diode with
`Is=1e-12 A`, `n=1`, `T=300 K`, and `Rs=10 Ω`. An independent bisection solves
`Vj + Rs*Is*expm1(Vj/(n*VT)) = 48 V` over `[0 V, 1 V]`; terminal voltage,
junction-voltage reconstruction, branch/source current signs, KCL, and
componentwise backward error are checked. Voltage and current tolerances are
`2e-12 V` and `2e-12 A`; these are fixture-level binary64 solver/reference
checks, not device-model accuracy. The same test checks bit-for-bit equality
between the original API and the new API with `Rs=0`.
Separate numerical-range regressions use finite `Vt=1e308 V` and `Rs=1e308 Ω`
inputs with a near-volt junction root and a second set whose root lies between adjacent
positive subnormals. The first returns the representable terminal current and
conductance; the second reports an inversion error after more than 2048
bisection iterations rather than accepting the zero-voltage endpoint. These
synthetic extremes validate range handling only and are not physical operating
points.

A further source-constraint reference uses a floating `0.7 V` ideal source
between two nodes, `1 kΩ` from each node to ground, and a ground-to-negative-node
Shockley diode with `Is=1e-12 A`, `n=1`, `T=300 K`, and `Rs=18 Ω`. It does not
reuse the MNA/Newton path for its reference: in junction voltage it bisects the
strictly decreasing scalar supernode residual
`(Vs - Vterminal)/Rp - Vterminal/Rn - ID = 0`, where
`Vterminal=Vj+Rs*ID` and `ID=Is*expm1(Vj/(n*VT))`, over `[0 V,1 V]`. The
reference is `Vj≈0.3496131245487294 V`, `ID≈0.0007468638055416836 mA`,
`Vterminal≈0.3496265680972291 V`, positive/negative node voltages
`≈0.3503734319027708 V`/`−0.3496265680972291 V`, and source current
`≈−0.3503734319027708 mA`. The default and explicit 50-update solves check
both node potentials, diode/resistor/source current signs and values, source
voltage, both node KCL equations, reversed element insertion, and original
componentwise backward error `<=1e-12`. Node tolerance is `2e-12 V` and
branch-current tolerance is `3e-15 A`; these are fixture-level numerical
bounds, not physical accuracy claims. This adds one ungrounded source-constraint
case with nonzero lumped `Rs`; it does not establish general Newton convergence
or add reverse breakdown, charge, temperature dependence, or self-heating.

A second synthetic fixture places two parallel diodes after a `1 kΩ` resistor
fed by a `5 V` ideal source. At fixed `300 K`, the branches use
`(Is, n) = (1e-12 A, 1)` and `(2e-11 A, 1.5)`. Its independent scalar reference
bisects
`Is1*expm1(Vd/VT) + Is2*expm1(Vd/(1.5*VT)) = (5 V - Vd)/1 kΩ`, giving
`Vd ≈ 0.57387905484251722 V`, `ID1 ≈ 4.37264082551410 mA`, and
`ID2 ≈ 0.0534801196433806 mA`. The series current is their sum to the bisection
rounding limit, and the ideal source branch reports the negative series
current. Voltage tolerance is `2e-12 V`; branch-current tolerance is `2e-12 A`;
the original-equation componentwise residual must be `<= 1e-12`. The 200-step
bisection's final interval is at binary64 voltage resolution. The voltage bound
is twice the configured `1e-12 V` update tolerance. The branch-current bound is
an explicit acceptance limit checked together with branch-sum KCL and the
original-equation residual; neither limit is a general solver-error bound or
physical model uncertainty.

The regression verifies that both `solve_dc()` and an explicit 50-update solve
with the default `0.1 V` step cap converge to this fixture's reference after
source-aware initial seeding. This bounded result covers this exact synthetic
topology only; it is not evidence of general nonlinear convergence or a claim
about other source levels, device stiffness, or topologies. The per-update
voltage cap, backtracking, convergence tolerances, and residual gate are
unchanged. Residual-decreasing backtracking is still applied to accepted
updates.

A separate synthetic 48 V source, `1 kΩ` series resistor, and fixed-300 K
`Is=1e-12 A`, `n=1` diode checks source seeding at a larger source level. Its
independent scalar KCL reference uses bisection on a finite `[0 V, 1 V]`
bracket (the full 48 V source value would overflow the reference exponential).
Both the default and explicit 50-update solve match the reference voltage and
branch currents within `2e-12 V` and `2e-15 A`, and satisfy the original
equation componentwise residual gate of `1e-12`. This is still one lumped
synthetic diode topology, not a convergence guarantee for arbitrary circuits.

A two-junction series fixture checks a different nonlinear topology at modest
source voltage. A synthetic `0.7 V` source drives a `1 kΩ` resistor and two
unequal ideal diodes in series to ground: `(Is,n)=(1e-12 A,1)` followed by
`(1.01e-12 A,1)`, both defined at fixed `300 K`. The independent reference
inverts the Shockley relation for each diode and bisects series current over
the finite `[0 A, 0.7 mA]` bracket using
`R I + Σ_i n_i VT ln(1 + I/Is_i) = Vs`; it does not use MNA or Newton. The
reference gives `I≈0.750920340868340 µA`, diode drops of approximately
`0.349753157632976 V` and `0.349495922026156 V`, and node potentials of
`0.699249079659132 V` at the resistor/D1 junction and `0.349495922026156 V`
at the D1/D2 junction. `R1`, `D1`, and `D2` carry positive series current in
their declared terminal directions; `V1` reports the negative source current.
The default and explicit 50-update solver results match the reference within
`2e-12 V` and `2e-16 A`, pass the original-equation componentwise residual
gate of `1e-12`, and agree under reversed element insertion order. The current
tolerance is a fixture-specific numerical allowance, not a physical
uncertainty. The case excludes reverse breakdown, junction charge, series
resistance, temperature-dependent `Is`, and self-heating, and it does not
establish general nonlinear convergence.

The near-symmetric case exposed a separate zero-bias line-search limit for
more strongly mismatched series junctions. At the initial state, an
intermediate KCL row can have both zero residual and zero componentwise scale;
a small tangent step makes its relative row error visible even though the
other driven KCL rows improve. The line search now also uses a frozen
unit-aware residual merit, computed as the RMS of each original-equation
residual divided by its initial row scale. KCL rows use amperes and ideal
source constraints use volts. A zero initial row scale uses the largest
initial scale among rows of the same unit; a wholly zero group uses 1 SI unit.
This secondary merit selects Newton steps only: the maximum componentwise
backward error on the original equations and both state-update tolerances
remain the required success gates. Its frozen scales are not error bounds and
the merit can favor a large row, so final acceptance remains componentwise.
The RMS accumulation is scale-normalized to avoid squaring large finite values.

The more mismatched `(Is,n)=(1e-12 A,1)` and `(2e-12 A,1.1)` series pair now
passes reference checks at `1.5 V / 1 kΩ`, `0.7 V / 100 kΩ`, and `48 V` with
`1 MΩ` and `10 MΩ`. The latter three cases previously stagnated near eta 1
under the componentwise-eta merit alone. Each independent inverse-Shockley
current bisection has a finite `[0 A, Vs/R]` bracket; the cases test default
and explicit 50-update solves plus reversed insertion, while a one-update
limit still reports nonconvergence. These results validate the tested
resistive series fixtures only. Other nonlinear topologies, source constraints,
event boundaries, and parameter ranges remain open; the cases exclude reverse
breakdown, junction charge, series resistance, temperature-dependent `Is`,
and self-heating.

The parallel-diode reference also runs at a synthetic `48 V` supply with the
same `1 kΩ` resistor and diode parameters. The independent summed-KCL
bisection uses the finite `[0 V, 1 V]` bracket and gives
`Vd ≈ 0.63532891875604047 V`, `ID1 ≈ 47.1038151685179 mA`,
`ID2 ≈ 0.260855912726 mA`, and `IR ≈ 47.3646710812440 mA`. Both the default
and explicit 50-update solves are checked against these values, branch-current
sum, source sign, and the original-equation componentwise residual. Voltage
tolerance is `2e-12 V`, branch/source/resistor current tolerance is `2e-12 A`,
and residual must be `<=1e-12`. The bisection's 200 iterations reach binary64
voltage resolution. These checks cover only this synthetic fixed-temperature
ideal-diode topology; they do not establish general convergence.

An anti-parallel fixture checks signed forward and reverse branch currents in
one junction equation. A synthetic `5 V` source drives a `1 kΩ` resistor and
opposing ideal diodes to ground: D1 is oriented junction-to-ground with
`(Is,n)=(1e-12 A,1)`, while D2 is oriented ground-to-junction with
`(2e-11 A,1.5)`, both at `300 K`. Independent scalar KCL bisects
`ID1(V)-ID2(-V)=(Vs-V)/R` over `[0 V,1 V]`; its finite root is
`Vj≈0.5741914978492981 V`, `ID1≈4.425808482150736 mA`, and
`ID2≈-1.9999992580609133e-11 A`. The negative D2 branch current follows its
declared ground-to-junction positive direction. The resistor current is
`4.425808502150701 mA` from source to junction and the source branch current
is its negative. The default and explicit 50-update solves pass this reference
under reversed element insertion and satisfy the original componentwise
backward-error gate. This reverse current is the ideal Shockley model's
no-breakdown leakage; it is not a validated Zener, clamp, or calibrated-device
prediction. The fixture excludes reverse breakdown, junction charge, series
resistance, temperature dependence, and self-heating.

A separate anti-parallel reference enables lumped series resistance on both
fixed-temperature ideal diodes and checks both source polarities. A `1 kΩ`
resistor connects a `±5 V` ideal supply to the shared diode node; D1 points
node-to-ground with `(Is,n,Rs)=(1e-12 A,1,18 Ω)`, and D2 points
ground-to-node with `(2e-11 A,1.5,27 Ω)`, both at `300 K`. For each trial
terminal voltage, an independent inner bisection solves
`Vterminal=Vj+Rs*Is*expm1(Vj/(n*VT))` for junction voltage over `[-2 V,1 V]`
and derives current. An outer scalar KCL bisection uses `[0 V,1 V]` for `+5 V`
and `[-1 V,0 V]` for `−5 V`; neither reference uses MNA or Newton assembly.
For `+5 V`, it gives `Vnode≈0.6519970315237225 V`,
`ID1≈4.348002948476262e-3 A`, `ID2≈−1.999999900233524e-11 A`, and
`IR≈4.348002968476278e-3 A`. For `−5 V`, it gives
`Vnode≈−0.8545096629845919 V`, `ID1≈−9.999999999999955e-13 A`,
`ID2≈4.145490336015425e-3 A`, and `IR≈−4.145490337015409e-3 A`.
Both element insertion orders and default/explicit 50-update solves check
the exact supply-node voltage constraint, branch signs and values, junction
and supply KCL, and componentwise backward error. The supply node equals the
commanded `±5 V` exactly; diode-node voltage tolerance is `2e-12 V`, conducting diode branch current
tolerance is `3e-12 A`, reverse leakage branch tolerance is `2e-19 A`,
resistor/source current tolerance is `3e-15 A`, and solved residual must be
`<=1e-12`. This is one synthetic fixed-temperature reference and does not
validate reverse breakdown, junction charge, temperature dependence, or
self-heating.

A two-source reference covers a lower-voltage nonlinear topology. Two independently
grounded ideal sources (`0.7 V` through `1 kΩ`, `0.35 V` through `2 kΩ`) feed a
shared junction with the same unequal fixed-300 K parallel diodes. Independent
scalar KCL bisection over `[0 V, 0.9 V]` gives `Vj ≈ 0.4852263145240733 V`,
`ID1 ≈ 0.14172397125898905 mA`, `ID2 ≈ 0.005436556954901537 mA`,
`IR1 ≈ 0.21477368547592667 mA`, and `IR2 ≈ −0.06761315726203665 mA`.
Accordingly, `V1` supplies current (`IV1=−IR1`) while `V2` absorbs it
(`IV2=−IR2`); the two diode currents equal the algebraic sum of the resistor
currents. The finite bracket endpoints have opposite-sign KCL residuals. The
reference junction voltage uses an absolute tolerance of `2e-15 V`, and each
reference branch current uses `2e-15 A`; branch-sum KCL uses `2e-18 A`. The
reference's independently evaluated original-row
componentwise backward error is `<=5e-15`, a fixture-specific allowance for
binary64 roundoff after 200 bisection iterations, not a solver tolerance.

The original maximum-eta line-search merit stalled on this reference: below
`0.35 V`, the lower source-node KCL row had eta exactly one because its resistor
and source-current terms had the same sign. Backtracking could not reduce the
maximum eta while another row made progress. The line search now uses the RMS
of the original per-row componentwise backward errors as its dimensionless
step merit:

```text
merit = sqrt((Σ_i η_i²) / N)
η_i = |b_i - (A x)_i| / (|b_i| + Σ_j |A_ij x_j|)
```

For a zero denominator, an exactly zero residual contributes zero and a
nonzero residual contributes infinity. The line search accepts a step only
when this RMS strictly decreases, or when the existing componentwise and state
update convergence conditions are met. RMS is used only to compare candidate
steps; solution acceptance and `DcSolution` reporting still use the maximum
per-row eta with the unchanged `1e-12` default tolerance. Thus one row may
worsen when other rows improve, but the final maximum-row gate remains
mandatory. A one-update regression confirms that RMS progress while maximum
eta remains above tolerance returns `DcNewtonDidNotConverge`, not a solution.

Default and explicit 50-update solves now match the independent scalar
reference and retain current signs under reversed element insertion order.
This bounded fix and fixture do not establish general nonlinear convergence,
SPICE behavior, reverse breakdown, or transient diode physics. Broader
multi-source topologies and device stiffness remain open.

A separate solver stress slice uses two source branches at `6 V/1 kΩ` and
`2 V/1.5 kΩ` feeding parallel ideal Shockley diodes with `(Is,n)=(1e-15 A,0.7)`
and `(3e-15 A,0.8)`, both defined at fixed `300 K`. The source levels differ
by `4 V`; the low saturation currents and sub-unity emission coefficients make
the exponential junction response stiff. This deliberately synthetic
fixed-temperature test uses the exact ideal Shockley equation only. It is not
a calibrated component model and excludes series resistance, reverse
breakdown, junction charge/capacitance, temperature dependence of `Is`, and
self-heating. A direct scalar KCL function has finite opposite-sign endpoint
values over `[0 V,1 V]`; 200-step bisection gives `Vj≈0.532420853551306 V`,
`ID1≈5.991535132340906 mA`, `ID2≈0.4544301117402948 mA`, and source branch
currents `ISV1≈−5.467579146448694 mA`, `ISV2≈−0.9783860976324626 mA` in the
declared positive-to-negative source references. The two sources both supply
current. The independently evaluated original KCL row uses the sum of the
absolute diode and resistor currents as its denominator; source-node KCL rows
and voltage constraints are checked separately. At the root, diode differential
conductance is about `0.353 S`, compared with the `1.667 mS` sum of source-path
conductances (ratio about `212`), quantifying the fixture's nonlinear stiffness.
Default, explicit `max_iterations=50`, and reversed insertion solves converge
with maximum original componentwise backward error `<=1e-12`. Scalar root and branch-current golden values are
checked to `2e-15 V/A`; circuit branch-current results are checked to
`2e-12 A` for diode branches and `2e-13 A` for resistor/source branches. The
scalar root KCL sum uses `1e-16 A`; these fixture-specific allowances cover
binary64 evaluation and solver iteration and are not claims about
physical-device accuracy.

The current-source reference sweeps a synthetic fixed-`300 K` ideal Shockley
diode (`n=1`) from a single non-ground node to ground, driven by a `1 mA` ideal
current source from ground into that node. It varies `Is` across
`[1e-3,1e-6,1e-12,1e-18] A`; the independent closed-form reference is
`V=VT*ln1p(I/Is)`, with `VT=8.617333262145179e-5 V/K*300 K`. The reference
table below lists each root. From the diode differential conductance
`g=(Is/VT)*exp(V/VT)` and `exp(V/VT)=1+I/Is`, the zero-bias-to-root conductance
ratios are `[2,1001,1e9+1,1e15+1]`.

This is a safeguarded-Newton response sweep under a large local
tangent-conductance change. The ratio describes only this diode's differential
conductance in this synthetic fixture; it is not a matrix condition number or
a general convergence guarantee, and the `Is` values are not a calibrated
device operating range. For every `Is`, the test checks both `+1 mA` branch
references, signed one-node KCL, and original-equation componentwise residual
for default and explicit `max_iterations=50` solves with both insertion
orders. Golden-root bounds are `2e-15 V`; solver node voltage uses `2e-12 V`,
twice the configured absolute voltage-update tolerance; branch-current and KCL
checks use `2e-15 A`; and componentwise backward error must remain `<=1e-12`.
This synthetic ideal law excludes reverse breakdown, charge storage, series
resistance, temperature dependence, and self-heating, and it does not
establish general nonlinear convergence.

A separate reverse-side current-source reference puts a fixed-`300 K` ideal
diode (`Is=1e-12 A`, `n=1`) and a current sink in parallel from one non-ground
node to ground. Both branch references point node-to-ground, with
`Isink=f*Is`. The independent inverse Shockley solution follows directly from
`ID+Isink=0` and `ID=Is*expm1(V/VT)`: `V=VT*ln1p(-f)`, valid for `0<f<1`;
`f=1` has no finite root. The tested fractions stop at `f=0.999`, leaving a
finite root while approaching the ideal law's reverse-current asymptote. The
zero-bias-to-root diode tangent-conductance ratio is
`g(V)/g(0)=exp(V/VT)=1-f`.

| `f` | Independent root `V` | `g(V)/g(0)` | Diode branch `ID` | Sink branch `Isink` |
|---:|---:|---:|---:|---:|
| 0.9 | −0.0595264293323317 V | 0.1 | −9e−13 A | +9e−13 A |
| 0.99 | −0.119052858664663 V | 0.01 | −9.9e−13 A | +9.9e−13 A |
| 0.999 | −0.178579287996995 V | 0.001 | −9.99e−13 A | +9.99e−13 A |

The test checks the pinned inverse-law roots, both branch signs and currents,
the original one-node KCL, and original-equation componentwise backward error
for default and explicit `max_iterations=50` solves with both insertion
orders. Golden-root bounds are `2e-15 V`; circuit node voltage uses
`2e-12 V`. Branch and KCL checks use `3e-24 A`, or `3e-12` relative to the
`1e-12 A` saturation-current scale. This is a tight pA-scale comparison that
allows binary64 `exp`/`expm1` and current-rounding noise while remaining much
smaller than milliampere-scale tolerances. Componentwise backward error must
remain `<=1e-12`. This is only ideal fixed-temperature, no-breakdown behavior
near the Shockley reverse asymptote; it does not validate a real diode's
breakdown, leakage, temperature dependence, charge storage, series resistance,
self-heating, or general nonlinear convergence.

The solver also tests finite roots closer to the asymptote using the actual
stored sink current. For these cases the reference gap is
`ΔI=Is-Isink`, computed before division, and the root is
`V=VT*ln(ΔI/Is)`. This avoids losing the small difference in
`1-Isink/Is`. At `Is=1e-12 A`, `n=1`, and `T=300 K`, the sink inputs and
reference relative gaps are:

| `Isink` (stored f64) | `(Is-Isink)/Is` | Independent root `V` |
|---:|---:|---:|
| 9.99999000000000008e−13 A | 9.99999999971420004e−7 | −0.357158575994729111 V |
| 9.99999999000000012e−13 A | 9.99999968265522539e−10 | −0.535737864811385189 V |
| 9.99999999998999931e−13 A | 1.00004843587953932e−12 | −0.714315899853956937 V |
| 9.99999999999990084e−13 A | 9.89547119509237209e−15 | −0.833641660766395121 V |
| 9.99999999999999778e−13 A (adjacent f64 below `Is`) | 2.01948391736579022e−16 | −0.934252998281996594 V |

For `Rs=0` and reverse exponents `x=V/(nVT)<-1`, the original residual and
tangent assembly preserve the Shockley terms separately: current is
`−Is + Is*exp(x)`, and the tangent equivalent current is
`−Is + Is*exp(x)*(1−x)`. Compensated row sums retain the small exponential
correction when it is combined with a sink near `Is`. This matters because
`Is*expm1(x)+Isink` can round to zero even when the mathematical KCL residual
is nonzero. At exactly `x=0`, the helper assigns both exponential terms
directly from the stored `Is`, avoiding an inexact `exp(ln(Is))` round trip.
A no-source, no-load diode regression verifies exact zero node voltage,
branch current, and componentwise residual. A direct regression uses a point
`1 µV` above the root where
`ΔI/Is≈1e-12`: the exact rearranged residual is smaller than half an ulp of
`Is`, below the resolution of plain f64 branch-current cancellation. The
compensated original-equation residual retains the positive value and the
tangent update moves toward the independent root. The root sweep checks both
element insertion orders, default and explicit 50-update solves, branch
signs, KCL within `0.25*ΔI`, and each voltage within `2e-12 V`, including the
adjacent f64 sink below `Is`.

For `Rs=0`, the split/log form is used only at junction exponents `x<-1`.
At exactly `x=0`, the helper assigns the exponential current and tangent
correction directly from `Is`; for `−1<=x<0`, it retains the direct `expm1`
current and existing tangent path because `ln(Is)+x` can round back to
`ln(Is)` near zero. For `Rs>0`, the same reverse split uses junction exponent
`xj` returned by terminal inversion. The original KCL current is split as
`−Is + Is*exp(xj)`, and the tangent intercept is split as
`−Is + [Is*exp(xj) − Gterminal*Vterminal]`; `Gterminal` is the derivative
after including `Rs`. In the reverse region `Vterminal<0`, so the two terms
inside the correction add. The terminal inversion law itself is unchanged.
Forward bias and the `−1<=xj<0` path remain unsplit. These branches change
arithmetic only; they add no breakdown model or convergence tolerance and do
not establish general nonlinear convergence.

The `Rs>0` regression uses `Is=1e−12 A`, stored
`Isink=Is*(1−1e−12)`, then recomputes the actual binary64 gap
`ΔI=Is−Isink≈1.0000484358795393e−24 A`. With `Rs=1e9 Ω` and fixed `T=300 K`, its independent
reference is `Vj=VT*ln(ΔI/Is)`, `ID=−Isink`, and
`Vterminal=Vj−Rs*Isink`. Before the residual/tangent split, the default solve
reported the exact sink current and zero KCL at `−0.71531542112154256 V`,
`4.78764e−7 V` from the inverse-law terminal root
`−0.71531589985395594 V`; the rounded branch-current plateau made the
componentwise residual gate insufficient to distinguish the voltage error.
After the split, both element orders and default/explicit 50-update solves
match the terminal root within `2e−12 V`; diode/sink current and KCL error are
bounded by `1e−3*ΔI`, and original-equation componentwise error remains
`<=1e−12`. The exact `xj=0` and `−1<=xj<0` handling is unchanged. This is one
synthetic fixed-temperature no-breakdown DC reference, not validation of
series-resistance diode accuracy, reverse breakdown, or broad nonlinear
convergence.

A zero-bias no-source/no-load diode remains exactly at `V=0`, `I=0`, and
zero componentwise residual. A second one-node reference uses a node-to-ground
diode and node-to-ground sink `Isink=Is*1e-17 A`; the reverse-biased diode
current is negative.
The inverse root is `VT*ln1p(−Isink/Is)=−2.58519997864355373e−19 V`; the
sink is `1.00000000000000008e−29 A`. Both element orders and default/explicit
50-update solves match within `1e−33 V`, with current and KCL errors bounded
by `0.25*Isink`. A direct small-negative-bias residual sample at
`x≈−1e−17` confirms that the direct `expm1` path retains the negative
`~1e−29 A` diode current rather than reconstructing it from two near-`Is`
terms.

At the endpoint `Isink=Is`, KCL is `Is*expm1(V/VT)+Is=0`, or
`Is*exp(V/VT)=0`, and has no finite voltage root. A focused regression for
this exact endpoint still returns `DcNewtonDidNotConverge` after the 50-update
limit (`backward_error=9.643749239813843e-23` in the captured run), rather
than a successful operating point. Its typed diagnostics include the last
accepted voltage/current updates and configured tolerances, with no line-search
failure record because termination occurred at the iteration limit. The
generic Newton solver's nonconvergence diagnostic does not prove nonexistence;
the no-finite-root conclusion follows from the ideal Shockley equation. Before the cancellation-aware residual and
tangent update, this case stopped earlier with `DcNewtonLineSearchFailed` at
iteration 37 because the rounded residual plateaued. The finite references
remain limited to `0<f<1`.

An additional source-constraint fixture places a synthetic `0.7 V` ideal
voltage source between two ungrounded nodes, grounds each terminal through a
separate `1 kΩ` resistor, and connects an ideal Shockley diode from ground
(anode) to the source-negative node (cathode). The diode is forward-biased at
the solution. With `Is=1e-12 A`, `n=1`, and fixed `T=300 K`, the source
constraint is `Vp - Vn = 0.7 V` and the independent supernode equation is
`(Vn + 0.7 V)/(1 kΩ) + Vn/(1 kΩ) - Is*expm1(-Vn/VT) = 0`. A 200-step scalar
bisection over `[-0.7 V, 0 V]` gives `Vn≈−0.3496263766218247 V`,
`Vp≈0.35037362337817524 V`, and diode current `≈0.7472467563503805 µA`.
The positive-to-ground resistor current is `+350.3736233781752 µA`, the
negative-to-ground resistor current is `−349.6263766218247 µA`, and the
positive-to-negative source current is `−350.3736233781752 µA`, so the source
supplies current. These values come from the scalar supernode reference, not
the MNA/Newton result. The circuit solve is checked at the default and explicit
50-update limits and after reversing element insertion order; solved nodes
must match within `2e-12 V`, branches within `2e-15 A`, and original-equation
componentwise backward error must be `<=1e-12`. The golden scalar voltage
check is `2e-15 V`, and its current checks are `2e-19 A` for the diode and
`2e-18 A` for resistors/source. These absolute bounds address binary64
rounding in this synthetic calculation, not physical uncertainty. This
fixed-temperature ideal-diode fixture excludes breakdown, charge, series
resistance, temperature dependence, and self-heating; it does not establish
general convergence for ungrounded source constraints.

Reference tests and tolerances for the current DC slice:

| Test | Reference equations and assumptions | Tolerance |
|---|---|---|
| 12 V resistor divider | `Vout=12×2kΩ/(1kΩ+2kΩ)=8 V`; series current `12 V/3 kΩ=4 mA`; source current is `−4 mA` in the documented positive-to-negative reference | `1e-12 V`; `1e-15 A` |
| Two-leg 12 V resistor bridge (production MNA) | Independent nodal solution `VA=120/17 V`, `VB=96/17 V`; branch currents `IV1=−39/4250 A`, `IRsa=21/4250 A`, `IRag=3/850 A`, `IRsb=18/4250 A`, `IRbg=24/4250 A`, `IRab=6/4250 A` for the stated branch directions. Checks supply/A/B KCL, componentwise residual, and reversed element insertion order using production `Circuit::solve_dc`. | `1e-12 V`; `5e-15 A` branch/KCL; componentwise backward error `<=1e-12` |
| Series voltage sources | The source constraints set intermediate/output nodes to `5 V`/`12 V`; a `1 kΩ` grounded load draws `12 mA`, and both source branch references report `−12 mA` | `1e-12 V`; `1e-15 A` |
| Current source and resistor | A `2 A` source directed node-to-ground in parallel with `4 Ω` gives `V=−IR=−8 V`; the resistor reference current is `−2 A` | `1e-12 V`; `1e-15 A` |
| Current-source-driven Shockley saturation-current sweep | One node is driven from ground by a `1 mA` current source and connected to ground through a fixed-`300 K` ideal diode with `n=1`. For `Is=[1e-3,1e-6,1e-12,1e-18] A`, independent inverse Shockley law `V=VT*ln1p(I/Is)` gives roots `[0.0179192407638041,0.17860512707939255,0.5357378640168374,0.8928964399849757] V`. The tangent-conductance ratio from zero-bias initialization to the root is exactly `1+I/Is`, spanning `[2,1001,1e9+1,1e15+1]`. Checks positive `1 mA` source/diode currents under ground-to-node / node-to-ground conventions, one-node KCL, default and explicit 50-update solves, reversed insertion, and original-equation componentwise residual for each `Is`. This synthetic algorithm/reference sweep is not a calibrated material or device operating envelope. | Golden roots `2e-15 V`; solver nodes `2e-12 V`; branch currents and KCL `2e-15 A`; componentwise residual `<=1e-12` |
| Reverse-saturation current-source Shockley reference | One node has a fixed-`300 K` ideal diode (`Is=1e-12 A`, `n=1`) and a current sink, both node-to-ground. For `f=[0.9,0.99,0.999]`, `Isink=f*Is`; independent inverse law `V=VT*ln1p(-f)` gives roots `[−0.0595264293323317,−0.119052858664663,−0.178579287996995] V`; tangent ratios are `1-f=[0.1,0.01,0.001]`. Checks `ID=−f*Is`, positive sink/negative diode signs, KCL, default and explicit 50-update solves, reversed insertion, and original-equation componentwise residual. The finite-root range is `0<f<1`; at `f=1`, `Is*exp(V/VT)=0` has no finite root. The focused endpoint regression returns `DcNewtonDidNotConverge` at the 50-update limit (`backward_error=9.643749239813843e−23`); this generic diagnostic does not prove nonexistence, which follows from the equation. These cases sample only ideal fixed-temperature no-breakdown behavior near the asymptote. | Golden roots `2e-15 V`; solver node `2e-12 V`; branch currents/KCL `3e-24 A` (3e-12 relative to `Is`); componentwise residual `<=1e-12` |
| Reverse Shockley roots with series resistance near and at the asymptote | One node has a fixed-`300 K` diode (`Is=1e−12 A`, `n=1`, `Rs=1e9 Ω`) and a node-to-ground sink. For `Isink=Is*(1−1e−12)`, the reference recomputes `ΔI=Is−Isink≈1.0000484358795393e−24 A`; it uses `Vj=VT*ln(ΔI/Is)`, `ID=−Isink`, and `Vterminal=Vj−Rs*Isink`. Checks both element orders, default/explicit 50-update solves, branch signs, gap-scaled KCL/current error, and original-equation residual. The baseline hit a rounded-current plateau `4.78764e−7 V` from the independent terminal root while reporting zero KCL; the split residual/tangent path now matches within `2e−12 V`. Edge coverage adds the exact no-source equilibrium `Vterminal=ID=0` for positive `Rs`, and the tiny sink `Isink=Is*1e−17` with independent root `VT*ln1p(−Isink/Is)−Rs*Isink`; both insertion orders and default/explicit-50 solves pass with terminal-voltage error `<=1e−33 V` and current/KCL error `<=1e−3*Isink`. At exact `Isink=Is`, the equation requires `exp(Vj/VT)=0` and has no finite root; the solver returns a Newton nonconvergence diagnostic for both element orders and option paths. These tests validate synthetic fixed-temperature ideal no-breakdown points only. | Near-asymptote terminal voltage `2e−12 V`, diode/sink/KCL error `<=1e−3*ΔI`; tiny-sink terminal voltage `1e−33 V`, current/KCL error `<=1e−3*Isink`; componentwise residual `<=1e−12` for solved results |
| Missing ground/floating nodes | A resistor-only network with no ground terminal reports missing reference; a grounded resistor plus a disconnected resistor pair reports the pair as floating | Exact diagnostic variants and node IDs |
| Ideal voltage-source loops | Parallel identical constraints are reported as redundant; parallel `5 V` and `6 V` constraints report a `−1 V` loop residual and are rejected as inconsistent | Exact diagnostic variant; `64 ε` scaled voltage comparison |
| Sparse LU pivot exhaustion | `[[1,0],[0,0]] x = [1,0]` has a structurally deficient pattern; faer 0.24.4 reports `SymbolicSingular { index: 1 }`, which the circuit wrapper maps to `SparsePivotNotFound { pivot: 1 }`. Source shows this variant in both supernodal and simplicial numeric pivot searches; symbolic setup returns `FaerError`. The numeric no-pivot result is not itself a rank proof. | Exact generic no-pivot variant and zero-based backend pivot index |
| Full-pattern rank-one sparse system | `[[1,1],[2,2]] x = [1,2]` is numerically rank one despite every coordinate being present; the observed faer path returns non-finite solution values | Exact `NonFiniteSolution` variant; non-finite values are rejected, with no numerical-rank claim |
| Mixed-scale MNA backward error | A 1 Ω load and `1e12 V` ideal source form a large MNA block; an independent 1 Ω/1 mA node is perturbed from `1 mV` to `1.1 mV`. Global normwise residual is about `3.3e-17`, while componentwise error is about `4.76e-2` | Must exceed `1e-12`; proves unrelated large equations cannot hide the small-block error |
| Fixed-temperature Shockley diode | Synthetic `0.7 V` source, `1 kΩ`, `Is=1e-12 A` at `300 K`, `n=1`; compare junction voltage to independent scalar bisection of the diode/load KCL equation | `2e-12 V`; branch currents `2e-15 A`; componentwise residual `<=1e-12` |
| Shockley diode with series resistance | Synthetic directly driven `48 V` diode, `Rs=10 Ω`, `Is=1e-12 A`, `n=1`, `T=300 K`; independent `[0 V,1 V]` junction bisection solves `Vj+Rs*Is*expm1(Vj/(n*VT))=48 V`. Checks terminal/junction voltage partition, branch/source signs, KCL, and componentwise backward error. Explicit `Rs=0` agrees bit-for-bit with the original API. | `2e-12 V`; branch/source currents `2e-12 A`; componentwise residual `<=1e-12` |
| Floating source constraint with a series Shockley diode | An ungrounded `0.7 V` source spans nodes with `1 kΩ` returns to ground; a ground-to-negative-node diode has `Rs=18 Ω`, `Is=1e-12 A`, `n=1`, `T=300 K`. Scalar `[0 V,1 V]` junction-voltage bisection of the supernode KCL gives `Vj≈0.3496131245487294 V`, `ID≈0.0007468638055416836 mA`, and `Vterminal≈0.3496265680972291 V`. Checks both nodes, all branch/source signs, each KCL row, source constraint, default/explicit 50-update solve, reversed insertion, and original-equation residual. | `2e-12 V`; branch currents `3e-15 A`; componentwise residual `<=1e-12` |
| Floating source with a near-reverse-saturation Shockley diode | Synthetic fixed-`300 K` circuit: an ungrounded `0.7 V` source, `1e16 Ω` returns at both terminals, and an N-to-ground diode `(Is,n,Rs)=(1e-12 A,1,18 Ω)` in parallel with a current sink. The sink is derived from target `Vj=−0.3 V`: `ID=Is*expm1(Vj/VT)≈−9.999908752323474e−13 A`, `VN=Vj+Rs*ID≈−0.30000000001799984 V`, `VP=VN+0.7≈0.39999999998200016 V`, and `Isink=−(VP/R+VN/R+ID)≈9.99980875232351e−13 A`. The independent reference bisects the reverse terminal-law current, then supernode KCL `(2VN+0.7)/R+ID(VN)+Isink=0` over the checked finite bracket `[−0.31 V,−0.29 V]`. Default/explicit 50-update solves and both element insertion orders check both node voltages, source constraint, ~`1e−17 A` resistor/source returns, ~`1e−12 A` diode/sink currents, signs, P/N and supernode KCL, and original-equation componentwise residual. This is one synthetic ideal fixed-temperature no-breakdown operating point; it does not establish general nonlinear convergence. | Node voltages `2e-12 V`; return currents `2e-28 A`; diode/sink currents `2e-24 A`; KCL `3e-24 A`; componentwise residual `<=1e-12` |
| 48 V fixed-temperature Shockley diode | Synthetic `48 V` source, `1 kΩ`, `Is=1e-12 A` at `300 K`, `n=1`; compare junction voltage and currents with independent scalar bisection over the finite `[0 V, 1 V]` KCL bracket. Default and explicit 50-update solves converge after source-aware initialization. | `2e-12 V`; branch currents `2e-15 A`; componentwise residual `<=1e-12` |
| Two unequal series fixed-temperature Shockley diodes | Synthetic `0.7 V` source, `1 kΩ`, and series pA-level `(Is,n)=(1e-12 A,1)` then `(1.01e-12 A,1)` at `300 K`; independent current bisection inverts both diode laws over `[0 A,0.7 mA]`, yielding `I≈0.750920340868340 µA`, drops `0.349753157632976 V`/`0.349495922026156 V`, and node voltages `0.699249079659132 V`/`0.349495922026156 V`. Default/explicit 50-update and reversed-insertion solves agree. The unit-aware secondary RMS residual merit also passes the more mismatched `(1e-12 A,1)`/`(2e-12 A,1.1)` series pair at `1.5 V/1 kΩ`, `0.7 V/100 kΩ`, and `48 V` with `1 MΩ`/`10 MΩ`; independent finite-bracket inverse-Shockley roots pin each current. Original componentwise eta remains the final gate, and a one-update limit cannot report convergence. This does not establish general nonlinear convergence. | `2e-12 V` for diode nodes/drops; `2e-16 A` for source/resistor/diode branches; componentwise residual `<=1e-12` |
| Two parallel fixed-temperature Shockley diodes | Synthetic `5 V` and `48 V` supplies through `1 kΩ`, with `(Is,n)=(1e-12 A,1)` and `(2e-11 A,1.5)` at `300 K`; compare junction and both branch currents with independent bisection of the summed diode KCL equation. The 48 V reference uses a finite `[0 V, 1 V]` bracket. Default and explicit 50-update solves converge after source-aware initialization. | `2e-12 V`; each branch/source/resistor current `2e-12 A`; componentwise residual `<=1e-12` |
| Current-source-driven parallel two-diode Shockley strings | A `10 mA` ground-to-common current source feeds a `1 kΩ` shunt and two unequal fixed-`300 K` series strings: A `(Is,n)=[(1e-12 A,1),(5e-13 A,1.2)]`, B `[(2e-11 A,1.5),(1e-10 A,1.3)]`. Independent inner current bisections invert each `Vstring(I)=Σ n_i VT ln1p(I/Is_i)`; an outer common-voltage bisection solves `V/R+IA(V)+IB(V)=Isource`. It gives `Vcommon≈1.3017551786295947 V`, string currents `IA≈5.970905977116681 mA` and `IB≈2.7273388442537313 mA`, and midpoint nodes `VA≈0.7198224105770367 V`, `VB≈0.5754098985673368 V`. Both insertion orders and default/explicit 50-update solves check every diode/source/shunt branch, all three node KCL rows, and original-equation componentwise error. This is a synthetic ideal fixed-temperature model; series resistance, breakdown, charge, and thermal coupling are excluded. | Scalar golden values `2e-14 V`, `2e-15 A`; solver nodes/drops `2e-12 V`, branch currents/KCL `2e-15 A`; componentwise residual `<=1e-12` |
| Current-source-driven parallel Shockley branches with series resistance | A `1 mA` source feeds a `1 kΩ` resistor and two unequal fixed-`300 K` diodes in parallel: D1 `(Is,n,Rs)=(1e-12 A,1,18 Ω)`, D2 `(2e-11 A,1.5,47 Ω)`. Inner bisection inverts each terminal law `V=n*VT*ln1p(I/Is)+Rs*I`; outer KCL bisection solves `V/R+I1(V)+I2(V)=Isource` on `[0 V, Isource*R]=[0 V,1 V]`. It gives `V≈0.5240479608004418 V`, `I1≈0.461415647244400 mA`, `I2≈0.01453639195515814 mA`, and `IR≈0.5240479608004418 mA`. Both insertion orders and default/explicit 50-update solutions check signs, branch values, KCL, and original-equation componentwise residual. This is synthetic fixed-temperature Shockley behavior only; breakdown, charge, heating, temperature-dependent properties, and calibrated-part accuracy are excluded. | Scalar golden node `2e-15 V`, branch currents `2e-18 A`; solver node `2e-12 V`, branch currents/KCL `2e-15 A`; componentwise residual `<=1e-12` |
| Two voltage-source branches feeding parallel Shockley diodes with series resistance | Synthetic `0.7 V/1 kΩ` and `0.35 V/2 kΩ` source branches feed two unequal fixed-`300 K` diodes: D1 `(Is,n,Rs)=(1e-12 A,1,18 Ω)`, D2 `(2e-11 A,1.5,47 Ω)`. Inner bisection inverts each terminal law; outer shared-node KCL bisection uses `[0 V,0.9 V]`, with strict opposite-sign endpoint residuals. It gives `V≈0.48714634760176523 V`, diode currents `≈0.138607108668363 mA` and `5.673369928988405 µA`, and source-resistor currents `≈0.212853652398235 mA` and `−68.5731738008826 µA`; the second source absorbs current. Both insertion orders and default/explicit 50-update solves check each source/diode sign, source and junction KCL rows, source voltage constraints, and original-equation componentwise residual. Synthetic fixed-temperature Shockley assumptions only; this is not calibrated-device evidence. | Scalar golden voltage `2e-15 V`, branch currents `2e-18 A`; solver voltage `2e-12 V`, branch/KCL values `2e-15 A`; reference eta `<=5e-15`, solved eta `<=1e-12` |
| Anti-parallel fixed-temperature Shockley diodes | Synthetic `5 V` source, `1 kΩ`, D1 junction-to-ground `(Is,n)=(1e-12 A,1)`, and reverse-oriented D2 `(2e-11 A,1.5)` at `300 K`; independent signed KCL bisection over `[0 V,1 V]` gives `Vj≈0.5741914978492981 V`, `ID1≈4.425808482150736 mA`, and reverse-biased `ID2≈-1.9999992580609133e-11 A` under its ground-to-junction reference. Default/explicit-50 and reversed insertion pass; D2 leakage is the ideal model's no-breakdown result, not a physical clamp validation. | `2e-12 V`; forward/load/source branches `2e-12 A`; reverse branch `2e-19 A`; componentwise residual `<=1e-12` |
| Anti-parallel Shockley diodes with series resistance | A `1 kΩ` resistor from a `±5 V` ideal source feeds opposing fixed-300 K diodes: D1 `(Is,n,Rs)=(1e-12 A,1,18 Ω)`, D2 `(2e-11 A,1.5,27 Ω)`. Nested independent scalar bisection inverts each terminal law from junction voltage, then solves the shared-node KCL for positive and negative source polarities. References: `Vnode≈0.6519970315237225 V` / `−0.8545096629845919 V`; D1/D2 currents `≈4.348002948476262e-3 A` / `−1.999999900233524e-11 A` for `+5 V`, and `≈−9.999999999999955e-13 A` / `4.145490336015425e-3 A` for `−5 V`. Checks both source polarities, both insertion orders, default/explicit 50-update paths, branch signs, each node KCL, and original-equation residual. | `2e-12 V`; conducting diode `3e-12 A`; reverse leakage `2e-19 A`; resistor/source `3e-15 A`; componentwise residual `<=1e-12` |
| Two-source parallel-diode line-search merit | Synthetic `0.7 V/1 kΩ` and `0.35 V/2 kΩ` ideal-source branches feed the unequal `(Is,n)` diode pair. Independent finite-bracket `[0 V,0.9 V]` bisection gives `Vj≈0.4852263145240733 V`; `V1` sources current and `V2` absorbs current. Default, explicit 50-update, and reversed element-order solves match the reference. A one-update limit reports `DcNewtonDidNotConverge` with max eta above tolerance, even though RMS line-search merit permits a row-wise tradeoff. The scalar reference has original-row eta `<=5e-15`. | Reference voltage/branch values `2e-15 V/A`; branch-sum KCL `2e-18 A`; reference eta `<=5e-15`; max eta `<=1e-12` on solved results |
| Stiff two-source parallel Shockley diodes | Synthetic fixed-temperature ideal law, `6 V/1 kΩ` and `2 V/1.5 kΩ` source branches, `(Is,n)=(1e-15 A,0.7)` and `(3e-15 A,0.8)`, `T=300 K`. Direct scalar KCL has finite opposite-sign residuals on `[0 V,1 V]`; bisection gives `Vj≈0.532420853551306 V`. Both source branch currents are negative under positive-to-negative source references. Default, explicit 50-update, and reversed insertion solves agree and pass the original componentwise residual gate. Excludes breakdown, charge, series resistance, temperature dependence, and self-heating. | Scalar golden root/branch currents `2e-15 V/A`; solver root `2e-13 V`, diode branches `2e-12 A`, resistor/source branches `2e-13 A`; scalar KCL sum `1e-16 A`; reference eta `<=5e-15`; solved max eta `<=1e-12` |
| Two-divider Shockley bridge | Two grounded `1 kΩ / 1 kΩ` dividers feed `(VsA,VsB)=(1.4 V,0.2 V)` and `(0.2 V,1.4 V)` source pairs and one `A→B` diode at fixed `300 K`, `Is=1e−12 A`, `n=1`. Independent Thevenin reduction gives `Δ=±0.6 V`, total `1 kΩ`, and monotone scalar bisection on the polarity-specific interval. Forward `(v,ID,VA,VB)≈(0.4807604616303607 V,1.19239538369639e−4 A,0.6403802308151805 V,0.1596197691848195 V)`; reverse `≈(−0.599999999 V,−9.99999999917e−13 A,0.1000000005 V,0.6999999995 V)`. Checks every branch sign/current, both-node/source KCL, default and explicit 50-update solves, reversed insertion, and componentwise eta. | Golden node/root `2e−15 V`, golden diode current `2e−18 A` forward / `1e−24 A` reverse; solved node/root `2e−12 V`, diode current `2e−15 A`, other branch values `2e−12 A`, KCL `2e−15 A`; componentwise residual `<=1e−12` |
| Ungrounded source with forward-biased Shockley diode | Synthetic `0.7 V` source between ungrounded `Vp`/`Vn`, separate `1 kΩ` resistors from both nodes to ground, and a ground-to-`Vn` diode with `(Is,n)=(1e-12 A,1)` at fixed `300 K`. Independent supernode KCL bisection over `[-0.7 V,0 V]` gives `Vn≈−0.3496263766218247 V`, `Vp≈0.35037362337817524 V`, diode current `≈0.7472467563503805 µA`, and source current `≈−350.3736233781752 µA`. Default, explicit 50-update, and reversed-insertion solves match node/branch references and pass original-equation componentwise eta `<=1e-12`. This covers one ungrounded source constraint; it does not establish general nonlinear convergence. | Scalar golden nodes `2e-15 V`; diode `2e-19 A`, resistor/source branches `2e-18 A`; solver nodes `2e-12 V`, branches `2e-15 A`; componentwise residual `<=1e-12` |

### Current-source-driven parallel Shockley branches with series resistance

The added synthetic fixture drives one node from ground with `I_source=1 mA`,
and connects a `1 kΩ` load plus two diode branches from that node to ground.
Both diodes are fixed at `300 K`: D1 uses `(Is,n,Rs)=(1e−12 A,1,18 Ω)` and
D2 uses `(2e−11 A,1.5,47 Ω)`. They are unequal branches with positive series
resistances; this is not manufacturer-calibrated device data.

The independent reference does not call the circuit solver or its diode
inversion. For each terminal voltage `V >= 0`, it separately bisects the
strictly increasing terminal law in branch current:

```text
Vt(I) = n * VT * ln1p(I / Is) + Rs * I
VT = 8.617333262145179e−5 V/K * 300 K
```

The inner current bracket is `[0, V/Rs]`: the terminal-law residual is
negative at zero for positive `V`, and positive at `V/Rs` because the
additional junction voltage is positive. The outer reference bisects the
shared-node equation

```text
V / 1 kΩ + I_D1(V) + I_D2(V) − 1 mA = 0
```

over the finite interval `[0 V, I_source*R_load]=[0 V,1 V]`. Its residual is
`−1 mA` at zero and positive at 1 V because the load current alone equals the
source current there while both diode currents are positive. The solution is
`V≈0.5240479608004418 V`, `I_D1≈0.461415647244400 mA`,
`I_D2≈0.01453639195515814 mA`, and `I_R≈0.5240479608004418 mA`.

The production DC solve is checked against the golden root and branch
currents, positive source/load/diode signs, node KCL, and the original-equation
componentwise backward-error gate. Default and explicit 50-update settings
run with both forward and reversed element insertion order. The regression
documents this topology only; it does not establish general Newton
convergence, reverse-breakdown behavior, charge storage, thermal feedback, or
device accuracy outside the fixed-temperature Shockley law.

### Two-source parallel Shockley branches with series resistance

This test combines the two-source parallel topology with nonzero series
resistance on both diode branches. Ideal sources of `0.7 V` and `0.35 V` feed
the shared node through `1 kΩ` and `2 kΩ`; two parallel fixed-`300 K` diodes
connect the node to ground. D1 uses `(Is,n,Rs)=(1e−12 A,1,18 Ω)` and D2 uses
`(2e−11 A,1.5,47 Ω)`. These are synthetic parameters, not calibrated parts.

The independent reference first bisects each diode's strictly increasing
terminal law in current:

```text
Vt(I) = n * VT * ln1p(I / Is) + Rs * I
VT = 8.617333262145179e−5 V/K * 300 K
```

For each `V >= 0`, the inner bracket `[0,V/Rs]` has terminal-law residuals
with opposite signs: the zero-current terminal voltage is zero, while the
upper endpoint has a positive junction drop in addition to the `Rs*I=V`
series drop.

The outer root solves the shared-node KCL

```text
(0.7 V − V) / 1 kΩ + (0.35 V − V) / 2 kΩ − I_D1(V) − I_D2(V) = 0
```

on `[0 V,0.9 V]`. Its residual is positive at zero because both source
branches inject current, and negative at `0.9 V` because both source branches
draw current from the node while both forward diode currents are positive.
The root is `V≈0.48714634760176523 V`, with `I_D1≈0.138607108668363 mA`,
`I_D2≈5.673369928988405 µA`, `I_R1≈0.212853652398235 mA`, and
`I_R2≈−68.5731738008826 µA`. Under the circuit's positive-to-negative source
current convention, V1 supplies current and V2 absorbs it.

The scalar reference computes original-row KCL residuals and obtains
componentwise backward error `<=5e−15`; source-node KCL and voltage-constraint
rows close algebraically. The circuit solve is checked at both nodes and all
branches, for both source/diode sign behavior and each KCL row, with default
and explicit 50-update limits in forward and reversed insertion orders. Scalar
golden bounds are `2e−15 V` and `2e−18 A`; solver bounds are `2e−12 V` and
`2e−15 A`, with solved componentwise backward error `<=1e−12`. These fixture
tolerances are numerical comparisons, not physical uncertainty claims. The
test establishes only this fixed-temperature Shockley topology. It excludes
reverse breakdown, charge storage, temperature-dependent diode properties,
self-heating, and general nonlinear convergence; it changes no solver policy.

### Two-divider Shockley bridge DC reference

The two-divider bridge test adds one further bounded DC reference. Each
grounded `1 kΩ / 1 kΩ` divider has Thevenin voltage `Vs/2` and resistance
`500 Ω`; looking between midpoint nodes gives differential Thevenin voltage
`Δ = (VsA−VsB)/2 = ±0.6 V` and total series resistance `1 kΩ`. For the diode
voltage `v = VA−VB`, the independent scalar reference bisects the monotone
equation

```text
Is * expm1(v / VT) − (Δ − v) / 1 kΩ = 0
VT = 8.617333262145179e−5 V/K * 300 K
```

on `[0 V, 0.6 V]` for `Δ=+0.6 V`, and `[-0.6 V, 0 V]` for `Δ=−0.6 V`. It
then recovers `ID` from the Shockley law and the two node potentials from
`VA=VsA/2−500 Ω*ID` and `VB=VsB/2+500 Ω*ID`. The forward reference is
`v≈0.4807604616303607 V`, `ID≈+1.19239538369639e−4 A`,
`VA≈0.6403802308151805 V`, and `VB≈0.1596197691848195 V`; the reverse
reference is `v≈−0.599999999 V`, `ID≈−9.99999999917e−13 A`,
`VA≈0.1000000005 V`, and `VB≈0.6999999995 V`. The reverse current is the
ideal model's no-breakdown leakage result.

The test-only circuit independently checks each divider resistor current,
both ideal-source branch signs, diode polarity, both midpoint KCL equations,
source-node KCL, and componentwise backward error. It runs each source pair
with default options, explicit `max_iterations=50`, and reversed component
insertion order; the two option paths must return equal results. Golden scalar
values use `2e−15 V` node/root and `2e−18 A` forward-current bounds (`1e−24 A`
for the reverse current), reflecting the 200-step binary64 bisection. Solved
node/root values use `2e−12 V`, twice the default absolute voltage-update
tolerance. Solved diode current uses `2e−15 A`; other branch values and the
independently restated KCL equations use `2e−12 A` and `2e−15 A`, respectively.
These are fixture-level comparison bounds for binary64 arithmetic and the
solver's declared convergence tolerances; they are not physical device
uncertainties. Solved original-equation componentwise backward error must be
`<=1e−12`. This verifies only the stated grounded two-divider topology and
fixed-temperature ideal Shockley equation. It does not test reverse
breakdown, charge storage, series resistance, temperature dependence,
self-heating, general bridge behavior, or general nonlinear convergence, and
it makes no solver-policy change.


The table above contains small DC analytical checks of stamping, polarity, and
structural diagnostics. Fixed-step RC, RL, and series-RLC references are
described below. These references do not choose a sparse backend for larger
networks.

## Fixed-step backward-Euler linear transient baseline

`LinearRlcCircuit` reuses the DC circuit's resistor, independent-source, node,
and ground conventions, and adds capacitors and inductors. The older
`LinearRcCircuit` identifier remains as a source-compatible alias. Capacitors
have explicit positive capacitance and initial terminal voltage; inductors
have explicit positive inductance and initial terminal current. Capacitance
is typed in farads, inductance in henries, and electrical/time state remains
`f64` SI. `run_backward_euler(dt, steps)` requires a finite positive fixed
timestep, a positive step count, and at least one reactive element. Every
returned sample is timestamped at the end of a completed step, beginning at
`dt`; the API does not fabricate a fully solved `t=0` node/branch sample.
Repeated calls restart from the declared initial capacitor voltages and
inductor currents. Ideal independent source values are assumed to be
established already at `t=0` and remain constant for the whole run; the API
does not apply a source step or model an impulsive current at startup. Initial
inductor currents must satisfy a zero-time algebraic MNA check before stepping.
That check treats the initial currents as prescribed branches, resistors and
current sources with their declared values, and ideal voltage sources plus
capacitor initial voltages as voltage constraints. Consistent redundant
source/capacitor constraints are reduced to an independent set. The initial
MNA must have a finite solution with componentwise backward error no greater
than `1e-12`; nonzero KCL residuals produce `InitialStateKclViolation`, while
linear-solve failures are preserved inside `InitialStateSolveFailure`.
`SparsePivotNotFound` is not enough to identify whether the initial-state
pattern is deficient or its numeric factorization failed. For example, a lone
inductor with a nonzero initial current has no branch to balance KCL, and even
a zero-current lone inductor has no determined voltage; both are rejected
before stepping. An inductor across an ideal voltage source and an RL circuit
with a resistive return have a determined initial state and are accepted. The
solver does not project inconsistent currents into a finite first-step voltage.
The first returned sample is still at the end of the first backward-Euler step.
The separate voltage-constraint check rejects inconsistent loops with a finite
voltage residual. Resistors are not
instantaneous voltage constraints, so an initial capacitor voltage may differ
from a voltage on the other side of a resistor. The weighted loop check uses
the same compensated path offsets and propagated cycle error bound as the DC
validator. The exact-zero cancellation and `+1 V` mismatch cases are covered
at both `1e16 V` and `1e30 V` source scales through transient initial-constraint
validation as well, including a large closing-source case. This only improves
constraint classification; it does not make an unrepresentable initial
voltage state solvable. The fixed-step `run_backward_euler` API assumes its
sources remain constant and rejects circuits containing waveform sources; the
separate bounded PWL runner is described below. Switching events are not
supported. Output capacity is reserved fallibly and a reservation failure
returns an error rather than panicking.

For a capacitor with positive-to-negative voltage `v_C`, positive branch
current flows from its positive terminal to negative terminal. Backward Euler
uses

```text
i_C[n] = C/dt * (v_C[n] - v_C[n-1])
g_C    = C/dt
```

The solver stamps `g_C` into the nodal matrix and the history term into the
right-hand side. For an inductor with positive-to-negative voltage `v_L` and
positive-to-negative current `i_L`, it uses

```text
v_L[n] = L/dt * (i_L[n] - i_L[n-1])
g_L    = dt/L
i_L[n] = g_L * v_L[n] + i_L[n-1]
```

The inductor is stamped as a Norton companion with conductance `g_L` and
history current `i_L[n-1]`. Capacitor and inductor currents are reported from
their respective discrete constitutive equations. Stored electric and magnetic
energy are reported as `½ C v_C²` and `½ L i_L²`. The sample also includes
node potentials, resistor/source/reactive-element branch currents, and the
componentwise MNA backward error. Its interval energy balance uses end-of-step
branch powers, consistently with backward Euler. With branch voltage and
current referenced positive-to-negative, source energy delivered is
`-dt Σ(v_source i_source)`, resistor energy is `dt Σ(v_R i_R)`, and storage
changes are the new minus previous capacitor and inductor energies. Backward
Euler's known numerical dissipation is reported separately:

```text
E_BE = Σ_C ½ C (v_C[n] - v_C[n-1])²
     + Σ_L ½ L (i_L[n] - i_L[n-1])²
residual = E_source_delivered - E_resistor - ΔE_capacitor - ΔE_inductor - E_BE
```

The terms describe the interval ending at the sample; the first interval
starts from configured initial conditions. `E_BE` is method-induced numerical
loss, not physical heat. Ideal sources can absorb energy, represented as
negative delivered energy. Hand-computable one-step RC and RL fixtures split
0.5 J source work into 0.25 J resistor energy, 0.125 J stored energy, and
0.125 J backward-Euler dissipation with zero residual. A capacitor discharging
into a current-source sink also checks that signed delivered energy is
negative. Additional RC, RL decay, and series-RLC samples bound the absolute
residual by `1e-12` times the sum of absolute balance terms, matching the
configured componentwise MNA solve tolerance. This fixture check includes
linear-solve residual as well as `f64` arithmetic; it is not an engineering
pass threshold. This per-step linear-circuit balance is not the battery/thermal
system ledger above, has no configurable assessment tolerance, and does not
establish model fidelity.

The RC analytical reference is a constant 12 V ideal source, 1 kΩ series
resistor, and 1 µF capacitor initially at 0 V, with `τ=RC=1 ms`. The expected
continuous voltage is `v_C(t)=12 V * (1-exp(-t/τ))`. At `t=10τ`, the regression
checks errors below `3.4e-4 V` for `dt=τ/10` and `3.0e-5 V` for `dt=τ/100`, and
verifies the finer step reduces error. These tolerances reflect the first-order
time-discretization error plus floating-point roundoff. Additional tests reject
mismatched initial voltages on parallel capacitors and a capacitor directly
across a mismatched ideal voltage source, while accepting mutually consistent
constraints. A sample-count allocation overflow also returns a typed error. A
separate test compares the `t=5τ`, `dt=τ/10` sample to the exact discrete
backward-Euler recurrence to `1e-11 V`, checks resistor/capacitor KCL current
agreement to `1e-14 A`, and checks the reported stored-energy equation.
Floating nodes, invalid capacitance/time steps, non-finite capacitor companion
conductance, and numerical-solve errors are reported explicitly. The API stores
every sample, with memory use growing with step count and circuit size; it is
not a sampled or streaming history API. Fallible vector reservation catches
unreservable counts, but it is not a fixed memory budget for very large yet
technically reservable runs.

The RL analytical reference is a constant 12 V ideal source, 2 Ω series
resistor, and 1 mH inductor initially at 0 A (`τ=L/R=0.5 ms`, `I∞=6 A`). The
exact discrete recurrence is `I[n]=I∞*(1-(1+dt/τ)^(-n))`; its `t=5τ`,
`dt=τ/10` result is checked within `1e-12 A`, with resistor/inductor/source
current sign checks and the stored-energy equation `½ L I²`. Continuous-
reference convergence at `t=10τ` checks errors below `1.1e-3 A` for
`dt=τ/10` and `1.6e-5 A` for `dt=τ/100`; these bounds cover first-order
backward-Euler truncation error with f64 roundoff negligible at the tested
scale. An initial-current decay case checks signs while energy decreases
through the resistor.

A series RLC step reference uses a 1 V source, 1 Ω, 1 H, and 1 F from zero
initial state. Its underdamped continuous current is
`i(t)=V/(L*ωd)*exp(-αt)*sin(ωd*t)`, with `α=R/(2L)` and
`ωd=sqrt(1/(LC)-α²)`. At `t=0.5 s`, tests compare `dt=0.01 s` and `0.005 s`
results to the continuous solution, require errors below `2.5e-3 A` and
`1.3e-3 A`, and verify current agreement through the series branches. The
bounds allow the expected first-order discretization error and roundoff.

The fixed-step runners do not localize discontinuous switching events or couple
to the battery model, and they are not SPICE-compatible. The sparse solver
backend remains provisional; backend bake-off and larger-network conditioning
work remain open.

## Adaptive linear backward-Euler stepping

`AdaptiveBackwardEulerOptions` provides explicit `initial_step`,
`min_trial_step`, and `max_trial_step` bounds, separate positive absolute
voltage and current tolerances, a positive dimensionless relative tolerance,
and a rejection limit. The minimum and maximum apply to a step-doubling trial
span; each accepted trial emits two actual backward-Euler half-step samples.
An exact final-time or PWL-knot synchronization span may be shorter than the
minimum. If that shortened span, or an ordinary trial at the minimum, fails
the error test, the runner returns an error instead of silently taking a
smaller step. The interval must also have a representable midpoint so both
accepted backward-Euler half steps advance simulation time; otherwise the
runner reports step underflow. Times and tolerances must be finite and positive,
and the initial trial span must lie between the bounds. The rejection limit
allows the configured number of rejected spans at one simulation time; if a
subsequent retry is rejected, the runner returns a clear error.

`LinearRlcCircuit::run_adaptive_backward_euler` handles constant independent
sources. `run_adaptive_backward_euler_with_waveforms` handles bounded PWL
voltage and current sources, rejects runs beyond source coverage, and caps each
trial at the next exact knot or requested end time. Source values are evaluated
at both half-step endpoints. Neither method synthesizes a `t=0` sample.

For each proposed span `H`, the runner computes one full backward-Euler step
and two independent half steps from the same committed starting state. It
compares the coarse and fine endpoint node voltages, capacitor terminal
voltages, and branch currents using the dimensionless maximum norm
`|x_fine - x_coarse| / (atol_quantity + rtol * max(|x_fine|, |x_coarse|))`;
voltage and current observables use their corresponding typed absolute
tolerance. Explicit capacitor terminal voltage checks prevent a large
common-mode node voltage from masking a differential capacitor-state error.
The BE first-order step-doubling difference estimates the fine
solution's local error. A bounded `0.9 * error_norm^(-1/2)` controller proposes
the next span, with growth and rejection factors capped to avoid abrupt
changes. MNA solve errors propagate; they are not treated as ordinary
truncation-error rejections.

Only accepted fine paths are committed or returned. Both midpoint and endpoint
samples are retained, and each has its own actual half-step energy balance,
including backward-Euler numerical dissipation. Rejected coarse and fine
attempts do not enter the sample history or energy ledger. PWL source work
continues to use endpoint quadrature `-h * v_n * i_n` on each accepted
half-step; this closes the discrete ledger but approximates continuous work
for a varying source. The adaptive error estimate is not an energy term.

This is local step control for the linear backward-Euler circuit path. It is
not a global error guarantee, a stiffness detector, an event-localization
method for unknown switch times, or a general DAE solver. The linear runner
also accepts scheduled finite-resistance switches. The Shockley path has
separate fixed and adaptive runners. An independent 12 V, 1 kΩ, 1 µF RC reference checks the
continuous charging solution `V_C(t) = 12 * (1 - exp(-t/(RC)))` at 10 ms;
tighter typed tolerances reduce its endpoint error, while every accepted
half-step retains a checked energy residual. A mixed voltage/current PWL
fixture verifies exact knot insertion and per-sample ledger closure.

## Bounded piecewise-linear source transients

`PiecewiseLinearVoltageWaveform` and `PiecewiseLinearCurrentWaveform` store
owned sequences of typed `(Seconds, Volts)` and `(Seconds, Amps)` knots. Each
requires at least two knots, a first time exactly at zero, finite nonnegative
times in strictly increasing order, and finite source values. The SI wrappers
already reject nonfinite scalar inputs; the waveform constructors also check
their time/domain invariants. Interpolation is continuous and linear between
knots. Discontinuous steps and extrapolation are not supported. Waveform
sources can be added to either `LinearRlcCircuit` or `ShockleyRlcCircuit`;
each underlying source stores its waveform's `t=0` value so the existing
initial capacitor/source consistency checks and KCL check still apply.

`run_backward_euler_with_waveforms(max_step, end_time)` requires positive,
finite bounds and rejects an end time beyond any voltage or current waveform's
final knot. It unions all source knots inside the run with nominal endpoints anchored at
`n * max_step` from `t=0`, then appends `end_time`. Thus a step does not cross a
source slope change; for `max_step=0.3 s`, a knot at `0.5 s`, and a `1 s` end,
the sample times are `0.3, 0.5, 0.6, 0.9, 1.0 s`. It does not synthesize a
`t=0` sample. All capacitive/inductive companions and the energy report use
the actual interval `h = t_n - t_(n-1)`, including shortened intervals around
knots and at the final time. Distinct knot and nominal times are not merged by
an ULP tolerance; if they are adjacent representable values, the schedule
contains the resulting short interval and ordinary numerical checks may reject
an unresolvable solve.

Each ideal voltage source is stamped with its interpolated endpoint voltage;
each ideal current source injects its interpolated endpoint current and reports
the same value as its branch current. Source work uses the same backward-Euler
endpoint quadrature as constant sources, `E_source = -h * v_n * i_n`, where
branch current is positive into the source's positive terminal. For a current
source oriented ground-to-node, positive injected current therefore contributes
positive delivered energy. This is consistent with the discrete MNA energy
balance and its separately reported backward-Euler dissipation; it is an
approximation to the continuous work of a varying source over the interval.
It does not integrate PWL source work exactly. The legacy fixed `(dt, steps)`
runner returns an explicit error for circuits containing either kind of PWL
source instead of silently ignoring its waveform.

Two independent RC references use a `1 kΩ` resistor and `1 µF` capacitor,
initial voltage zero, `max_step=0.3 s`, and `end_time=1 s`. The voltage-source
fixture has knots `(0 s, 0 V)`, `(0.5 s, 1 V)`, `(1 s, 0 V)`; its five source
values and exact knot insertion are checked against the scalar backward-Euler
recurrence. The current-source fixture drives ground-to-node with knots
`(0 s, 0 A)`, `(0.5 s, 1 mA)`, `(1 s, 0 A)` and checks
`v_n = (I_s,n + (C/h_n) v_(n-1)) / (1/R + C/h_n)`, source-current polarity,
and KCL. Both references compare node voltage/current, resistor heat,
capacitor stored-energy change, known backward-Euler numerical dissipation,
and per-step MNA residual. A mixed-source circuit with different voltage and
current knot times verifies both maps share the merged exact-knot schedule.
The recurrence comparisons use an absolute `2e-13` value tolerance for
voltage/current quantities, and each energy-term comparison uses an absolute
`2e-16 J` tolerance to cover binary64 operation roundoff at these fixture
scales.
The fixed-step waveform runner stores every emitted sample and is not
streaming; large requested sample counts can fail allocation explicitly. The
adaptive runner also retains all accepted half-step samples and can likewise
fail allocation explicitly.

The same bounded waveform runner is available on `ShockleyRlcCircuit` and
passes its endpoint source maps into the fixed-temperature nonlinear solve.
It uses the default safeguarded-Newton options and the same exact-knot schedule
as the linear-only path. The nonlinear model still excludes diode junction
capacitance and charge storage, reverse breakdown, temperature dependence,
self-heating, and switching events. For varying sources the reported energy
balance uses endpoint quadrature; it closes the discrete backward-Euler ledger
but does not integrate continuous PWL source work exactly.

Two additional scalar references validate the nonlinear path. The PWL voltage
fixture uses a `1 kΩ` source resistor, `1 µF` capacitor, and a fixed-300 K
`Is=1e-12 A`, `n=1` Shockley diode with `18 Ω` series resistance. Source knots
are `(0,0 V)`, `(0.25 ms,1 V)`, `(0.55 ms,1.4 V)`, and `(1 ms,1.4 V)`;
`max_step=0.2 ms`, `end_time=0.9 ms`. For each scheduled endpoint, an independent
inner bisection solves `Vterminal = Vj + Rs Is expm1(Vj/(n VT))`, and an outer
bisection solves capacitor BE KCL. Node/source/diode/resistor/capacitor
currents, original-equation backward error, source delivery, resistor heat,
separate junction and series-resistance heat, capacitor storage, BE dissipation,
and residual are checked. The PWL current fixture is ground-to-node with a
`1 kΩ` resistor, `1 µF` capacitor, and ideal fixed-temperature Shockley diode;
the source knots are `(0,1 mA)`, `(0.4 ms,0.8 mA)`, `(1 ms,0 A)`, and the
initial capacitor voltage is independently bisected from DC KCL. Its transient
endpoints are compared with an independent scalar BE KCL bisection and the same
signed branch and energy checks. These references validate the implemented
fixed-temperature models, not real-diode transient charge or switching
physics.

## Fixed-temperature Shockley backward-Euler transient slice

`ShockleyRlcCircuit` is a separate transient API with fixed-step constant-source
and bounded PWL-source runners. It supports the fixed-temperature Shockley law
with zero or positive lumped series resistance alongside resistor, source,
capacitor, and inductor elements. It reuses the
existing safeguarded DC Newton/MNA solver on the exact backward-Euler companion
network. A capacitor with previous terminal voltage v_prev becomes a resistor dt/C in parallel
with a history current source −(C/dt) v_prev; an inductor with previous current
i_prev becomes a resistor L/dt in parallel with a history source i_prev. The
capacitor and inductor branch currents reported in samples are reconstructed
from their discrete constitutive equations. LinearRlcCircuit continues to
reject a Shockley diode.

At t=0, every Shockley diode terminal voltage difference must be fixed by the
weighted ideal-voltage constraint graph formed from ideal voltage sources and
explicit capacitor initial voltages. The initial diode current at that known
voltage participates in the initial algebraic KCL check. If a diode's initial
terminal voltage is not fixed by those constraints, the run returns
InitialDiodeVoltageUndetermined; the API does not guess or project an initial
state. Inconsistent ideal voltage/capacitor loops, impossible initial inductor
KCL, and singular initial states remain errors.

For a Shockley branch, end-of-step terminal work splits into junction heat and
series-resistance heat using `Vt = Vj + Rs*I`:

```text
E_junction = dt * Σ(Vj[n] * I[n])
E_Rs       = dt * Σ(Rs * I[n]²)
```

Both terms remain separate from declared-resistor heat, reactive stored-energy
change, and backward-Euler numerical dissipation. The per-step balance is

E_source - E_resistor - E_junction - E_Rs
    - ΔE_capacitor - ΔE_inductor - E_BE = residual,

where E_BE = Σ_C ½ C (ΔV_C)² + Σ_L ½ L (ΔI_L)². Source work, resistor heat,
and both diode heat terms use the same end-of-step current quadrature as the
companion equations. Both terms are nonnegative for the fixed-temperature
Shockley junction and nonnegative `Rs`; a negative computed junction term is
an explicit energy-accounting error. The residual
includes the original-equation nonlinear MNA backward error and floating-point
energy summation.

The reference regression uses a 1 V ideal source, 1 kΩ series resistor, and a
1 µF capacitor in parallel with an ideal Is=1e−12 A, n=1, 300 K Shockley
diode, with initial capacitor voltage 0 V. For every 100 µs step in a 10-step
run, an independent monotone scalar bisection solves

(C/dt)(V[n]−V[n−1]) + (V[n]−V_s)/R + Is·expm1(V[n]/(n V_T)) = 0,

on [0 V, V_s]. The test compares node voltage and diode, resistor, capacitor,
and source currents; checks KCL and nonlinear componentwise backward error
<=1e−12; and independently checks source delivery, resistor heat, diode
conduction heat, capacitor storage change, and backward-Euler dissipation.
Node voltage and branch currents are compared at 2e−12 V and 2e−15 A; each
energy term at 2e−19 J. This validates the declared discrete BE model only,
not the continuous-time diode/RC trajectory. A second 12-step reference uses
`Rs=18 Ω`; each step independently bisects junction voltage in
`(C/dt)*(Vj+Rs*I−Vprev) + (Vj+Rs*I−Vs)/R + I = 0`, then compares terminal
voltage, all branch currents, junction heat, series-resistance heat, capacitor
storage change, backward-Euler dissipation, and the conservation residual. It
uses the same `2e-12 V`, `2e-15 A`, and `2e-19 J` fixture tolerances as the
zero-resistance reference.

The fixed-step constant-source runner excludes diode capacitance and charge
storage, reverse breakdown, temperature-dependent diode properties,
electrothermal feedback, switching events, and unconstrained initial diode
voltage differences. Its PWL variant supports only continuous, bounded source
waveforms with endpoint work quadrature. Neither establishes general nonlinear
transient convergence or SPICE equivalence.

## Adaptive fixed-temperature Shockley transients

`ShockleyRlcCircuit` also exposes `run_adaptive_backward_euler` and
`run_adaptive_backward_euler_with_waveforms`, plus explicitly named variants
that accept `DcNewtonOptions`. These methods use the same local full-step versus
two-half-step estimator and typed voltage/current tolerance norm as the linear
runner, while enabling the existing fixed-temperature Shockley solve for every
coarse and fine step. The nonlinear solver options are the same for all three
trial solves. MNA/Newton failures propagate directly; timestep adaptation does
not reinterpret nonlinear convergence failure as ordinary truncation error.

Only accepted fine paths are returned. Each accepted trial emits two actual
half-step samples, and its energy ledger separately records source delivery,
resistor heat, junction heat, series-resistance heat, reactive storage change,
backward-Euler numerical dissipation, and residual. PWL source work continues
to use endpoint quadrature for each accepted half-step. The estimate remains a
local step-control signal, not a global error guarantee or a general nonlinear
DAE solver.

The nonlinear RC reference uses a 1 V source, 1 kΩ series resistor, 1 µF
capacitor, and a fixed 300 K Shockley diode with `Is=1e-12 A`, `n=1`, and
`Rs=18 Ω`. Every returned half-step is checked against an independent scalar
bisection of the backward-Euler KCL equation, carrying terminal capacitor
voltage `Vj + Rs*I` between steps. Branch signs, MNA error, each energy term,
and residual are checked. Loose and tight adaptive runs are compared with a
separate 0.1 µs scalar BE recurrence to show tolerance refinement for this
fixture; this fine discrete reference is not an exact continuous-time
solution. A mixed nonlinear fixture uses distinct voltage and current PWL
knots, checks exact synchronization and coverage errors, and retains a ledger
residual at every accepted sample. Tests also verify minimum-step rejection
and explicit Newton failure propagation.

The adaptive Shockley path retains the fixed-temperature ideal diode limits:
no junction capacitance or charge storage, reverse breakdown, temperature
dependence, electrothermal feedback, or switching events. It does not extend
the model to general nonlinear DAE or SPICE behavior.

## Methods to investigate by phase

| Need | Candidate method | Gate for adoption |
|---|---|---|
| reference ODE test | Forward Euler | Only a low-order baseline, with timestep convergence documented |
| simple smooth thermal dynamics | midpoint / RK methods | Compare to analytic cooling and energy residual |
| stiff lumped thermal or larger linear circuit | backward Euler / trapezoidal | Demonstrate stability and convergence; document numerical damping |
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
| Coupled wire heating/convection | 48 V source, 0.08 Ω internal resistance, 1 Ω load, two symmetric 10 m AWG 12 copper wires, ambient/initial 25 °C, `h=10 W/(m²·K)`, 100 s step. Independent scalar bisection couples circuit current to each wire's analytic average temperature and linear `R(T)` law; both wires use the same symmetric reference | `1e-9 A`; average/end temperatures `1e-8 °C`; resistance `1e-12 Ω`; power `1e-8 W`; ledger electrical terms `1e-5 J`; wire stored/ambient/Joule closure `1e-6 J`; whole residual `1e-7 J` |
| Linear resistance | `R(100 °C) = R(20 °C)[1 + 0.00393×80]` for the Copper IACS effective wire-resistance coefficient | 1e-12 Ω |
| Aluminum profile resistance | Independently expanded AWG 12 geometry, `rho20 = 28.2e-9 Ω·m`, and `alpha_R = 0.00408 K^-1` at 80 °C within the declared 20–100 °C range; verifies implementation consistency, not source accuracy | 1e-12 Ω |
| Newton cooling | `T(t)=Ta+(T0−Ta)e^(−hA t/C)` with zero generation; a 100 J/K node, 5 W/K conductance, 100 °C initial, 20 °C ambient, and 10 s step | 1e-12 °C endpoint/average and 1e-12 J integrated heat |
| SOC decrement | Independently expanded AWG area and Copper IACS `R20` resistance equation, with nearly constant current over 1 µs | 1e-8 A and 1e-15 SOC |
| Fixed-step convergence | One-hour reduced model at 20 s and 5 s maximum steps; comparison is a convergence check, not absolute accuracy | 1e-6 SOC and 1e-4 K endpoint temperature |
| Clock representation | Repeated 0.2 s steps from zero to 10 s and a 0.2 s step at 1000.1 s; endpoint addition is binary64 and the accepted represented-interval error is capped at 1e-9 relative | Run completes without a clock error and ends at or within one ULP below 10 s; at 1000.1 s the exact 0.2 s request advances; a 1.25 s request at 2^53 s is rejected before state mutation |
| Long-horizon SOC cutoff | Default demonstration model, 1 s maximum step, Run Until 100000 s; event time is a deterministic implementation baseline, not an independent analytical result | SOC cutoff at 34344.32257497555 s ±1e-8 s; 34345 reports; cutoff, final-state, and final-report times agree |
| Localized SOC-cutoff energy | 48 V, 0.1 Ah, initial SOC 1, cutoff SOC 0.5, 1000 s requested step; independent electrical and wire energy terms use the shortened report interval; chemical decrease also compared with `Voc × capacity × 3600 × SOC decrease` | Per-ledger term and residual `<=1e-7 J`; SOC-derived chemical energy difference `<=5e-6 J`, based on the 1e-9 s event bracket and a conservative 48 A bound |
| Localized voltage-cutoff energy | 42 V terminal cutoff, 2 Ω internal resistance, two 100 m AWG 22 copper wires initially at 190 °C, 1 Ω load, 1000 s requested step; independently reconstruct all ledger terms from the localized report interval and average temperatures | Per-ledger term, wire Joule/thermal balance, and residual `<=1e-7 J`; event, report, and final-state times agree |
| Repeatability | Identical material/configuration, initial state, end time, and fixed step | Exact equality of the resulting Rust state/report values |
| Energy closure | A step with changing wire temperature and resistance, plus a one-hour run | 1e-8 J one-step residual; 1e-7 J one-hour residual |

These tests use source-linked named profiles, but they validate implementation consistency against the declared reference equations, not lot-specific material accuracy or the complete thermal model. The aluminum temperature coefficient combines a Kanthal coefficient magnitude with the positive sign inferred from NIST's rounded positive absolute slope; this remains a provisional profile assumption. The one-hour CLI run is also measured manually; wall-clock timing is not asserted in a unit test because that would be machine-dependent.

See [Experiment 4](experiments.md) for switched RC/RL/RLC transients and the independent ngspice comparison.
