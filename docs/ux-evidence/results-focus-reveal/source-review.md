# Results disclosure focus-reveal source review

## Result

Fresh independent source review approved the P2 #58 fix with no blocker. Reviewed source SHA-256: `ebe8d70dd133de9e6e9a40b84b3cfcb4db9d8347140cf6dfba30605b76adf61b`.

The focus-specific reveal inset is 6 px: the desired 4 px visible margin plus the measured 2 px total height increase when the button switches from a 1 px border to a 2 px focus border. The shared inspector reveal path remains at 4 px for other targets. The Results Tab handler checks the newly focused chart/sample disclosure and reveals its exact stored bounds using the live Results scroll viewport; the helper changes only vertical Results offset and clamps to the scrollable range.

Chart disclosure button bounds are captured from the painted chart children, and the sample disclosure bounds are captured from its button wrapper. Click and AccessKit activation reveal the exact button after the content update. No project, simulation, selected sample, or energy-ledger mutation was found in these paths.

TestPlatform coverage traverses all four chart disclosure stops and exact-sample details with Tab/Shift+Tab at 1000×700 and 1256×756, checking the focused bounds against the Results viewport and fidelity banner. It verifies the density details remain open when focus moves to exact-sample values and returns.

## Verification note

The keyboard focus path uses the 6 px inset. Mouse and AccessKit activation use the standard 4 px reveal path; the independent native retest explicitly checked AT-SPI activation and confirmed its focused control remains visible.
