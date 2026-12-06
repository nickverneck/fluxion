# Independent source review: V4 route-to-terminal attachments

## Result

Fresh project-schema and Workbench-integration reviewers found no blocking correctness, migration, or data-preservation issue.

## Project schema review

- V4 requires an ordered `project.route_attachments` list with explicit stable endpoint and terminal strings.
- V1/V2/V3 DTOs remain strict; migration leaves attachments empty, including when route coordinates coincide.
- Validation checks conductor and component role IDs, terminal/role compatibility, saved route presence, duplicate conductor endpoints, and duplicate terminal references.
- `with_component_ids` remaps references by fixed semantic role, and `into_all_parts` returns attachments. Existing intentionally lossy accessors document the omitted data.
- No connection or current direction is inferred from route ordering or coordinates, and no solver behavior is added.
- Passive-metadata physics coverage compares complete run results, including reports and energy ledger, for attached and unattached projects with identical model configuration.

## Workbench integration review

- Workbench Open copies validated attachments into read-only design state and the saved baseline; dirty-state checks include that baseline.
- Save and both route candidate paths reconstruct projects with the current attachment list, rejecting invalid candidates rather than dropping metadata.
- The TestPlatform Open → route edit → Save → reopen case verifies the exact attachment and changed route geometry persist together.
- No attachment editor or solver change was introduced.

The project-format review noticed wording that implied `with_component_ids` called the route validator directly. The documentation was corrected: IDs are already validated by `ProjectComponentIds::new`, and the builder remaps references by semantic role; `with_route_attachments` validates all candidate references. No code change was required.
