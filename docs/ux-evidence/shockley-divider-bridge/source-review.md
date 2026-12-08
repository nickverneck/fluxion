# Two-divider Shockley bridge: independent source and numerical review

Date: 2026-12-08

## Result

**Approved with no blockers.** The review independently derived the Thevenin
equation and recomputed both polarity roots. The reported values agree with
the test and numerical-methods document.

For diode current positive from A to B, the divider midpoint equations are
`VA=VsA/2−500 Ω·ID` and `VB=VsB/2+500 Ω·ID`. Therefore
`v=VA−VB=Δ−1000 Ω·ID`, giving the scalar Shockley residual
`Is·expm1(v/VT)−(Δ−v)/1000 Ω=0`. Its derivative is positive over each stated
finite bracket, so bisection is valid.

Independent binary64 bisection reproduced the forward values
`v=0.48076046163036068 V`, `ID=1.19239538369639e−4 A`,
`VA=0.64038023081518047 V`, `VB=0.15961976918481952 V`, and reverse values
`v=−0.59999999900000001 V`, `ID=−9.9999999991673868e−13 A`,
`VA=0.10000000050000001 V`, `VB=0.69999999949999991 V`.

Branch signs and KCL checks match the source orientations. Top and bottom
resistor currents are positive in both cases; the ideal-source branch
currents are negative; diode-current sign follows `Δ`. The two midpoint and
two source-node equations at [`lib.rs`](../../../crates/circuit/src/lib.rs#L5013)
are consistent with those definitions. Both source pairs run default and
explicit `max_iterations=50` with normal and reversed insertion order; all
solutions are compared against the scalar references and the two option paths
are compared for equality at [`lib.rs`](../../../crates/circuit/src/lib.rs#L4979).

The golden tolerances are adequate for the 200-step binary64 bisection; the
final bracket widths are approximately `5.6e−17 V` forward and `1.1e−16 V`
reverse. The solver voltage bounds relate to the declared update tolerance,
while separate KCL and original-equation componentwise backward-error checks
remain in place. Scope limits are explicit in
[`numerical-methods.md`](../../numerical-methods.md#two-divider-shockley-bridge)
and the [implementation report](implementation.md): this is only the stated
grounded divider fixture with a fixed-temperature ideal Shockley diode.

## Non-blocking notes

- The default iteration cap is already 50, so the explicit-50 comparison
  exercises both API paths but not a distinct iteration limit.
- The implementation report records validation commands and outcomes, but
  no raw command output was archived. This review inspected the report and
  source but did not rerun tests or independently verify those command
  results.
