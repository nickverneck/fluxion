# Routed project accessibility fixes — implementation report

## Changes

- Compact project Open/Save path errors now display at most 33 text characters followed by an ellipsis when needed. The complete error remains the feedback node's accessible name. The existing shorter `missing-design.json` message stays untruncated.
- The compact feedback element also uses pinned GPUI 1.25.203's width-aware `text_ellipsis()` style. The explicit shortened string remains a fallback cap; GPUI adds an ellipsis at the actual available width on narrower panels such as 1000×700.
- Dynamic project feedback uses AccessKit `Role::Status` and `Live::Polite`, allowing an AT-SPI adapter to announce the full feedback name when it changes.
- Project name/path text inputs and project action buttons set the AccessKit disabled property whenever their existing `enabled` condition is false. This includes active-run lockout; pointer and keyboard handlers remain absent while disabled.

## Automated validation

- 188 prototype tests passed, including tests for short and long compact errors, preservation of the full accessible error, the polite live property, and setting/clearing disabled state for text-input and button nodes.
- Root `cargo test --workspace` passed.
- Prototype strict all-target Clippy passed.
- Prototype build passed.
- Prototype formatting check and `git diff --check` passed.

## Runtime verification and remaining work

The follow-up native Wayland review in [round 44](fix-wayland-critic.md) restarted the stale `at-spi-dbus-bus.service`, launched the rebuilt app, and verified the status node's full error/path name and polite AT-SPI announcement. It also verified disabled project controls during an active run. Visual checks confirmed the long-error ellipsis at 1256×756 and the short `Open failed · missing-design.json` message, but found the 33-character fallback clipped before its marker at 1000×700.

Pinned GPUI 1.25.203's width-aware `text_ellipsis()` now keeps the compact message inside both 1000×700 and 1256×756 panels. The fresh retest confirmed full short filename display at 1256 and visible ellipsis at 1000, while AT-SPI retained the complete accessible name and polite event. See the [ellipsis Wayland retest](ellipsis-wayland-critic.md) and [independent ellipsis source review](ellipsis-source-review.md). P2 #4 is complete for the inspected AT-SPI tree/events and visible UI behavior. Orca/Accerciser are unavailable, so spoken speech and pronunciation remain unverified and are tracked under P1 #11. Earlier visual findings are in [the original UX review](critic-report.md); source findings are in [the initial source review](source-review.md).
