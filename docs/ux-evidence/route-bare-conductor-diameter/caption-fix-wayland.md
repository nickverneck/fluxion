# Selected-wire scope caption: native Wayland retest

## Result

The shorter selected-wire caption is fully visible at both **1000×700** and **1256×756**. It reads **Length from route · centerlines only**; the route-only viewport badge also remains fully visible and says **METRIC ROUTE CENTERLINES / NO COMPONENT POSES, TERMINAL LOCATIONS, OR CONDUCTOR SOLIDS**.

The visible caption does not appear in the native AT-SPI tree: neither its text nor its configured accessible name/description is exposed at either size. This differs from the bare-conductor diameter summary, which is present as a non-focusable Panel with its exact SI value and full description. The pinned GPUI Unix adapter filters a generic container, so the caption's current generic `div` cannot carry this description through to AT-SPI. The visible layout fix passes; native accessibility exposure remains an open follow-up under backlog item 8.

AWG 12 still displays **≈2.05253 mm** and **Nominal AWG 12; insulation excluded**. AT-SPI exposes `2.0525253884939479e-3 m`, the AWG equation provenance, round-trip precision, and insulation exclusion on the diameter Panel. The Panel is not focusable. At 1000×700, Tab from **Apply Outbound wire conductor size** goes directly to **Outbound wire initial temperature in °C**.

## Method

I launched the rebuilt Workbench (`prototypes/workbench-ui/target/debug/electrocad-workbench-prototype`, built 2026-12-04 15:32 local) as PID 28826 on native Hyprland Wayland 0.57.2, `xwayland=false`, HDMI-A-1 at scale 1. The V3 70-point example was converted to a disposable V2 fixture by preserving named roles and SI route points, removing V3 instance IDs, moving the load resistance to the V2 `load_resistance_ohm` field, and setting `schema_version` to 2. Its SHA-256 is recorded in [the fixture hash](live-wayland-caption-fix-2026-12-04/fixture-v2-sha256-before.txt).

The app opened the V2 fixture without simulation or save. I selected Outbound and captured the caption, route badge, and AT-SPI tree at each target size. At compact size I also scrolled Properties to the diameter summary, captured its accessible node, and checked the AWG Apply-to-initial-temperature Tab transition. Interaction used AT-SPI and Hyprland-generated pointer/key actions; no physical input or spoken screen reader was used.

## Captures

- **1256×756:** [selected Outbound screenshot](live-wayland-caption-fix-2026-12-04/outbound-selected-1256.png), [AT-SPI tree](live-wayland-caption-fix-2026-12-04/outbound-selected-1256.json), and [diameter summary screenshot](live-wayland-caption-fix-2026-12-04/diameter-visible-1256.png) with [accessible node](live-wayland-caption-fix-2026-12-04/diameter-visible-1256.json).
- **1000×700:** [selected Outbound screenshot](live-wayland-caption-fix-2026-12-04/outbound-selected-1000.png) shows the caption wrapped across two complete lines; its [AT-SPI tree](live-wayland-caption-fix-2026-12-04/outbound-selected-1000.json) contains no caption node or description. The [diameter summary screenshot](live-wayland-caption-fix-2026-12-04/diameter-visible-1000-complete.png) and [tree](live-wayland-caption-fix-2026-12-04/diameter-visible-1000-complete.json) show the full AWG 12 value and Panel description. The [post-Tab screenshot](live-wayland-caption-fix-2026-12-04/tab-after-awg-apply-1000.png) and [tree](live-wayland-caption-fix-2026-12-04/tab-after-awg-apply-1000.json) show focus on initial temperature and a non-focusable diameter Panel.

The explicit Group-to-caption comparison is visible in the selected Outbound trees: the diameter Panel remains in AT-SPI with role `panel`, `focusable=false`, and its full description, while the visible caption text is absent. The source uses `aria_label` and `aria_description` for the caption but leaves it a generic container.

## Cleanup and limits

The Workbench closed without saving. The temporary V2 fixture and both root-level symlinks were removed. Workspace 2 is active; Ghostty on workspace 1 is the only client; the cursor is `(1920, 1080)`; toolkit accessibility is restored to `true`; screen-reader preference is `false`; and AT-SPI `IsEnabled` is `false`. See [environment before](live-wayland-caption-fix-2026-12-04/environment-before.json) and [environment after](live-wayland-caption-fix-2026-12-04/environment-after.json).

The UI check covers visual caption/badge visibility, the AWG 12 property and accessibility node, compact Tab neutrality, and project/run state preservation. It does not validate spoken output, physical input, high-DPI scaling, simulation behavior, or a rendered conductor solid.
