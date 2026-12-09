# Results Home/End focus confirmation

**Finding:** Issue #70 is reproducible on the committed release build. The earlier Home failure was not a Hyprland shortcut-injection artifact. Linux evdev `KEY_HOME` does not move Results to the plots while a Results jump button retains focus. The paired `KEY_END` check also does not move to the ledger while that button retains focus. The same real key events work when the Results view tab has focus, so the behavior is scoped to keyboard focus.

## Build and environment

- Commit: `44ac6746161e0b119bd43f10e85d8630532da383` (`main` at test time)
- Release binary: `prototypes/workbench-ui/target/release/electrocad-workbench-prototype`
- Binary SHA-256: `ab189b1c27aadefe774ebcae3690123b11a2c87d26ff730fc9c176a3036b12ed`
- Workbench source SHA-256: `aa09229ba5a614b33dffe518ec22a3504d309ab548fefebca17cd6eb2ee073a2`
- Fixture: `docs/ux-evidence/fresh-workbench-ux-critic-round55/fixture-all-anchors-v5.json` (SHA-256 `26ce57284b3b8d2aecd0e018a3f841936a48ec5fa6d16c12ca94e291f91743ba`)
- Native Wayland under Hyprland 0.57.2, `WAYLAND_DISPLAY=wayland-1`, HDMI-A-1 3840×2160 at scale 1. The Workbench client reported `xwayland=false`.
- The disposable fixture completed a one-hour simulated run: 3600 reports, ending at sample 3600 / 3600 s.

## Results

| Focused control | Actual evdev input | Before → after | Outcome |
|---|---|---|---|
| Show cumulative energy ledger | `KEY_HOME` (code 102) | middle → middle | Fails; focus remains on Ledger button |
| Show cumulative energy ledger, starting at top | `KEY_END` (code 107) | top → top | Fails; focus remains on Ledger button |
| Show Results view | `KEY_HOME` (code 102) | middle → top | Works |
| Show Results view | `KEY_END` (code 107) | top → middle | Works |
| Show cumulative energy ledger | AT-SPI click action | top → middle | Works |
| Scroll Results upward | AT-SPI click action, 3 times | Card y=302 → 462 → 622 → 782 px | Works; each action moves content 160 px toward plots |

The failing before/after screenshots are byte-identical for both focused-button checks. AT-SPI snapshots confirm the unchanged scroll state and continued focus on the Ledger button. The scroll-position label remains `middle` during the upward-button clicks because it reports coarse regions; the ledger card’s screen position and screenshots confirm each 160 px movement.

Actual key events were generated through Python `evdev.UInput` as press/release events (`KEY_HOME` code 102 and `KEY_END` code 107). The `uinput-key-events.jsonl` file records the delivered virtual-keyboard events. This differs from relying on `hyprctl send_shortcut`. The tab-focused Home/End successes independently confirm that these evdev events reached the app.

The selected sample remained sample 3600 at t=3600 s; semantic AT-SPI node values/text and screenshots were unchanged across both failing key checks. The Home/End handler is attached to the Results view tab’s keydown path in `prototypes/workbench-ui/src/main.rs:26837-26856`; the Results tab description advertises Home/End, but the jump controls do not receive that handler. The appropriate follow-up is to keep #70 open and make the Results scrolling shortcut work while focus is on documented Results controls (or clarify/document the focus requirement consistently).

No project save action was invoked. The fixture was used as a disposable session and the application was closed afterward.

## Evidence files

- `ledger-focused-before-home.json` / `.png` and `home-evdev-after-ledger-focus.json` / `.png`
- `endcheck-ledger-focused-at-top-before-end.json` / `.png` and `endcheck-after-end-with-ledger-focused.json` / `.png`
- `results-tab-focused-at-ledger.json` / `.png`, `home-from-results-tab.json` / `.png`, and `end-from-results-tab.json` / `.png`
- `results-initial.json` / `.png`, `ledger-button-clicked.json` / `.png`, and `dedicated-up-1..3.json` / `.png`
- `results-initial-tree.txt`, `input-log.jsonl`, `uinput-key-events.jsonl`, and machine-readable `state-comparison.json`
- `restoration-check.json` records the sanitized desktop/accessibility restoration comparison.

## Restoration

The Workbench process was terminated after testing. The active workspace returned to the original empty workspace 4, the original Ghostty and Chrome clients remained on workspaces 1 and 2, and the cursor returned to `(3839, 1080)`. Toolkit accessibility and screen-reader settings are both `false`; AT-SPI `IsEnabled` is `<false>` and its dconf value remains `true`, matching the initial snapshot.
