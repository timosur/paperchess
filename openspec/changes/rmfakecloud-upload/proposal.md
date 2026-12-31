# Proposal

## Why

The archived `pdf-export` writes a PDF of a game, a position or a puzzle into the app's own `export/` folder, and the user reads it by the USB web interface or a computer. Users who run their own rmfakecloud server could get the same PDF into their reMarkable library by the tablet's normal sync, with one more opt-in step. Research (tasks PAPER-20 and PAPER-26) found that this needs only the device API of rmfakecloud, not a write into the library folder of xochitl. The board member split this off `pdf-export` (2026-12-31) so that the offline export could ship first.

## What Changes

- **Optional upload** (new capability `rmfakecloud-upload`, opt-in): the user can pair Paperchess with their own rmfakecloud server as its own device, from a second device (phone or computer), and switch `Send to my server` on. After that, an export also uploads the PDF to that server; the tablet then receives it through its normal sync, at the top level of the library. Server address, pairing code and an optional CA file are entered on the second device; nothing is typed on the tablet. Tokens are kept in owner-only files and never logged. No connection is opened unless the user turned the upload on and exports.
- **The export screen** (from `pdf-export`) gets the toggle line `Also send to my server`, `Set up server`, `Switch off`, `Forget server` and `Send again`, and a new screen `exportSetup` shows the QR code and the address of the setup page.

Out of scope, deliberately:

- **Any write into `/home/root/.local/share/remarkable/xochitl/`** (rejected by the board member): no metadata files, no folder entries, no restart of xochitl.
- Choosing a folder on the server (needs the account's e-mail and password and the web UI API; see `design.md` decision 2: later, if wanted), uploading to the real reMarkable cloud or any other service, upload to the USB web interface at `10.11.99.1`, reading xochitl's own tokens.
- The export itself, the PDF and the PGN: they are the archived `pdf-export`.
- Changing `AGENTS.md`: its rmfakecloud exception is already there (#15).

Works offline? **Yes, until the user sets up the upload.** The export needs no network; only the opt-in upload uses the network, and only to the server the user configured.

## Capabilities

### New Capabilities

- `rmfakecloud-upload`: the opt-in upload to the user's own rmfakecloud server: pairing, tokens, TLS, the upload, failures, and the guarantee of no connection otherwise.

### Modified Capabilities

None as deltas: the changes to the export screen are inside the new capability's scenarios, because `pdf-export` is archived into `openspec/specs/export/` only when its PR merges.

## Impact

- New backend module `backend/src/rmfakecloud/` (client, pairing, token files); `texts.rs` and `Texts.js` gain the texts; the controller gains the screen `exportSetup` and the upload state of the screen `export`; new QML `ExportSetupScreen.qml`; `ExportScreen.qml` gains the toggle line and buttons.
- Dependencies: **none new.** The upload reuses the network layer of `lichess-play` (`ureq` 3 + `rustls`/`ring`, listener, QR code), so this change **needs `lichess-play` merged first** and builds on the archived `pdf-export`. The user's CA is added to rustls's root store, no new crate.
- `README.md` changes with the code (`tasks.md` 6.1); `AGENTS.md` does not change.

## Open questions

Each has a recommendation; none blocks the work.

1. **Folders on the server.** Recommended: not now. The device API puts documents at the top level only; folders need e-mail and password at rest and a daily re-login. The user moves the document on the tablet, and the move syncs back. Revisit when the board member says it is a hard requirement.
2. **Plain HTTP on a LAN.** Recommended: refuse (tokens would travel in the clear); HTTPS with a public CA or the user's own CA file only. The board member's own server runs HTTPS with a public certificate, so no CA file is needed there. If a server is HTTP-only, a separate explicit opt-in with a warning can follow.
3. **Does the notification make the document appear at once?** Depends on firmware and server version (unverified); `Manual:` check 0.1. The fallback is the tablet's own sync.
4. **Which rmfakecloud version and `deviceDesc`** the server accepts for a third device (unverified; verified first in section 0).
