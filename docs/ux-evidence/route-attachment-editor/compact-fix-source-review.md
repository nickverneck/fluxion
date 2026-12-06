# P1 #45 compact route-attachment fix — source review

**Result:** No blocking source or project-state issue found. Fresh native
Wayland retest remains pending.

## Review

- A successful selected-role transition clears the transient route-attachment
  chooser, error, and notice in `request_role_selection`. The route-coordinate
  discard-and-continue path applies the same cleanup only after the selected
  role actually changes. A blocked or same-role request does not mutate saved
  route attachments. Clearing transient context does not modify the persisted
  attachment vector.
- When opening a chooser, the Workbench focuses the first named terminal and
  requests a reveal. The chooser's prepaint callback finds the focused terminal
  button's live bounds and applies the reveal to the shared Properties scroll
  target. Terminal-button Tab and Shift+Tab handling requests another reveal
  after focus moves. This covers the clipped-first-option and reverse-focus
  paths without estimating offsets or relying on stale bounds.
- Endpoint content and actions now use a vertical row: the full-width value
  paragraph precedes the Associate/Change and Remove controls. Compact
  TestPlatform asserts at least 140 px for the value paragraph at both 1000×700
  and 1256×756. Native legibility and wrapping still require visual retest.
- Route edits still construct a candidate attachment vector and pass the
  complete project through `project_from_workbench_design`, which calls
  `Project::with_route_attachments`. Only after validation succeeds does the
  Workbench replace its saved metadata. Duplicate/invalid candidates preserve
  the prior vector; removal and no-op behavior preserve order and unrelated
  entries.
- Editing remains limited to selected outbound/return roles with saved route
  geometry and is blocked during a simulation worker. No coordinates are read
  to create associations. Existing accessible text continues to identify
  symbolic metadata and disclaim physical contact, connectivity, netlist,
  current direction, and simulation effects.
- The focused TestPlatform case at both required sizes checks initial focus and
  full visibility, Tab to Battery negative, Shift+Tab back to visible Battery
  positive, value width, role-change cleanup, attachment invariance, and later
  design/simulation-state invariants. Root validation recorded 5 focused route
  tests, all 396 TestPlatform tests, strict Clippy, all-target check, normal
  build, formatting, and diff checks passing. I did not rerun those commands.

The shared TestPlatform adapter does not prove that native focus rings render
or that AT-SPI reports the corrected compact visibility. Native review should
also confirm the vertically stacked endpoint text stays readable and that
role-switch cleanup is visible and accessible.
