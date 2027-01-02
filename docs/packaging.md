# Packaging

What `make package` builds, and what was found out to build it. Everything marked
**(unverified)** is a question only the tablet can answer (`openspec/changes/archive/2026-12-29-offline-mvp/tasks.md`,
section 10).

## The AppLoad folder

`make package` writes one folder per CPU, `dist/armv7/paperchess/` and `dist/aarch64/paperchess/`
(`scripts/package.sh <armv7|aarch64>` writes one). Each holds:

```text
manifest.json            id "paperchess", name "Paperchess", loadsBackend true, entry "/Main.qml"
icon.png                 Tabler Icons `chess-knight` (see below)
resources.rcc            the compiled QML, JS and piece pictures of frontend/, nothing from frontend/tests/
backend/entry            POSIX sh wrapper (backend/entry in the repository)
backend/paperchess       the backend, built for armv7-unknown-linux-gnueabihf or aarch64-unknown-linux-gnu
stockfish/stockfish      Stockfish sf_19 for 32-bit ARM or AArch64, the network embedded
stockfish/Copying.txt    the GPL-3.0 text, from the Stockfish source
stockfish/SOURCE         tag, commit, network, build command, where the source is
puzzles/bundled.tsv       the bundled puzzles (3,000, CC0), identical in both folders
puzzles/SOURCE           the Lichess puzzle database, its address, the download date, CC0, how it was built
```

`scripts/package-test.sh <folder> <arch>` asserts exactly this file list, that the manifest `id` equals
`applicationID` in `frontend/Backend.qml`, that both binaries are ELF files for the CPU (`armv7`: 32-bit ARM EABI5 hard-float; `aarch64`: 64-bit AArch64; both static, no interpreter, no `NEEDED`), that
`resources.rcc` holds `Main.qml`, the twelve piece pictures and no name with `tests`, `stubs`, `tst_`
or `AppLoad`, and the licence, source-offer and credit files. `scripts/package-test.sh --pair <armv7 folder> <aarch64 folder>` asserts that the folders differ only in their two
binaries and in the build lines of `SOURCE` and `stockfish/SOURCE` (`make package` runs it).
`scripts/package-test.sh --sources` does the part that needs no build and is part of `make check`:
the manifest, and the ELF and pair checks on tiny static programs built with the two cross compilers,
including that an `armv7` binary in the `aarch64` folder fails and is named, and the puzzle checks (the committed `puzzles/` files are present, have a header and puzzle lines, and name the database, address, date and CC0; an empty or missing file fails and is named). The built-folder test also compares the two puzzle files with the repository byte for byte and looks for the credit in `THIRD_PARTY.md`. The part that needs the cross toolchain (`make package`) was not run in the sandbox.

The backend finds the engine by itself: with `PAPERCHESS_ENGINE` unset it uses
`../stockfish/stockfish` from the folder of its own executable (`backend/`), if that file exists,
and `/usr/games/stockfish` otherwise. AppLoad starts `backend/entry` with the app folder as its
working directory, so nothing depends on the working directory.

## What the AppLoad source says (9.1)

Read from `asivery/rm-appload` at commit `df974a6d641f37492df04013c53df2e5d6403488`:

- **Qt 6.** `.github/workflows/build-release.yml` installs `qt6-base-dev` and links
  `/usr/lib/qt6/libexec/rcc` as `rcc`; the examples build their `resources.rcc` with
  `rcc --binary -o resources.rcc application.qrc`. The sandbox has the same `rcc`
  (`/usr/lib/qt6/libexec/rcc`), and `make package` uses it.
- **`resources.rcc`** is registered with `QResource::registerResource(<app folder>/resources.rcc,
  "/<random identifier>")` (`src/library.cpp`, `loadFrontend`), and the root QML is loaded from
  `qrc:/<random identifier><entry>`. So the `.qrc` puts the files at the root (`prefix="/"`) and the
  manifest `entry` is `/Main.qml`.
- **Backend.** `startAppBackend` runs `backend/entry` (relative to the app folder, which is the
  working directory) with argv[1] set to `/tmp/<id>.sock`, with `LD_PRELOAD` removed from the
  environment. The manifest fields read are `id`, `name`, `entry`, `loadsBackend`,
  `supportsScaling`, `supportsRotation`, `canHaveMultipleFrontends` and `aspectRatio`/`width`;
  an app is valid only with a non-empty `id`, `name` and `entry`.
