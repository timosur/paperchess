# Review log: start-menu

- BASE: bc2a27d
- Branch: factory/task/PAPER-13
- Status: in-progress

Section 1 (tasks 1.1–1.3) was built by Dark Factory task PAPER-13 (PR #5) and rebased onto `main` f9c3ecd. BASE is the tip of section 1: the `wip` commits after it are squashed; the three section-1 commits stay as they are. Round 1 reviews `f9c3ecd...HEAD`, section 1 included.

`make check` runs on the Mac in the sandbox image:
`docker run --rm --platform linux/amd64 --user root -v "$PWD:/work" -v paperchess-target:/work/backend/target -v paperchess-cargo:/root/.cargo/registry -w /work paperchess-sandbox:latest make check`

## Round 1 (2026-12-29)

- Implementer: pending
- Reviewed: f9c3ecd...HEAD

| ID | Axis | Class | Where | Finding | Status |
|----|------|-------|-------|---------|--------|

Fix round: none yet

Decisions:
- Continue on the PR's branch `factory/task/PAPER-13` instead of `feat/start-menu`, so PR #5 carries the whole change (the user asked to continue on it).
- Rebased section 1 onto `main` before implementing: `main` gained multi-device (scaled layout, `boardAvailable`). Conflicts: the state key count (17 on main + 3 → 20) and README (main's text kept, section 1's header paragraph added). `tst_fit.qml` measured the content's top from `statusLine`; with the header it is `opponentLine` (folded into the section-1 frontend commit).
