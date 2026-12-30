# The tablet's clock (game-archive, task 1.1)

**Status: not verified.** This needs a reMarkable 2 without Wi-Fi and has not been tried.

## Question

Does the reMarkable 2 keep its date and time over a restart when it has no Wi-Fi? The archive
(`openspec/changes/game-archive`) stamps each game with `endedAt` (Unix seconds) and orders and
prunes its list by it.

## What the code assumes (until someone checks)

- The clock may be wrong or reset (to 1970 or to the build date of the image).
- `endedAt` is the system clock as it is, never corrected.
- A date before 2024-01-01 is not shown in a row; everything else works.
- Order of the list: `endedAt` descending, then id. The game just written is never pruned,
  even when its `endedAt` is the oldest.

## To check by hand

1. Wi-Fi off. Set the date: `date -s '2026-12-30 12:00:00'`.
2. Restart the tablet. Read the date with `date` over SSH (USB network, not Wi-Fi).
3. Write the answer here and in the "Clock" risk of `design.md`.
