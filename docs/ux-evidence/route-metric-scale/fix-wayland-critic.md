# Route metric scale copy/layout fix — native Wayland review

## Scope and environment

Reviewed the rebuilt ElectroCAD workbench binary on Hyprland native Wayland,
`xwayland=false`, 3840×2160 output at scale 1, RTX 3080. The old workbench
process was still mapped to a deleted pre-fix executable, so it was closed and
the current `target/debug/electrocad-workbench-prototype` binary was relaunched
before collecting the routed-project evidence (PID 389196). The built-in
illustrative project was inspected first. The saved routed fixture was opened
read-only through a temporary directory symlink to
`/tmp/electrocad-route-point-jump-root-3na9gian/electrocad.json`; no save or
simulation was run.

AT-SPI was temporarily enabled to inspect the scale group's accessible name,
then restored to disabled. Hyprland resized the floating application between
1000×700 and 1256×756. The application was finally relaunched from the original
fixture directory and visually restored to the saved project, Battery
selection, 1000×700, default camera, Properties at the top, blank results, and
no dialog.

## Findings

The built-in V1 illustrative scene still displays `Not to scale` and its
`3D PREVIEW · NOT TO SCALE` banner. It has no metric scale card.

In the routed scene, both client sizes display `Reference scale · target
plane` in the viewport header and `REFERENCE SCALE · TARGET PLANE` above the
bar. The route banner now says `METRIC ROUTE CENTERLINES`; the next line
continues to disclose that component poses, terminal locations, and diameter
are omitted. At both sizes the entire `20 m` label and ticked bar are visible.
The camera gesture instruction sits above the card with visible space between
them; it no longer obscures the length label.

AT-SPI exposed the scale panel name as:

```text
Reference scale: 20 m at the camera target plane. Perspective scale changes with depth.
```

This preserves the depth limitation in the accessible name. Resizing changes
the bar's logical-pixel width and moves the card with the viewport; the chosen
1/2/5 label remained `20 m` at both sizes, which is consistent with its
quantized scale selection.

I did not claim camera zoom, orbit, or route-picking validation. The available
synthetic keyboard path returned success but did not edit the path entry, and
there was no reliable pointer device for this pass. The resize/layout result
and scale calculation tests provide the available evidence; live zoom
refresh and pointer pass-through remain unverified here.

## Screenshots

- Built-in V1 at 1000×700: [initial scene](fix-v1-1000x700.png)
- Routed project at 1000×700: [compact layout](fix-routed-1000x700.png)
- Routed project at 1256×756: [wide layout](fix-routed-1256x756.png)
- Restored project state at 1000×700: [restoration check](fix-restored-1000x700.png)

