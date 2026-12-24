# Life

Conway's Game of Life for [Precursor](https://precursor.dev) on the Xous OS: a universe without edges, that you can look at from one cell to the whole of it, and take back to its beginning.

Status: builds against xous-core without warnings, clippy-clean, host tests pass (`cd core && cargo test --release`). It has run on the real Xous in an emulator of the device. **It has never run on a real device.** What changed when: [CHANGELOG.md](CHANGELOG.md).

## What it does

- **It opens with a film**: five cells and one rule, and then the camera pulls back, and back, to 5,242,880 copies and about a billion living cells. None of it is a recording: press Enter and go anywhere in it. After that come a snowflake (today's, the same on every device with its clock set), a random soup, ten classic patterns, and your own drawing. Left and Right choose.
- **No edges.** A pattern gets as much room as it needs. `W` gives you a board instead, with edges that touch or with walls.
- **Leaps.** The engine never works anything out twice, so where there is order it jumps: millions of generations in a second for a glider gun. `L` leaps as far as you say. Where there is chaos it goes step by step, and says so.
- **Zoom** from one cell to a dot that is millions of cells wide. The camera stays with the pattern by itself until you take over.
- **Back in time**, one generation or a hundred, all the way to the beginning.
- **It notices the end**: when everything has died, when the number of cells repeats, and when something grows for ever.
- **Draw your own.** The editor says what the rule will do to the cell under the cursor, drops ready-made patterns, and undoes 40 changes. Your last drawing is kept.
- **Records**: the longest random run, and the ten-cell challenge: draw 10 cells or fewer that go on longest.

## Keys

`∴` opens the system menu and never reaches the app.

| Where | Key | Action |
|---|---|---|
| Opening page | ← → | The next thing |
| | Enter | Watch it closely |
| | `E` | Draw, starting from it |
| | `R` | Another random one, or from the beginning |
| Watching | Space, Enter | Stop and go |
| | `1` to `9` | How fast, from 1 to 320 generations a second. `+` `-` twice as fast or half as fast, and `+` goes on after `9` |
| | `L` | Leap ahead: choose or type how far. Any key stops it |
| | `,` `.` | One generation back, one on |
| | `<` `>` | A hundred back, a hundred on |
| | `Z` `X` | Closer, farther |
| | arrows | Look around |
| | `F` | See everything, and stay with it |
| | `T` | Dots where something once lived |
| | `W` | No edges, edges that touch, walls. It starts again |
| | `R` | From the beginning (soup and snowflakes: a new one) |
| | `E` | Draw |
| Drawing | arrows, Enter | Move; put a cell or take it away |
| | `1` to `9`, `0` | Drop a pattern |
| | `U` `C` | Undo, clear |
| | F1 | Run it |
| Everywhere | `N` | Night or day |
| | `?` | All keys |
| | Backspace, F4 | Back; from the opening page, leave |

## Nothing flashes

Fast flashing of a large area can cause seizures, and Life can flash. Every picture passes a check (`core/src/calm.rs`) before it is shown: no more than a fifth of the screen turns light and dark more than three times in any second. A picture that would do it waits, while the universe goes on. There is no switch for it.

## Storage

PDDB dictionary `life`:

- `best`: the two records, as JSON with a `version`. The same as in 0.1.
- `drawing`: your last drawing in the run length format (RLE) other Life programs read, with its place. Drawings from 0.1 open.
- `looks`: night or day.

What can't be read is left alone, and the app says so when it can't save because of it.

## Limitations

- Never run on a real device.
- Memory ends somewhere: a pattern may cover 400 tiles of 32 by 32 cells, or more if there is enough order in it. When it can't go on, it says so.
- "Settled" is judged by the number of cells: it has to repeat for 240 generations at least, with a period of 60 at most. Two gliders far apart that will meet much later can fool it. If they do meet, it takes the word back.

## Building

```bash
bin/integrate --xous-root ~/xous-core --grade <this folder>
```

Host tests alone: `cd core && cargo test --release`. Pictures without a device: `cargo run --release --example look -- <folder> .1 =first E .100 =later`.

## Layout

```
core/src/field.rs      the engine for chaos: tiles of 32x32 cells, only where something happens
core/src/hash.rs       the engine for order: HashLife in a fixed amount of memory
core/src/universe.rs   both together, and the past
core/src/watch.rs      notices how a run ends
core/src/view.rs       the camera, and drawing cells at any size
core/src/calm.rs       no flashing
core/src/glass.rs      the screen: only what changed is painted
core/src/desk.rs       pages, keys, speed, what is kept
core/src/screens.rs    every page
core/src/{pack,rle,starts,patterns,best,pulse,say,font,picture}.rs
core/tests/            engines against a plain one, old saves, random keys, flashing, memory
src/main.rs, app.rs    GAM registration, pump, painting
```

## Author

Tyler Colby, [Colby's Data Movers, LLC](https://colbysdatamovers.com). Licensed under the Apache License, Version 2.0 (see [LICENSE](LICENSE)).
