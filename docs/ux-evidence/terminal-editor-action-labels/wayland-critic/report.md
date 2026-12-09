# Native Wayland review — terminal editor action labels

## Verdict

The compact terminal editor action row passed at 1000×700 and 1256×756 on the exact reviewed build. Apply, Remove, and Cancel each show their complete label on one line without clipping. Their button bounds stay inside the Properties viewport, and the existing accessible names, button roles, descriptions, and click actions match the preceding native build.

The guard’s visible labels remained legible while a queued LoadB marker was blocked by a dirty BatteryPositive draft. At 1256×756, native key-by-key replacement displayed saved X = 0.12 between the final characters of 0.124; Battery stayed selected, the X entry retained focus, and the action row stayed visible. Tab advanced X → Y → Z → Apply → Remove → Cancel. Space activated focused Cancel, restored the saved draft, and resumed the LoadB selection. At 1000×700, a compositor-delivered UInput click on Cancel did the same.

## Build and environment

- Source: `prototypes/workbench-ui/src/main.rs`, SHA-256 `7b9fc6bf0bc1ebc34861ccda7b2eaf27514673e86680334d0fbdde58760b520c`.
- Release binary: SHA-256 `739ec67509c263a3497a5e2822130c3426a918718987dfb94243f5e1fb441e6d`.
- Native client: Wayland (`xwayland=false`) on Hyprland 0.57.2, 3840×2160 at scale 1.
- Disposable schema-5 fixture: [fixture-all-anchors-v5.json](../../fresh-workbench-ux-critic-round55/fixture-all-anchors-v5.json), SHA-256 `26ce57284b3b8d2aecd0e018a3f841936a48ec5fa6d16c12ca94e291f91743ba`. Two byte-identical temporary copies were used; each had four saved terminal locations and BatteryPositive X = 0.12 m.
- Each size completed a one-hour simulation through 3600 s with 3,600 reports. The 1000×700 run is #1; the second fixture/run at 1256×756 is #2 in the same disposable app session.
- Pointer input used compositor-delivered synthetic UInput clicks (`vendor 0x1209`, `product 0xecad`); keyboard input used Hyprland shortcut dispatch. Physical-device input was not tested.
- Before/after environment records are in [environment-before.json](environment-before.json) and [environment-after.json](environment-after.json). AT-SPI, toolkit accessibility, and screen-reader settings were restored to false; workspace 4 and cursor position were restored, and no Workbench or portal clients remain.

## Layout and accessibility

At 1000×700, the guarded action buttons were at `[802,360,55,29]`, `[861,360,56,29]`, and `[921,360,55,29]` for Apply, Remove, and Cancel. The Properties scroll area occupied approximately x=784–994 and y=69–481. All three buttons were inside it. The [guarded screenshot](guarded-1000.png) shows each label on one line; the [AT-SPI tree](guarded-1000.json) confirms semantic names, button roles, descriptions, click actions, and Cancel focus.

At 1256×756, the buttons were at `[982,446,79,29]`, `[1065,446,80,29]`, and `[1149,446,79,29]`. The Properties scroll area occupied approximately x=964–1246 and y=69–533. All buttons were inside it. See the [guarded screenshot](guarded-1256.png) and [AT-SPI tree](guarded-1256.json).

For both sizes, the current action button names, roles, descriptions, enabled/selected/showing states, and click actions compare equal to the prior native build; only expected geometry and focus differences remain. The detailed comparison is [action-semantics-comparison.json](action-semantics-comparison.json). On the 1256-width screenshot after typing through 0.12 to 0.124, the X field remained focused and all three labels stayed on one line: [typed intermediate screenshot](typed-1256-transient-0.12.png) and [final value screenshot](typed-1256-final-0.124.png).

## Input and simulation-state checks

The 1000×700 flow dirtied BatteryPositive X to 0.123, picked LoadB, inspected the guarded row, opened Results while pending, returned to the viewport, and clicked Cancel with UInput. The hierarchy then selected Load and focused LoadB X; the BatteryPositive marker description still reported saved X = 0.12 m. The Results sample and ledger matched the completed-run baseline while pending and after Cancel.

At 1256×756, Cancel was initially focused when the marker pick was blocked. Space resolved the draft and selected Load. A second pass typed 0.124 one key at a time and captured every redraw, including transient 0.12. After five Tabs, focus reached Cancel; Space restored saved X = 0.12 and resumed LoadB. Results and ledger values remained unchanged.

The Results snapshots compare 31 accessible nodes per state across current, terminal voltage, state of charge, temperature, charts, selected sample, completion status, and energy ledger. Names, roles, descriptions, text/value, enabled state, and selected state match in all four comparisons. Bounds and focus were excluded because they are expected to move. See [results-invariance.json](results-invariance.json) and [per-key input log](input-log.jsonl).

## Follow-up

No additional actionable UI issue was found in this review. The labels now fit the compact buttons clearly; the existing TestPlatform bounds and one-line text-height regression plus this native review cover the reported issue.

## Cleanup

The Workbench exited, `/tmp/electrocad-terminal-editor-action-labels` was removed, and the active desktop/accessibility state matched the recorded baseline. `SHA256SUMS` covers the retained evidence files.
