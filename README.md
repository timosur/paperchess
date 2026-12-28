# Paperchess

Chess for the reMarkable 2: offline against Stockfish, later online on Lichess.

**Status: idea.** Nothing is built yet.

## The idea

A calm chess board on e-ink that starts from the tablet's own app launcher and works without Wi-Fi or an account.

1. **Offline against Stockfish.** The real engine runs on the tablet. Choose colour and strength, take moves back, and continue a saved game later.
2. **Online on Lichess.** The same board, played through the official [Board API](https://lichess.org/api#tag/Board): Rapid, Classical and Correspondence, plus games against Lichess's own computer. The local engine stays off during these games.
3. **Maybe: a real board.** Play on a Chessnut Air while the tablet shows the position, clock and moves. The reMarkable 2 has no Bluetooth, so this needs a USB cable, if the tablet can power and read the board, or a small Bluetooth-to-Wi-Fi bridge. That has to be tried first.

## How it will work

An [AppLoad](https://github.com/asivery/rm-appload) app: a QML board, a Rust backend that knows the rules and saves the game, and Stockfish as a separate process. It will be packaged for [Vellum](https://github.com/vellum-dev/vellum), and can be copied onto a tablet without it.

Not planned: other tablets, accounts of its own, bullet games.

## License

[GPL-3.0](LICENSE). Not affiliated with reMarkable, Lichess, Stockfish or Chessnut.
