//! An array's values by place: a slice of two of its axes, its range, and the grid a heat map
//! draws; and unpacking a compressed array a piece at a time. No host calls: tested on its own.

use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZError, MZFlush, MZStatus};

use crate::chart::Heat;
use crate::npy::Header;

/// Values of an array held while it's shown; a larger one is read a window at a time.
pub const MAX_HELD: u64 = 64 << 20;
/// The grid of a heat map in the panel, and in a picture.
pub const PANEL_GRID: (u64, u64) = (32, 64);
pub const PICTURE_GRID: (u64, u64) = (96, 128);

/// Two axes of an array, and where the others stay.
#[derive(Clone, PartialEq, Debug)]
pub struct Slice {
    /// The axis going down, and the one going across; none for an array with fewer.
    pub down: Option<usize>,
    pub across: Option<usize>,
    /// A place on every axis (those two axes' are ignored).
    pub at: Vec<u64>,
    strides: Vec<u64>,
    pub rows: u64,
    pub columns: u64,
}

impl Slice {
    /// The last two axes, the others at 0.
    pub fn new(h: &Header) -> Slice {
        let n = h.shape.len();
        Slice::of(h, n.checked_sub(if n > 1 { 2 } else { 1 }), (n > 1).then(|| n - 1), vec![0; n])
    }

    pub fn of(h: &Header, down: Option<usize>, across: Option<usize>, mut at: Vec<u64>) -> Slice {
        let axis = |a: Option<usize>| a.filter(|a| *a < h.shape.len());
        let down = axis(down);
        let across = axis(across).filter(|a| Some(*a) != down);
        at.resize(h.shape.len(), 0);
        for (i, v) in at.iter_mut().enumerate() {
            *v = if Some(i) == down || Some(i) == across { 0 } else { (*v).min(h.shape[i].saturating_sub(1)) };
        }
        let empty = h.shape.contains(&0);
        let size = |a: Option<usize>| if empty { 0 } else { a.map_or(1, |a| h.shape[a]) };
        Slice { rows: size(down), columns: size(across), strides: h.strides(), down, across, at }
    }

    /// Which value of the file is at a row and column.
    pub fn index(&self, row: u64, column: u64) -> u64 {
        let mut n: u64 =
            self.at.iter().zip(&self.strides).map(|(a, s)| a.saturating_mul(*s)).fold(0, u64::saturating_add);
        for (axis, at) in [(self.down, row), (self.across, column)] {
            if let Some(a) = axis {
                n = n.saturating_add(at.saturating_mul(self.strides[a]));
            }
        }
        n
    }

    /// Whether a row's values are next to each other in the file.
    pub fn is_flat(&self) -> bool {
        self.across.is_none_or(|a| self.strides[a] == 1)
    }

    pub fn count(&self) -> u64 {
        self.rows.saturating_mul(self.columns)
    }

    /// As NumPy would write it: `[0, :, :]`.
    pub fn text(&self) -> String {
        let parts: Vec<String> = (0..self.at.len())
            .map(|i| if Some(i) == self.down || Some(i) == self.across { ":".into() } else { self.at[i].to_string() })
            .collect();
        format!("[{}]", parts.join(", "))
    }
}

/// The range of a slice's values, gone over in steps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Range {
    pub min: f64,
    pub max: f64,
    sum: f64,
    /// Finite values, and those that aren't.
    pub finite: u64,
    pub other: u64,
    at: u64,
    pub done: bool,
}

impl Range {
    pub fn mean(&self) -> f64 {
        self.sum / self.finite.max(1) as f64
    }

