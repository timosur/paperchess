# Delta: packaging

## ADDED Requirements

### Requirement: The app icon and the button icons come from Tabler Icons

`package/icon.png` SHALL be the Tabler Icons `chess-knight` (filled), rendered to 128×128 px greyscale black on white by `scripts/make-icons.sh` from `assets/icons/`. The button icons and avatars in `frontend/` SHALL be Tabler Icons v3.65.0 SVGs from `assets/icons/` (with `LICENSE` there), keeping their file names, pixel sizes and PNG formats. `THIRD_PARTY.md` SHALL name Tabler Icons v3.65.0 (MIT, Copyright (c) 2020-2026 Paweł Kuna) as their origin.

#### Scenario: The package names Tabler Icons

- **WHEN** `make package` runs on a clean tree
- **THEN** `icon.png` is the rendered `chess-knight`, `THIRD_PARTY.md` carries the Tabler origin note, and `scripts/package-test.sh --sources` passes with the same art list as before
