# Series RLC repeated-RHS bakeoff review

**Scope:** Independent numerical and source review of `crates/circuit/examples/sparse_series_rlc_bakeoff.rs` and its section in `docs/mna-solver-evaluation.md`. I made no product-source or numerical-methods edits.

## MNA formulation and signs

With unknown order `[Vs, V1, V2, iL, Is]`, the assembled original SI equations are consistent with the stated branch conventions:

```text
KCL source node (A):  (Vs - V1)/R + Is = 0
KCL R/L node (A):     (V1 - Vs)/R + iL = 0
KCL L/C node (A):     (C/dt) V2 - iL = (C/dt) v_prev
Inductor row (V):     V1 - V2 - (L/dt) iL = -(L/dt) i_prev
Source constraint (V): Vs = 1 V
```

The CSC pointer and row arrays encode exactly these 12 entries in a 5×5 system. Rows 0–2 are KCL in amperes; rows 3–4 are voltage equations. The inductor current is positive from the R/L node to the L/C node. `Is` is positive from source positive terminal to ground, hence `Is = -iL` while the source supplies the load. The capacitor row represents current from V2 to ground.

For `R=L=C=dt=1` SI units, KCL and the BE inductor relation reduce to `i_n=(1+i_(n-1)-v_(n-1))/3` and `v_n=v_(n-1)+i_n`. The code's shared-denominator integer recurrence is algebraically equivalent. I independently recomputed all 40 states with integer recurrence: the denominator is `3^40 = 12,157,665,459,056,928,801` (64 bits), maximum current numerator magnitude is `3,486,784,401` (32 bits), and maximum voltage numerator is the denominator itself (64 bits). These values are far below signed i128 capacity; the checked operations also fail explicitly if a future larger step count overflows. The first five rational states match the listed references.

## Continuous reference and reported errors

For this underdamped unit-parameter circuit, `alpha=R/(2L)=0.5 s^-1`, `omega_d=sqrt(1/(LC)-alpha^2)=sqrt(3)/2 rad/s`. Differentiating the capacitor step response gives the listed inductor-current response `i(t)=2/sqrt(3) exp(-t/2) sin(sqrt(3)t/2) A`; the capacitor expression uses `alpha/omega_d=1/sqrt(3)`. Initial and long-time limits are correct.

Independent evaluation at integer seconds 1–40 gives maximum BE-to-continuous differences `0.2354658785 V` at step 3 and `0.2001738618 A` at step 1. These are correctly named time-discretization/truncation differences and are not folded into either backend's discrete-state error or MNA backward error.

## Solver checks

Both backend loops reuse the unchanged CSC pattern and update only the history-dependent RHS. Faer factors once; rsparse's API performs a factor/solve for each RHS, and the report does not compare timing or claim factor reuse for rsparse. Each step independently checks all five original SI rows with componentwise backward error and checks all three node voltages, resistor current, inductor current, and source-current sign against the exact discrete state.

I reran the example. It reports:

| Backend | Maximum eta | Max node error | Max current error | Max BE truncation | Result |
|---|---:|---:|---:|---:|---|
| faer 0.24.4 | 1.665334537e−16 | 4.440892099e−16 V | 3.404530347e−16 A | 0.2354658785 V / 0.2001738618 A | PASS |
| rsparse 1.2.1 | 1.110222947e−16 | 4.440892099e−16 V | 1.184084298e−16 A | 0.2354658785 V / 0.2001738618 A | PASS |

The separate gates (`eta <= 1e-12`, node error `<=1e-12 V`, branch-current error `<=1e-12 A`) are much looser than observed binary64 error but fixture-specific. The documentation correctly states that this coarse-step single topology neither establishes transient accuracy nor ranks the backends or selects a production solver.

## Validation rerun

- `cargo test -p electrocad-circuit --example sparse_series_rlc_bakeoff` — 5 passed.
- `cargo test -p electrocad-circuit` — 54 passed, 0 failed.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed.
- `cargo fmt --all --check` — passed.
- `cargo check --workspace --all-targets` — passed.
- `git diff --check` — passed.
- `cargo run -p electrocad-circuit --example sparse_series_rlc_bakeoff` — both backends PASS; no warnings.

No source/numerical blocker found. This remains an example-only one-topology backend check, not validation of a production transient solver.
