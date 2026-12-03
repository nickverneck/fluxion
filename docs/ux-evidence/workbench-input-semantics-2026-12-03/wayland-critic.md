# Input semantics — live Wayland critic, 2026-12-03

## Setup

Launched the current workbench with `./prototypes/workbench-ui/run.sh` in
Hyprland on native Wayland (`xwayland=false`). Hyprland confirmed the floating
client at both 1000×700 and 1256×756. AT-SPI was temporarily enabled through
`org.a11y.Status.IsEnabled`; it was read back as `false` after the app closed.
No project file existed before or after the review, and no save was performed.

## Live AT-SPI results

- `Project name` exposed `Accessible`, `Action`, `Component`, and `Text`.
  `Text.GetText` returned `48 V discharge bench` (20 characters).
- The path input was initially hidden behind `Show project path`. Activating
  that disclosure exposed `ElectroCAD project file path` with `Text`; its
  contents were `electrocad.json` (15 characters).
- The project-name and path inputs did not expose `EditableText` or `Value`.
  After `Component.GrabFocus` returned true, `Text.SetSelection(0, 0, 3)` also
  returned true on each input, but the caret and selection count did not
  change. The path caret stayed at offset 15; the name caret stayed at 0.
  Thus the advertised Text selection call did not provide a working caret or
  selection path in the live adapter.
- The absolute target exposed `Text` and `Value`: initial Text `3600`, current
  Value `3600.0`. `Value.SetCurrentValue(1234.0)` returned true and both
  interfaces reported 1234; setting it back to 3600.0 returned true and both
  reported the restored value.
- After an AT-SPI `Single Step` action completed at 1.000 s, both tolerance
  fields exposed `Text` but no `Value`. Each had character count 0 and
  `Text.GetText` returned the empty string. Neither blank field was exposed as
  numeric zero.
- The Results scroll-down action revealed the ledger and tolerance panel at
  both sizes. At 1000×700 the empty fields displayed `Required`; at 1256×756
  the same fields and `NO LIMIT` status were visible at the bottom of Results.

## Interaction limits and cleanup

An AT-SPI `Component.GrabFocus` on the offscreen absolute-tolerance field
returned true but left Results at its top position; the accessible Results
scroll-down action was needed to reveal the field. Physical keyboard typing and
Tab navigation were not exercised, and Orca was unavailable, so keyboard
editing and spoken screen-reader behavior remain unverified. The project name
is visually shortened in its compact field while its full Text contents remain
queryable.

The target draft was restored to 3600.0. The required Single Step left an
ephemeral result at 1 s; the app was closed without saving, so no design or
simulation state was written. The workbench process exited, no `electrocad.json`
was created, and AT-SPI `IsEnabled` was confirmed false.
