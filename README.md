# Life

Conway's Game of Life for [Precursor](https://precursor.dev) on the Xous OS: a universe without edges, that you can look at from one cell to the whole of it, and take back to its beginning.

Status: builds against xous-core without warnings, clippy-clean, host tests pass (`cd core && cargo test --release`). It has run on the real Xous in an emulator of the device, the page for files too, with a small network inside the emulator. **It has never run on a real device.** What changed when: [CHANGELOG.md](CHANGELOG.md).

![Eight of its pages: the film, the snowflake of the day, the library, another rule, the adder made of gliders, a puzzle, the computer made of cells and a program for it](docs/pages.png)

Pictures from the code that draws the screen, on a computer.

## What it does

- **It opens with a film**: five cells and one rule, and then the camera pulls back, and back, to 5,242,880 copies and about a billion living cells. None of it is a recording: press Enter and go anywhere in it. After that come a snowflake (today's, the same on every device with its clock set), a random soup, ten classic patterns, and your own drawing. Left and Right choose.
- **No edges.** A pattern gets as much room as it needs. `W` gives you a board instead.
- **The library**: 140 machines, found by name or by what they do (`gun`, `ship c/7`, `period 5`, `1970`), each alive below the list, with who found it and when if that is sure. A test runs every one of them and measures what is written about it.
- **The microscope**: `I` lists what is on the board, by name, with how many, period and speed, and frames each one. What it says is measured there and then. Enter takes one out alone.
- **Files**: RLE, .cells and .mc (macrocell), in and out, through a small web page in your own network. A damaged file is refused with a sentence that says what is wrong with it. `S` keeps what you see on your own shelf.
- **Other rules**: `U` shows 21 of them, alive, and lets you make your own: with how many neighbors a cell is born and lives on, and whether it fades before it goes. Worlds can be endless, a board with walls, a ring, or wrapped with or without a twist (`W`).
- **Machines**: press `K`. Logic made of gliders: gates, a clock and an adder whose switches you turn while it runs, and a bench to take them apart and wire your own.
- **A computer made of cells**: press `C`. 3,953 cells of wire hold a memory for four numbers, an adder and decisions, and work out a program you type. `Z` shows each light on its way.
- **Puzzles**: press `Q`. Twelve of them, from four cells that stand still to seven that go on for 5,000 generations. Any solution counts, also one nobody thought of.
- **The hunt**: press `H` and leave the device on the table. It runs small random boards one after the other and keeps everything that beats or flies.
- **Sound**: press `P` and the universe plays. A line goes over the sky, and what lives under it sounds like small bells, high above and low below, over a slow heartbeat. It is off until you ask for it, and never louder or faster than you set it.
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
| | `M` | The library (`/` does the same) |
| | `U` | Other rules |
| | `K` | Machines made of gliders |
| | `C` | The computer |
| | `Q` | Puzzles |
| | `H` | The hunt |
| | `P` | Watch it, with sound |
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
| | `W` | No edges, edges that touch, walls, a ring, twisted. It starts again |
| | `U` | Other rules, and make your own |
| | `R` | From the beginning (soup and snowflakes: a new one) |
| | `E` | Draw |
| | `M` | The library (`/` does the same) |
| | `S` | Keep it on your shelf, as it is now |
| | `I` | The microscope: what is on the board? |
| | `P` | Sound, and how loud and how fast |
| | `G` | Files, to and from a computer |
| Sound | ↑ ↓ | Louder, softer |
| | ← → | A slower or a faster line |
| | Space, `P` | Off and on |
| | Enter | Back to watching, with the sound as it is |
| Microscope | ↑ ↓ | Another kind |
| | ← → | One after the other |
| | Enter | Take it out alone. Backspace brings you back |
| | `Z` `X` `F` | Closer, farther, all of them |
| Other rules | ↑ ↓ | Choose |
| | ← → | What it begins with: its own, random cells, your board |
| | Enter | Run it, or change your own |
| | `E` | Make your own from it |
| | `R` | Other random cells |
| Making one | arrows | Move |
| | Space, or a digit | On and off; in the last row, how many kinds of cells |
| | Enter | Run it |
| Machines | ↑ ↓, Enter | Choose, run it |
| | `E` | Take it apart: it becomes your own |
| | `A` `B` `C` | While it runs: turn a switch |
| The bench | arrows | Go from place to place |
| | `G` | A gun |
| | `A` `B` `C` | A gun with a switch; the same letter again: it shoots while that is off |
| | `O` `L` | An eater; an eater with a lamp |
| | `T`, Space | Turn |
| | `D` `U` | Take away, undo |
| | Enter | Run it |
| The computer | ↑ ↓, Enter | Choose a program, run it |
| | `E` | Change it: it becomes your own |
| | Space, `.` | Stop and go, one generation |
| | `1` to `9`, `+` `-` | How fast |
| | `Z` `X`, arrows | Closer, all of it, look around |
| | `R` | Again |
| Your program | letters, Enter, arrows | Type |
| | F1 | Run it |
| | F4 | Back |
| A puzzle | arrows, Enter | Move; put a cell or take it away |
| | F1 | Run it |
| | `H`, then `S` | A hint, one way to do it |
| | `C` | Clear |
| The hunt | ↑ ↓, Enter | What it found; take it out alone |
| | Backspace | Stop; all finds are kept |
| Library | letters | Find |
| | ↑ ↓ ← → | Choose, one or eight at a time |
| | Enter | Open |
| | F1 | Files, to and from a computer |
| | F2, twice | Throw one of your own away |
| Drawing | arrows, Enter | Move; put a cell or take it away |
| | `1` to `9`, `0` | Drop a pattern |
| | `U` `C` | Undo, clear |
| | F1 | Run it |
| Everywhere | `N` | Night or day |
| | `?` | All keys |
| | Backspace, F4 | Back; from the opening page, leave |

## Nothing flashes

Fast flashing of a large area can cause seizures, and Life can flash. Every picture passes a check (`core/src/calm.rs`) before it is shown: no more than a fifth of the screen turns light and dark more than three times in any second. A change of a large part from light to dark, as from night to day, comes once a second at most. A picture that would do more waits, while the universe goes on, and then shows what was wanted last. There is no switch for it.

## The sound

Eight volumes and six tempos, from one and a half steps a second to six. The volume is the largest sample there can be, and the tempo is that of the line, not of the universe: at 320 generations a second it is as calm as at one. Tests hold it to both. It plays wherever something is alive on the screen, and is silent while you draw, look through the microscope or have the page for files open, and when the universe stands still. How loud it is in your room also depends on the device: begin softly with headphones.

The thread that plays needs 88 KB, and gets it out of what the app already has. A pattern that needs that much itself goes first: the sound switches itself off and says so.

## Storage

PDDB dictionary `life`:

- `best`: the two records, as JSON with a `version`. The same as in 0.1.
- `drawing`: your last drawing in the run length format (RLE) other Life programs read, with its place and its rule. Drawings from 0.1 open.
- `looks`: night or day.
- `sound`: volume and tempo, as JSON with a `version`. Not whether it is on: it never is when Life opens.
- `machine`: the machine you wired, one part on a line.
- `program`: the program you typed, as text.
- `puzzles`: for each puzzle your cells and the fewest it was solved with, as JSON with a `version`.
- `hunt`: the number of boards and up to 48 finds, each with one of its kind as RLE; JSON with a `version`.
- `rule`: the rule you made last, such as `B3/S23` or `B2/S/3`.
- `mine`: the list of your shelf, as JSON with a `version`, and `mine-0`, `mine-1` and so on: what is on it, as RLE or as a macrocell file. Up to 100, each up to 32 KB.

What can't be read is left alone, and the app says so when it can't save because of it.

## Files, and the network

`G` (F1 in the library) opens a web page at an address with a random word in it, for others in the same network. It gives out the pattern as it is now, and takes one file. It is plain HTTP: whoever can listen to your network can read along. It is there only while its page is on the screen, and shuts when a file has come in or you go back. Nothing else in Life uses the network.

Read: RLE with up to eight kinds of cells, .cells and .mc with two, up to 32 KB, for rules that count eight neighbors (`B36/S23`, `23/36`, `B2/S/3`). A .cells file from here has a line `!Rule:` if it isn't for Life. Comments are not kept, only the name. An .mc file may hold more cells than anybody could list; it still leaps, but it can't be drawn in.

## The computer's language

```
b = 1             all four names (a b c d) begin at 0
loop              all below this line again and again
c = a + b - 7     names and numbers up to 8191, plus and minus
if c > 100 then a = 0     also >= < <=
# a remark
```

Up to 14 lines of 30 letters. Past 8191 a number goes on at -8192. There is no `*`: the samples show how to multiply, divide and take a root by adding. Life reads the program and puts its bits on the ends of nine wires; the memory, the adder, the sum and `if` are cells.

## Limitations

- Never run on a real device.
- Memory ends somewhere: a pattern may cover 352 tiles of 32 by 32 cells, or more if there is enough order in it. When it can't go on, it says so.
- The microscope looks at up to 2,000 blocks of 8 by 8 cells, and otherwise at what is in view. It frames 600 things. Puffers, rakes and guns with a beat over 130 are "Still changing" to it. It watches each thing alone: what will happen when two of them meet it doesn't say.
- Very crowded worlds are painted in strips: a new picture is about half of the sky then, and the next one the other half.
- The hunt goes on only while its page is open and Life is in front. It gives up boards that haven't settled after 3,000 generations, and what flies out of 160 by 160 cells is gone.
- The bench has 49 by 49 places and room for 64 parts, and three switches.
- Worlds in which cells fade have 160 by 200 cells, and are worked out whole, step by step. Rules in which a cell is born without neighbors don't run.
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
core/src/grid.rs       the engine for cells that fade
core/src/rule.rs       births, survivors, kinds of cells
core/src/machines.rs   logic made of gliders: parts, the lattice, those built in
core/src/wire.rs       cells that are wire, and lights on them
core/src/computer.rs   the computer: where its wires are (computer.rle), and its tape
core/src/program.rs    its language, and what goes on the tape
core/src/puzzles.rs    twelve puzzles, and what decides them
core/src/hunt.rs       random boards, and what is left of them
core/src/worlds.rs     rules worth a look (worlds.txt)
core/src/universe.rs   all together, and the past
core/src/watch.rs      notices how a run ends
core/src/view.rs       the camera, and drawing cells at any size
core/src/calm.rs       no flashing
core/src/glass.rs      the screen: only what changed is painted
core/src/library.rs    famous machines (library.txt), and finding them
core/src/census.rs     the microscope: cuts the board into things and finds out what they do
core/src/slide.rs      the small board on which they are watched
core/src/known.rs      what the library's machines look like, made by a test
core/src/files.rs      RLE, .cells and .mc, in and out
core/src/away.rs       the web page for files, without sockets
core/src/sound.rs      what is seen as a score, and the score as samples
core/src/desk.rs       pages, keys, speed, what is kept
core/src/desk/play.rs  the pages of puzzles and hunt
core/src/desk/compute.rs   the pages of the computer
core/src/screens.rs    every page, those of the computer in screens/wires.rs
core/src/small.rs      a place of their own for small pieces of memory
core/src/{pack,rle,starts,patterns,best,pulse,say,font,picture}.rs
core/tests/            engines against a plain one, old saves, random keys, flashing, memory
src/main.rs, app.rs    GAM registration, pump, painting
src/door.rs            the sockets for the web page
src/helper.rs          threads whose stack is part of the app's own heap
src/sound.rs           the thread that hands samples to the codec
```

## Author

Tyler Colby, [Colby's Data Movers, LLC](https://colbysdatamovers.com). Licensed under the Apache License, Version 2.0 (see [LICENSE](LICENSE)).
