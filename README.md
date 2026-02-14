# Conway's Life

Conway's Game of Life cellular automaton for the [Precursor](https://precursor.dev) handheld, with 10 classic patterns, cell editor, and adjustable speed on the 336x536 monochrome 1-bit display.

## Features

- **B3/S23 rules** — Standard Conway's Game of Life with toroidal wrap
- **84x114 grid** — 4px cells on the monochrome display
- **10 classic patterns** — Glider, Blinker, Toad, Beacon, Pulsar, LWSS, R-pentomino, Diehard, Acorn, Gosper Gun
- **Cell editor** — Draw patterns with crosshair cursor
- **Random fill** — ~25% density random seeding
- **Adjustable speed** — 50ms to 1000ms per generation
- **Pause & step** — Single-step through generations
- **Generation/population counter** — Live stats in header

## Architecture

- `grid.rs` — Grid struct, B3/S23 step, toroidal neighbors, pattern stamps, random fill
- `app.rs` — 3-state machine (PatternSelect → Running ↔ Editor)
- `ui.rs` — Run-length cell rendering, crosshair editor, pattern menu
- `main.rs` — Xous event loop with ticktimer auto-step

## Controls

| Key | Action |
|-----|--------|
| Up/Down | Browse patterns / Move cursor |
| Enter | Start / Toggle cell / Step (paused) |
| Space | Pause/Resume / Toggle cell |
| Left/Right | Adjust speed / Move cursor |
| E | Open editor |
| R | Reset pattern |
| C | Clear grid (editor) |
| Backspace | Run from editor |
| Menu (∴) | Back/Quit |

---

## Development

This app was developed using the methodology described in [xous-dev-toolkit](https://github.com/tbcolby/xous-dev-toolkit) — an LLM-assisted approach to Precursor app development on macOS ARM64.

---

## Author

Made by Tyler Colby — [Colby's Data Movers, LLC](https://colbysdatamovers.com)

Contact: [tyler@colbysdatamovers.com](mailto:tyler@colbysdatamovers.com) | [GitHub Issues](https://github.com/tbcolby/precursor-life/issues)

---

## License

Licensed under the Apache License, Version 2.0.

See [LICENSE](LICENSE) for the full text.
