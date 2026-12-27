# Headless physical experiments and development results

From the repository root, run `bash experiments/run.sh` for the Rust
tests and time series. The runner prints its fresh output directory.
Use `bash experiments/run.sh --references` to also reproduce the Python,
SPICE and finite-element comparisons. This needs Python with NumPy,
SciPy and scikit-fem 12.0.2 plus ngspice on PATH (tested with 47).
The reference scripts expect the default workspace target directory.
The individual commands below support rerunning a single experiment.
The integrated run passed 381 workspace tests, the release cases and all
seven Python reference drivers. The isolated workbench passed 378 tests.
Formatting, workspace compilation and strict all-target Clippy passed.
Only the reference checks below establish physical evidence.

These fixtures use synthetic parameters and
nominal materials. References test equations and integration. There is no
experimental calibration. See the [baseline audit](physics-audit.md) and
[ordered prerequisites](roadmap.md).

```sh
cargo build --locked --release -p electrocad-cli -p electrocad-simulation --bins
cargo test --locked -p electrocad-simulation --tests -- --nocapture
cargo test --locked -p electrocad-cli --test project_runner
python3 docs/benchmarks/discharge_reference.py
python3 docs/benchmarks/electrothermal_reference.py
```

The Python references use NumPy and SciPy (tested with SciPy 1.18.1).
They integrate the continuous equations independently with DOP853. Rust
tests contain reference values so the workspace runs without Python.
Timings below are elapsed release process times on a Ryzen 7 2700X,
median of five runs after one warmup, including startup and CSV writes
to /tmp, excluding compilation, project generation and reference runs.

## 1. Discharge through routed conductors

```sh
target/release/electrocad --project experiments/discharge.json \
  --duration-seconds 20 --step-seconds 0.125 --output /tmp/ec-experiment1.csv
```

[Saved design](../experiments/discharge.json) with two 10 m copper AWG 12
routes, 2 Ω load, internal resistance 0.08 Ω, capacity Q = 360 C,
initial SOC z = 1, cutoff at 40 V or z = 0.05, air and wires initially
25 °C, fixed ambient and h = 10 W/(m² K). Bare copper diameter
d = 0.127 mm × 92^((36−AWG)/39), A = πd²/4, S = πdL.
R = 1.7241e−8 L/A × [1 + 0.00393(T°C−20)] Ω per wire.
Thermal capacity is 8890 kg/m³ × AL × 385.1 J/(kg K).
The material range is 0–200 °C for this profile.

[Solver](../crates/simulation/src/lib.rs) and [project format](project-format.md)
use U(z) = 36 + 12z V, I = U/Rtotal positive on discharge, dz/dt = −I/Q,
Vterminal = U − 0.08I. At fixed step-average resistance I decays
exponentially at rate 12/(Q Rtotal). Integrate I and I² analytically,
including the constant-OCV limit. Iterate the resistance at mean wire
temperature with the thermal solution. Use endpoint resistance for sampled
I, J = I/A, IR, I²R and cutoff. Clip depletion before evaluating the
remainder. Search for terminal cutoff with a bounded scan, local minima
and bisection. Extremely short valleys or grazing events can escape detection.

Chemical decrease = Q(z_start−z_end)(U_start+U_end)/2. Subtract load work,
internal battery heat, wire heat storage and signed heat rejected to ambient.
With V6 polarization also subtract branch heat and capacitor energy change.
Wire Joule heat is an internal transfer. `interval_*` columns apply to one
accepted step. Other energies are cumulative. The signed residual equals
input minus output minus change in storage. Its absolute value is also
divided by the sum of absolute ledger terms, zero for a quiescent ledger.
The project test checks 1 nJ absolute and 1e−11 normalized closure for this
case, allowing binary64 rounding and termination of the coupled iteration.

77 rows in 10.4 ms. At 9.5156328283 s the first voltage cutoff was 40 V,
I = 18.98426976 A, z = 0.45989513, T = 26.82122178 °C.
8702.911463 J supplied, 7960.084183 J at the load, 318.403367 J internal
heat, 412.605552 J stored in wire and 11.818361 J to air.
Residual −3.169e−12 J, normalized 1.821e−16, largest absolute interval
4.19e−13 J.

