# P2 #69 — saved route summary overlap implementation

Date: 2026-12-09 (America/New_York)

## Change

In XYZ-to-centerline mode, wide Properties panels now place the saved route summary and Inspect/Point actions in the fixed context above the XYZ controls and measured result. This prevents the controls or result card from painting over the summary in the 1256×756 Viewport and Results states. The existing compact-width scroll layout remains in place; focus traversal continues to reveal the full action rows.

The wide action buttons reserve their focused border width at rest, keeping the fixed context height stable as keyboard focus moves. Wide actions do not request a scroll reveal because they are already pinned. The summary's title and overlap hint now have stable TestPlatform selectors so tests can compare actual text-row bounds separately from the parent/accessibility bounds.

## Coverage

The extended `centerline_mode_scrolls_saved_context_and_same_route_repins_it_at_both_sizes_and_views` test covers 1000×700 and 1256×756 in Viewport and Results, before and after measuring. It checks query controls against saved-summary text, wide pinned summary/action bounds against query/result bounds, compact action focus reveals, full caveat/result visibility, activation behavior, and unchanged project, route, camera, run, report, and ledger state.

The native report for the compact 1000×700 measured Viewport state has an apparent 28 px intersection between the result and parent-summary AT-SPI extents, while the screenshot shows the summary text below the card. The TestPlatform regression checks the summary's individual painted text rows in this compact case; it does not treat the parent/accessibility rectangle intersection alone as evidence that text is obscured. Fresh native validation remains pending.

## Validation

- Focused route-context regression: passed (1/1).
- Full Workbench suite: passed (459/459).
- Strict all-target Clippy with `-D warnings`: passed.
- Release build: passed.
- `cargo fmt --check` and `git diff --check`: passed.

## Frozen artifacts

- Source: `prototypes/workbench-ui/src/main.rs`
- Source SHA-256: `aa09229ba5a614b33dffe518ec22a3504d309ab548fefebca17cd6eb2ee073a2`
- Release binary: `prototypes/workbench-ui/target/release/electrocad-workbench-prototype`
- Release binary SHA-256: `ab189b1c27aadefe774ebcae3690123b11a2c87d26ff730fc9c176a3036b12ed`
- Native Wayland retest and independent source review: pending.
