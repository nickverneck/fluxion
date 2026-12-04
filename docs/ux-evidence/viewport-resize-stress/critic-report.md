# Independent Wayland resize critic

**Date:** 2026-12-04

**Environment:** Hyprland 0.57.2, native Wayland (`xwayland=false`), RTX 3080, 3840×2160 output at scale 1.
**Input:** Hyprland-targeted synthetic pointer and AT-SPI actions; no physical mouse or trackpad.

## Setup

I launched a fresh Workbench on workspace 4, verified its PID/address and AT-SPI application identity, and opened a temporary copy of the tracked 70-point V3 route fixture. The disposable client was PID 322807. The protected Workbench PID 259162 remained on workspace 3 at (100,100), 1256×756. No project design edits were made or saved.

I ran to an absolute simulation target of 3 s. The result completed at 3.000 s with three reports. The Results view showed the current, terminal/load-voltage, temperature, and energy-residual charts; the visible run status and result values remained available during viewport checks.

## Resize and settled framing

I resized the same native client 1000×700 → 1256×756 → 1000×700. Hyprland reported the requested client sizes. It shifted the floating window origin during both size changes; I normalized the client to (100,100) before capturing. I also captured a settled 1000×1100 view during the return pass in the implementation run, but did not independently reproduce that intermediate size here.

At both endpoints, the first capture after origin normalization showed stale, clipped content from the previous layout. For 1000→1256, the capture began 69 ms after the move and took 129 ms; the Properties content was cut at the right edge. The settled capture began 359 ms after that screenshot completed and showed the full layout. See the tracked [early](critic/resize-1000-to-1256-early.png) and [settled](critic/resize-1000-to-1256-settled.png) pair. On return to 1000×700, my temporary captures showed the prior wide layout clipped at the right edge and then the full settled layout; the screenshots were removed during cleanup, so that visual return observation is not independently retained. The implementation-run return pair is available as corroborating evidence: [early](06-final-original-early.png), [settled](06-final-original-settled.png). These are short-lived transition observations; they do not identify a GPU/compositor cause and are not frame-rate or presentation-timing measurements.

At 1256×756, the complete routed centerline was visible after settling. Fit displayed the full route. To make Reset meaningfully different, I first inspected the local route at P2: the scale changed to 20 cm. Reset returned to the default view with a 5 m reference scale. The selected Outbound P2/70 point and completed 3 s result remained intact. See [local route before Reset](critic/local-before-reset-1256x756.png), [Fit](critic/fit-1256x756.png), and [Reset from the local view](critic/reset-from-local-1256x756.png).

## Point controls and discoverability

At 1000×700, selecting Outbound and opening local route inspection exposed Next in the AT-SPI tree, but it was below the visible Properties pane. In the initial top-of-inspector state its reported y coordinate was 1447 px while the client was only 700 px high. The screenshot showed the saved-route summary and inspector content, with no visible point-number or Previous/Next controls. See [compact inspector before scrolling](critic/route-inspection-1000x700.png).

The Properties header provides visible, labeled Scroll up/down buttons. From the initial top-of-inspector state, Next was at y=1447, far below the 700 px client. Twelve Down actions brought it to y=679, still below the Properties pane. After the later wide-size pass and return to 1000×700, the restored inspector offset placed Next at y=615; three more Down actions moved it to y=423, inside the compact panel. A target-addressed synthetic click advanced P2→P3. Thus the three-click measurement is from that recorded scrolled offset, not from the initial y=1447 position. At 1256×756, Next was at y=546; one further Down action moved it to y=482 and a synthetic click advanced P1→P2. Screenshots show [Next visible at 1000×700](critic/route-inspection-1000x700-next-visible.png) and [1256×756](critic/route-inspection-1256x756-next-visible.png).

After the compact P2→P3 activation, I continued scrolling 46 more Down actions. The panel reached P29/P30 preview rows while the Down control still reported enabled; Next had moved above the viewport. I stopped without reaching the inspector's ultimate scroll boundary. This shows the controls are scroll-reachable and work at both tested sizes, but the initial route-point navigation has a substantial scroll cost and the generic `Scroll ↑↓` cue does not say where those controls are. A specific follow-up could add a compact `Route point controls below` hint or `Reveal point controls` action beside the pinned saved-route card; activating it could scroll the inspector to the point-number/Previous/Next row and focus that control. This would clarify the route workflow without keeping all coordinate editors visible. The evidence does not justify pinning the full editor. See [deep Properties scroll](critic/properties-deep-scroll-1000x700.png).

## State preservation and limits

Fit and Reset after resize preserved the saved project state, selected route point, and completed simulation. At 1000×700 after P3 activation, Fit and Reset each retained `Saved · Outbound · P3/70` and `Complete · reached t = 3.000 s`; the visible current, voltage, SOC, temperature, and residual values stayed present. See [P3 after resize](critic/point-p3-after-resize-1000x700.png), [Fit](critic/fit-p3-1000x700.png), and [Reset](critic/reset-p3-1000x700.png).

I did not independently capture an intermediate 1120×700 client size; the implementation evidence covers 1120×700 and 1000×1100. This critic did not test scale above 1, physical input, real device loss, other GPUs, or display presentation timing. Synthetic input establishes compositor-routed activation only. AT-SPI emitted repeated `AddAccessible with unknown signature (so)(so)(so)iiassusau` and `Unknown signature so for RemoveAccessible` warnings during tree refresh; enumeration and click actions remained reliable, so I did not infer a user-facing accessibility failure from those bridge warnings.

Cleanup closed only the disposable critic client, removed its temporary fixture, restored workspace 2 and the original cursor position, and left the final verified accessibility state at toolkit accessibility `true` (the session's prior value), screen-reader `false`, and AT-SPI bus `IsEnabled=false`. The toolkit value was corrected after the first cleanup check. PID 259162 remained on workspace 3 at (100,100), 1256×756.
