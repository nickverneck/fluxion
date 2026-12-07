# Superseded hardened-capture attempt

The screenshots and AT-SPI role checks from `verified-native-vec-first-run/`
completed successfully, but the capture helper used an obsolete Hyprland
workspace-dispatch command during cleanup. The workspace/cursor were restored
manually and verified, but this run is not used as proof that the helper restores
the desktop. A fresh run with the corrected Lua dispatch path is required.
