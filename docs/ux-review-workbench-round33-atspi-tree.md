# Round 33 — private AT-SPI tree inspection

Date: 2026-11-30

## Setup

This was a programmatic accessibility-tree inspection, not a screen-reader
usability test. I used a private D-Bus session under Xvfb, set the accessibility
status only on that private bus, and forced the prototype to use X11 by
unsetting `WAYLAND_DISPLAY`. No packages or persistent desktop settings were
changed.

The successful setup and launch sequence was:

Run this from the repository root:

```sh
runtime_dir=/dev/shm/electrocad-atspi-objects-$$
mkdir -m 700 "$runtime_dir"
XDG_RUNTIME_DIR="$runtime_dir" GSETTINGS_BACKEND=memory \
  dbus-run-session -- xvfb-run -a sh -c '
  unset WAYLAND_DISPLAY
  address="unix:path=$XDG_RUNTIME_DIR/at-spi/bus_0"
  gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
    --method org.a11y.Bus.GetAddress
  /usr/lib/at-spi2-registryd --dbus-name=org.a11y.atspi.Registry &
  registry_pid=$!
  app_pid=0
  trap "if [ \"$app_pid\" -gt 0 ]; then kill $app_pid 2>/dev/null || true; fi; kill $registry_pid 2>/dev/null || true" EXIT
  sleep 1
  busctl --user set-property org.a11y.Bus /org/a11y/bus \
    org.a11y.Status IsEnabled b true
  busctl --user get-property org.a11y.Bus /org/a11y/bus \
    org.a11y.Status IsEnabled
  AT_SPI_BUS_ADDRESS="$address" \
    target/workbench-ui/debug/electrocad-workbench-prototype &
  app_pid=$!
  sleep 5
  app_line=$(busctl --address="$address" list --no-legend \
    | grep electrocad-work | head -n 1)
  set -- $app_line
  app_bus=$1
  for object_path in $(busctl --address="$address" tree "$app_bus" \
      | grep -oE "/org/a11y/atspi/[^[:space:]]+"); do
    object_name=$(busctl --address="$address" get-property "$app_bus" \
      "$object_path" org.a11y.atspi.Accessible Name 2>/dev/null \
      | sed -E "s/^s //")
    case "$object_name" in *Run*|*Pause*|*Resume*|*Cancel*)
      printf "OBJECT=%s NAME=%s\n" "$object_path" "$object_name"
      busctl --address="$address" call "$app_bus" "$object_path" \
        org.a11y.atspi.Accessible GetRole
      busctl --address="$address" call "$app_bus" "$object_path" \
        org.a11y.atspi.Accessible GetState
      ;;
    esac
  done
'
```

The private session reported `IsEnabled=true`. The prototype registered as
`:1.3` in the observed run, and its accessible tree exposed these action names:

| Action | Accessible name | `GetRole` | `GetState` result |
|---|---|---:|---|
| Run 1 hour | `Run 1 hour` | `u 43` (AT-SPI Button) | `au 2 1124075776 0` |
| Run Until | `Run Until` | `u 43` (AT-SPI Button) | `au 2 1124075776 0` |
| Pause | `Pause, unavailable` | `u 43` (AT-SPI Button) | `au 2 1124073728 0` |
| Resume | `Resume, unavailable` | `u 43` (AT-SPI Button) | `au 2 1124073728 0` |
| Cancel | `Cancel, unavailable` | `u 43` (AT-SPI Button) | `au 2 1124073728 0` |

The two integers returned by `GetState` are the AT-SPI state bit masks. In the
disabled-action result, `1124073728` (`0x43000100`) includes `Enabled` (bit 8)
and `Sensitive` (bit 24). The enabled Run result, `1124075776` (`0x43000900`),
also includes `Focusable` (bit 11). This confirms the pinned Linux adapter
reports these AccessKit-disabled Button nodes as enabled and sensitive; the
“unavailable” accessible names are present, but the disabled state does not
reach AT-SPI for these roles.

## Limits and cleanup

The run sampled the idle tree only. It did not activate actions, capture the
brief active simulation state, or test spoken announcements because Orca and
other screen readers are unavailable. `GetRoleName` was not implemented on the
queried interface; `GetRole` returned 43, which the installed AT-SPI header
defines as `ATSPI_ROLE_BUTTON`.

The shell trap terminated the prototype and manually started registry; exit
from `dbus-run-session` and `xvfb-run` ended their private buses and X server.
The test's uniquely named temporary `/dev/shm/electrocad-atspi-*` runtime
directories were removed afterward. Hyprland was not used or changed.


## After the local adapter backport

The prototype-local `accesskit_atspi_common 0.19.1` patch applies upstream
AccessKit commit [`6ee0558`](https://github.com/AccessKit/accesskit/commit/6ee0558)
to the older adapter selected by Bite GPUI. Repeating the same private Xvfb/D-Bus
inspection against the rebuilt binary produced:

| Action | `GetRole` | `GetState` result after patch |
|---|---:|---|
| Run 1 hour | `u 43` (Button) | `au 2 1124075776 0` (`0x43000900`) |
| Run Until | `u 43` (Button) | `au 2 1124075776 0` (`0x43000900`) |
| Pause, unavailable | `u 43` (Button) | `au 2 1107296256 0` (`0x42000000`) |
| Resume, unavailable | `u 43` (Button) | `au 2 1107296256 0` (`0x42000000`) |
| Cancel, unavailable | `u 43` (Button) | `au 2 1107296256 0` (`0x42000000`) |

The disabled Button state now omits the AT-SPI `Enabled` and `Sensitive` bits;
visible/showing state remains. Enabled Run actions keep their prior enabled,
sensitive, focusable state. This confirms live tree mapping for the idle state,
not spoken output or active-run transitions. The private application, registry,
Xvfb server, D-Bus session, and temporary runtime directory were terminated or
removed after the check; Hyprland and persistent settings were untouched.
