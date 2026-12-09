# Independent source review — floating source near reverse saturation

**Reviewed source SHA-256:** `10c54abb133add05cb43ecf6311697ced3cc4b989a483e4cbdd054d0fc921051`<br>
**Result:** Approved with no blockers.

Independent high-precision recomputation matched the target values. The reverse terminal-law bisection is monotone and covers the supplied finite terminal-voltage bracket; the supernode residual uses the documented sign convention and brackets its root. The bisection root differs from the target `VN` by about `6e-57 V`.

The test checks both element insertion orders, default and explicit 50-update solves, the voltage-source constraint, each node's KCL, branch signs, and original-equation componentwise backward error. Return-current tolerances are consistent with the node-voltage tolerances and approximately `1e-12` relative precision. The source changes are confined to test helpers and a test, and the numerical-methods entry limits the result to one synthetic fixed-temperature operating point.

The reviewer did not rerun builds or tests because free disk space was limited; validation is recorded in the [implementation note](implementation.md).
