# Orca chart-focus validation, initial pass

## Environment and run

The review used the current release Workbench on native Hyprland 0.57.2, HDMI-A-1 at 3840×2160 scale 1, with Orca 51.2 staged under `/tmp` from signature-verified Arch packages. No system packages were installed. AT-SPI2 was 2.62.2. Orca's debug log was directed to a temporary path; its isolated preference/config directories were also under `/tmp`.

The built-in 48 V demo completed a one-hour run with 3,600 reports. At 1000×700 the Results view showed 1.992 A, 47.841 V terminal voltage, 90.04% SOC, 25.33 °C for both wires, and a −2.976060e−8 J displayed energy residual. The project design was not edited or saved.

## Keyboard focus and generated speech

With Orca active, I focused all four chart groups with Tab: Current, Terminal/load, Wire temperature, and Wire current density. Every chart had one focused AT-SPI group and one accessible description containing its unit-aware Y-axis padding rule. Orca 51.2 generated one speech request per focus, but each request contained the entire chart description twice.

The [fresh round-62 critic review](../fresh-workbench-orca-chart-critic-round62/report.md) independently reproduced the same output at 1000×700 and 1256×756. Its AT-SPI audit found one description per chart; its Orca trace shows the same description entering both static-text and accessible-description generation paths. This identifies an assistive-technology presentation issue to investigate; the review did not inspect Orca source or establish the exact root cause.

Speech Dispatcher was unavailable. The evidence records generated speech requests only, not audible playback or listener intelligibility.

## Evidence and cleanup

`focus-*.json` snapshots and screenshots record the focused current chart, the other chart groups, and the completed one-hour Results view. `input-log.jsonl` records the compositor-injected keyboard and accessibility actions. `binary.sha256`, `source.sha256`, and `revision.txt` identify the tested build and source.

The Workbench and Orca were stopped without saving. The fresh critic report includes the verified workspace/client/cursor/monitor and accessibility-setting restoration check. No product code changed during this validation.
