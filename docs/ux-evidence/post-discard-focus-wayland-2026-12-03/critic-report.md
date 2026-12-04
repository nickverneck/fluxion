# Design hierarchy focus after discarding a route draft

P2 #18 passed at 1000×700 and 1256×756 on native Hyprland Wayland. After **Discard and continue**, Return wire was selected and focused in Design. The entire 62 px row and all four edges of its cyan focus outline were visible without further scrolling.

I launched a fresh workbench with `./prototypes/workbench-ui/run.sh` for each client size. Each launch opened the saved fixture and ran to 3 s. I focused the Outbound P1 X entry through AT-SPI Component and typed an unapplied 0.1 m with Hyprland-generated keys. [70-point Outbound fixture](../selected-point-context-wayland-2026-12-01/70-point-outbound-route.json)

I invoked AT-SPI **Click** on **Show Return wire in design view** from the top of Library while the action was below the viewport and focus was still on the Library tab. Design reopened with Outbound still selected, the saved Outbound P1 card at X=0 m, and a confirmation naming Return wire. **Discard and continue** had initial focus.

Generated Tab and Return activated **Keep editing**. The prompt closed, the X entry was revealed and focused at 0.1 m, and the saved P1 card still showed X=0 m. I reopened Library at its top and repeated the direct AT-SPI Click. This time I sent Return to the initially focused **Discard and continue**. After the scheduled reveal settled, AT-SPI reported Return wire as `SELECTED` and `FOCUSED`, Properties showed **Saved · Return · P1/2**, and the full focus outline was visible in the client capture. Reselecting Outbound restored X=0 m in both the entry and saved P1 card.

| Client | Library pane bottom / Return action top | Design viewport Y | Focused Return row Y | Client captures |
| --- | --- | --- | --- | --- |
| 1000×700 | 472 / 688 | 399–472 | 399–461 | [Library](1000x700-library-offscreen.png) · [Confirmation](1000x700-confirmation.png) · [Keep editing](1000x700-keep-editing.png) · [Discard](1000x700-discard.png) · [Outbound reselected](1000x700-outbound-reselected.png) |
| 1256×756 | 524 / 650 | 399–524 | 399–461 | [Library](1256x756-library-offscreen.png) · [Confirmation](1256x756-confirmation.png) · [Keep editing](1256x756-keep-editing.png) · [Discard](1256x756-discard.png) · [Outbound reselected](1256x756-outbound-reselected.png) |

Bounds are client-relative logical pixels, with bottom edges excluded. I checked the full row against AT-SPI viewport bounds and checked all four outline edges in the unscaled screenshots. The previous 1000×700 run had the row at y=459–521 with the viewport ending at y=472. [Original clipped capture](../compact-layout-fixes-wayland-2026-12-03/route-1000x700-discard.png)

The project showed **Saved** throughout. Results retained sample 3 of 3 at 3 s and identical chart summaries. The dashboard continued to show 4.715 A, 47.623 V, and a 1.047e−13 J residual. I never activated Apply or Save, and the fixture's SHA-256 and modification time matched before and after the review.

The review used Hyprland 0.57.2 on HDMI-A-1 at scale 1. The compositor reported `xwayland=false` for both workbench clients. Input consisted of AT-SPI actions and focus requests plus Hyprland-generated keyboard events. Physical input and spoken screen-reader output were outside this review. I closed both test windows and verified that workspace 9 was empty again, both existing workspace 1 windows retained their geometry, and the pointer remained at (540, 389). AT-SPI and toolkit accessibility stayed enabled, and the screen-reader preference stayed disabled.
