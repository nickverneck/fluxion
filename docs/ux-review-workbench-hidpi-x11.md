# High-DPI workbench check — X11 at 2×

Date: 2026-11-30

## Method

I launched the prototype in a private, unmanaged Xvfb session with a physical
root size of 2880×1800 and `GPUI_X11_SCALE_FACTOR=2`; `WAYLAND_DISPLAY` was
unset. The pinned GPUI X11 backend accepts this explicit scale factor. The
workbench's initial `WindowBounds` are 1440×900 logical pixels, and X11
reported the mapped client as 2880×1800 physical pixels. In a separate run I
resized that same top-level X11 client directly to 2400×1600 physical pixels,
which corresponds to 1200×800 logical pixels at the configured 2× factor.
X11 geometry was queried before and after the resize, and the second capture
was taken from the resized client window.

## Observations

- The application opened and the direct-wgpu viewport rendered at both sizes.
- Text, control outlines, the axis widget, camera snap controls, and the
  simulation controls were legible at the 2× physical pixel density.
- At the resized 1200×800 logical size, the simulation row and metrics remain
  inside the client. The hierarchy and property inspector show only their
  visible scroll regions; lower rows extend beyond the viewport without
  overlapping the adjacent panels.
- The Xvfb run logged that DRI3 acceleration was unavailable. This check is
  evidence of scale/layout and viewport redraw behavior, not GPU performance.

## Evidence

- [1440×900 logical workbench at 2× (2880×1800 physical)](ux-evidence/workbench-hidpi-x11/01-xvfb-2x-workbench.png)
- [1200×800 logical workbench after resize at 2× (2400×1600 physical)](ux-evidence/workbench-hidpi-x11/02-xvfb-2x-resized-client.png)

## Limits

This validates GPUI's explicit X11 scale-factor path and the wgpu surface's
initial render and resize under Xvfb. It does not validate native Wayland
fractional-scale negotiation, a physical high-DPI display, pointer/keyboard
input at 2×, GPU acceleration, or 60 FPS pacing.
