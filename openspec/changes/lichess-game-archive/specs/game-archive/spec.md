## ADDED Requirements

### Requirement: A finished Lichess game is kept like any other

A Lichess game that ends with at least two plies SHALL be written to `games/<id>.json` atomically, from the moves the app holds and with no request, before the lock marker is deleted. The file SHALL be version 2, `source` `lichess`, with a `lichess` object (design D3); `<id>` SHALL derive from the Lichess game id.

#### Scenario: A finished game appears in Recent games

- **WHEN** a Lichess game with 31 plies ends by checkmate and the user taps `Done`, then `Recent games`
- **THEN** `games/<id>.json` exists, the first row reads `You won — checkmate` and `Lichess · Bob (1832) · Rapid 10+5 · You played White · 16 moves · 1 Jan`, and no request was made except the game's own

> After `menu-navigation`: the user leaves with `Back` instead of `Done`, and reaches `Recent games` through the `Games` group.

#### Scenario: The game ended while the app was closed

- **WHEN** the app starts with a game marker, the game is found again and its `status` is `resign`
- **THEN** the result is shown, the entry is written once, the marker is deleted and the list holds the game

#### Scenario: The app is killed between the end and the marker

- **WHEN** the backend is killed after the entry was written and before the marker was deleted, and started again
- **THEN** the game is found again as ended, the entry is written a second time with the same file, and one entry exists

#### Scenario: Castling in either notation

- **WHEN** the stream's moves hold `e1h1` in one test and `e1g1` in another
- **THEN** both entries hold `e1g1` and are equal

#### Scenario: An aborted game is not stored

- **WHEN** the game ends with `aborted` or `noStart`, or with one ply
- **THEN** no file is written, `Recent games` is unchanged and no notice about the archive is shown

#### Scenario: Every status is stored with a reason

- **WHEN** a test ends a game with each status `mate`, `resign`, `stalemate`, `draw`, `insufficientMaterialClaim`, `outoftime`, `timeout`, `cheat`, `unknownFinish`, `variantEnd` and an unknown word, each with both winners and with none
- **THEN** each entry is written and read back with the reason `checkmate`, `resigned`, `stalemate`, `drawn`, `insufficient`, `time`, `abandoned`, `other`, `other`, `other` and `other` respectively, none panics, and a missing winner for a decisive status gives `Draw` or the result of the position

#### Scenario: The write fails

- **WHEN** the disk is full as the game ends
- **THEN** the result is shown, the marker is still deleted, the notice reads `The game could not be added to Recent games.`, `Done` tries the write once more, and the offline saved game is unchanged

> After `menu-navigation`: the retry happens when the user taps `Back` instead of `Done`.

#### Scenario: The same game twice

- **WHEN** the same Lichess game is written again
- **THEN** one entry exists with the same file name

#### Scenario: The offline save is untouched

- **WHEN** a Lichess game ends while an offline game is saved
- **THEN** `save.json` is byte for byte the same

### Requirement: A Lichess entry is read strictly and old files are unaffected

A version-2 entry SHALL be loaded only if its shape, its opponent name, its ratings, its game id and its time control are within the limits of design D5, and it meets every rule of a version-1 file. Any other file SHALL be skipped like a damaged one, never deleted, never a panic. Version-1 files SHALL be read as before and SHALL NOT be rewritten.

#### Scenario: Hostile names and ratings

- **WHEN** `games/` holds files whose opponent is `<script>`, `Bob"\n`, a 200-character name, an empty name or a name with a control character, or whose rating is `-1`, `99999`, `1e3`, `"1800"` or `null` for a required field
- **THEN** those files are skipped and valid games are listed, none is deleted, the app does not crash, and a rating of `null` for an optional field is read as no rating

#### Scenario: Wrong shape for the version

- **WHEN** a file has version 1 with `source` `lichess`, version 2 with `source` `stockfish`, version 2 with a `strength`, version 3, or an unknown field in `lichess`
- **THEN** it is skipped

