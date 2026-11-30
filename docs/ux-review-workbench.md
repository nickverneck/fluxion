# UX review: GPUI workbench prototype

## Scope and evidence

This review covers the runnable `prototypes/workbench-ui` prototype on the
available Linux X11 desktop. I inspected the source and a completed-run
desktop capture. That capture is not retained because it included unrelated
browser content. I injected pointer events through XTest because `xdotool` and
Python Xlib were not installed.

I selected Load, Outbound wire, and Return wire. Each selection changed the
inspector title and properties; the preview changed the selected entity's line
color. The Run 1 hour control was clicked from a completed screen. The UI
displayed a completed 3600 s run with 1.992 A, 47.841 V terminal voltage,
90.04% SOC, 25.33 °C wire temperature, and a `-2.976e-8 J` residual. The run is
so quick that I could not capture its transient Running state, and the screen
has no run identifier to distinguish a rerun from the prior deterministic
result. Core one-hour runtime and simulation behavior are validated separately
by the CLI and headless tests.

I attempted Tab navigation, but the browser rather than the GPUI window received
keyboard focus, so keyboard behavior is not verified. Wayland, resizing,
high-DPI transitions, and screen-reader behavior were not exercised.

## What works

- The three-pane layout separates the project hierarchy, preview, and inspector.
- Hierarchy selection is pointer-operable and visibly synchronized with the
  inspector and selected preview line.
- The inspector shows units, conductor profile name/range, ambient conditions,
  and model assumptions. The footer labels the model reduced-order and the
  material profiles approximate.
- The simulation runs away from the UI event loop and presents the final
  current, voltage, SOC, temperature, and residual.

## Findings and prioritized tasks

### P1 — Keep simulation status readable

In the completed screenshot, the status line repeats the elapsed time
(`Complete · 3600 s simulated in background · 3600 s simulated`) and appends the
internal energy-scope identifier. The long line runs beyond the available width
and is clipped. Present a short user-facing status and move the detailed scope
to a tooltip or energy panel.

**Acceptance criteria**

- Completion shows elapsed simulation time once, with stop reason when present.
- The energy scope is rendered as a human-readable phrase or available in a
  detail view; no internal enum-like identifier overflows the bar.
- Status remains legible at 1280×800, 1920×1080, and the tested narrow window.
- Running, complete, stopped, and error states have distinct readable labels.

### P1 — Make hierarchy summaries and inspector values fit the model

Hierarchy subtitles are hard-coded (`48 V · 20 Ah`, `Cu · AWG 12 · 2 m`, and
`24 Ω`) instead of being derived from the selected model configuration. The
wire profile name also reaches the inspector's right edge at the available
panel width. These are accurate for the fixed demo, but become stale when
parameters or materials change and are difficult to read in narrow panels.

**Acceptance criteria**

- Hierarchy labels are generated from the same model configuration used by the
  simulation; changing a parameter changes the displayed summary.
- Long profile names wrap, truncate with an accessible full-value affordance,
  or use a two-line property layout without overlapping neighboring values.
- Distinct outbound and return values remain separately identifiable.

### P1 — Surface viewport errors as persistent state

Source review found that viewport errors are written during the GPU paint
callback, but this path does not notify the GPUI view to redraw. A later
successful draw also does not clear an earlier stored error. A failed
initialization or transient render issue could therefore be missed or remain
visible after recovery.

**Acceptance criteria**

- A viewport initialization/draw failure triggers a visible diagnostic without
  waiting for unrelated UI input.
- A subsequent successful draw clears the stale error.
- Error state is inspectable in the UI and logged with enough context to debug
  adapter/device failures.

### P1 — Verify keyboard and assistive-technology access

The hierarchy rows and Run control are styled `div` elements with pointer click
handlers. This review could not verify keyboard focus, and the source does not
provide explicit keyboard selection/run bindings or accessible names.

**Acceptance criteria**

- Tab order reaches every hierarchy row and the Run control, with a visible
  focus indicator.
- Arrow keys or an equivalent documented interaction changes hierarchy
  selection; Enter/Space activates focused controls.
