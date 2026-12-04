# Accessible energy ledger implementation

Date: 2026-12-04
Scope: GPUI workbench accessibility semantics only. Simulation values, ledger
math, tolerance logic, and visible number formatting are unchanged.

## Changes

- Added a named `Run energy ledger` group with the existing boundary description,
  cumulative snapshot time, and an explicit note that changing the selected
  retained sample does not change the run ledger.
- Added a named list with six list items: battery chemical decrease, battery
  internal-resistance heat, load energy, aggregate wire stored heat, aggregate
  wire-to-ambient heat, and numerical residual.
- Each item keeps its visible label concise and has an accessible description
  that explains its boundary direction and sign convention. The residual
  description gives its equation and clarifies that it is numerical imbalance,
  not a physical transfer.
- Each ListItem's accessible name includes its concise label and exact
  shortest-round-trip `f64` value followed by `J`; the sign and boundary
  explanation remains in its description. The value is part of the ListItem's
  accessible name because native AT-SPI inspection found that this role does
  not expose synthetic `TextRun` children or an `Atspi.Text` interface. A unit
  test parses representative positive, negative, zero, fractional, and large
  values and verifies bitwise round trips and single exposure in the row name.
  On-screen values keep their previous six-digit formatting.
- The tolerance status is a named, non-live accessibility group. Its name
  explicitly includes `NO LIMIT` until the user supplies and applies both
  tolerances. This avoids adding a second live announcement beside the existing
  simulation-boundary copy.

## Validation

- Focused compact/wide GPUI regression: passed.
- Complete workbench suite with `gpui-test-support`: **301 passed, 0 failed**.
- Strict all-target Clippy with test support and `-D warnings`: passed.
- Workbench build: passed.
- Rust formatting check and `git diff --check`: passed.

The GPUI test context in this environment has no accessibility activation hook;
`Window::debug_a11y_tree_json()` returns `None` unless an assistive client has
activated the tree. The compact/wide GPUI test checks the serialized semantic
tree when the context provides one, and always checks row metadata, exact-value
round trips, boundary/snapshot copy, the no-limit state text, and unchanged
run-level ledger after moving from the 1 s sample to the 2 s sample of a 3 s
run. The first native Wayland/AT-SPI critic verified that labels and
descriptions were exposed, but showed that ListItem does not expose synthetic
TextRun children or an `Atspi.Text` interface; its six exact Joule values were
absent at both target sizes. That failure prompted moving each exact Joule
value into its ListItem accessible name. After this correction, 301/301
workbench tests passed, strict all-target Clippy with test support, the normal
workbench build, formatting check, and `git diff --check` passed. A fresh
source review found no blockers. The second native Wayland/AT-SPI critic
verified all six exact values exactly once in their accessible names at
1000×700 and 1256×756; sign/boundary descriptions, residual meaning, and the
non-live NO LIMIT status remained available. Changing the selected sample from
3 s to 2 s left the 3 s cumulative ledger unchanged, and both screenshots
matched the original visible ledger pixel-for-pixel. See the [initial failure
report](wayland-critic.md) and [successful retest](wayland-retest.md). No spoken
screen-reader output or human-rated listening was tested.
