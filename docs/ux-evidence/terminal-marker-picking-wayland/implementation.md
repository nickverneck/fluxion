# Terminal marker picking implementation and validation

The V5 terminal-location markers are now direct viewport targets. The CPU picker projects the same authored f64 SI coordinates used to render each marker into canvas logical pixels, then selects the nearest marker center inside the visible outline plus an 8 px logical hit margin. Exact center ties use the last-drawn marker, matching render order. Terminal marker hits precede route centerline hits; route picking remains the fallback. The picker returns the existing `ComponentTerminalId`, never a guessed component location or screen-space coordinate.

The Workbench maps each existing terminal ID to its owning Battery or Load hierarchy role and focuses/reveals that terminal's existing coordinate editor. Marker intent is deferred through the existing viewport-ready and route-draft guards. A newer pointer result supersedes queued marker intent. Dirty terminal drafts retain selection and the pending guarded navigation until Apply or Cancel; Keep Editing cancels that intent. Selection and focus changes do not mutate the project model, camera, run state, result history, or energy ledger.

Automated coverage includes all four terminal IDs, blank-canvas misses, nearest-marker selection, route-hit overlap precedence, coincident-marker draw-order ties, logical-pixel tolerance across camera/view sizes, and the terminal selection/editor invariance path. A synthetic regression covers a queued terminal pick behind a route confirmation when a terminal draft becomes dirty before the deferred decision is applied. Independent source review noted that this combined draft state is not reachable through the ordinary UI sequence tested; the regression is defensive coverage for deferred state changes.

Validation on the final source:

- `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support pick`: **39 passed**, 0 failed.
- `cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings`: passed.
- `cargo +1.97.1 fmt --all --check` and `git diff --check`: passed.
- Production debug build succeeded without warnings. The Wayland session used binary SHA-256 `8367348ed36b86defb6662a531fd8161c00a57c60e6524c453c28cbfc83c76c2`; the final post-review production rebuild SHA-256 is `8118acab5a943fdbb2e8cd7e0f599225e5cc500eff8bc264217f6daf92fd1fe5`.
- Fresh native Hyprland Wayland review verified four direct picks, blank misses, both supported window sizes, one-hour simulation/ledger invariance, and both dirty-draft guards. Full steps, coordinates, snapshots, limitations, and cleanup are in [the Wayland report](report.md).

The symbols are dimensionless authored points. This change does not add physical contact size, component poses, connectivity, or conductor solids. Route-marker overlap was covered by pure picker tests but not by a live routed fixture.
