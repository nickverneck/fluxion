# Independent evidence audit: GPUI measure-callback attribution

**Result: Pass; no evidence-integrity blocker found.**

I independently checked the capture report against all eight native Wayland
summary logs, their client/cursor snapshots, desktop restoration captures, and
the current SHA-256 manifest.

## Recomputed measurements

- Each of the four instrumented runs retained 60 samples and reported zero
  unavailable samples. Dropped counts are 6 and 7 at 1000×700, and 3 and 3 at
  1256×756. Each 1000×700 run reports 48,060 callback invocations (801 per
  sample); each 1256×756 run reports 49,800 (830 per sample). All report zero
  nested callbacks.
- The four instrumented rows in `report.md` match the raw log summaries to the
  displayed 0.001 ms. The two-run means recompute to 24.794/25.459 ms for
  compute layout, 10.571/11.062 ms for callback union, and 14.223/14.396 ms for
  compute outside callbacks at 1000×700/1256×756. The callback shares are
  42.6%/43.4% after rounding.
- The logged same-sample means reconcile within 0.001 ms at the report's
  precision: compute layout plus bounds/traversal plus surrounding remainder
  equals whole prepaint; callback union plus compute-outside-callbacks equals
  compute layout. The report's per-sample closure claim follows from the
  instrumented checked-subtraction boundaries, as the source review confirms.
  Individual per-sample values are not retained in the text logs, so this audit
  cannot independently recompute the per-sample residual series; it verifies
  the logged aggregate closure and the source-defined construction.
- All four control logs show zero attribution samples and every draw
  unavailable, as expected with the opt-in gate unset. The report's 1000×700
  instrumented/control whole-prepaint mean and p50 averages recompute to
  26.340/26.319 ms and 25.755/25.717 ms. At 1256×756 they recompute to
  27.103/28.576 ms and 26.444/26.872 ms. Control B at 1256×756 reports 57
  draws and 30.082/45.155/82.052 ms mean/p95/max, matching the report's noisy
  control caveat. The report appropriately makes no causal overhead claim.

## Environment and file integrity

- All eight client snapshots show `com.electrocad.workbench` on workspace 1,
  native Wayland (`xwayland=false`), at the requested 1000×700 or 1256×756
  logical size. Each run's cursor snapshot is `(493, 491)`.
- Before/after monitor, client, workspace, and cursor snapshots compare equal.
  The config's before/after SHA-256 values match the original
  `03328c834226cb329247a64d69f87656842162c9dfc17ef3136a845e77ae7fad`; the
  temporary capture rule is present only in `hyprland.lua-capture`. A pixel
  comparison of the 3840×2160 desktop images has an empty difference bound.
- All entries in `SHA256SUMS.txt` pass. `patch-verification.txt` records a
  clean patch application and byte comparison for the temporary source and
  Workbench files. The checked-in report labels the timings as CPU wall time,
  disclaims GPU execution and compositor presentation, and limits the callback
  result to an aggregate for this fixed scene; it does not infer per-element or
  per-node costs.

## Validation

The report's validation log contains the stated **353 passed, 0 failed** test
result and records default/profiler checks, a release check, debug build,
formatting, diff check, and Clippy. It names the existing pinned-GPUI warnings.

No evidence blocker was found. Limits remain those stated in the report: one
Linux/Wayland host, a short fixed-scene debug capture, no per-callback-family
attribution, no causal overhead estimate, and no GPU/presentation timing.
