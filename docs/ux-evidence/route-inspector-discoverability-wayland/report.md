# Properties route summary and scroll controls — Wayland review

## Environment

- Native Wayland session in Hyprland, isolated workspace 4.
- Reviewed the running workbench at 1000 × 700 and 1256 × 756.
- Loaded `/tmp/electrocad-route-point-jump-root-3na9gian/electrocad.json`, the saved V2 project with a 70-point outbound route.
- No project file was saved or edited during this review.

## Findings

### Compact size: 1000 × 700

- At P70, the pinned card displayed `Saved · Outbound wire · P70 /70` and the exact saved coordinates `x 69 m · y 0 m · z 0 m`. The `/70` portion wrapped onto its own line. This is the main discoverability/layout defect found.
- The Properties Up/Down controls remained visible in the fixed header while the inspector body moved. The P70 summary stayed pinned at the top while scrolling through the conductor properties and route editor. See [mid-scroll](compact-p70-mid-scroll.png), [top](compact-p70-top.png), and [bottom](compact-p70-bottom.png).
- Pointer clicks moved the inspector body in bounded increments. At the top, Up appeared disabled; at the bottom, Down appeared disabled. The selected outbound role and saved route stayed unchanged during pointer scrolling. I did not independently measure the pixel distance per click.
- The P70 route editor showed the saved endpoint and incoming segment, while the route continued to report `Saved`.

### Wide size: 1256 × 756

- After reopening the fixture to reset the run state, the summary displayed `Saved · Outbound wire · P1/70` on one line with the coordinates on the next. The header controls and visible property labels fit without overlap or clipping. See [wide capture](wide-p1-summary.png).
- P70 was not reselected at the wide size; the P70 string itself was only inspected at 1000 × 700.

## Keyboard test and recovery

- Tab traversal was attempted. A focus outline appeared near the Properties Down control, but the actual focused target was not reliable from the visual state. Pressing Space accidentally activated **Single Step**, producing one 1.000 s simulation result; it did not scroll the inspector. No design edit or geometry change occurred.
- I immediately reopened the same saved fixture through Open. No Save action was used. This cleared the transient run result and restored the saved project with blank result metrics and no prompt or draft.
- Properties Up/Down activation by Enter or Space remains unverified. Pointer boundary states were inspected, but accessibility disabled semantics were not independently queried.

## Final workspace state

- Fixture reopened and shows `Saved`, `Opened electrocad.json`, P1/70, and blank result metrics.
- App restored to 1000 × 700 on workspace 4. See [final restored state](final-restored-1000.png).
- Chrome on workspace 2 and Ghostty on workspace 1 were not touched.

## Evidence

- [P70 compact summary](compact-p70-summary.png)
- [P70 mid-scroll](compact-p70-mid-scroll.png)
- [P70 inspector top](compact-p70-top.png)
- [P70 inspector bottom](compact-p70-bottom.png)
- [Wide P1 summary](wide-p1-summary.png)
- [Final restored state](final-restored-1000.png)