[Independent checks](../crates/simulation/tests/discharge_reference.rs)
include the nearly isothermal exponential and DOP853 cutoff 9.51563284133 s.

| Step (s) | Absolute cutoff error (s) | Wire error (K) | Load work error (J) |
|---:|---:|---:|---:|
| 1 | 8.047e−7 | 2.493e−5 | 1.042e−5 |
| 0.5 | 2.083e−7 | 6.453e−6 | 2.333e−6 |
| 0.25 | 5.208e−8 | 1.613e−6 | 5.834e−7 |
| 0.125 | 1.302e−8 | 4.033e−7 | 1.458e−7 |

The hot-wire cutoff previously reported 312.504 s against quadrature
93.23742548 s. Correcting the sampled state reduced the error to 1.415 s
on the 1000 s trial and 37.4 µs at 0.5 s. The asymmetric case catches the
first crossing near 19.298 s before recovery near 270.118 s. A coarse
early-depletion polarization case missed 1 ppm capacitor energy accuracy
(1.413e−5 J error). Refining to 0.05 s reduced this to 1.813e−7 J.
A small balance residual alone cannot certify event or waveform accuracy.
Affine OCV and polarization are separate options. No chemistry, charging
or simultaneous fit of both effects is implied.

## 2. Electrothermal feedback

```sh
target/release/electrocad-sim --capacity-ah 250 --load-ohm 2 --wire-length-m 0.5 \
  --wire-conductivity-w-m-k 400 --wire-emissivity 0.6 \
  --battery-heat-capacity-j-k 1000 --battery-conductance-w-k 2 \
  --duration-seconds 3600 --step-seconds 1 --output /tmp/ec-thermal-1.csv
```

