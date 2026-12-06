# P1 #43 compact-editor fix — independent Wayland review

**Review date:** 2026-12-06
**Result:** Pass at 1000×700 and 1256×756. The previous compact-height focus/visibility blocker did not reproduce on the current worktree build.
**Environment:** Hyprland 0.57.2, native Wayland (`wayland-1`), scale 1. The app was verified as a native Wayland client at both exact window sizes. The screen reader remained disabled.

## Method

I built the current worktree UI with Rust 1.97.1 using `CARGO_TARGET_DIR=target/workbench-ui cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml`. I did not run automated tests.

The review used an empty schema-V5 fixture with the 48 V, 20 Ah battery, 0.08 Ω internal resistance, two 2 m AWG 12 copper conductors, 24 Ω load, and no terminal locations. The fixture and before/after saves are retained as evidence in [`editor-wayland-retest/`](editor-wayland-retest/); temporary `/tmp` inputs were deleted.

## Results

| Check | Result | Evidence |
|---|---|---|
| Blank terminal draft and inferred position | Pass. Battery-positive X/Y/Z opened blank. The entry descriptions state that blank fields remain unset until Apply and no position is inferred. The slot remained “No location saved” after invalid Apply, and no location marker was added. | [Initial editor](editor-wayland-retest/editor-open-1000.png), [blank Apply AX](editor-wayland-retest/blank-apply-error-1000.json) |
| Invalid Apply at 1000×700 | Pass. Pointer activation retained the draft, showed the full `Enter a finite X coordinate in metres` error, and left Apply focused. Both actions fit in the Properties viewport without scrolling after the error. | [Screenshot](editor-wayland-retest/blank-apply-error-1000.png), [AX snapshot](editor-wayland-retest/blank-apply-error-1000.json) |
| Keyboard focus at 1000×700 | Pass. Tab moved from Apply to Cancel; Shift+Tab returned to Apply. Each control had a complete visible focus ring and remained within the panel bounds. | [Tab / Cancel](editor-wayland-retest/blank-error-tab-1000.png), [Shift+Tab / Apply](editor-wayland-retest/blank-error-shift-tab-1000.png) |
| Signed coordinate draft at 1000×700 | Pass. `-123.456` stayed on one line in X. Y and Z were explicitly entered as `0`; they were not inferred. | [Draft screenshot](editor-wayland-retest/coordinate-draft-1000.png), [AX snapshot](editor-wayland-retest/coordinate-draft-1000.json) |
| Saved coordinate display and AX value | Pass. The inspector renders X, Y, and Z on separate lines. AT-SPI reports exactly `x = -123.456 m; y = 0 m; z = 0 m`. The scene and accessible tree contain one Battery-positive point symbol. Its description says it has no physical size or terminal surface and does not imply contact, connectivity, or current direction. | [Saved inspector at 1000×700](editor-wayland-retest/coordinate-saved-1000.png), [AX snapshot](editor-wayland-retest/coordinate-saved-1000.json) |
| Project and simulation state | Pass. Saving to the disposable fixture changed only `terminal_locations`: empty to one Battery-positive point at `(-123.456, 0, 0) m`. Project name, schema version, full model, and route attachments match the starting fixture. The simulation remained at t = 0 with no report samples; result metrics remained unavailable. | [Baseline fixture](editor-wayland-retest/baseline-empty-v5.json), [saved fixture](editor-wayland-retest/saved-after-terminal-location-v5.json), [1256×756 saved view](editor-wayland-retest/saved-location-1256.png) |
| Invalid Apply at 1256×756 | Pass. The complete error and action row stayed visible. Tab and Shift+Tab moved focus between Cancel and Apply with visible focus rings. The existing Battery-positive marker remained the only marker; the Battery-negative slot stayed unset. | [Error screenshot](editor-wayland-retest/blank-apply-error-1256.png), [Tab / Cancel](editor-wayland-retest/blank-error-tab-1256.png), [Shift+Tab / Apply](editor-wayland-retest/blank-error-shift-tab-1256.png), [AX snapshot](editor-wayland-retest/blank-apply-error-1256.json) |

The viewport’s accessible description identifies the scene as project-space terminal locations only, with no routes or component bodies. It says the symbols have no physical size and imply no contact or connectivity. The saved marker’s description also rules out current-direction inference.

## Remaining observation

At 1000×700, the Battery-positive Set action was below the initially visible Properties area in the empty fixture. I moved Properties down once to expose it before opening the editor. After the editor opened, invalid Apply kept the full error and action row visible, and Tab/Shift+Tab required no manual scroll. The initial Set-action reachability is separate from the P1 #43 error-state issue and may warrant a small inspector-navigation follow-up.

Return/Space one-shot activation was not repeated in this layout retest. The earlier independent review recorded both activating once; this change only adjusts compact editor layout and reveal behavior. See [`editor-wayland-critic.md`](../terminal-locations/editor-wayland-critic.md).

## Cleanup

The Workbench and file chooser window were closed. Workspace 1 was active and Ghostty returned to its original tiled 3796×2116 window. Toolkit accessibility and AT-SPI were restored to their original disabled values; the screen-reader setting stayed disabled. The final settings and absence of Workbench/portal windows are recorded in [`accessibility-restore.json`](editor-wayland-retest/accessibility-restore.json). The disposable `/tmp` fixtures were removed.

The native screenshots, AX snapshots, environment details, and injected input log are in [`editor-wayland-retest/`](editor-wayland-retest/).
