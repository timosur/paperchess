# Spec Delta

## ADDED Requirements

### Requirement: The piece pictures ship with the app and their credit

The package SHALL contain the pictures of all twelve pieces inside `resources.rcc`, and `THIRD_PARTY.md` SHALL name their author, their origin and their licence.

#### Scenario: All pictures are in the package

- **WHEN** the package is built
- **THEN** `resources.rcc` holds the twelve piece pictures, and the package test fails if one is missing

#### Scenario: The credit travels with the package

- **WHEN** `THIRD_PARTY.md` in the package is read
- **THEN** it names Colin M.L. Burnett, the `cburnett` set, the address and commit it came from, and GPL-2.0-or-later
