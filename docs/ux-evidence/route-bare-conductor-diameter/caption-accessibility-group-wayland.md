# Selected-wire scope caption: native accessibility Group retest

## Result

The rebuilt Workbench now exposes the routed selected-wire caption to native AT-SPI at both **1256×756** and **1000×700**. The accessible node has AT-SPI role **Panel** (GPUI `Role::Group`), name **Length from route · centerlines only**, `focusable=false`, and the complete description:

> Material, conductor size, initial temperature, shared ambient temperature, and convection are editable. Conductor length is derived from route geometry. The viewport displays centerlines only; component and terminal poses and conductor solids are not rendered.

The caption and complete route-only viewport badge are visible at both sizes. The diameter summary remains a separate nonfocusable Panel. At AWG 12, the native tree exposes `2.0525253884939479e-3 m`, AWG-equation provenance, and the insulation exclusion. Tab from **Apply Outbound wire conductor size** moved to **Outbound wire initial temperature in °C**, skipping both read-only Panels.

## Method

I launched the rebuilt `electrocad-workbench-prototype` on native Hyprland Wayland 0.57.2 (`xwayland=false`) on workspace 2, HDMI-A-1 at scale 1. The project fixture was converted from the preserved 70-point V3 route example to V2: named roles and SI route points were retained, V3 instance IDs were removed, and the V2 load-resistance field was restored. The disposable fixture's SHA-256 is recorded in [the hash file](live-wayland-caption-accessibility-2026-12-04/fixture-v2-sha256-before.txt).

The app opened the V2 fixture, and Outbound was selected. I captured the caption and diameter accessible nodes at both sizes, checked the AWG Apply-to-temperature Tab transition at 1000×700, and did not run or save the project. Interaction used AT-SPI and Hyprland-generated events; there was no physical input or spoken screen reader.

## Captures

- **1256×756:** [Outbound selected](live-wayland-caption-accessibility-2026-12-04/outbound-selected-1256.png) and its [AT-SPI tree](live-wayland-caption-accessibility-2026-12-04/outbound-selected-1256.json) show the caption Panel, complete badge, and full group description. The [diameter screenshot](live-wayland-caption-accessibility-2026-12-04/diameter-visible-1256-final.png) and [tree](live-wayland-caption-accessibility-2026-12-04/diameter-visible-1256-final.json) show the metric value and the exact accessible value/provenance.
- **1000×700:** [Outbound selected at the top of Properties](live-wayland-caption-accessibility-2026-12-04/outbound-selected-1000-top.png) shows the full caption and badge. Its [tree](live-wayland-caption-accessibility-2026-12-04/outbound-selected-1000-top.json) exposes the nonfocusable Group name/description and AWG12 SI value. The [post-Tab capture](live-wayland-caption-accessibility-2026-12-04/after-awg-apply-tab.png) and [tree](live-wayland-caption-accessibility-2026-12-04/after-awg-apply-tab.json) show focus on initial temperature and both Panels omitted from Tab order.

## Cleanup and limits

The Workbench closed without saving. The temporary V2 file and root-level symlink were removed. Workspace 2 is active; the only client is the original Ghostty on workspace 1; cursor position is `(1920, 1080)`; toolkit accessibility is `true`; screen-reader preference is `false`; and AT-SPI `IsEnabled` is `false`. The before/after snapshots are [here](live-wayland-caption-accessibility-2026-12-04/environment-before.json) and [here](live-wayland-caption-accessibility-2026-12-04/environment-after.json).

This retest confirms native node exposure, copy, visibility, and Tab neutrality. It does not validate spoken output, physical input, high-DPI behavior, simulation output, or a rendered conductor solid.
