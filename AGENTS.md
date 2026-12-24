# Life: for whoever works on it next

What the app does and how to use it is in [README.md](README.md), what changed when in [CHANGELOG.md](CHANGELOG.md). This is how it is made.

## Shape

- `core/` (`life-core`, no Xous) holds all logic and draws every page into a one-bit picture. `src/` moves keys, bytes, boxes and sockets, and nothing else.
- A picture reaches the screen only through `core/src/glass.rs`, which asks `calm.rs` whether it would flash.
- Two engines, never both in memory: `field.rs` goes step by step, `hash.rs` leaps (HashLife). `universe.rs` tries both, chooses, and keeps the past.

## Rules that hold

- **Nothing flashes.** Three changes of brightness and back in a second, over a fifth of the screen, is the limit, and a swap of a large part between light and dark happens once a second at most. There is no way around `glass.rs`.
- **Memory: under 300 KB together**, screens, files and the door's thread included. `core/tests/memory.rs` counts every byte. While the door is open the universe rests in a small quadtree (`Universe::rest`).
- **Nothing on the screen is believed.** Facts in `library.txt` are measured by a test. A finder is named only if it is sure.
- **Every save ever made opens.** One real shelf of each release is in `core/tests/saves/`; the ignored test `keep_the_saves_of_this_version` writes the next.
- **A file from outside changes nothing** until it has been read to its end.
- **One `NetManager`, for as long as the app runs** (`src/door.rs`). Dropping it cuts the connection that the standard library's sockets share.
- A step of the quadtree happens or doesn't. What it still needs is in `held`, because `find` may collect at any moment.
- Pictures a second are new pictures, not refreshes of the display.

## Before a release

`cargo test --release` in `core/`, clippy with `--all-targets`, the toolkit's `bin/lint` and `bin/integrate --grade`, and every new page looked at as a picture (`cargo run --release --example look`). Speed and memory go into the changelog if they moved, with how they were measured. The version is in both `Cargo.toml` files.
