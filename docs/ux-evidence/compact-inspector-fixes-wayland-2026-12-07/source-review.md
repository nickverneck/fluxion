# Independent source reviews

## P2 #48: Properties scroll reset

Fresh read-only review of commit `61534ef97aea7aae3cd9d27525139d997ef3e705` passed with no blocking issues. The scroll resets only after a successful selection change, including the shared hierarchy/Library/shortcut/queued-viewport selection path and confirmed route-draft navigation. The terminal-location dirty guard returns before selection or scroll changes. Same-role requests preserve the existing offset.

The added TestPlatform regression exercises pointer and keyboard Load-to-Battery transitions at 1000×700 and 1256×756, checks that the Battery explanation is visible, verifies keyboard focus, and confirms project/camera/retained-run state remains unchanged. Full reported validation: 403 tests, strict Clippy, build, format, and diff checks passed. The direct confirmed dirty-route discard scroll case is not separately asserted by the new test; the reviewer found the reset is correctly guarded by an actual role change.

## P2 #49: compact project-name tooltip

Fresh read-only review of commit `5df50ac100ca815f1cbe4f7a5de7c1d39873ddc9` passed with no source blockers. A wrapped, read-only tooltip appears only when the compact field would truncate its current value. The field’s shaped-glyph width logic and visible-range calculation are reused; short names and the tested wide layout do not show a redundant tooltip. The existing project-name input retains its full accessible value, and hover does not invoke editing.

The TestPlatform regression verifies tooltip rendering plus unchanged project name, revision, model inputs, and dirty state. Full reported validation: 403 tests, strict Clippy, build, format, and diff checks passed. TestPlatform could not provide an accessibility-tree dump (`NoDevice`), so the tooltip’s spoken screen-reader behavior was not independently verified; native Wayland hover is recorded in [the walkthrough](report.md).