- The root QML needs `signal close` and `function unloading()` (`frontend/Main.qml` has both).
- A `resources.rcc` that holds a module named `net.asivery.AppLoad` would shadow AppLoad's own:
  the test stub of that name is in `frontend/tests/`, which `scripts/make-qrc.sh` never lists.

Whether a Qt 6 `resources.rcc` and its `QtQuick` imports load in the AppLoad that is installed on
the tablet **(unverified)**: Manual check 10.2.

## How AppLoad fits the app to the screen

`manifest.json` has `"supportsScaling": false`, `"aspectRatio": "original"` and `"width": 1404`. Read
from `asivery/rm-appload` at the same commit `df974a6d641f37492df04013c53df2e5d6403488`:

- `src/library.cpp` (`parseAspectRatioAndWidth`): `"original"` means a ratio of 0.75, and the default
  width is 1620; a numeric `width` replaces it. So the content is 1404×1872 on every tablet.
- `resources/qml/appload.qml` sets the app's content size to `width × width / aspectRatio`.
- `resources/qml/window.qml`: with `supportsScaling: false` the root QML is loaded in a `Loader` of that
  size, centred, under a uniform `Scale` of `min(window width / content width, window height /
  content height)`. The `Loader` sets the size of the root item, which overrides `Main.qml`'s own.
- `src/qtfb/common.h` names the screens: reMarkable 2 and Paper Pure 1404×1872, Paper Pro 1620×2160,
  Paper Pro Move 954×1696. The reMarkable 1's is not named there **(unverified)**.

| Tablet | Screen | Scale | Board on screen | Left over |
|---|---|---|---|---|
| reMarkable 2, Paper Pure | 1404×1872 | 1 | 1404 px | none |
| Paper Pro | 1620×2160 | 1.154 | 1620 px | none |
| Paper Pro Move | 954×1696 | 0.679 | 954 px | about 212 px above and below |

`frontend/tests/tst_fit.qml` is a fake of that window and checks these sizes, and that a tap on the
scaled board hits the square under it. It is a model of the AppLoad source, not AppLoad itself: that
the real one behaves so on a tablet is Manual 4.1 of the `multi-device` change.

## Stockfish

- Source: `git clone --branch sf_19 https://github.com/official-stockfish/Stockfish.git`, checked
  against commit `edb0d9db6731067ec50ce619ff372b463bc4dd5d`. A git commit hash covers the whole
  tree, so it is the pin of the source (a tarball hash would only add a second name for it).
- Network: `nn-1a298aa575a0.nnue` (98,511,183 bytes) from
  `https://media.githubusercontent.com/media/official-stockfish/networks/master/`, checked against
  the sha256 `1a298aa575a085434d29027978dc36867fe9c5bcea9376654b7a8eba1e52dfc2` (the name is the
  start of that hash). Stockfish's own `make net` would use `tests.stockfishchess.org`, which is not
  needed: the file is put in `src/` before `make build`, where the Makefile finds it valid and
  embeds it.
- Build: `make build ARCH=<arch> CXX=<cross compiler> EXTRALDFLAGS=-static`, with the sandbox's
  g++ 14. Per CPU:

  | | `armv7` | `aarch64` |
  |---|---|---|
  | Rust target | `armv7-unknown-linux-gnueabihf` | `aarch64-unknown-linux-gnu` |
  | Cross compiler | `arm-linux-gnueabihf-g++` | `aarch64-linux-gnu-g++` |
  | Stockfish `ARCH` | `armv7` | `armv8` |

  `ARCH=armv7` is hard-float ARMv7 without NEON. `ARCH=armv8` is Stockfish's baseline for 64-bit
  ARM: NEON, no `dotprod`. Which cores the Paper Pro family has was not checked **(unverified)**,
  so the baseline is the one that runs on all of them; `armv8-dotprod` waits until a tablet shows it
  is supported (`/proc/cpuinfo` with `asimddp`, Manual 4.5 of the `multi-device` change).
