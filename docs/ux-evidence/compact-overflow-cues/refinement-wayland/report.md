# Compact overflow cue refinement: independent Wayland review

## Candidate and setup

- Candidate branch: `codex/p2-47-cue-refinement`; source commit: `83c17c5139b1c95751d4014cc4bd7d955639b9a8`. The reviewed source refinement was present as an uncommitted worktree change.
- Release build: `CARGO_TARGET_DIR=/tmp/electrocad-p2-47-worktree/prototypes/workbench-ui/target cargo build --release --manifest-path prototypes/workbench-ui/Cargo.toml` completed successfully in 0.91 s using the existing target cache.
- Exact executable SHA-256: `d9531ed585b1001e49c06fbecabdc6112d3e3189dc1b7071dc3daa8e1dacc5b2` (also recorded in [binary.sha256](binary.sha256)).
- Runtime: Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 at 3840×2160, 30 Hz, scale 1. The floating client was set to exact sizes 1000×700 and 1256×756.
- All review input was synthetic: keyboard and `REL_WHEEL_HI_RES` events from a temporary `/dev/uinput` device. Window placement and size used Hyprland's compositor API. No physical keyboard, mouse, wheel, or trackpad was used.
- The starting UI showed `NEW PROJECT`, `RUN #—`, and `Simulation Ready · 1 s fixed steps · 1 h run`. I did not run a simulation or save a project.

## Findings

| Check | Result | Evidence |
|---|---|---|
| 1000×700 Properties cue | Clearer and legible at the selected-title row: `↓ More` at the top, `↕ More` after scrolling, and `↑ More` at the bottom. The cue changed at the expected scroll boundaries. | [initial](1000-initial.png), [middle by wheel](1000-properties-wheel-down1.png), [bottom](1000-properties-wheel-bottom.png) |
| 1000×700 selected conductor title | The visual title shortens to `Outbound` or `Return` without clipping. The adjacent hierarchy row continues to show `Outbound wire` / `Return wire`, so the shortened title remains understandable in context. | [Outbound selected](1000-key-down1.png), [Return selected](1000-key-enter-after-tab.png) |
| 1000×700 property access | One synthetic wheel step exposed Material, AWG 12, and Apply together without overlap. Keyboard Tab focused the Properties down control; Space scrolled the body and exposed the same controls. The Properties title/cue and selected hierarchy row stayed visible. | [wheel access](1000-properties-wheel-down1.png), [keyboard focus](1000-key-focus-scroll-down.png), [keyboard scroll](1000-key-space-scroll-middle.png) |
| Same-value Apply | A synthetic click aimed at AWG 12 Apply left the visible UI pixel-identical to the pre-click capture. The project/run labels and simulation status remained unchanged. | [before](1000-key-space-scroll-middle.png), [after](1000-same-value-apply.png), [pixel comparison](same-value-apply.txt) |
| 1256×756 cue and title | The wider layout uses the full `Outbound wire` / `Return wire` title and a text cue such as `↓ Scroll`, `↕ Scroll`, or `↑ Scroll`. The cue tracked top, middle, and bottom positions. | [top](1256-properties-top.png), [middle](1256-properties-mid.png), [bottom](1256-properties-bottom.png) |
| 1256×756 role traversal | Synthetic Up/Down plus Enter reached Battery, Outbound, Return, and Load. The selected hierarchy row and matching Properties title remained visible as keyboard selection moved. | [Battery](1256-selected-battery.png), [Outbound](1256-selected-outbound.png), [Return at bottom](1256-properties-bottom.png), [Load](1256-selected-load.png) |
| 1256×756 property fit | Material, AWG 12, and Apply fit together in the Properties pane. Other content remains scrollable and the boundary cue stays pinned with the title. | [middle](1256-properties-mid.png) |

I found no remaining visual blocker in this refinement. The compact `More` wording is readable beside the selected role and the separate scroll buttons; the wide layout retains the more explicit `Scroll` label. At both sizes, scrolling the Properties body does not move the selected title or its cue.

The narrowed titles retain the full accessible names in source: `selected.title()` feeds the Properties group label and the selected-title `aria_label`, while only the rendered child text uses `inspector_title_display` (`prototypes/workbench-ui/src/main.rs`, lines 18599–18629 in the candidate worktree). I could not verify those names in the live accessibility tree: the AT-SPI registry did not list ElectroCAD as an accessible app, and Orca/pyatspi were unavailable. No screen-reader announcement behavior is claimed; see [accessibility-check.txt](accessibility-check.txt).

## Restoration and reproducibility

The Workbench was closed, workspace 1 was restored, and the cursor returned to `(493, 491)`. Before/after snapshots show the same active Ghostty client, workspace, monitor mode, and Hyprland configuration hash. The temporary uinput device was removed; no ElectroCAD review device remained. Snapshot files are included as `*-before.json` / `*-after.json`, with cursor and configuration hashes alongside them.

The app ran only on workspace 3. Captures are window-only crops from the native Wayland compositor. The complete file hashes are in [SHA256SUMS](SHA256SUMS).

## Limits

- Input was compositor-visible but synthetic, not physical-device input.
- AT-SPI exposure and spoken output remain unverified.
- This pass covers scale 1 on one 3840×2160 monitor; fractional/high-DPI scaling was not tested.
- This review did not rerun the automated TestPlatform suite; it inspected the candidate through the native Wayland window.
