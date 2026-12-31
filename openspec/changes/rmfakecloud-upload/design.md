# Design

## Context

This change builds on the archived `pdf-export` (the export screen, `backend/src/export/`, the file names and the folder `export/`) and on `lichess-play` (the network stack: `ureq` 3 + `rustls`/`ring`, the setup listener and the QR code). Neither is changed here except where the specs say.

Facts from research (artifacts `rmfakecloud-export-findings.md` of PAPER-26 and `pdf-export-findings.md` of PAPER-20, read as data and re-checked against the repository, not against a running server): rmfakecloud (AGPL-3.0; its API is described here, none of its code is used) has a device API (`POST /token/json/2/device/new` with a one-time code, `POST /token/json/2/user/new` for a 3-hour user token, `POST /doc/v2/files` with header `Rm-Meta` and the PDF as body, top level only) and a web UI API with e-mail and password (folders). The tablet keeps a websocket open and is notified of an upload. **All of this is unverified on the user's server and tablet; section 0 of `tasks.md` checks it first.** The library entry takes its name from the `file_name` of the upload, which is the file name of the export without `.pdf` (unverified; `Manual:` 0.2).

## Goals / Non-Goals

**Goals:** an opt-in upload of an exported PDF to the user's own rmfakecloud server that never endangers the local file or the game; setup by touch and a second device.

**Non-Goals:** see `proposal.md` (no write into xochitl, no folders now, no other servers).

## Decisions

### 1. rmfakecloud setup (touch only, second device)

Reuses decision 6 of `lichess-play` (a listener the tablet opens only while the setup screen is open, a QR code with a short URL containing a one-time nonce, `qrcodegen`) and its rules (nonce, bounded request size, closes at once when done or when the screen closes). The tablet has no keyboard at any step.