Same air, convection, initial conditions, copper, gauge, load, cutoffs
and internal resistance as case 1. Flat 48 V to allow thermal equilibrium,
250 Ah, 0.5 m per wire. Initial battery temperature 25 °C.
[Boundary model](../crates/simulation/src/electrothermal.rs) uses
C dT/dt = ⟨I²⟩R − G(T−Ta) with G = hS + 4kA/L +
εσS(T+Ta)(T²+Ta²). Radiation uses absolute kelvin, ε = 0.6,
[σ = 5.670374419e−8 W/(m² K⁴)](https://physics.nist.gov/cuu/Constants/Table/allascii.txt)
and a large enclosure at ambient. Two half-length paths to ideal fixed
ends give the conduction term with k = 400 W/(m K). These are test inputs.
Iterate mean temperature, radiative conductance, resistance and mean Joule
power. Each frozen linear thermal solve uses an exponential with a series
limit near zero conductance. At h = 1e−16 the earlier 0.08430 J loss fell
to −4.89e−14 J residual in the one-second default control.

Battery heating obeys 1000 dTb/dt = ⟨I²⟩Rb − 2(Tb−Ta) in SI, plus
polarization resistor heat when active. The battery temperature does not
change its coefficients. `system_*` replaces the inner ledger's battery
heat loss by battery storage and cooling. Sum convection, conduction and
radiation once. The extra thermal inputs are run parameters. No insulation,
spatial temperature gradient or contact resistance is resolved.

[Analytical tests](../crates/simulation/tests/thermal_boundary.rs) check
adiabatic heating, cooling and heat balance. [Continuous reference checks](../crates/simulation/tests/electrothermal_reference.rs)
bound each interval and total by 1 nJ + 1e−11 times chemical decrease and
normalized error below 1e−11, allowing cancellation in temperature differences.
At 100 s DOP853 gives 41.52919182 °C. Absolute wire errors at steps
20, 10, 5 and 2.5 s were 1.954e−3, 4.881e−4, 1.220e−4 and 3.050e−5 K.
All three heat transfers show the same second-order trend.

3600 rows in 46.1 ms. At one hour I = 23.011864 A, SOC = 0.90795178,
wires 52.71391871 °C within 1e−9 K of the steady heat-balance root,
battery 46.16602294 °C still approaching 46.18183459 °C under sustained drive.
Chemical decrease 3976482.965 J, load 3812793.399 J, battery storage
21166.023 J, battery cooling 131345.713 J, wire storage 313.935 J,
convection 6237.526 J, end conduction 2048.429 J and radiation 2577.939 J.
System residual −2.534e−7 J, normalized 3.186e−14, peak interval
1.059e−11 J. Each cumulative thermal transfer agreed within 0.1 mJ.

## 3. Geometry-dependent magnetic field

```sh
cargo test --locked -p electrocad-geometry winding
cargo test --locked -p electrocad-electromagnetics --test field_grid -- --nocapture
cargo run --locked -q -p electrocad-cli --example winding_project -- 64 >/tmp/ec-winding.json
target/release/electrocad --project /tmp/ec-winding.json --duration-seconds 2 \
  --step-seconds 0.5 --output /tmp/ec-coil.csv \
  --field-grid -0.02,-0.02,0.03,0.01,0.01,0.01,5,5,5 \
  --outbound-current-direction along --return-current-direction along \
  --magnetic-field-output /tmp/ec-grid.csv
```

The [generator](../crates/cli/examples/winding_project.rs) uses the battery,
thermal inputs, gauge and load of case 1. A 10-turn helix of radius
0.05 m and pitch 0.01 m starts at (0.05,0,0) and rises along +Z. An
explicit return via x = 0.15 m closes the route. Stored order defines
positive current in both. [Chords](../crates/geometry/src/winding.rs)
determine both resistance and field. In unbounded vacuum evaluate
B = μ₀I/(4π) ∫ dl × r/|r|³ analytically on each segment and sum at
[grid points](../crates/electromagnetics/src/grid.rs). Singular observations
carry error status. The CLI streams one frame per accepted endpoint.

[Analytical tests](../crates/electromagnetics/tests/field_grid.rs) check
right-hand signs and distance dependence. At perpendicular distance x from
the midpoint of a wire with half-length h, multiply μ₀I/(2πx) by
h/√(h²+x²). Peak relative finite-wire error 2.22e−16, infinite-wire error
1.25e−9 at h = 10 km. For a ring use μ₀IR²/[2(R²+z²)^(3/2)].
For a helix integrate this expression along z at one turn per pitch.
At 16/32/64/128 segments per turn the peak relative axial errors were

| Reference | 16 | 32 | 64 | 128 |
|---|---:|---:|---:|---:|
| 0.1 m radius ring | 0.01803 | 0.004500 | 0.001125 | 0.0002811 |
| 20 turns, 0.02 m radius, 0.002 m pitch | 0.01386 | 0.003447 | 0.0008605 | 0.0002150 |

The 400-turn, 0.8 m long, 0.01 m radius helix at 3 A gave 1.884368 mT
at center, 3.119e−4 below μ₀NI/length in relative terms, within 5.02e−7
of the finite axial result. The test bounds discretization below 1% of
the physical end correction.

500 samples in 67.5 ms. At (0,0,0.05) m Bz decreased from 2.017410 to
1.969883 mT between 0.5 and 2 s including the return. Circuit residual
+1.757e−13 J, normalized 4.128e−17, peak interval 7.15e−14 J. These
snapshots assume prescribed current with no field feedback, inductive
storage, finite wire radius, core or eddy currents. The residual covers
only the discharge. No field energy was added to that balance.

### Workbench scope and verification

Open the generated project, run it, use the existing magnetic probe at
(0,0,0.05) m with both routes along their vertices. The fixed-length arrow
shows direction. Read magnitude from the probe or CSV. The
[renderer test](../prototypes/workbench-ui/src/viewport.rs) checks actual
discharge fields through arrow vertices in both directions for the parallel
wire fixture. No live desktop or GPU readback was checked. The only production
workbench edits correct the displayed and spoken battery model in Experiment
1 so a V7 project can be inspected accurately. No new controls or rendering
behavior.

```sh
CARGO_TARGET_DIR="$PWD/target/workbench-ui" cargo test --locked \
  --manifest-path prototypes/workbench-ui/Cargo.toml magnetic_probe
```

## 4. Switched RC, RL and RLC transients

```sh
cargo test --locked -p electrocad-circuit
cargo build --locked --release -p electrocad-circuit --example switched
target/release/examples/switched 1e-6 >/tmp/ec-rlc.csv
# Requires ngspice on PATH and NumPy
python3 docs/benchmarks/switched_reference.py
```

[Network](../crates/circuit/examples/switched.rs) with complementary contacts
from supply (10 V) to port and port to ground. At 3.123 ms swap 10 Ω and
1000 Ω simultaneously. The high resistance models leakage. Drive either
C = 10 µF, L = 10 mH or their series combination from port to ground.
Start at zero volts and amperes and run to 8 ms. With R = 10 || 1000 Ω
and U = 10 R/Rhigh, solve C v′ = i and L i′ = U − Ri − v, dropping the
absent element's voltage for RL or setting L = 0 for RC.

[Adaptive MNA](../crates/circuit/src/transient.rs) uses backward Euler and
step doubling. Initial/minimum/maximum trials 100 µs, 1 ps and 500 µs.
For tolerance τ use 10τ V, τ A and relative τ. Commit the two half steps
only after acceptance. Clip at PWL knots and scheduled events. At the event
report the left limit. Use the new contacts on the next interval with
continuous v and i for C and L respectively. No switch-control power,
state-triggered events, topology changes or ideal opens. [Rust tests](../crates/circuit/tests/switching.rs)
check the independent RC recurrence, retries, invalid schedules and replay.

Use endpoint source and resistor powers. Stored energy is (Cv²+Li²)/2.
Subtract known BE damping [C(Δv)²+L(Δi)²]/2 separately from physical
heat to get the unexplained residual. At τ = 1e−6 the three cases
produced 19,456 accepted samples in 229 ms. The [reference script](benchmarks/switched_reference.py)
uses exponential RC/RL and damped sinusoidal RLC solutions continuous at
the switch. It runs ngspice 47 with two voltage-controlled switches, 1 ns
control edges centered on the event, trapezoidal integration, reltol 1e−10
and maximum step 0.2 µs. Interpolate the reactive states to accepted times.

| Case at τ = 1e−8 | Peak error vs closed form | Peak difference vs ngspice | BE damping (J) | Final residual (J) | Normalized |
|---|---:|---:|---:|---:|---:|
| RC | 272.31 µV | 273.71 µV | 6.947e−8 | −2.156e−16 | 6.117e−14 |
| RL | 25.983 µA | 25.984 µA | 6.780e−7 | −1.390e−16 | 3.121e−15 |
| RLC | 3.234 mV, 102.75 µA | 3.234 mV, 102.75 µA | 6.599e−7 | −4.991e−17 | 1.268e−14 |

Largest fine interval residual 1.69e−18 J. Peak RLC voltage error fell
from 0.31454 to 0.03226 to 0.003234 V for τ = 1e−4, 1e−6, 1e−8.
The script requires at least sevenfold improvement per 100× tightening
(first order BE with a quadratic local estimator), the finest RLC errors
below 4 mV and 120 µA, and sub-joule balance within 1e−14 J per step
and 1e−13 J cumulative. ngspice itself differed from the references by
at most 4.28 µV and 0.039 µA. This validates these specific switched
linear networks. General nonlinear switching remains outside the model.

## 5. Reciprocal induction and secondary load

```sh
cargo test --locked -p electrocad-electromagnetics --test coupled_loops -- --nocapture
cargo build --locked --release -p electrocad-electromagnetics --example coupled_loops
target/release/examples/coupled_loops 4000 512 0.001 >/tmp/ec-pair.csv
# Requires NumPy, SciPy and ngspice
python3 docs/benchmarks/coupled_reference.py
```

The [example](../crates/electromagnetics/examples/coupled_loops.rs)
takes step count, segments per loop and load in ohms. Two coaxial single
turns in air, radius 0.1 m, wire radius 0.001 m, axial gap 0.05 m,
positive currents counterclockwise about +Z. Initially zero current.
Apply 5 mV DC through 5 mΩ for 1 ms. Secondary winding resistance
4 mΩ and external load 1 mΩ. These are prescribed equivalent resistances.

[Geometry calculation](../crates/electromagnetics/src/mutual.rs) uses
L ≈ μ₀R[ln(8R/a) − 7/4] for thin round wire with uniform current, including
internal inductance ([thin-wire approximation](https://odr.chalmers.se/server/api/core/bitstreams/4ff48461-c8c9-4004-acec-3c1ac3dc2ce7/content#page=23)).
M = μ₀/(4π) ∮∮ dl₁·dl₂ / distance, midpoint quadrature on inscribed chords.
Cyclic symmetry reduces the double sum to one row times the segment count.
Compare with [Maxwell’s elliptic integral formula](https://nvlpubs.nist.gov/nistpubs/bulletin/08/nbsbulletinv8n1p1_A2b.pdf#page=6)
in the [independent reference](benchmarks/coupled_reference.py).
Self L = 620.101598 nH, reference M = 111.261089 nH. At 64, 128, 256,
512 segments relative M errors were 7.190e−4, 1.797e−4, 4.493e−5 and
1.123e−5. M = 111.259840 nH at 512 segments. The self term is an
approximation, with no independent measurement or finite-wire validation.

[Coupling](../crates/circuit/src/transient/coupling.rs) adds disjoint
reciprocal pairs to [linear MNA](../crates/circuit/src/transient.rs).
The inductance matrix has diagonal L₁,L₂ and off-diagonal signed M.
Reject |M| ≥ √(L₁L₂) with a 64-epsilon margin in coupling coefficient.
Winding currents are simultaneous unknowns. Flux linkage λ = L i,
passive voltage Δλ/h and induced EMF −Δλ/h. Magnetic storage is
½ iᵀ L i including M i₁ i₂ once. BE loss is ½ Δiᵀ L Δi. A factored
quadratic form avoids cancellation. Source work minus winding heat,
load work, magnetic change and BE loss gives the residual.

[Tests](../crates/electromagnetics/tests/coupled_loops.rs) check polarity,
zero and negative M, invalid matrices, both Faraday equations and discrete
RL modes. The continuous reference uses time constants (L±M)/R for
i₁±i₂. Independent ngspice 47 uses analytical M, a K element and 50 ns
maximum step. At 1000/2000/4000 steps peak primary errors were 1.504,
0.753 and 0.377 mA. At 4000 steps ngspice differences were 0.377 mA
primary and 0.0862 mA secondary. The ngspice reference itself agreed
with the closed form within 17 nA. At 50 µs changing the load from
1 Ω to 1 mΩ changed the primary current from 0.331588 to 0.338565 A.

4000 rows in 62.5 ms. Load energy 0.997099 nJ against 0.998126 nJ,
within the 0.2% target. Source work 4.380307 µJ, winding heat 4.069356 µJ,
magnetic storage 0.309642 µJ, BE loss 0.312175 nJ. Final residual
−6.966e−21 J, normalized 7.951e−16, peak interval 2.914e−22 J.
This is a linear magnetoquasistatic approximation. No leakage-field mesh,
skin effect, conductor heating, capacitance or ideal singular coupling.

## 6. Linear transformer with winding heating

```sh
cargo test --locked -p electrocad-electromagnetics --test transformer
cargo build --locked --release -p electrocad-electromagnetics --example transformer
target/release/examples/transformer 1024 50 8 >/tmp/ec-t1024.csv
python3 docs/benchmarks/transformer_reference.py
```

[Equivalent circuit](../crates/electromagnetics/src/transformer.rs) and
[example](../crates/electromagnetics/examples/transformer.rs). Arguments
are samples per period, periods and load Ω. A 12 V RMS, 50 Hz cosine
starts at peak with zero currents. Synthetic constant μr = 1500, area
8e−4 m², path 0.25 m. Primary 200 turns of AWG 22 Cu at 0.16 m/turn,
secondary 100 turns of AWG 20 at 0.18 m/turn. Leakage inputs 2.4 and
0.6 mH. Initial and ambient 25 °C, h = 10 W/(m² K) on nominal bare
lateral area. No fill factor, insulation, nonlinear saturation, hysteresis,
eddy or core losses. Leakage is prescribed, not computed from a mesh.

Permeance Λ = μ₀μr A/length. Inductance matrix ΛNNᵀ + diag(leakages),
core flux Φ = Λ Nᵀi, primary magnetizing current Nᵀi/N₁. Ideal common
induced voltages have ratio 2:1 and cancelling ampere-turns give the
inverse current ratio. The physical output includes voltage drops.
MNA advances through PWL source knots using case 5. Every period carry
both final currents forward, deposit integrated I²R into the two winding
thermal nodes, apply analytical Newton cooling and update resistances
for the next period. CSV gives cycle RMS, mean power, sampled peak flux,
ending temperatures, magnetic energy, internal transfers and residuals.
Subtract load, change in magnetic and thermal storage, cooling and numerical
damping from source work. The copper-only efficiency estimate uses
Pload/(Pload+Pcopper) near periodic steady operation. The raw cycle
output/input ratio also includes changes in storage and integration error.

[Independent DOP853 and phasor checks](benchmarks/transformer_reference.py)
use continuous copper feedback and a sinusoidal source. At 128, 256, 512,
1024 steps per cycle, absolute primary RMS current errors decreased from
2.765 to 1.386 to 0.694 to 0.347 mA. Initially the finest run failed at
cycle 22 with componentwise backward error 1.0504e−12. One iterative
refinement solve for the original MNA residual fixed the failure without
changing the 1e−12 acceptance limit. Cases 4 and 5 were rechecked.

50 cycles in 468 ms. Last cycle RMS 0.364044 A primary, 0.656676 A
secondary, 0.149254 A magnetizing, 5.253407 V at load vs 5.254422 V
continuous, peak Φ = 254.644 µWb. Temperatures 25.006362 and 25.008202 °C,
within 13 µK of reference. Copper 0.492654 W, copper-only efficiency
87.504% vs 87.515% phasor estimate. Raw cycle ratio 87.377%.
At 1 s source work 3.947147 J, load 3.448400 J, thermal storage 0.488506 J,
cooling 0.003951 J, magnetic storage 0.000519 J, BE damping 0.005772 J.
Residual −2.310e−13 J, normalized 2.926e−14. Peak cycle and electrical
interval residuals 1.180e−13 and 4.651e−16 J. The script checks 20 µK
thermal accuracy and first-order electrical refinement. More detailed core
and spatial models remain open.

## 7. DC motor and mechanical load

```sh
cargo test --locked -p electrocad-simulation --test drive_reference
cargo build --locked --release -p electrocad-simulation --example drive
target/release/examples/drive 0.002 0.001 >/tmp/ec-drive.csv
target/release/examples/drive 0 0.001 >/tmp/ec-free.csv
python3 docs/benchmarks/drive_reference.py
```

[Design](../crates/simulation/examples/drive/design.rs),
[solver](../crates/simulation/src/drive.rs), [Rust tests](../crates/simulation/tests/drive_reference.rs)
and [DOP853 checks](benchmarks/drive_reference.py). Start at rest,
zero currents, 25 °C throughout. Fixed 25 °C air with h = 10 W/(m² K).
U = 20 + 4z V, Q = 7200 C, initial z = 0.9, cutoffs 0.1 or 18 V,
internal 0.08 Ω, battery heat capacity 1000 J/K and conductance 2 W/K.
Two 2 m AWG 14 leads, controller represented by a closed 0.04 Ω switch.
Armature 12 m AWG 22, 10 mH, K = 0.1 N m/A and V s/rad. All conductors
follow case 1 copper and the same lumped cooling model. Total J = 0.002
kg m², viscous friction b = 0.001 and mechanical load d = 0.002 N m s/rad.

L di/dt = U − Rtotal(T)i − Kω, J dω/dt = Ki − (b+d)ω,
dz/dt = −i/Q. Use implicit midpoint for the three states by eliminating
current in the shaft equation, then exact exponential heating at mean
power. Iterate temperature midpoints to 1e−10 K, fail after 32 iterations.
Localize bracketed battery cutoffs by bisection. Only forward motoring,
constant field and rigid shaft are supported. Resolve the electrical
transient with the requested step. Midpoint can ring for under-resolved
stiff circuits. Voltage excursions within one step can be missed.

Use midpoint work for the energy ledger and endpoint values for displayed
power. K i ω is an internal transfer. Kinetic and magnetic storage are
Jω²/2 and Li²/2. Count battery and copper heat through thermal storage
and cooling. Controller heat, friction and useful dω² leave the boundary.
Efficiency is accumulated useful work over chemical decrease from startup.

5000 samples in 32.4 ms. At 5 s, removing the mechanical load changed
speed from 188.890 to 218.189 rad/s, current from 5.663 to 2.182 A and
SOC from 0.895635 to 0.897924. Loaded winding reached 35.796 °C.
Chemical decrease 741.482 J and useful work 344.747 J (46.49%).
Residual +1.432e−10 J, normalized 9.656e−14, peak interval 1.863e−12 J.
At steps 4, 2, 1 and 0.5 ms peak current errors were 93.83, 23.46,
5.855 and 1.463 mA, with finest speed error 9.90e−4 rad/s.

## 8. Battery, motor, rigid shaft, generator and electrical load

```sh
target/release/examples/drive 0 0.001 2 >/tmp/ec-chain.csv
target/release/examples/drive 0 0.001 10 >/tmp/ec-light.csv
python3 docs/benchmarks/drive_reference.py
```

The optional third argument adds a generator with load resistance in Ω.
Use case 7 with d = 0, the same total inertia and a 1:1 shaft. Generator
12 m AWG 20 copper, 8 mH, Kg = 0.08 in reciprocal SI units, initially
zero current at 25 °C. Solve Lg dj/dt = Kgω − (Rg(T)+Rload)j together
with the motor. Subtract Kgj from shaft torque within the same midpoint
solve. Add Lg j²/2 to magnetic storage, generator heating to the thermal
nodes and Rload j² to external output. Kg j ω transfers energy internally.
The references check both shaft and generator balances every step,
including acceleration, friction and both conversions. No speed control,
PWM, gearbox, shaft compliance or regeneration into the battery.

| At 5 s | 10 Ω | 2 Ω |
|---|---:|---:|
| Generator opposing torque (N m) | 0.12816 | 0.47932 |
| Shaft speed (rad/s) | 208.411 | 180.691 |
| Battery current (A) | 3.36466 | 6.59481 |
| SOC | 0.897150 | 0.895013 |
| Load work (J) | 123.049 | 348.762 |

5000 samples in 51.1 ms for 2 Ω. From 847.00087 J chemical decrease,
348.76241 J reached the load (41.18%), 11.49387 J left at the controller,
158.38020 J through friction and 12.98415 J through cooling. Storage rose
32.64940 J kinetic, 0.36105 J magnetic and 282.36979 J thermal. Motor
conversion 611.45448 J and generator conversion 420.42487 J are internal.
Final residual +7.376e−11 J, normalized 4.354e−14, largest absolute interval
1.906e−12 J. The 1e−10 J interval and 1e−8 J cumulative bounds allow
roundoff in thermal differences and 5000 additions. At 4, 2, 1 and 0.5 ms
peak load energy errors versus DOP853 were 602, 150, 37.6 and 9.40 µJ.
Finest generator current and motor temperature errors were 39.34 µA
and 44.33 µK. This validates the specified lumped chain only.

## 9. Spatial pilot for electrostatics and current conduction

```sh
cargo test --locked -p electrocad-circuit --test sheet -- --nocapture
cargo build --locked --release -p electrocad-circuit --example sheet
target/release/examples/sheet 64 planar >/tmp/ec-planar.csv
target/release/examples/sheet 64 coaxial >/tmp/ec-coaxial.csv
python3 docs/benchmarks/sheet_reference.py
```

### Solver selection

The [field calculation](../crates/circuit/src/sheet.rs) uses the existing
[faer 0.24.4 sparse backend](https://docs.rs/crate/faer/0.24.4/source/Cargo.toml.orig)
(MIT, declared Rust 1.84, tested here with workspace Rust 1.97.1 on Linux).
For small scalar Dirichlet problems the existing LU and componentwise
backward-error check cover the solve. This limits new code to discretization,
boundary reactions and measurements. The 256-cell-per-axis cap limits
direct solver size. Larger meshes need a separate conditioning, memory and
iterative-solver study. No additional Rust dependency.

[scikit-fem](https://scikit-fem.readthedocs.io/en/latest/listofexamples.html)
supports an independent weak formulation, including custom axisymmetric
weighting, from Python. The [comparison](benchmarks/sheet_reference.py)
uses 12.0.2 with quadratic triangles. [FEMM](https://www.femm.info/wiki/HomePage)
and [Elmer](https://github.com/ElmerCSC/elmerfem) remain candidates for
magnetic cross-checks. Neither was run. A scalar stencil is insufficient
for general vector electromagnetics. Evaluate compatible elements before
moving to magnetic diffusion or eddy currents.

### Cases and results

The [runner](../crates/circuit/examples/sheet.rs) uses a homogeneous
0.1 m × 0.1 m section, synthetic ε = 2e−11 F/m, σ = 1e−9 S/m.
Solve ∇·(ε∇V) = 0 and ∇·(σ∇V) = 0 with identical Dirichlet data.
Homogeneity and zero volume charge let one solution serve both equations.
E = −∇V, J = σE. Voltages begin at zero, ramp to unit amplitude at
1 s and return to zero at 1.5 s. Output at 0.5, 1 and 1.5 s.
The spatial profile stays fixed. This excludes charge relaxation in
inhomogeneous media, skin effect, induction and fringing.

- Planar thickness 0.01 m, insulated front/back, top potential
  sin(πx/a) V and remaining edges grounded, a = 0.1 m. Exact potential
  sin(πx/a) sinh(πy/a)/sinh(π). Integral of |∇V|² over the volume is
  thickness × π coth(π)/2 at peak.
- Axisymmetric annulus a = 0.1 m to b = 0.2 m, length 0.1 m.
  Prescribe ln(b/r)/ln(b/a) V on all edges including the end planes.
  Exact Er = 1/[r ln(b/a)], capacitance 2πε length/ln(b/a).
  Coordinates exclude the axis.

The vertex-centered finite-volume scheme uses dual face area over edge
length, weighted by circumference for the annulus. Boundary-adjacent
faces have half-widths. Sample the bilinear potential and its derivatives
at cell centers. Independently integrate squared edge gradients for stored
energy ε∫|E|²/2 and heat σ∫|E|²dt. Compute boundary work using reactions
at prescribed nodes, including displacement. Integrate the squared ramp
exactly. The medium rejects heat immediately to an external sink. Residual
is electrode work minus heat and storage change, normalized by their
absolute sum. The CSV repeats global ledger values at every cell of each
frame. Read them once per frame.

| Cells/axis | Planar peak node error (V) | Planar relative energy error | Annulus relative energy error |
|---:|---:|---:|---:|
| 8 | 4.322e−3 | 1.263e−2 | 7.026e−4 |
| 16 | 1.109e−3 | 3.255e−3 | 1.760e−4 |
| 32 | 2.780e−4 | 8.200e−4 | 4.402e−5 |
| 64 | 6.963e−5 | 2.054e−4 | 1.101e−5 |

At 64² cells, peak cell potential differences from FEM were 69.51 µV
planar and 43.43 µV coaxial. Peak vector errors versus analytical E were
0.01205 and 0.0002791 V/m. Measured wall times were 54.5 and 51.9 ms.
Final heat 7.885e−12 and 4.532e−10 J, final residuals −6.462e−26 and
+2.099e−23 J, normalized 4.098e−15 and 2.316e−14. Largest interval
magnitudes 3.933e−26 and 1.260e−23 J. [Tests](../crates/circuit/tests/sheet.rs)
check the second-order trend, the 1e−11 normalized balance allowance for
sparse solve and summation, and return of stored energy for σ = 0.

## Coverage and outstanding checks

These are separate CPU reference cases. Project V7 stores the discharge
model and routes. The other cases use explicit headless inputs. They do
not yet share one persisted multiphysics design or a general restart system.
No measured cell, transformer, motor or field data were used. No GPU compute
was benchmarked. The next spatial step is a magnetic reference with
material interfaces, analytical verification and an independent field
solver before nonlinear, eddy-current or skin/proximity effects.

The workbench ledger test originally expected roundoff below 2.5e−14 J
at 2 s. The corrected integration gave 6.584e−14 J. The regression now
checks the actual ledger against its exact absolute boundary and a stricter
one, with zero relative allowance. The production tolerance logic is unchanged.
