# Final dashboard sample scope — source review

## Result

No source blockers found.

## Review findings

- Completed-to-target, within-clock-resolution completion, and battery-cutoff
  snapshots use `FINAL` metric labels. Paused, single-step, solver-error, and
  canceled snapshots use `LATEST`; the no-result placeholder remains
  unqualified.
- The metric group is an explicit accessibility `Group`. Its name identifies
  final or latest sample values, and its description includes the endpoint
  timestamp and explains that the tiles remain at that endpoint while the
  retained chart sample changes.
- The run-level residual keeps its own label and is not renamed as a final
  sample value. The cumulative energy ledger remains independent from sample
  navigation.
- Regression coverage checks compact and wide label variants, all finish-state
  scope mappings, the no-result labels, the accessible endpoint description,
  and selecting the 2 s report while retaining final-run metric scope and the
  run-level residual.

The implementation agent reported the full prototype suite passing (314
tests), along with strict Clippy, formatting, and diff checks. A separate fresh
Wayland critic is responsible for verifying visible label fit at 1000×700 and
1256×756; this source review makes no live clipping claim.
