# Review log: multi-device

- BASE: ed814df788318cd50dabdef7020694d94ac44bfb
- Branch: feat/multi-device
- Status: done

## Round 1 (2026-12-29)

- Implementer: 0e53921, 0e43705 (section 1), df6c63e (section 2), a6c5949 (section 3); tasks 12/18 (open: the 6 manual checks of section 4); checks: `make check` passes in the sandbox image after each section, `make package` builds and tests both folders, `make test-gates` passes (section 1)
- Reviewed: ed814df...a6c5949 (BASE...HEAD)

| ID | Axis | Class | Where | Finding | Status |
|----|------|-------|-------|---------|--------|
| F1 | standards+spec (S1,S2,S3,P2) | Blocking | AGENTS.md:3,7,23 | Wrong or stale facts: "None has Bluetooth" (the Paper Pro family has it, unused); line 3 "Chess app for the reMarkable 2"; "the only one tried" contradicts README; the gadget rule on line 23 doesn't say "where the role file exists" | fixed (3c52265) |
| F2 | standards+spec (S4,P3) | Blocking | README.md:3,5,43 | Three different statements of what was tried on the reMarkable 2 | fixed (3c52265) |
| F3 | spec (P1) | Blocking | README.md:23,25 | Backend and `backend/entry` lines say `gadget` is always written; now only when the role file exists | fixed (3c52265) |
| F4 | standards+spec (S5,P6) | P1 | backend/src/controller.rs:768, backend/src/board/link.rs:68 | Role-file existence checked twice (spec: learnt once, at start); the two can drift | fixed (3c52265) |
| F5 | spec (P4) | P1 | scripts/package-test.sh check_pair | `SOURCE` and `stockfish/SOURCE` skipped entirely; spec allows only their build lines to differ | fixed (3c52265) |
| F6 | spec (P5) | P1 | frontend/tests/tst_fit.qml | Move test doesn't check that the band stays empty; taps only hit square centres, so "no neighbouring square" is untested | fixed (3c52265) |
| F7 | standards (S6) | P3 | backend/src/board/link.rs:68 | No comment that existence of the role file is the only test of "the board works here" | fixed (3c52265) |
| F8 | standards (S7) | Rejected | backend/entry | `kill -0` loop: reviewer itself found nothing to fix | rejected (no defect) |
| F9 | spec (P7) | Rejected | specs/packaging/spec.md | Spec text changed during implementation | rejected (deliberate, decision D1, made before branching to pass `--strict`) |
| F10 | implementer report | P2 | backend/tests/controller_flow.rs `connecting_writes_host_shows_the_text_and_falls_back_to_gadget_when_no_board_comes` | Timing flake under amd64 emulation, pre-existing | deferred (matters when CI runners are slow or emulated) |

Fix round: F1, F2, F3, F4, F5, F6

Security: 0 findings.

Decisions:
- D1: `openspec validate --strict` failed on the long packaging requirement. The rule that the two folders differ only in their binaries moved into its own scenario, `The two folders differ only in their binaries`, and task 2.4 names it.
- D2: `make check` runs on the Mac in the sandbox image built from `.dark-factory/Containerfile` (`docker build --platform linux/amd64 -t paperchess-sandbox -f .dark-factory/Containerfile .dark-factory`, then `docker run --rm --user root -v "$PWD:/work" -w /work paperchess-sandbox make check`), as CI does. CI builds that image on every run, so task 1.1's "rebuild the image" is covered by changing the Containerfile.

## Round 2 (2026-12-29)

- Implementer: 3c52265 (fix round 1); `make check` passes in the sandbox image
- Reviewed: 7b05f83..3c52265 (standards, spec, security)

| ID | Axis | Class | Where | Finding | Status |
|----|------|-------|-------|---------|--------|
| F11 | standards+spec (S1,P1) | P1 | AGENTS.md:3 | "Nothing is built yet: the first change sets up the code" contradicts README ("the first version is built") | fixed (f5e58ae) |
| F12 | spec (P2) | P1 | docs/packaging.md:27, README.md:34,60 | Say the folders differ only in their binaries and "SOURCE files"/"every other file is the same"; the check allows only the build lines of the SOURCE files to differ | fixed (f5e58ae) |
| F13 | spec (P3) | P1 | frontend/tests/tst_fit.qml:157 | Edge taps run only at 954×1696, not at 1620×2160 | fixed (f5e58ae) |
| F14 | standards (S2) | P1 | AGENTS.md:7 | "the Paper Pro family has [Bluetooth]" is not backed by anything in the repo | fixed (f5e58ae) |
| F15 | standards (S3) | P3 | frontend/tests/tst_fit.qml:~158 | Unclear comment about overlapping windows; comment at :84 names two sides, loop tests four | fixed (f5e58ae) |
| F16 | standards (S4) | Rejected | scripts/package-test.sh:~101 | SOURCE line filter may give a false "differs" later | rejected (fails safe; nothing wrong today) |

Fix round: F11, F12, F13, F14 (and F15 while there)

Security: 0 findings.

## Round 3 (2026-12-29)

- Implementer: f5e58ae (fix round 2), 18 changed lines, all in tests and docs: checked by the orchestrator, no reviewer (rule: under 20 lines, tests or docs only). The diff matches F11 to F15.
- Final check: `make check` in the sandbox image passes (Rust 338 passed, 1 ignored; QML 83 passed; package `--sources`, wrapper, armv7 and aarch64 gates). `make test-gates` passes, all faults caught including (c2) aarch64.

Fix round: none. Open: F10 (deferred), manual checks 4.1–4.6.
