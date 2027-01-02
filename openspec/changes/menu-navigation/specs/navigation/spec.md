## ADDED Requirements

### Requirement: Every screen has one header with one Back button at its top left

Every screen SHALL show one header, 1404 × 148 px at the top, with the same components on every screen. Every screen except the home screen SHALL show the Back button in it at x 24, y 4, 200 × 140 px, with the icon `back` above the label `Back`; its place, size, label and icon SHALL NOT change. The home screen SHALL show the header and no Back button. No other control SHALL leave a screen.

#### Scenario: The same place on every screen

- **WHEN** each of the screens Play, New game, Practice, Games, the game, Recent games, the viewer, the marked moves, Export, the openings list, an opening, the puzzle choices, a puzzle, sign-in, seek and the Lichess game (over) is rendered at 1404×1872
- **THEN** the header is at y 0 with height 148, the Back button is at x 24, y 4 with width 200 and height 140, reads `Back`, shows the icon `back`, and no other item overlaps the header

#### Scenario: The home screen has a header and no Back

- **WHEN** the home screen is shown, or the screen in the state is unknown, or no state has arrived
- **THEN** the header with the title `Paperchess` is drawn at the same place and height as on every screen, the title starts at x 248, and no Back button is drawn

#### Scenario: No other exit is left

- **WHEN** any screen is rendered
- **THEN** it has no button labelled `Menu`, `Back to menu`, `Back to list`, `Close`, `Recent games` (in the viewer), `Cancel` (in sign-in), `Done` or a second `Back`, and nothing is drawn at x 24, y 1722 except what its own content needs

#### Scenario: The touch target

- **WHEN** the Back button is tapped at its four corners and centre
- **THEN** each tap sends the command `back` once, and a tap 10 px outside it sends nothing

#### Scenario: The game screens put their status in the header

- **WHEN** the game, the viewer, a puzzle and the Lichess game are rendered
- **THEN** the status line (y 6–92) and the notice line (y 96–140) are in the header's title slot x 248–1380, and no title is drawn there

#### Scenario: Every screen fits under the header

- **WHEN** every screen is rendered at 1404×1872 with its longest texts (40-character names, 15 captured pieces, the longest status and notices, eight step buttons, 14 list rows, the longest opening name)
- **THEN** every item lies inside 0–1404 × 148–1872 (or in the header for the title and status), nothing overlaps, no text is cut off, and every button is at least 120 px wide and 100 px tall

### Requirement: Back goes to one named parent, or leaves an inner mode first

The backend SHALL keep one table that names the parent of every screen, and Back SHALL lead to that parent (design decision 3 lists them; each has a scenario below). An inner mode (looking at earlier moves, a marked move in the viewer, a running analysis) SHALL be left first. The frontend SHALL send one command `back` and SHALL NOT keep the table. `back` on the home screen, or while Back is inactive, SHALL change nothing.

#### Scenario: Every screen has a way home

- **WHEN** Back is applied repeatedly from every screen
- **THEN** the home screen is reached in at most six steps, with no loop

#### Scenario: Back from Play returns to Home

- **WHEN** the user taps `Back` on Play, Practice or Games
- **THEN** the home screen is shown

#### Scenario: Back from the game returns to Play

- **WHEN** the user taps `Back` in the game against Stockfish
- **THEN** Play is shown, and the game, the move list, the turn and the orientation are unchanged

#### Scenario: Back from Recent games returns to Games

- **WHEN** the user taps `Back` on Recent games
- **THEN** Games is shown

#### Scenario: Back from the viewer returns to Recent games

- **WHEN** the user taps `Back` in the viewer of a game that was on page 2 of the list
- **THEN** Recent games is shown on page 2, and the saved game and the archive are unchanged

#### Scenario: Back from the marked moves returns to the viewer

- **WHEN** the user taps `Back` on the list of marked moves, or at a marked move
- **THEN** the viewer of the same game is shown

#### Scenario: Back from the openings list returns to Practice

- **WHEN** the user taps `Back` on the openings list
- **THEN** Practice is shown, and the saved game is unchanged

#### Scenario: Back from an opening returns to the list

- **WHEN** the user chose `For Black`, opened an opening and taps `Back`
- **THEN** the openings list is shown with `For Black` chosen

#### Scenario: Back from the puzzle choices returns to Practice

- **WHEN** the user taps `Back` on the puzzle choices
- **THEN** Practice is shown, and the saved game is unchanged

#### Scenario: Back from a puzzle returns to the puzzle choices

