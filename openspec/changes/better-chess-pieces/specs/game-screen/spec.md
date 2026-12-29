# Spec Delta

## ADDED Requirements

### Requirement: Pieces are drawn from the app's own pictures

The app SHALL draw every chess piece, on the board and in the promotion choices, from a picture that is part of the app. The look of a piece SHALL NOT depend on the fonts of the tablet or on a network.

#### Scenario: Every piece has its picture

- **WHEN** a position with all twelve kinds of piece is shown
- **THEN** each piece is drawn with its own picture, and no two kinds share one

#### Scenario: Promotion choices use the same pictures

- **WHEN** the promotion choices open for White or for Black
- **THEN** queen, rook, bishop and knight appear in that colour, with the same pictures as on the board

#### Scenario: Nothing to draw

- **WHEN** a square is empty, or the position received is damaged
- **THEN** the squares without a valid piece stay empty and no error mark or placeholder is shown

### Requirement: Pieces are readable in greyscale

White pieces SHALL be filled white with a black outline, and black pieces SHALL be mainly black, on light and dark squares alike. A picture SHALL be shown at its stored size, without scaling, and SHALL leave the border of its square free.

#### Scenario: White and black pieces on both square colours

- **WHEN** any piece stands on a light or a dark square
- **THEN** of the piece itself, without the square around it, at least a third is white if it is White's, and at least 60% is black if it is Black's

#### Scenario: The selected square stays visible

- **WHEN** the user taps a piece that can move
- **THEN** the 10 px selection border is visible on all four sides and the piece does not cover it
