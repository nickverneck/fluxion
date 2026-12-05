# Library Scroll Wayland Follow-up

Date: 2026-12-04

## Result

The Library scroll container passes the GPUI `TestPlatform` wheel-routing regression at both requested sizes. Native Hyprland keyboard focus traversal also reveals the lower component and material content at both sizes without changing the selected Battery role or viewport image.

Native compositor wheel or trackpad input was not verified. Keep hardware and virtual-pointer wheel validation open; the native keyboard result is evidence of content reachability, not evidence of wheel delivery.

## TestPlatform regression

Extended `scroll_wheel_routing_tests` in `prototypes/workbench-ui/src/main.rs` to select Library and send `ScrollDelta::Pixels(point(px(0.0), px(-64.0)))` over `sidebar-panel-library`. The test asserts that Library moves within its scroll bounds and that Design, Properties, viewport camera/input, selection, model configuration, project revision/name, and result state stay unchanged. It exercises 1000×700 and 1256×756. The test also retains its existing Design, Properties, and viewport routing checks.

Observed Library offsets:

| TestPlatform size | Max offset | After one −64 px wheel event |
|---|---:|---:|
| 1000×700 | 1572 px | −64 px |
| 1256×756 | 1146.5 px | −64 px |

Validation passed:

```text
cargo fmt --check
cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support scroll_wheel_events_route_only_to_their_scroll_panel_or_viewport_target -- --nocapture
```

Result: 1 passed, 0 failed. The test’s viewport checks report `wgpu device unavailable: NoDevice` under TestPlatform and verify input suppression in that mode; this does not describe the native Wayland screenshots below.

## Native Wayland keyboard focus reveal

Used the rebuilt Workbench as a native Wayland client under Hyprland 0.57.2 (`xwayland=false`), positioned at `(100, 100)`. Screenshots are cropped to the exact window size. No project values were edited, no role link was activated, no simulation was run, and nothing was saved.

Exact compositor input sequence:

| Window size | Library-tab click | Subsequent focus input |
|---|---|---|
| 1000×700 | Move cursor to screen `(220, 348)`, send `mouse:272` once | Send `Tab` 10 times |
| 1256×756 | Move cursor to screen `(255, 348)`, send `mouse:272` once | Send `Tab` 8 times |

The click only switches the left panel to Library. Each Tab was dispatched as `hl.dispatch(hl.dsp.send_shortcut({window="address:0x556bfafb14f0",mods="",key="Tab"}))`. No Enter, Space, or wheel shortcut was sent. The cursor was moved outside the app to `(3500, 2000)` before each screenshot.

At 1000×700, focus traversal revealed the component role cards and lower material-property fields, including resistivity, temperature coefficient, and the profile actions. At 1256×756, it revealed the lower Aluminum profile fields and its Full details / Copy refs actions.

Before/after checks compare the initial window capture with the final focus-reveal capture at each size. The viewport crop and Battery selection-title crop each have zero differing pixels:

| Size | Before / after full screenshot SHA-256 | Viewport crop PNG-file SHA-256 before → after | Selection crop PNG-file SHA-256 before → after | Pixel differences |
|---|---|---|---|---:|
| 1000×700 | `c9309180e3b298457dbc41926a938878dfba49c02a355746a2c8c1e007c6c3f1` → `e2b91ab8c8ab645a18fc435f6780dc85d95a4b1653594ba7dc05a94570300e6b` | `d2949c741dd9eca925f563d51c7a541c413e2a408d17d4913c45e0fbd82e5f55` → `8131439c10b3448c093918c0b629584ea6e99cff0023b9f4ad3f3285259a55e2` | `499ea3cb985d6ec31348044f4cc91eb55d629161c79987a0d281be56058e1187` → `ccd21deb3ec96b9f17a43847028f13bb3ea22bd92ca9e3d231a7ac1e7ffb7570` | 0 / 0 |
| 1256×756 | `5d50de450b153405ebb3649ce6705f68e0191f04c4875ec6ed900acda6086791` → `e8c499b50b5c3e0e4073415a77879d0c419318fe6e9be663ac5643bc89c6a66e` | `6d9f0725f7d2c46d08b1861afcc41a488a58c624e6386e44ae667d5ca5669867` → `0011067e47c6c270b0d48c757b4221996ceb9e93b8d3549ef174df53210f1143` | `8ac06402b10374bbe7ae18963bd0829ddb137fb25760f6751e1c3a57cc29203d` → `692764fc9e69ee7f6f0d87fa3a4aa971256f106d3d93a943d9027d565b5d9516` | 0 / 0 |

The full-window hashes differ because the Library scroll position and keyboard focus changed. The viewport crop stayed pixel-identical, and the Battery selection crop stayed pixel-identical at both sizes.

Screenshots:

- 1000×700: [before](1000-library-before.png), [Library active](1000-library-active.png), [after focus reveal](1000-library-tab-07.png)
- 1256×756: [before](1256-library-before.png), [Library active](1256-library-active.png), [after focus reveal](1256-library-tab-03.png)

The crop hashes above are PNG-file hashes, so they can differ when decoded pixels are identical. Canonical decoded 8-bit RGBA hashes match within each pair: 1000×700 viewport `25c39e999bef5bfdaeade6b585d74c29fc6ccb612ede7ea7d98d387ee41d0869`, 1000×700 selection `06c92301b485b2ec23eae49a16b2f98c44f3f1a89c1009c0a34029dd9fbe916b`, 1256×756 viewport `abd699a6f37836ea745abd4ff26d959ba309a302f96e47cd8d1e5b9f2cf21c34`, and 1256×756 selection `2820a193c33dca2f5ade3a8d2194170c04a429c2ba4f89be2339c3f5e48b8199`. `magick compare -metric AE` also reported 0 differing pixels for all four pairs. The full-window screenshot hashes are in [capture-sha256.txt](capture-sha256.txt).

## Wheel and trackpad limitation

The visible Design panel has scroll up/down controls. The Library panel exposes no equivalent scroll buttons; its body is an `.overflow_y_scroll()` container and supports GPUI wheel routing in the regression above.

An attempted `/dev/uinput` mouse device was created but Hyprland did not register it. The resulting `/dev/input/event*` node was owned by `root:input` with mode `0660`; the current user cannot open it, is not in the `input` group, and passwordless sudo is unavailable. No system ACL or device permissions were changed. No physical wheel or trackpad event was available in this pass.

The Workbench was closed after capture. Hyprland workspace 1 and Ghostty were restored, and the cursor was returned to `(1562, 782)`.