#### Scenario: Illegal moves and a false result

- **WHEN** a version-2 file has an illegal move, or says `checkmate` for a position that is no checkmate
- **THEN** it is skipped like a damaged file

#### Scenario: A huge file

- **WHEN** a version-2 file is 1 MiB, or holds 1001 plies
- **THEN** it is skipped

#### Scenario: An old archive file

- **WHEN** `games/` holds version-1 files written before this change
- **THEN** they are listed and opened as before, with `Stockfish · 1800` in the row, and the files are byte for byte unchanged after the app ran

#### Scenario: No name is shown unclean

- **WHEN** a name is in the list, the viewer, the PGN or a log line
- **THEN** it passed the same check, and the log holds no name

### Requirement: Recent games marks a Lichess game and names the opponent

A Lichess row SHALL read the result for the user on its first line and `Lichess · <opponent> (<rating>) · <speed> <minutes>+<increment> · You played <colour> · <n> moves · <date>` on its second. The rating and the time control are left out when unknown or out of range. The result texts are those of design D7. Stockfish rows SHALL stay as they are.

#### Scenario: Result texts

- **WHEN** entries end with `resigned` by the opponent, `resigned` by the user, `time` won, `abandoned` won, `abandoned` lost, `drawn`, `stalemate` and `other` lost
- **THEN** the first lines read `You won — Bob resigned`, `You resigned`, `You won on time`, `You won — Bob left`, `You lost — you left`, `Draw`, `Draw — stalemate` and `You lost`

#### Scenario: Row texts

- **WHEN** a game as Black against `Bob` (1832) at 10+5, rated, lost on time on 28 Dec of this year with 31 plies
- **THEN** the row reads `You lost on time` and `Lichess · Bob (1832) · Rapid 10+5 · You played Black · 16 moves · 28 Dec`

#### Scenario: Unknown rating and odd time control

- **WHEN** the opponent has no rating and the time control is 0+0
- **THEN** the row reads `Lichess · Bob · You played White · 20 moves · 28 Dec`

#### Scenario: Mixed list and paging

- **WHEN** 6 Stockfish games and 5 Lichess games are archived
- **THEN** they are listed together by end time, eight to a page, and each row has its own second line

#### Scenario: The longest line fits

- **WHEN** the row holds a 30-character name, a 4-digit rating and a year
- **THEN** the second line stays on one line with no overlap at 1404×1872, every row is at least 120 px wide and 100 px tall, and the text is cut with an ellipsis, not wrapped

### Requirement: The viewer shows the opponent and the game id as text

The viewer of a Lichess game SHALL show, above the move list, `Lichess · <opponent> (<rating>) · rated` (`casual` for an unrated game) and `lichess.org/<game id>` as plain text. It SHALL offer no link, open no address and make no request.

#### Scenario: Open a Lichess game

- **WHEN** the user opens a Lichess game
- **THEN** the opponent line and `lichess.org/abcd1234` are shown, the viewer is as read-only as for any game, and no network connection is opened

#### Scenario: The viewer never wakes the engine

- **WHEN** a Lichess game is opened in the viewer
- **THEN** no engine process is started

### Requirement: Limits and privacy of stored Lichess games

Stored Lichess games SHALL share the limit of 50 games with all others. Opponent names and ratings SHALL be kept only in the game's file; nothing SHALL be sent anywhere and no log line SHALL hold a name or the token.

#### Scenario: The 51st game

- **WHEN** 50 games are archived and a Lichess game ends
- **THEN** it is listed first, the oldest game of any source is removed, and 50 remain

#### Scenario: Signing out

- **WHEN** the user signs out of Lichess
- **THEN** the stored Lichess games stay (board decision O4)

#### Scenario: No name leaves the tablet

- **WHEN** a Lichess game is stored, listed, viewed and analysed with a fake server that records every request
- **THEN** no request after the game carries a name or the game id

