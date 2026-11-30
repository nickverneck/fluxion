# Workbench UX review: round 23

## Scope and setup

Reviewed the remaining live property-editor paths for P1 #6 on native Wayland. Hyprland 0.57.2 was running at 3840×2160, scale 1, 30 Hz. The workbench client was checked at 1000×700 and 1256×756. The app ran on isolated workspace 3; the original clients remained on workspaces 1 and 2. The built-in demo project was used, and no project file was opened or saved.

Real keyboard input came from the temporary `/tmp/electrocad-wtype` binary. Since no pointer injector was installed, a short-lived `/dev/uinput` pointer used only for this isolated test supplied wheel and click events; the current user already had an ACL on `/dev/uinput`. Its source and binary were removed after the pass. Clipboard content was not read or changed.

## Results

**Pass at 1000×700: thermal editor and units are reachable by inspector scrolling.** With Outbound selected, wheel scrolling exposed the initial-temperature, shared-ambient, and shared-convection inputs, their units, and Apply controls. Helper text identifies convection as shared by both lumped wire thermal nodes. See [thermal controls](ux-evidence/workbench-round23/07-thermal-apply-visible.png).

**Pass: valid zero-convection Apply updates the design at t = 0.** Applying `0 W/(m²·K)` changed the shared coefficient from 10 and displayed `Shared convection coefficient updated · next run starts at t = 0 s`. The value remained zero after subsequent selection and run changes. See [zero applied](ux-evidence/workbench-round23/10-convection-zero-applied.png).

**Pass: zero-convection run and changed-temperature rerun respond to the model.** Run #1 completed at 3600 s with current 1.992 A, terminal voltage 47.841 V, SOC 90.04%, both wire temperatures 31.78 °C, and energy residual −1.106e−9 J. Changing Outbound initial temperature from 25 °C to 35 °C cleared that result and displayed the t=0 restart message. Run #2 then completed at 3600 s with Outbound at 42.05 °C, Return at 31.78 °C, and residual −6.986e−10 J. The changed initial condition was retained and the run counter advanced. See [Run #1](ux-evidence/workbench-round23/12-run-zero-convection.png), [result reset after the edit](ux-evidence/workbench-round23/13-initial-temp-35-clears-run.png), and [Run #2](ux-evidence/workbench-round23/14-run-initial-temp-35.png).

**Pass: Aluminum range validation preserves a completed result.** The Aluminum profile card showed a 20–100 °C valid range. Applying 150 °C as the Outbound initial temperature displayed the specific range error and retained Run #3's 3600 reports, charts, metrics, and energy residual. Run #3 used a valid 35 °C Aluminum initial temperature and zero convection; its final Aluminum temperature was 51.53 °C, Return was 31.78 °C, and residual was 1.588e−10 J. See [Aluminum range](ux-evidence/workbench-round23/18-aluminum-selected.png), [Run #3](ux-evidence/workbench-round23/20-run-aluminum-zero-convection.png), and [invalid draft with full feedback](ux-evidence/workbench-round23/22-invalid-aluminum-full-error.png).

**Pass at 1256×756: editor, invalid feedback, and completed results fit without overlap.** The invalid 150 °C draft, its full error text, shared ambient/convection controls, result charts, and summary values remained visible. See [wide invalid-draft view](ux-evidence/workbench-round23/23-wide-invalid-aluminum.png).

## Limits and follow-up

This pass did not validate screen-reader output, high-DPI scaling, or active-worker edit locking. The attempted 43-key Tab route from Outbound did not reach the thermal inputs; it ended on the viewport −Y control while the inspector remained at its previous scroll position. A pointer wheel was required to expose the thermal controls. This inspector keyboard-scroll/reachability issue belongs under broad accessibility task P1 #11 and is not evidence that the controls themselves cannot be applied.

The simulation remains the documented flat-OCV battery equivalent and lumped resistive-wire thermal model. The runs above validate this UI path and its visible state transitions; they do not establish electrochemical battery behavior or spatial heat transfer.

## Evidence

- [Compact initial state](ux-evidence/workbench-round23/01-initial-compact.png)
- [Outbound selected](ux-evidence/workbench-round23/03-outbound-selected.png)
- [Thermal controls and units](ux-evidence/workbench-round23/07-thermal-apply-visible.png)
- [Convection zero applied](ux-evidence/workbench-round23/10-convection-zero-applied.png)
- [Run #1 at zero convection](ux-evidence/workbench-round23/12-run-zero-convection.png)
- [Valid temperature edit clears Run #1](ux-evidence/workbench-round23/13-initial-temp-35-clears-run.png)
- [Run #2 after temperature edit](ux-evidence/workbench-round23/14-run-initial-temp-35.png)
- [Aluminum profile range](ux-evidence/workbench-round23/18-aluminum-selected.png)
- [Run #3 with Aluminum](ux-evidence/workbench-round23/20-run-aluminum-zero-convection.png)
- [Invalid 150 °C draft preserves Run #3](ux-evidence/workbench-round23/22-invalid-aluminum-full-error.png)
- [1256×756 invalid draft and preserved results](ux-evidence/workbench-round23/23-wide-invalid-aluminum.png)
