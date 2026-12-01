# Dense crossing route — native Wayland UX review

## Scope and fixture

This is a read-only visual assessment for P2 #9. I used the disposable fixture at `/tmp/electrocad-dense-crossing-route/electrocad.json`; the running project was never saved or simulated.

The fixture has 101 saved points (P1–P101) on each route. For zero-based sample index `i = 0…100`, with `t = i/100`:

```text
Outbound: x = -50 + 100t, y = 5 sin(10πt),          z = 0
Return:   x = -50 + 100t, y = 5 cos(10πt + π/2),     z = 0
```

The routes cross at 11 shared sample positions, every tenth point. At P51 (`i = 50`), both are mathematically `(0, 0, 0) m`; floating-point values shown by the inspector are approximately `y = 3.06e-16 m` for Outbound and `y = -1.22e-14 m` for Return. Each route has 100 segments and a displayed length of about 146.063 m. The fixture preserves the prototype's copper wire roles (Outbound AWG 10, Return AWG 12).

## Environment and steps

- Hyprland native Wayland on workspace 4, `xwayland=false`, 3840×2160 output at compositor scale 1; NVIDIA RTX 3080.
- Used the already-running updated workbench prototype (PID 377978). The app was resized to 1000×700 and 1256×756.
- Selected Outbound and Return in the hierarchy. For each role, set the visible **Point number** field to `51` and pressed **Go**. The inspector showed the corresponding saved route role and P51/101.
- Used repeated viewport wheel input to reach the camera distance limits. The camera implementation clamps distance to 0.25–3.0 (`prototypes/workbench-ui/src/viewport.rs`, `CameraState::zoom`). The UI does not expose the numeric camera distance, so the limit values are verified from the source and the captures show the visually saturated ends of the range. Repeated close-direction input after saturation left the viewport pixels unchanged.
- Also selected Outbound P1 at the far limit and checked the view before and after **Focus point**.
- No simulation, design edit, or save was performed. Afterward I reopened the original `/tmp/electrocad-route-point-jump-root-3na9gian/electrocad.json` and verified `Route UX review`, Battery selection, 1000×700, Reset view, Properties at the top, blank result metrics, collapsed Path control, and no open dialog.

## Findings

At both window sizes and both camera limits, the inspector correctly distinguished `Saved · Outbound · P51/101` from `Saved · Return · P51/101` and showed each route's near-zero P51 coordinates. The hierarchy selection also changed to the selected role. This keeps the selected role and exact saved point identifiable in the UI.

At distance 0.25, the two colored sinusoidal centerlines and their neighboring arcs are large enough to follow around P51. The gold selected-point diamond sits at the shared crossing. Switching from Outbound to Return changes the route context but does not move that diamond: both saved P51 vertices occupy the same physical coordinates. The viewport alone therefore cannot say which coincident route point is selected; the hierarchy and inspector provide that identity.

At distance 3.0, the complete route pair compresses to a short trace (roughly 85 px wide at 1000×700 and 100 px at 1256×756). The marker remains about the same screen size while the route detail shrinks, so it covers nearby line pixels and the 11 repeated crossings cannot be counted or followed reliably at this scale. The two role colors remain faintly visible, but they do not resolve the coincident P51 marker. This is a visual topology limitation; I did not observe a route segment disappearing or geometry being simplified in the view.

The P1 **Focus point** check confirms the existing action recenters the endpoint while keeping the full 101-point route compressed at the far limit. It does not zoom into the selected point's neighboring segments. The before/after images show the endpoint marker moving to the viewport center without creating more local detail.

I did not click directly on a coincident route crossing to test pointer-pick precedence. Therefore this pass found no wrong selection through Point number/Go, but it does not establish which role a direct click at an exactly shared vertex would select. The viewport contains centerlines only, with no solid object or conductor volume, so this fixture also cannot demonstrate object occlusion.

## Recommendation

Keep **Focus point** as the camera-preserving center action. Add a distinct, view-only **Inspect local route** action if users need to read dense topology while zoomed out: center the selected vertex and zoom to include its neighboring saved segments, keep every route segment rendered, and retain explicit selected-role styling and inspector identity at exact crossings. Do not infer a wrong selection from these captures. Keep P2 #9 open until direct pointer selection at a shared crossing is checked alongside this visual behavior.

## Screenshots

Each image shows the selected role, P51 point context, viewport, and current client size.

| Client size | Role | Close limit (0.25) | Far limit (3.0) |
|---|---|---|---|
| 1000×700 | Outbound | [screenshot](dense-crossing-1000x700-outbound-close.png) | [screenshot](dense-crossing-1000x700-outbound-far.png) |
| 1000×700 | Return | [screenshot](dense-crossing-1000x700-return-close.png) | [screenshot](dense-crossing-1000x700-return-far.png) |
| 1256×756 | Outbound | [screenshot](dense-crossing-1256x756-outbound-close.png) | [screenshot](dense-crossing-1256x756-outbound-far.png) |
| 1256×756 | Return | [screenshot](dense-crossing-1256x756-return-close.png) | [screenshot](dense-crossing-1256x756-return-far.png) |

P1 **Focus point** comparison at the 1256×756 far limit: [before](dense-crossing-focus-before.png), [after](dense-crossing-focus-after.png).
