# Life build notes

- All logic and every picture come from `core/`; `src/` only moves keys, bytes and boxes.
- Two engines, never both in memory: `field.rs` (step by step) and `hash.rs` (leaps). `universe.rs` chooses. `tests/engines.rs` holds both against a plain stepper in `tests/common`.
- A step of the quadtree either happens or doesn't: on `Full` or `Tired` the universe is unchanged. Everything a step still needs is in `held`, because `find` may collect at any time.
- Going back is a snapshot plus running forward again; nothing is stored per generation.
- Every picture goes through `glass.rs`, which asks `calm.rs`. Never paint past it.
- `font.rs` and `picture.rs` came from precursor-studio.
- Saves: real files of every release in `core/tests/saves/<version>/`; they must open for ever.
- Look at pages with `cargo run --release --example look`.
- `core/src/library.txt` is `name|fact|who|about|cells`. Add a machine only with a fact that `tests/library.rs` measures, and a finder only if it is sure; leave it blank otherwise.
- Files from outside are looked through completely (`files::read`) before anything that is there is given up.
- `src/door.rs` is all there is of the network, and is open only while `Page::Door` is on the screen.
