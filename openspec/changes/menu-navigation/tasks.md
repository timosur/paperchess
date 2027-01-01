## 1. Reconcile and set up

- [ ] 1.1 Before any code: confirm that `game-screen-players` is built and that `lichess-play`, `pdf-export` and `rmfakecloud-upload` are archived or still open; read their deltas for the words `Menu`, `Back to menu`, `Done`, `Export`, `Cancel` and for any new screen. Adjust this change's delta (a MODIFIED requirement for each one that is then in `openspec/specs/`) and the parent table of `design.md`. Test: `openspec validate menu-navigation --strict` passes.
- [ ] 1.2 Settle Open questions 1–8 of `proposal.md` with the board member (`ask_question`) if they are still open; fold the answers into the artifacts. Test: the same validate.
- [ ] 1.3 Verify what `design.md` marks "(unverified)": what `menu` does with a pending promotion, and whether the game-over panel reopens after `Export` (decision 4). Write the result as a test name in 3.3 and 5.3. `make check` passes.

## 2. Backend: the tree and `back`

- [ ] 2.1 `controller.rs`: add `Screen::Play`, `Practice`, `Games` (`play`, `practice`, `games` in the state); `Menu` is the home screen. `open_*` handlers for the three; the existing entries move (`continueGame`, `newGame`, `confirmNewGame`, `lichess` are accepted on Play; `recent`, `exportOpen` on Games; `puzzles`, `openings` on Practice). Rust tests for `group_screens_are_opened_from_home` and `the_commands_of_each_group_work_only_there`. Scenarios: The home screen has three groups, Play holds the game, Practice and Games hold the rest.
- [ ] 2.2 `controller.rs`: `parent_of(screen, origin) -> Option<Screen>` as one function with the table of design decision 3, and the state field `back` (`none` / `active` / `inactive`). Rust tests: `back_leads_to_the_parent` over every screen; `every_screen_reaches_home_in_six_steps`; `back_state_is_none_only_on_home`. Scenarios: Back goes to one named parent; Every screen has a way home.
- [ ] 2.3 `controller.rs`: the command `back` with modes first (look, marked move, running analysis) and then the existing handlers (`leave_seek`, `sign_in_cancel`, `export_back`, `puzzle_back`, `play_done`, `leave_review`, marks close); remove the wire commands `menu`, `lichessBack`, `seekBack`, `signInCancel`, `exportBack`, `puzzleBack`, `marksClose`, `done`, `look {to: close}`; every screen's command gate allows `back`. Rust tests: one `back_from_<screen>` per screen of the inventory (scenarios: Back from … returns to …, one each), an old command is ignored without panic, hostile `back` (twice, wrong type, extra fields, on Home). Scenario: Hostile and stale commands.
- [ ] 2.4 Export and sign-in origins: `export.from` gains `Games`, and the default when unknown is Games; sign-in keeps its three origins. Rust tests: Back from Export opened on each of the five screens; Back from sign-in opened on the Lichess menu, the seek screen and a game. Scenarios of "Screens opened from several places return there".
- [ ] 2.5 Lichess game: `back` is `inactive` and ignored while a seek request is open or a game is running with its lock; active when over, `Unsupported` or the lock ended, then drops the lock, stops streams and returns to the Lichess menu (as `play_done`). Rust tests with the fake Lichess server: `back_is_ignored_in_a_running_game`, `back_is_ignored_while_a_seek_request_is_open`, `back_after_the_end_leaves_and_drops_the_lock`, `engine_stays_off_until_play_is_left` (the pid file of `engine_off`). Scenarios of "A running Lichess game cannot be left with Back".
- [ ] 2.6 Saved game and board: Rust tests `back_from_the_game_keeps_the_save_byte_identical`, `back_keeps_a_connected_board`, `back_with_the_engine_busy_plays_the_reply`, `back_after_a_failed_save_keeps_the_game`, `back_after_an_engine_crash`. Scenarios of "Going back never loses the game". `make check` passes.

## 3. Frontend: one Back button

- [ ] 3.1 `scripts/make-art.pl`: add the icons `back`, `previous`, `next` (56 × 56, strokes ≥ 4 px) and `play`, `practice`, `games` (for the group buttons); commit the PNGs; the script check of `game-screen-players` task 3.1 covers them. If `game-screen-players` is not built, stop and ask.
- [ ] 3.2 `BackButton.qml`: x 24, y 1722, 200 × 150, icon and label `Back` (`Texts.buttonBack`), states from `back`; one instance in `Main.qml` above the screens and below the dialogs; `State.js` sanitises `back` (design decision 5). Remove `Menu` from the game's row if `game-screen-players` left it, and lay out the rows beside Back (x 236, widths of design decision 2). Tests `tst_navigation.qml`: Back's geometry, label and icon on each of the screens (by setting each `screen` value), no Back on Home, unknown and before the first state, hostile `back` values (`7`, `null`, `"x"`) on a non-home screen → active, taps at the corners and 10 px outside, dialogs above Back. Scenarios: The same place on every screen; The home screen has no Back; The touch target; Dialogs cover Back.
- [ ] 3.3 Remove the exit controls of design decision 6 from `GameScreen.qml` (`button-menu`, `step-leave`, `marks-close`), `GameOverPanel.qml` (`gameOverMenu`), `RecentScreen.qml`, `MarksScreen.qml`, `ExportScreen.qml`, `OpeningsScreen.qml`, `OpeningScreen.qml`, `PuzzlesScreen.qml`, `PuzzleScreen.qml`, `LichessMenu.qml`, `SignInScreen.qml`, `SeekScreen.qml`, `LichessGameScreen.qml` (`game-done`); each screen leaves the Back band free and its rows start at x 236; give the puzzle screens their new geometry. Test: `tst_navigation.qml` asserts that no item with the old object names exists and that the screens' rectangles do not overlap Back at the longest labels; the existing layout tests (`tst_layout`, `tst_fit`, `tst_lichess`, `tst_lichess_game`, `tst_export`, `tst_marks`, `tst_gameover`) are updated to the new geometry. Scenarios: No other exit is left; Other buttons make room. `make check` passes.
- [ ] 3.4 `grep` the frontend, `frontend/tests`, `backend/tests` and `scripts` for every removed command and every removed `objectName` and fix them; rewrite the tests that sent them to send `back`. `make check` passes.

