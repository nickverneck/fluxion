#!/usr/bin/env bash
set -euo pipefail
OUT=/tmp/electrocad-native-window-lifecycle-ascii-2026-12-05
BIN=/home/nick/dev/fluxion/prototypes/workbench-ui/target/release/electrocad-workbench-prototype
unset WAYLAND_DISPLAY
"$BIN" > "$OUT/x11.log" 2>&1 &
APP_PID=$!
printf '%s\n' "$APP_PID" > "$OUT/x11.pid"
WINDOW_ID=''
for n in $(seq 1 30); do
  WINDOW_ID=$(/tmp/electrocad-native-window-lifecycle-ascii-2026-12-05/x11_find | awk -F '\t' '/ElectroCAD - 48 V discharge bench/{print $1; exit}')
  if test -n "$WINDOW_ID"; then break; fi
  sleep 0.5
done
if test -z "$WINDOW_ID"; then cat "$OUT/x11.log"; /tmp/electrocad-native-window-lifecycle-ascii-2026-12-05/x11_find; kill -TERM "$APP_PID" 2>/dev/null || true; exit 3; fi
printf '%s\n' "$WINDOW_ID" > "$OUT/x11-window-id.txt"
xprop -id "$WINDOW_ID" WM_CLASS WM_NAME _NET_WM_NAME > "$OUT/x11-startup-properties.txt"
/tmp/electrocad-native-window-lifecycle-ascii-2026-12-05/x11_type "$WINDOW_ID" > "$OUT/x11-input.log"
sleep 0.5
xprop -id "$WINDOW_ID" WM_CLASS WM_NAME _NET_WM_NAME > "$OUT/x11-renamed-properties.txt"
printf '%s\n' '--- startup ---'
cat "$OUT/x11-startup-properties.txt"
printf '%s\n' '--- runtime rename ---'
cat "$OUT/x11-renamed-properties.txt"
kill -TERM "$APP_PID" 2>/dev/null || true
wait "$APP_PID" 2>/dev/null || true
