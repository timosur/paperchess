# Review log: better-chess-pieces

- BASE: eab85518b41a336562fb28f918a997431459dd20
- Branch: feat/better-chess-pieces
- Status: done

## Round 1 (2026-12-29)

- Implementer: ae79f28, tasks 8/10 (4.1 and 4.2 are manual), checks: all gates of `make check` pass (75 QML, 332 Rust tests, 1 ignored), `make test-gates` and `make package` pass
- Reviewed: BASE...ae79f28

| ID | Axis | Class | Where | Finding | Status |
|----|------|-------|-------|---------|--------|
| R1 | Spec | Blocking | README.md, License | The origin of the pieces (lichess-org/lila) is missing | fixed (dacf8d3) |
| R2 | Spec | Blocking | README.md, Install | `resources.rcc` and `THIRD_PARTY.md` are described without the pieces | fixed (dacf8d3) |
| R3 | Spec | P1 | docs/packaging.md, The package, and static linking | `THIRD_PARTY.md` is described without the credit for the pieces | fixed (dacf8d3) |
| R4 | Spec | P1 | frontend/tests/tst_pieces.qml | The black outline of White's pieces is not tested | fixed (dacf8d3) |
| K1 | Design | P2 | frontend/BoardView.qml | The black capture ring is hard to see on a black piece, as before this change | deferred (matters when playing White by touch) |
| S1 | Standards | Rejected | commits | Subjects start with `wip(...)` | rejected (checkpoints, squashed before the pull request) |

Security review: no findings.

Fix round: R1, R2, R3, R4

Decisions:

- Where to work: a worktree of its own from `main`, as the user asked, because another change is being planned in the main folder.
- Implementers: sections 1 to 3 go to one implementer. Section 1 is two small tasks, and sections 2 and 3 touch a few lines each around the same twelve files.

## Round 2 (2026-12-29)

- Implementer: dacf8d3 (R1, R2, R3, R4), checks: all gates of `make check` pass (75 QML, 332 Rust tests, 1 ignored)
- Reviewed: 75582be..dacf8d3 by the orchestrator: 13 changed lines, all in docs and one test, so no reviewer was started. No new findings.

Fix round: none

Decisions: none

Final check: all gates of `make check` and `make package` pass on dacf8d3.
