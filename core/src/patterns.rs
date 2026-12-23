//! Classic patterns, row-major, 1 = alive.

/// A stampable pattern.
pub struct Pattern {
    pub name: &'static str,
    /// What to watch for, one short line.
    pub about: &'static str,
    pub width: usize,
    pub height: usize,
    pub cells: &'static [u8],
}

impl Pattern {
    /// Small, and staying small: it looks best on the board with big cells.
    pub fn small(&self) -> bool { !matches!(self.name, "Gosper Gun" | "Acorn" | "R-pentomino" | "Diehard") }
}

pub static PATTERNS: &[Pattern] = &[
    Pattern {
        name: "Gosper Gun",
        about: "fires a glider every 30",
        width: 36,
        height: 9,
        cells: &[
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, //
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, //
            1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
            1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
    },
    Pattern {
        name: "Pulsar",
        about: "beats every three generations",
        width: 13,
        height: 13,
        cells: &[
            0, 0, 1, 1, 1, 0, 0, 0, 1, 1, 1, 0, 0, //
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
            1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 1, //
            1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 1, //
            1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 1, //
            0, 0, 1, 1, 1, 0, 0, 0, 1, 1, 1, 0, 0, //
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
            0, 0, 1, 1, 1, 0, 0, 0, 1, 1, 1, 0, 0, //
            1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 1, //
            1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 1, //
            1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 1, //
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
            0, 0, 1, 1, 1, 0, 0, 0, 1, 1, 1, 0, 0,
        ],
    },
    Pattern {
        name: "Acorn",
        about: "seven cells, a whole garden",
        width: 7,
        height: 3,
        cells: &[0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 1, 0, 0, 1, 1, 1],
    },
    Pattern { name: "R-pentomino", about: "five cells, a long explosion", width: 3, height: 3, cells: &[0, 1, 1, 1, 1, 0, 0, 1, 0] },
    Pattern {
        name: "Diehard",
        about: "gone after 130 generations",
        width: 8,
        height: 3,
        cells: &[0, 0, 0, 0, 0, 0, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 1, 1],
    },
    Pattern { name: "Glider", about: "five cells that walk away", width: 3, height: 3, cells: &[0, 1, 0, 0, 0, 1, 1, 1, 1] },
    Pattern { name: "Spaceship", about: "flies sideways", width: 5, height: 4, cells: &[0, 1, 0, 0, 1, 1, 0, 0, 0, 0, 1, 0, 0, 0, 1, 1, 1, 1, 1, 0] },
    Pattern { name: "Blinker", about: "three cells that flip", width: 3, height: 1, cells: &[1, 1, 1] },
    Pattern { name: "Toad", about: "two rows that breathe", width: 4, height: 2, cells: &[0, 1, 1, 1, 1, 1, 1, 0] },
    Pattern { name: "Beacon", about: "two blocks that wink", width: 4, height: 4, cells: &[1, 1, 0, 0, 1, 1, 0, 0, 0, 0, 1, 1, 0, 0, 1, 1] },
];
