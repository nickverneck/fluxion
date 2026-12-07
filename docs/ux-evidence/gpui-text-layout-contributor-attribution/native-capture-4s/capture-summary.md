# Native Wayland capture summary

This summary uses aggregate diagnostic output only. The cohort has two excluded warmups and four control plus four instrumented measured processes per size. Contributor values are medians/ranges across per-run per-frame mean durations; they are not pooled samples or exclusive self-time. The hashed identities are opaque; no reverse lookup or text is present.

## Matched-run context

| Size | Condition | Runs | Retained root samples | Post-cap drops | Median run mean, window draw (ms) | Median run mean, draw prepaint (ms) | Median run mean, Text callback family (ms) | Range (ms) | Median run mean, root compute layout (ms) |
|---|---|---:|---|---|---:|---:|---:|---:|---:|
| 1000x700 | control | 4 | 0, 0, 0, 0 | 0, 0, 0, 0 | 42.713 | 26.143 | n/a (not instrumented) | n/a | n/a |
| 1000x700 | instrumented | 4 | 60, 60, 60, 60 | 25, 23, 24, 23 | 44.316 | 27.117 | 11.162 | 10.916–11.283 | 25.706 |
| 1256x756 | control | 4 | 0, 0, 0, 0 | 0, 0, 0, 0 | 45.407 | 26.945 | n/a (not instrumented) | n/a | n/a |
| 1256x756 | instrumented | 4 | 60, 60, 60, 60 | 19, 21, 20, 21 | 46.348 | 27.438 | 11.291 | 10.972–11.596 | 25.969 |

Text callback-family timing is CPU wall time under GPUI's outermost-callback union convention and is available only for the instrumented group. Window draw and draw-phase timings are context; they do not establish total application cost or a whole-app bottleneck. Post-cap drops are reported only after all 60 retained slots are occupied.

## Largest attributed callback groups at 1000x700

| Kind | Opaque ID | Runs present | Median per-run frame mean (ms) | Range (ms) | Median invocations per run |
|---|---|---:|---:|---:|---:|
| keyed_ancestor_group | `ca5923ce79131447_825d91aeea4221c8` | 4 | 2.004 | 1.953–2.022 | 9000 |
| keyed_ancestor_group | `ab6fd67932a87196_a073057f98ccd459` | 4 | 1.356 | 1.329–1.367 | 5460 |
| keyed_ancestor_group | `9d41e95aee388587_d1f3f87f6ca27412` | 4 | 1.265 | 1.240–1.271 | 5340 |
| keyed_ancestor_group | `e7af7d17d0e56efa_1722a58be0994a97` | 4 | 0.599 | 0.591–0.605 | 3120 |
| keyed_ancestor_group | `9f998a4ef833c5e6_d7357da993d42951` | 4 | 0.593 | 0.583–0.595 | 1020 |
| keyed_ancestor_group | `a8fbdbc739d9c28c_06c8b7b3f4043ee3` | 4 | 0.367 | 0.358–0.382 | 1560 |
| keyed_ancestor_group | `f4cf009e68605cdf_e1b8a64d53ca9002` | 4 | 0.366 | 0.356–0.378 | 1560 |
| keyed_ancestor_group | `fadbf5137adfe3a8_5c0dfd437311805f` | 4 | 0.291 | 0.285–0.302 | 1200 |
| keyed_ancestor_group | `9da94b5854f22162_b10c6fa0f29fc19d` | 4 | 0.277 | 0.268–0.288 | 1200 |
| keyed_ancestor_group | `b5dfd199bd31ea2d_06e1ad1a175c079a` | 4 | 0.269 | 0.262–0.271 | 1140 |

## Largest attributed callback groups at 1256x756

| Kind | Opaque ID | Runs present | Median per-run frame mean (ms) | Range (ms) | Median invocations per run |
|---|---|---:|---:|---:|---:|
| keyed_ancestor_group | `ca5923ce79131447_825d91aeea4221c8` | 4 | 1.950 | 1.884–2.007 | 9000 |
| keyed_ancestor_group | `9d41e95aee388587_d1f3f87f6ca27412` | 4 | 1.236 | 1.205–1.269 | 5340 |
| keyed_ancestor_group | `ab6fd67932a87196_a073057f98ccd459` | 4 | 1.190 | 1.156–1.218 | 4620 |
| keyed_ancestor_group | `e7af7d17d0e56efa_1722a58be0994a97` | 4 | 0.889 | 0.860–0.911 | 4800 |
| keyed_ancestor_group | `9f998a4ef833c5e6_d7357da993d42951` | 4 | 0.575 | 0.558–0.594 | 1020 |
| keyed_ancestor_group | `a8fbdbc739d9c28c_06c8b7b3f4043ee3` | 4 | 0.356 | 0.348–0.365 | 1560 |
| keyed_ancestor_group | `f4cf009e68605cdf_e1b8a64d53ca9002` | 4 | 0.356 | 0.348–0.368 | 1560 |
| keyed_ancestor_group | `fadbf5137adfe3a8_5c0dfd437311805f` | 4 | 0.311 | 0.303–0.318 | 1320 |
| keyed_ancestor_group | `9da94b5854f22162_b10c6fa0f29fc19d` | 4 | 0.293 | 0.286–0.302 | 1320 |
| keyed_ancestor_group | `b5dfd199bd31ea2d_06e1ad1a175c079a` | 4 | 0.262 | 0.254–0.269 | 1140 |

Acceptance gates passed for each instrumented run: 59–60 retained samples, closure coverage, no unavailable samples, and zero closure mismatches. Detailed per-run aggregates and raw logs remain alongside this summary.
