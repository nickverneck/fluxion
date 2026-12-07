# Fresh workbench UX critic

## Scope and environment

Walked the opening **48 V discharge bench** from clean product source at `main` commit `58e1150d9ac2466d7d55eda1bb521100135556ed`, using a locally built release binary. The binary SHA-256 is recorded in `binary.sha256`. Runtime was native Hyprland Wayland (`DISPLAY` unset, `XDG_SESSION_TYPE=wayland`, `xwayland=false`), at exact client sizes **1000×700** and **1256×756**. Environment/build details and the source candidate are in `environment.txt`, `candidate.txt`, and `binary.stat`.

Input was injected through the compositor. For scrolling, a temporary virtual input device emitted `REL_WHEEL_HI_RES`; `mouse:272` was treated only as BTN_LEFT/click. No physical mouse, keyboard, or wheel was used. The virtual wheel helper was closed after use. No accessibility tree, screen reader, or spoken feedback was tested.

The walkthrough was read-only with respect to design and simulation data. I did not save the project, edit physical properties, start a simulation, or run a command that could change the project. I clicked Apply only for the currently displayed AWG 12 value; before/after screenshots were pixel-identical and the run/project indicators remained unchanged. Camera changes were view-only and reset after testing.

## Findings

### 1. Inspector scroll position carries across selection changes — observed usability defect

At 1000×700, scroll the Properties panel for **Load** to its bottom, then select the Battery via the hierarchy keyboard controls. The Battery inspector opens partway down its explanatory text: the visible body begins “are not inferred. No terminal size or contact is modeled.” The leading portion of the Battery explanation is hidden above the viewport. Selecting the Battery again after scrolling the Properties panel to the top shows the full text. Evidence: [1000-key-up-battery.png](1000-key-up-battery.png) and [1000-battery-properties-top.png](1000-battery-properties-top.png). The same role can be reached with keyboard navigation; role-selection snapshots are included for both tested sizes.

**Impact:** the newly selected entity can look as if its description begins mid-sentence, and its relevant properties may initially be off-screen. This makes the inspector feel stale after selection changes and can obscure context.

**Recommended backlog item:** reset the inspector’s scroll offset to the top when the selected entity/role changes. If preserving scroll is intentional, provide a clear per-entity scroll reset and ensure the first visible line is not a clipped continuation.

**Acceptance criteria:** at 1000×700 and 1256×756, scroll an inspector to its bottom, then switch between Battery, Outbound, Return, and Load using both pointer and keyboard. Each newly selected entity should show its heading and first explanatory line. Selection and keyboard focus must remain correct, and the action must not alter design values, simulation state, camera, or project dirty state.

### 2. Compact project-name field truncates the visible value — presentation limitation / low-severity usability risk

At 1000×700, the project-name field displays `48 V dischar...`; at 1256×756, the full `48 V discharge bench` fits. Compare [initial-1000.png](initial-1000.png) and [initial-1256.png](initial-1256.png). The evidence shows visual truncation only; it does not show loss or modification of the stored name. I classify this as a **presentation limitation**, not a data-integrity defect.

**Recommended backlog item:** let users inspect the full name at compact widths, for example by horizontal text scrolling when focused, selecting/copying the full field value, or showing the full value on hover/accessibility description.

**Acceptance criteria:** at 1000×700, the complete project name can be read or copied without changing it; at 1256×756 it remains fully visible. Do not shorten or overwrite the underlying project name as a layout side effect.

## Walkthrough coverage

- **Hierarchy and selection:** reached Battery, Outbound, Return, and Load via pointer and keyboard. At 1000×700 the bottom roles require hierarchy scrolling; at 1256×756 Return is partly clipped initially despite the `4 roles` count and a downward cue. A correctly targeted virtual wheel reveals the lower rows. Evidence includes `1000-hierarchy-wheel-*.png`, role-selection captures, and `1256-hierarchy-wheel-down-correct-target.png`.
- **Compact Properties and wire controls:** inspected the Outbound wire’s material/AWG controls at both sizes, scrolled using the visible controls and virtual wheel, and applied the already-selected AWG 12 value once. Before/after UI pixels were identical; no project/run indicator changed. This verifies the displayed no-op path only, not edits to a different value.
- **Command palette/project commands:** opened with the displayed `Ctrl+Shift+P` hint, reviewed the listed project and simulation actions, navigated the palette, and dismissed with Escape. No command was activated; effects of project commands remain unverified. See `1000-command-palette*.png` and `1000-after-palette-close.png`.
- **Simulation controls, plots, ledger, diagnostics:** the initial Ready state and controls were visible, including the one-second step and one-hour run configuration. I did not start or step a run because that would change simulation state. Therefore retained plots, populated energy ledger, post-run diagnostics, pause/resume, cutoff behavior, and long-run flow are **unverified**.
- **Viewport:** checked visible scene framing and camera axis controls at both sizes; +X changed the view and Reset returned it. Fit Scene produced no apparent framing change at 1000×700. Viewport picking was not exercised, so selection-by-picking is **unverified**. The viewport itself identifies the scene as an illustrative layout preview with no field data.
- **Keyboard focus and resize:** hierarchy role navigation and palette keyboard navigation worked in the exercised paths. The app was resized from 1000×700 to 1256×756 and checked at both exact sizes. Full keyboard-only operation and physical focus behavior are not established by these checks.

## Input targeting note

During the 1256×756 pass, two initial virtual-wheel events used stale global coordinates after the window had moved. They landed over the viewport and changed camera zoom. This was an operator targeting error, not a product finding. I immediately used Reset and captured the restored view (`1256-view-reset.png`). Those two captures are retained as `operator-misdirected-1256-wheel-one.png` and `operator-misdirected-1256-wheel-three.png` for transparency and are excluded from UX conclusions. Subsequent wheel input was correctly targeted at the hierarchy/Properties panel.

## Limits

This is a task-based walkthrough of the opening bench at two exact client sizes, not a full accessibility, usability, or simulation validation audit. No project was saved and no simulation was run. Mouse picking, physical input, screen-reader behavior, high-DPI scaling, longer project names, and behavior on other compositors/display configurations remain unverified. Screenshots and state snapshots are evidence of the exercised paths only; they do not establish general correctness or a general product pass.

## Evidence index

- Screenshots, input logs, state snapshots, and helper scripts are stored beside this report.
- `binary.sha256` identifies the exact candidate executable.
- `restoration-check.md` records desktop restoration verification.
- `SHA256SUMS` hashes all evidence files other than itself.
