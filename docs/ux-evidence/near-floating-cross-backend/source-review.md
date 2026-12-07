# Two-node near-floating cross-backend fixture: independent review

**Result:** Approved with no blockers.

**Reviewed source SHA-256:** `4fda1e30e25e540945844514bcd53e8c77e6a38033afcfc5c4b8d05a6479bc04`
**Final solver-evaluation SHA-256:** `1d52523c2e8c0b4609ce580a5737c445315368b1861eda08ebe547d4fae3d81f`

## Findings

- The matrix signs and units match the two-node resistor KCL equations: voltage unknowns in volts, KCL rows in amperes, and conductance entries in siemens.
- All four CSC entries remain present for each shunt value. At `epsilon = 0`, the compatible matrix has the exact common-mode nullspace `[1, 1]` and rank one; the backend outputs do not determine this classification.
- Positive-shunt eigenvalue and condition references use the actual rounded f64 diagonal. For `epsilon = 1e-12 S`, the minimum eigenvalue is `1.000088900582341e-12 S` and `kappa_2 = 1.99982221464154e12`.
- The standard `eta <= 1e-12` original-row backward-error gate is distinct from forward accuracy. The `1e-8 V` forward gate is limited to `epsilon = 1e-6 S`, retains eight decimal places at the 1 V reference, and is documented as about `45 * kappa_2 * u` with `u = 2^-53`, only a scale estimate rather than a formal error bound. Higher-condition forward errors are reported without a gate.
- The log names `reference_rank=2`, and the exact-singular backend results are recorded without treating them as general rank diagnostics or a backend ranking.

The fresh numerical review reran the focused fixture test successfully. It reproduced the backend outcomes and zero computed backward/forward errors for the three nonsingular cases. After a small update to the conclusion summary, a second fresh review rechecked the final hashes and confirmed that the broader solver bake-off and general rank diagnostics remain open. The hashes above match the final source and documentation.
