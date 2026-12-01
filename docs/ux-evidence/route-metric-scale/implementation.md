# Route viewport metric reference scale

The V2/V3 routed-centerline viewport now shows a metric scale card. It is a
view-only reference for the camera target plane. It does not modify saved route
coordinates, camera state, simulation state, or results. The V1 illustrative
scene does not show this scale.

The shared route transform is `(p - origin) / extent`, where `extent` is the
largest source-coordinate axis span across both routes in SI meters. Therefore
one normalized display unit represents `extent` meters. At the camera target
plane, the perspective projection gives

```text
logical pixels per meter = viewport logical height
    / (2 * tan(vertical_fov / 2) * camera_target_distance * meters_per_display_unit)
```

The bar chooses a nearby 1/2/5-decade SI length and derives its logical pixel
width from that value. Canvas bounds and the overlay both use GPUI logical
pixels; the display scale factor is not applied a second time. The visible and
accessible labels call out the target plane because perspective scale changes
with depth.

Automated coverage projects the bar endpoints through the same f32 camera
matrix and checks the logical pixel length, the source SI extent conversion,
zoom changes, aspect-ratio fit, SI label selection, and equal output for equal
logical bounds (including a 2x backing-scale scenario). It does not validate
spoken screen-reader output or broad physical measurement tooling. The renderer
still displays route centerlines only and converts normalized positions to
f32; this scale card is not a measurement tool for arbitrary depth-separated
geometry.