- **Static linking** is the one change to the build command. Built dynamically the binary needs
  `GLIBC_2.38`, `libstdc++.so.6` and `libgcc_s.so.1` from the sandbox's newer toolchain, and
  whether the tablet's libc has them is unknown **(unverified)**; a static binary has no such
  dependency. The cost is a few hundred kilobytes. It still has to start on the tablet (Manual 10.3);
  no ARM emulator is available in the sandbox, so it was never run.
- The sources and the network are kept in `build/cache/` (not tracked), so a second `make package`
  downloads nothing; the built engine is cached per CPU (`build/cache/stockfish-<arch>`) by commit, network and build command, which names the `ARCH`.
- Downloads: `github.com` (the clone) and `media.githubusercontent.com` (the network). If one is
  unreachable `make package` stops and names the download.

## The release image `ghcr.io/toltec-dev/rust:v4.0` (design decision 2, open question 2)

- **Cannot be run here:** the sandbox has no `docker` or `podman`, and no way to pull from `ghcr.io`.
- **Whether it carries a C++ cross-compiler: (unverified).** The published `toltec-dev/toolchain`
  repository (<https://github.com/toltec-dev/toolchain>) holds the Dockerfiles of those images;
  fetching it from the sandbox did not finish (the clone stalled and `api.github.com` was
  unreachable), so nothing could be read from it. The Rust image is built on the toltec C/C++
  toolchain images, which ship `arm-remarkable-linux-gnueabihf-gcc`, but that is from memory and
  not checked. Until Manual check 10.3 (and open question 2) says otherwise, the Stockfish binary
  is cross-built with the sandbox's compiler, statically.

## The icon

`package/icon.png` is the Tabler Icons `chess-knight` (filled), rendered by `scripts/make-icons.sh`
to a 128×128 greyscale PNG, black on white (see "The icons" below). Run
`scripts/make-icons.sh` to make it again.

## The pieces

The pieces are the `cburnett` set by Colin M.L. Burnett, licensed GPL-2.0-or-later (stated in
`COPYING.md` of lila) and used here under GPL-3.0. The sources are the SVG files of
`public/piece/cburnett/` of <https://github.com/lichess-org/lila> at commit
`63d3e5025b18497003f2590959d7f00e48ebbd89`, unchanged, in `assets/pieces/`.

The app ships PNG files (`frontend/piece-<colour><piece>.png`, 140×140 px, transparent background,
never scaled; 162 px squares leave the 10 px selection frame free), because the sandbox's Qt has no SVG plugin and the tablet's may not either. They are
rendered by hand and committed; `make check` and `make package` render nothing. To make them again,
on a Mac with `uv` and Homebrew's `cairo`, from the repository root:

```sh
for n in wK wQ wR wB wN wP bK bQ bR bB bN bP; do
    DYLD_FALLBACK_LIBRARY_PATH=/opt/homebrew/lib uv run --no-project --with cairosvg==2.8.2 \
        cairosvg "assets/pieces/$n.svg" -o "frontend/piece-$n.png" --output-width 140 --output-height 140
done
```

The captured pieces of the player bars are the same drawings at 36×36 px
(`frontend/small-<colour><piece>.png`, queen, rook, bishop, knight and pawn of both colours), made
the same way with `--output-width 36 --output-height 36`.

## The icons

The avatars (`avatar-engine` = Tabler `robot`, `avatar-person` = Tabler `user`, 72×72, black on
white, 8-bit greyscale) and the icons of the buttons (56×56, black on transparent: `back` =
`arrow-left`, `previous` = `player-skip-back`, `next` = `player-skip-forward`, `play` =
`player-play`, `practice` = `target`, `games` = `chess`, `moves` = `list`, `takeback` =
`arrow-back-up`, `resign` = `flag`, `flip` = `arrows-up-down`, `restart` = `rotate-clockwise`,
`abort` = `circle-x`, `draw` = `equal`, `board` = `plug-connected`, `board-off` =
`plug-connected-x`) are from Tabler Icons v3.65.0
(<https://github.com/tabler/tabler-icons>, npm `@tabler/icons` 3.65.0), licensed MIT, Copyright
(c) 2020-2026 Paweł Kuna; the used SVG files and the licence are in `assets/icons/`. They are
rendered by `scripts/make-icons.sh` (POSIX sh, `resvg`) and committed; `scripts/check-art.pl`
checks their sizes and content as part of `make check`. To make them again, on a Mac with
`cargo install resvg --locked`:

```sh
scripts/make-icons.sh          # resvg from PATH
```

(in the sandbox: `cargo install resvg --locked --root /tmp/resvg` first, then
`PATH=/tmp/resvg/bin:$PATH scripts/make-icons.sh`). The board pieces and the captured pieces in
the sandbox were rendered with `resvg`, not `cairosvg`; the icons and avatars are rendered by
`scripts/make-icons.sh` too.

## The wrapper

`backend/entry` writes `gadget` to the role file, runs `backend/paperchess "$1"`, passes
SIGTERM/SIGHUP/SIGINT on to it, waits, and writes `gadget` again whatever way the backend ended.
`PAPERCHESS_USB_ROLE` overrides the role file, as for the backend. `scripts/test-entry.sh` runs it
with the real backend built for this machine (part of `make check`): a backend that panics
(`PAPERCHESS_TEST_PANIC=1`, which makes the backend panic at start), a backend killed with SIGKILL,
the wrapper killed with SIGKILL (the kernel's SIGTERM reaches the backend), SIGTERM to the wrapper,
and a closed socket each end with `gadget` and no process left. `shellcheck` is not installed in the
sandbox, so the script was only checked with `sh -n` and `dash -n`.

## Install

Copy `dist/armv7/paperchess/` (reMarkable 1 and 2) or `dist/aarch64/paperchess/` (Paper Pro, Paper Pro
Move, Paper Pure) to `/home/root/xovi/exthome/appload/paperchess/` on the tablet (see the README). Vellum maps
`armv7` to the reMarkable 1 and 2 and `aarch64` to the Paper Pro family. Only the reMarkable 2 is
targeted by the first version; the others are untested. Running it there is not verified yet: section 10 of the change's `tasks.md` lists the manual
checks.

## The package, and static linking

`make package` leaves exactly these files in each of `dist/armv7/paperchess/` and `dist/aarch64/paperchess/`: `LICENSE` (the repo's GPL-3.0),
`SOURCE` (repository, commit with `-dirty` if the tree had changes, the backend build command and `rustc -V`; the repository comes from `PAPERCHESS_REPO_URL` in the `Makefile`), `licenses/LGPL-2.1.txt` and `licenses/glibc-copyright.txt` (the full licence text and glibc's notice), `THIRD_PARTY.md` (notices and
versions for glibc, libstdc++ and libgcc, which are linked into both binaries, and where their
source is, and the credit for the piece pictures and for the opening catalogue), `manifest.json`, `icon.png`, `resources.rcc`, `backend/entry`, `backend/paperchess`,
`stockfish/stockfish`, `stockfish/Copying.txt` and `stockfish/SOURCE`.

- **Both binaries are static.** The backend is built by `package.sh` with
  `RUSTFLAGS="-C target-feature=+crt-static"` into `build/target-package/`, so `make check`'s
  dynamic build is untouched. The package test checks both binaries: little endian, and 32-bit ARM EABI5 hard-float (`armv7`)
  or 64-bit AArch64 (`aarch64`), no `NEEDED` entry, no interpreter. That they start on the tablet is Manual 10.2
  and 10.3.
- `package.sh` stops if Stockfish's sources define a network other than the pinned one (`scripts/one-net.sh` reads the `#define EvalFileDefaultName` lines only, not comments; tested in `package-test.sh --sources`).
- `backend/entry` installs its signal trap before it starts the backend; a SIGTERM that comes
  first still ends with the port at `gadget`.
  The 25-run case in `test-entry.sh` is best-effort: it cannot reliably hit that window. The
  guarantee is the order of `trap` and start, which the code review checks.

## The Lichess dependencies (`lichess-play`, 9.1)

Playing on Lichess added a TLS client and a few small crates to the backend. All come from crates.io and are linked
statically; there is no OpenSSL.

- **What is linked.** `ureq` 3 (HTTP) with `rustls` 0.23 (TLS), `rustls-webpki`, `rustls-pki-types`, `ring` 0.17 (the crypto
  primitives, also used for the sign-in's SHA-256 and random numbers), `webpki-roots` (the root certificates), `untrusted`,
  `subtle`, `zeroize`, `qrcodegen` (the QR code of the sign-in screen), `shakmaty` (chess rules) and a dozen small helpers;
  33 crates in all for `armv7-unknown-linux-gnueabihf` (the list is `cargo tree --target armv7-unknown-linux-gnueabihf -e
  normal,no-proc-macro`). Build-time crates (`syn`, `quote`, `proc-macro2`, `unicode-ident`, `serde_derive`) are not in the
  binary and have no notice.
- **Licences.** All are GPL-3.0-compatible: MIT, Apache-2.0, ISC, BSD-3-Clause, Unlicense, CDLA-Permissive-2.0
  (`webpki-roots`, data) and GPL-3.0-or-later (`shakmaty`); `ring` is Apache-2.0 AND ISC and its files hold no OpenSSL or SSLeay
  text. `package.sh` writes a row per crate into `THIRD_PARTY.md` and every licence file into `licenses/rust-crates.txt`
  (`scripts/crate-licenses.sh`). `package-test.sh` reads the tree with `cargo tree` and **fails when a crate has no row or no
  licence text**, both for what `make check` would generate (`--sources`) and for each built package; the check was shown to
  fail by removing one crate's text.
- **TLS roots.** The app trusts the bundled Mozilla roots of `webpki-roots` (version 1.0.12), not the tablet's. The tablet's
  clock must be right for a certificate to be valid (M0 found it right). The roots age with the crate: a new release of the
  app is needed when Mozilla's list changes.
- **Size.** The static backend built like the package (release, `crt-static`, sandbox cross toolchain) is 3.5 MB for armv7
  and 4.1 MB for aarch64. The sandbox's glibc is newer than the release image's, so the numbers are a guide.
- **The probe (M0).** `make probe` builds `backend/examples/lichess_probe.rs` like the package. It was run on a reMarkable 2
  (armv7) over Wi-Fi on 2026-12-30: the clock was right, TLS to `lichess.org` worked with the bundled roots, libc name
  resolution worked in the static binary, and a phone reached the tablet's listener (`docs/lichess-probe.md`). Task 2.1 (an own
  resolver) was therefore dropped. **aarch64 is untested**: no Paper Pro was available.
- **The `getaddrinfo` linker warning.** Because the own resolver was dropped, the static build still links glibc's
  `getaddrinfo`, and the linker says so (both targets, `cargo build --release` with `crt-static`):
  `Using 'getaddrinfo' in statically linked applications requires at runtime the shared libraries from the glibc version used
  for linking`. It is shown here, not hidden. The probe was built with the sandbox's glibc 2.41, whose `libc.a`
  contains the name-lookup code, and it resolved names on the reMarkable 2. In glibc before 2.34 (the release image has one) a static
  binary instead loads `libnss_dns.so.2` from the tablet at run time, so the probe does not show that the packaged backend resolves
  names. That, on the other tablets too, is Manual check 11.2. `make package` must be built in the release image
  `ghcr.io/toltec-dev/rust:v4.0` for a release; the sandbox build only proves that the code compiles for the tablet.
- **`make package` in the sandbox.** Not run: its inputs are not cached (`build/cache/` holds neither the Stockfish source
  nor the network, and it needs the cross C++ compilers and network access to download them). The two backend builds above
  were run by hand with the same flags as `package.sh`.

## Before publishing a package to others (e.g. Vellum)

A personal install needs none of this. Before the package goes to anyone else:

- [ ] A written offer of the source, valid for 3 years, for the GPL and LGPL parts (Paperchess,
  Stockfish, glibc, libstdc++, libgcc), in `SOURCE` or the package page.
- [ ] The exact toolchain package versions (`THIRD_PARTY.md` has them) with
  `snapshot.debian.org` links to those versions, so the source is fetchable later.
- [ ] A note on how to build the same package again (the pinned Stockfish commit and net, the
  toolchain versions, the `rustc` version in `SOURCE`, `make package`), and whether the result is
  byte-for-byte the same (it has not been checked).
- [ ] The tablet checks of section 10 of `openspec/changes/archive/2026-12-29-offline-mvp/tasks.md`.
