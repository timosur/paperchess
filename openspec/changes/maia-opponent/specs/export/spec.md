## ADDED Requirements

### Requirement: Exports name a Maia opponent with its level

The PGN export of a game against Maia SHALL carry the opponent in the header tags, for example
`[White "You"]` / `[Black "Maia 1500"]` (and swapped for the user's colour), and the PDF export
SHALL name `Maia 1500` wherever it names the opponent. A game against Stockfish SHALL be exported
as today.

#### Scenario: PGN of a Maia game

- **WHEN** a game against `Maia 1400` as Black is exported to PGN
- **THEN** the header holds `[White "Maia 1400"]` and `[Black "You"]`

#### Scenario: PDF of a Maia game

- **WHEN** the same game is exported to PDF
- **THEN** the title page and the header name `Maia 1400`
