## MODIFIED Requirements

### Requirement: Stop keeps what is done

`Stop`, and leaving the viewer (`Back`), SHALL end the search at once, keep the finished positions and show `Analysis stopped at <done> of <total>. Tap Analyse to go on.`

#### Scenario: Stop after 40 positions

- **WHEN** the user taps `Stop` after 40 of 81 positions
- **THEN** the engine is told to stop, no position is half recorded, the file holds the 40 finished positions, the notice reads `Analysis stopped at 40 of 81. Tap Analyse to go on.`, and the button reads `Analyse`

#### Scenario: Leaving the viewer

- **WHEN** the user taps `Back` in the viewer during an analysis
- **THEN** the analysis stops as with `Stop`, no engine process remains, and Recent games is shown

#### Scenario: Going on

- **WHEN** the user taps `Analyse` on a game with a partial result
- **THEN** the search goes on at the first missing position and the positions already done are not searched again
