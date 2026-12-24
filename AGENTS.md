# Life: for whoever works on it next

What the app does and how to use it is in [README.md](README.md), what changed when in [CHANGELOG.md](CHANGELOG.md). This is how it is made.

## Shape

- `core/` (`life-core`, no Xous) holds all logic and draws every page into a one-bit picture. `src/` moves keys, bytes, boxes and sockets, and nothing else.
- A picture reaches the screen only through `core/src/glass.rs`, which asks `calm.rs` whether it would flash.
- Three engines, one in memory at a time: `field.rs` goes step by step, `hash.rs` leaps (HashLife), `grid.rs` is for more than two kinds of cells, and for every world of 160 by 200. `universe.rs` chooses, and keeps the past.
- The rule (`rule.rs`) belongs to `Desk` and is handed on by `again`. A `Pack` of a grid has its layers of bits stacked, `grid::LAYER` rows apart: use `grid::flat` for its bounds.
- `census.rs` is the microscope. It cuts the board into things and watches each on a `Slide`; `known.rs` is made by the ignored test `the_table_is_written`: run it two or three times when the library or the census changes, for it depends on itself.

- `sound.rs` makes a `Score` of the picture of cells that `view::draw` returns, and `Band` makes samples of it. `src/sound.rs` hands them to the codec from a thread that is there only while there is sound. The line on the screen is at the step that is heard, not the one that was worked out last.

- `machines.rs`: every gun has the same phase and stands on a lattice of 30 cells, so a stream shifted by one step is the same stream (a glider needs 4 generations for a cell, a gun 30 for a glider, and 4 times 30 is a multiple of 30). That is why every crossing is clean. A mouth is opened and closed only at generation 26 of 30 (`TURN`), see `Desk::turn_switches`. The layouts in `BUILT` came from a search; the tests run each of them with every setting.
- `computer.rs`: works on one bit after the other, 42 generations a bit, 14 bits a word, four words round the memory. The layout (`computer.rle`) and when each tape is read (`TAPES`) came from a search outside of this repository that placed the gates, routed the wires and brought every loop to its length: move one cell and it computes nonsense. `program.rs` turns lines into one `Order` for each word; a stored word can be read again a round later, and a test counts for later words only. `tests/computer.rs` holds the cells against `Program::plain`. Nothing on the page is worked out beside the cells: the four numbers are read from one cell as they pass (`PROBE`).
- `puzzles.rs`: a puzzle is judged by `Puzzle::judge` at one generation, which `Desk::stop_before` never lets a leap jump over, or by the watch's outcome. `Universe::plain` keeps it on the tile field, so that every generation is seen. Each has one `way`, run by a test through the real keys.
- `hunt.rs` runs boards on a `Slide` and lets `census.rs` name what is left. It holds memory only while its page is open.
- `src/helper.rs` starts a thread on a stack from the app's heap. The heap never shrinks on Xous, so what a leap once needed lies idle: `Universe::aside` moves the engine out of the way, so that there is one piece large enough.

## Rules that hold

- **Nothing flashes.** Three changes of brightness and back in a second, over a fifth of the screen, is the limit, and a swap of a large part between light and dark happens once a second at most. There is no way around `glass.rs`.
- **Memory: at most 285 KB of pages** above what is there before the app begins, threads included. `core/tests/memory.rs` counts every byte asked for on a Mac (limit 290, with stacks and longer pointers). What counts is what Xous hands out: a page is taken when it is first touched, in the heap and in stacks, and never comes back from the heap. While the door is open the universe rests in a small quadtree (`Universe::rest`), and while there is sound it has a `SNUG_ROOM` (`Universe::have`), because the speaker's thread takes 88 KB: the codec's library copies 16 KB by value more than once. What must be large and in one piece finds room only if nothing small lies in the middle: hence `small.rs`, the app's allocator, and `Desk::aside`, which moves what is kept out of the way. Count the adder with sound and the door with sound when anything here changes: they are the worst. If the room is too small the sound goes, never the universe.
- **Nothing on the screen is believed.** Facts in `library.txt` are measured by a test, and what `worlds.txt` says by `tests/rules.rs`. A finder is named only if it is sure.
- **Sound is off when the app opens**, never past `Settings::peak` and never faster than `Settings::pace`, whatever the universe does.
- **Every save ever made opens.** One real shelf of each release is in `core/tests/saves/`; the ignored test `keep_the_saves_of_this_version` writes the next.
- **A file from outside changes nothing** until it has been read to its end.
- **No thread is forgotten.** One that hasn't ended is kept in `door::LEAVING` until it has: its stack is 48 KB. The network can take 20 seconds to close a connection.
- **What couldn't be saved is said** on whatever page the key leads to (`Desk::trouble`), and `tests/long.rs` checks that it is drawn.
- **One `NetManager`, for as long as the app runs** (`src/door.rs`). Dropping it cuts the connection that the standard library's sockets share.
- What the quadtree has learned holds for one rule: `Hash::set_rule` forgets it. B0 is refused everywhere, because an empty square has to stay empty.
- A step of the quadtree happens or doesn't. What it still needs is in `held`, because `find` may collect at any moment.
- Pictures a second are new pictures, not refreshes of the display.

## Before a release

`cargo test --release` in `core/`, clippy with `--all-targets`, `LONG=20 cargo test --release --test long worlds endless` (a quarter of an hour), the toolkit's `bin/lint` and `bin/integrate --grade`, and every new page looked at as a picture (`cargo run --release --example look`). Speed and memory go into the changelog if they moved, with how they were measured. The version is in both `Cargo.toml` files.
