//! Live cells as blocks of eight by eight: how the engines hand a universe to each
//! other, and how the past, your drawings and the undo list are kept.

use std::collections::BTreeMap;
use std::rc::Rc;

/// One block: its place in blocks, and its cells, row by row from the top, the
/// lowest bit of each byte on the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Block {
    pub y: i32,
    pub x: i32,
    pub bits: u64,
}

/// Sorted by row and column, with no empty blocks and none twice. A clone is the same
/// one again and takes no memory.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pack(Rc<Vec<Block>>);

/// Corners of a box around cells, both inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
}

impl Bounds {
    pub fn width(&self) -> u64 { self.x1.wrapping_sub(self.x0) as u64 + 1 }

    pub fn height(&self) -> u64 { self.y1.wrapping_sub(self.y0) as u64 + 1 }

    pub fn with(self, o: Bounds) -> Bounds {
        Bounds { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
}

impl Pack {
    /// Some cells more, and some less.
    pub fn changed(&self, add: &[(i32, i32)], away: &[(i32, i32)]) -> Pack { Pack::from_cells(self.cells().filter(|c| !away.contains(c)).chain(add.iter().copied()).collect::<Vec<_>>()) }

    /// Move to where it fits best in the memory now, unless somebody else has it too.
    pub fn settle(&mut self) {
        if let Some(v) = Rc::get_mut(&mut self.0) {
            *v = v.as_slice().to_vec();
        }
    }

    pub fn from_blocks(mut b: Vec<Block>) -> Self {
        b.retain(|b| b.bits != 0);
        b.sort_unstable();
        b.dedup_by(|b, a| {
            let same = (a.x, a.y) == (b.x, b.y);
            if same {
                a.bits |= b.bits;
            }
            same
        });
        b.shrink_to_fit();
        Self(Rc::new(b))
    }

    pub fn from_cells(cells: impl IntoIterator<Item = (i32, i32)>) -> Self {
        // No limit, so there is always an answer.
        Self::from_cells_within(cells, usize::MAX).unwrap_or_default()
    }

    /// `None` if it takes more than `most` blocks. Cells may come in any order, but row
    /// by row it takes the least memory: only one row of blocks is open at a time.
    pub fn from_cells_within(cells: impl IntoIterator<Item = (i32, i32)>, most: usize) -> Option<Self> {
        let (mut out, mut open, mut row) = (Vec::new(), BTreeMap::new(), 0);
        for (x, y) in cells {
            if y >> 3 != row {
                if out.len() + open.len() > out.capacity() {
                    // Not doubled every time: there isn't that much memory.
                    out.reserve_exact(open.len().max(256));
                }
                out.extend(std::mem::take(&mut open).into_iter().map(|(x, bits)| Block { y: row, x, bits }));
                row = y >> 3;
            }
            *open.entry(x >> 3).or_insert(0u64) |= 1 << ((y & 7) * 8 + (x & 7));
            if out.len() + open.len() > most {
                return None;
            }
        }
        out.extend(open.into_iter().map(|(x, bits)| Block { y: row, x, bits }));
        Some(Self::from_blocks(out))
    }

    pub fn blocks(&self) -> &[Block] { &self.0 }

    pub fn is_empty(&self) -> bool { self.0.is_empty() }

    /// Memory it takes.
    pub fn bytes(&self) -> usize { self.0.capacity() * core::mem::size_of::<Block>() }

    pub fn population(&self) -> u64 { self.0.iter().map(|b| b.bits.count_ones() as u64).sum() }

    pub fn cells(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.0.iter().flat_map(|b| (0..64).filter(|i| b.bits >> i & 1 == 1).map(|i| (b.x * 8 + (i & 7), b.y * 8 + (i >> 3))))
    }

    /// The live cells of one row, from the left.
    pub fn row(&self, y: i32) -> impl Iterator<Item = i32> + '_ {
        let from = self.0.partition_point(|b| b.y < y >> 3);
        self.0[from..].iter().take_while(move |b| b.y == y >> 3).flat_map(move |b| {
            let bits = (b.bits >> ((y & 7) * 8)) as u8;
            (0..8).filter(move |i| bits >> i & 1 == 1).map(|i| b.x * 8 + i)
        })
    }

    /// Rows with something in them, as rows of blocks from the top.
    pub fn block_rows(&self) -> impl Iterator<Item = i32> + '_ { self.0.chunk_by(|a, b| a.y == b.y).map(|c| c[0].y) }

    pub fn get(&self, x: i32, y: i32) -> bool {
        self.0.binary_search_by_key(&(y >> 3, x >> 3), |b| (b.y, b.x)).is_ok_and(|i| self.0[i].bits >> ((y & 7) * 8 + (x & 7)) & 1 == 1)
    }

    pub fn bounds(&self) -> Option<Bounds> {
        self.0.iter().map(Block::bounds).reduce(Bounds::with)
    }

    /// The same cells somewhere else.
    pub fn moved(&self, dx: i32, dy: i32) -> Pack { Self::from_cells(self.cells().map(|(x, y)| (x + dx, y + dy))) }

    /// The same by so many whole blocks, which needs no memory if nobody shares it.
    pub fn moved_blocks(mut self, dx: i32, dy: i32) -> Pack {
        for b in Rc::make_mut(&mut self.0) {
            (b.x, b.y) = (b.x + dx, b.y + dy);
        }
        self
    }

    /// With its middle at 0, 0.
    pub fn centred(&self) -> Pack {
        let Some(b) = self.bounds() else { return Pack::default() };
        self.moved(-((b.x0 + b.x1 + 1).div_euclid(2) as i32), -((b.y0 + b.y1 + 1).div_euclid(2) as i32))
    }

    /// Both together.
    pub fn with(&self, other: &Pack) -> Pack { Self::from_blocks(self.0.iter().chain(other.0.iter()).copied().collect()) }
}

impl Block {
    /// The box around its live cells. There must be one.
    pub fn bounds(&self) -> Bounds {
        let columns = self.bits.to_le_bytes().iter().fold(0u8, |a, b| a | b);
        let (x, y) = (self.x as i64 * 8, self.y as i64 * 8);
        Bounds {
            x0: x + columns.trailing_zeros() as i64,
            x1: x + 7 - columns.leading_zeros() as i64,
            y0: y + (self.bits.trailing_zeros() / 8) as i64,
            y1: y + 7 - (self.bits.leading_zeros() / 8) as i64,
        }
    }
}
