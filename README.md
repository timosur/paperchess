# Paperchess

Chess for the reMarkable 2: offline against Stockfish, later online on Lichess.

**Status: idea.** Nothing is built yet.

## The idea

A calm chess board on e-ink that starts from the tablet's own app launcher and works without Wi-Fi or an account.

1. **First version: offline against Stockfish, on the screen or on a real board.** The real engine runs on the tablet. Choose colour and strength, take moves back, and continue a saved game later. Play by touch, or connect a Chessnut Air with a USB-C cable: move the pieces there, and the board's lights show Stockfish's reply.
2. **Later: online on Lichess.** The same game screen, played through the official [Board API](https://lichess.org/api#tag/Board): Rapid, Classical and Correspondence, plus games against Lichess's own computer. The local engine stays off during these games.

The Chessnut Air has been [tried on the tablet](docs/chessnut-air.md): it reads the position with nothing but the cable.

## How it will work

An [AppLoad](https://github.com/asivery/rm-appload) app: a QML board, a Rust backend that knows the rules and saves the game, and Stockfish as a separate process. It will be packaged for [Vellum](https://github.com/vellum-dev/vellum), and can be copied onto a tablet without it.

Not planned: other tablets, accounts of its own, bullet games.

## License

[GPL-3.0](LICENSE). Not affiliated with reMarkable, Lichess, Stockfish or Chessnut.
