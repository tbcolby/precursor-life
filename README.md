# precursor-life

Conway's Game of Life for [Precursor](https://precursor.dev). It opens on a living board and changes to the next pattern by itself; press a key when you want to join in. You can stop time and walk it back.

## What you can do

- **Watch.** The opening screen plays thirteen things in turn: a snowflake (today's, the same on every device with its clock set), a random soup, ten classic patterns, and your own drawing. Left and Right choose. Left alone for about 24 seconds it moves on; after ten minutes it rests.
- **Go back in time.** Pause, then Left steps back and Right steps forward. A quiet pattern can go back hundreds of generations, a full board about forty (the history has 64 KB).
- **Leap.** Up jumps a hundred generations ahead at once, or to the end if that comes first.
- **See the trail.** An empty square where something once lived keeps a small dot, so a glider leaves a path and an explosion a cloud. T switches it.
- **Read the pulse.** Generation, population and a chart of the last 132 generations, drawn like a heart monitor.
- **Draw your own.** The editor says what the rule will do to the cell under the cursor, drops ready-made patterns with the keys 1 to 9 (and 0 for the tenth), and undoes 30 changes. Your last drawing is kept.
- **Beat your records.** The app notices when everything has died or the board repeats (any period up to 64) and says at which generation. It keeps the longest random run, and the ten-cell challenge: draw 10 cells or fewer that last longest. A glider circling a wrapped board for ever is not called an end; try dead edges.

## Rules and edges

- **B3/S23**: a dead cell with exactly 3 live neighbours is born; a live cell with 2 or 3 survives; everything else dies.
- **The edge is explicit (W)**: `wrap` is a torus (opposite edges are neighbours); `dead edge` treats everything off the board as dead, so a Gosper gun's gliders leave instead of eventually hitting the gun.
- Boards are 84x104 cells of 4 pixels; small patterns use 42x52 cells of 8 pixels.

## Keys

| Screen | Keys |
|---|---|
| Opening screen | Left/Right (or Up/Down) choose, Enter watch, E change it, R another random one, W edge rule, Backspace or F4 leave |
| Running | Space pause/run, Right/Left faster and slower (1 to 133 generations a second), Up a hundred generations ahead, R start over (the same pattern or drawing, or a new random board), E editor, T trail, W edge rule, Backspace or F4 back |
| Paused | Left one generation back, Right or Enter one forward, the rest as above |
| Editor | Arrows move, Enter or Space toggle a cell, 1 to 9 and 0 drop a pattern, U undo, C clear, F1 run, Backspace or F4 done (still paused if it was). A changed board starts again at generation 0 |

The menu key (centre of the D-pad) is consumed by Xous and never reaches the app.

## How it stays quick

- 32 cells are stepped at once: neighbours are counted with a few additions of single bits (`core/src/grid.rs`). A generation takes about 0.2 ms on the device's processor, down from 10 ms.
- A step leaves behind which cells changed, and only those are painted, as joined runs.
- The numbers and the chart are rectangles, not text, so a counter costs a few pixels.
- Measured in an emulator that counts instructions, for a random soup: about 40 ms of work a frame, most of it painting the cells that changed. That was 63 ms, without the chart. Real hardware is slower.
- The pump runs only while the app is in front and something moves.

## Storage

PDDB dictionary `life`: `best`, the two records, as JSON with a `version` (if it can't be read it is left alone), and `drawing`, your last drawing in the run length format (RLE) other Life programs read.

## Limitations

- **Not tested on a real device.** It has been run on Xous in an emulator, with host tests for everything in `core/`.
- Your drawing is one board; there is no shelf of them.

## Building

```bash
bin/integrate --xous-root ~/xous-core --grade ~/Dev/precursor/precursor-life
```

Host tests alone: `cd core && cargo test`.

## Layout

```
core/src/lib.rs        the board, edge rules, seeding, going back
core/src/grid.rs       the word-at-a-time B/S engine
core/src/history.rs    what each generation changed, in a fixed amount of memory
core/src/watch.rs      notices when a board has died or repeats
core/src/pulse.rs      the population chart
core/src/numerals.rs   digits and a star made of rectangles
core/src/rle.rs        drawings as text
core/src/patterns.rs   pattern tables
core/src/best.rs       records
core/src/tests.rs      rule truth table, engine against cell-by-cell counting, known patterns, history, records
src/main.rs, app.rs    GAM registration, pump speed/focus control, keys, drawing
capture.py             Renode capture sequence (not yet run)
```

Game of Death (`precursor-death`) runs the same grid with arbitrary B/S rules; `grid.rs`, `history.rs`, `watch.rs`, `pulse.rs` and `numerals.rs` are the same files there.

## Author

Tyler Colby, [Colby's Data Movers, LLC](https://colbysdatamovers.com). Licensed under the Apache License, Version 2.0 (see [LICENSE](LICENSE)).
