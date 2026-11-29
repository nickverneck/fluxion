# Library usability follow-up — native Wayland UX review

Date: 2026-11-29  
Compositor: Hyprland 0.57.2  
Display: 3840×2160 at scale 1  
Workbench client sizes: 1000×700 and 1600×1000 px  
Surface: native Wayland (`xwayland=false`)

## Results

- At 1000×700, the Project controls and Design/Library tab row stayed visible
  while the Library content scrolled independently through component and
  material cards. The cards stayed inside the left panel.
- Left/Right and Home/End changed the selected sidebar tab and displayed a
  visible focus outline. Tab navigation followed by Return selected the Return
  wire role and returned to Design. A pointer click on the Outbound role link
  also returned to Design and selected Outbound.
- From the Outbound library link, switching the center pane to Viewport showed
  the outbound route highlighted cyan and the return route in its normal orange
  color. The inspector showed Outbound wire.
- A single step before browsing produced run 1 at t=1.000 s with 1.992 A,
  47.841 V, 100% SOC, 25/25 °C wire temperatures, and a 6.041e-14 J residual.
  Tab changes and role selection preserved that result and the initial unsaved
  indicator. No design property was edited and no project was saved.
- Full profile details exposed the complete stable ID, properties, provenance,
  limitations, and citations. The Copy refs button put the exact ID and
  reference text on the clipboard. The clipboard was empty before the test;
  after checking the copied content, it was cleared back to empty.
- At 1600×1000, Project controls, tabs, catalog, viewport, inspector, and result
  metrics remained readable without overlap. Scrolling exposed the full
  profile sources and caveats.

## Follow-up

No visual blocker was found. The main app keyboard sequence did not fully verify
the path into project fields: after resetting to Design, a 52-Tab automation
sequence ended on the -Z camera button rather than visibly reaching the Project
Name field. Tabs, arrow/Home/End navigation, and Return activation of a role
were confirmed, but project-field traversal and keyboard activation of profile
actions remain unverified. A screen reader was not used, so announcement quality
for the AccessKit tab roles is also unverified; continue these checks under
[P1 #11](backlog.md).

## Evidence

- [Pinned tabs while catalog content scrolls, 1000×700](ux-evidence/library-usability-followup-wayland/compact-sticky-tabs.png)
- [Expanded compact material details, 1000×700](ux-evidence/library-usability-followup-wayland/compact-profile-details.png)
- [Design tab keyboard focus, 1000×700](ux-evidence/library-usability-followup-wayland/compact-tab-home.png)
- [Library tab keyboard focus, 1000×700](ux-evidence/library-usability-followup-wayland/compact-tab-end.png)
- [Return role activated through Tab/Return, 1000×700](ux-evidence/library-usability-followup-wayland/compact-role-enter.png)
- [Outbound library link and viewport highlight, 1000×700](ux-evidence/library-usability-followup-wayland/compact-outbound-viewport.png)
- [Outbound viewport and retained results, 1600×1000](ux-evidence/library-usability-followup-wayland/wide-viewport.png)
- [Library content at 1600×1000](ux-evidence/library-usability-followup-wayland/wide-library.png)
- [Material details at 1600×1000](ux-evidence/library-usability-followup-wayland/wide-material-details.png)
