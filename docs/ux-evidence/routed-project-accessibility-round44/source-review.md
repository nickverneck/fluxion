# Routed project accessibility — source review

## Scope and outcome

Read-only source audit of the project path field, Save/Open actions and feedback, route-point context, and route-coordinate Apply semantics. The source preserves the full project path in the accessibility value/name data and gives the route inspector useful saved-versus-draft context. Two accessibility details still need attention or runtime confirmation: project feedback has no live-region property, and project actions/path inputs do not expose disabled state while a simulation is running.

This is a source review. It does not establish the live AT-SPI tree or spoken screen-reader output.

## Findings

### 1. Project success/error feedback carries the full string, but is not a live region

`project_panel_feedback` keeps the complete success notice or error in `accessible`, while compact mode may display a shortened basename or action label. The unit test `compact_project_success_notice_shows_basename_and_keeps_full_path_accessible` covers the compact/wide success string and full-path error string. The project path editor is explicitly labeled `ElectroCAD project file path`, exposes its current value, and describes JSON format and relative-path resolution. Save/Open buttons have names and descriptions.

The rendered `project-action-feedback` node sets `aria_label(feedback.accessible)` but does not set an AccessKit `Role::Status` or the separate AccessKit `Live` property. The full string is therefore present in source accessibility data, but these lines do not establish that a screen reader will announce the dynamic update. In the pinned AccessKit 0.24.1 source, `Live` is a separate node property; the `accesskit_atspi_common` adapter emits an announcement event on node addition and when a live node's name changes. This feedback node has the default live value `Off`. The source test checks only the `ProjectPanelFeedback` helper value, not the rendered node's role/live state.

**Follow-up:** expose the feedback as a polite live region and verify an actual Open/Save success and error announcement through the live AT-SPI tree and a screen reader. Keep the full path/error available even when visible compact copy is shortened.

### 2. Project controls lack explicit disabled accessibility state while a simulation runs

`project_panel` passes `enabled = !active` to the path field and Save/Open buttons. The field and buttons omit their editing/click handlers and Tab focus when disabled, but their AccessKit nodes still retain `TextInput`/`Button` roles, names, values, and descriptions. Unlike the route Apply control, these nodes do not call `set_simulation_action_accessibility_disabled`; the buttons' names also do not change to say unavailable.

**Follow-up:** set the AccessKit disabled state on the path input and Save/Open controls while `active`, and verify the live AT-SPI state. The visual styling and keyboard omission alone are not evidence of disabled state to assistive technology.

### 3. Route-point context and Apply semantics are represented in source

- The pinned saved-point summary is a `Status` role with a role/index name and a description containing the exact saved SI coordinates. The description explicitly distinguishes these values from a separate unapplied draft.
- The selected-point context is a labeled `Group`; its description includes the selected point coordinates and adjacent segment lengths in SI metres.
- Point-number and coordinate fields have explicit `TextInput` roles, names, current values, and validation descriptions.
- `Apply point` has a `Button` role, point-specific accessible name, and description of validation, geometry update, and result invalidation. It applies the AccessKit disabled flag when editing is unavailable and is added to the focus order only while enabled.
- Open replacement actions have names/descriptions stating whether design edits or a route draft will be discarded.

These findings establish source data and intended semantics only. They do not establish how the current Linux adapter exposes the controls or how a screen reader speaks them.

## Source inspected

- `prototypes/workbench-ui/src/main.rs`: `project_panel_feedback`, `project_panel`, `project_text_field`, `project_action_button`, `saved_route_point_summary_accessible_description`, `route_point_context_accessible_description`, and the route point number/coordinate/Apply builders.
- `prototypes/workbench-ui/src/main.rs` tests: `compact_project_success_notice_shows_basename_and_keeps_full_path_accessible`, pinned route summary/context tests, and route Apply disabled-state tests.
- Locked local dependency source: AccessKit 0.24.1 and `accesskit_atspi_common` 0.19.1, inspected for the separate `Live` property and AT-SPI announcement event behavior.

No code was modified and no tests were run in this audit.
