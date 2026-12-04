# Final dashboard sample scope — implementation

The fixed dashboard now labels the four report-value tiles with their snapshot
scope. Completed target runs (including clock-resolution completion) and
battery cutoff snapshots use `FINAL`; paused, single-step, solver-error, and
canceled snapshots use `LATEST`. The named accessibility group includes the
retained report time and explains that the cumulative run energy residual is a
separate value. Selecting an earlier report does not alter the dashboard,
retained history, ledger, or residual.

The existing three-sample GPUI regression selects sample 2 at 2 s while the
final dashboard remains at 3 s. Its accessibility-tree assertions verify all
four `FINAL` labels, the exact endpoint time, and the separately named
cumulative residual at both 1000×700 and 1256×756. Unit coverage checks final
scope for completed/cutoff outcomes and latest scope for pause, single step,
solver error, and cancellation.

Validation passed:

- Full prototype test suite with `gpui-test-support`: 314 passed.
- Targeted sample-scope and energy-ledger accessibility tests passed.
- Strict all-target Clippy with `-D warnings` passed.
- `cargo fmt --check` and `git diff --check` passed.

Fresh native Hyprland Wayland review at 1000×700 and 1256×756 confirmed that
Sample 2 at 2 s remains distinct from the dashboard's `FINAL` values at 3 s,
that Single Step uses `LATEST`, and that labels fit without clipping. The
residual remains separate. The new process was not enumerated by AT-SPI, so
accessible-tree and screen-reader behavior remain unverified; see the
[Wayland retest and captures](wayland-critic.md).
