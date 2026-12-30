# Spec Delta

## ADDED Requirements

### Requirement: The opening data ships in the backend with its credit

The opening catalogue SHALL be inside the backend binary, and the package SHALL need no additional file for it. `THIRD_PARTY.md` in the package SHALL name the dataset the names, ECO codes and lines come from (the Lichess `chess-openings` dataset), its address, the commit used and its licence, and SHALL say that the texts on the ideas were written for this project and are GPL-3.0-or-later like the app.

#### Scenario: The credit travels with the package

- **WHEN** `THIRD_PARTY.md` in the package is read
- **THEN** it names `lichess-org/chess-openings`, the commit, its licence, and the statement about the texts

#### Scenario: No extra file

- **WHEN** the package folder is inspected after the catalogue is added
- **THEN** it contains the same files as before, and the package test passes without a new entry

#### Scenario: A missing credit

- **WHEN** `THIRD_PARTY.md` does not name the dataset or its licence
- **THEN** the package test fails and names the missing item
