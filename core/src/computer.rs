//! A computer made of cells: four thousand cells of wire, in which electrons are the
//! ones of binary numbers. It works on one bit after the other. The memory is a loop of
//! wire in which four numbers go round and round, as in the first computers, whose
//! numbers were sound running through mercury. A second loop holds the sum, one adder
//! does all the work, and a third one, tiny, remembers what `if` found out.
//!
//! The only thing from outside is the punched tape: at the ends of nine wires electrons
//! are put in, as the program says. All that is computed is computed by the cells.

use crate::pack::Pack;
use crate::program::{Order, Program, Reader, BITS, NAMES};
use crate::rle;
use crate::wire::{Board, Cell};

/// Where the wires are. Placed and tuned by a search: every loop has exactly the length
/// it needs, and no two wires cross.
const WIRES: &str = include_str!("computer.rle");

/// Generations from one bit to the next.
pub const BEAT: u32 = 42;
/// And from one word to the next.
pub const WORD: u32 = BEAT * BITS;

/// The end of a wire where the tape is read: where it is, and how many generations after
/// the first bit of a word comes out of the memory.
struct Tape {
    x: i32,
    y: i32,
    late: u32,
    /// Is there an electron for this bit?
    says: fn(&Order, u32) -> bool,
}

const TAPES: [Tape; 9] = [
    // Nothing is read: what comes out of the memory is held back.
    Tape { x: 125, y: 75, late: 0, says: |o, _| !o.read },
    // A number of the program, or all ones to turn round what is read.
    Tape { x: 110, y: 55, late: 16, says: |o, i| o.add >> i & 1 == 1 },
    // Forget the sum.
    Tape { x: 107, y: 44, late: 18, says: |o, _| o.clear },
    // Nothing is carried from one word to the next.
    Tape { x: 84, y: 57, late: 41, says: |_, i| i == 0 },
    // A one for every bit, to make "not" from.
    Tape { x: 57, y: 80, late: 635, says: |_, _| true },
    // Nothing is stored.
    Tape { x: 51, y: 70, late: 617, says: |o, _| !o.store },
    // Store only if the last test said so.
    Tape { x: 62, y: 63, late: 595, says: |o, _| o.only },
    // Forget the last test, and
    Tape { x: 44, y: 45, late: 598, says: |o, i| i == 0 && o.test },
    // let the first bit of the sum say how this one went.
    Tape { x: 71, y: 45, late: 613, says: |o, i| i == 0 && o.test },
];

/// Where one can see what comes out of the memory, and when the first bit does.
const PROBE: (i32, i32, u32) = (122, 77, 0);

/// Orders that are still on their way in.
const KEEP: usize = 4;

pub struct Computer {
    pub board: Board,
    pub reader: Reader,
    /// The last ones, by the number of their word.
    orders: [Order; KEEP],
    /// How many generations until each tape is read again. Before the first word there is
    /// nothing on it.
    waits: [u32; TAPES.len()],
    /// The word that comes out of the memory, bit by bit, and all four as they were last seen.
    coming: u32,
    pub memory: [i32; NAMES.len()],
}

impl Computer {
    pub fn new(program: Program) -> Computer {
        Computer { board: Board::new(&wires()), reader: Reader::new(program), orders: [Order::default(); KEEP], waits: std::array::from_fn(|i| TAPES[i].late), coming: 0, memory: [0; 4] }
    }

    /// One generation.
    pub fn step(&mut self) {
        let t = self.board.age as u32 % (WORD * KEEP as u32);
        if t % WORD == 0 {
            // This word is asked for a while before it is needed.
            self.orders[(t / WORD) as usize] = self.reader.order();
        }
        for (tape, wait) in TAPES.iter().zip(&mut self.waits) {
            if *wait > 0 {
                *wait -= 1;
                continue;
            }
            *wait = BEAT - 1;
            let bit = (t + WORD * KEEP as u32 - tape.late) / BEAT;
            let word = (bit / BITS) as usize % KEEP;
            if (tape.says)(&self.orders[word], bit % BITS) {
                self.board.fire(tape.x, tape.y);
            }
        }
        if t % BEAT == PROBE.2 % BEAT && self.board.age >= PROBE.2 as u64 {
            let bit = ((t + WORD * KEEP as u32 - PROBE.2) / BEAT) % (BITS * KEEP as u32);
            let i = bit % BITS;
            self.coming = if i == 0 { 0 } else { self.coming } | ((self.board.at(PROBE.0, PROBE.1) == Cell::Head) as u32) << i;
            if i + 1 == BITS {
                self.memory[(bit / BITS) as usize] = crate::program::wrap(self.coming as i32);
            }
        }
        self.board.step();
    }

    /// Everything is done, and every number has been seen once more.
    pub fn over(&self) -> bool { self.reader.over() }

    pub fn bytes(&self) -> usize { self.board.bytes() }
}

pub fn wires() -> Pack { rle::body(WIRES, None, (0, 0), 2).unwrap_or_default() }
