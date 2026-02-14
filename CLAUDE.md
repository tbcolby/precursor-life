# Conway's Life — Build Notes
## What This Is
Conway's Game of Life cellular automaton for Precursor.
## Key Decisions
- 84x114 grid with 4px cells, toroidal wrapping
- B3/S23 standard rules, run-length cell rendering
- 10 classic patterns including Gosper Glider Gun
- Ticktimer-driven auto-step with adjustable speed
- Cell editor with crosshair cursor
- 3 states: PatternSelect, Running, Editor