    /// Goes on over `n` values. `value` gives the one at a place in the file.
    pub fn step(&mut self, s: &Slice, n: u64, value: impl Fn(u64) -> f64) -> bool {
        let to = self.at.saturating_add(n).min(s.count());
        let stride = s.across.map_or(0, |a| s.strides[a]);
        let mut row = (u64::MAX, 0);
        while self.at < to {
            let (r, c) = (self.at / s.columns, self.at % s.columns);
            if r != row.0 {
                row = (r, s.index(r, 0));
            }
            let x = value(row.1 + c * stride);
            if x.is_finite() {
                (self.min, self.max) = if self.finite == 0 { (x, x) } else { (self.min.min(x), self.max.max(x)) };
                self.sum += x;
                self.finite += 1;
            } else {
                self.other += 1;
            }
            self.at += 1;
        }
        self.done = self.at >= s.count();
        self.done
    }
}

/// A slice as a grid of at most `rows` by `columns`, each cell the average of values it covers
/// (64 of them at most, evenly apart).
pub fn heat(s: &Slice, (rows, columns): (u64, u64), value: impl Fn(u64) -> f64) -> Heat {
    let (rows, columns) = (s.rows.min(rows), s.columns.min(columns));
    let span = |i: u64, n: u64, all: u64| {
        let from = (u128::from(i) * u128::from(all) / u128::from(n)) as u64;
        let to = ((u128::from(i) + 1) * u128::from(all) / u128::from(n)) as u64;
        (from, to.max(from + 1).min(all))
    };
    let mut cells = Vec::with_capacity((rows * columns) as usize);
    for r in 0..rows {
        let (r0, r1) = span(r, rows, s.rows);
        for c in 0..columns {
            let (c0, c1) = span(c, columns, s.columns);
            let (mut sum, mut n) = (0.0, 0u32);
            for i in (r0..r1).step_by(((r1 - r0) as usize).div_ceil(8)) {
                for j in (c0..c1).step_by(((c1 - c0) as usize).div_ceil(8)) {
                    let x = value(s.index(i, j));
                    if x.is_finite() {
                        sum += x;
                        n += 1;
                    }
                }
            }
            cells.push(if n == 0 { f64::NAN } else { sum / f64::from(n) });
        }
    }
    Heat { columns: columns as usize, cells }
}

/// Unpacks deflated bytes, never past a limit.
pub struct Unpacker {
    state: Box<InflateState>,
    pub out: Vec<u8>,
    limit: usize,
    buffer: Vec<u8>,
}

/// What one call unpacks at most.
const PIECE: usize = 1 << 20;

impl Unpacker {
    /// For `size` bytes, as the file says, from `packed` ones: deflate makes 1032 of one at most.
    pub fn new(size: u64, packed: u64, limit: u64) -> Unpacker {
        let room = size.min(packed.saturating_mul(1032)).min(limit) as usize;
        Unpacker {
            state: InflateState::new_boxed(DataFormat::Raw),
            out: Vec::with_capacity(room),
            limit: size.min(limit) as usize,
            buffer: vec![0; PIECE],
        }
    }

