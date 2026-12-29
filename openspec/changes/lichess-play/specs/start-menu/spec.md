# Spec Delta

## ADDED Requirements

### Requirement: The menu leads to Lichess

The menu SHALL show the button `Play on Lichess` (1260×160 px) below the new game against Stockfish. It SHALL open the Lichess menu without a question, also while a game against Stockfish is in progress, and that game SHALL stay saved as it is.

#### Scenario: The Lichess button

- **WHEN** the menu is rendered at 1404×1872 and the user taps `Play on Lichess`
- **THEN** the button overlaps nothing, no other part of the menu has moved, and the Lichess menu is shown

#### Scenario: No connection from the button

- **WHEN** the user is signed out and taps `Play on Lichess`
- **THEN** no connection is opened and nothing listens on a port

## MODIFIED Requirements

### Requirement: The app opens on the menu

Every start of the app SHALL show the menu, whether or not a game is saved, except while a locking Lichess marker exists: then the Lichess game screen SHALL be shown first. The backend SHALL decide which screen is shown, and the frontend SHALL show the menu for an unknown screen and before the first state arrives. Before the first state, no button of the menu SHALL do anything.

#### Scenario: Start with a game in progress

- **WHEN** the app starts with an unfinished saved game
- **THEN** the menu is shown, not the chess board, and the saved game is unchanged

#### Scenario: Before the first state

- **WHEN** the frontend is loaded and no state has arrived
- **THEN** the menu is shown with its buttons inactive, and tapping them sends nothing

#### Scenario: Unknown screen

- **WHEN** a state arrives whose `screen` is missing, not a text or unknown
- **THEN** the menu is shown

#### Scenario: A running Lichess game opens before the menu

- **WHEN** the app starts with a saved offline game and a locking Lichess marker of a running game
- **THEN** the Lichess game screen is shown at once with `Resuming your Lichess game…`, not the menu
