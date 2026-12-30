# Spec Delta

## Purpose

Signing in to Lichess from a phone or computer with OAuth2 PKCE, keeping the token safe, and
signing out. Until the user starts it, nothing here runs.

## ADDED Requirements

### Requirement: Nothing connects before the user asks for sign-in

The app SHALL open no network connection, resolve no name and listen on no port until the user
taps `Sign in to Lichess` or a stored token and a stored Lichess marker exist at start.

#### Scenario: Offline start without a token

- **WHEN** the app starts with no token file and no `lichess.json`
- **THEN** no thread for the network exists, no socket is opened and the start menu
  is shown

#### Scenario: The menu alone opens nothing

- **WHEN** the user opens the Lichess menu while signed out
- **THEN** the menu shows `Sign in to play on Lichess. Offline play does not need an account.`
  and still no connection or listener exists

### Requirement: Sign-in shows a short address and a QR code

On `Sign in to Lichess` the backend SHALL start a listener on `0.0.0.0` and an OS-chosen port and show the address `http://<LAN IP>:<port>/s/<nonce>` as a QR code (always version 4, 33×33 modules) and as text (the Wi-Fi address only: sign-in does not use the USB cable), three steps and a note about Lichess's security warning, with the status `Waiting for you…`. The nonce SHALL be 128 random bits.

#### Scenario: The sign-in screen

- **WHEN** the user taps `Sign in to Lichess` with Wi-Fi up
- **THEN** the screen shows `Sign in to Lichess`, `1. On your phone or computer, scan the code or open the address.`,
  `2. Log in to Lichess and tap Authorize.`, `3. Come back to this screen.`, a QR code (33×33 modules) of the Wi-Fi
  address, both addresses as text, the status `Waiting for you…` and a `Cancel` button

#### Scenario: The tablet has no network address

- **WHEN** the user taps `Sign in to Lichess` and the tablet has no default route
- **THEN** the status is `The tablet has no network address. Connect it to Wi-Fi and try again.`
  and no listener is left open

#### Scenario: The listener cannot start

- **WHEN** binding the listener fails
- **THEN** the status is `Sign-in could not start on this tablet.` and the user can tap `Try again`

### Requirement: The short address redirects to the Lichess authorize page

`GET /s/<nonce>` SHALL answer `302` to `https://lichess.org/oauth` with `response_type=code`,
`client_id=paperchess`, `redirect_uri=http://<IP>:<port>/callback` where `<IP>` is the local address of
the accepted connection, `code_challenge_method=S256`, `code_challenge=base64url(SHA-256(verifier))`,
`scope=board:play puzzle:read` and the session's `state`. The code verifier SHALL be 64 random
bytes (base64url) and never leave the tablet's memory.

#### Scenario: A phone on Wi-Fi

- **WHEN** a browser requests `/s/<nonce>` through the tablet's Wi-Fi address
- **THEN** the `Location` contains `redirect_uri=http%3A%2F%2F<wifi-ip>%3A<port>%2Fcallback`, the
  S256 challenge and exactly the scopes `board:play puzzle:read`, and the status becomes
  `Log in on Lichess, then tap Authorize.`

#### Scenario: A request on another local address

- **WHEN** a browser requests `/s/<nonce>` through another address of the tablet than the first one
- **THEN** the redirect URI uses the address that request arrived on and the rest works the same

#### Scenario: Two addresses, one callback

- **WHEN** a browser requests `/s/<nonce>` through one local address, then through the Wi-Fi address, and the callback arrives through the Wi-Fi address
- **THEN** the pinned redirect URI is the Wi-Fi one, the callback is accepted, and the token request carries exactly that `redirect_uri`

#### Scenario: A callback on another address

- **WHEN** `/s/<nonce>` was requested through the Wi-Fi address and a callback with the right state arrives through another local address
- **THEN** it gets `400`, the session stays open and the status does not change

#### Scenario: Wrong nonce

- **WHEN** a request for `/s/<other>` arrives
- **THEN** it gets `404`, nothing about the session is revealed, and the session stays open

### Requirement: The listener accepts only the valid callback and then closes

The listener SHALL accept only `GET /s/<nonce>` and `GET /callback`, pin the address of the latest `/s/` request and accept a callback only on it, check `state` in constant time, serve at most 4 connections at a time (evicting the oldest that has not sent a request line), enforce size, deadline and character-set limits, close after the first valid callback, on `Cancel`, after 5 minutes and on exit, and log nothing from a request.

#### Scenario: The callback closes the listener

- **WHEN** a browser requests `/callback?code=abc&state=<state>` with the right state
- **THEN** it gets the page `Paperchess is signed in. You can close this page.`, the status becomes
  `Signing in…` and the port no longer accepts connections

#### Scenario: Slow clients do not block the callback

- **WHEN** five connections stay silent and then a valid callback arrives
- **THEN** at most 4 connections are served at once, the oldest silent one is evicted for the new one, and the callback is accepted within 1 s

#### Scenario: Wrong state is ignored

- **WHEN** `/callback?code=abc&state=wrong` arrives
- **THEN** it gets `400`, the session stays open and the status does not change

#### Scenario: Junk requests

- **WHEN** a client sends a `POST`, a path other than the two, a request line of 4 KiB, a header
  block of 16 KiB, or stays silent for 3 s
- **THEN** it gets `405`, `404`, `414`, `431` or is dropped after 2 s, and the real callback is still
  accepted afterwards

#### Scenario: The user cancels on Lichess

- **WHEN** the callback is `/callback?error=access_denied&state=<state>`
- **THEN** the listener closes and the status is `Sign-in was cancelled on Lichess.` with a `Try again` button

