# Review log: start-menu

- BASE: bc2a27d
- Branch: factory/task/PAPER-13
- Status: done

Section 1 (tasks 1.1–1.3) was built by Dark Factory task PAPER-13 (PR #5) and rebased onto `main` f9c3ecd. BASE is the tip of section 1: the `wip` commits after it are squashed; the three section-1 commits stay as they are. Round 1 reviews `f9c3ecd...HEAD`, section 1 included.

`make check` runs on the Mac in the sandbox image:
`docker run --rm --platform linux/amd64 --user root -v "$PWD:/work" -v paperchess-target:/work/backend/target -v paperchess-cargo:/root/.cargo/registry -w /work paperchess-sandbox:latest make check`

## Round 1 (2026-12-29)

- Implementer: section 2: 284f8a4..e7d8734, tasks 7/19, make check pass (sandbox image); section 3: 5fa64cc..cc09de3, tasks 12/19, make check pass; sections 4–5: d884fe7..bfa1173, tasks 16/19 (6.x manual), make check + test-gates pass
- Reviewed: f9c3ecd...HEAD

| ID | Axis | Class | Where | Finding | Status |
|----|------|-------|-------|---------|--------|
| B1 | spec | Blocking | frontend/GameScreen.qml:31 | Game-over panel stays open when the user leaves by the button row's `Menu` and comes back with `Look at the last game` (spec start-menu "A finished game": no panel) | fixed (d67a018) |
| P1-1 | standards | P1 | backend/src/controller/tests.rs (`connecting_writes_host_…_no_board_comes`) | Flaky: asserts `moves == ["e4"]` on the next state, but the engine's reply can already be in it; seen once | fixed (d67a018) |
| P1-2 | standards | P1 | backend/src/texts.rs:~38 | Stale comment: `USB_NOT_SWITCHED` is now only a notice | fixed (d67a018) |
| D1 | spec | P2 | README.md:26 | "No panel opens … when a finished game is opened from the menu" is false on the B1 path | fixed (d67a018) |
| B2 | spec | Blocking | start-menu "A tap on an option SHALL redraw only the buttons that change" | No test and no manual check | fixed (0296f10+: manual check added to 6.2; e-ink refresh is the platform's, a tablet check) |
| B3 | spec | Blocking | saved-game "Tablet slept mid-game"; start-menu "The app is closed in the menu" (sleep) | Sleep covered only by the restore test, no manual check | fixed (manual check 6.4 added) |
| S2 | standards | P3 | frontend/State.js:~75 | Strength list repeated in State.js, Texts.levels, MenuScreen, backend `Level` | cosmetic |

Fix round: B1, P1-1, P1-2 (D1 with B1)

Security review: 0 findings.

Decisions:
- Continue on the PR's branch `factory/task/PAPER-13` instead of `feat/start-menu`, so PR #5 carries the whole change (the user asked to continue on it).
- Rebased section 1 onto `main` before implementing: `main` gained multi-device (scaled layout, `boardAvailable`). Conflicts: the state key count (17 on main + 3 → 20) and README (main's text kept, section 1's header paragraph added). `tst_fit.qml` measured the content's top from `statusLine`; with the header it is `opponentLine` (folded into the section-1 frontend commit).
- The menu on a tablet without the USB role file (`boardAvailable` false; multi-device came after this plan): the `Chessnut Air` button is not shown, `Screen` stays chosen, and nothing else moves (design 6: "nothing moves when a part is missing"). This follows the chessnut-air requirement that such a tablet shows no way to connect the board.
- B2/B3 are corrected in the plan, not in code: `tasks.md` 6.2 now names the menu refresh and a new manual check 6.4 covers sleep. The app does not drive the e-ink refresh of the menu itself, and sleep cannot be shown in a test.

## Round 2 (2026-12-29)

- Implementer: d67a018 (B1, P1-1, P1-2)
- Reviewed: 7c179fc..d67a018 by the orchestrator (22 lines: a 4-line QML handler, tests, a comment; no input handling, security review skipped). No findings.
- Final: `make check` and `make test-gates` pass in the sandbox image (Rust 335+25+1+6 tests, QML 128 passed).
- The user asked mid-run to merge into `main` directly and install on the tablet; that replaces the skill's "never merge".
