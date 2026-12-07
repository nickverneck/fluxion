# Desktop restoration check

After the walkthrough, the app was closed and the transient Hyprland window rule was disabled. The original workspace was focused and the cursor returned to its initial location.

Verified snapshots before/after:

- Workspace 1 active, with the original Ghostty-only client set: `clients-before.json` matches `clients-after.json`; both show only `com.mitchellh.ghostty` on workspace 1.
- Active window and workspace match: `activewindow-before.json` / `activewindow-after.json` and `activeworkspace-before.json` / `activeworkspace-after.json`.
- Monitor configuration matches: `monitors-before.json` / `monitors-after.json` (HDMI-A-1 at 3840×2160, scale 1).
- Cursor position matches: `(493, 491)` in `cursor-before.txt` and `cursor-after.txt`.
- Hyprland config hashes match before and after. `hyprland.conf`: `c83df941c573ceb21a32035e1af90b341a95a489945528644d0dc162ae0b7bfa`; `hyprland.lua`: `03328c834226cb329247a64d69f87656842162c9dfc17ef3136a845e77ae7fad`. Full hash records are in `hyprland-config-before.sha256` and `hyprland-config-after.sha256`.

The app was not left running. The virtual wheel device was closed. No project or simulation data was saved or modified.