- **WHEN** the user taps `Back` in a puzzle
- **THEN** the puzzle choices are shown with the same choices, the first attempt at the puzzle keeps its mark, and the saved game is unchanged

#### Scenario: Back from New game returns to Play

- **WHEN** the user taps `Back` on the New game screen, with Stockfish or with Lichess chosen
- **THEN** Play is shown, and nothing was sent to the network

#### Scenario: Back from seek returns to New game

- **WHEN** the user taps `Back` on the seek screen before any request was sent
- **THEN** New game is shown with `Lichess` chosen, and nothing was sent to Lichess

#### Scenario: Back from the game against Stockfish with the engine busy

- **WHEN** Stockfish is thinking and the user taps `Back`
- **THEN** Play is shown, the reply is played and saved, and the engine is not stopped

#### Scenario: Hostile and stale commands

- **WHEN** `back` arrives on the home screen, while Back is inactive, twice in a row, with extra fields or with a wrong type
- **THEN** the screen changes at most once per valid `back`, the home screen stays the home screen, and the app does not panic

### Requirement: Screens opened from several places return there

Export and sign-in SHALL remember the screen they were opened from, and Back SHALL return to it with that screen unchanged.

#### Scenario: Back from Export opened on Games

- **WHEN** the user opens `Export` on Games and taps `Back`
- **THEN** Games is shown

#### Scenario: Back from Export opened in the game

- **WHEN** the user taps `Export` in the game, then `Back`
- **THEN** the game is shown with the same position, move list, turn and orientation

#### Scenario: Back from Export opened from the game-over panel

- **WHEN** the game is over, the user taps `Export` on the panel, then `Back`
- **THEN** the game is shown with the final position and the panel is shown again with the result

#### Scenario: Back from Export opened in the viewer

- **WHEN** the user taps `Export` in the viewer at ply 12 and then `Back`
- **THEN** the viewer is shown at ply 12

#### Scenario: Back from Export opened in a puzzle

- **WHEN** the user taps `Export` in a puzzle and then `Back`
- **THEN** the same puzzle is shown as it was, and its mark is unchanged

#### Scenario: Back from sign-in opened on New game

- **WHEN** the user taps `Sign in to Lichess` on New game, then `Back`
- **THEN** New game is shown with `Lichess` chosen, the listener is closed, and nothing was stored

#### Scenario: Back from sign-in opened on the seek screen

- **WHEN** the user taps `Sign in again` on the seek screen, then `Back`
- **THEN** the seek screen is shown

#### Scenario: Sign-in while the token is exchanged

- **WHEN** the token is being exchanged
- **THEN** Back is inactive and a tap sends nothing

### Requirement: A running Lichess game cannot be left with Back

While a Lichess seek request is open, or a game is open whose lock has not ended, Back SHALL be drawn in its place and inactive, and the backend SHALL ignore `back`. When the game is over, cannot be played by the app, or its lock has ended, Back SHALL be active and lead to New game with `Lichess` chosen; the button `Done` SHALL NOT exist. The local engine SHALL NOT run from the moment a seek is entered until the game is left.

#### Scenario: Back is inactive in a running game

- **WHEN** a Lichess game is running and the user taps `Back`
- **THEN** nothing happens, the game and its clocks are unchanged, and no request is sent to Lichess

#### Scenario: Back is inactive while a seek request is open

- **WHEN** the seek screen shows `Cancel seek`
- **THEN** Back is inactive, `Cancel seek` is active, and a tap on Back sends nothing

#### Scenario: Back after the game

- **WHEN** the game ends by checkmate, resignation, time or a draw and the user taps `Back`
- **THEN** New game is shown with `Lichess` chosen, the lock is dropped, and the offline game's pending reply may be asked for from then on

#### Scenario: A game the app cannot play

- **WHEN** the game uses a variant the app does not play
- **THEN** Back is active and leads to New game, and the game stays on Lichess

#### Scenario: Back and the engine

- **WHEN** the user plays a Lichess game, taps `Back` after it ended and then `Back` on New game and on Play
- **THEN** no engine process existed from the seek until the game was left, and the lock is dropped so the offline game's pending reply may be asked for from then on

#### Scenario: Only Back's own rectangle is redrawn

- **WHEN** the game ends and Back changes from inactive to active
- **THEN** the Back rectangle is among the areas marked for redraw, with the status line and the buttons that change, and no full-screen refresh is requested by Back itself

### Requirement: Going back never loses the game

