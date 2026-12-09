# Independent source review: terminal marker picking

**Verdict: approved; no blocking source findings.**

The independent reviewer inspected `main.rs` SHA-256 `c47bc1fca37e942d8a6abe8b9b709dba3f286d1d456074d94c1dd47d145b8046` and `viewport.rs` SHA-256 `fb730ad9725db180dd29fa9f8b2d6922c49402798405cef5ada95c6db966e3d6`.

The review approved the projection-based logical-pixel hit tolerance, returning authored terminal IDs, nearest-center and draw-order tie behavior, marker-before-route precedence, the deferred selection/editor flow, and the regression coverage. The reviewer noted that the synthetic combined route-draft/terminal-draft pending state is defensive coverage and was not reachable in the tested ordinary UI path.

After review, `viewport.rs` received one test-configuration-only annotation: the legacy route-only wrapper is now `#[cfg(test)]`, removing a production `dead_code` warning without changing production behavior. The resulting current `viewport.rs` SHA-256 is `2e67476c28b7f26b2a39f4ef1caf67feac46aaa8a06949114b247379e024f847`; current `main.rs` remains the reviewed hash. Strict Clippy with warnings denied and the final 39-test picker suite passed on this current source.
