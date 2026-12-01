# Sparse RC ladder benchmark source review

## Result

No numerical or implementation blocker found in the new `sparse_rc_ladder_bakeoff`
example. The independent derivation agrees with the MNA stamps, current sign,
backward-Euler reference, and five-by-five CSC structure. The scope is accurately
described as a one-step linear-system/backend benchmark; it does not validate a
multi-step transient simulation or select a production backend.

## Independent equation check

For each of the three zero-initial-voltage capacitors, backward Euler gives a
shunt companion conductance `Gc = C/dt` and zero history-current source. With
`G = 1/R`, the MNA unknowns are `[Vsource, V1, V2, V3, Isource]`. The source
constraint row is `Vsource = 12 V`. Rows 0–3 are KCL in amperes, with the ideal
source branch current positive from its positive terminal to ground. Thus its
KCL coefficient is `+1` at the source node and the source current is negative
while supplying the ladder.

After setting `alpha = Gc/G = RC/dt` and eliminating the node voltages, I obtain
the documented denominator and values:

```text
D  = 1 + 6 alpha + 5 alpha^2 + alpha^3
V1 = Vs (1 + 3 alpha + alpha^2) / D
V2 = Vs (1 + alpha) / D
V3 = Vs / D
Is = -G (Vs - V1)
```

The 12 stored CSC entries are sorted by row within each column; the five
columns contain 3, 3, 3, 2, and 1 entries. `C/dt` changes values but not row
indices or column pointers over the declared sweep. The 12 V source RHS and
source-current sign match the stamped constraint/KCL equations.

The error gate evaluates each original, unfactored CSC row separately, which
keeps ampere KCL rows and the volt constraint row from being combined into one
mixed-unit norm. It rejects non-finite solutions/residuals, `eta > 1e-12`, node
errors over `1e-10 V`, and source-current error over `1e-13 A`. Tests verify the
closed form against those same CSC equations and solve all five time steps with
faer/rsparse, plus fresh/refactored KLU when enabled.

## Independent validation

Commands run on the current Linux workspace:

```text
cargo test -p electrocad-circuit --example sparse_rc_ladder_bakeoff
6 passed; 0 failed

env SUITESPARSE_INCLUDE_DIR=/tmp/electrocad-suitesparse-7.14.1-1/usr/include/suitesparse \
  SUITESPARSE_LIBRARY_DIR=/tmp/electrocad-suitesparse-7.14.1-1/usr/lib \
  LD_LIBRARY_PATH=/tmp/electrocad-suitesparse-7.14.1-1/usr/lib \
  cargo test -p electrocad-circuit --features klu-benchmark \
  --example sparse_rc_ladder_bakeoff
7 passed; 0 failed
```

I also ran the pure-Rust and KLU examples with `--repetitions 1`. Both emitted
well-formed CSV for all five steps, and all faer, rsparse, fresh KLU, and
same-pattern KLU refactor solutions passed the documented error gates. The
KLU run independently reproduced the reported maximum 1-norm condition
estimate (`3.951558e3`), minimum U-diagonal ratio (`0.4401493`), and pivot-growth
value (`1.0`) to displayed precision. One-repetition timings are not used as
performance evidence.

## Minor documentation note

The forward-error limits are stated as fixture gates for the moderate sweep,
but their selection rationale is not quantified in the new section. The
reported seven-repetition run observed maximum errors of about `5.33e-15 V`
and `2.60e-18 A`, respectively; stating that the absolute limits provide
roughly four orders of magnitude of margin over those observed `f64` errors,
while remaining small relative to the reference values, would satisfy the
repository's explicit tolerance-rationale convention. This is documentation
clarity, not a failing accuracy gate: the independent row-wise backward-error
bound is also enforced, and the documented errors/limits are consistent.

The CSC conversion time for each KLU refactor sample includes conversion of
both the 1 ms seed matrix and the target matrix. This is visible in source and
the total workflow timing, though the prose could say so explicitly. It does
not change the separately reported refactor/solve interpretation or the
conclusion that these tiny unoptimized results do not rank backends.

## Follow-up resolution

The solver-evaluation section now quantifies both absolute forward-error gates
against the observed f64 errors and the smallest reference values in the
sweep. It also states that the KLU refactor row's combined `conversion_ms`
includes both seed and target CSC conversion. The implementation and review
findings above are unchanged.
