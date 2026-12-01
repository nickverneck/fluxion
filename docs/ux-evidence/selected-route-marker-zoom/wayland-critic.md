# Selected route marker zoom — native Wayland UX review

## Environment and setup

- Native Wayland: Hyprland 0.57.2 (`xwayland=false`), NVIDIA GeForce RTX 3080, HDMI-A-1 at 3840×2160 and compositor scale 1.
- Updated prototype binary, process 365876, on workspace 4.
- Opened the saved V2 `Route UX review` fixture with the 70-point Outbound route. Selected saved point P70 at `(69, 0, 0) m`.
- Resized the floating client to 1000×700 and 1256×756. Used the viewport wheel to test the camera's distance limits: 0.25 (close) and 3.0 (far), with the selected route point unchanged.
- P70 and its saved coordinate summary were visible throughout. Project remained marked `SAVED PROJECT`; no simulation was run and result metrics remained blank. No project save or geometry edit occurred. The viewport was returned to its reset view and the app to 1000×700 with Battery selected on workspace 4.

## Results

The selected endpoint remained easy to locate at both client sizes and both zoom limits. It appears as a gold diamond with a dark outline centered on P70, against the light-blue selected route and slate viewport. The selected point summary stayed pinned in Properties and continued to show `Saved · Outbound · P70/70` and `x 69 m · y 0 m · z 0 m`.

At scale 1, a local image color scan found the gold inner diamond's raster bounds at 13×12 pixels for 1000×700 close/far, 12×12 at 1256×756 close, and 13×12 at 1256×756 far. The one-pixel variation is rasterization; the marker did not visibly grow or shrink with camera distance or client size. A +X camera snap kept the diamond screen-aligned and centered on the selected point.

At maximum zoom-out, the 70-point zig-zag route compresses to a short trace and the marker covers several closely spaced local bends. The endpoint remains unambiguous, while the neighboring segment detail is already difficult to inspect at that scale. The existing `Focus point` action and point/segment context provide a clear way to inspect the selected location. This is a minor dense-route readability tradeoff, not a blocker for the marker sizing change.

## Occlusion and limits

The V2 viewport contains routed centerlines only; it has no component volume or conductor diameter in front of P70. This fixture therefore cannot visually demonstrate occlusion by a separate 3D object. The marker appeared centered on the route vertex, but actual nearer-object occlusion and near/far clipping remain supported by the source/test review rather than this UX pass. The route-only warning remains visible in the viewport.

The zoom input was delivered through a Linux virtual input device, not a physical wheel/trackpad. This pass evaluated marker appearance and size, not physical-device wheel behavior or the broader screen-reader/AT-SPI scope.

## Evidence

- [1000×700, close limit](1000x700-close.png)
- [1000×700, far limit](1000x700-far.png)
- [1256×756, close limit](1256x756-close.png)
- [1256×756, far limit](1256x756-far.png)

The camera-axis snap was checked live; the four saved captures above show the requested compact/wide and close/far states. No additional UX blocker was found. A later follow-up may evaluate selection decluttering for dense routes at maximum zoom-out if additional route-inspection controls are added.
