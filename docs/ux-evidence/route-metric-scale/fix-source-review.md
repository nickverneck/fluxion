# Route metric scale UX fix — source review

## Result

No source-level blocker found in the copy or placement fix.

For routed V2/V3 geometry, `viewport_header_scale_label` consistently returns
`Reference scale · target plane` at compact and wide sizes. V1 keeps its
existing compact `Not to scale` label and wide `Illustrative scene · direct
wgpu` label. The route badge now says `METRIC ROUTE CENTERLINES`, while its
second line still discloses that component poses, terminal locations, and
diameter are omitted. The scale card's accessible name continues to state
that perspective scale changes with depth.

The gesture hint is at 12 logical pixels from the bottom when no route geometry
is present, matching the original layout. With a routed project it moves to 84
logical pixels from the bottom. Given the scale card's current content (heading,
one-line SI label, 7 px bar, 8 px vertical padding, 2 px border, and two small
gaps), its height is below the 68 px separation between the card's 16 px bottom
offset and the hint's 84 px bottom offset. The card and hint therefore have a
positive gap at the two supported minimum workbench layouts. This depends on
the current one-line card content and should be revisited if that content or
font sizing changes.

The fix changes only view copy and widget position. It does not change route
geometry, camera state, simulation inputs/results, or physical model behavior.

## Tests and remaining validation

The new tests cover compact/wide label selection for routed/V1 scenes, retained
component/terminal/diameter caveats, and the 84 px versus 12 px hint offset.
These focused tests guard the helper-level decisions but do not exercise GPUI's
actual rendered bounds. The independent Wayland retest should confirm both
sizes show the entire label and bar, the gesture hint is separate, V1 retains
its previous copy/placement, and no unrelated viewport controls are obscured.
The earlier synthetic input path did not establish camera refresh or pointer
pass-through.