## 4. Frontend: the grouped menu

- [ ] 4.1 `HomeScreen.qml` with the three group buttons and the notice line (design decision 1); `MenuScreen.qml` becomes `PlayScreen.qml` with the slots of decision 1; `PracticeScreen.qml`, `GamesScreen.qml`; `Main.qml` shows them by `screen`; `Texts.js` gains `play`, `practice`, `games` and their lines (`New game or Lichess`, `0 games`, `18 games`). Tests in `tst_menu.qml` (split per screen): every button of today is reachable in its group, slots do not move with and without a game, the notice texts, inactive before the first state, inactive `Export` without a game, inactive `Puzzles` during a Lichess game. Scenarios: The home screen has three groups; Play holds the game, the board and Lichess; Practice and Games hold the rest.
- [ ] 4.2 The preselected choices and the choice that survives a state while Play is open (`start-menu`) keep their tests, moved to Play. Scenarios: Preselected choices; Start a game from Play; Continue; Lichess; Layout of Play. `make check` passes.

## 5. Renames and the game-over panel

- [ ] 5.1 `Texts.js`: `stepBack`, `openingStepBack` become `Previous`, the forwards `Next`; the viewer, the opening detail and the look at earlier moves use them with the icons `previous` and `next`; the tests that tap `Back` / `Forward` use the new names. Scenarios: The viewer; An opening; Step and Start/End scenarios of `game-archive` and `opening-library`.
- [ ] 5.2 `GameOverPanel.qml` without `Menu`; the panel does not cover the Back band. Test in `tst_gameover.qml`: buttons are `Rematch`, `Look at the board` and `Export` (with a game to export), Back leads to Play with `Look at the last game`. Scenario: Back from the panel.
- [ ] 5.3 The panel after `Export`: the result of task 1.3 as a test (`the_panel_does_not_reopen_after_export`). Scenario: Back from Export opened from the game-over panel. `make check` passes.

## 6. Refresh

- [ ] 6.1 `Board.js` / screens: `back` changes between `active` and `inactive` mark only the Back rectangle; no transition animation. Test in `tst_dirty.qml` (or `tst_navigation.qml`): the dirty set after the Lichess game ends contains Back, the status line and the changed buttons, and no full-screen request comes from Back. Scenarios: Only Back's own rectangle is redrawn; A tap on Back.

## 7. Screens outside the main specs

- [ ] 7.1 Scenario tests in `tst_lichess.qml`, `tst_lichess_game.qml` and `tst_export.qml` (and their Rust counterparts) for Back from the Lichess menu, seek (choosing, waiting), sign-in (all three origins, token exchange), the Lichess game (running, over, `Unsupported`, lock ended) and Export (five origins). If `lichess-play` or `pdf-export` are archived by then, add a MODIFIED requirement for each of their exit buttons to this change's delta (task 1.1). `make check` passes.

## 8. Documents

- [ ] 8.1 `README.md`: the menu tree, the Back button and its rule, the running Lichess game; remove every description of the old exit buttons; say that nothing of it is tried on a tablet. `docs/packaging.md`: the new icons. `make check` passes.

## 9. Manual checks

- [ ] 9.1 Manual: on the tablet, walk every screen of the inventory and find Back without looking for it; it is in the same place and the same size each time.
- [ ] 9.2 Manual: hold the tablet as for play (both hands, one hand) and tap Back at the bottom left; is it easy, and is it hit by accident while tapping `Take back` or `Resign` beside it? If not, decide Open question 4 again.
- [ ] 9.3 Manual: in a Lichess game, Back is grey; is it clear how to end the game? Tap it ten times during a game and check that nothing is sent or changed.
- [ ] 9.4 Manual: ghosting — go Home → Play → game → Back → Games → Recent games → viewer → Back several times; check what stays on the screen, above all at the Back button, the group buttons and the inactive/active change at the end of a Lichess game.
- [ ] 9.5 Manual: the touch targets of the narrowest rows (132 px in the viewer with eight buttons, 219 px in the game with six) with a finger and the pen.
- [ ] 9.6 Manual: the icons `back`, `previous`, `next`, `play`, `practice`, `games` are understood at arm's length, and Back's arrow is not mistaken for `Previous`.
