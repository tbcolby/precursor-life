# Life: for whoever works on it next

What the app does and how to use it is in [README.md](README.md), what changed when in [CHANGELOG.md](CHANGELOG.md). This is how it is made.

## Shape

- `core/` (`life-core`, no Xous) holds all logic and draws every page into a one-bit picture. `src/` moves keys, bytes, boxes and sockets, and nothing else.
- A picture reaches the screen only through `core/src/glass.rs`, which asks `calm.rs` whether it would flash.
- Three engines, one in memory at a time: `field.rs` goes step by step, `hash.rs` leaps (HashLife), `grid.rs` is for more than two kinds of cells. `universe.rs` chooses, and keeps the past.
- The rule (`rule.rs`) belongs to `Desk` and is handed on by `again`. A `Pack` of a grid has its layers of bits stacked, `grid::LAYER` rows apart: use `grid::flat` for its bounds.
- `census.rs` is the microscope. It cuts the board into things and watches each on a `Slide`; `known.rs` is made by the ignored test `the_table_is_written`: run it two or three times when the library or the census changes, for it depends on itself.

- `sound.rs` makes a `Score` of the picture of cells that `view::draw` returns, and `Band` makes samples of it. `src/sound.rs` hands them to the codec from a thread that is there only while there is sound. The line on the screen is at the step that is heard, not the one that was worked out last.

## Rules that hold

- **Nothing flashes.** Three changes of brightness and back in a second, over a fifth of the screen, is the limit, and a swap of a large part between light and dark happens once a second at most. There is no way around `glass.rs`.
- **Memory: under 300 KB together**, screens, files and the door's thread included. `core/tests/memory.rs` counts every byte. While the door is open the universe rests in a small quadtree (`Universe::rest`), and while there is sound it has a `SNUG_ROOM` (`Universe::have`), because the speaker's thread takes 96 KB: the codec's library copies 16 KB by value more than once. If the room is too small the sound goes, never the universe.
- **Nothing on the screen is believed.** Facts in `library.txt` are measured by a test, and what `worlds.txt` says by `tests/rules.rs`. A finder is named only if it is sure.
- **Sound is off when the app opens**, never past `Settings::peak` and never faster than `Settings::pace`, whatever the universe does.
- **Every save ever made opens.** One real shelf of each release is in `core/tests/saves/`; the ignored test `keep_the_saves_of_this_version` writes the next.
- **A file from outside changes nothing** until it has been read to its end.
- **One `NetManager`, for as long as the app runs** (`src/door.rs`). Dropping it cuts the connection that the standard library's sockets share.
- What the quadtree has learned holds for one rule: `Hash::set_rule` forgets it. B0 is refused everywhere, because an empty square has to stay empty.
- A step of the quadtree happens or doesn't. What it still needs is in `held`, because `find` may collect at any moment.
- Pictures a second are new pictures, not refreshes of the display.

## Before a release

`cargo test --release` in `core/`, clippy with `--all-targets`, the toolkit's `bin/lint` and `bin/integrate --grade`, and every new page looked at as a picture (`cargo run --release --example look`). Speed and memory go into the changelog if they moved, with how they were measured. The version is in both `Cargo.toml` files.
