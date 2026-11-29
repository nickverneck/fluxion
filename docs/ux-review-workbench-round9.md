# Workbench UX Review — Round 9

## Scope and setup

Independent live review of the load-resistance inspector using the managed i3/Xvfb desktop. The UI was rebuilt from the current worktree with the shared `target/workbench-ui` directory. The initial review used a 1000×700 px client area; the wide-window check used 1256×756 px. No application source was changed during this review.

## Checks performed

- Selected **Load** at 1000×700. The inspector shows a `Resistance` field, an adjacent `Ω` unit, and an **Apply** button. The focused input has a visible outline.
- Entered `-4` and applied it. An orange inline message says the resistance must be finite and greater than zero. The model stayed at 24.00 Ω.
- Re-entered `24` using the keyboard, pressed Tab to focus **Apply**, then pressed Enter. The unchanged value was accepted without creating a new run or disturbing the current design. The input and button both work from the keyboard.
- Ran one single step, producing run #1 at 1.000 s. The results view showed current, voltage, wire temperatures, energy ledger, and the raw residual.
- Applied explicit energy tolerances (1e−9 J absolute and 1e−9 fraction). The interface showed `WITHIN TOLERANCE`, the residual, scale, and allowed bound.
- Changed the load to 12.0 Ω and applied. The hierarchy and inspector updated to 12.00 Ω; the status said `Load updated · next run starts at t = 0 s`. The run ID returned to `—`, result cards returned to placeholders, old result graphs disappeared, and the tolerance fields returned to `Required` / `NO LIMIT`.
- Took one step after the edit. Run #2 showed t = 1.000 s and about 3.967 A, up from 1.992 A at 24 Ω. This visibly confirms that a new run starts from its initial state with the edited load.
- Started a one-hour run. During the active worker state, the load input and Apply button were visibly disabled while the status read `Running asynchronously toward t = 3600.000 s`.
- Resized to a 1256×756 px client area. The Load editor remained visible and showed 12.0 Ω. The existing noncompact simulation-bar defect reproduced: the entire lower simulation controls/results strip was blank after the resize, leaving a large empty area below the status band.

## Findings and follow-up

1. **P1 — Fix and regression-check the noncompact simulation-bar layout.** Reproduced at 1256×756 px after the run; the controls and metric cards are absent while the project header, hierarchy, Results pane, and Load editor still render. Verify at compact and noncompact widths, including resizing in both directions and a no-results state. This is the confirmed open layout issue tracked in the backlog.
2. **P2 — Add an end-to-end keyboard path to the regular UI review.** The load edit path worked with focus outline, Tab, and Enter in this pass. Retain a keyboard-only check for invalid input, unchanged Apply, and a valid changed value so focus/activation regressions are caught.
3. **P2 — Verify with a native accessibility tool when available.** The visible labels and focus cues are clear; this pass did not inspect the runtime accessibility tree or use a screen reader.

No additional load-editor interaction defect was observed. Validation messages are adjacent to the field and do not change the authoritative model; valid changes clearly identify that the next run starts at t = 0 s.

## Evidence

Screenshots are in `/tmp` on the review host:

- `/tmp/electrocad-load-editor-1000x700-selected.png` — selected Load and editor layout.
- `/tmp/electrocad-load-editor-invalid.png` — negative input and inline validation.
- `/tmp/electrocad-load-editor-noop-keyboard.png` — unchanged 24 Ω value after Tab/Enter activation.
- `/tmp/electrocad-load-editor-assessed.png` — single-step result ledger before tolerance assessment.
- `/tmp/electrocad-load-editor-tolerance-applied.png` — explicit tolerance result.
- `/tmp/electrocad-load-editor-changed-clear.png` — 12 Ω update, cleared run ID and result cards.
- `/tmp/electrocad-load-editor-new-run.png` — subsequent run #2 at 1.000 s.
- `/tmp/electrocad-load-editor-worker-active.png` — active worker with load controls disabled.
- `/tmp/electrocad-load-editor-1256x756.png` — wide layout with the blank simulation bar.

