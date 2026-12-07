# Direct simulation-metrics construction timing

Date: 2026-12-07

## Question and method

The earlier Text callback attribution maps the `simulation-result-metrics`
descendants, but its timed callbacks begin after `simulation_bar` has built the
five-item collection. It therefore cannot measure the collection allocation.
This temporary diagnostic timed the exact `result.map_or_else` block in
`simulation_bar`, from immediately before the two-branch construction through
the returned collection. The measured default Workbench state had no result
snapshot, so the no-result branch was exercised.

The diagnostic existed only under `debug_assertions + frame-pacing-profiler`.
It required both `ELECTROCAD_FRAME_PACING_DIAGNOSTICS=1` and
`ELECTROCAD_METRIC_CONSTRUCTION_DIAGNOSTICS=1`; the frame-size variable was set
to `1000x700` or `1256x756`. With the metric opt-in disabled, the feature-gated
path still performed one `AtomicBool` opt-out load on each `simulation_bar`
render, but did not read the clock, allocate timing samples, or write metric
output. This small debug/profiler-only overhead is absent from default and
release builds. Samples were recorded after the timed interval into a capped
240-entry vector, then reported once after the existing three-second redraw
workload.

The Vec and array variants used the same timer and build settings. The only
source difference between them was the two constructors (`vec![...]` versus
`[...]`); see [`vec-variant.patch`](vec-variant.patch). The array source SHA-256
was `cee26712197524e2cb8ea363393054b73a0149d2e9e1972adef2cb0c85b4f90d`, with
binary SHA-256
`e43446d32ad008a7fea6f03027fef2113f7b51a563a7753cbb5bcfe509d1c30b`. The Vec
source SHA-256 was `9d80ca0995cd0a3337d8623602dbbd0e8631591b54fc768eab150d6195d6842d`,
with binary SHA-256
`2d51208bae75784a077590a3f341911b9c2eff387b2ab2be1c421a2bd3dd0d54`. The
temporary instrumentation patch, including the array variant, is stored as
[`instrumentation-plus-array.patch.gz`](instrumentation-plus-array.patch.gz)
(SHA-256 `d8273cd996c051ba8215d9b81cdc41dbdd76ce9f0615661cd658f1a6b91fe33d`).
Decompress it before applying. The
capture launcher and per-run metadata/raw logs are retained alongside this
report.

Runs used the native Hyprland Wayland client (`xwayland=false`) on isolated
workspace 3. Each variant/size had one warmup followed by three measured
three-second runs; the second campaign reversed the variant order. Each
measured run retained 59–64 metric-construction samples. No simulation was
started and no design was edited or saved. The launcher checked the client
size, workspace, Wayland mode, binary/source hashes, and presence of both
diagnostic records for every run.

## Results

The table reports the median across six per-run summaries for each variant and
size. The range is the minimum and maximum of those six run summaries. All
timings are nanoseconds for the collection-construction block.

| Native size | Variant | Median run mean (range) | Median run p50 | Median run p95 |
|---|---|---:|---:|---:|
| 1000×700 | Vec | 1277.3 (1198.9–1342.5) | 1195 | 1495 |
| 1000×700 | Array | 1187.7 (1147.6–1218.0) | 1135 | 1405 |
| 1256×756 | Vec | 1302.3 (1281.6–1335.2) | 1240 | 1545 |
| 1256×756 | Array | 1217.7 (1177.5–1333.2) | 1165 | 1435 |

The array version lowered the median run mean by about 90 ns (7.0%) at
1000×700 and 85 ns (6.5%) at 1256×756. The median of per-run p50 values fell
by 60 ns (5.0%) and 75 ns (6.1%), respectively; median p95 fell by 90 ns
(6.0%) and 110 ns (7.1%). The direction remained the same when run order was
reversed. In the first compact-size pair the median difference was only 25 ns
(2.0%), so that pair alone would not establish a useful change. Individual
run ranges overlap, and occasional preemption outliers occurred in both
variants, including one 6.93 µs Vec sample and one 1.80 µs array p95 at the
wide size.

This supports a small local construction-time reduction and removes exactly
one heap allocation per render in these fixed-count branches. The timer covers
the whole metric-value construction, including string formatting and other
work; it does not isolate allocator cost. The absolute reduction is under
0.15 µs per render. The matched whole-Workbench captures showed no meaningful
change in the 3.9–4.1 ms request-layout phase or approximately 43–46 ms window
draw wall time. This is not evidence of a user-visible frame-rate improvement
or a general Workbench optimization.

The instrumentation was removed from `prototypes/workbench-ui/src/main.rs`
after capture. The restored, uninstrumented source SHA-256 is
`005997a41c085e4ed261a66c787333a8b39fcd2d280942231db094ff5273462f`, and the
post-removal profiler binary SHA-256 is
`7452d56dd411dfd64e767bea067687407aa7b026d82ad8fed55626474775c63c`. The
production change is only the two fixed-array constructors.

The timing launcher now snapshots the active workspace, focused window, and
cursor before each invocation, then restores and verifies those values. The
original capture launcher restored a hardcoded workspace and cursor instead
of its snapshot. The saved Vec campaign confirms that the desktop began on
workspace 3 at `(1380, 1170)` and ended on workspace 1 at `(493, 491)`. The
recorded timing samples remain valid, but that campaign did change desktop
state; the corrected launcher cannot retroactively change the historical
capture.
AT-SPI-verified source-matched screenshots and interaction evidence are retained in
[the Vec capture folder](../verified-native-vec/) and [the array capture folder](../verified-native-array/).
The capture helper requires one selected TreeItem and a matching inspector title
before it saves a role-labeled screenshot. Paired idle and Outbound-selection
hashes are identical at both sizes. The earlier manually labeled screenshot
folders and same-array `before/`/`after/` folders are preserved under
`../superseded-manual-pointer-captures/` and
`../superseded-array-only-captures/`, respectively.

## Reproduction

The base source is commit `40b94c6`, before the reviewed two-constructor array
change. Run `gzip -dc instrumentation-plus-array.patch.gz | git apply` from the
repository root to build the instrumented array variant; apply
`vec-variant.patch` to that source to build the Vec variant. Copy each resulting
profiler binary aside before switching source variants. The launcher verifies
the current source and selected binary against the supplied SHA-256 values and
refuses to overwrite target evidence files. Use an empty output directory for
a new campaign.

For a normal campaign, run the Vec invocation first and then the array
invocation, both with `--campaign-order normal --warmup --output-dir <empty-dir>`.
For a reverse campaign, run array first and then Vec, both with
`--campaign-order reverse --warmup --output-dir <empty-dir>`. Supply each
variant's recorded source and binary hashes from its JSON metadata. The normal
option emits `warmup` and `run-01` through `run-03`; the reverse option emits
`reverse-warmup` and `reverse-run-01` through `reverse-run-03`, matching the
retained file labels. Example command shape:

```sh
python3 capture_runs.py --variant vec --campaign-order normal \
  --source-sha256 <vec-source-sha256> --binary-sha256 <vec-binary-sha256> \
  --warmup --output-dir /tmp/electrocad-metrics-normal
```

The environment, per-run hashes, native client metadata, GPUI summary, and
exact metric summary are retained in each JSON/log pair.