#### Scenario: Another error from Lichess

- **WHEN** the callback is `/callback?error=server_error&state=<state>`
- **THEN** the listener closes and the status is `Lichess refused the sign-in. Start again.` with a `Try again` button, and the error text is not shown or logged

#### Scenario: The session times out

- **WHEN** 5 minutes pass without a valid callback
- **THEN** the listener closes and the status is `Sign-in timed out. Start again.`

#### Scenario: Cancel

- **WHEN** the user taps `Cancel` on the sign-in screen
- **THEN** the listener closes, the menu is shown and no token file exists

#### Scenario: The phone is not on the same network

- **WHEN** 60 s pass and no request has reached the listener
- **THEN** the screen adds `Nothing has reached the tablet yet. Your phone must be on the same Wi-Fi as the tablet.`
  and the session stays open until its 5 minutes end or the user taps `Cancel`

### Requirement: The code is exchanged for a token and the token is stored safely

After a valid callback the backend SHALL `POST /api/token` with `grant_type=authorization_code`,
`code`, `code_verifier`, the exact `redirect_uri` and `client_id`. A token SHALL match
`^[A-Za-z0-9_]{1,1024}$` and `token_type` `Bearer`. The token SHALL be written to `lichess-token`
in the data directory with mode `0600` through a temporary file, `fsync` and rename, never
into the saved-game files, never into a log or an error text.

#### Scenario: Successful sign-in

- **WHEN** the exchange succeeds and `GET /api/account` returns the user name `Alice`
- **THEN** the token file exists with mode `0600` and the menu shows `Signed in as Alice`, with
  `Play a game`, `Puzzles`, `Sign out` and `Back to menu`

#### Scenario: The exchange fails

- **WHEN** Lichess answers the token request with `400`, or the connection fails
- **THEN** no token file is written and the status is `Lichess refused the sign-in. Start again.`
  (`400`) or `Could not reach Lichess. Check the Wi-Fi and try again.` (no connection)

#### Scenario: The name cannot be fetched

- **WHEN** the token exchange succeeds and `GET /api/account` fails
- **THEN** the token file is written, the menu shows `Signed in.` without a name, and the name is fetched the next time the menu opens

#### Scenario: PKCE is verified by the fake server

- **WHEN** the token request carries a verifier whose SHA-256 does not match the challenge of the
  authorize request
- **THEN** the fake server refuses it, which the test uses to prove that the app sends the
  verifier of the same session

#### Scenario: The token never leaks

- **WHEN** the backend runs with the token `lip_CANARY123` through a 401, a 429, a 500, a dropped
  connection and bad JSON
- **THEN** its standard error and every file in the data directory except `lichess-token`
  do not contain `lip_CANARY123`, the `code` or the `verifier`

#### Scenario: A token file with wide permissions

- **WHEN** the token file has mode `0644` at start
- **THEN** it is set to `0600` and the user is signed in

#### Scenario: A damaged token file

- **WHEN** the token file is truncated, not JSON, over 4 KiB or holds a token with a forbidden character
- **THEN** it is deleted and the menu shows the signed-out state

### Requirement: An expired or revoked token asks for a new sign-in

A `401` from any request, or an `expires` in the past at start, SHALL stop all streams and
show `Your Lichess sign-in is no longer valid.` with `Sign in again`. The token file and a running
game's marker SHALL stay until the user signs in again or out.

#### Scenario: The token is revoked during a game

- **WHEN** a Lichess game is open and the game stream or a move request answers `401`
- **THEN** the status is `Your Lichess sign-in is no longer valid.`, `Sign in again` is shown, the game
  marker stays, and after a new sign-in the same game is continued

#### Scenario: The token expired

- **WHEN** the token file's `expires` lies in the past at start
- **THEN** the same text is shown without any request being sent

### Requirement: Sign-out revokes the token where possible

`Sign out` SHALL be unavailable while a game, a seek or a puzzle is open. It SHALL send `DELETE
/api/token`, delete the token file whether or not the request worked, and leave no stream or thread
running.

#### Scenario: Sign-out with a connection

- **WHEN** the user taps `Sign out` and Lichess answers `204`
- **THEN** the token file is gone, the menu shows `Signed out.` and `Sign in to Lichess`, and the
  fake server saw `DELETE /api/token` with the old token

#### Scenario: Sign-out without a connection

- **WHEN** the revoke request fails
- **THEN** the token file is still deleted and the menu shows
  `Signed out on this tablet. Lichess could not be reached to revoke the token: revoke it at lichess.org/account/oauth/token.`

#### Scenario: Sign-out with a token file that cannot be deleted

- **WHEN** the token file cannot be deleted
- **THEN** no `DELETE /api/token` is sent, the account stays signed in and the menu shows
  `Could not sign out. Try again.`

#### Scenario: Sign-out during a game

- **WHEN** a game is open
- **THEN** `Sign out` is not shown on the game screen and the command is refused

### Requirement: Sign-in needs a second device and has no fallback

Sign-in SHALL need a phone or computer on the same Wi-Fi as the tablet. The app SHALL NOT offer typing a token or any other fallback.

#### Scenario: No second device can reach the tablet

- **WHEN** the user has no device that can open the address
- **THEN** the sign-in screen stays as it is until the 5 minutes end (`Sign-in timed out. Start again.`) or the user taps `Cancel`, and offline play is not affected

#### Scenario: A locked-out user with no second device

- **WHEN** a Lichess game's marker exists, the token is no longer valid and no second device is at hand
- **THEN** the user can tap `Cancel` on the sign-in screen and the game screen stays; offline play is free again when the lock limit of `saved-game` has passed
