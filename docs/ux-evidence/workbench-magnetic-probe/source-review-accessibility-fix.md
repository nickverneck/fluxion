# Workbench magnetic probe source review after accessibility fix

Review date: 2026-12-05  
Scope: independent source review of the Results-side magnetic-field probe after correcting the Outbound/Return `Against` radio descriptions. This report supersedes `source-review-final.md` for the current source snapshot. No production source was changed during this review.

## Findings

No physics, sign-convention, cache, or project-state regression was found.

- The probe parses all three coordinates as finite SI meters, builds a typed `Point3`, and samples the selected retained report's current on the saved outbound and return polylines through the existing finite-segment Biot–Savart sampler. Each route direction is explicit relative to stored vertex order; terminal connectivity is not inferred (`main.rs:1077–1137`).
- The preview labels the model as ideal zero-radius filaments in vacuum, steady current at the report endpoint, with no induction or transient Maxwell solution. Non-finite coordinates and sampler errors remain explicit unavailable states; the display does not substitute zero for an on-wire singularity. Magnitude uses chained `hypot` and rejects a non-finite result (`main.rs:19980–20050`).
- The independent finite-segment reference test uses two 2 m parallel segments at x=±0.05 m and observation at the origin. It compares against the closed-form Biot–Savart value at `1e-12` relative tolerance; symmetry-zero components use `1e-14` of the expected field. Additional tests cover reversal, cancellation, selected-current scaling, singularity propagation, missing inputs, and cache reuse/invalidation (`main.rs:30590–30980`).
- The cache key covers project and geometry revisions, run ID, selected sample, report time/current bits, probe strings, direction selections, and geometry availability. Successful project load and saved route/topology changes advance revisions or clear the cache. A successful project replacement resets both directions to unselected while retaining global probe coordinates; a failed load does not invoke the project commit closure and leaves the active result/directions intact (`main.rs:1059–1075`, `6224–6258`, `6981–7004`, `8064–8068`, `8166–8170`).
- The Outbound/Return `Against` descriptions now correctly say positive discharge current maps opposite to the route's saved vertex order. Along and Against have distinct exact descriptions for both routes, retaining the connectivity caveat. A pure test asserts all four strings, and the TestPlatform accessibility-tree test checks all four descriptions when that tree is available (`main.rs:19665–19720`, `19852–19861`, `27136–27145`). This fixes backlog item 34 at source level; a native AT-SPI retest of the corrected wording is still pending.
- The earlier ordinary-test fixture dependency, arrow navigation from an unselected group, and missing Space activation remain fixed. The source/TestPlatform regressions exercise the unselected groups, Left/Right, Space, selected state, and roving Tab behavior (`main.rs:19648–19663`, `19878–19900`, `27162–27225`).

## Live accessibility issue still open

The independent native Wayland review found backlog item 35: while Results is scrolled, an offscreen probe coordinate remains exposed in AT-SPI with stale bounds. At 1000×700, activating X through AT-SPI returned success but focused and selected the pinned Wh radio instead. At 1256×756, the fully offscreen X action remained unfocused and did not change another control. This is not corrected by the direction-description change; it needs a separate Results-scroll/accessibility fix. The exact nodes, screenshots, and cleanup evidence are in the [native Wayland report](wayland-critic/report.md).

The report also confirms that visible pointer/keyboard coordinate editing, probe output, successful project replacement, and failed-open state preservation worked at the reviewed sizes. The live values are not an independent numerical reference; numerical validation remains in the source tests above.

## Validation

Commands independently run from the repository root:

| Command | Result |
|---|---|
| `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` | Passed: 304 tests |
| `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --quiet` | Passed: 344 tests |
| `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets` | Passed |
| `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings` | Passed |
| `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml --all -- --check` | Passed |
| `git diff --check` | Passed |
| `sha256sum -c SHA256SUMS` in `wayland-critic/` | Passed for all listed live-review evidence files |

## Limits

This remains a Results-side analytical, quasistatic ideal-filament preview. It is not a coupled electromagnetic solver or transient field solution. The coordinate editor is a small custom editor rather than a full text-editing widget. The live review used synthetic Wayland input and AT-SPI tree inspection; it did not test Orca speech, physical input, or high-DPI scaling. The separate offscreen AT-SPI action defect remains open as backlog item 35.
