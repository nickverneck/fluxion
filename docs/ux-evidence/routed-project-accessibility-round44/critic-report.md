# Routed project accessibility and 1256×756 UX review

## Environment and setup

- Native Wayland under Hyprland 0.57.2 (`xwayland=false`), NVIDIA GeForce RTX 3080, HDMI-A-1 at 3840×2160, compositor scale 1.
- Opened the saved V2 `Route UX review` project with the 70-point Outbound route. Resized the workbench client to 1256×756 on workspace 4.
- Selected Outbound P70 through the one-based Point number field and Go. The project stayed `SAVED PROJECT`; there were no simulation results. No design values were edited and Save was not activated.

## Inspector and project feedback

- At 1256×756, the pinned Properties summary showed `Saved · Outbound · P70/70` and `(69, 0, 0) m`. The Geometry section showed Point 70 of 70, total route length ≈116.483 m, selected-point context for P70, and the incoming P69→P70 segment ≈2.23607 m. The point-number field held 70 and X showed 69; navigating to P70 did not dirty the project.
- The route inspector remained usable at this size. The derived conductor length stayed read-only with a muted Apply control, and the explanatory copy said that length comes from the route. Route point navigation and coordinate fields were reachable by scrolling the Properties panel. The pinned saved-point summary remained visible while scrolling.
- Successful Open feedback displayed `Opened electrocad.json` with the project marked Saved. A short missing-file case displayed the complete `Open failed · missing-design.json` on one line. A longer basename (`no-such-electrocad-round44.json`) was clipped to `Open failed · no-such-electrocad-ro` with no visible ellipsis. The saved project and P70 selection remained intact after the failed Open.
- The original project path was restored and Opened successfully before restoring the application to 1000×700, Battery selected, saved, and no results. The final state is captured in [restored-state.png](restored-state.png).
- Save was visible but deliberately not activated, so this pass does not claim a live Save notice. Existing source tests cover compact Save notices and preserve the full notice string for the accessibility label.

## Accessibility inspection

Actual AT-SPI tree output and screen-reader speech could not be observed:

- Orca and Accerciser executables were absent; the `pyatspi` Python module was absent.
- The session bus call to `org.a11y.Bus.GetAddress` succeeded and returned `unix:path=/run/user/1000/at-spi/bus_0`. However, `gdbus introspect --address unix:path=/run/user/1000/at-spi/bus_0 --dest org.a11y.atspi.Registry --object-path /org/a11y/atspi/accessible/root` failed with `Could not connect: Connection refused`. A direct Python Unix-socket connect to that same path also returned `[Errno 111] Connection refused` even though the socket file and launcher/broker processes were present.
- During this review the coordinator separately confirmed that system Python exposes `gi.repository.Atspi` 2.62.2, but `Atspi.init()` aborts with the same connection-refused error. It was not retried here.

The source expresses the intended names, but these are not proof of what a screen reader receives:

- `ProjectPanelFeedback` keeps the full error/notice in `accessible`; the rendered feedback node applies it as `.aria_label(...)` at [main.rs:8628](../../../prototypes/workbench-ui/src/main.rs#L8628). The short visible text and long accessible value therefore differ by design. This node has no live-region/status-role annotation in the inspected code, so announcement of newly inserted feedback is not established.
- Route point number uses a TextInput role, route-specific label, current value, and instructions at [main.rs:12061](../../../prototypes/workbench-ui/src/main.rs#L12061). The Go button has a route-specific label/description and sets disabled state in its synthetic accessibility node at [main.rs:12128](../../../prototypes/workbench-ui/src/main.rs#L12128). The derived-length Apply control also sets a disabled node when unavailable at [main.rs:11853](../../../prototypes/workbench-ui/src/main.rs#L11853). The accessible tree could not confirm GPUI exports these as expected.

## Follow-up findings

1. Give compact project errors a visible truncation marker, or a wrapping/reveal treatment. The 1256×756 long-basename case loses its ending without an ellipsis, while the short basename fits. Keep the full error accessible.
2. Add and verify live-region/status semantics for asynchronous Open/Save feedback so errors and success notices are announced when inserted. Verify actual output with a working AT-SPI connection and Orca/another screen reader.
3. Retest the disabled state and accessible names in the exported AT-SPI tree. Source declarations exist, but runtime exposure remains unknown until the bus connects.

## Evidence

- [1256×756: P70 route inspector](1256x756-outbound-p70.png)
- [1256×756: successful Open feedback](1256x756-open-success.png)
- [1256×756: short missing-file feedback](1256x756-open-error-short-name.png)
- [1256×756: clipped long missing-file feedback](1256x756-open-error-long-name.png)
- [Restored 1000×700 application state](restored-state.png)
