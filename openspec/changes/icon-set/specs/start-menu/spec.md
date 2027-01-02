# Delta: start-menu

## ADDED Requirements

### Requirement: The home screen's group icons come from Tabler Icons

The three group buttons `Play`, `Practice` and `Games` SHALL show the Tabler Icons `player-play`, `target` and `chess` rendered to 56×56 px black on transparent by `scripts/make-icons.sh` from `assets/icons/` (`play.png`, `practice.png`, `games.png`), in place of the self-drawn icons.

#### Scenario: Three groups with Tabler icons

- **WHEN** the app starts with no saved game
- **THEN** the home screen shows `Play` with `New game`, `Practice` with `Not tried yet` and `Games` with `No games yet`, each with its Tabler icon, nothing else, and no Back button
