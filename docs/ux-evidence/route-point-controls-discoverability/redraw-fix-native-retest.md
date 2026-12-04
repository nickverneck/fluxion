# Route-control redraw fix: native Wayland retest

## Setup

- Reviewed fresh Workbench PID 16313 from the rebuilt `target/workbench-ui/debug/electrocad-workbench-prototype` binary (build timestamp 2026-12-04 13:51:22 -0500), on Hyprland 0.57.2 as a native Wayland client (`xwayland=false`). The disposable window was at `(100, 100)` and resized to exactly **1000×700** and **1256×756**.
- Opened a byte-identical copy of the saved 70-point Outbound route fixture from `/tmp`; no project or design changes were saved.
- Completed Run #1 at exactly **3.000 s** with three reports before route navigation. The dashboard showed **4.715 A**, **47.623 V**, **99.98% SOC**, **25.03/25.03 °C**, and **1.047e−13 J** residual. The baseline Results snapshot records **678.931102328535 J** battery chemical decrease, **5.335039834595918 J** battery internal-resistance heat, and **666.8799793244897 J** load energy.
- AT-SPI provided names, focus state, and bounds. AccessKit emitted `AddAccessible`/`RemoveAccessible` signature warnings during tree changes, but the observations below were returned. Visible buttons were activated with Hyprland virtual-pointer input and numeric values with synthetic keyboard input. No physical keyboard, mouse, or screen reader was used.

## Results

### 1000×700

- The visible route-card actions **Inspect** and **Point controls** are separate. AT-SPI bounds are `(797, 208, 90, 29)` and `(891, 208, 90, 29)`, leaving 4 px between buttons; the screenshot also shows separate text glyphs. See [compact action labels](redraw-fix-native-retest/route-actions-1000x700.png).
- Activating **Point controls** focused Point number and revealed the Point-number label, field, Go, Previous, and Next together. See [revealed controls](redraw-fix-native-retest/revealed-group-1000x700.png).
- Go to P36, Next to P37, and Previous back to P36 succeeded. Focus followed Next/Previous, and the full group remained inside Properties. See [P37](redraw-fix-native-retest/next-p37-settled-1000x700.png) and [P36 after Previous](redraw-fix-native-retest/previous-p36-settled-1000x700.png).
- **Direct Go from P36 to P65 now succeeds without reactivating Point controls.** The immediate screenshot is one transition frame: P36 context is still painted while the field already contains 65. With **no pointer or keyboard input for 450 ms**, the settled capture shows saved P65 and the full control group. Point number remains focused. The settled AT-SPI bounds are number `y=409–438`, Go `y=413–438`, and Previous/Next `y=439–464`, inside the Properties viewport ending at approximately `y=480`. Compare [immediate](redraw-fix-native-retest/go-p65-immediate-1000x700.png), [450 ms settled](redraw-fix-native-retest/go-p65-settled-1000x700.png), and [settled bounds](redraw-fix-native-retest/go-p65-settled-1000x700.json).
- P65→P66→P65 then succeeded without another reveal activation; focus followed Next/Previous and the full group stayed visible. See [P66](redraw-fix-native-retest/next-p66-settled-1000x700.png) and [P65](redraw-fix-native-retest/previous-p65-settled-1000x700.png).

### 1256×756

- **Inspect** and **Point controls** remain separate with a 4 px gap; see [wide action labels](redraw-fix-native-retest/route-actions-1256x756.png).
- The same P36→P37→P36 sequence and direct P36→P65 Go passed. After the 450 ms no-input settle, the number field remained focused at `y=412–441`, Go at `y=412–441`, and Previous/Next at `y=442–471`, all within the taller Properties viewport. P65→P66→P65 passed without a second reveal. See [P65 after direct Go](redraw-fix-native-retest/go-p65-settled-1256x756.png), [P66](redraw-fix-native-retest/next-p66-settled-1256x756.png), and [P65 after Previous](redraw-fix-native-retest/previous-p65-settled-1256x756.png).

The completed run remained **Run #1** at **3.000 s** throughout. Before/after Results snapshots have the same stable accessibility labels and values, including sample 3/3, all three chart summaries, battery chemical decrease (**678.931102328535 J**), battery internal-resistance heat (**5.335039834595918 J**), load energy (**666.8799793244897 J**), and completion status. Resizing changes element extents, so the comparison intentionally ignores bounds. The compact and wide dashboard screenshots show the same current, terminal voltage, SOC, temperatures, and residual. See [baseline](redraw-fix-native-retest/results-baseline-1000x700.png), [final](redraw-fix-native-retest/results-final-1256x756.png), and [machine-readable stable-value comparison](redraw-fix-native-retest/run-and-energy-baseline.json).

## Method and limits

The retest used the actual painted Go/Next/Previous controls. Direct-Go evidence includes a screenshot immediately after activation and another after 450 ms with no additional pointer or keyboard event; the P65 screenshot at the compact size shows the selected context and controls repainted without waiting for unrelated input. The reusable driver is [redraw_fix_retest_driver.py](redraw-fix-native-retest/redraw_fix_retest_driver.py), with timestamped interactions in [retest-log.jsonl](redraw-fix-native-retest/retest-log.jsonl). AT-SPI action clicks were not used as the navigation acceptance path because a prior native pass showed they could return success without changing selection.

This verifies the route-control redraw and compact-layout behavior on this Hyprland/Wayland setup at scale 1. It does not cover physical input, other compositors, or high-DPI scaling.

## Cleanup

The disposable Workbench was closed without saving. The fixture copy and temporary relative-path symlink were removed. Workspace 2, cursor `(1920, 1080)`, toolkit accessibility `true`, screen-reader preference `false`, and AT-SPI `false` were restored. The only pre-existing client, Ghostty on workspace 1, was left untouched.
