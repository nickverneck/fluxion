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
| **SuiteSparse KLU** | SuiteSparse `7.14.1`, KLU `2.3.6`; KLU is LGPL-2.1-or-later, with alternate licensing available by contacting the authors. Native C; no Rust MSRV. [SuiteSparse release notes](https://github.com/DrTimothyAldenDavis/SuiteSparse/releases), [KLU license](https://github.com/DrTimothyAldenDavis/SuiteSparse/blob/dev/KLU/Doc/License.txt) | Sparse LU with threshold partial pivoting, BTF decomposition and fill-reducing orderings. KLU is explicitly designed for SPICE-like circuit matrices. It exposes structural rank/singularity information and condition, reciprocal-condition, and pivot-growth checks. These are useful diagnostics but still require an independent componentwise backward-error check. [KLU guide](https://github.com/DrTimothyAldenDavis/SuiteSparse/blob/dev/KLU/Doc/KLU_UserGuide.tex) | Best domain match on paper. `klu_analyze` separates symbolic analysis from numeric `klu_factor`; `klu_refactor` handles changed values with unchanged CSC pattern. The guide warns refactor reuses the pivot order and can become unstable, recommending `rcond`, `rgrowth`, or `condest` checks. KLU needs KLU, BTF, SuiteSparse_config, AMD and COLAMD. FFI means C toolchain, native packaging for each target, index-width decisions, ownership/error mapping, and LGPL distribution review. [KLU guide: reuse and packages](https://github.com/DrTimothyAldenDavis/SuiteSparse/blob/dev/KLU/Doc/KLU_UserGuide.tex) |
| **SuperLU** | `7.0.1` (serial); BSD-style main license; native C, no Rust MSRV. Its license file lists separate MC64 external-use conditions for the ILU `xGSISX` path, which needs a separate review if used. [Release notes](https://github.com/xiaoyeli/superlu/blob/master/README), [license](https://github.com/xiaoyeli/superlu/blob/master/License.txt) | General sparse LU for nonsymmetric matrices with partial pivoting. Its expert driver can equilibrate, estimate condition number and pivot growth, refine, and return forward/backward error bounds. This is a stronger general-purpose diagnostic surface than a basic solve, though its target problem class is broader than MNA. [Official project page](https://portal.nersc.gov/project/sparse/superlu/), [expert driver](https://portal.nersc.gov/project/sparse/superlu/superlu_code_html/slu__ddefs_8h.html) | CMake/C compiler integration. A fast external BLAS can be specified; the project provides an internal CBLAS implementation that its README warns may be slow. METIS ordering is optional. The expert API supports reuse-related behavior, but this evaluation has not proved a safe, efficient same-pattern/refactor path through a minimal Rust adapter. More build and packaging work than faer; less MNA-specific than KLU. [Build instructions](https://github.com/xiaoyeli/superlu/blob/master/README) |
| **Russell `russell_sparse`** | `5.6.0`, MIT, Rust 1.85. [Crate metadata](https://crates.io/crates/russell_sparse/5.6.0) | Offers a pure-Rust `SolverFaer` backend, plus optional UMFPACK and MUMPS. Its documentation calls the pure-Rust backend a Faer LU port from `algebra_linear`; evaluate it separately from upstream faer, including numerical diagnostics and feature behavior. COO assembly permits duplicate stamps, then CSC/CSR conversion sums them. [Crate docs](https://docs.rs/russell_sparse/5.6.0/russell_sparse/) | A convenient adapter/benchmarking candidate. The docs say unchanged structure with changed values can be preprocessed again; a changed structure requires dropping/reallocating the solver. Its optional FFI backends add the corresponding native dependencies. Verify how much symbolic analysis is actually reused and whether error/status data is enough for our API. |
| **`rsparse`** | `1.2.1`, MIT; MSRV is not declared in checked metadata. [Crate metadata](https://crates.io/crates/rsparse/1.2.1) | Rust direct LU and QR APIs are documented for asymmetric systems; its sparse `lusol` accepts LU or QR selection and a tolerance. Documentation alone does not establish pivot stability, diagnostics quality, maintenance guarantees, or MNA accuracy. [LU solve API](https://docs.rs/rsparse/1.2.1/rsparse/fn.lusol.html) | No C build, but a small API and less evidence for circuit workloads. Include only if a first adapter is straightforward; check MSRV and same-pattern reuse before considering it a finalist. |

### Storage libraries that are not solver selections

`nalgebra-sparse 0.12.0` provides COO/CSR/CSC formats and arithmetic, but its own current-state docs say sparse system solvers are limited or unavailable; it is early and not battle-tested. `sprs 0.11.6` provides sparse storage and iterative methods such as BiCGSTAB, but that is not a substitute for evaluating a robust direct solver for the initial stiff, nonsymmetric/indefinite MNA systems. These may still be useful as assembly or iterative-method libraries after a concrete need is shown. [nalgebra-sparse docs](https://docs.rs/nalgebra-sparse/0.12.0/nalgebra_sparse/), [sprs docs](https://docs.rs/sprs/0.11.6/sprs/)

## Diagnostic contract regardless of backend

The simulation layer should depend on a narrow solver interface, not a library's matrix or error types. It should report distinct outcomes for malformed input, structural singularity, numeric singularity/ill-conditioning, factorization failure, and solve failure. Preserve the matrix's pre-factorization values and compute an independent componentwise backward error after every accepted solve:

```text
eta = max_i |b_i - (A*x)_i| / (|b_i| + sum_j |A_ij*x_j|)
```

This row-wise metric is dimensionless and avoids a global norm that can mix amperes and volts or let a large subnetwork hide a poor fit in a smaller one. A zero denominator is accepted only when its row residual is also zero. A small backward error does not guarantee an accurate solution for an ill-conditioned matrix, and it does not prove uniqueness. A backend's `success` status is not proof that the circuit equations were solved accurately. Record dimension, nonzero count, factorization/solve timings, backward error, backend warning/status, and any available condition or pivot-growth estimate. Keep physical convergence failures (such as Newton iteration failure) separate from linear-system errors.

For nonlinear and transient circuit solves, retain the exact sparsity pattern and a canonical CSC representation across Newton iterations/time steps when possible. Component values often change while topology does not, so symbolic reuse is valuable; switching/topology edits invalidate it. Reuse numeric factors only if the coefficient matrix itself is unchanged. For KLU's fast numeric `refactor`, re-run full analysis/factorization when stability indicators degrade; never treat fixed pattern as proof that the old pivot order remains safe. Include row/column scaling experiments because MNA mixes conductance equations and ideal-source constraints with potentially wide magnitudes.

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

## Current conclusion and uncertainty

No sparse solver is selected here. **faer is the lowest-friction Rust LU baseline**, and its sparse symbolic APIs make reuse plausible; a real implementation must test numerical stability, singular handling, and same-pattern numeric refactor. **KLU is the most circuit-specific native candidate** with explicit analyze/factor/refactor and useful diagnostics, but it brings LGPL/build/distribution costs and its fast refactor retains pivot order. **SuperLU is a credible BSD-licensed general sparse LU comparison**, with strong scaling and error-estimation tools, but its BLAS/CMake integration may be disproportionate for the first circuit sizes.

The doc/version review is not a bake-off and establishes no performance or numerical-accuracy winner. The first decision should follow the minimal reference plan above; keep the solver boundary replaceable until then.
