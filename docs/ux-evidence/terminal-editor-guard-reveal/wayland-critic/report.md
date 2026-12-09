# Fresh native Wayland UX critique — dirty terminal editor guard reveal

## Verdict

**Native retest failed at 1000×700.** A queued LoadB marker was preserved while BatteryPositive was dirty and while X was refocused, but a normal character-by-character edit briefly passed through the saved value `0.12`. At that intermediate value, the queued pick resumed before the last key was typed: the selection changed to Load and the LoadB editor opened. The remaining input was therefore sent to the wrong editor. This defeats the guard's intended protection during real typing.

The 1256×756 retest and a successful Apply path were stopped at the coordinator's direction so the source can be fixed before spending time on a broader retest. The Cancel path was exercised at 1000×700 and restored the saved BatteryPositive location.

## Build and environment

The exact reviewed source was tested:

- `prototypes/workbench-ui/src/main.rs` SHA-256: `f75b092b6dc0ae6cff80490e70d7de496c20b51b6c7cc5ac32b1fe695831deb9`
- Native release binary SHA-256: `6ee6572ecd3306837b0df8cf298dd1573769c9cf4b6b58bd08f4a89f72104be2`
- Binary: `prototypes/workbench-ui/target/release/electrocad-workbench-prototype`
- Workbench ran as a native Wayland client (`xwayland=false`) on Hyprland/`wayland-1`; the active display was 3840×2160 at scale 1. The reviewed window was 1000×700.
- The disposable schema-5 fixture included all four terminal locations. Its SHA-256 was `10ae9340f51877cdbe9c5a2dbaefaf604675bffcbadacab7578357deb9e9dbe0`; the four case copies were byte-identical. No fixture was saved or modified.

Before/after desktop state is in [environment-before.json](environment-before.json) and [environment-after.json](environment-after.json). AT-SPI was temporarily enabled for the accessibility snapshots and restored afterward. Keyboard shortcuts were dispatched through Hyprland. Pointer actions used a synthetic `evdev` UInput device (`vendor 0x1209`, `product 0xecad`) with `BTN_LEFT`; they were compositor-delivered synthetic clicks, not physical-device input. The complete ordered action/key log is [input-log.jsonl](input-log.jsonl).

## Native steps and positive checks

1. Opened the V5 fixture and ran the one-hour simulation. It completed at 3600 s with 3,600 reports; the selected sample was 3600 of 3600.
2. Opened BatteryPositive's location editor. Its saved X was `0.12`; typed `0.123` as a dirty draft.
3. Clicked the visible gold LoadB marker at app-local `(364, 301)` using UInput.

Immediately after the marker click, Battery remained selected, the `0.123` draft remained visible, and AT-SPI reported focus on **Cancel**. The guard notice said “Apply or cancel this terminal-location draft before changing the selected component.” The X field bounds were `[802,234,55,29]`; Apply, Remove, and Cancel bounds were `[802,341,55,48]`, `[861,341,56,48]`, and `[921,341,55,48]`. All controls were visible in the Properties column. See [blocked-state tree](case-1000-isolate-pick-blocked.json) and [blocked-state screenshot](case-1000-isolate-pick-blocked.png).

I then clicked the center of the current X-field bounds, `(829, 248)`, with UInput. The immediate post-click snapshot still showed Battery selected and the Battery X field focused; the queued selection had not yet resumed. **Ctrl+A and the first typed `0` also retained Battery selection and X focus.** These steps are recorded in [pre-refocus snapshot](case-1000-isolate-before-x-refocus-click.json), [post-refocus snapshot](case-1000-isolate-after-x-refocus-click.json), [post-Ctrl+A snapshot](case-1000-isolate-after-ctrl-a.json), and [first-digit screenshot](case-1000-isolate-after-first-digit.png).

## Blocking finding: queued pick resumes mid-edit

The next keys were `.124`, intended to finish replacing `0.123` with `0.124`. The text passed through `0.12`, matching the saved BatteryPositive coordinate. At that point the dirty check became false for an intermediate keystroke, the queued LoadB pick resumed, and the app switched to Load before the final digit. The post-sequence tree shows the Load hierarchy item selected and the LoadB editor open; the [screenshot](case-1000-isolate-after-rest-of-edit.png) shows the component switch while the edit sequence is still in progress and LoadB X displaying `04` after the tail key was sent to that field.

This was repeated with compositor input after separately snapshotting the field's focus and bounds. The UInput click itself was not the transition point: Battery stayed selected after the click, after Ctrl+A, and after the first digit. The switch occurred during the remainder of the replacement sequence. This is a native input-path failure on the reviewed source, not just a TestPlatform layout difference.

### Actionable follow-up

**Latch a queued terminal pick until the dirty editor is explicitly resolved.** Do not resume a pending role/terminal selection merely because an in-progress text field temporarily equals its saved value. Add an input regression that starts from saved X `0.12`, edits through `0.12` toward `0.124` with individual key events while LoadB is queued, and verifies Battery remains selected, the draft retains focus, and no keystroke reaches LoadB until successful Apply or Cancel. Re-run the same native sequence at both supported window sizes and verify both resolution paths preserve the run, sample, and ledger.

## Cancel and result state

After the failed mid-edit transition, I canceled the unintended LoadB draft, returned to Battery, and repeated a guarded pick. A later diagnostic Apply used an invalid appended value (`0.120.123`), produced the expected finite-X validation error, and did **not** change the saved location. Cancel then restored BatteryPositive X to `0.12`, resumed the queued pick, selected Load, opened LoadB's editor, and focused LoadB X. The project file remained unchanged at the fixture SHA above. See [Cancel result tree](case-1000-cancel-after-invalid-apply.json) and [screenshot](case-1000-cancel-after-invalid-apply.png).

The successful Apply-to-queued-pick path was **not validated**: the diagnostic input was invalid, so it cannot establish successful Apply behavior. The coordinator stopped the test before 1256×756 pending a source fix.

The completed simulation remained intact across the failed edit and Cancel. The Results view still showed 3600 of 3600 at 3600 s; current 1.991 A, terminal voltage 47.841 V, SOC 90.05%, wire temperatures 25.33 °C, and residual `8.961194e-9 J`. All 20 selected result/ledger/accessibility fields in [results-invariance.json](results-invariance.json) compared equal before the pick and after Cancel, including the charts, eight energy-ledger entries, sample index, run-complete status, and cumulative ledger. Screenshots: [before the pick](case-1000-apply2-results-before.png) and [after Cancel](case-1000-results-after-cancel.png).

## Cleanup

Workbench exited; no Workbench or portal client remained. Hyprland returned to workspace 4, cursor `(3839,1079)`, and accessibility settings returned to their original disabled values. The disposable `/tmp/electrocad-terminal-editor-guard` fixtures and PID file were removed after their hashes were recorded. `SHA256SUMS` covers the retained evidence files.
