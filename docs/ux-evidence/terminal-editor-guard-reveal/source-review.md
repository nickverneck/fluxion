# Independent source review: dirty terminal draft guard reveal

**Verdict: approved; no blocking source issue found.** The reviewed source is `prototypes/workbench-ui/src/main.rs`, SHA-256 `cb6168e3c07f545db03a139f8cce31c311fd7ed7bcee3b901ef108b1cb6e6237` (git blob `d8395471e6d319b8bf13c4090a15066911e03f30`).

The reviewer traced the queued terminal marker through per-key coordinate updates, including the intermediate state where retyping saved X `0.12` temporarily makes the draft compare equal to its saved value. The explicit latch keeps a different terminal target queued until the draft is explicitly resolved. A pick of the currently edited terminal leaves that draft open; newer different-terminal picks replace the pending target. Successful or unchanged Apply and Cancel reset the draft before the render path resumes the queued pick. Invalid Apply preserves the open draft and queued target by code-path review; this combined case has no dedicated regression.

Independent validation on this source: the transient-equality marker-pick regression passed **1/1**, the related `terminal_location` TestPlatform filter passed **18/18**, and formatting and diff checks passed. The implementation report records strict all-target Clippy and release-build success from the implementer. Native Wayland verification is recorded separately.
