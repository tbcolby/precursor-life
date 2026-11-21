# precursor-life

Conway's Game of Life for [Precursor](https://precursor.dev): B3/S23 on an 84x104 grid of 4-pixel cells, with ten classic patterns, a cell editor and adjustable speed.

## Rules and edges

- **B3/S23**: a dead cell with exactly 3 live neighbours is born; a live cell with 2 or 3 survives; everything else dies.
- **Edge rule is explicit and switchable (W)**: `wrap` is a torus (opposite edges are neighbours); `dead edge` treats everything off the grid as dead, so a Gosper gun's gliders leave instead of eventually hitting the gun. The current edge shows in the status line.
- Two persistent buffers, no allocation per generation; no `%` or division in the step.

## Features

- Patterns: Glider, Blinker, Toad, Beacon, Pulsar, LWSS, R-pentomino, Diehard, Acorn, Gosper Gun; Random (25 % fill, seeded from the TRNG) and Empty (opens the editor).
- Cell editor with a frame cursor. Leaving it keeps the pause state you had.
- Only cells that changed since the last generation are redrawn; the full board is drawn on key presses and when the app comes to the front.
- The pump runs only while the app is in front and a simulation is running (not paused, not in the editor, not in the pattern list). Speed 50 to 1000 ms per generation.
- R resets to the starting pattern; after Random it draws a fresh random board.

## Keys

| Screen | Keys |
|---|---|
| Pattern list | Up/Down pick, Enter start, W toggle edge rule, Backspace or F4 quit |
| Running | Space pause/run, Enter step (paused), Right faster, Left slower, R reset, E editor, W edge rule, Backspace or F4 back to the list |
| Editor | Arrows move, Enter or Space toggle a cell, C clear, F1 run, Backspace or F4 back to the running view (paused state kept) |

The menu key (centre of the D-pad) is consumed by Xous and never reaches the app.

## Storage

None. Nothing is saved.

## Limitations

- Layout (the 416-pixel board plus status line) has not been checked on a device. Renode capture not yet run: `capture.py` is written but not executed; verification so far is the hosted build, clippy, lint and host tests.
- 4-pixel cells only; a 2-pixel grid is not offered.
- The status line is a single line of small text and may be cut off on narrow glyph widths.

## Building

```bash
bin/integrate --xous-root ~/xous-core --grade ~/Dev/precursor/precursor-life
```

Host tests alone: `cd core && cargo test`.

## Layout

```
core/src/lib.rs        B3/S23 engine, edge rules, seeding, changed-cell list
core/src/patterns.rs   pattern tables
core/src/tests.rs      rule truth table, still lifes, blinker/glider/pulsar/LWSS/Diehard/Gosper gun, wrap vs dead edge
src/main.rs, app.rs    GAM registration, pump speed/focus control, keys, drawing
capture.py             Renode capture sequence (not yet run)
```

Game of Death (`precursor-death`) runs the same kind of grid with arbitrary B/S rules; each app keeps its own engine in its own `core/`. A shared grid engine is a candidate for `precursor-appkit-core`.

## Author

Tyler Colby, [Colby's Data Movers, LLC](https://colbysdatamovers.com). Licensed under the Apache License, Version 2.0 (see [LICENSE](LICENSE)).