- Controls expose readable accessible names and state, including units where
  relevant; essential actions work without a pointer.
- A keyboard-only smoke test is recorded on the actual GPUI window.

**Round-28 status:** The Battery hierarchy shortcut uses `.tab_stop(false)` and the tree's sequential order remains Battery → Outbound → Return → Load. The native Wayland follow-up verified Shift+Tab from Battery to the Library tab, Tab from Library back to Battery, Tab from Load to Fit scene, and Shift+Tab back to Load. Full-cycle wrap and Tab after pointer-activating the shortcut remain unverified; screen-reader discovery and action delivery also remain unverified because Orca is unavailable and AT-SPI is disabled. An independent critic found the selected-row and keyboard-focus outlines differ mainly in one-pixel border thickness; a second, more distinct focus cue remains an accessibility follow-up. See the [round-28 accessibility report](ux-review-workbench-round28-hierarchy-accessibility.md) and [independent boundary retest](ux-review-workbench-round28-p1-11-independent-retest.md).

**Round-29 status:** Selected hierarchy rows retain a teal treatment; keyboard focus adds a gold inset bar, and an unselected focused row also uses a blue outline/tint. Fresh native Wayland review at 1000×700 and 1256×756 confirmed the distinction, retained Battery selection while Tab moved focus to Outbound, and verified that scrolling the 1256×756 tree can show both rows. The same review found a focus-continuity issue after pointer use of the pinned Battery shortcut: starting with Outbound selected/focused, clicking the shortcut selects Battery but clears the visible hierarchy focus; the next Tab lands on Project Name at both sizes. Follow up under backlog item 33. Orca/AT-SPI and full-cycle wrap remain unverified. See the [implementation report](ux-review-workbench-round29-focus-distinction.md) and [independent critic report](ux-review-workbench-round29-focus-critic.md).

**Round-30 status:** Pointer activation of the Battery shortcut now returns keyboard focus to Battery's TreeItem, keeping its gold focus marker visible while preserving the shortcut's `.tab_stop(false)` setting. Native Wayland checks at 1000×700 and 1256×756 confirmed the following Tab reaches Outbound while Battery remains selected, and Shift+Tab reaches Library from Battery without an extra shortcut stop. The 95 UI tests, strict Clippy, check, formatting, and rebuild pass. Fresh independent code review and UX critique both passed; see the [critic report](ux-review-workbench-round30-focus-critic.md). See the [round-30 implementation report](ux-review-workbench-round30-shortcut-focus.md).

**Round-31 status:** The implementation audit reports complete native Wayland Tab and Shift+Tab cycles at 1000×700 and 1256×756. An independent critic confirmed the 31-forward/31-reverse boundary at 1000×700, but could not independently verify the wide wrap: a fresh run reached a visibly focused Library tab after 30 Tabs, then the client was absent after the next Tab. No exit code, journal entry, or coredump was available, so no cause is assigned. The critic also confirmed the lower Battery voltage-editor focus gap (steps 20–23 at 1000×700 and 22–23 at 1256×756); wheel input over the inspector did not reveal the clipped controls. [Backlog item 34](backlog.md) now tracks focus visibility, reachability, and the anchored wide-wrap recheck. See the [implementation audit](ux-review-workbench-round31-tab-cycle.md), [independent critic report](ux-review-workbench-round31-tab-cycle-critic.md), [implementation evidence](ux-evidence/workbench-round31-tab-cycle/), and [critic evidence](ux-evidence/workbench-round31-tab-cycle-critic/).

**Round-32 status:** Per-control reveal now keeps each Battery input and Apply button fully visible during Tab/Shift+Tab without moving already-visible controls. The implementation report records focus stops 19–24 and full-cycle checks at both 1000×700 and 1256×756. Fresh independent code review passed, and a fresh native Wayland critic confirmed visible focus, reverse traversal, no accidental Apply/action, and the anchored wide wrap (31 Tabs return to Battery, Tab 32 reaches Outbound; 31 Shift+Tabs return to Battery). The earlier unexplained client absence at the round-31 wide boundary was not reproduced; its cause remains unknown. See the [implementation report](ux-review-workbench-round32-battery-reveal.md), [independent code review](ux-review-workbench-round32-battery-reveal-code-review.md), [independent critic report](ux-review-workbench-round32-battery-reveal-critic.md), and [implementation](ux-evidence/workbench-round32-battery-reveal/) and [critic](ux-evidence/workbench-round32-battery-reveal-critic/) evidence.

