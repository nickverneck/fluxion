# Local patches

This is the `accesskit_atspi_common` 0.19.1 crate, sourced from the
`AccessKit/accesskit` repository. Its package metadata retains the upstream
repository URL and `MIT OR Apache-2.0` license.

The `src/node.rs` AT-SPI state mapping includes the six-line behavior change
from upstream AccessKit commit [`6ee0558`](https://github.com/AccessKit/accesskit/commit/6ee0558),
released in `accesskit_atspi_common` 0.21.0. The change avoids adding
`Enabled|Sensitive` to disabled nodes, while preserving `ReadOnly` for enabled
read-only roles. This local backport is needed because the pinned
`accesskit_unix` 0.22.1 dependency requires `accesskit_atspi_common` 0.19.x.

The same file maps AccessKit's optional expanded value to AT-SPI `Expandable`
plus `Expanded` or `Collapsed`. AccessKit 0.24.1 and `atspi-common` 0.13.0
provide these values, but the pinned adapter did not expose them. Unit tests
cover expanded, collapsed, absent, and transition state sets. Keep this patch
small; remove it when the pinned dependency graph exposes the same mapping and
the AT-SPI regression check passes.

Keep this patch small. Remove it when the selected GPUI/Bite dependency graph
uses an AccessKit Unix adapter containing the upstream fix, after verifying
the private-session AT-SPI regression check.
