## ADDED Requirements

### Requirement: No connection unless the user turned the upload on

The app SHALL open no connection, make no name lookup and run no thread of the rmfakecloud client unless the user paired a server, the upload is switched on, and the user exports with `Also send to my server: Yes`, or taps `Send again`, or runs the setup. Network access SHALL only go to the one configured server.

#### Scenario: Never set up

- **WHEN** the app is started, a game is played, exported and closed without any setup
- **THEN** no connection is attempted (a test listener that fails on any accept sees none)

#### Scenario: Upload switched off

- **WHEN** the server is paired but `Switch off` was chosen
- **THEN** an export writes the local file only, and no connection is attempted

#### Scenario: One server only

- **WHEN** the server answers an upload with a redirect to another address
- **THEN** the redirect is not followed, the other address receives no request, and the error text of a refused file is shown

### Requirement: The server is set up from a second device

Setup SHALL need no keyboard on the tablet. The setup screen SHALL show a QR code and the address of a page the tablet serves only while the screen is open, asking for the server address (`https://host[:port]`), the one-time pairing code and an optional CA certificate. The tablet SHALL pair itself as its own device and store its device token. No password SHALL be asked for. The listener SHALL follow the nonce and size rules of `lichess-play`'s sign-in listener.

#### Scenario: Successful pairing

- **WHEN** the user submits a valid address and a valid code from a phone
- **THEN** the tablet shows `Paired with <host>. Files you export can now be sent there.`, the upload is on, and the token file exists

#### Scenario: Code not accepted

- **WHEN** the server answers the pairing with an error
- **THEN** the tablet shows `The server did not accept the pairing code. Make a new one in the web page of your server.` and no token file is written

#### Scenario: Bad form input

- **WHEN** the form is oversized, has an address with `http://`, a path, user info or a query, or a CA text with anything but certificates
- **THEN** it is refused with the reason on the phone page, no connection is made to the address, and the tablet's state is unchanged

#### Scenario: No Wi-Fi

- **WHEN** the setup screen opens and the tablet has no network address
- **THEN** it shows `No Wi-Fi: the tablet has no address to show. Connect to Wi-Fi first.` and opens no listener

#### Scenario: The setup is left

- **WHEN** the user taps `Back` or the app is closed during setup
- **THEN** the listener is closed and nothing is stored

### Requirement: Tokens and the CA file are stored privately and never shown

The device token, device id and server address SHALL be stored in `rmfakecloud.json`, and an optional CA in `rmfakecloud-ca.pem`, in the data directory with mode 0600, written by temporary file, `fsync` and rename. The user token SHALL stay in memory. No token SHALL appear in a log, notice, error text, saved game or export. A damaged file SHALL count as not set up, without a panic.

#### Scenario: Owner-only file

- **WHEN** the pairing succeeded
- **THEN** `rmfakecloud.json` has mode 0600 and no other file in the data directory contains the token

#### Scenario: Wider mode is repaired

- **WHEN** the file is found with group or other bits at start
- **THEN** its mode is set to 0600 and the app goes on

#### Scenario: Damaged file

- **WHEN** the token file is truncated, has a wrong type, or exceeds 8 KiB
- **THEN** the app treats the server as not set up, deletes the file, shows `The server setup was damaged. Set up the server again.` on the export screen, and does not panic

#### Scenario: Canary token

- **WHEN** a canary token passes through pairing and uploads that fail with 401, 413, 500, a dropped connection and bad JSON
- **THEN** the canary appears nowhere on stderr, in any text of the app or in any file of the data directory except the token file

#### Scenario: Forget the server

- **WHEN** the user taps `Forget server`
- **THEN** both files are gone, the upload is off, and the text `Forgotten on this tablet. To remove the device from your server, delete it in its web page.` is shown

### Requirement: Only HTTPS is used, with the user's CA if given

The client SHALL use HTTPS only (plain HTTP only to `127.0.0.1` in tests), with the bundled roots plus the user's CA certificates for this client only, no proxy and no redirects, and a fixed generic `User-Agent`. A certificate error SHALL be reported as `The server's certificate is not trusted. Add your server's CA certificate in the setup.`

#### Scenario: Own CA

- **WHEN** the server uses a certificate from a CA given in the setup
- **THEN** the pairing and upload succeed

#### Scenario: Unknown CA

- **WHEN** the server uses a CA the app does not know
- **THEN** the certificate text is shown and nothing is sent after the handshake fails

#### Scenario: Plain HTTP

- **WHEN** the user submits `http://192.168.1.5:3000` as the address
- **THEN** it is refused as in `Bad form input`

### Requirement: An export is uploaded after it is saved

When the upload is on and the user exports with `Also send to my server: Yes`, the app SHALL write the local file first, then send the PDF (and only a PDF) with `POST /doc/v2/files`, falling back to `/doc/v1/files` on a `404`, using a user token fetched with the device token. One request at a time, connect timeout 10 s, total 60 s, off the controller loop. It SHALL show `Sending…`, then `Sent to your server. It appears in your library after the tablet syncs.`

#### Scenario: Successful upload

- **WHEN** the fake server accepts the pairing and the upload
- **THEN** it receives one request with the right path, headers (`Authorization: Bearer`, `Rm-Meta`, `Content-Type: application/pdf`) and exactly the bytes of the local file, and the success text is shown

#### Scenario: The game goes on while sending

- **WHEN** the upload takes 30 s while Stockfish replies
- **THEN** the reply is played and saved at once and the export screen shows `Sending…` until the end

#### Scenario: Token expired early

- **WHEN** the upload answers 401 once with a fresh-looking token
- **THEN** one new user token is fetched and the upload is retried once

#### Scenario: Send again

- **WHEN** an upload failed and the user taps `Send again`
- **THEN** the same local file is sent again and no new export file is written

### Requirement: Upload failures keep the local file and say so

Every failure SHALL leave the local export in place and show one fixed text, with `Send again` where it can help. Text from the server SHALL never be shown. The texts are in the scenarios below.

#### Scenario: Server down

- **WHEN** no server listens at the address
- **THEN** the file is saved and the text `Saved on the tablet. Your server could not be reached.` is shown

#### Scenario: Server hangs

- **WHEN** the server accepts the connection and never answers
- **THEN** after at most 60 s the text `Saved on the tablet. Your server did not answer in time.` is shown

#### Scenario: Device token revoked

- **WHEN** the server answers 401 to getting a user token
- **THEN** `Your server no longer accepts this tablet. Set up the server again.` is shown with `Set up server`, the file is kept, and the token file stays until the user sets up again or forgets the server

#### Scenario: Hostile answers

- **WHEN** the server answers with an oversized body, truncated or wrong-typed JSON, a `Location` redirect, or invalid UTF-8
- **THEN** the app does not panic, shows `Saved on the tablet. Your server refused the file (error <status>).` with no server text, and the next export still works

#### Scenario: Closed or asleep while sending

- **WHEN** the app is closed or the tablet sleeps during an upload
- **THEN** the local file and the saved game are intact, and the upload simply did not happen (the user taps `Send again` next time)
