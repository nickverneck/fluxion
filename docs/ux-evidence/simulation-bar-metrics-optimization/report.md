# Simulation-bar metrics construction comparison

Date: 2026-12-07

## Change and measured scope

`simulation_bar` used `Vec` for two fixed collections of five dashboard metrics.
The implementation changes only those constructors to five-element arrays. The
metric order, labels, values, tile construction, and accessibility semantics
are unchanged. Each branch now avoids one collection heap allocation per
render.

The direct instrumentation measured the `result.map_or_else` construction
block, including metric string formatting; it does not isolate allocator cost.
At the default no-result state, the no-result branch was measured. The median
per-run means fell from 1277.3 to 1187.7 ns at 1000×700 and from 1302.3 to
1217.7 ns at 1256×756 (about 7.0% and 6.5%). Per-run ranges overlap. This is a
small local construction-time reduction, under 0.15 µs per render. The broader
request-layout, prepaint, and window-draw timings showed no meaningful change,
so this is not evidence of a frame-rate improvement.

The timer was present only in temporary debug builds with
`frame-pacing-profiler`; the ordinary profiler feature path has one atomic flag
load per `simulation_bar` render when timing is opted out. The instrumentation
was removed from the committed product source. The reproduction patches and
raw timing runs are preserved in [direct measurement](direct-measurement/report.md).
The direct timing reviewer approved the comparison; its measurement and
desktop-restoration caveats are now reflected in the report and reproducible
launcher options.

## Matched native UI comparison

Both variants were built from the same profiler-instrumented source, with the
two metric constructors as the only difference:

| Variant | Source SHA-256 | Binary SHA-256 |
|---|---|---|
| Vec | `9d80ca0995cd0a3337d8623602dbbd0e8631591b54fc768eab150d6195d6842d` | `2d51208bae75784a077590a3f341911b9c2eff387b2ab2be1c421a2bd3dd0d54` |
| Array | `cee26712197524e2cb8ea363393054b73a0149d2e9e1972adef2cb0c85b4f90d` | `e43446d32ad008a7fea6f03027fef2113f7b51a563a7753cbb5bcfe509d1c30b` |

Each was opened as a native Hyprland Wayland client (`xwayland=false`) at
1000×700 and 1256×756. At each size, the default idle view and hierarchy selection were captured.
Both post-click captures show Outbound selected, with the hierarchy outline and
inspector heading agreeing; the clicks began from the default Battery selection.
At 1256×756 the pointer coordinate was intended to hit Return but actually
selected Outbound, so that capture is labeled by its observed state. A separate
fresh critic verified Return selection through AT-SPI at both sizes. Selection
used Hyprland-injected pointer events for this paired comparison; no project was
edited or saved and no simulation was started. Each screenshot pair is
byte-for-byte pixel identical between Vec and array builds. The hardened capture helper verified the selected TreeItem and matching
inspector before saving each selection image. Exact role state, client metadata,
frame diagnostics, desktop before/after state, adapter warnings, and image hashes
are in [verified Vec captures](verified-native-vec/) and
[verified array captures](verified-native-array/). A separate paired Return state
at 1256×756 is verified by AT-SPI in the [fresh critic evidence](../fresh-wayland-ux-critic-simulation-metrics-2026-12-07/verified-variant-return/).

The temporary Workbench windows were closed after each variant. The capture
records show that the pre-existing Ghostty client, workspace 1, and cursor
position were restored after both sessions. The initial manual pointer captures
are retained under [superseded manual captures](superseded-manual-pointer-captures/);
the earlier `before/` and `after/` folders were captured from the same array
source and remain under [superseded array-only captures](superseded-array-only-captures/).

## Validation and limits

The source change was reviewed as behavior-equivalent. The existing Workbench
TestPlatform suite (405 tests), strict all-target Clippy, formatting, and
profiler build passed during implementation; the two exact temporary variants
also built successfully for native capture. The final uninstrumented array
source was restored after variant builds and has SHA-256
`005997a41c085e4ed261a66c787333a8b39fcd2d280942231db094ff5273462f`.

This optimization removes a fixed-size collection allocation and produces a
small measured reduction in that source block. The absolute effect is tiny,
whole-window measurements do not show a material response, and the screenshot
comparison shows no visual change. Broader Workbench performance and release
validation remain open under P1 #4.
