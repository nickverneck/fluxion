# Corrected accessible-ledger source review

Date: 2026-12-04
Scope: corrected AT-SPI value exposure for the final energy ledger.

## Review result

No source blockers were found. Each ListItem accessible name combines its
ledger label with exactly one shortest-round-trip joule value; the sign and
boundary meaning remains in its description. The residual equation and
cumulative snapshot timestamp are consistent with `EnergyLedger`. The NO
LIMIT status remains a named, non-live accessibility node. Visible formatting
and simulation behavior are unchanged.

The first live Wayland critic showed that synthetic TextRun children do not
appear for ListItems in the tested AT-SPI tree. The correction removes those
children and places the value in the row name, a property the first critic
verified is exposed by this role. The corrected runtime names still require a
fresh Wayland/AT-SPI retest at both target sizes.

## Independent validation

- Focused GPUI ledger regression with `gpui-test-support`: passed.
- Broader implementation validation is recorded in
  [implementation.md](implementation.md).
- No simulation, thermal, battery, tolerance, or rendering calculations
  changed.
