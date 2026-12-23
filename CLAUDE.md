# Life build notes

- Engine in `core/src/grid.rs`: one bit a cell, 32 cells at a time, any B/S rule (Life passes B3/S23). `Life::step` in `lib.rs` adds the history, the fingerprint and the trail. `neighbours` counts one cell, for the editor and to test the engine against.
- `grid.rs`, `history.rs`, `watch.rs`, `pulse.rs` and `numerals.rs` are shared with `precursor-death` by copy: change both.
- The history must never grow past its room: a doubling `VecDeque` killed the app (512 KB limit).
- `outcome()` is known only at the furthest generation reached, so going back and forward names the same one.
- Patterns in `core/src/patterns.rs`; tests check each against known behaviour (Pulsar 48 cells period 3, LWSS period 4, Diehard dies at gen 130, Gosper gun 36/41/46). `Pattern::small` ones get the board with big cells.
- Shell: `View::Select` is the opening screen and animates too, until `quiet` reaches `SHOW_REST`. Speed changes reach the pump via `App::interval_ms()`.
- Seeds: TRNG (or the date, for today's snowflake) gives a u32, `entropy::SimRng` makes the board.
- Tests: `cd core && cargo test`.
