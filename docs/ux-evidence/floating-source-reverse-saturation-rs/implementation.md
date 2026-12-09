# Floating source near reverse saturation with diode series resistance

**Baseline revision:** `90a51bd`<br>
**Source SHA-256:** `10c54abb133add05cb43ecf6311697ced3cc4b989a483e4cbdd054d0fc921051`<br>
**Scope:** Test-only synthetic DC reference; no production solver or dependency changes.

## Fixture and reference

The circuit has an ungrounded 0.7 V source from P to N, a `1e16 Ω` return from each source terminal to ground, a fixed-300 K Shockley diode from N to ground with `(Is,n,Rs)=(1e-12 A,1,18 Ω)`, and a current sink from N to ground. The sink value is derived from a target junction voltage `Vj=-0.3 V`.

The independent reference uses the Shockley law for target diode current, then the terminal relation `VN=Vj+Rs·ID`, the source constraint `VP=VN+0.7 V`, and supernode KCL to derive the sink current. For solver comparison it inverts the reverse terminal law by scalar bisection and then bisects the supernode residual over the checked finite bracket `VN∈[-0.31,-0.29] V`.

The target values are `ID≈-9.999908752323474e-13 A`, `VN≈-0.30000000001799984 V`, `VP≈0.39999999998200016 V`, `Isink≈9.99980875232351e-13 A`, and source current from P to N `≈-3.9999999998200016e-17 A`. The regression checks both insertion orders, default and explicit 50-update solves, source constraint, each node’s KCL, branch signs, return-current accuracy, and componentwise error `<=1e-12`.

## Validation

The implementation agent reported the focused test passed (1 test):

```text
cargo test -p electrocad-circuit --lib solves_floating_source_near_reverse_saturation_diode_with_series_resistance
cargo fmt --all
cargo fmt --all -- --check
git diff --check
```

No broader suite or build was run because free disk space was about 220 MB. An independent source reviewer recomputed the values at high precision, verified the monotone finite brackets, signs, all-node KCL, insertion-order/API variants, and tolerance scaling, and approved with no blockers. See [source review](source-review.md).

## Limits

This is one synthetic fixed-temperature no-breakdown operating point. It excludes charge storage, reverse breakdown, temperature feedback, self-heating, and general claims about nonlinear convergence.
