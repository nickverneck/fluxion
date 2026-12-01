# P51 coincident-route follow-up — independent UX critique

## Result

Pass for saved-point navigation, local framing, and deterministic role retention after an exact-overlap click. The test confirms that clicking the shared point does not unexpectedly change the selected conductor. It also exposes one remaining interaction ambiguity: at the exact overlap, the click keeps whichever route was already selected, so the canvas cannot switch to the other route by itself.

## Review setup

- Reviewed the final native Wayland captures from the disposable 101-point dense-crossing fixture on Hyprland, display scale 1, RTX 3080. The client was 3796×2116 on a 3840×2160 output.
- Point number was reached by keyboard traversal, replaced with `Ctrl+A`, entered as `51`, and submitted. The inspector reported `Saved · Outbound · P51/101` or `Saved · Return · P51/101`; both coordinates were numerically near `(0, 0, 0) m`.
- `Inspect local route` centered each saved P51 neighborhood. For Return, the review first used Fit scene and then Inspect local route so the framing change was visible.
- A virtual absolute pointer clicked the displayed shared marker at `(1892, 1018)`. Outbound remained selected after its click. After selecting Return in the hierarchy, Return remained selected after the same click. The gold marker stayed at the shared position while the hierarchy, `Saved` summary, and selected-route appearance identified the active role.
- The project was not edited or saved, and no simulation ran.

## UX finding and follow-up

The hierarchy and pinned saved-point summary make the selected role and P51 identity clear in these captures. The exact-overlap click preserves the current role, which is deterministic and avoids an accidental role flip. The viewport's general `Click: select` hint does not explain this tie behavior, and the coincident gold marker itself looks the same for either role.

Add a short, accessible viewport hint for overlapping routes: an exact-overlap click retains the current route, and the hierarchy changes the selected role. If canvas-only role switching is needed, define a visible and keyboard-accessible cycle or choice action for coincident hits.

The direct exact-overlap pointer check was done at the 3796×2116 client size with a virtual pointer. The earlier dense-crossing review covers route visibility and P51 navigation at 1000×700 and 1256×756, but did not click the exact crossing. Direct-pick behavior at those compact sizes and physical pointer input remain unverified.

## Evidence

- [Outbound P51 local framing](p51-outbound-local-inspect.png)
- [Outbound after exact-overlap click](p51-outbound-exact-click.png)
- [Return whole-scene framing before local inspection](p51-return-before-inspect.png)
- [Return after local P51 inspection](p51-return-local-inspect.png)
- [Return after exact-overlap click](p51-return-exact-click.png)
- [Earlier two-size dense-crossing review](../selected-route-marker-zoom/dense-crossing-wayland.md)
