## ADDED Requirements

### Requirement: A Lichess game is exported with its players, and only by the user

The PGN of a stored Lichess game SHALL carry the players, ratings, site, time control and termination of the game (design D10), and the PDF SHALL show the opponent line of the viewer; unsafe characters in a name become spaces. Export SHALL stay unavailable while a Lichess game is open and SHALL send nothing by itself.

#### Scenario: PGN of a Lichess game

- **WHEN** the user exports a stored game as `Bob` (1832), 10+5, rated, lost on time, as White
- **THEN** the PGN has `[White "You"]`, `[Black "Bob"]`, `[BlackElo "1832"]`, `[Site "https://lichess.org/abcd1234"]`, `[TimeControl "600+5"]`, `[Result "0-1"]`, `[Termination "Time forfeit"]`, and replaying its moves gives the stored final position

#### Scenario: A hostile name in an old or edited file

- **WHEN** a name with `"` reaches the writer in a test that skips the loader
- **THEN** the tag holds a space instead of the `"`, and the PGN parses

#### Scenario: The PDF names the opponent

- **WHEN** a Lichess game is exported as PDF
- **THEN** the first page shows `Lichess · Bob (1832) · rated` and the file is a valid PDF that renders

#### Scenario: Not during a Lichess game

- **WHEN** a Lichess game is open
- **THEN** export is refused as for any game, and after `Done` it works

> After `menu-navigation`: `Back` replaces `Done`.

#### Scenario: The export of a Lichess game is not sent anywhere by itself

- **WHEN** a Lichess game is exported with no upload set up, or with one switched off
- **THEN** no connection is opened
