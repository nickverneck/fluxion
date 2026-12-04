# Route point navigation after wrapped context changes

## Change and scope

After Previous/Next changes the selected saved point, the handler now schedules a Properties re-reveal through the existing two-frame helper. This lets the selected-context and navigation-row prepaint update before the scroll target is measured. It is a defensive post-layout re-reveal; TestPlatform does not establish that it fixes the one-capture native Wayland observation.

The TestPlatform fixture exercises two wrapping cases:

- P36, where the pinned saved-point coordinate summary wraps.
- P65/P66, where the selected-point detail row includes two long adjacent segment labels and wraps.

At both 1000×700 and 1256×756, the regression activates Next and Previous, waits for settled frames, checks the focused navigation button and verifies the complete Point-number/Go/Previous/Next group is inside the actual Properties scroll bounds. It also verifies that point navigation preserves project revision and geometry, camera, visible run ID, run counter and status, energy ledger, report count, and completed plot-data identity.

## Observed bounds

With the 123.456789 m segment fixture, P36’s pinned summary measured 168 px high and the Properties scroll viewport 184×80.5 px at 1000×700. At 1256×756, the summary measured 109.5 px and Properties 256×191 px. The P65/P66 selected-point detail context measured 154.5 px and 135 px respectively. The full four-control group remained within Properties after both navigation directions at both sizes.

The same settled checks passed when the original synchronous reveal was temporarily restored, so the TestPlatform evidence does not show that the deferred re-reveal is necessary. The callback is retained as a defensive use of updated post-navigation bounds. TestPlatform settles multiple frames and cannot establish whether the native one-capture clipping transient still occurs.

## Compact layout repair

The 2026-12-04 compact-layout follow-up addresses the separate native findings above:

- Visible route-card action labels are now `Inspect` and `Point controls`; their full accessible names and descriptions are unchanged. The 1000×700 and 1256×756 TestPlatform checks verify that the button bounds do not overlap and that the point-controls action remains a single accessible control and Tab stop.
- The point-number label, input, Go, Previous, and Next are grouped under one shared scroll target. Compact vertical spacing keeps this complete group within the 80.5 px Properties viewport at 1000×700.
- Go marks the group for reveal after navigation. The group consumes that request from its own prepaint callback after the selected-point context has reflowed, so the target uses current bounds. Because the scroll container has already applied the current frame's offset, a changed offset requests another animation frame for painting. Go leaves focus on Point number to keep focus inside the visible group; the coordinate editor remains separately reachable. Previous and Next also reveal the complete group, including the label, after reflow.

The TestPlatform regression starts at P36, exercises Next to P37 and Previous back to P36, then directly selects P65 with Go. At 1000×700 and 1256×756, it checks the full label/input/Go/Previous/Next group and focus after each action. It also verifies that project revision and saved geometry, camera, visible run ID, run counter/status, energy ledger, report count, and plot-data identity remain unchanged. No manual scroll or repeat activation of Point controls is used in the Go case.

These checks are separate from the earlier brief Previous/Next clipping observation. At this point in the implementation, the compact-copy and direct-Go fixes still needed a fresh native Wayland review; the first fresh review of that build found the P36→P65 clipping described below. A subsequent redraw correction and native retest are recorded at the end of this report.

## Validation

Validation completed after the final source and documentation edits:

- Targeted wrapped-context TestPlatform test — passed at both 1000×700 and 1256×756.
- Focused Show point controls TestPlatform test — passed at both sizes, including non-overlapping action bounds, full accessible names, one Tab stop, focus, and state preservation.
- Focused route-editor reachability TestPlatform test — passed at both sizes, including the post-Go Point-number focus and subsequent explicit X-focus/reveal path.
- Full `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support` — passed, 308 tests.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings` — passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` — passed.
- `git diff --check` — passed.

## Limits and next check

The long route is a layout fixture intended to make the saved coordinate and adjacent segment labels wrap. This report is not a physical geometry recommendation. No desktop application was opened during the implementation work; a fresh native Wayland review is recorded below.

## Fresh native Wayland retest

