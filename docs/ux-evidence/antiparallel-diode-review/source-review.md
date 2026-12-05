# Anti-parallel Shockley reference review

**Scope:** Independent numerical and source review of the anti-parallel diode test in `crates/circuit/src/lib.rs` and its descriptions in `docs/numerical-methods.md` and `docs/backlog.md`. No product source or documentation edits were made by the reviewer.

## Signed circuit equation

D1's anode is the junction and its cathode is ground, so its branch voltage is `+Vj` and its declared branch current is `ID1(Vj) > 0`. D2's anode is ground and its cathode is the junction, so its branch voltage is `−Vj`; its declared positive direction is ground-to-junction, giving a negative current `ID2(−Vj) < 0` at this operating point. Resistor current is positive from the 5 V source toward the junction. Junction KCL is therefore

```text
IR = ID1(Vj) − ID2(−Vj)
F(Vj) = ID1(Vj) − ID2(−Vj) − (Vs − Vj)/R = 0
```

The source branch current uses the positive-terminal-to-ground convention and is negative while supplying the load.

For positive V, `F` is strictly increasing: each Shockley differential conductance is positive and the resistor term contributes `1/R`. At `V=0`, `F = −5 mA`. At the finite upper bracket `V=1 V`, `F = 62988.40195044953 A`, so the bracket `[0 V,1 V]` contains one root. The large endpoint current is only a finite bracket sign; it is not the operating current or a physical prediction.

## Independent reference

I independently used Python binary64 `math.expm1` and 200-step scalar bisection, separate from the test's Rust helper. It gives:

- Junction voltage: `0.57419149784929813 V`.
- D1 forward current: `+0.0044258084821507358 A`.
- D2 reverse current: `−1.9999992580609133e−11 A`, under its positive ground-to-junction reference.
- Resistor current from source to junction: `+0.0044258085021507011 A`.
- Source current from positive terminal to ground: `−0.0044258085021507011 A`.
- Signed KCL residual: `2.7755575615628914e−17 A`.

These match the test's pinned values. The D2 sign and magnitude are consistent with the ideal Shockley no-breakdown law at reverse bias; they do not validate a real diode's leakage, reverse breakdown, Zener, or clamping behavior.

## Test and tolerance review

The test covers default and explicit 50-update solves for both original and reversed element insertion order. It checks junction voltage, each signed branch value, resistor/source signs, matrix order, and the original componentwise backward-error gate `eta <= 1e−12`. The node tolerance is `2e−12 V`; the forward/load/source branch tolerance is `2e−12 A`; D2's reverse-current tolerance is `2e−19 A` (about `1e−8` relative to the reference leakage). The scalar golden checks separately pin the reference bisection, including reverse current, with tighter absolute limits. No source-sign or false-validation issue was found.

## Validation rerun

- `cargo test -p electrocad-circuit solves_antiparallel_shockley_diodes_and_reverse_leakage_against_bisection` — 1 passed.
- `cargo test -p electrocad-circuit` — 55 passed, 0 failed.
- `cargo clippy -p electrocad-circuit --all-targets -- -D warnings` — passed.
- `cargo fmt --all --check` — passed.
- `cargo check --workspace --all-targets` — passed.
- `git diff --check` — passed.

## Caveats

The model is a synthetic, fixed-300 K ideal Shockley DC model. It excludes reverse breakdown, junction charge, series resistance, temperature-dependent parameters, and self-heating. Reverse leakage is the model result only. The backlog's open P2 #5 summary currently omits this newly added anti-parallel topology from its list of documented references; update that summary before accepting the product-doc diff.