1. `Export` → `Set up server` → the setup screen shows a QR code and the address `http://<tablet-ip>:<port>/s/<nonce>` and the text `Open this page on your phone or computer in the same Wi-Fi.` (a plain-HTTP page on the LAN: it carries the server address, the one-time pairing code and a public CA certificate; **no password or token ever goes through it**).
2. On the second device a form (served by the tablet, no external resources) has: `Server address` (`https://…`), `Pairing code` (the 8-character one-time code that the user's rmfakecloud web UI shows under "Add device"), and an optional `CA certificate (PEM)` text area. The page says what each is.
3. The tablet receives the form (size ≤ 32 KiB, strict parse, address must be `https://host[:port]` with no path, user info or query), connects to that address **once**, and runs the pairing: `POST /token/json/2/device/new` with `{code, deviceDesc, deviceID}` (the `deviceID` a random UUID from `/dev/urandom`; `deviceDesc` the fixed string decided by the verification in section 0, `desktop-linux`-style values are unverified) → device token; then `POST /token/json/2/user/new` with it once, to prove it works. Both succeed → the files are written (decision 3), the upload is switched on, and the screen says `Paired with <host>. Files you export can now be sent there.` A wrong or used code: `The server did not accept the pairing code. Make a new one in the web page of your server.`
4. `Switch off` (a button on the export screen when set up) sets `Also send to my server` off for good without forgetting the pairing; `Forget server` deletes the token and CA files and tells the user `Forgotten on this tablet. To remove the device from your server, delete it in its web page.` (a tablet cannot revoke the device token: the API has no such call in what was read, unverified).

The listener is open only while the setup screen is shown and not while a Lichess game is running. If the listener cannot start (no network address): `No Wi-Fi: the tablet has no address to show. Connect to Wi-Fi first.` and no connection is made.

### 2. Folders: later, not now (recommendation)

The device API cannot name a folder. Folders need the account's e-mail and password and a 24-hour web UI login (separate JWT, separate API). That means a password at rest on the tablet, a daily re-login and a second set of failure modes, for something the user does with one drag on the tablet. This change builds the device API path only. If folders become a requirement, a follow-up adds a second mode (credentials, folder list, `parent` field of `POST /ui/api/documents/upload`), and does not mix the two.

### 3. Tokens, files and TLS

- **Files** in the data directory, created with mode `0600` as temp file, `fsync`, rename (exactly decision 7 of `lichess-play`; the same helper): `rmfakecloud.json` = `{"version":1,"server":"https://host:port","deviceId":"…","deviceToken":"…"}`, size ≤ 8 KiB, strict parse, token charset `[A-Za-z0-9._-]`, ≤ 4 KiB; an optional `rmfakecloud-ca.pem` (≤ 64 KiB, ≤ 8 certificates, only `CERTIFICATE` blocks). Mode bits wider than `0600` are fixed at load; a damaged file counts as "not set up" and is deleted, with a notice on the export screen. The files are not part of the saved game and the save code never reads them. The **user token** (3 hours) lives in memory only and is fetched when needed.
- **Never logged.** Token types with `Debug` printing `Token(…)` and no `Display`; errors are the app's own enum with fixed texts, never the library's text (it can contain a URL) and never the server's text. A test with a canary token fails the build if the canary appears on stderr, in the notice, in an error text or in any file of the data directory except the token file.
- **TLS:** HTTPS only, `ureq` 3 + `rustls`/`ring` with bundled roots (decision 2 of `lichess-play`). A user CA file is added to the `RootCertStore` **in addition to** the bundled roots, for the rmfakecloud client only (the Lichess client never sees it). A certificate error is told as: `The server's certificate is not trusted. Add your server's CA certificate in the setup.` and a date error as `The tablet's date or time looks wrong.` Plain HTTP is refused except `127.0.0.1` in tests. The tablet's own system store is not used (unverified there, and would add a dependency).
- **One base, no redirects:** the client is built for the one stored server; its functions take paths, never URLs; redirects are off (a `3xx` is an error and its `Location` is not followed or logged); no proxy; a generic `User-Agent: Paperchess/<version>`. Name resolution and static linking follow `lichess-play`'s task 1.2 (its resolver finding for armv7 is recorded there; aarch64 is unverified).

### 4. The upload

Only after the PDF is written and only if upload is on **and** the user tapped an export button of this session with `Also send to my server: Yes`:

1. A worker thread (the controller loop does not block; the export screen shows `Sending…`) gets a user token with `POST /token/json/2/user/new` (device token as bearer) unless it holds one younger than 2 h.
2. `POST /doc/v2/files` with `Rm-Meta: base64({"file_name":"<stem>"})`, `Content-Type: application/pdf`, the PDF bytes as body (≤ 2 MiB). A `2xx` is success; the body is not used. The older `POST /doc/v1/files` is the fallback if v2 answers `404` (unverified which one the user's version has: section 0).
3. Timeouts: connect 10 s, whole request 60 s. At most one request at a time, no retry loop: a failure is shown and the user taps `Send again`.
4. **Failure handling, each with a fixed text**; the local file is always already saved and the text says so:
   - no route, DNS or connect failure, or Wi-Fi off: `Saved on the tablet. Your server could not be reached.`
   - timeout: `Saved on the tablet. Your server did not answer in time.`
   - TLS error: the certificate text of decision 3.
   - `401` on `user/new` (device token revoked or server reset): `Your server no longer accepts this tablet. Set up the server again.` and a button `Set up server`; the files are kept until the user sets up again or forgets (a single-use code cannot be reused automatically). A `401` on the upload only (user token expired early): one new `user/new`, one retry of the upload, then as above.
   - `409`, `413`, `4xx`, `5xx`, malformed answer, redirect: `Saved on the tablet. Your server refused the file (error <status>).` (the number is the only part of the answer shown).
5. A successful upload shows the success text; the export screen's `Send again` button appears after any failure and re-sends the same file (not a new export).
6. Notification: the server notifies the tablet's websocket; whether the document appears at once or at the next sync is unverified (open question 6). Paperchess says `It appears in your library after the tablet syncs.` and promises no timing.

**No connection otherwise:** with the upload off, never set up, or on a screen other than export or setup, no socket to the server is opened, no DNS lookup is made, no thread of the client exists. A test with a listener that fails on any accept proves it: starting the app, playing, exporting with upload off, and shutting down make no connection.

### 5. Untrusted input

Everything from the server is untrusted: status lines, headers, bodies (bounded to 64 KiB read, then dropped), JSON (strict, types checked, unknown fields ignored), token strings (charset and length), certificates. The 409 and error bodies are not shown. No `unwrap` or index on a server value; a malformed answer is `refused`. Fuzz-style tests feed truncated, oversized and wrong-type answers from a fake server. The pairing form from the second device is untrusted too (size, charset, URL shape).

### 6. Rules and `README.md`

The rules in `AGENTS.md` already allow this upload (the offline rule has its one exception for an upload to the user's own rmfakecloud server, the token rule covers the rmfakecloud tokens, and the untrusted list names the server's responses); this change does not touch `AGENTS.md`.

`README.md` describes only what is built, so it changes with the code: the install section's `Everything the app needs is in the folder: no network at runtime.` gets `, except the optional upload of an export to your own rmfakecloud server`, and the upload and its setup are described. `THIRD_PARTY.md` (written by `scripts/package.sh`) notes that rmfakecloud's API is used as described, none of its code (AGPL-3.0). `packaging` needs no change (installing needs no network).

## Risks / Trade-offs

- A second network client in the app widens the attack surface: bounded by one stored host, no redirects, opt-in, and the setup listener being open only on its screen.
- The pairing form travels over plain HTTP on the LAN: a person on the same Wi-Fi who sees the page address can use the one-time nonce before the user does, or read the code; the code is single-use and short-lived, and the result is a pairing to the user's own server, so the worst case is a hijacked pairing, not a leaked credential. Same model as `lichess-play`'s listener.
- rmfakecloud's device API is not documented as a stable interface (it is whatever xochitl uses); a server update can break it. The failure texts above cover it and the local file is never lost.
- Tokens of a paired device have no expiry; `Forget server` removes them from the tablet only.

## Migration

None: new files in the data directory; no existing file changes.
