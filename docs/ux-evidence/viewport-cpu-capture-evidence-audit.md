# Viewport CPU capture evidence audit

**Result:** Pass for file integrity, run-summary counts, reported calculations,
native client metadata, and desktop restoration. The wording correction below
has been applied and rechecked.

## Checks

- `sha256sum -c SHA256SUMS.txt`, run from
  `docs/ux-evidence/viewport-cpu-wayland-critic/`, passed for all 27 listed
  evidence files.
- Each of the four measured logs contains exactly one
  `[frame-diagnostics]` line and one `[gpui-frame-pacing]` line. Every viewport
  batch is complete with 60 calls, 60 successful calls, zero failed calls, 59
  draw-entry intervals, and 60 samples in each method timing.
- The logs report the expected 1000×700 and 1256×756 logical client sizes. All
  four Hyprland client snapshots identify the Workbench as native Wayland
  (`xwayland=false`).
- The report's per-run `Viewport::draw` and GPUI paint means match the raw
  logs. Across each pair, the means recompute to 0.652 ms draw / 11.832 ms
  paint at 1000×700 and 0.656 ms draw / 13.268 ms paint at 1256×756. The
  viewport subphase sums differ from the full draw means by 0.002–0.003 ms,
  matching the report's stated rounding gap.
- The before/after snapshots show restoration from the temporary
  1920×1080@60 capture mode to HDMI-A-1 at 3840×2160@30, workspace 1, a single
  Ghostty window, and cursor `(493, 491)`. The final client list and workspace
  snapshot agree.
- The interaction screenshots show the Workbench visible at both sizes with
  Outbound selected. They provide evidence of a brief selection interaction,
  not a comprehensive UX or accessibility review.

## Wording correction (resolved)

The results paragraph now correctly says “The sum of the three reported
viewport subphase means.” After that edit and regeneration of the manifest,
`sha256sum -c SHA256SUMS.txt` passed for all 27 evidence files. The displayed
values compare the sum of the three CPU subphase means with the full
`Viewport::draw` mean; no measurements or conclusions changed.

GPU execution and compositor presentation remain unmeasured, as the report
states. The live capture did not exercise partial or unavailable batches; the
source test coverage for those paths is outside this evidence audit.