On 2026-12-04, I rebuilt and ran the current Workbench source as disposable PID 6412 (`xwayland=false`) on Hyprland workspace 4. I opened a copy of the 70-point fixture from `/tmp/electrocad-route-controls-critic-2026-12-04.json`, then completed Run #1 to 3.000 s (`Sample 3 of 3`, 3 reports). I checked the run status, plot summary, dashboard values, and visible result state before and after point navigation; they remained unchanged. No project or design edit was saved.

Input was synthetic: AccessKit/AT-SPI actions and Hyprland `send_shortcut` for the run target and point-number field. No physical keyboard/mouse or screen reader was used. AT-SPI began disabled and was enabled only for inspection; after closing the test process, workspace 2, toolkit accessibility `true`, screen reader `false`, and AT-SPI `false` were restored. The pointer remained at `(1920, 1080)`.

At **1000×700**:

- The Point-number/Go/Previous/Next row fit after activating **Show point controls**. After going to P36 and activating Next to P37, both navigation buttons remained fully visible and focused Next was retained in immediate and settled captures. Previous returned to P36 and remained visible with focus on Previous. The Point-number label itself was clipped at the top edge after the Next transition, even after settling; the value field and Go remained visible. See [P36→P37 immediate](live-p36-next-immediate-1000.png), [P36→P37 settled](live-p36-next-settled-1000.png), [P37→P36 settled](p36-previous-settled.json), and their bounds in the paired JSON files.
- Going directly to P65 after the P36 check left the row below the Properties viewport: Go was at y=457 and Previous at y=494 (29 px high); the screenshot showed only a sliver of the point-number field and the navigation buttons were unavailable. Reactivating **Show point controls** brought the whole row into view (Go y=398, Previous y=435), after which P65→P66→P65 kept both buttons visible and focus followed each activation in immediate and settled captures. See [P65 before reveal](live-p65-before-next-settled-1000.png), [after reveal](live-p65-reveal-settled-1000.png), [P66 after Next](live-p66-next-settled-1000.png), and [P65 after Previous](live-p65-previous-settled-1000.png).
- The adjacent route-card action labels **Inspect route** and **Show point controls** collide visually at this size. See [P1 at 1000×700](live-p1-1000.png).

At **1256×756**, the route-card action labels do not collide. Direct Go to P65 left the point-number field and the complete navigation row visible. P36→P37→P36 and P65→P66→P65 retained the complete row in both immediate and settled captures, with focus following Next/Previous. No point-control clipping was reproduced at this size. See [P1](live-p1-1256.png), [P36→P37](live-wide-p36-next-immediate.png) and [settled](live-wide-p36-next-settled.png), and [P65 after Go](live-wide-p65-go-settled.png), [P66 after Next](live-wide-p66-next-settled.png), and [P65 after Previous](live-wide-p65-previous-settled.png).

The earlier native capture's brief Previous/Next clipping after a navigation action was not reproduced after the post-layout re-reveal change. The 1000×700 Go and label findings above were observed on the pre-redraw-fix build and are superseded by the fresh retest below.

## Redraw correction and fresh native retest

The first compact-layout Wayland review found that Go to P65 could leave the whole control group clipped at 1000×700 even after 450 ms. The group prepaint callback had set a fresh scroll offset after the scroll container applied the current frame's offset, but did not schedule another frame. TestPlatform's settled draws masked this lifecycle gap.

The redraw correction calls GPUI 0.2.2 `Window::request_animation_frame()` when the one-shot, fresh-bound reveal changes the offset. The regression clicks the painted Go control and checks the group after one draw. A fresh native review of the rebuilt source confirms that direct Go P36→P65 shows the full Point-number label, field, Go, Previous, and Next immediately and after 450 ms without additional input at **1000×700** and **1256×756**. Point number retains focus after Go; focus follows Previous/Next navigation. P36→P37→P36 and P65→P66→P65 pass at both sizes. The earlier brief Previous/Next clipping was not reproduced in the immediate and settled captures.

The 3.000 s Run #1, sample 3/3, chart summaries, battery chemical decrease, battery internal-resistance heat, load energy, and completion status matched before and after navigation/resize. No project edits were saved. See [the rebuilt-source Wayland retest and captures](redraw-fix-native-retest.md).
