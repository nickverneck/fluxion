# Exact-overlap selection hint — source review

## Verdict

Pass. No source blocker found for the P2 #11 hint implementation.

## Findings

- `ROUTE_OVERLAP_SELECTION_HINT` says that clicks at exact overlaps keep the selected route and directs users to the Design hierarchy to switch roles. This matches the route picker tie-break for coincident 3D geometry: when both route candidates have equal projected distance and depth, the selected role wins.
- The wording does not imply that a canvas click can switch to the other coincident route. It identifies the hierarchy as the role-switch path.
- The hint is rendered as muted text in the pinned saved-route point summary. The same text is appended to the summary's AccessKit description, whose label continues to identify the saved role and point. Existing saved-versus-draft context is preserved.
- The change does not modify picking, route geometry, simulation state, or results.

## Validation

Ran:

```text
cargo test --manifest-path prototypes/workbench-ui/Cargo.toml pinned_route_summary_ -- --nocapture
```

Result: **3 passed, 0 failed**. The tests cover summary presence/absence, saved role and point context, and inclusion of the hint in the accessible description.

## Limits

The source/tests do not establish whether the added line wraps cleanly at 1000×700 or 1256×756. Spoken screen-reader output was not tested; the accessible description is present in source, but that alone does not verify announcement or pronunciation behavior.
