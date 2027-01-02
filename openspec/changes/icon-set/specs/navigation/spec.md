# Delta: navigation

## ADDED Requirements

### Requirement: The Back button sits 12 px above the header line

Every screen except the home screen SHALL show the Back button in the header at x 24, y 12, 200 × 121 px, with the icon `back` (Tabler `arrow-left`) at y 12 above the label `Back`.

#### Scenario: The same place on every screen

- **WHEN** each screen but Home is rendered at 1404×1872
- **THEN** the Back button is at x 24, y 12 with width 200 and height 121, 12 px of white sit between its bottom (y 133) and the header's 3 px line at y 145–148, and its vertical centre equals the title's

#### Scenario: The touch target

- **WHEN** the Back button is tapped at its four corners and centre
- **THEN** each tap sends the command `back` once, and a tap 10 px outside it sends nothing

### Requirement: Step buttons use the Tabler skip icons

The buttons that step one move earlier and later SHALL read `Previous` and `Next` with the icons `previous` and `next` (Tabler `player-skip-back` and `player-skip-forward`). The word `Back` SHALL be used for the Back button only.

#### Scenario: Step buttons with Tabler icons

- **WHEN** the viewer, an opening or the look at earlier moves is rendered
- **THEN** the step buttons read `Previous` and `Next` with `previous.png` and `next.png`, and the Back button alone shows `back.png` and reads `Back`

### Requirement: Stacked list rows share one border line

The rows of Recent games and the marked moves (height 150) and of the openings list (height 100) SHALL be placed at `top + i*(height-3)`, so neighbouring borders overlap into one 3 px line while each row keeps its full height as touch area.

#### Scenario: One line between rows

- **WHEN** Recent games, the marked moves or the openings list is rendered with two or more rows
- **THEN** row i is at `top + i*(height-3)`, the shared border is one 3 px line, and each row's height is unchanged
