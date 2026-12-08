# Workbench current-density time-series chart

## Behavior

Results now include a two-series chart of each conductor's endpoint cross-section-average current-density magnitude. The plotted values come directly from every retained `StepReport`, in `A/m²`; both conductors use the shared simulation-time axis and existing result-plot sampling/envelope logic.

The original Current, Terminal/load, and Wire temperature cards remain in their existing row. The new density chart is a separate full-width row below them, with its detail disclosure in the existing full-width chart-details section. Series labels identify the outbound/return conductor and say “average.” The visible caption and accessible group/detail descriptions state that the quantity is `|I| / nominal bare AWG area`, a lumped cross-section average with no spatial distribution or direction, and separate from the local infinite-cylinder `Jz` preview.

Keyboard stops remain ordered as pinned Previous/Next (33/34), chart groups (35–38), chart-detail toggles (39–42), and sample exact details (43). Later property and route controls shift by two while remaining unique and sequential through 117. The additional Results child advances the Field preview, ledger, and tolerance direct-child scroll indices from 6/7/8 to 7/8/9 (or 8/9/10 when the long-run notice is present). The compact-layout TestPlatform regression caught stale indices: Field preview reveal and End-to-ledger navigation failed before the index update. Updating the targets restored both behaviors; End still scrolls the ledger to the top, leaving tolerance reachable as the following section.

## Validation

- `result_plot_data_preserves_report_values_ranges_and_shared_times` checks two distinct conductor series, labels, solid/dashed distinction, exact report values, shared times, and plot ranges.
- Plot accessible-description coverage checks units, series labels, and the lumped/local model distinction.
- TestPlatform disclosure coverage passes at 1000×700 and 1256×756. It verifies the current-density group spans the Results width below the existing three-card row, has at least the 100 px graph region, exposes nonzero disclosure bounds, and receives Tab focus between Wire temp and the chart-detail controls. It checks the accessible group/detail description when a tree is available; TestPlatform does not activate GPUI's accessibility adapter by itself.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support -q`: 441 passed, 0 failed.
- `cargo test --workspace --all-targets -q`: 349 passed, 0 failed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings`, `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml`, `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml --all -- --check`, and `git diff --check` all passed.

## Corrected native artifact check

The original Wayland critique reported that the density row was absent, but it did not record `CARGO_TARGET_DIR` for the stated Cargo build command. Its process path was `/home/nick/dev/fluxion/target/workbench-ui/debug/electrocad-workbench-prototype`; without the environment override, `cargo metadata` for this standalone prototype reports `/home/nick/dev/fluxion/prototypes/workbench-ui/target`. The original capture therefore does not establish that the launched process came from the source/build command it records.

A corrected build used the script's intended output directory explicitly: `CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml`. With the original row layout and no fixed row height, the new process rendered the density chart at both 1000×700 and 1256×756. AT-SPI exposed the named chart group, the A/m² range and model description, the disclosure control, and the exact open-details paragraph. Tab from Wire temp focused the density group, then the existing chart disclosures and the density disclosure. The sample inspector remained below the chart with no overlap. Exact process/source hashes, bounds, and screenshots are in [the corrected native check](../current-density-chart-corrected-native/native-check.md). The earlier raw capture remains in [the original critique](../fresh-workbench-current-density-chart-critic/report.md), now marked as superseded by the corrected artifact check.

## Limits and native review

This chart visualizes the time history of the lumped conductor-average magnitude only. It does not display a spatial current-density field, vector direction, electron drift, or local cylinder values.

Fresh source review found no chart implementation blocker. Native Wayland review at 1000×700 and 1256×756 confirmed the one-hour chart, distinct AWG12/AWG14 series, accessible disclosure and exact sample values, and unchanged energy ledger on sample navigation. A follow-up found the disclosure controls could be focused below the viewport; P2 #58 fixes and retests those controls. The separate chart-group focus outline clipping at compact size remains tracked in P2 #59. See [P2 #58 implementation](../results-focus-reveal/implementation.md) and the [fresh native retest](../results-focus-reveal/wayland-retest/report.md).