Back SHALL NOT write, delete or change the saved game, the archive, the analysis, the puzzle marks or the USB port, beyond what the screen being left already does. A game of the user's that is saved SHALL be the same after any Back as before it.

#### Scenario: The saved game is byte-identical

- **WHEN** a game with 26 half-moves is saved and the user goes from the game through every screen of Practice and Games and Back to Home
- **THEN** the saved game file is byte-identical and `Continue` on Play still names 26 half-moves

#### Scenario: The USB port

- **WHEN** a board is connected and the user taps `Back` from the game to Play
- **THEN** the board stays connected, and the port is `gadget` only when the board is disconnected as before

#### Scenario: A game that could not be saved

- **WHEN** the last move could not be saved and the user taps `Back`
- **THEN** Play is shown with the same notice `The game could not be saved. Play continues.`, and the game is still in memory

#### Scenario: The engine crashes while Back is tapped

- **WHEN** the engine crashes during the tap on `Back` in the game
- **THEN** Play is shown, `Continue` shows the game with `Stockfish stopped.` and `Restart engine`

### Requirement: Step buttons are not called Back

The buttons that step one move earlier and later in the archive viewer, in an opening and in the look at earlier moves SHALL read `Previous` and `Next` with the icons `previous` and `next`. The word `Back` SHALL be used for the Back button only.

#### Scenario: The viewer

- **WHEN** the viewer is shown
- **THEN** its buttons are `Back`, `Start`, `Previous`, `Next`, `End` and `Flip board`, and exactly one control reads `Back`

#### Scenario: An opening

- **WHEN** an opening is shown
- **THEN** its buttons include `Previous`, `Next` and `Start`, and exactly one control reads `Back`

### Requirement: Going back redraws only what changes

A change of screen SHALL be the full-screen refresh it is today. Back SHALL add no animation and no second refresh. A change of Back's state on the same screen SHALL mark only its own rectangle.

#### Scenario: A tap on Back

- **WHEN** the user taps `Back` from Recent games to Games
- **THEN** Games is drawn once and no transition frame is drawn

#### Scenario: Dialogs cover Back

- **WHEN** the dialog `Resign this game?` or the promotion picker is open
- **THEN** it is above the Back button, a tap on Back sends nothing, and the dialog's own buttons work

### Requirement: The crowded screens are laid out under the header

The archive viewer, the look at earlier moves, the marked move, the Lichess game, the puzzle, the seek screen and the lists SHALL each fit 1404×1872 under the header with nothing removed but the exit buttons, using the regions named in the scenarios.

#### Scenario: The viewer with eight buttons

- **WHEN** the viewer is shown for an analysed game with `Start`, `Previous`, `Next`, `End`, `Flip board`, `Mistakes`, `Analyse` and `Export`
- **THEN** the eight buttons are 159 px wide and 152 px tall in the row y 1720–1872, none overlaps, no label is cut off, and the board is 1280 px

#### Scenario: The look at earlier moves and the marked move

- **WHEN** the look is shown, and then a marked move
- **THEN** the look has five buttons of 261 px and the marked move six of 216 px, in the row y 1720–1872

#### Scenario: The Lichess game

- **WHEN** a Lichess game is rendered at 1404×1872 with clocks, a draw offer and the in-place question
- **THEN** the header holds the status and notice, the bars are at y 148 and 1524, the board is 1280 px at y 244, the draw offer and the info strip are in y 1620–1720, and the buttons or the question are in y 1720–1872

#### Scenario: The puzzle

- **WHEN** a puzzle is rendered
- **THEN** the board is 1384 px at y 148, the four buttons are at y 1532 with height 150, the info line, the counts and `Export` are inside y 1682–1872, and no `Back` button is among them

#### Scenario: The seek screen

- **WHEN** the seek screen is rendered choosing, waiting and signed out
- **THEN** its title starts at y 148 or below, `Cancel seek` is at y 618, nothing overlaps the header, and there is no button at y 1722

#### Scenario: Lists under the header

- **WHEN** Recent games, the marked moves and the openings list are rendered with a full page
- **THEN** 8, 8 and 14 rows are visible below y 216, 216 and 324, the pager of the first two holds `Newer` and `Older` of 672 × 150, and nothing is cut off

#### Scenario: Screens with a title

- **WHEN** Export, an opening, the puzzle choices and sign-in are rendered
- **THEN** their titles are in the header, the content starts below y 148, and the board of an opening is still 1080 px at y 160
