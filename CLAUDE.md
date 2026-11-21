# Life build notes

- Engine in `core/src/lib.rs`: fixed B3/S23 (`next_state`), `Edge::{Wrap, Dead}`, `Life::step` records `changed` indices so the shell draws only those. `neighbours` builds index triples per axis (`None` at a dead edge), no `%`.
- Patterns in `core/src/patterns.rs`; tests check each against known behaviour (Pulsar 48 cells period 3, LWSS period 4, Diehard dies at gen 130, Gosper gun 36/41/46).
- Shell pump runs only when foreground and `App::animating()` (Running and not paused). Speed changes call `pump.set_interval` via `App::interval_ms()`.
- Editor Backspace/F4 returns to Running with the previous pause state; F1 runs.
- Seeds: TRNG gives a u32, `entropy::SimRng` makes the board (cosmetic only).
- Tests: `cd core && cargo test`.
