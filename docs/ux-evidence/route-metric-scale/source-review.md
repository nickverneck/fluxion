# Route metric reference scale source review

## Result

No source-level blocker found in the target-plane metric ruler implementation.

The rendered routed coordinates use the shared isotropic transform
`(p - origin) / extent`. The extent is the largest SI axis span across both
saved routes, so each normalized display unit corresponds to `extent` meters.
The new metadata retains that conversion without changing route points or the
project model.

For the perspective camera, the implementation calculates logical pixels per
meter at the plane through `camera.target`, perpendicular to the view direction:

```text
height / (2 * tan(vertical_fov / 2) * fitted_camera_distance * meters_per_display_unit)
```

`fitted_camera_distance` uses the same camera distance and aspect-dependent fit
factor as `view_projection`. A horizontal bar lies in this target plane. The
visible heading and AccessKit group name both identify it as a target-plane
reference and state that perspective scale changes with depth; no depth-wide
measurement claim is made.

Canvas bounds and overlay dimensions are GPUI logical pixels. The ruler does
not apply the GPU backing scale a second time. The size-change callback requests
a follow-up render after the GPU canvas has published resized logical bounds;
camera changes also rebuild the parent UI from the updated camera state.

## Validation

The focused projection test projects the ruler's two endpoints through the
existing camera matrix and compares their logical-pixel separation with the
calculated bar width. Tests also check the source SI extent, 1/2/5 label values,
zoom and aspect behavior, invalid inputs, and equal output for equal logical
bounds representing 1x and 2x backing scale.

Independent focused command run:

```text
cargo test --manifest-path prototypes/workbench-ui/Cargo.toml metric_scale_
3 passed; 0 failed
```

The implementer additionally reports 191/191 prototype tests, strict all-target
Clippy, build, formatting, and `git diff --check` passing. This source review did
not re-run those broader checks or a live UI review. Screen-reader speech,
physical measurement of arbitrary depth-separated geometry, and a full
dimensional viewport remain outside this slice.

## Follow-up for live review

Check at 1000x700 and 1256x756 that the card remains fully visible and readable
after viewport resize, orbit, pan, and zoom; that the SI label changes when
zoom changes; and that the overlay does not block useful route selection beyond
its own footprint. The mathematical bar width is bounded by canvas width, but
the outer card also has margins and padding, so a very narrow viewport should
be checked for clipping.
