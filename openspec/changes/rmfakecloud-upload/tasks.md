# Tasks

Every section leaves `make check` passing (no warning). Tests need no tablet, no real rmfakecloud and no Wi-Fi: the upload is tested against a fake rmfakecloud (a `TcpListener` on `127.0.0.1` with scripted replies; TLS cases use a test CA and certificates committed as fixtures under `backend/tests/fixtures/`). Each task names the spec scenarios it covers (`rmfakecloud-upload: scenario`). What only the tablet or a real server can show is a `Manual:` check: section 0 (the gate) and section 5. The change builds on the archived `pdf-export` and needs `lichess-play` merged first (its network layer, listener and QR code); sections 1–5 stop and say so if it is not.

## 0. Verify first (manual; before any upload code)

These are the tests of the PAPER-26 report and the open facts of PAPER-20. Their results are written into `design.md` (replace "unverified"). The board member runs them on their own server and tablet; do not record the server's address or credentials anywhere.

- [ ] 0.1 Manual: upload a small PDF in the rmfakecloud web UI, top level and into a folder. Does it appear on the tablet without touching Sync, and how fast? Which rmfakecloud version and firmware? (open question 3)
- [ ] 0.2 Manual: with `curl` from a computer, run the device flow: pairing code from the web UI → `POST /token/json/2/device/new` `{"code","deviceDesc","deviceID"}` → `POST /token/json/2/user/new` → `POST /doc/v2/files` with `Rm-Meta: base64({"file_name":"test"})`, `Content-Type: application/pdf`. Record: the `deviceDesc` values the server accepts, whether v2 or v1 exists, how the entry is named, whether the tablet shows it and the server logs `notify sync`, and the exact status codes of a used code, a bad token and a duplicate name.
- [ ] 0.3 Manual: leave the setup for more than 3 hours, then upload again with the old user token: is it a `401`, and does fetching a new user token with the same device token work? (token refresh, decision 4)
- [ ] 0.4 Manual: from the tablet, fetch the server's URL with `wget` or `curl` and read the certificate chain: which CA signs it, is the CA in the bundled roots (public CA) or does the user need the CA file? (decision 3)
- [ ] 0.5 Manual (only if folders are wanted, decision 2): `POST /ui/api/login`, `POST /ui/api/folders`, `POST /ui/api/documents/upload` with `parent`; check placement on the tablet.

## 1. The rmfakecloud client (needs the network layer of `lichess-play`)

- [ ] 1.1 `rmfakecloud/net.rs` on the shared `ureq` + `rustls`/`ring` agent: fixed base, paths only, redirects off, no proxy, generic `User-Agent`, bounded bodies (64 KiB), HTTPS only (loopback exception for tests), user CA added to the root store for this client only. Tests against the fake server: `rmfakecloud-upload: One server only` (a `302` to a second listener that must see nothing), `Plain HTTP`, `Own CA`, `Unknown CA`.
- [ ] 1.2 The device API calls: pairing, user token, upload v2 with v1 fallback, with the status and answer mapped into the app's own error enum (fixed texts only). Fake server tests: `Successful upload` (bytes, path and headers checked exactly), `Token expired early` (one retry), `Server down`, `Server hangs` (60 s total timeout made short by a test setting), `Device token revoked`, `Hostile answers` (oversized, truncated, wrong-typed JSON, invalid UTF-8, redirect: no panic, no server text shown).
- [ ] 1.3 Token and CA files (`rmfakecloud/store.rs`): mode 0600 by temp file + `fsync` + rename, strict parse, size and charset limits, fix of wider modes, deletion of damaged files, `Forget`. Tests: `Owner-only file`, `Wider mode is repaired`, `Damaged file` (truncated, wrong type, oversized), `Forget the server`, and the canary test `Canary token` over the failing requests of 1.2 (stderr, texts, the whole data directory).
- [ ] 1.4 A test that proves `No connection unless the user turned the upload on`: `Never set up` and `Upload switched off` run the controller with a listener that fails on any accept and a fake resolver that fails on any lookup, play, export with and without the toggle, and close.

## 2. Setup from a second device

- [ ] 2.1 The setup screen state and the listener (reuse the listener, nonce and QR code of `lichess-play`: its tasks for decision 6 and 8; if it has not merged, stop and say so): the page, the strict form parser (address shape, code charset and length, PEM with only `CERTIFICATE` blocks, ≤ 8, ≤ 32 KiB form), the pairing via the client of 1.2. Tests with a plain `TcpStream` as the phone: `Successful pairing`, `Code not accepted`, `Bad form input`, `No Wi-Fi`, `The setup is left`.
- [ ] 2.2 QML `ExportSetupScreen.qml` (QR drawn as in `lichess-play`, address text, states, `Back`) at 1404×1872; texts exactly as in the specs.

## 3. Upload in the export screen

- [ ] 3.1 The `Also send to my server` toggle (per export), `Switch off`, `Forget server`, `Set up server`, `Send again`; the worker thread for the upload with the controller polling its channel; `Sending…` state; results as in the spec. Tests: `The game goes on while sending` (a fake server that stalls 30 s while the fake engine replies; the reply is saved at once), `Send again` (the same file, no new export), `Closed or asleep while sending` (kill during the upload: the file and the save are intact), `Only PDF files are sent`.
- [ ] 3.2 QML for the toggle line and the new buttons; the result area shows every failure text of the spec; layout at 1404×1872 with the longest text.

## 4. Documentation and rules

- [ ] 4.1 `README.md` (changed only here, because it describes only what is built): describe the upload and its setup; change `Everything the app needs is in the folder: no network at runtime.` to say `…except the optional upload of an export to your own rmfakecloud server`; add the token files to the data-folder description. `AGENTS.md` is not changed (its rmfakecloud exception is already there).
- [ ] 4.2 `THIRD_PARTY.md` (written by `scripts/package.sh`): note that rmfakecloud's API is used as described, none of its code (AGPL-3.0).
- [ ] 4.3 `make check` passes with no warning, and `make package` builds both folders (the network crates build for both CPUs).

## 5. Manual checks

- [ ] 5.1 Manual: pairing with the board member's own rmfakecloud server (public CA, then own CA with the CA file), upload with the toggle on and off, the document appears in the library after sync (time noted), `Send again` after switching Wi-Fi off and on, `Forget server`, and a revoked device in the server's web page gives the re-pair text.
- [ ] 5.2 Manual: with the upload off and with no setup, check the router or the server log: Paperchess opens no connection to the server during a game and an export.
- [ ] 5.3 Manual: sleep the tablet and close the app during an upload; the game and the local file are intact at the next start.
- [ ] 5.4 Manual: touch targets on the setup screen and the toggle line with a finger (≥ 140 px), the QR code scans from a phone, the setup form works on a phone and on a computer.
