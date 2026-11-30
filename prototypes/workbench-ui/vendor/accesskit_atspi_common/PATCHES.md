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

Keep this patch small. Remove it when the selected GPUI/Bite dependency graph
uses an AccessKit Unix adapter containing the upstream fix, after verifying
the private-session AT-SPI regression check.
