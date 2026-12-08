# Saved-terminal selector Space activation source review

## Verdict

Approved with no source-level blocker. The fresh native Wayland retest remains the acceptance gate for P2 #57.

## Findings

- The saved-terminal selector's `on_key_down` now handles only Tab and Shift+Tab focus traversal. It does not cycle the anchor on Enter or Space. Its single `on_click` handler owns pointer activation and GPUI's synthesized button activation, removing the duplicate keydown-plus-click action that matched the native defect (`prototypes/workbench-ui/src/main.rs`, selector around line 20487).
- The selector remains a focusable Button with the current terminal ID/label and saved SI coordinates in its accessible name/value/description. Pointer activation retains focus. Tab navigation delegates to the shared route-point button navigation helper; the unavailable state omits the selector and directs focus to Measure.
- The updated TestPlatform test uses all four saved terminal IDs and checks the entire cycle at both sizes. It asserts that an isolated keydown leaves the selected ID unchanged, then dispatches one simulated click and checks exactly one next ID. It separately checks Enter the same way, pointer cycling, Tab-to-Measure, the exact 13 m result, stale-result clearing, and project/run/ledger/plot invariance. TestPlatform does not synthesize the native button click from a key event, so the paired event test is a structural regression rather than proof of native keyboard behavior; the Wayland retest must confirm the fix.
- The measurement path and persisted-anchor-only resolution are unchanged by this fix. It still uses checked f64 SI point separation and does not mutate project or simulation state.

## Unverified adjacent behavior

The separate measurement-mode Button around line 20410 still toggles its mode both in `on_key_down` for Enter/Space and in `on_click`. This review does not establish that it duplicates an activation, so it is not a blocker for P2 #57. The fresh Wayland retest should check that one Space activation on this control selects exactly one next mode, especially when entering Saved terminal mode.

## Validation reviewed

The implementation report records the focused test passing (1/1), the full feature-enabled suite passing (440/440), strict Clippy, all-target check, build, formatting, and `git diff --check`. I reviewed the source and report but did not rerun those commands. No implementation edits were made during this review.
