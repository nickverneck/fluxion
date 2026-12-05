# Two-series-Shockley reference review

**Scope:** Independent review of the series-diode implementation and its
`docs/numerical-methods.md` description. No source or numerical-methods edits
were made by the reviewer; this report is a separate review artifact.

## Reference check

The test reference inverts the fixed-temperature Shockley law,
`I = Is * (exp(Vd/(n*VT)) - 1)`, to
`Vd = n*VT*ln(1 + I/Is)`, then solves
`R*I + Σ Vd_i - Vs = 0`. This is independent of the circuit's MNA assembly and
Newton iteration. The bracket is `[0, Vs/R] = [0, 0.7 mA]`. For the monotone
loop function, the endpoint residuals are `−0.7 V` and
`+1.05277697095605 V`, so it contains one root.

I independently recomputed it with a separate Python binary64 `math.log1p`
bisection (200 iterations):

- `I = 7.5092034086833982e-7 A`.
- D1 drop: `0.34975315763297615 V`.
- D2 drop: `0.34949592202615554 V`.
- Resistor/D1 node: `0.69924907965913163 V`.
- D1/D2 node: `0.34949592202615554 V`.
- KVL residual from the recomputed values: `1.1102230246251565e-16 V`.

These agree with the code's golden values and the documentation. The source is
`0.7 V`; resistor and diode current references are positive from supply through
D1 and D2 to ground. The voltage-source branch reference is positive from its
positive terminal to ground, so its current is negative while supplying the
load. The tested circuit has MNA order 4.

## Test and tolerance review

The regression checks both default and explicit 50-update solves, then rebuilds
with reversed element insertion order. It checks the two intermediate node
voltages, all three positive series-branch currents, negative source current,
componentwise nonlinear residual `<= 1e-12`, and exact equality between
default and explicit-50 results. The `2e-12 V` node bounds and `2e-16 A`
branch bounds are fixture-specific; the current bound is about `2.7e-10`
relative to this operating current. It is a numerical comparison limit, not a
physical-accuracy claim. The independent root golden is checked within
`2e-19 A`.

Validation commands rerun during review:

- `cargo test -p electrocad-circuit` — 51 passed, 0 failed.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed.
- `cargo fmt --all --check` — passed.
- `cargo check --workspace --all-targets` — passed.
- `git diff --check` — passed.

## Limits

The passing case is near-symmetric: `Is` differs by 1%, with both emission
coefficients equal to 1. It does not establish general convergence for series
strings. The updated numerical-methods document records direct observations of
stagnation for a more mismatched pA-level pair at `1.5 V / 1 kΩ` and
`0.7 V / 100 kΩ`, plus `48 V` probes with `1 MΩ` and `10 MΩ`; those negative
runs were reported by the implementer and were not independently reproduced
during this source review. No automated test locks those failure outcomes.

The model remains a synthetic, fixed-300 K ideal Shockley DC circuit. The
reference and solver test do not cover calibrated component behavior, reverse
breakdown, junction charge, series resistance, temperature-dependent `Is`,
self-heating, or transient behavior.