**Round-33 status:** Unavailable simulation action buttons expose AccessKit Disabled on their existing button nodes while preserving the “unavailable” accessible name and Tab behavior. Because the pinned GPUI `Div` API has no direct `aria_disabled` builder, the code uses its documented `a11y_synthetic_children` parent-node hook. Live private-session AT-SPI inspection initially found the pinned Unix adapter marking disabled Buttons Enabled/Sensitive. A small prototype-local backport of upstream AccessKit commit `6ee0558` now removes those states for disabled nodes. The post-patch tree reports `Pause, unavailable`, `Resume, unavailable`, and `Cancel, unavailable` as Buttons without Enabled/Sensitive; enabled Run actions remain enabled and focusable. This verifies tree mapping, not speech, action delivery, or an active-run transition. See the [implementation report](ux-review-workbench-round33-disabled-action-semantics.md), [independent code review](ux-review-workbench-round33-disabled-action-code-review.md), and [private AT-SPI tree check](ux-review-workbench-round33-atspi-tree.md).

### P1 — Adapt panel and preview layout to window shape

The screenshot shows the fixed-width side panels and a very tall preview area
on the available narrow desktop window. The circuit cue occupies a small part
of the tall grid, leaving substantial unused space. The preview is explicitly
not to scale, but it still needs to use the available viewport area and preserve
readable controls at common laptop sizes.

**Acceptance criteria**

- Panels can collapse or resize when the window is narrow; the viewport retains
  a useful minimum size and all simulation metrics remain visible.
- The preview is centered and scaled to the viewport bounds without implying
  physical scale.
- Verify 1280×800, 1920×1080, and a narrow/tall window, including text wrapping
  and absence of clipped status or inspector values.

### P2 — Distinguish demo project state and run identity

The header says `demo project · not saved` although this prototype cannot edit
or save a project. A completed result also has no run identifier or timestamp;
the exact same values after another deterministic run are ambiguous.

**Acceptance criteria**

- Demo/read-only state is described plainly and does not imply an unsaved user
  edit.
- Each run has a visible start/completion state or run ID and can be associated
  with its result snapshot.
- When project editing is introduced, dirty/saved state reflects actual model
  changes and persistence.

## Current limits

The viewport remains an illustrative layout cue, not physical project geometry
or simulation field data. The inspector edits the supported battery, wire, and
shared thermal inputs; the fixed-role component/material library is read-only,
and the UI cannot add arbitrary components or custom materials. V1 project
Save/Open uses typed-path JSON, with no native file picker. The workbench has
time plots, an energy ledger, and Run/Pause/Resume/Single Step/Run Until/Cancel
controls, but it has no geometry-backed object picking or spatial FEM. This
UX review does not validate the model's physics; use the separate analytical
and headless numerical references.

**Round-34 status:** Cancel availability now follows one shared policy in the simulation bar and command palette: it remains available while a worker is active or an incomplete session is paused, and is unavailable while cancellation is already pending or after target completion, cutoff, or another stopped session. The completed result snapshot is preserved; the action only discards an active/resumable session. Automated coverage checks the shared reason and state matrix. The focused-radio resize issue remains open as backlog item 35: round-34's prepared screenshots did not show the material radio, so the same-control resize reproduction was not verified and no visibility fix is claimed. Round 33's independent task critic verified Left/Right and wrap at 1000×700 and 1256×756. The critic also confirmed Single Step remains available after target completion; this is intentional because it extends the target by one second, but the action copy does not explain that effect (backlog item 37). See the [round-34 implementation report](ux-review-workbench-round34-cancel-terminal.md) and [round-33 task critic](ux-review-workbench-round33-task-critic.md).

