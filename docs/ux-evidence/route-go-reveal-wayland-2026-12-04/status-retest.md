# P2 #24 draft status visibility retest

## Setup

Built the latest worktree with:

```text
cargo build --manifest-path prototypes/workbench-ui/Cargo.toml --bin electrocad-workbench-prototype
```

The build succeeded. The prototype ran as a native Wayland client on Hyprland (`xwayland=false`) in workspace 3. I used the 70-point fixture `selected-point-context-wayland-2026-12-01/70-point-outbound-route.json`, ran it to 3 s, and measured saved P1→P2. Workspaces 1–2 and their Chrome windows were left untouched.

## Results at 1000×700

- The pinned `Inspect route` and `Edit route` actions share a row and stay visible after the measurement result is revealed.
- Clicking `Edit route` focused the existing point-number editor. Focusing Measure, pressing Tab, then Return on Edit route produced the same result and returned focus to the editor.
- Go selected P2 and returned to P1. The saved P1 card reported x=0 m, y=0 m, z=0 m.
- After returning to the editor and entering `.1` for X, I waited 1 s for the production reveal callback. The focused X field was fully visible at y=433–464. The visible `Draft not applied` status was readable above it at y=354–402. AT-SPI exposed the full explanation as a Status role and reported the same visible bounds.
- The saved point stayed at x=0 m. The P1→P2 measurement remained 0.25514701644346149 m (≈25.5147 cm), and Run #1 remained complete at t=3.000 s with 3 reports.

Evidence: [settled draft screenshot](26-draft-1000.png), [accessibility and state log](26-draft-1000.log), [click Edit route](26-edit-click-1000.png), [Tab→Enter Edit route](26-edit-tab-enter-1000.png), and [Go P2](26-go-p2-1000.png)/[Go P1](26-go-p1-1000.png).

## Results at 1256×756

- The same pinned action row remained visible. Click and Tab→Enter on Edit route both revealed the point editor.
- Go selected P2 and then P1. The saved P1 card again reported x=0 m, y=0 m, z=0 m.
- After returning to the editor and entering `.1` for X, I waited 1 s. The focused X field was fully visible at y=447–478. `Draft not applied` was readable above it at y=387–416, with no overlap from pinned controls. AT-SPI exposed the full explanation as a Status role with visible bounds.
- The saved point stayed at x=0 m. The P1→P2 measurement remained 0.25514701644346149 m (≈25.5147 cm), and Run #1 remained complete at t=3.000 s with 3 reports.

Evidence: [settled draft screenshot](26-draft-1256.png), [accessibility and state log](26-draft-1256.log), [click Edit route](26-edit-click-1256.png), [Tab→Enter Edit route](26-edit-tab-enter-1256.png), and [Go P2](26-go-p2-1256.png)/[Go P1](26-go-p1-1256.png).

## Conclusion

The compact visible status and focused X field are both fully readable within Properties after the production callback at both tested sizes. The complete explanation remains available to assistive technology. Saved geometry, the measured P1→P2 result, and the completed 3 s simulation are unchanged while the draft is unapplied.

AT-SPI emitted signature compatibility warnings during the session; it still returned the names, roles, text, states, and bounds recorded above. I did not exercise the pending-navigation confirmation flow. No source or backlog files were changed and no commit was made for this review.
