# Fresh native Wayland UX retest — terminal editor guard latch

## Verdict

The sticky terminal-editor guard passed on the exact reviewed build at both 1000×700 and 1256×756. In four native runs, a BatteryPositive draft was replaced through the transient saved coordinate 0.12 while LoadB remained queued. Battery stayed selected, the X entry retained focus, and the full action row remained visible until explicit Apply or Cancel. Typing the final 4 did not send input to LoadB. Both actions resumed the queued selection and opened the LoadB editor.

The selected simulation sample, completed run, charts, and semantic energy-ledger values matched before editing, while the pick was pending, and after resolution in all four cases. A separate post-Cancel view confirmed BatteryPositive remained saved at x = 0.12 m. A follow-up direct Apply view confirmed x = 0.124 m after Apply.

## Exact build and environment

- Source: `prototypes/workbench-ui/src/main.rs`, SHA-256 `cb6168e3c07f545db03a139f8cce31c311fd7ed7bcee3b901ef108b1cb6e6237`.
- Release binary: `prototypes/workbench-ui/target/release/electrocad-workbench-prototype`, SHA-256 `bdda8f2d96132ea4cb5646e8eec78906f2c873a749b3fd31be02859a1a47cb0d`.
- Native client: Wayland (`xwayland=false`) on Hyprland 0.57.2, 3840×2160 at scale 1.
- The four disposable schema-5 fixture copies are byte-identical; each has BatteryPositive saved at x = 0.12 m and the other three terminal anchors populated. Fixture SHA-256: `ab0b752d2e0f9cb4bdbfa3a36897d7b315d42d37e7bf9dd5972f9b0c4c2b9588`.
- The one-hour run completed at 3600 s with 3,600 reports before each interaction sequence.
- Pointer actions used compositor-delivered synthetic UInput clicks (`vendor 0x1209`, `product 0xecad`); keyboard actions used Hyprland shortcut dispatch. This is native compositor input testing, not physical-device testing.

## Four completed paths

Each case began from its own original fixture copy and fresh one-hour run. LoadB was picked through its terminal marker while BatteryPositive had a dirty X draft of 0.123. After refocusing X, Ctrl+A and each character in 0.124 were sent separately with a render and accessibility snapshot between keys. The snapshot after the second decimal digit showed X at the saved value 0.12.

| Window | Resolution | Result evidence |
| --- | --- | --- |
| 1000×700 | Apply | [blocked guard](case-1000-apply-pick-blocked.png), [transient 0.12](case-1000-apply-after-key-4.png), [final 0.124](case-1000-apply-after-key-5.png), [LoadB after Apply](case-1000-apply-resolved.png) |
| 1000×700 | Cancel | [blocked guard](case-1000-cancel-pick-blocked.png), [transient 0.12](case-1000-cancel-after-key-4.png), [final 0.124](case-1000-cancel-after-key-5.png), [LoadB after Cancel](case-1000-cancel-resolved.png) |
| 1256×756 | Apply | [blocked guard](case-1256-apply-pick-blocked.png), [transient 0.12](case-1256-apply-after-key-4.png), [final 0.124](case-1256-apply-after-key-5.png), [LoadB after Apply](case-1256-apply-resolved.png) |
| 1256×756 | Cancel | [blocked guard](retry-case-1256-cancel-pick-blocked.png), [refocused X](retry-case-1256-cancel-after-refocus.png), [transient 0.12](retry-case-1256-cancel-after-key-4.png), [final 0.124](retry-case-1256-cancel-after-key-5.png), [LoadB after Cancel](retry-case-1256-cancel-resolved.png) |

At the transient 0.12 frame for each path, AT-SPI reported Battery selected and BatteryPositive X focused. Apply, Remove, and Cancel were showing. Their bounds remained inside the Properties viewport: at 1000×700 the action buttons occupy x = 802–976 and y = 341–389 (later frames y = 343–391), within the visible Properties region x = 784–994, y = 69–481. At 1256×756 they occupy x = 982–1228 and y = 450–479 (later frames y = 452–481), within x = 964–1246, y = 69–533. The focused X field also remained inside the viewport.

After Apply or Cancel, the hierarchy selected Load and AT-SPI showed the LoadB X editor focused. The queued characters were not delivered to that editor. The Cancel case retained the original BatteryPositive value; after Cancel, the viewport's accessible marker description still reported x = 0.12 m in [the restored-location snapshot](retry-case-1256-cancel-resolved-viewport.json). A subsequent direct Apply of 0.124 in the same disposable run showed the saved marker value in [the applied-location snapshot](retry-case-1256-apply-value-confirmed.json).

## Results and ledger invariance

For each case, 29 result/energy-ledger accessibility nodes were compared before the draft, while the pick was pending at 0.124, and after the explicit action. Names, roles, descriptions, text/value, enabled state, and selected state matched exactly. This includes sample 3600 of 3600 at 3600 s, all four charts, final values, completion status, and ledger rows. Bounds and focus were excluded because the two window layouts differ and focus is expected to move during editing. The comparisons are in [results-invariance.json](results-invariance.json).

## UX follow-up

At 1000×700 the actions are inside the viewport, but the narrow flex buttons wrap “Remove” and “Cancel” across lines (for example, “Remo” / “ve” and “Cance” / “l”). This makes the choices harder to scan and should be tracked as a separate compact-layout task. Suggested fix: reduce horizontal padding or use a compact button treatment that keeps each full label on one line; retain the existing bounds and focus tests. At 1256×756 the labels fit on one line.

## Input-driver false start

An initial 1256×756 Cancel attempt reused a pre-guard coordinate after the action row had moved. The synthetic click hit Cancel at y = 472, so the guard correctly resolved and opened LoadB; the remaining test keys then went to LoadB. That attempt is not counted among the four passing paths. Its snapshots retain the `case-1256-cancel-after-key-*` names for auditability. The test was restarted from the untouched fixture, and the correct X center was read from the post-guard AT-SPI bounds (1021.5, 395.5) before typing. The corrected run is identified with the `retry-case-1256-cancel-*` prefix.

## Cleanup

The final cleanup restored workspace 4, cursor position, disabled accessibility settings, and terminated the Workbench process. No Workbench or portal clients remained. Disposable fixtures and the PID file under `/tmp/electrocad-terminal-editor-guard-wayland` were removed after hashes were recorded. Environment before/after snapshots and `SHA256SUMS` accompany this report.
