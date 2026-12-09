# Current-source-driven parallel Shockley strings — implementation note

**Baseline revision:** `ea42b34`<br>
**Source SHA-256:** `d81d0325ad337d5464ad287fa4419ab063571da8e9f9a1a887c910c04f4d73bd`<br>
**Scope:** Test-only fixed-temperature DC reference; no production solver or dependency changes.

## Fixture and reference

A 10 mA ideal current source from ground to the common node feeds a 1 kΩ shunt and two parallel strings of two fixed-300 K Shockley diodes. String A uses `(Is,n)=[(1e-12 A,1),(5e-13 A,1.2)]`; string B uses `[(2e-11 A,1.5),(1e-10 A,1.3)]`. Each string has a separate intermediate node.

The reference is independent of MNA and Newton iteration. For each string, scalar current bisection inverts

```text
Vstring(I) = Σ nᵢ VT ln(1 + I/Isᵢ)
```

on `[0, Isource]`. An outer scalar bisection solves the common-node KCL

```text
V/R + IA(V) + IB(V) − Isource = 0
```

The finite brackets assert their endpoint signs. At 300 K, the golden values are `Vcommon ≈ 1.3017551786295947 V`, `IR ≈ 1.3017551786295948 mA`, `IA ≈ 5.970905977116681 mA`, and `IB ≈ 2.7273388442537313 mA`. The midpoint nodes are approximately `0.7198224105770367 V` and `0.5754098985673368 V`.

The regression checks both insertion orders, default and explicit 50-update options, every diode/source/shunt branch sign and value, common and midpoint KCL, all node voltages, and original-equation componentwise error `<= 1e-12`.

## Validation

The implementation agent reported these passing commands:

```text
CARGO_INCREMENTAL=0 cargo +1.97.1 test -p electrocad-circuit solves_current_source_split_between_resistor_and_parallel_series_diode_strings -- --nocapture
CARGO_INCREMENTAL=0 cargo +1.97.1 test -q -p electrocad-circuit --all-targets
CARGO_INCREMENTAL=0 cargo +1.97.1 clippy -p electrocad-circuit --all-targets -- -D warnings
cargo +1.97.1 fmt --all -- --check
CARGO_INCREMENTAL=0 cargo +1.97.1 build -p electrocad-circuit --all-targets
git diff --check
```

The full circuit all-target suite reported 141 tests: 104 library tests and example groups of 8, 6, 5, 5, and 13. The focused new regression passed. An independent source review recomputed the reference with high-precision Decimal arithmetic and approved the topology, signs, brackets, and tolerances; its reference KCL residual was about `4.6e-51 A`. See [source review](source-review.md).

## Limits

This is one synthetic fixed-temperature ideal Shockley DC fixture. It excludes series resistance, reverse breakdown, charge storage, temperature-dependent behavior, self-heating, and thermal/mechanical coupling. It does not establish general nonlinear convergence or calibrated component accuracy.
