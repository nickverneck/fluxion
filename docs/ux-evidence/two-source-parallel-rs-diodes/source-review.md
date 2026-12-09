# Two-source parallel series-resistance diode reference: source review

- Reviewed source SHA-256: `1712d4e370c448051b5d0da42d048467fbb33e91df21eab2d2ff91599b9b8413`
- Result: passed; no blocker found.
- Reviewer: fresh independent agent `/root/two_source_rs_diode_source_review`.

The test reference uses independent nested bisection: each diode's terminal
Shockley-plus-series-resistance law is inverted in current, then shared-node
KCL is solved over the finite `[0 V,0.9 V]` bracket. Endpoint residual signs
are documented. The helper does not call production inversion or Newton
functions.

Review confirmed coverage of golden node/branch values, both source-voltage
constraints, branch and source signs (including V2 absorbing current), both
source-node KCL rows, shared-node KCL, original-equation componentwise
backward error, reversed insertion order, and default/explicit 50-update
solves. Model claims remain limited to the synthetic fixed-300 K Shockley
fixture; no production solver behavior changed. See the
[numerical-methods derivation](../../numerical-methods.md#two-source-parallel-shockley-branches-with-series-resistance).
