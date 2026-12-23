# precursor-life

Conway's Game of Life for [Precursor](https://precursor.dev): B3/S23 on an 84x104 grid of 4-pixel cells, with random snowflakes, ten classic patterns, a cell editor and a small challenge.

## Rules and edges

- **B3/S23**: a dead cell with exactly 3 live neighbours is born; a live cell with 2 or 3 survives; everything else dies.
- **Edge rule is explicit and switchable (W)**: `wrap` is a torus (opposite edges are neighbours); `dead edges` treats everything off the grid as dead, so a Gosper gun's gliders leave instead of eventually hitting the gun. The current edge shows under the board.
- Two persistent buffers, no allocation per generation; no `%` or division in the step.

## Features

- **Snowflake**: a random patch mirrored eight ways, so it unfolds symmetrically. A new one every time.
- **Random soup**: 25 % of the cells alive, seeded from the TRNG.
- Patterns: Gosper Gun, Pulsar, Acorn, R-pentomino, Diehard, Glider, Spaceship (LWSS), Blinker, Toad, Beacon.
- **Draw your own**: a cell editor that says what the rule will do to the cell under the cursor.
- **It notices the end**: when everything has died, or the board starts repeating (any period up to 64), it says so and at which generation. A glider circling a wrapped board for ever is not called an end; try dead edges.
- **Records**: the longest random run, and the ten-cell challenge (draw 10 cells or fewer that last longest).
- Only cells that changed since the last generation are redrawn; the full board is drawn on key presses and when the app comes to the front.
- The pump runs only while the app is in front and a simulation is running. Speed 50 to 1000 ms per generation.

## Keys

| Screen | Keys |
|---|---|
| Pattern list | Up/Down pick, Enter start, W toggle edge rule, Backspace or F4 quit |
| Running | Space pause/run, Enter step (paused), Right faster, Left slower, R start over (the same pattern or drawing, or a new random board), E editor, W edge rule, Backspace or F4 back to the list |
| Editor | Arrows move, Enter or Space toggle a cell, C clear, F1 run, Backspace or F4 back to the running view (paused state kept). A changed board starts again at generation 0 |

The menu key (centre of the D-pad) is consumed by Xous and never reaches the app.

## Storage

One key, `best`, in the PDDB dictionary `life`: the two records, as JSON with a `version`. If it can't be read it is left alone. Boards and drawings are not saved.

## Limitations

- Layout (the 416-pixel board plus four lines of text) has not been checked on a device. Renode capture not yet run: `capture.py` is written but not executed; verification so far is the hosted build, clippy, lint and host tests.
- 4-pixel cells only; a 2-pixel grid is not offered.

## Building

```bash
bin/integrate --xous-root ~/xous-core --grade ~/Dev/precursor/precursor-life
```

Host tests alone: `cd core && cargo test`.

## Layout

```
core/src/lib.rs        B3/S23 engine, edge rules, seeding, changed-cell list
core/src/patterns.rs   pattern tables
core/src/watch.rs      notices when a board has died or repeats
core/src/best.rs       records
core/src/tests.rs      rule truth table, still lifes, blinker/glider/pulsar/LWSS/Diehard/Gosper gun, wrap vs dead edge
src/main.rs, app.rs    GAM registration, pump speed/focus control, keys, drawing
capture.py             Renode capture sequence (not yet run)
```

Game of Death (`precursor-death`) runs the same kind of grid with arbitrary B/S rules; each app keeps its own engine in its own `core/`. A shared grid engine is a candidate for `precursor-appkit-core`.

## Author

Tyler Colby, [Colby's Data Movers, LLC](https://colbysdatamovers.com). Licensed under the Apache License, Version 2.0 (see [LICENSE](LICENSE)).
