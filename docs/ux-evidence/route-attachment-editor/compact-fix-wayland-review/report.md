# Native Wayland retest — route attachment compact and context fix

**Date:** 2026-12-06
**Result:** Pass at 1000×700 and 1256×756. The clipped chooser option, narrow-fragment endpoint text, and stale cross-wire validation feedback did not reproduce after P1 #45.
**Environment:** Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 3840×2160 at scale 1.

## Method

Built the current Workbench with Rust 1.97.1 using `CARGO_TARGET_DIR=target/workbench-ui cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml`. Temporarily set toolkit accessibility and `org.a11y.Status.IsEnabled` to true for AT-SPI inspection; the screen-reader preference remained false. Opened the Workbench’s native GTK picker using a disposable V5 project with three-point outbound/return routes and no attachments. Battery positive was explicitly located at the outbound Start `(0, 0, 0) m`, and Load A at the outbound End `(1, 0, 2) m`, testing coordinate overlap without a saved association. The baseline is [`baseline-routed-located-v5.json`](baseline-routed-located-v5.json).

Hyprland keyboard injection and AT-SPI actions drove the controls. I captured the application window at exact client sizes 1256×756 and 1000×700. Physical input and Orca speech were not tested.

## 1256×756

The initial Start and End rows showed “No symbolic association” even though their saved route endpoints coincided with saved terminal-location symbols. No association was inferred. The endpoint card and choices describe the data as symbolic metadata and explicitly say it does not establish physical contact, electrical connectivity, a netlist, or current direction.

The Start chooser opened with Battery positive focused and fully visible. AT-SPI reported it enabled, showing, and focused, with bounds `[991, 487, 228, 29]`; the screenshot shows its complete label and focus outline. Tab moved focus to Battery negative with a visible ring; Shift+Tab returned to Battery positive with a visible ring. See [`start-chooser-1256.png`](start-chooser-1256.png), [`start-tab-1256.png`](start-tab-1256.png), and [`start-shift-tab-1256.png`](start-shift-tab-1256.png), with matching JSON snapshots.

Space selected Battery positive and saved `Outbound Start → Battery positive`. The accessible endpoint value remained legible as two lines, with Change and Remove below it. A duplicate Battery-positive attempt on Outbound End was rejected; AT-SPI exposed the full error, and the original Start association stayed present. Selecting Return cleared the Outbound chooser and validation error; Return showed no associations. Selecting Outbound again retained the Start association and did not reopen the chooser. Evidence: [`duplicate-rejected-outbound-1256.png`](duplicate-rejected-outbound-1256.png), [`return-after-error-1256.png`](return-after-error-1256.png), and [`outbound-reselected-1256.png`](outbound-reselected-1256.png).

## 1000×700

After one Properties scroll brought the End action into view, opening its chooser placed Battery positive at `[811, 435, 156, 29]` with focus. The whole label and outline were visible within the Properties viewport. Tab moved to Battery negative and Shift+Tab returned to Battery positive, both with complete visible focus rings. This closes the prior defect where AT-SPI marked the button focused while its text and ring were clipped. See [`end-chooser-open-1000.png`](end-chooser-open-1000.png), [`end-chooser-tab-1000.png`](end-chooser-tab-1000.png), and [`end-chooser-shift-tab-1000.png`](end-chooser-shift-tab-1000.png).

The attached endpoint value now appears above its actions. “Symbolically associated with Load A” occupied 166×38 px in two readable lines, and Change/Remove were below it; the former 3–5-character fragments did not recur. See [`end-loada-attached-1000.png`](end-loada-attached-1000.png). I then changed the End association from Load A to Load B and removed it. Cancel closed the chooser without changing saved metadata.

A duplicate Battery-positive attempt on Outbound End again showed a complete visible validation error and preserved the saved Start association. Selecting Return removed the chooser and error from the inspector; selecting Outbound again showed Start associated with Battery positive and End empty, without restoring stale feedback. Evidence: [`duplicate-error-1000.png`](duplicate-error-1000.png), [`return-after-error-1000.png`](return-after-error-1000.png), and [`outbound-reselected-1000.png`](outbound-reselected-1000.png).

## Workbench Save/Open and model state

I used the Workbench **Save** action after adding the Start association. The saved V5 file ([`saved-after-attachment-v5.json`](saved-after-attachment-v5.json)) has one explicit `outbound/start → battery_positive` record. A structural comparison against the empty-attachment baseline confirms only `project.route_attachments` changed: schema version, project name, complete model, routes, terminal locations, and all other project fields are equal.

I then used the Workbench **Open** action and native file picker to reopen that saved file. The Workbench remained open, announced “Project opened · next run starts at t = 0 s,” and, after selecting Outbound and scrolling Properties, showed “Symbolically associated with Battery positive.” See [`reopened-saved-file-1000.png`](reopened-saved-file-1000.png) and [`reopened-saved-visible-1000-lower.png`](reopened-saved-visible-1000-lower.png). No simulation ran; result metrics remained unavailable at `t = 0 s`.

One earlier post-save Open attempt ended its Workbench session with exit code 143 and no application error output. An isolated relaunch followed by opening the saved V5 file succeeded and stayed open; the cause of that first session exit is unknown and it did not reproduce.

## Cleanup and limits

Closed the Workbench and GTK portal. The only remaining client is the original Ghostty window on workspace 1 at `(22, 22)`, size `3796×2116`; workspace topology, monitor state, and cursor `(1141, 509)` match the pre-review capture. Toolkit accessibility and AT-SPI `IsEnabled` were restored to false; screen-reader preference remained false. The fixture baseline remains empty, and the saved edited copy is retained as review evidence. See the paired `clients-*.json`, `workspaces-*.json`, `monitors-*.json`, `cursor-*.txt`, and accessibility-state files in this directory.

Native review did not exercise a no-route project or physical input. TestPlatform covers the no-route case and the route editor’s state invariants; see the [implementation report](../implementation.md) and [compact fix implementation](../compact-fix-implementation.md). This review validates the interactive metadata editor, not electrical connectivity or simulation behavior.
