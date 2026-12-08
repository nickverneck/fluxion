# P2 #59 implementation and validation

- Source: `prototypes/workbench-ui/src/main.rs`
- SHA-256: `bb6003bc22a543f5f7120c4f759d64e95273bb047e892dd150b7d32d392f1656`
- Scope: reveal the focused Results chart group fully inside the scroll viewport and reduce the compact chart row height enough to make that possible.

Each focusable chart records its painted bounds and the existing focus traversal helper minimally scrolls it into a 4 px viewport inset. It leaves the scroll offset unchanged when the chart already fits and clamps movement at the scroll limits. The compact chart layout reduces padding and gaps; the current-density chart shares its Y-range and time labels on one row and places its two series labels side by side. Its graph remains 100 px tall, and its axes, units, labels, and accessible descriptions remain available.

The TestPlatform regression traverses Current, Terminal/load, Wire temp, and Wire current density with Tab and Shift+Tab at 1000×700 and 1256×756. It checks all focused chart bounds against the Results viewport and fixed banner, verifies scroll stability for an already-visible chart, checks the density graph height, and confirms project, completed result, selected sample, and energy ledger state are invariant.

Validation on Rust 1.97.1:

- `CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --bin electrocad-workbench-prototype` — 442 passed, 0 failed.
- `CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --bin electrocad-workbench-prototype -- -D warnings` — passed.
- `cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `cargo +1.97.1 fmt --all -- --check` — passed.
- `git diff --check` — passed.
- Production debug binary built with `cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml --bin electrocad-workbench-prototype` — passed.

Independent source review approved this exact source hash; see [P2 #59 source review](source-review-p2-59.md). Fresh native Hyprland Wayland verification at 1000×700 and 1256×756 passed all chart-group and disclosure focus checks, and confirmed the one-hour results and eight energy-ledger rows remained unchanged during focus navigation. The app closed without saving and workspace/accessibility state was restored; see the [fresh Wayland critic report and evidence](../results-chart-group-focus-p59-wayland/report.md). The critic also filed the non-blocking compact Y-range explanation issue as P3 #60.
