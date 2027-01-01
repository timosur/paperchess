## ADDED Requirements

### Requirement: Arrows on the mistake pages use the viewer's two styles

The PDF mistake pages SHALL draw the played move as a thin dashed dark-grey arrow with a hollow head and the better move as a thick solid black arrow with a filled head, each with a white halo, the better one on top, and a move of a knight as an L, as the viewer does. The arrows SHALL stay distinguishable when the page is printed in black and white, and SHALL be drawn only on mistake pages.

#### Scenario: A mistake page

- **WHEN** a mistake page is exported where `Qxf7` was played and `Nc3` was better
- **THEN** the page draws a dashed arrow with a hollow head from the queen's square to `f7` and a solid arrow with a filled head that is an L from `b1` to `c3`, and the PDF passes the repository's checker

#### Scenario: A knight played and a knight better

- **WHEN** both moves are knight moves from the same square
- **THEN** both are L-shaped, the dashed one is below the solid one, and both can be told apart

#### Scenario: Other pages

- **WHEN** the position, the game and the PGN pages are exported
- **THEN** no arrow is drawn

#### Scenario: A zero-length move

- **WHEN** an arrow's two squares are the same
- **THEN** nothing is drawn and the export does not fail
