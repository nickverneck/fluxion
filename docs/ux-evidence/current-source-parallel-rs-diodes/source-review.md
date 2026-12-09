# Current-source parallel series-resistance diode reference: source review

- Reviewed source SHA-256: `88ca69a1d090d3a08e5e806dd56f1e9a2198f259ff9db3279453e13b76dedc1d`
- Result: passed; no blocker found.
- Reviewer: fresh independent agent `/root/parallel_diode_rs_reference_review`.

The test-only inner reference independently bisects the strictly increasing
terminal law `Vt(I)=n*VT*ln1p(I/Is)+Rs*I` over `[0,V/Rs]`. Its outer shared-node
KCL reference bisects `[0,I_source*R_load]`; the endpoint residual signs are
justified in code and in the [numerical-methods derivation](../../numerical-methods.md#current-source-driven-parallel-shockley-branches-with-series-resistance).
Neither reference calls the production diode inversion or Newton helpers.

The regression checks hard-coded golden node/branch values, positive source
and branch signs, load-plus-diode KCL, the original-equation componentwise
backward-error gate, both element insertion orders, and default/explicit
50-update solver paths. The model's synthetic fixed-300 K Shockley limits are
explicit; no production solver behavior changed.
