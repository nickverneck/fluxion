# Independent source review: resistive bridge bake-off

## Disposition

**Approved; no blocking findings.** The benchmark-only bridge fixture, its
independent rational references, and the documentation agree with the stamped
MNA system. The bridge uses the same canonical CSC coefficients and RHS for
each enabled backend. The KLU integration remains optional and feature-gated.

## Independent checks

- With unknown order `[v_supply, v_a, v_b, i_source]`, KCL at A is
  `0.0025 v_a - 0.001 v_b = 0.012 A`; multiplying by 6000 gives
  `15 v_a - 6 v_b = 72`. KCL at B is
  `-0.001 v_a + (1/1500 + 1/1000 + 1/1000) v_b = 0.008 A`;
  multiplying by 6000 gives `-6 v_a + 16 v_b = 48`. Their exact solution is
  `v_a = 120/17 V`, `v_b = 96/17 V`, with `v_supply = 12 V`.
- Ohm's law gives source-to-A `21/4250 A`, A-to-ground `3/850 A`,
  source-to-B `18/4250 A`, B-to-ground `24/4250 A`, and A-to-B `6/4250 A`.
  Supply-node KCL then gives `i_source = -39/4250 A`. The negative sign is
  consistent with current referenced from the source's positive terminal
  toward ground while the ideal source supplies the resistive network.
- The eleven entries are four supply-row stamps, three A-row stamps, three
  B-row stamps, and one voltage-constraint stamp. KCL rows have units of A
  (conductance times voltage plus branch current); the final row has units of
  V. The source-current unknown uses the declared positive-to-ground sign.
- The reference checks apply componentwise backward error to the original
  entries and RHS, then check all node/source values and reconstructed signed
  resistor currents. The `1e-12 V` and `1e-15 A` forward gates are local
  regression thresholds for this moderate-scale fixture, as documented; they
  are not generalized error bounds.
- `canonical_csc` sorts row indices and preserves the original f64 values.
  Faer is built from triplets enumerated from that CSC, rsparse receives copies
  of its column pointers, row indices, and values, and the optional KLU adapter
  receives those same arrays through `klu_csc`. All use the same RHS. The
  bridge check is called by the normal benchmark and is not inside timing rows.
- KLU imports, conversion, inclusion in the bridge backend list, and its
  bridge test are guarded by `klu-benchmark`; the optional adapter dependency
  is activated only by that feature. No KLU result is claimed for this host.

## Validation run

Ran:

```text
cargo test -p electrocad-circuit --example sparse_solver_bakeoff
```

Result: 12 passed, 0 failed. I did not run the KLU-feature build or tests;
SuiteSparse/KLU development libraries are unavailable on this host, and the
feature-gated limitation is stated in the implementation report. I did not
run the full workspace suite because this review was scoped to the bridge
fixture and solver-adapter inputs.
