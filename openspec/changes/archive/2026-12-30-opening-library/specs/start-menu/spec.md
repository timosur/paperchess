# Spec Delta

## ADDED Requirements

### Requirement: The menu leads to the opening catalogue

The menu SHALL show the button `Openings` (1260×140 px) below the new game against Stockfish, and below `Play on Lichess` where that button exists. It SHALL open the list of the opening catalogue without a question, also while a game is in progress, and that game SHALL stay saved as it is.

#### Scenario: The Openings button

- **WHEN** the menu is rendered at 1404×1872 and the user taps `Openings`
- **THEN** the button overlaps nothing, no other part of the menu has moved, and the opening list is shown

#### Scenario: A game in progress

- **WHEN** a game is in progress and the user taps `Openings`
- **THEN** no dialog is shown, the list is shown, and the saved game is unchanged

#### Scenario: Before the first state

- **WHEN** the frontend is loaded and no state has arrived
- **THEN** `Openings` is inactive, and tapping it sends nothing
