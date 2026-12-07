# Sparse linear solver evaluation for future MNA

**Research snapshot: 2026-11-28.** This is a candidate evaluation, not a dependency selection. Versions below are the latest versions checked from crates.io or the projects' release notes on this date. The Rust workspace currently declares MSRV 1.97.1.

## Why solver class matters

Modified nodal analysis produces sparse square linear systems. Its coefficient matrix is not generally symmetric positive definite, so an SPD-only sparse Cholesky backend cannot be the general-purpose solver.

For example, a conductance `g` from a node to ground with an ideal voltage source to ground gives the augmented MNA block

```text
[ g  1 ] [v]   [i]
[ 1  0 ] [j] = [V]
```

This block is symmetric but indefinite (its determinant is `-1`). Controlled sources can make the full matrix nonsymmetric. Circuit topology can also produce structurally singular systems, such as floating or redundantly constrained networks. The implementation therefore needs a general sparse direct solve path and explicit singularity/convergence reporting. Cholesky can remain a specialization only where its matrix assumptions are proven.

## Candidate comparison

| Candidate | Version, license, MSRV | Matrix capability and diagnostics | Reuse and integration cost |
|---|---|---|---|
| **faer** | `0.24.4`, MIT, Rust 1.84 | Rust sparse LU and QR are available, in addition to Cholesky. Sparse LU numeric factorization includes row pivoting. Public sparse symbolic LU/QR APIs exist. This makes LU the direct baseline. The sparse QR API has fill-reducing column ordering, but rank-revealing pivoting was not established here; do not rely on QR to diagnose rank deficiency. The docs establish factorization APIs, but this review did not validate their numerical behavior on circuit matrices. [Crate metadata](https://crates.io/crates/faer/0.24.4), [sparse linalg](https://docs.rs/faer/0.24.4/faer/sparse/linalg/index.html), [LU API](https://docs.rs/faer/0.24.4/faer/sparse/linalg/lu/fn.factorize_symbolic_lu.html) | Lowest platform/build friction of these direct candidates: Rust-only crate. Its symbolic and numeric stages appear separable in the API; test exact same-pattern numeric refactor behavior, pivot robustness, and diagnostics before relying on reuse. Default features include Rayon and sparse linalg; review the chosen feature set and full dependency graph. [Feature metadata](https://crates.io/crates/faer/0.24.4) |
| **SuiteSparse KLU** | SuiteSparse `7.14.1`, KLU `2.3.6`; KLU is LGPL-2.1-or-later, with alternate licensing available by contacting the authors. Native C; no Rust MSRV. [SuiteSparse release notes](https://github.com/DrTimothyAldenDavis/SuiteSparse/releases/tag/v7.14.1), [KLU license](https://raw.githubusercontent.com/DrTimothyAldenDavis/SuiteSparse/v7.14.1/KLU/Doc/License.txt) | Sparse LU with threshold partial pivoting, BTF decomposition and fill-reducing orderings. KLU is explicitly designed for SPICE-like circuit matrices. It exposes structural rank/singularity information and condition, reciprocal-condition, and pivot-growth checks. These are useful diagnostics but still require an independent componentwise backward-error check. [KLU guide](https://raw.githubusercontent.com/DrTimothyAldenDavis/SuiteSparse/v7.14.1/KLU/Doc/KLU_UserGuide.tex) | Best domain match on paper. `klu_analyze` separates symbolic analysis from numeric `klu_factor`; `klu_refactor` handles changed values with unchanged CSC pattern. The guide warns refactor reuses the pivot order and can become unstable, recommending `rcond`, `rgrowth`, or `condest` checks. KLU needs KLU, BTF, SuiteSparse_config, AMD and COLAMD. FFI means C toolchain, native packaging for each target, index-width decisions, ownership/error mapping, and LGPL distribution review. [KLU guide: reuse and packages](https://raw.githubusercontent.com/DrTimothyAldenDavis/SuiteSparse/v7.14.1/KLU/Doc/KLU_UserGuide.tex) |
| **SuperLU** | `7.0.1` (serial); BSD-style main license; native C, no Rust MSRV. Its license file lists separate MC64 external-use conditions for the ILU `xGSISX` path, which needs a separate review if used. [Release notes](https://github.com/xiaoyeli/superlu/blob/master/README), [license](https://github.com/xiaoyeli/superlu/blob/master/License.txt) | General sparse LU for nonsymmetric matrices with partial pivoting. Its expert driver can equilibrate, estimate condition number and pivot growth, refine, and return forward/backward error bounds. This is a stronger general-purpose diagnostic surface than a basic solve, though its target problem class is broader than MNA. [Official project page](https://portal.nersc.gov/project/sparse/superlu/), [expert driver](https://portal.nersc.gov/project/sparse/superlu/superlu_code_html/slu__ddefs_8h.html) | CMake/C compiler integration. A fast external BLAS can be specified; the project provides an internal CBLAS implementation that its README warns may be slow. METIS ordering is optional. The expert API supports reuse-related behavior, but this evaluation has not proved a safe, efficient same-pattern/refactor path through a minimal Rust adapter. More build and packaging work than faer; less MNA-specific than KLU. [Build instructions](https://github.com/xiaoyeli/superlu/blob/master/README) |
| **Russell `russell_sparse`** | `5.6.0`, MIT, Rust 1.85. [Crate metadata](https://crates.io/crates/russell_sparse/5.6.0) | Offers a pure-Rust `SolverFaer` backend, plus optional UMFPACK and MUMPS. Its documentation calls the pure-Rust backend a Faer LU port from `algebra_linear`; evaluate it separately from upstream faer, including numerical diagnostics and feature behavior. COO assembly permits duplicate stamps, then CSC/CSR conversion sums them. [Crate docs](https://docs.rs/russell_sparse/5.6.0/russell_sparse/) | A convenient adapter/benchmarking candidate. The docs say unchanged structure with changed values can be preprocessed again; a changed structure requires dropping/reallocating the solver. Its optional FFI backends add the corresponding native dependencies. Verify how much symbolic analysis is actually reused and whether error/status data is enough for our API. |
| **`rsparse`** | `1.2.1`, MIT; MSRV is not declared in checked metadata. [Crate metadata](https://crates.io/crates/rsparse/1.2.1) | `lusol` always uses sparse LU factorization. Its `order` argument selects the ordering, and `tol` controls pivot selection. `qrsol` provides a separate sparse QR solve. Documentation alone does not establish pivot stability, diagnostics quality, maintenance guarantees, or MNA accuracy. [LU solve source](https://docs.rs/rsparse/1.2.1/src/rsparse/lib.rs.html#672-684), [QR solve API](https://docs.rs/rsparse/1.2.1/rsparse/fn.qrsol.html) | No C build, but a small API and less evidence for circuit workloads. Include only if a first adapter is straightforward; check MSRV and same-pattern reuse before considering it a finalist. |

### Storage libraries that are not solver selections

`nalgebra-sparse 0.12.0` provides COO/CSR/CSC formats and arithmetic, but its own current-state docs say sparse system solvers are limited or unavailable; it is early and not battle-tested. `sprs 0.11.6` provides sparse storage and iterative methods such as BiCGSTAB, but that is not a substitute for evaluating a robust direct solver for the initial stiff, nonsymmetric/indefinite MNA systems. These may still be useful as assembly or iterative-method libraries after a concrete need is shown. [nalgebra-sparse docs](https://docs.rs/nalgebra-sparse/0.12.0/nalgebra_sparse/), [sprs docs](https://docs.rs/sprs/0.11.6/sprs/)

## Diagnostic contract regardless of backend

The simulation layer should depend on a narrow solver interface, not a library's matrix or error types. It should report distinct outcomes for malformed input, structural singularity, numeric singularity/ill-conditioning, factorization failure, and solve failure. Preserve the matrix's pre-factorization values and compute an independent componentwise backward error after every accepted solve:

```text
eta = max_i |b_i - (A*x)_i| / (|b_i| + sum_j |A_ij*x_j|)
```

This row-wise metric is dimensionless and avoids a global norm that can mix amperes and volts or let a large subnetwork hide a poor fit in a smaller one. A zero denominator is accepted only when its row residual is also zero. A small backward error does not guarantee an accurate solution for an ill-conditioned matrix, and it does not prove uniqueness. A backend's `success` status is not proof that the circuit equations were solved accurately. Record dimension, nonzero count, factorization/solve timings, backward error, backend warning/status, and any available condition or pivot-growth estimate. Keep physical convergence failures (such as Newton iteration failure) separate from linear-system errors.

For nonlinear and transient circuit solves, retain the exact sparsity pattern and a canonical CSC representation across Newton iterations/time steps when possible. Component values often change while topology does not, so symbolic reuse is valuable; switching/topology edits invalidate it. Reuse numeric factors only if the coefficient matrix itself is unchanged. If KLU's fixed-pivot refactor degrades on an unchanged pattern, repeat numeric factorization with fresh pivot selection. Rebuild the symbolic analysis when the pattern changes. Include row/column scaling experiments because MNA mixes conductance equations and ideal-source constraints with potentially wide magnitudes.

## Minimal bake-off before choosing

Implement one temporary solver adapter per candidate, with identical f64 CSC inputs and a common independently calculated componentwise backward error. Start with faer sparse LU and KLU. Add SuperLU as the general C reference if packaging is tractable; use Russell or `rsparse` only if they add a genuinely different, easy-to-test Rust path. Compare faer QR only on the rank-deficient/diagnostic fixtures. Do not benchmark through dissimilar matrix conversions inside only one backend.

Reference cases, assumptions, and acceptance evidence:

1. **Resistor network:** a two-node conductance matrix with an exact rational-voltage solution; verify KCL and component current. Confirms stamping and basic solve.
2. **Ideal voltage source plus resistor:** augmented MNA matrix from the example above; confirms an indefinite symmetric matrix is accepted and source current sign is correct.
3. **Controlled source:** small hand-computable nonsymmetric MNA matrix; confirms the general nonsymmetric path.
4. **Singular/floating and redundant constraints:** one floating node and one duplicate ideal voltage constraint; solver must return a clear failure/diagnostic and not a plausible-looking state.
5. **RC transient:** backward Euler and trapezoidal companion matrices across many steps, compared against the analytic exponential response at fixed sample times. Check convergence as the step is refined and confirm same-pattern reuse separately from numeric factorization.
6. **Topology event:** switch opening/closing changes pattern; ensure symbolic data is invalidated and rebuilt.
7. **Scaling/stability:** conductances spanning a declared range and a near-dependent system; report componentwise backward error plus condition/pivot indicators where available. Do not infer physical invalidity only from a high condition estimate.

Run release-mode repeated trials on named netlist fixtures at increasing sizes. Report assembly, conversion, symbolic analysis, numeric factorization, and solve times separately; report peak memory, fill (`nnz(L)+nnz(U)` if exposed), componentwise backward error, and any warning. Keep correctness and speed results side-by-side. Include Linux first, then Windows/macOS packaging checks for any FFI finalist. Compare at least one circuit fixture against an established SPICE result when a reference harness is available. Set tolerances from each analytic reference and conditioning analysis, not from whichever solver passes.

## First reproducible Rust comparison

The first same-input comparison is implemented in [`crates/circuit/examples/sparse_solver_bakeoff.rs`](../crates/circuit/examples/sparse_solver_bakeoff.rs). It compares the production faer sparse LU path with `rsparse 1.2.1`, added as a **dev dependency only**. Both receive the same generated f64 CSC matrix and RHS. The fixture is a 2D resistor grid with a 1 V ideal source at node 0, one shunt resistor per node, and independent current-source injections chosen to create a known manufactured node-voltage state and source current. The resulting augmented MNA matrix is symmetric indefinite. Widths 8, 16, 32, and 64 produced matrix orders 65, 257, 1025, and 4097 with 290, 1218, 4994, and 20226 nonzeros. Edge-to-shunt conductance ratios of 1 and `1e6` give a deliberate coefficient-scale stress; they are not measured condition numbers.

### Historical benchmark results

The table records the original faer/rsparse harness's timings and accuracy results, including backward, voltage, and source-current errors. To reproduce this benchmark, run the command below at revision `5e2e068`. The benchmark used Linux x86_64, Rust 1.97.1, the release profile, and an AMD Ryzen 7 2700X (8 cores / 16 threads), with faer's default features disabled and no special CPU or GPU flags.

```sh
taskset -c 15 cargo +1.97.1 run --release -p electrocad-circuit --example sparse_solver_bakeoff -- \
  --widths 8,16,32,64 --contrasts 1,1000000 --repetitions 31
```

The original harness validated both backends before timing each case. It required componentwise backward error `<= 1e-12`, computed from the original COO coefficients and right-hand side, and maximum manufactured-state absolute errors `<= 1e-10 V` and `<= 1e-10 A`. The reference node voltages are 1.0–1.3 V and the source current is 0.25 A. These fixture thresholds allow margin for `f64` assembly and solve error across the tested contrast. The harness alternated backend order and reported separate medians for CSC conversion and fresh factorization plus solve. The faer adapter used triplet construction, while the rsparse adapter built CSC directly. Each solve used fresh symbolic analysis and numeric factors. Peak resident memory and factor fill were unmeasured. The run pinned the process to CPU 15 across all 31 batches.

| Width | Order / nnz | Contrast | faer factor + solve (ms) | rsparse factor + solve (ms) | Backward error, faer / rsparse | Max voltage error, faer / rsparse (V) | Source-current error, faer / rsparse (A) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 8 | 65 / 290 | 1 | 0.070 | 0.060 | 3.188e-16 / 2.405e-16 | 8.882e-16 / 8.882e-16 | 0 / 0 |
| 8 | 65 / 290 | 1e6 | 0.070 | 0.061 | 1.896e-16 / 1.489e-16 | 7.105e-15 / 1.110e-15 | 5.329e-15 / 8.882e-16 |
| 16 | 257 / 1218 | 1 | 0.392 | 0.358 | 4.377e-16 / 4.523e-16 | 1.110e-15 / 1.332e-15 | 0 / 4.441e-16 |
| 16 | 257 / 1218 | 1e6 | 0.394 | 0.357 | 3.151e-16 / 4.652e-16 | 8.216e-15 / 3.331e-14 | 2.665e-15 / 1.776e-14 |
| 32 | 1025 / 4994 | 1 | 2.707 | 2.409 | 7.822e-16 / 8.380e-16 | 2.887e-15 / 2.887e-15 | 4.441e-16 / 0 |
| 32 | 1025 / 4994 | 1e6 | 2.651 | 2.598 | 4.794e-16 / 6.356e-16 | 1.334e-13 / 2.252e-13 | 5.862e-14 / 9.770e-14 |
| 64 | 4097 / 20226 | 1 | 22.769 | 18.022 | 9.368e-16 / 9.484e-16 | 3.331e-15 / 3.109e-15 | 0 / 0 |
| 64 | 4097 / 20226 | 1e6 | 20.725 | 21.037 | 9.276e-16 / 7.960e-16 | 1.335e-12 / 1.335e-12 | 4.974e-13 / 4.952e-13 |

Conversion medians (faer / rsparse) were 0.004 / 0.006 ms at width 8, 0.014 / 0.024 ms at width 16, 0.057 / 0.092 ms at width 32, and 0.230–0.236 / 0.364–0.366 ms at width 64. The range is across the two conductance contrasts.

In this exact-source 31-batch paired run, rsparse's fresh solve was faster in seven cases by 2–21%; faer was 1.5% faster in the 4097-order, `1e6`-contrast case. A preceding paired run had rsparse faster by 19% in that same case, and an earlier unpaired run reversed the apparent ordering at the largest size. That variation on the active desktop is larger than some observed differences, so these timings show both solvers in the same performance range for this fixture rather than a stable ranking. rsparse's CSC conversion was consistently slower. Both solvers returned excellent backward errors and small manufactured-state errors through the tested `1e6` contrast. This is not sufficient evidence to switch production backends. Keep faer as the provisional implementation: it is already integrated, has a declared MSRV and a reusable symbolic API, while `rsparse`'s latest documented release is 1.2.1 (2025-03-29), the crate metadata does not declare an MSRV, and its `lusol` convenience API bundles symbolic analysis, numeric LU, and solve into one call. See the [release history](https://docs.rs/crate/rsparse/1.2.1), [LU API](https://docs.rs/rsparse/1.2.1/rsparse/fn.lusol.html), and [upstream repository](https://github.com/RLado/rsparse).

### Current validation harness

The current example computes componentwise backward error using the preserved unfactored CSC coefficients and right-hand side. It checks all configured backends against an independent DC divider, a hand-derived multi-loop resistive bridge, and a hand-stamped nonsymmetric VCVS fixture, and validates signed edge currents as well as node voltages and source current on every grid solve, including timed solves. The small reference fixtures are quality gates, not timed benchmarks; a smoke run exercises these checks and emits timing and grid error measurements for the generated grid cases.

The VCVS fixture exercises the nonsymmetric coefficient pattern produced by a voltage-controlled voltage source. Its unknown order is `[v1, v2, i_v]`, where node voltages are in volts and `i_v` is positive from output node 2 to ground in amperes. A `1 S` shunt at node 1 and a `1 A` current injection into node 1 give `v1 = 1 V`. A `0.5 S` shunt at node 2 and the output branch current give `0.5 v2 + i_v = 0 A`; the VCVS gain of 2 enforces `v2 - 2 v1 = 0 V`. The canonical f64 CSC coefficients and RHS are the common source for each backend adapter:

```text
[  1    0    0 ] [v1]   [1 A]
[  0  0.5    1 ] [v2] = [0 A]
[-2    1    0 ] [iv]   [0 V]
```

The independent solution is `[1 V, 2 V, -1 A]`. The negative branch current follows the declared output-to-ground positive direction and means the dependent source supplies power in this idealized fixture. The nonzero `-2` control coefficient has no transpose entry in the node-1 KCL row, so the matrix is nonsymmetric. Each backend must satisfy componentwise backward error `<= 1e-12` and absolute error `<= 1e-12` for each voltage/current unknown. These gates preserve about 12 decimal places on this well-scaled, order-one system, whose binary coefficients and reference values are exactly representable; they leave margin above expected `f64` solve roundoff without claiming a general forward-error bound. The coefficients and reference state are directly hand-derived; this checks a small linear MNA pattern and does not validate a general VCVS component model or the circuit solver as a whole.

The 12 V resistive bridge fixture expands the reference check beyond a one-node divider. Its unknown order is `[v_supply, v_a, v_b, i_source]`. A 1 kΩ upper resistor connects the ideal 12 V source to node A, a 2 kΩ resistor connects A to ground, a 1.5 kΩ upper resistor connects the source to node B, a 1 kΩ resistor connects B to ground, and a 1 kΩ bridge joins A to B. The source branch current is positive from the source's positive terminal to ground. Stamping these three KCL rows plus `v_supply = 12 V` gives the original 4×4 MNA equations:

```text
⎡ 1/1000+1/1500  -1/1000             -1/1500                 1 ⎤ ⎡v_supply⎤   ⎡ 0 A ⎤
⎢ -1/1000         1/1000+1/2000+1/1000 -1/1000                0 ⎥ ⎢v_a     ⎥ = ⎢ 0 A ⎥
⎢ -1/1500        -1/1000              1/1500+1/1000+1/1000   0 ⎥ ⎢v_b     ⎥   ⎢ 0 A ⎥
⎣ 1               0                    0                      0 ⎦ ⎣i_source⎦   ⎣12 V ⎦
```

After clearing conductance denominators, the node equations reduce to `15 v_a - 6 v_b = 72` and `-6 v_a + 16 v_b = 48`, so the exact reference voltages are `v_supply = 12 V`, `v_a = 120/17 V`, and `v_b = 96/17 V`. Ohm's law gives source-to-A current `21/4250 A`, A-to-ground `3/850 A`, source-to-B `18/4250 A`, B-to-ground `24/4250 A`, and A-to-B bridge current `6/4250 A`. KCL at the supply gives `i_source = -39/4250 A`; its negative sign means the source supplies the network under the declared positive branch-current convention. The example checks every configured backend (faer and rsparse by default, KLU with `klu-benchmark`) against those references and against componentwise backward error on the original 11-entry CSC matrix. The fixture gates are `eta <= 1e-12`, absolute voltage error `<= 1e-12 V`, and branch-current error `<= 1e-15 A`. They are narrow regression thresholds for this exactly derived, moderate-scale passive network and expected `f64` roundoff; they are not general solver bounds or timing results. This benchmark fixture does not add a production bridge component, transient behavior, or evidence about broader circuit families by itself.

## Opt-in system-linked KLU comparison (P2 #4)

Keep faer as the provisional production backend. An opt-in KLU path now extends the existing reproducible example without putting SuiteSparse in the default simulation dependency graph. `electrocad-circuit` enables the optional `electrocad-klu-benchmark-adapter` path dependency only with `klu-benchmark`; the adapter's `klu` feature activates the exact `suitesparse_sys 0.1.4` binding. The adapter is a separate leaf package with crate-level `deny(unsafe_code)` and one private FFI module with a narrowly scoped unsafe allowance. Its public interface validates/copies CSC indices, preserves f64 coefficients, checks the analyzed pattern before factorization, reports failures, and owns KLU resources through `Drop`. The example validates each KLU result against the original fixture entries and RHS outside the timed phases.

The current evidence includes the initial KLU one-shot comparison, a weak-shunt coefficient-contrast resistor-grid fixture, and a bounded near-floating two-node same-pattern KLU refactor trial. The structural-rank probe below adds pattern-level deficiency information, but does not provide value-dependent numerical-rank or formal error diagnosis. It still does not complete the broader backend bake-off or justify production selection; broader circuit families and cross-platform packaging remain open.

The adapter now exposes `KluSession::structural_rank` as an opt-in symbolic diagnostic after successful analysis. It reads `klu_symbolic.structural_rank` from the exact `suitesparse_sys 0.1.4` generated binding, with BTF explicitly enabled before `klu_analyze`; KLU 2.3.6 computes this field through its BTF maximum-transversal analysis. The result is the rank of the CSC sparsity pattern: `n` means full structural rank, while a value below `n` means no full row/column matching exists. The adapter also requires the queried CSC pattern to match the analyzed one. Tests cover an independent diagonal 2x2 pattern (expected structural rank 2), a two-column pattern whose entries are both in row 0 (expected rank 1), identical patterns with different coefficients (including stored zeros), and calls before analysis or with a changed pattern. These are exact combinatorial reference results, so the tests use integer equality rather than a floating-point tolerance.

Structural rank uses stored CSC positions, not coefficient magnitudes. It is an upper bound on numerical rank, so a full structural rank does not rule out value-dependent singularity from zero coefficients, cancellation, or redundant ideal-source constraints. A structurally deficient pattern can identify missing equation/unknown support, but it is not a complete diagnosis of the circuit defect. This diagnostic does not replace numeric factorization status, conditioning checks, or independent residual/backward-error validation. It does not change the provisional faer production choice or claim to provide exact numerical rank. [KLU's user guide](https://raw.githubusercontent.com/DrTimothyAldenDavis/SuiteSparse/v7.14.1/KLU/Doc/KLU_UserGuide.tex) describes structural rank as pattern-based and as an upper bound on numerical rank.

The optional adapter also preserves KLU's singular-pivot location hint after a factorization or refactorization reports `KLU_SINGULAR`: `KluSingularPivotHint` contains the zero-based position of the first zero diagonal pivot in KLU's `U` factor and the corresponding column index in the original input matrix. KLU's header names the backing field `numerical_rank` but explicitly says it is **not a true rank estimate**; the adapter deliberately does not expose it under that name. The hint is cleared whenever another factor/refactor attempt starts, including an attempt rejected before FFI, and a hint does not make singular factors usable. The adapter validates status and index ranges before returning it. Small exact-pattern tests cover a value-singular diagonal matrix whose structural rank remains 2, a structurally deficient 2x2 pattern, and stale-hint clearing. This is failure localization only: it does not count independent rows/columns, identify circuit cause, or replace residual and conditioning checks. See [the implementation note](ux-evidence/klu-zero-pivot-hint/implementation.md).

### Native library and Rust binding

The Linux trial used the Arch `suitesparse 7.14.1-1` package, which includes KLU 2.3.6. The archive was downloaded and extracted under `/tmp/electrocad-suitesparse-7.14.1-1`; it was not installed system-wide. Its SHA-256 was `f5f72345fda7f6b58ae250c984b4037d041877b8f49fcedf1c9c7e0d9eaccb45`. `klu_version()` reported runtime version `2.3.6`; the link loader was pointed at the extracted package's `usr/lib`. The package metadata reports `GPL`; upstream KLU's own license is LGPL-2.1-or-later, so distribution licensing must be reviewed per included component rather than inferred from the Rust binding. [SuiteSparse release](https://github.com/DrTimothyAldenDavis/SuiteSparse/releases/tag/v7.14.1), [KLU header](https://raw.githubusercontent.com/DrTimothyAldenDavis/SuiteSparse/v7.14.1/KLU/Include/klu.h), [Arch package files](https://archlinux.org/packages/extra/x86_64/suitesparse/files/), [KLU license](https://raw.githubusercontent.com/DrTimothyAldenDavis/SuiteSparse/v7.14.1/KLU/Doc/License.txt)

| Binding | Evidence for the Linux trial |
|---|---|
| `suitesparse_sys 0.1.4` | Used only by the optional adapter crate. Its build script generated bindings against the extracted target headers with bindgen and dynamically linked the system libraries; the optional vendored SuiteSparse 7.7.0 feature is disabled. The C declarations therefore match the headers used for this trial. The crate itself is MIT licensed; that license does not change the native library's terms. [Binding build source](https://github.com/martinjrobins/suitesparse-sys/blob/590e034a9d708bab072585399e5018d170c87455/build.rs) |
| `klu_sys 0.2.0` | Defaults to vendored KLU 1.3.9. Its dynamic feature passes `-lklu` with handwritten layouts and no target-header version check. It would require independent ABI and struct-layout verification against the installed KLU before use. [Published crate source](https://static.crates.io/crates/klu_sys/klu_sys-0.2.0.crate) |

KLU is LGPL-2.1-or-later and its authors offer alternate licensing by arrangement. A binding's license gives no additional rights to redistribute the native solver. Before shipping native binaries, review redistribution terms for each bundled library and test on clean Windows and macOS machines. Verify transitive DLL/dylib dependencies, loader search paths and versions without a developer installation. [KLU license](https://raw.githubusercontent.com/DrTimothyAldenDavis/SuiteSparse/v7.14.1/KLU/Doc/License.txt), [KLU dependencies](https://raw.githubusercontent.com/DrTimothyAldenDavis/SuiteSparse/v7.14.1/KLU/Doc/KLU_UserGuide.tex)

### Paired one-shot measurement

The run used the existing resistor grids at widths 8, 16, 32 and 64, each with edge-to-shunt conductance ratios 1 and `1e6`. Edges have conductance 1 S and each shunt has conductance `1 S / ratio`. One canonical f64 CSC source is assembled per case, with strictly ascending row indices per column; faer, rsparse, and KLU adapter conversions all originate from that CSC. KLU index conversion is checked into signed 32-bit arrays. Every backend receives the same RHS values, and KLU gets a fresh mutable copy because its solve call overwrites RHS.

The harness checks the independent 12 V divider and every manufactured grid result before timing, then validates every timed solve outside the phase timers. It rejects backend status failures, wrong lengths, non-finite results or residual arithmetic. The componentwise backward error is calculated from the original fixture entries and RHS and must be finite and `<= 1e-12`; voltage, source-current, and signed edge-current checks use the fixture gates below. KLU setup (`KluSession::new`, including `klu_defaults`), symbolic analysis (`klu_analyze`), numeric factorization (`klu_factor`), and one-RHS solve (`klu_solve`) are timed separately. For faer and rsparse, the existing convenience path reports fresh one-shot factorization plus solve in `one_shot_ms`; the KLU C API exposes separate phases. CSC conversion costs are reported separately. KLU phase timers exclude `KluSession` teardown, while the faer and rsparse one-shot timers include destruction of their per-call solver objects, so their elapsed values are not strictly end-to-end comparable. Build/check time is a separate Cargo build concern and is not included in solver timings.

Exact release command and host conditions:

```sh
taskset -c 15 env \
  SUITESPARSE_INCLUDE_DIR=/tmp/electrocad-suitesparse-7.14.1-1/usr/include/suitesparse \
  SUITESPARSE_LIBRARY_DIR=/tmp/electrocad-suitesparse-7.14.1-1/usr/lib \
  LD_LIBRARY_PATH=/tmp/electrocad-suitesparse-7.14.1-1/usr/lib \
  cargo +1.97.1 run --release -p electrocad-circuit --locked \
    --features klu-benchmark --example sparse_solver_bakeoff -- \
    --widths 8,16,32,64 --contrasts 1,1000000 --repetitions 31
```

The run was on Linux x86_64, Rust 1.97.1, Arch package `suitesparse 7.14.1-1` / runtime KLU 2.3.6, AMD Ryzen 7 2700X (8 cores / 16 threads), pinned to CPU 15. The final Cargo release build of the adapter and example reported 12.74 s; this is build time, not solver time, and it was not a clean-workspace build. Release settings were Cargo's standard optimized profile, with no custom target CPU flags. The harness alternates faer/rsparse order for 31 pairs and separately alternates KLU/faer order for 31 pairs. The emitted CSV reports conversion medians (`convert_ms`), KLU setup medians (`setup_ms`), and solver-phase medians in milliseconds, rounded to three decimals. The summary table below omits conversion and setup columns; it shows faer/rsparse one-shot solve medians and KLU symbolic, numeric, and solve medians. Allocation for the KLU RHS copy and validation are outside phase timers. No peak memory, fill, condition estimate, or IQR was measured.

| Width | Order / nnz | Contrast | faer factor + solve (ms) | rsparse factor + solve (ms) | KLU symbolic / numeric / solve (ms) | KLU backward error | KLU max voltage error (V) | KLU source-current error (A) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 8 | 65 / 290 | 1 | 0.069 | 0.061 | 0.021 / 0.015 / 0.001 | 2.303e-16 | 8.882e-16 | 1.110e-16 |
| 8 | 65 / 290 | 1e6 | 0.069 | 0.062 | 0.021 / 0.015 / 0.001 | 1.599e-16 | 1.776e-15 | 2.220e-15 |
| 16 | 257 / 1218 | 1 | 0.394 | 0.362 | 0.090 / 0.087 / 0.005 | 3.898e-16 | 1.776e-15 | 3.886e-16 |
| 16 | 257 / 1218 | 1e6 | 0.395 | 0.359 | 0.089 / 0.088 / 0.005 | 3.275e-16 | 6.350e-14 | 3.331e-14 |
| 32 | 1025 / 4994 | 1 | 2.754 | 2.442 | 0.303 / 0.578 / 0.023 | 5.934e-16 | 2.220e-15 | 5.551e-17 |
| 32 | 1025 / 4994 | 1e6 | 2.751 | 2.376 | 0.306 / 0.579 / 0.023 | 4.681e-16 | 4.288e-13 | 1.843e-13 |
| 64 | 4097 / 20226 | 1 | 22.033 | 18.944 | 1.020 / 3.805 / 0.112 | 7.192e-16 | 2.220e-15 | 1.110e-16 |
| 64 | 4097 / 20226 | 1e6 | 21.997 | 18.034 | 1.018 / 3.839 / 0.113 | 7.323e-16 | 2.754e-12 | 1.023e-12 |

All measured results passed the backward-error and forward-reference gates, including reconstructed signed edge currents. The timings show KLU substantially faster than these Rust paths for the larger cases on this host, while the small cases approach sub-millisecond timer resolution. This single generated fixture and one machine do not establish a general performance ranking or justify a production backend change.

| Fixture | Independent forward checks and absolute tolerances |
|---|---|
| Manufactured grid of width `w` | At every zero-based row `r` and column `c`, require `V(r,c) = 1 + (0.1r + 0.2c)/(w−1)` V within `1e-10 V`. Require ideal-source current from node 0 to ground of +0.25 A within `1e-10 A`. Reconstruct every edge current from the solved voltage drop and the 1 S conductance. Left to right it must equal `−0.2/(w−1)` A, and top to bottom `−0.1/(w−1)` A, within `2e-10 A`. This allows the sum of the two endpoint voltage tolerances across a 1 S edge. |
| Independent DC divider | Stamp a 12 V ideal source to ground, 1 kΩ from supply to output, and 2 kΩ from output to ground. Set the RHS directly from the source and zero external current injections. Series resistance gives `12 V / 3 kΩ = 4 mA`, hence output 8 V, each resistor current +4 mA toward ground and source current −4 mA from its positive to negative terminal. Use the existing divider test's absolute tolerances of `1e-12 V` and `1e-15 A` for this small, well-scaled fixture. [DC divider test](../crates/circuit/src/lib.rs) |

### Conditioning and later reuse trials

Outside the timed phases, run `klu_condest` for an estimate of the matrix 1-norm condition number. Record `klu_rcond` separately as the ratio of the smallest to largest absolute diagonal of U, along with reciprocal pivot growth from `klu_rgrowth` and each routine's status. Report the MNA scaling with each estimate. The unscaled SI equations mix current-balance rows in amperes with voltage constraints in volts, and voltage unknowns with branch currents. Row and column unit choices therefore change the matrix condition number. For scaled comparisons, specify voltage and current reference scales for rows and unknowns, apply the same scaling to both inputs, recover solutions in SI, and evaluate physical errors on the original equations. Record any additional internal solver equilibration. [KLU diagnostics API](https://raw.githubusercontent.com/DrTimothyAldenDavis/SuiteSparse/v7.14.1/KLU/Include/klu.h)

### Weak-shunt grid and near-floating same-pattern refactor trial

The 4×4 resistor grid in `sparse_solver_bakeoff.rs` has 1 S edges, `1e-12 S` ground shunts (edge-to-shunt coefficient ratio `1e12`), and an ideal 1 V source from node 0 to ground. That ideal source anchors the common mode. The fixture therefore demonstrates a large coefficient contrast, not a near-floating network, and this contrast alone is not evidence of a particular condition number. The manufactured state is checked with the componentwise backward error on original SI equations, `eta <= 1e-12`, for faer, rsparse, and (when enabled) KLU. No tight forward-voltage gate or condition-number claim is made for this grid trial. The shunt must remain represented in f64 matrix assembly; a separate test rejects a contrast at which it rounds away.

The `klu_refactor_stability` example compares the safe adapter's same-pattern `klu_refactor` with a fresh KLU session, symbolic analysis, and numeric factorization at each update. Its two-node resistive fixture is the near-floating case: edge conductance `g = 1 S`, equal node-to-ground shunts `eps`, and a current source injecting a value derived from `eps` into node 0. With node-voltage unknowns in volts, both KCL rows are in amperes and the matrix coefficients are in siemens:

```text
[g + eps  -g     ] [V0] = [ I ]
[-g        g + eps] [V1]   [ 0 ]
```

The current source direction is from ground into node 0 (positive RHS); the CSC pattern contains all four matrix entries and is held fixed while `eps` takes the sequence `1e-6, 1e-9, 1e-12, 1e-9, 1e-6, 1e-3 S`. Define `d = fl64(g + eps)`, where the addition is performed in f64, and `Delta = (d - g)(d + g)`. The manufactured state and RHS are:

```text
V1* = 1 V
V0* = (d / g) V1*
I   = (Delta / g) V1* > 0 A
b   = [I, 0 A]^T
```

These expressions solve the assembled matrix using its actual rounded `d`: the second row is `-g V0* + d V1* = 0`, and the first is `d V0* - g V1* = I`. Thus the current is scaled with `eps`, keeping both reference voltages near 1 V across the sweep rather than letting the forward tolerance exceed the reference state. The source direction is from ground into node 0. The exact 1-norm condition number of this 2×2 voltage matrix is `(d + g)/(d - g)`; its large values reflect the weak common-mode shunts. Original-equation componentwise backward error is gated at `1e-12` for every refactor and fresh solution. For each solution independently, absolute maximum voltage error against the manufactured state is gated at `1e-8 V` when `eps >= 1e-6 S`; at that subset the reference state is approximately 1 V, so this is a `1e-8` relative voltage gate. The gate is intentionally omitted for `eps <= 1e-9 S`, where the matrix condition estimate is large: both forward errors are still reported, but backward stability alone is not an accuracy claim. Refactor-versus-fresh maximum voltage difference is also gated at `1e-8 V` for `eps >= 1e-6 S`. These are fixture acceptance thresholds, not general error bounds. Condition estimate, KLU's U-diagonal ratio (`rcond`), reciprocal pivot growth, statuses, and phase timings are reported; the diagnostic quantities have no extra pass/fail threshold in this trial.

Reproduction on the Linux machine used for the earlier KLU run:

```sh
env \
  SUITESPARSE_INCLUDE_DIR=/tmp/electrocad-suitesparse-7.14.1-1/usr/include/suitesparse \
  SUITESPARSE_LIBRARY_DIR=/tmp/electrocad-suitesparse-7.14.1-1/usr/lib \
  LD_LIBRARY_PATH=/tmp/electrocad-suitesparse-7.14.1-1/usr/lib \
  cargo run -p electrocad-circuit --features klu-benchmark \
    --example klu_refactor_stability
```

On Linux x86_64 with the extracted Arch `suitesparse 7.14.1-1` package (KLU 2.3.6), all six refactors succeeded. Both refactor and fresh factors had maximum componentwise backward error `1.220830e-16`; their maximum reported refactor/fresh voltage difference was `0 V` at CSV precision. The largest estimated 1-norm condition number was `1.999822e12` at `eps = 1e-12 S`, with KLU `rcond = 2.000178e-12` and reciprocal pivot growth `1.0`, consistent with the weak-shunt matrix and its f64-rounded diagonal. The largest known-state forward error among the forward-error-gated `eps >= 1e-6 S` cases was `3.118239e-11 V`; the largest reported error over all cases was `1.5e-9 V` at `eps = 1e-9 S`, where forward error is deliberately reported without gating. These timings from one unoptimized run measure KLU refactor-call time (the adapter's defensive CSC copies and post-refactor `klu_rcond` safety check are outside that timer) and fresh setup/analyze/factor/solve phases; they are execution evidence, not an end-to-end performance comparison. This result covers one small resistor family and one Linux native-library setup; it does not establish KLU refactor stability generally, formal rank detection, or a backend preference.

The example's stop/fallback policy is explicit: if refactoring or the adapter's post-refactor safety check fails, the reason is written to the CSV `refactor_failure_reason` field with CSV escaping; the already-computed fresh solution and diagnostics are reported as `fallback-fresh`, and its fresh factors seed the next update. A non-finite result, backward error above `1e-12`, or (for `eps >= 1e-6 S`) either fresh or refactor known-state forward error, or refactor/fresh agreement error, above `1e-8 V` stops the run as a failed gate; it is not silently accepted or retried. The fresh known-state gate is applied before branching, so it also covers the fallback path. After refactor, the adapter calls `klu_rcond` outside the timer and rejects failed, non-finite, or non-positive U-diagonal ratios before exposing factors. This conservative guard catches zero pivots in SuiteSparse 7.14.1's singleton-block refactor path, which can report success; a nonsingular matrix whose ratio underflows to zero is also rejected. The check is not formal rank detection, and a positive ratio is not an accuracy guarantee. No cutoff is imposed on small positive `rcond` values or KLU's condition and pivot-growth diagnostics because this small trial does not calibrate one. The adapter rejects pattern changes before entering FFI. It passes private mutable copies of CSC arrays because the C binding accepts mutable pointers, and discards Numeric factors after a failed refactor or unusable post-refactor ratio. Callers must rebuild a fresh session after failure. Topology-change recovery and systematic threshold selection remain open. Clean Windows/macOS packaging, licensing review for distribution, and target ABI validation remain open; only this local Linux library/binding combination was compiled and run. [KLU guide](https://raw.githubusercontent.com/DrTimothyAldenDavis/SuiteSparse/v7.14.1/KLU/Doc/KLU_UserGuide.tex)

### Loaded voltage-divider same-pattern refactor trial

The `klu_refactor_loaded_divider` example extends the refactor check to a standard 12 V source, a fixed 1 kΩ series resistor, and a swept load. Its unknowns are supply-node voltage `Vs` in volts, output-node voltage `Vo` in volts, and ideal-source branch current `Is` in amperes. `Is` is positive from the source's positive terminal to ground, so it is negative while the source supplies current. The load current `Il = Vo/RL` is positive from the output node to ground. With conductances `Gs = 1/Rs` and `Gl = 1/RL`, the MNA rows and units are:

```text
[ Gs   -Gs    1 ] [ Vs ]   [  0 A ]
[-Gs  Gs+Gl   0 ] [ Vo ] = [  0 A ]
[  1     0    0 ] [ Is ]   [ 12 V ]
```

The first two rows are KCL in amperes; the final row is the ideal voltage-source constraint in volts. The CSC pattern remains fixed with column pointers `[0, 3, 5, 6]` and row indices `[0, 1, 2, 0, 1, 0]`; only the `Gs + Gl` coefficient changes. The sweep uses `RL = 100, 330, 1,000, 2,000, 10,000, 100,000 ohm`. Its independent closed-form state is `Vs* = 12 V`, `Vo* = 12 Gs/(Gs+Gl)`, `Is* = Gs(Vo*−Vs*) < 0 A`, and `Il* = Vo*/RL > 0 A`, with `|Is*| = Il*` up to floating-point rounding.

Every fresh and refactored solution must be finite, satisfy componentwise backward error `eta <= 1e-12` on each original SI row, match both node voltages within `1e-10 V`, and match both source and load currents within `1e-13 A`. Refactor-versus-fresh differences use the same voltage and current bounds. The absolute gates are fixture thresholds for this moderate range, not general solver error bounds or sweep-wide relative-error guarantees. The voltage bound is below `9.2e-11` relative to the smallest 1.09 V output. For current, at the 100 ohm load the reference is about 10.9 mA and `1e-13 A` is a relative tolerance below `1e-11`; at 100 kΩ the roughly 119 µA load current gives about `8.4e-10` relative. These limits were chosen to remain small against the whole reference range while allowing several orders of magnitude over the observed f64 roundoff in this fixture; the independent row-wise backward-error gate still checks the assembled equations. The backward error is dimensionless and evaluated separately per row because the MNA system mixes ampere KCL rows and a voltage constraint. KLU's condition estimate is reported with the unscaled MNA and should not be compared as a dimensionless physical accuracy guarantee.

Reproduce on the Linux machine and local SuiteSparse extraction used for the previous example:

```sh
env \
  SUITESPARSE_INCLUDE_DIR=/tmp/electrocad-suitesparse-7.14.1-1/usr/include/suitesparse \
  SUITESPARSE_LIBRARY_DIR=/tmp/electrocad-suitesparse-7.14.1-1/usr/lib \
  LD_LIBRARY_PATH=/tmp/electrocad-suitesparse-7.14.1-1/usr/lib \
  cargo run -p electrocad-circuit --features klu-benchmark \
    --example klu_refactor_loaded_divider
```

In one unoptimized Linux x86_64 run with Arch `suitesparse 7.14.1-1` (KLU 2.3.6), all six same-pattern refactors succeeded. Maximum fresh/refactor componentwise backward error was `7.228014e-17`; maximum analytic voltage error was `2.220446e-16 V`; maximum source- or load-current error was `1.734723e-18 A`. KLU reported maximum estimated 1-norm condition number `9.930713e2`, `rcond = 1`, and reciprocal pivot growth `1` over the sweep. These are fixture observations; the KLU diagnostics are not formal rank tests or error bounds. The single-run timings are execution evidence only: refactor-call timing excludes the adapter's defensive CSC copies and post-refactor `klu_rcond` guard, and no backend performance claim follows. The experiment covers one small loaded-divider family and one Linux native-library setup; it does not establish general refactor stability or backend preference.

### Three-stage backward-Euler RC ladder bake-off

The `sparse_rc_ladder_bakeoff` example adds a five-unknown, multi-node circuit family to the one-shot and same-pattern refactor comparison. It contains an ideal `12 V` source, three series `1 kΩ` resistors, and one `1 µF` capacitor from each of three downstream nodes to ground. Unknowns are `[Vsource, V1, V2, V3, Isource]`, with source current positive from the source's positive terminal to ground. Rows 0–3 are KCL equations in amperes; row 4 is the ideal-source voltage constraint in volts.

Each fixture represents the first backward-Euler step after a `12 V` source is applied at `t = 0`, with all three capacitor initial voltages zero. The capacitor companion conductance is `Gc = C/dt`; its history-current source is zero for these initial conditions. With `G = 1/R` and `alpha = Gc/G = RC/dt`, the node equations reduce to:

```text
D  = 1 + 6 alpha + 5 alpha^2 + alpha^3
V1 = Vs (1 + 3 alpha + alpha^2) / D
V2 = Vs (1 + alpha) / D
V3 = Vs / D
Is = -G (Vs - V1)
```

The negative source branch current indicates that the ideal source supplies current under the declared positive-to-ground convention. This closed form is a reference for the assembled backward-Euler ladder equations. The sweep is a numerical matrix-solver experiment, not a time-domain circuit validation or a simulated multi-step trajectory.

The time-step sweep is `dt = 0.1, 0.25, 1, 4, 10 ms`, corresponding to `alpha = 10, 4, 1, 0.25, 0.1`. All fixtures have dimension 5 and the same 12-entry CSC pattern. The example checks every accepted solution against the original, unfactored SI rows using componentwise backward error `eta <= 1e-12`, maximum node-voltage error `<= 1e-10 V`, and source-current error `<= 1e-13 A`. The absolute forward-error gates are roughly four orders of magnitude above the maximum observed f64 errors (`5.33e-15 V` and `2.60e-18 A`) in the seven-repetition run; they remain about `1.3e-8` relative to the smallest reference node voltage and `4.1e-11` relative to the smallest absolute source current in this sweep. They are fixture gates for this moderate parameter range, not general solver bounds. The independent per-row backward-error gate also checks the assembled equations without mixing ampere and volt rows. Tests check the reference state against the original CSC equations and verify pattern invariance across the sweep.

Faer is measured in three modes. `one_shot` calls `sp_lu()` and reports the combined symbolic-plus-numeric factorization under `one_shot_ms`; it does not claim to separate those phases. `fresh_explicit_phases` calls `SymbolicLu::try_new`, `Lu::try_new_with_symbolic`, and solve separately, reporting `symbolic_ms`, `numeric_ms`, and `solve_ms`. The `same_pattern_symbolic_reuse_step` rows reuse the base pattern's faer `SymbolicLu`, but call `Lu::try_new_with_symbolic` anew for every time step. Faer therefore selects fresh numeric pivots per target: this is symbolic-analysis reuse, not numeric refactorization and not the fixed-pivot behavior of KLU `klu_refactor`. Before each reused factorization, the harness compares matrix dimension, all CSC column pointers, and all row indices exactly. Per-step `workflow_total_ms` covers that target's conversion, guard, factorization, solve, and validation; it excludes the shared symbolic analysis. The `same_pattern_symbolic_reuse_sequence` summary row has `dt_s=sequence`; its `symbolic_ms` is the once-per-repetition analysis time, `conversion_ms` sums conversion of the seed and every target matrix, and `workflow_total_ms` measures the complete five-target sequence including the single analysis. Numeric and solve phase medians remain in the five per-target rows, so do not sum the per-step totals to estimate the sequence total. Empty timing cells mean that a phase is combined with another phase or is not applicable.

Rsparse's `lusol` does not expose a factor/solve split, so its `solve_ms` includes both operations. With `--features klu-benchmark`, the example additionally compares a fresh KLU analyze/factor/solve with KLU same-pattern refactor from a `dt = 1 ms` factorization. The KLU refactor rows report conversion of both the seed and target CSC matrices in the combined `conversion_ms` field, followed by setup, symbolic analysis, and numeric factorization of the seed matrix, then the refactor and solve for the target matrix. `workflow_total_ms` includes this seed work; compare the separate `refactor_ms` and `solve_ms` for the steady-state update cost. KLU's reported condition, U-diagonal ratio, and reciprocal pivot growth are diagnostics, not rank tests or accuracy guarantees. The adapter's defensive CSC copies and post-refactor `klu_rcond` check are outside `refactor_ms`, as with the earlier KLU examples.

Reproduce the pure-Rust run with:

```sh
cargo run -p electrocad-circuit --example sparse_rc_ladder_bakeoff -- --repetitions 7
```

On Linux x86_64 with the local Arch `suitesparse 7.14.1-1` package (KLU 2.3.6), the optional KLU run used:

```sh
env \
  SUITESPARSE_INCLUDE_DIR=/tmp/electrocad-suitesparse-7.14.1-1/usr/include/suitesparse \
  SUITESPARSE_LIBRARY_DIR=/tmp/electrocad-suitesparse-7.14.1-1/usr/lib \
  LD_LIBRARY_PATH=/tmp/electrocad-suitesparse-7.14.1-1/usr/lib \
  cargo run -p electrocad-circuit --features klu-benchmark \
    --example sparse_rc_ladder_bakeoff -- --repetitions 7
```

In one unoptimized local run, all five time steps passed for faer, rsparse, fresh KLU, and KLU refactor. Maximum observed componentwise backward error was `1.603e-16`; maximum node-voltage error was `5.330e-15 V`; maximum source-current error was `2.603e-18 A`. KLU's maximum estimated 1-norm condition number was `3.952e3`, with minimum reported `rcond = 0.4401` and reciprocal pivot growth `1.0`. The recorded timings were from a tiny five-unknown development-build case and are dominated by local implementation and measurement overhead; they are execution evidence only and do not support a backend speed ranking. This adds one passive RC ladder family and one Linux KLU environment; it does not establish general refactor stability, transient accuracy beyond this one-step analytic reference, formal rank diagnosis, or production backend preference.

The faer comparison was extended to distinguish one-shot `sp_lu()` (`one_shot_ms`), explicit symbolic/numeric/solve phases, and same-pattern symbolic-analysis reuse. Each reused target still gets a fresh numeric LU factorization and fresh pivot selection; this is not KLU's fixed-pivot numeric refactor. A 101-repetition release run on Linux x86_64 with Rust 1.97.1 and an AMD Ryzen 7 2700X passed all five target steps. Maximum reported componentwise backward error was `1.085e-16`, maximum node-voltage error `2.665e-15 V`, and maximum source-current error `2.603e-18 A`. Explicit symbolic analysis measured `1.020–1.030 us` per target, numeric factorization `0.930–0.950 us`, and solve `0.270 us`; reused numeric factorization was `0.960–1.040 us`. The separate sequence summary reports `1.040 us` for one symbolic analysis and `11.140 us` total workflow for all five targets, including aggregate CSC conversions. The 21-column raw CSV is retained alongside the [implementation report](ux-evidence/faer-symbolic-reuse-2026-12-04/implementation.md). These microsecond-scale measurements are fixture-specific and noise-sensitive; they do not establish a general speedup or solver preference. The exact command, phase semantics, and limitations are recorded in that report.

### Multi-step single-pole backward-Euler RC charging/discharge exercise

The dev-only `sparse_rc_transient_bakeoff` example exercises repeated solves
over charging and discharge of one passive series-RC circuit. It uses a
`12 V` ideal source, a `1 kΩ` resistor, and a `1 μF` capacitor to ground.
Unknowns are `[Vsource, Vcapacitor, Isource]`; source current is positive from
the source's positive terminal to ground. At fixed `dt`, the three-unknown,
six-nonzero CSC matrix remains unchanged while the backward-Euler history
current updates the right-hand side:

```text
G  = 1 / R
Gc = C / dt
A  = [[ G, -G,    1 ],
      [-G, G+Gc,   0 ],
      [ 1,   0,    0 ]]
b_n = [0, Gc * V_(n-1), Vs]
V_n = (G * Vs + Gc * V_(n-1)) / (G + Gc)
```

Both trajectories use this same matrix and CSC pattern. Charging starts with
`V_0 = 0` and applies `Vs = 12 V`; its independent closed-form discrete
reference is `V_n = Vs * (1 - beta^n)`. Discharge starts with `V_0 = 12 V`
and holds an ideal `Vs = 0 V` source; its discrete reference is
`V_n = V_0 * beta^n`. Both use
`beta = Gc / (G + Gc) = 1/(1 + dt/(R*C))`. With source current positive from
the source-positive node to ground, `Is = (V_n - Vs)/R`: it is negative while
the source supplies charging current and positive as the capacitor discharges
into the zero-volt source branch. The continuous references are respectively
`V(t) = Vs + (V_0 - Vs) * exp(-t/(R*C))` and
`V(t) = V_0 * exp(-t/(R*C))`. The difference from each discrete reference is
backward-Euler truncation, not sparse-solver error.

The fixed end time is `5 ms` (`5 R C`) and the time steps are `0.5`, `0.25`,
and `0.125 ms`, giving 10, 20, and 40 steps. Both backends run all six
scenario/time-step combinations. Every row checks source-current polarity,
both node voltages, and source current against the independent discrete
reference with absolute gates of `1e-12 V` and `1e-15 A`. Each also computes
componentwise backward error on the original CSC rows,
`eta = max_i |b_i - (A*x)_i| / (|b_i| + sum_j |A_ij*x_j|)`, with the unchanged
`1e-12` limit. These limits apply only to this three-unknown fixture; they are
not general solver accuracy bounds. The componentwise metric is strict for an
exact-zero constraint: roundoff in a zero-RHS row can give `eta = 1` even when
its absolute residual is far below the voltage forward gate. This is the
standard componentwise backward error associated with the smallest relative
componentwise perturbation to `A` and `b` that makes the computed solution
exact; it does not measure the physical magnitude of the voltage violation.
See [Higham, *Accuracy and Stability of Numerical Algorithms*, Chapter 7,
Section 7.2](https://epubs.siam.org/doi/abs/10.1137/1.9780898718027.ch7) and the
[Oettli–Prager theorem](https://doi.org/10.1007/BF01386090). LAPACK `DGERFS`
uses the same componentwise denominator; its `SAFE1`/`SAFE2` adjustment
protects calculations near the floating-point safe minimum, not a physical
voltage tolerance ([reference implementation](https://netlib.org/lapack/explore-html/df/d32/dgerfs_8f_source.html)). The example preserves and reports
that outcome as a failed eta gate instead of scaling away the residual. It
separately reports the fixture-specific absolute voltage/current gates; it
does not call an eta failure a backward-error pass.

A future typed row-residual criterion could be separate from eta:
`|r_i| <= tau_abs,i + tau_rel * (|b_i| + sum_j |A_ij*x_j|)`. The relative
tolerance is dimensionless, while each absolute tolerance carries that row's
equation unit (amperes for KCL, volts for a voltage constraint). This would
require explicit accuracy requirements and validation over additional
zero-RHS constraints and voltage/current scales. The current `1e-12 V` gate
supports this fixture's reference check only and must not become a default
solver tolerance. PETSc documents an absolute-plus-relative norm criterion,
but that normwise rule is not itself a mixed-unit, rowwise MNA policy
([KSP convergence criteria](https://petsc.org/release/manual/ksp/)).

Halving `dt` reduced the maximum absolute
backward-Euler-to-continuous voltage difference over either sampled trajectory
from `0.918780 V` to `0.500647 V` to `0.262379 V`, showing the expected
first-order trend. It is reported separately from solver error.

Faer factors the unchanged matrix once and reuses that factorization for each
history-dependent right-hand side. The current `rsparse::lusol` API bundles
factorization and solve, so that backend runs the bundled operation per step;
the example leaves its factorization timing field blank. Its default comparison
keeps rsparse's AMD ordering (`order=1`). The example emits every CSV row and
returns nonzero when any acceptance gate fails. The printed development-build
timings are a single local run and are not a fair backend ranking. This fixture
does not change the provisional faer production choice or test topology
changes. Run with:

```sh
cargo test -p electrocad-circuit --example sparse_rc_transient_bakeoff
cargo run -p electrocad-circuit --example sparse_rc_transient_bakeoff
```

In the recorded Rust 1.97.1 debug run, all six faer rows and all three rsparse
charging rows passed. The three rsparse discharge rows completed their full
trajectories and passed the absolute voltage/current gates, but each failed
the componentwise backward-error limit in source-voltage constraint row 2.
Their global and source-row eta were exactly `1`; the maximum absolute
source-voltage residual was `8.673617380e-16 V` at 10 steps and
`1.734723476e-15 V` at 20 and 40 steps. Forward-reference errors for those
rows remained at or below `1.776356839e-15 V` and `3.469446952e-18 A`,
respectively. This is an ordering-sensitive diagnostic for the zero-source
RHS: the row's backward-error denominator is the tiny computed source-node
value, so the relative eta is 1 despite the small absolute voltage residual.
The eta gate is retained unchanged. Across all rows, maximum reported eta was
`1`, maximum discrete-reference voltage error was `1.243449788e-14 V`, and
maximum source-current error was `1.241411487e-17 A`. Six focused tests pass,
including tests that require the rsparse discharge failure classification and
all 12 CSV result rows; the example intentionally exits nonzero because three
rows failed the strict eta gate. This adds repeated-RHS evidence for one
three-unknown RC circuit only. It does not validate a multi-step three-stage
ladder, a general transient MNA solver, KLU behavior, formal rank diagnostics,
or cross-platform FFI packaging.

**Separate rsparse ordering diagnostic (not in the default CSV):** a focused
test reruns only the discharge trajectory with rsparse natural ordering
(`order=0`), leaving the default AMD ordering above unchanged. Natural ordering
produced exact zero source-node residual in all three runs and passed the same
eta, voltage, and current gates; maximum eta by 10/20/40-step case was
`9.147955830e-17`, `9.795786257e-17`, and `1.086468496e-16`. This single
fixture observation demonstrates ordering sensitivity for the zero-RHS
constraint. It is not a fallback path, a general claim about rsparse, or a
backend performance/quality ranking. Reproduce just this observation with:

```sh
cargo test -p electrocad-circuit --example sparse_rc_transient_bakeoff \
  natural_order_diagnostic_resolves_the_zero_source_row_residual
```

### Repeated-RHS two-mode RC network

The dev-only `sparse_rc_two_pole_bakeoff` example adds a second passive
transient topology with two distinct decay modes. The fixed-temperature
lumped network has a `12 mA` Norton source injecting into node 1, a `1 kΩ`
resistor from node 1 to ground, a `1 kΩ` resistor between nodes 1 and 2, and a
`1 μF` capacitor from each node to ground. Both capacitor initial voltages are
zero. Capacitor branch current is positive from node to ground;
backward-Euler history current is on the right-hand side of each KCL equation.
This is a numerical fixture, not a production component model.

At `dt = 1 ms`, each capacitor companion conductance is `1 mS`. The original
SI KCL system is

```text
A = 1 mS * [[ 3, -1],
            [-1,  2]]
b_n = [12 mA + (1 mS) * V1_(n-1),
       (1 mS) * V2_(n-1)]
```

With voltages represented in V and the source/history currents in mA, the
state recurrence is
`v_n = (1/5) * [[2,1],[1,3]] * (v_(n-1) + [12,0])`. The two backward-Euler
decay multipliers are `(5 ± sqrt(5))/10`, approximately `0.723607` and
`0.276393`. An independently evaluated integer recurrence stores `v_n` as
`N_n / 5^n`, where
`N_n = [[2,1],[1,3]] * (N_(n-1) + [12*5^(n-1),0])` and `N_0 = [0,0]`.
Checked `i128` arithmetic creates the rational states before their final f64
conversion; first-step references are `(4.8,2.4) V`, `(7.2,4.8) V`, and
`(8.64,6.72) V`.

The exact continuous solution is evaluated separately from the discrete
reference. Its normalized conductance matrix is
`H = [[2,-1],[-1,1]]`; modal rates are
`1000*(3 ± sqrt(5))/2 s^-1`. The implementation evaluates the two spectral
projectors against the initial error `[12,12] V`. The largest discrete-to-
continuous difference over 40 steps is reported as backward-Euler
truncation, not solver error.

Faer factors the unchanged 2×2 CSC matrix once and solves 40 history-dependent
right-hand sides. The rsparse API bundles factorization and solve per right-
hand side; its fixed CSC pattern is kept unchanged. Every step checks the
original two KCL rows with componentwise backward error
`eta = max_i |b_i - A_i*x| / (|b_i| + sum_j |A_ij*x_j|)` and compares node
voltages against the exact rational discrete reference. Gates are `eta <=
1e-12` and maximum voltage error `<= 1e-11 V`. The latter is more than three
orders above the observed f64/reference-conversion error (`5.33e-15 V`) and is
fixture-specific. Across the 40-step run, maximum eta was `1.13e-16` for
rsparse and `1.08e-16` for faer; maximum BE truncation was `1.03156 V`. This
single result does not rank backends, establish general conditioning or rank
diagnostics, or validate a production transient solver.

Reproduce with:

```sh
cargo test -p electrocad-circuit --example sparse_rc_two_pole_bakeoff
cargo run -p electrocad-circuit --example sparse_rc_two_pole_bakeoff
```

### Repeated-RHS series RLC trajectory

The dev-only `sparse_series_rlc_bakeoff` example adds an inductor branch
current to the repeated-RHS comparisons. It models a synthetic 1 V ideal
source, 1 Ω resistor, 1 H inductor, and 1 F capacitor with a 1 s
backward-Euler step. Initial inductor current and capacitor voltage are zero.
The source branch current is positive from the source's positive terminal to
ground, so it is negative while supplying the circuit. Inductor current is
positive from the resistor/inductor junction toward the inductor/capacitor
junction; capacitor current is positive from that junction to ground. This is
a lumped linear benchmark fixture, not a production transient model.

The unknown order is `[Vs, V1, V2, iL, Is]`: source-node voltage, the
resistor/inductor junction voltage, the inductor/capacitor junction voltage,
inductor current, and source current. The original SI MNA equations are:

```text
KCL at source node (A):  (Vs - V1)/R + Is = 0
KCL at resistor/L node (A): (V1 - Vs)/R + iL = 0
KCL at L/C node (A):    (C/dt) V2 - iL = (C/dt) v_(n-1)
Inductor row (V):       V1 - V2 - (L/dt) iL = -(L/dt) i_(n-1)
Ideal source row (V):   Vs = 1 V
```

For `R=L=C=dt=1` in SI, eliminating the source and junction voltages gives
`i_n = (1 + i_(n-1) - v_(n-1))/3` and `v_n = v_(n-1) + i_n`. Starting from
`i_0=v_0=0`, the independent discrete reference stores both states over
`D_n=3^n`:

```text
I_n = D_(n-1) + I_(n-1) - V_(n-1)
V_n = D_(n-1) + I_(n-1) + 2 V_(n-1)
D_n = 3 D_(n-1)
i_n = I_n / D_n,   v_n = V_n / D_n
```

The numerator/denominator recurrence uses checked `i128` operations for all 40
steps before converting each exact rational state to `f64`. Its first five
`(i_n, v_n)` states are `(1/3,1/3)`, `(1/3,2/3)`, `(2/9,8/9)`, `(1/9,1)`,
and `(1/27,28/27)` in SI units.

The continuous step response is evaluated separately. With damping rate
`α=R/(2L)=0.5 s^-1` and damped angular frequency
`ω=sqrt(1/(LC)-α²)=sqrt(3)/2 rad/s`,

```text
i(t) = 2/sqrt(3) * exp(-t/2) * sin(sqrt(3)*t/2) A
vC(t) = 1 - exp(-t/2) * [cos(sqrt(3)*t/2)
                         + sin(sqrt(3)*t/2)/sqrt(3)] V
```

Faer factors the unchanged 5×5 CSC matrix once and solves 40 history-dependent
right-hand sides. Rsparse's `lusol` bundles factorization and solve per RHS;
this exercise evaluates repeated-solve correctness, not factor reuse or timing.
Every backend step checks componentwise backward error on all five original
SI equations, all node voltages, and resistor/inductor/source branch currents
against the exact discrete reference. The gates are `eta <= 1e-12`, node error
`<= 1e-12 V`, and branch-current error `<= 1e-12 A`; the forward checks remain
separate from the mixed-unit row residual. Across 40 steps, faer reached
maximum eta `1.67e-16`, voltage error `4.44e-16 V`, and current error
`3.40e-16 A`; rsparse reached `1.11e-16`, `4.44e-16 V`, and `1.18e-16 A`.
The largest backward-Euler-to-continuous differences were `0.2355 V` and
`0.2002 A`. These are time-discretization differences, not sparse-solver
errors. Five example tests cover the exact early states, both backend
trajectories, continuous response limits, non-finite inputs, and CSV separation
of solver and truncation errors. This coarse-step single topology neither
validates transient accuracy nor ranks backends.

Reproduce with:

```sh
cargo test -p electrocad-circuit --example sparse_series_rlc_bakeoff
cargo run -p electrocad-circuit --example sparse_series_rlc_bakeoff
```

### Fixed-pattern near-floating and exact-singular two-node matrix

The test-only fixture compares faer and rsparse on two node-voltage unknowns
`[V0, V1]` in volts and two KCL rows in amperes. A `g = 1 S` edge joins the
nodes; an equal shunt conductance `epsilon` connects each node to ground. The
assembled symmetric matrix is

```text
A = [ d  -g ]    d = fl64(g + epsilon)
    [ -g  d  ]
```

The right-hand side is manufactured from `x* = [1 V, 0 V]` as
`b = A x* = [d, -g] A`. All four coefficients remain present and nonzero in
the CSC input for every case, so the sparsity pattern is fixed. For the actual
stored f64 diagonal `d`, the matrix eigenvalues are `lambda_common = d - g`
and `lambda_differential = d + g`. At positive `epsilon`, both are positive,
the matrix has rank two, and its exact 2-norm condition number is
`(d + g)/(d - g)`. At `epsilon = 0`, `d = g`, the common vector `[1, 1]` is an
exact null vector, and the compatible right-hand side has infinitely many
solutions `x* + a[1, 1]`; the matrix is rank one regardless of the backend's
response.

The nominal shunt sweep is `epsilon = 1e-6, 1e-9, 1e-12, 0 S`. Because
`d` is rounded before factorization, the positive-`epsilon` references use the
actual stored diagonal:

| Nominal `epsilon` (S) | Stored `d` (S) | `lambda_common = d - g` (S) | `kappa_2 = (d + g)/(d - g)` |
|---:|---:|---:|---:|
| `1e-6` | `1.000001` | `9.9999999991773336e-7` | `2.0000010001645335e6` |
| `1e-9` | `1.000000001` | `1.000000082740371e-9` | `1.9999998355192716e9` |
| `1e-12` | `1.000000000001` | `1.000088900582341e-12` | `1.99982221464154e12` |

For every nonsingular case, both backend solutions must be finite and pass the
bake-off's established componentwise backward-error gate `eta <= 1e-12` on
each original KCL row. This checks the original equations and retains the
existing margin for `f64` assembly/solve roundoff; it is distinct from
conditioning-sensitive forward error. At the moderately conditioned
`epsilon = 1e-6 S` case (`kappa_2` about `2e6`), maximum voltage error against
the manufactured state is gated at `1e-8 V`, which is a relative `1e-8`
threshold at the `1 V` reference and retains eight decimal places. For
binary64 unit roundoff `u = 2^-53`, it is about `45 * kappa_2 * u` for this
matrix; that is a tolerance-selection scale estimate, not a formal forward
error bound. This fixture-specific gate is not generalized to other systems.
Forward errors at
`epsilon = 1e-9` and `1e-12 S` are reported without a pass threshold, since
conditioning can amplify roundoff. In the recorded run, both backends returned
the exact manufactured state and zero computed eta for all three nonsingular
cases; these observations do not establish behavior for other matrices with
similar condition numbers.

For the exact singular case, this run's faer solve returned a non-finite first
unknown, and rsparse returned `Could not find a pivot`. The test records those
library outcomes, but does not require a particular outcome or present it as
formal numerical-rank detection. The algebraic nullspace and rank-one
classification come from the reference matrix itself. This is one small
two-node resistor matrix fixture, not a general rank detector, an error bound,
or a backend ranking. KLU and production circuit error handling are not part of
this fixture.

Reproduce the cross-backend check with:

```sh
cargo test -p electrocad-circuit --example sparse_solver_bakeoff \
  near_floating_two_node_resistors_compare_sparse_backend_quality_without_claiming_rank_detection \
  -- --nocapture
```

## Current conclusion and uncertainty

No production solver selection is made. Keep **faer as the provisional production LU backend**: the new one-host grid results favor KLU performance at larger sizes, but the evidence is limited to one generated resistor-grid family and one Linux machine. **KLU is now a measured benchmark candidate** with explicit analyze/factor/refactor and useful diagnostics; it still brings LGPL/build/distribution costs, and fast refactor retains pivot order. **SuperLU is a credible BSD-licensed general sparse LU comparison**, with strong scaling and error-estimation tools, but its BLAS/CMake integration may be disproportionate for the first circuit sizes.

The benchmark establishes performance and accuracy observations only for the generated resistor-grid and a limited set of small circuit fixtures on the tested Linux host: a two-node resistor, loaded divider, two-leg multi-loop resistive bridge, one hand-stamped nonsymmetric VCVS matrix, a three-stage one-step RC ladder, single-pole and two-mode repeated-RHS RC networks, one repeated-RHS series RLC network, and the test-only two-node near-floating/exact-singular matrix sweep. The bridge adds a useful passive multi-loop reference but is one moderate-scale fixture, not broad circuit-family coverage or a timed benchmark. The series RLC case checks a single coarse backward-Euler trajectory and does not establish transient accuracy. The two-node sweep adds one exact compatible singular reference and condition-sensitive samples, but it is not a general numerical-rank detector or solver ranking. The opt-in typed rowwise mixed residual diagnostic keeps the observed rsparse AMD zero-source `eta = 1` failure visible and does not alter solver acceptance. Keep the solver boundary replaceable. Remaining work includes general numerical rank/conditioning diagnostics, topology-change recovery, additional same-pattern refactor stability cases, broader representative circuits, and clean Windows/macOS packaging before any production backend decision.
