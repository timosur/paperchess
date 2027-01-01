# Tasks

## 1. Build tooling (first: the image must be rebuilt before section 2)

- [x] 1.1 Add `python3 meson ninja-build` to the `apt-get install` list of `.dark-factory/Containerfile` and verify the image build file parses (`docker build` dry run or the project's image check). Note in the PR: the board member must rebuild the sandbox image before tasks 2.1–2.3 can run. (Containerfile edit done; the image rebuild itself is the board member's.)

## 2. Build and packaging

- [ ] 2.1 Extend `scripts/package.sh` to download lc0 `v0.32.1` (with the pinned `lczero-common` submodule), the wrap sources and the five shipped `maia-*.pb.gz` weights (`1100`, `1300`, `1500`, `1700`, `1900`) into `build/cache/`, each pinned by sha256, and verify `build/cache/` holds exactly the pinned files after a run.
- [ ] 2.2 Cross-build lc0 statically for armv7 and aarch64 (eigen backend, the flags of the packaging delta) and verify `file`/`readelf` show a static ARM EABI5 hard-float ELF and a static AArch64 ELF with no NEEDED and no INTERP.
- [ ] 2.3 Ship `lc0/lc0`, `lc0/Copying.txt`, `lc0/SOURCE`, the five `weights/maia-1100/1300/1500/1700/1900.pb.gz` and `weights/SOURCE` in both AppLoad folders and extend `scripts/package-test.sh` with static/architecture/size/sha256 checks for exactly those five weights; verify `scripts/package-test.sh dist/armv7/paperchess` and `dist/aarch64/paperchess` pass, that a tampered weight fails the test, and that the folders grew by ~9.2 MB (armv7) / ~10.7 MB (aarch64).

## 3. Engine wrapper (`backend/src/engine.rs`, `engine/`)

- [ ] 3.1 Add the engine kind (`Stockfish` | `Lc0`), `PAPERCHESS_LC0_ENGINE`/`_ARG`, and the lc0 option set (`NNCacheSize 0`, `Threads 1`, `WeightsFile` + `ucinewgame` + `isready`, `go nodes 1`); verify a fake-lc0 test logs exactly those lines and that `go nodes 1` is sent for Maia.
- [ ] 3.2 Implement crash/hang recovery and the missing-weight-file failure for lc0 (`Maia stopped.`, `Restart engine`); verify the tests "lc0 crashes during a Maia game", "lc0 hangs" and "a missing weight file" pass and fail without the handling.
- [ ] 3.3 Keep all lc0 output untrusted (dropped `error Unknown option` lines, capped lines, no panic); verify the hostile-lines test passes against the fake lc0.

## 4. Controller, save, archive, export

- [ ] 4.1 Add the `opponent` field (`"stockfish"` default, `"maia"` with a shipped level) to the save and its migration, mapping an unshipped Maia level to the nearest shipped one (ties to the higher); verify the scenarios "an old save without an opponent kind", "a Maia game is saved and continued", "a crash continues the same Maia level", "an unknown opponent kind" and "a saved Maia level that is not shipped" pass.
- [ ] 4.2 Start/stop the right engine per opponent and purpose (lc0 for Maia play, Stockfish for analysis of a Maia game), one process at a time; verify the switching scenarios and "analysis of a Maia game uses Stockfish" pass.
- [ ] 4.3 Apply the Lichess guard to lc0; verify "no lc0 during a Lichess game" passes and fails without the guard.
- [ ] 4.4 Show `Maia · 1500` in Continue, `Maia · 1500 · …` in Recent games, `Maia 1500` in the player bars and `[Black "Maia 1500"]` in PGN/PDF; verify the game-archive and export scenarios pass with backend and export tests.

## 5. QML

- [ ] 5.1 Add the third choice `Maia` (400 × 140 at y 236) and the Maia panel (colours, the five levels as 236 × 140 buttons in one row, `Start`) to the New game screen; verify the QML tests "choosing Maia", "each shipped level is offered" and "nothing moves" pass.

## 6. Docs

- [ ] 6.1 Update `README.md` (Maia as the human-like opponent, the five levels 1100–1900 in steps of 200, deterministic `go nodes 1`, package growth ~9.2/10.7 MB) and `THIRD_PARTY.md` (lc0 GPL-3.0-or-later, Maia-1 weights GPL-3.0, origins); verify `make check`'s docs checks pass.

## 7. Manual checks

- Manual: on a reMarkable 1, reMarkable 2 and Paper Pro — app start with lc0 present, Maia's move latency after `Start`, RSS of the lc0 process, and whether the play feels human-like at 1100 vs 1900. Record the results on the PR; these cannot be shown by tests.
