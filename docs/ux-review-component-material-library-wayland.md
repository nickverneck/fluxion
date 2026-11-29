# Component and material library UX review — native Wayland

Date: 2026-11-29  
Compositor: Hyprland 0.57.2  
Display: 3840×2160 at scale 1  
Workbench client sizes: 1000×700 and 1600×1000 px  
Surface: native Wayland (`xwayland=false`)

## Results

- The `Design` and `Library` tabs switched the existing left panel at both
  tested sizes. Switching back to Design preserved the selected Return wire.
- The catalog showed only Battery (flat-OCV equivalent), Conductor (lumped
  resistive wire with one thermal node), and Resistive load. The Conductor card
  linked to both existing wire roles. Outbound and Return links each selected
  the matching row and inspector, then returned to Design.
- Copper showed the current use by both conductors. Aluminum correctly showed
  `Not used in current design`. The cards displayed the live `MaterialProfile`
  identity and properties, temperature ranges, provenance, uncertainty notes,
  and source citations. Visible values included Copper's 0–200 °C range and
  Aluminum's 20–100 °C range; no profile values were edited.
- To check state retention, I ran one single step before browsing. The run
  remained at 1.000 s / run 1 with 1.992 A, 47.841 V, 100% SOC, 25/25 °C wire
  temperatures, and a 6.041e-14 J residual after role selection and tab changes.
  The initial unsaved/demo indicator did not change. No design fields were
  edited and no project was saved.
- Catalog scrolling worked at both sizes. The 1000×700 layout remained usable
  and did not overlap neighboring panels, though only the top of the library
  fits before scrolling.

## Follow-up

The `Design`/`Library` tabs and project controls are inside the same scrolling
left panel as the catalog. Scrolling to profile details moves the tabs out of
view, so users must scroll back to the top to switch views. At 1000×700, stable
profile IDs wrap at arbitrary character boundaries and long source/provenance
text needs substantial scrolling. Keep the view switch visible while catalog
content scrolls, and present IDs and citations more compactly while retaining
their full values.

Keyboard focus/activation and screen-reader announcements were not confirmed in
this pass; a synthetic Tab press did not produce a clear visible focus change.
The scene highlight after using a library role link was also not captured: the
main center panel was on Results during those checks. These checks remain open
under P1 #11.

## Evidence

- [Compact component cards, 1000×700](ux-evidence/component-material-library-wayland/components-1000.png)
- [Compact Copper profile, 1000×700](ux-evidence/component-material-library-wayland/copper-profile-1000.png)
- [Component cards and Copper profile, 1600×1000](ux-evidence/component-material-library-wayland/components-copper-1600.png)
- [Copper and Aluminum profiles, 1600×1000](ux-evidence/component-material-library-wayland/copper-aluminum-1600.png)
- [Aluminum provenance and uncertainty, 1600×1000](ux-evidence/component-material-library-wayland/aluminum-provenance-1600.png)
- [Aluminum sources, 1600×1000](ux-evidence/component-material-library-wayland/aluminum-sources-1600.png)
- [Outbound library link and retained result, 1600×1000](ux-evidence/component-material-library-wayland/outbound-link-1600.png)
- [Return selection after tab round-trip, 1600×1000](ux-evidence/component-material-library-wayland/return-tabs-results-1600.png)
