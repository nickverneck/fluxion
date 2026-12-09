# Dirty terminal editor guard reveal — implementation evidence

## Behavior

A terminal marker pick that requests a different role now remains queued while a dirty terminal-location draft is open. The selected role and draft coordinates are preserved; the inspector focuses Cancel and reveals the editor through the Apply/Remove/Cancel row. Resolving the draft with Apply or Cancel resumes the queued role selection and focuses the picked terminal editor.

The guard latches to the active draft after it blocks a marker pick. Replacing a coordinate can temporarily pass through its saved value (for example, `0.12` while entering `0.124`); that transient equality no longer releases the queued pick. The latch ends when the terminal draft is explicitly applied, canceled, or otherwise closed. A newer terminal marker pick still replaces the queued target while the guard remains attached to the open draft.

The guard reveal requests both the whole editor bounds and the action-row bounds. While a marker target is queued, coordinate edits use those same reveal targets instead of scheduling the normal delayed editor-only reveal. This keeps the focused coordinate and all three actions visible after further typing.

The action row and its flex buttons may shrink to fit the compact Properties width. The strict bounds regression exposed a 7 px right-edge overflow on Cancel at 1000×700; adding zero minimum widths to the action row and its three flex buttons corrected it. The regression now checks left, right, top, and bottom against the Properties viewport with a one-pixel layout tolerance.

## Automated evidence

The TestPlatform regression `dirty_terminal_marker_pick_reveals_actions_and_resumes_after_apply_or_cancel` runs at 1000×700 and 1256×756 for both Apply and Cancel. Its saved BatteryPositive X value is `0.12`; after Load B is queued, it replaces the draft one keystroke at a time and draws between keystrokes. At the intermediate `0.12`, the draft compares equal to saved data, but Battery stays selected, the Load B intent remains queued, and the X field plus all three actions remain fully visible. Entering the final `4` keeps the same state until explicit resolution. The test also checks:

- Apply, Remove, and Cancel bounds are fully inside the Properties viewport when the marker pick is blocked and after another coordinate is typed.
- The X input stays fully visible and focused after typing, and the draft value is retained while the marker target is queued.
- The selected role remains Battery until the explicit action; the queued Load B target opens its matching editor after Apply or Cancel.
- Apply stores `0.124`; Cancel restores the original `0.12` saved location. Both paths preserve the completed run, reports, plot data, selected sample, and energy ledger.

After the sticky-guard regression was added, the focused queued-marker test passed: 1/1 with `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support dirty_terminal_marker_pick_reveals_actions_and_resumes_after_apply_or_cancel`. Related terminal-location TestPlatform tests passed: 18/18 with `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support terminal_location`. `cargo +1.97.1 fmt --all -- --check`, `git diff --check`, strict all-target Clippy (`cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings`), and the production release build (`cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml --release`) passed on the recorded source.

## Limits and follow-up

These are TestPlatform layout, focus-state, and event-path checks. The prior native Wayland critique reproduced the transient-equality failure; the fix is covered in TestPlatform, but has not yet been retested in a native window. They do not demonstrate native compositor pointer/keyboard dispatch or a fresh visual review of the fixed source. An independent source review and fresh native UI/UX retest remain for the coordinator to run against the recorded source hash.

## Source identity

Recorded source: `prototypes/workbench-ui/src/main.rs`

- Git blob SHA-1: `d8395471e6d319b8bf13c4090a15066911e03f30`
- SHA-256: `cb6168e3c07f545db03a139f8cce31c311fd7ed7bcee3b901ef108b1cb6e6237`