    /// Takes some of `input`: how much, and whether that was the end.
    pub fn feed(&mut self, input: &[u8]) -> Result<(usize, bool), String> {
        let bad = || "The compressed array can't be unpacked".to_owned();
        let r = inflate(&mut self.state, input, &mut self.buffer, MZFlush::None);
        let room = self.limit.saturating_sub(self.out.len());
        if r.bytes_written > room {
            return Err("The compressed array is larger than the file says it is".into());
        }
        self.out.extend_from_slice(&self.buffer[..r.bytes_written]);
        match r.status {
            Ok(MZStatus::StreamEnd) => Ok((r.bytes_consumed, true)),
            Ok(_) | Err(MZError::Buf) if r.bytes_consumed > 0 || r.bytes_written > 0 => Ok((r.bytes_consumed, false)),
            _ => Err(bad()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npy::{header, tests::npy};

    fn array(fortran: bool, shape: &str) -> Header {
        header(&npy("<i4", fortran, shape, &[])).unwrap()
    }

    #[test]
    fn places() {
        let h = array(false, "(2, 3, 4)");
        let s = Slice::new(&h);
        assert_eq!((s.rows, s.columns, s.text().as_str(), s.is_flat()), (3, 4, "[0, :, :]", true));
        assert_eq!(s.index(2, 3), 11);
        let s = Slice::of(&h, Some(1), Some(2), vec![1, 9, 9]);
        assert_eq!((s.index(0, 0), s.text().as_str()), (12, "[1, :, :]"));
        let s = Slice::of(&h, Some(2), Some(0), vec![0, 1, 0]);
        assert_eq!((s.rows, s.columns, s.index(3, 1), s.is_flat()), (4, 2, 12 + 4 + 3, false));
        let f = Slice::new(&array(true, "(2, 3)"));
        assert_eq!((f.index(1, 0), f.index(0, 1), f.is_flat()), (1, 2, false));
        // One axis, none, an empty array, and a place past the end.
        let one = Slice::new(&array(false, "(5,)"));
        assert_eq!((one.rows, one.columns, one.index(4, 0), one.text().as_str()), (5, 1, 4, "[:]"));
        let none = Slice::new(&array(false, "()"));
        assert_eq!((none.count(), none.index(0, 0)), (1, 0));
        assert_eq!(Slice::new(&array(false, "(0, 9223372036854775807)")).count(), 0);
        assert_eq!(Slice::of(&h, Some(1), Some(1), vec![7, 0, 0]).at, [1, 0, 0]);
        assert_eq!(Slice::of(&h, Some(9), None, vec![]).rows, 1);
    }

    #[test]
    fn ranges_and_heat() {
        let h = array(false, "(100, 10)");
        let s = Slice::new(&h);
        let value = |i: u64| if i == 5 { f64::NAN } else { i as f64 };
        let mut r = Range::default();
        while !r.step(&s, 7, value) {}
        assert_eq!((r.min, r.max, r.finite, r.other), (0.0, 999.0, 999, 1));
        assert!((r.mean() - (499_500.0 - 5.0) / 999.0).abs() < 1e-9);
        let g = heat(&s, (4, 100), value);
        assert_eq!((g.columns, g.cells.len()), (10, 40));
        assert!(g.cells[0] < g.cells[30]);
        let small = heat(&Slice::new(&array(false, "(2, 2)")), (32, 64), |i| i as f64);
        assert_eq!(small.cells, [0.0, 1.0, 2.0, 3.0]);
        assert!(heat(&Slice::new(&array(false, "(0, 3)")), (32, 64), |_| 0.0).cells.is_empty());
        // Huge axes are sampled, not gone over.
        let huge = Slice::new(&array(false, "(1000000000, 1000000)"));
        assert_eq!(heat(&huge, PANEL_GRID, |_| 1.0).cells.len(), 32 * 64);
    }

    #[test]
    fn unpacking() {
        // "stored" deflate blocks need no compressor: 3 bytes, then 2.
        let packed = [0u8, 3, 0, 0xFC, 0xFF, b'a', b'b', b'c', 1, 2, 0, 0xFD, 0xFF, b'd', b'e'];
        let unpack = |size: u64, limit: u64, packed: &[u8]| -> Result<Vec<u8>, String> {
            let mut u = Unpacker::new(size, packed.len() as u64, limit);
            let mut at = 0;
            loop {
                let (n, end) = u.feed(&packed[at..(at + 4).min(packed.len())])?;
                at += n;
                if end {
                    return Ok(u.out);
                }
            }
        };
        assert_eq!(unpack(5, 100, &packed).unwrap(), b"abcde");
        assert!(unpack(4, 100, &packed).unwrap_err().contains("larger"));
        assert!(unpack(5, 3, &packed).unwrap_err().contains("larger"));
        assert!(unpack(5, 100, &packed[..9]).is_err(), "cut short");
        assert!(unpack(5, 100, &[0xFF; 9]).is_err());
        // A size no file holds isn't allocated.
        assert!(Unpacker::new(u64::MAX, 2, 1 << 30).out.capacity() < 10_000);
    }
}