**Round-35 status:** Single Step's accessible button and command-palette descriptions explain that stepping after a completed target extends it by one second; fresh-session copy remains concise. Unit tests and fresh code review passed. The independent Wayland critic reproduced the focused-radio clipping after resize on the same Copper control; see the [round-35 implementation report](ux-review-workbench-round35-single-step-copy.md), [resize critic report](ux-review-workbench-round35-focus-resize-critic.md), and [paired captures](ux-evidence/workbench-round35/).

**Round-36 status:** A focused Copper/Aluminum control now records its actual painted bounds and, after a window resize lays out, reveals only the clipped amount using the inspector scroll range. Already-visible controls do not move. Pure tests cover no-op visibility, top and bottom minimal reveal, and scroll clamping. A fresh same-client native Wayland retest confirmed keyboard-focused Copper stayed fully visible through the 1000×700→1256×756 resize, reverse resize, and repeated cycle without extra scroll movement. The focused-radio resize task is closed as backlog item 35. See the [round-36 implementation report](ux-review-workbench-round36-focus-reveal.md), [independent UX retest](ux-review-workbench-round36-focus-ux-critic.md), and [verified captures](ux-evidence/workbench-round36/).

**Round-37/38 status:** A private Xvfb/D-Bus check invoked the AT-SPI `click` actions for Run, Pause, Resume, and Cancel and observed the corresponding active, paused, and canceled states. This is programmatic AT-SPI validation, not Orca speech. A separate X11 2× Xvfb check rendered the wgpu viewport at 1440×900 logical pixels and redrew after resize to 1200×800; DRI3 acceleration and native Wayland fractional-scale behavior remain unverified. See the [round-37 action report](ux-review-workbench-round37-atspi-actions.md) and [X11 scale report](ux-review-workbench-hidpi-x11.md).

**Round-39/40 status:** A fresh task-based Wayland critique exercised Outbound material and length editing, the one-hour run and energy ledger, resizing completed results, and command-palette open/close without dispatch. It identified that a fresh demo was labeled Unsaved Changes before any user edit. Round 40 now keeps an in-memory design baseline separate from a persisted path: fresh launch shows New project/New, edits show Unsaved changes/Unsaved, and Save/Open show Saved until another edit. Unit tests cover the state rules; a fresh code review found no blocker. The independent Wayland retest captured New and the first edit at 1000×700, confirmed Unsaved persisted at 1256×756, exercised Save/post-save edit/Open/Replace at 1256×756, and confirmed the reopened Saved state at both sizes. See the [round-39 task critique](ux-review-workbench-round39-task-critic.md), [round-40 implementation report](ux-review-workbench-round40-dirty-state-implementation.md), [independent retest](ux-review-workbench-round40-dirty-state-ux-retest.md), and [verified captures](ux-evidence/workbench-round40/).


**Round-41 status:** Debug-only `ELECTROCAD_VIEWPORT_FAULT=init-once|draw-once` modes exercise initialization and draw error paths. Each keeps the diagnostic visible until the GPUI monitor observes it, logs one failure/recovery transition, and then resumes the real renderer. Unit tests, fresh code review, and native Wayland checks at scale 1 passed. The independent critic captured both error and recovered frames; see the [implementation report](ux-review-workbench-round41-viewport-fault-injection.md), [critic review](ux-review-workbench-round41-viewport-fault-critic.md), and [evidence](ux-evidence/workbench-round41-fault-critic/). A DRM-restricted nested Hyprland attempt aborted during renderer initialization, so fractional scale remains open under P1 #4.

**Round-42 status:** Root's visual inspection found that the Round 41 error banner covered the orientation widget's lower snap controls. The banner now sits below the viewport badge. A fresh native Wayland retest verified the initialization error at 1000×700 and draw error at 1256×756; Fit/Reset and the complete snap widget remained visible, and both runs recovered to the actual wgpu scene. Fresh code review passed; P2 workbench item 2 is closed. See the [independent placement review](ux-review-workbench-round42-error-placement-critic.md) and [evidence](ux-evidence/workbench-round42-error-placement/).
