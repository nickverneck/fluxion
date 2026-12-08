# Results disclosure focus reveal

## Issue and fix

Fresh native Wayland evidence found that Tab could focus a chart-details or exact-sample disclosure outside the visible Results scroll area. The density disclosure overlapped the fixed fidelity banner at 1000×700, and exact-sample details landed below the viewport at both tested sizes.

The Workbench now stores the painted bounds of each chart-details button and the sample-details button. After its explicit Tab or Shift+Tab handler moves focus, it checks whether the newly focused handle is one of those Results disclosures and applies the existing minimum-distance scroll calculation to that button's bounds and the Results `ScrollHandle`. Focused buttons switch from a 1 px to 2 px border, growing by 2 px total; the focus path therefore uses a 6 px prepaint inset to preserve the 4 px margin after focus styling. Other Results reveal targets retain the existing 4 px inset. The scroll viewport ends above the fidelity banner, so the focused control and outline remain unobscured.

Click and accessibility activation of chart and sample disclosures use the same exact-button reveal after their content updates. This avoids relying on a containing card anchor when the disclosure itself is near the viewport edge. The control's selected report and cumulative energy ledger are unchanged by scrolling.

## Test coverage

`results_disclosures_keep_focus_visible_at_compact_and_wide_sizes` follows the real focus order from the wire-temperature chart through the current-density chart and all four chart-detail controls. At each disclosure focus it checks bounds against the unobscured Results viewport and fixed banner at 1000×700 and 1256×756. It opens the current-density details, tabs to exact-sample details, verifies that control's bounds, then Shift+Tabs back and confirms the density details remain open.

The focused TestPlatform test passed at both sizes:

```sh
CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support results_disclosures_keep_focus_visible_at_compact_and_wide_sizes -q
```

Strict prototype Clippy, the regular Workbench build, formatting, and diff checks passed after the final source edit:

```sh
CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings
CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml
cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml --all -- --check
git diff --check
```

Final source SHA-256: `ebe8d70dd133de9e6e9a40b84b3cfcb4db9d8347140cf6dfba30605b76adf61b`. The run.sh-target prototype executable SHA-256 is `a24b90a3f31c3155ea07bc76ea59d9fdcd81ec8346909492c17339ccfa4e20e8`. Full workspace checks and a fresh native Wayland retest are pending coordinator review.
