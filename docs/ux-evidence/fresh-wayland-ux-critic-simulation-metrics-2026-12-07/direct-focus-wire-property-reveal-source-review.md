# Direct AT-SPI wire-property focus/reveal source review

**Reviewed source SHA-256:** `f58192ef70fe223b5a95dd55d744c29cd293c789673a43beeb2f46180140b085`

## Result

Independent source review found no blocker. All five enabled wire inputs and their five Apply buttons register AccessKit `Action::Focus` handlers with the corresponding GPUI focus handles and shared inspector-row targets. The handler requests a reveal, focuses the control, and refreshes the window. The editor prepaint callback uses current label/control bounds and requests another frame when it changes the scroll offset. Disabled controls receive neither the handler nor the tracked focus handle.

The pinned GPUI 1.25.203 implementation dispatches a registered `Action::Focus` listener before its default focus behavior and suppresses fallback handling once a listener matches. This confirms that the native AT-SPI path reaches the explicit reveal handler. The `.focus` style applies across focus modalities, so pointer focus also receives the accent border.

The expanded TestPlatform coverage exercises all ten controls for both conductor roles at 1000×700 and 1256×756, checks project/run state invariance, and verifies that focusing an already-visible input does not scroll. Tests use the production callback helper; they do not emulate AccessKit delivery or prove native styling, so the separate Wayland retest remains the evidence for those behaviors.

## Validation

The implementation report records 407 passing Workbench tests, the focused offscreen and visible-target tests, strict Clippy, prototype build, formatting, and `git diff --check`. The source hash reviewed here matches the source hash recorded by the native Wayland retest.
