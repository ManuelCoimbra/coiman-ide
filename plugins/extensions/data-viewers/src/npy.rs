//! NumPy's own files: the `.npy` header (read as data, never evaluated), the usual kinds of
//! values, where each value of an array is, and the list of arrays in an `.npz`. Nothing here
//! allocates by what a header claims. No host calls: tested on its own.

use crate::table::date_text;

/// The longest header read.
pub const MAX_HEADER: usize = 64 << 10;
const MAX_DIMS: usize = 32;
/// The largest value shown (a fixed-width text).
const MAX_ITEM: u64 = 64 << 10;
/// Characters of a text value shown.
const MAX_TEXT: usize = 200;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Values {
    Bool,
    Int,
    Uint,
    Float,
    /// Two floats; its size is of both.
    Complex,
    /// Bytes, padded with zeros.
    Bytes,
    /// UTF-32 text, padded with zeros.
    Text,
    /// Counted in this many seconds each.
    Date(Unit),
    Duration(Unit),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unit {
    None,
    Years,
    Months,
    /// Seconds in one, and the unit's name.
    Of(f64, &'static str),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Header {
    pub values: Values,
    /// Bytes of one value.
    pub item: usize,
    big: bool,
    /// As the file writes it.
    pub dtype: String,
    pub fortran: bool,
    pub shape: Vec<u64>,
    /// Where the values start.
    pub start: usize,
}

/// What the header's dictionary holds.
#[derive(Debug, PartialEq)]
enum Literal {
    Text(String),
    Flag(bool),
    Numbers(Vec<u64>),
    /// A list (the fields of a structured type).
    List,
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn space(&mut self) {
        while self.text.get(self.at).is_some_and(|c| c.is_ascii_whitespace()) {
            self.at += 1;
        }
    }

    fn take(&mut self, c: u8) -> bool {
        self.space();
        let found = self.text.get(self.at) == Some(&c);
        self.at += usize::from(found);
        found
    }

    fn string(&mut self) -> Option<String> {
        self.space();
        let quote = *self.text.get(self.at)?;
        if !matches!(quote, b'\'' | b'"') {
            return None;
        }
        let start = self.at + 1;
        let len = self.text[start..].iter().position(|c| *c == quote)?;
        self.at = start + len + 1;
        Some(String::from_utf8_lossy(&self.text[start..start + len]).into_owned())
    }

    fn value(&mut self) -> Option<Literal> {
        self.space();
        let rest = &self.text[self.at..];
        for (word, flag) in [(&b"True"[..], true), (&b"False"[..], false)] {
            if rest.starts_with(word) {
                self.at += word.len();
                return Some(Literal::Flag(flag));
            }
        }
        match rest.first()? {
            b'\'' | b'"' => self.string().map(Literal::Text),
            b'[' => Some(Literal::List),
            b'(' => {
                self.at += 1;
                let mut out = Vec::new();
                loop {
                    if self.take(b')') {
                        return Some(Literal::Numbers(out));
                    }
                    if out.len() > MAX_DIMS {
                        return None;
                    }
                    self.space();
                    let digits = self.text[self.at..].iter().take_while(|c| c.is_ascii_digit()).count();
                    let text = std::str::from_utf8(&self.text[self.at..self.at + digits]).ok()?;
                    out.push(text.parse().ok()?);
                    self.at += digits;
                    // Python 2 wrote its long numbers with an L.
                    let _ = self.take(b'L');
                    if !self.take(b',') && !self.take(b')') {
                        return None;
                    }
                    if self.text.get(self.at - 1) == Some(&b')') {
                        return Some(Literal::Numbers(out));
                    }
                }
            }
            _ => None,
        }
    }
}

/// How many bytes to read to have the whole header, from a file's first 12.
pub fn header_len(head: &[u8]) -> Result<usize, String> {
    if !head.starts_with(b"\x93NUMPY") || head.len() < 10 {
        return Err("This isn't a NumPy file: it doesn't start as one does".into());
    }
    let (start, len) = match head[6] {
        1 => (10, usize::from(u16::from_le_bytes([head[8], head[9]]))),
        2 | 3 if head.len() >= 12 => (12, u32::from_le_bytes([head[8], head[9], head[10], head[11]]) as usize),
        v => return Err(format!("A NumPy file of version {v} isn't known here")),
    };
    if len > MAX_HEADER {
        return Err(format!("Its header says it is {len} bytes long, more than any real one: not read"));
    }
    Ok(start + len)
}

/// The header, from the file's first bytes (as many as `header_len` says).
pub fn header(bytes: &[u8]) -> Result<Header, String> {
    let end = header_len(bytes)?;
    let start = if bytes[6] == 1 { 10 } else { 12 };
    let text = bytes.get(start..end).ok_or("The file ends inside its header")?;
    let bad = || "Its header can't be read".to_owned();
    let mut r = Reader { text, at: 0 };
    let (mut dtype, mut fortran, mut shape) = (None, None, None);
    if !r.take(b'{') {
        return Err(bad());
    }
    for _ in 0..8 {
        if r.take(b'}') {
            break;
        }
        let key = r.string().ok_or_else(bad)?;
        if !r.take(b':') {
            return Err(bad());
        }
        match (key.as_str(), r.value().ok_or_else(bad)?) {
            ("descr", Literal::Text(t)) => dtype = Some(t),
            ("descr", Literal::List) => {
                return Err("It holds records with named fields (a structured array), which aren't shown here".into());
            }
            ("fortran_order", Literal::Flag(f)) => fortran = Some(f),
            ("shape", Literal::Numbers(n)) => shape = Some(n),
            _ => return Err(bad()),
        }
        let _ = r.take(b',');
    }
    let (dtype, fortran, shape) = (dtype.ok_or_else(bad)?, fortran.ok_or_else(bad)?, shape.ok_or_else(bad)?);
    if shape.len() > MAX_DIMS {
        return Err(bad());
    }
    let (values, item, big) = kind(&dtype)?;
    let h = Header { values, item, big, dtype, fortran, shape, start: end };
    h.bytes().ok_or("Its header says it holds more values than any file could")?;
    Ok(h)
}

fn kind(dtype: &str) -> Result<(Values, usize, bool), String> {
    let unknown = || format!("Its values are of a kind not shown here ({})", dtype.escape_default());
    let mut chars = dtype.chars();
    let order = chars.next().ok_or_else(unknown)?;
    let (big, rest) = match order {
        '<' | '|' | '=' => (false, chars.as_str()),
        '>' => (true, chars.as_str()),
        _ => (false, dtype),
    };
    let letter = rest.chars().next().ok_or_else(unknown)?;
    let after = &rest[letter.len_utf8()..];
    if letter == 'O' {
        return Err("It holds Python objects (a pickle), which run code when loaded: not loaded".into());
    }
    let (number, unit) = match after.split_once('[') {
        Some((n, u)) => (n, u.strip_suffix(']').ok_or_else(unknown)?),
        None => (after, ""),
    };
    let size: u64 = match (letter, number) {
        ('?', "") => 1,
        _ => number.parse().map_err(|_| unknown())?,
    };
    let values = match (letter, size) {
        ('?' | 'b', 1) => Values::Bool,
        ('i', 1 | 2 | 4 | 8) => Values::Int,
        ('u', 1 | 2 | 4 | 8) => Values::Uint,
        ('f', 2 | 4 | 8) => Values::Float,
        ('c', 8 | 16) => Values::Complex,
        ('S' | 'a', _) => Values::Bytes,
        ('U', _) => Values::Text,
        ('M', 8) => Values::Date(time_unit(unit).ok_or_else(unknown)?),
        ('m', 8) => Values::Duration(time_unit(unit).ok_or_else(unknown)?),
        _ => return Err(unknown()),
    };
    let item = if values == Values::Text { size.saturating_mul(4) } else { size };
    if item > MAX_ITEM {
        return Err(format!("Each of its values is {item} bytes long, more than is shown here"));
    }
    Ok((values, item as usize, big))
}

fn time_unit(u: &str) -> Option<Unit> {
    let digits = u.bytes().take_while(u8::is_ascii_digit).count();
    let many: f64 = if digits == 0 { 1.0 } else { u[..digits].parse().ok()? };
    Some(match &u[digits..] {
        "" => Unit::None,
        "Y" if digits == 0 => Unit::Years,
        "M" if digits == 0 => Unit::Months,
        "W" => Unit::Of(many * 604_800.0, "weeks"),
        "D" => Unit::Of(many * 86_400.0, "days"),
        "h" => Unit::Of(many * 3600.0, "hours"),
        "m" => Unit::Of(many * 60.0, "minutes"),
        "s" => Unit::Of(many, "s"),
        "ms" => Unit::Of(many * 1e-3, "ms"),
        "us" => Unit::Of(many * 1e-6, "µs"),
        "ns" => Unit::Of(many * 1e-9, "ns"),
        "ps" => Unit::Of(many * 1e-12, "ps"),
        _ => return None,
    })
}

fn half(bits: u16) -> f64 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let (exp, frac) = (i32::from(bits >> 10 & 0x1F), f64::from(bits & 0x3FF));
    sign * match exp {
        0 => frac * 2f64.powi(-24),
        31 if frac == 0.0 => f64::INFINITY,
        31 => f64::NAN,
        _ => (1.0 + frac / 1024.0) * 2f64.powi(exp - 15),
    }
}

impl Header {
    /// How many values; none when that isn't a number a file could hold.
    pub fn count(&self) -> Option<u64> {
        if self.shape.contains(&0) {
            return Some(0);
        }
        self.shape.iter().try_fold(1u64, |n, d| n.checked_mul(*d))
    }

    pub fn bytes(&self) -> Option<u64> {
        self.count()?.checked_mul(self.item as u64).filter(|b| *b < 1 << 60)
    }

    /// Its shape as NumPy writes it.
    pub fn shape_text(&self) -> String {
        match self.shape.as_slice() {
            [one] => format!("({one},)"),
            many => format!("({})", many.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")),
        }
    }

    pub fn kind_text(&self) -> String {
        let bits = self.item * 8;
        match self.values {
            Values::Bool => "true or false".into(),
            Values::Int => format!("whole numbers, {bits} bits"),
            Values::Uint => format!("whole numbers from 0, {bits} bits"),
            Values::Float => format!("numbers, {bits} bits"),
            Values::Complex => format!("complex numbers, {bits} bits"),
            Values::Bytes => "bytes".into(),
            Values::Text => "text".into(),
            Values::Date(_) => "dates".into(),
            Values::Duration(_) => "lengths of time".into(),
        }
    }

    /// Whether its values can be drawn as a heat map.
    pub fn is_numeric(&self) -> bool {
        !matches!(self.values, Values::Bytes | Values::Text)
    }

    /// How far apart, in values, neighbours along each axis are.
    pub fn strides(&self) -> Vec<u64> {
        let mut out = vec![1u64; self.shape.len()];
        let order: Vec<usize> =
            if self.fortran { (0..self.shape.len()).collect() } else { (0..self.shape.len()).rev().collect() };
        let mut step = 1u64;
        for axis in order {
            out[axis] = step;
            step = step.saturating_mul(self.shape[axis]);
        }
        out
    }

    fn word(&self, b: &[u8]) -> u64 {
        let mut n = 0u64;
        for i in 0..b.len().min(8) {
            let c = if self.big { b[i] } else { b[b.len().min(8) - 1 - i] };
            n = n << 8 | u64::from(c);
        }
        n
    }

    fn signed(&self, b: &[u8]) -> i64 {
        let shift = 64 - 8 * b.len().clamp(1, 8) as u32;
        ((self.word(b) << shift) as i64) >> shift
    }

    fn float(&self, b: &[u8]) -> f64 {
        match b.len() {
            2 => half(self.word(b) as u16),
            4 => f64::from(f32::from_bits(self.word(b) as u32)),
            _ => f64::from_bits(self.word(b)),
        }
    }

    /// A value as a number (a complex one by its size); NaN for what isn't one. `b` is its bytes.
    pub fn number(&self, b: &[u8]) -> f64 {
        if b.len() < self.item || b.is_empty() {
            return f64::NAN;
        }
        match self.values {
            Values::Bool => f64::from(u8::from(b[0] != 0)),
            Values::Int => self.signed(b) as f64,
            Values::Uint => self.word(b) as f64,
            Values::Float => self.float(b),
            Values::Complex => {
                let (re, im) = b.split_at(b.len() / 2);
                self.float(re).hypot(self.float(im))
            }
            Values::Date(_) | Values::Duration(_) => match self.signed(b) {
                i64::MIN => f64::NAN,
                n => n as f64,
            },
            Values::Bytes | Values::Text => f64::NAN,
        }
    }

    pub fn show(&self, b: &[u8]) -> String {
        if b.len() < self.item {
            return String::new();
        }
        match self.values {
            Values::Bool => if b[0] != 0 { "True" } else { "False" }.into(),
            Values::Int => self.signed(b).to_string(),
            Values::Uint => self.word(b).to_string(),
            Values::Float => real(self.float(b), b.len()),
            Values::Complex => {
                let (re, im) = b.split_at(b.len() / 2);
                let (re, im) = (real(self.float(re), re.len()), real(self.float(im), im.len()));
                if im.starts_with('-') { format!("{re}{im}j") } else { format!("{re}+{im}j") }
            }
            Values::Bytes => {
                let end = b.iter().rposition(|c| *c != 0).map_or(0, |n| n + 1);
                b[..end].iter().take(MAX_TEXT).flat_map(|c| c.escape_ascii()).map(char::from).collect()
            }
            Values::Text => {
                let mut all: Vec<char> = b
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .take(MAX_TEXT)
                    .map(|c| char::from_u32(self.word(c) as u32).unwrap_or('\u{FFFD}'))
                    .collect();
                while all.last() == Some(&'\0') {
                    all.pop();
                }
                all.into_iter().map(|c| if c.is_control() { ' ' } else { c }).collect()
            }
            Values::Date(unit) => match (self.signed(b), unit) {
                (i64::MIN, _) => "NaT".into(),
                (n, Unit::Years) => format!("{:04}", n.saturating_add(1970)),
                (n, Unit::Months) => {
                    format!("{:04}-{:02}", n.div_euclid(12).saturating_add(1970), n.rem_euclid(12) + 1)
                }
                (n, Unit::None) => n.to_string(),
                (n, Unit::Of(s, _)) => {
                    let text = date_text(n as f64 * s);
                    if text.is_empty() { n.to_string() } else { text }
                }
            },
            Values::Duration(unit) => match (self.signed(b), unit) {
                (i64::MIN, _) => "NaT".into(),
                (n, Unit::None) => n.to_string(),
                (n, Unit::Years) => format!("{n} years"),
                (n, Unit::Months) => format!("{n} months"),
                (n, Unit::Of(s, name)) => {
                    // "25s" counts in steps of 25 of the unit.
                    let one = time_unit_seconds(name);
                    format!("{} {name}", crate::chart::short(n as f64 * (s / one)))
                }
            },
        }
    }
}

fn time_unit_seconds(name: &str) -> f64 {
    match name {
        "weeks" => 604_800.0,
        "days" => 86_400.0,
        "hours" => 3600.0,
        "minutes" => 60.0,
        "ms" => 1e-3,
        "µs" => 1e-6,
        "ns" => 1e-9,
        "ps" => 1e-12,
        _ => 1.0,
    }
}

/// A float with the digits its size has, as NumPy prints it.
fn real(x: f64, size: usize) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf" } else { "-inf" }.into();
    }
    let plain = (1e-4..1e16).contains(&x.abs()) || x == 0.0;
    match (size, plain) {
        (8, true) => format!("{x}"),
        (8, false) => format!("{x:e}"),
        (4, true) => format!("{}", x as f32),
        (4, false) => format!("{:e}", x as f32),
        // Half floats have three to four digits.
        _ => crate::chart::short(x),
    }
}

/// An array in an `.npz`.
#[derive(Clone, PartialEq, Debug)]
pub struct Entry {
    pub name: String,
    /// Deflated; stored as it is otherwise.
    pub packed: bool,
    pub size_packed: u64,
    pub size: u64,
    /// Where its local header starts.
    offset: u64,
}

const MAX_ENTRIES: usize = 2000;
/// The longest list of files read.
pub const MAX_LISTING: u64 = 1 << 20;
/// How much of a file's end holds where that list is.
pub const TAIL: u64 = 66_000;

fn le(b: &[u8], at: usize, n: usize) -> Option<u64> {
    b.get(at..at + n).map(|b| b.iter().rev().fold(0, |v, c| v << 8 | u64::from(*c)))
}

/// Where the list of a zip's files is, and its length, from the file's end.
pub fn listing(tail: &[u8], file: u64) -> Result<(u64, u64), String> {
    let bad = || "This isn't an .npz file: no list of its arrays at its end".to_owned();
    let at =
        (0..tail.len().saturating_sub(21)).rev().find(|i| tail[*i..].starts_with(b"PK\x05\x06")).ok_or_else(bad)?;
    let (mut size, mut start) = (le(tail, at + 12, 4).ok_or_else(bad)?, le(tail, at + 16, 4).ok_or_else(bad)?);
    if size == 0xFFFF_FFFF || start == 0xFFFF_FFFF {
        // Zip64 keeps them in a record of its own before that.
        let at = (0..at).rev().find(|i| tail[*i..].starts_with(b"PK\x06\x06")).ok_or_else(bad)?;
        (size, start) = (le(tail, at + 40, 8).ok_or_else(bad)?, le(tail, at + 48, 8).ok_or_else(bad)?);
    }
    if size > MAX_LISTING || start.checked_add(size).is_none_or(|end| end > file) {
        return Err(bad());
    }
    Ok((start, size))
}

/// The arrays a zip's list of files names.
pub fn entries(list: &[u8]) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut at = 0;
    while out.len() < MAX_ENTRIES && list[at.min(list.len())..].starts_with(b"PK\x01\x02") {
        let field = |o: usize, n: usize| le(list, at + o, n);
        let (Some(method), Some(packed), Some(size), Some(names), Some(extra), Some(comment), Some(offset)) =
            (field(10, 2), field(20, 4), field(24, 4), field(28, 2), field(30, 2), field(32, 2), field(42, 4))
        else {
            break;
        };
        let (names, extra, comment) = (names as usize, extra as usize, comment as usize);
        let Some(name) = list.get(at + 46..at + 46 + names) else { break };
        let more = list.get(at + 46 + names..at + 46 + names + extra).unwrap_or(&[]);
        let (mut e, mut wide) = ((size, packed, offset), 0);
        while let (Some(id), Some(len)) = (le(more, wide, 2), le(more, wide + 2, 2)) {
            if id == 1 {
                // The 64-bit numbers, only those that didn't fit, in this order.
                let mut p = wide + 4;
                for v in [&mut e.0, &mut e.1, &mut e.2] {
                    if *v == 0xFFFF_FFFF && p + 8 <= wide + 4 + len as usize {
                        *v = le(more, p, 8).unwrap_or(*v);
                        p += 8;
                    }
                }
            }
            wide += 4 + len as usize;
        }
        let name = String::from_utf8_lossy(name).chars().take(120).collect::<String>();
        if let Some(name) = name.strip_suffix(".npy")
            && matches!(method, 0 | 8)
        {
            let packed = method == 8;
            out.push(Entry { name: name.to_owned(), packed, size_packed: e.1, size: e.0, offset: e.2 });
        }
        at += 46 + names + extra + comment;
    }
    out
}

impl Entry {
    /// Where its local header is; read 30 bytes there for `data_start`.
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// Where its bytes start, given its local header, or an error when they'd be outside the file.
    pub fn data_start(&self, local: &[u8], file: u64) -> Result<u64, String> {
        let bad = || format!("{} in the .npz can't be read", self.name);
        if !local.starts_with(b"PK\x03\x04") {
            return Err(bad());
        }
        let skip = 30 + le(local, 26, 2).ok_or_else(bad)? + le(local, 28, 2).ok_or_else(bad)?;
        let start = self.offset.checked_add(skip).ok_or_else(bad)?;
        if start.checked_add(self.size_packed).is_none_or(|end| end > file) {
            return Err(bad());
        }
        Ok(start)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A `.npy` file as NumPy writes it.
    pub fn npy(dtype: &str, fortran: bool, shape: &str, data: &[u8]) -> Vec<u8> {
        let order = if fortran { "True" } else { "False" };
        let mut dict = format!("{{'descr': '{dtype}', 'fortran_order': {order}, 'shape': {shape}, }}");
        while (10 + dict.len() + 1) % 64 != 0 {
            dict.push(' ');
        }
        dict.push('\n');
        let mut out = b"\x93NUMPY\x01\x00".to_vec();
        out.extend_from_slice(&(dict.len() as u16).to_le_bytes());
        out.extend_from_slice(dict.as_bytes());
        out.extend_from_slice(data);
        out
    }

    fn read(dtype: &str, shape: &str) -> Result<Header, String> {
        header(&npy(dtype, false, shape, &[]))
    }

    #[test]
    fn headers() {
        let h = header(&npy("<f8", true, "(2, 3)", &[0; 48])).unwrap();
        assert_eq!((h.values, h.item, h.fortran, h.start % 64), (Values::Float, 8, true, 0));
        assert_eq!((h.shape.as_slice(), h.bytes(), h.shape_text().as_str()), (&[2, 3][..], Some(48), "(2, 3)"));
        assert_eq!(h.strides(), [1, 2]);
        assert_eq!(read("<i4", "(5,)").unwrap().shape_text(), "(5,)");
        assert_eq!(read("<i4", "()").unwrap().count(), Some(1));
        assert_eq!(read("<i4", "(2L, 3L)").unwrap().shape, [2, 3]);
        assert_eq!(read("|u1", "(2, 3, 4)").unwrap().strides(), [12, 4, 1]);
        // Version 2 and 3 write a longer length.
        let mut v2 = b"\x93NUMPY\x02\x00".to_vec();
        let dict = b"{'descr': '<f4', 'fortran_order': False, 'shape': (1,), }\n";
        v2.extend_from_slice(&(dict.len() as u32).to_le_bytes());
        v2.extend_from_slice(dict);
        assert_eq!(header(&v2).unwrap().item, 4);
    }

    #[test]
    fn values() {
        let show = |dtype: &str, b: &[u8]| read(dtype, "(1,)").unwrap().show(b);
        assert_eq!(show("<i2", &(-2i16).to_le_bytes()), "-2");
        assert_eq!(show(">i4", &(-70_000i32).to_be_bytes()), "-70000");
        assert_eq!(show("<u8", &u64::MAX.to_le_bytes()), "18446744073709551615");
        assert_eq!(show("<i8", &i64::MIN.to_le_bytes()), "-9223372036854775808");
        assert_eq!(show("<f8", &1.5f64.to_le_bytes()), "1.5");
        assert_eq!(show(">f4", &0.1f32.to_be_bytes()), "0.1");
        assert_eq!(show("<f8", &1e-30f64.to_le_bytes()), "1e-30");
        assert_eq!(show("<f8", &f64::NAN.to_le_bytes()), "nan");
        assert_eq!(show("<f2", &0x3C00u16.to_le_bytes()), "1");
        assert_eq!(show("<f2", &0xC000u16.to_le_bytes()), "-2");
        assert_eq!(show("|b1", &[1]), "True");
        assert_eq!(show("<c8", &[1.0f32.to_le_bytes(), (-2.0f32).to_le_bytes()].concat()), "1-2j");
        assert_eq!(show("|S5", b"ab\n\0\0"), "ab\\n");
        assert_eq!(show("<U3", &['é' as u32, 'x' as u32, 0].map(u32::to_le_bytes).concat()), "éx");
        assert_eq!(show("<M8[D]", &crate::table::days(2026, 11, 29).to_le_bytes()), "2026-11-29");
        assert_eq!(show("<M8[ms]", &86_400_000i64.to_le_bytes()), "1970-01-02");
        assert_eq!(show("<M8[ns]", &i64::MIN.to_le_bytes()), "NaT");
        assert_eq!(show("<M8[M]", &13i64.to_le_bytes()), "1971-02");
        assert_eq!(show("<m8[s]", &90i64.to_le_bytes()), "90 s");
        assert_eq!(show("<f8", &[1, 2]), "", "cut short");
        let c = read("<c16", "(1,)").unwrap();
        assert_eq!(c.number(&[3.0f64.to_le_bytes(), 4.0f64.to_le_bytes()].concat()), 5.0);
        assert!(read("<U3", "(1,)").unwrap().number(&[0; 12]).is_nan());
    }

    #[test]
    fn hostile_headers() {
        assert!(read("|O", "(3,)").unwrap_err().contains("run code"));
        assert!(read("|V8", "(3,)").is_err());
        assert!(read("<f16", "(3,)").is_err());
        assert!(read("|S99999999999", "(1,)").is_err());
        assert!(read("<f8", "(4294967296, 4294967296, 16)").unwrap_err().contains("more values"));
        assert!(read("<f8", "(99999999999999999999999,)").is_err());
        assert_eq!(read("<f8", "(0, 9223372036854775807, 8)").unwrap().count(), Some(0));
        assert!(read("<f8", &format!("({})", "1, ".repeat(64))).is_err());
        assert!(read("", "(3,)").is_err());
        assert!(read("é", "(3,)").is_err());
        assert!(read("<M8[é]", "(3,)").is_err());
        // A header longer than any real one isn't read, whatever its length says.
        assert!(header_len(b"\x93NUMPY\x02\x00\xff\xff\xff\x7f").unwrap_err().contains("not read"));
        assert!(header_len(b"\x93NUMPY\x09\x00\x10\x00").is_err());
        assert!(header_len(b"PK\x03\x04").is_err());
        assert!(header(b"\x93NUMPY\x01\x00\x40\x00{'de").is_err());
        let cut = npy("<f8", false, "(2, 3)", &[]);
        for n in 0..cut.len() {
            assert!(header(&cut[..n]).is_err());
        }
        // Code instead of a literal is refused, not run.
        let code = b"{'descr': __import__('os').system('x'), 'fortran_order': False, 'shape': (1,)}";
        let mut f = b"\x93NUMPY\x01\x00".to_vec();
        f.extend_from_slice(&(code.len() as u16).to_le_bytes());
        f.extend_from_slice(code);
        assert!(header(&f).is_err());
        // Any byte of a real header changed: an answer either way, never a panic.
        for n in 6..cut.len() {
            for c in [0u8, b'(', b')', b'\'', b'[', b'9', 0xFF] {
                let mut f = cut.clone();
                f[n] = c;
                let _ = header(&f);
            }
        }
    }

    /// A zip with these files (name, method, unpacked size, bytes).
    pub fn zip(files: &[(&str, u16, u32, &[u8])]) -> Vec<u8> {
        let (mut out, mut list) = (Vec::new(), Vec::new());
        for (name, method, size, data) in files {
            let offset = out.len() as u32;
            let mut common = Vec::new();
            common.extend_from_slice(&[20, 0, 0, 0]);
            common.extend_from_slice(&method.to_le_bytes());
            common.extend_from_slice(&[0; 8]);
            common.extend_from_slice(&(data.len() as u32).to_le_bytes());
            common.extend_from_slice(&size.to_le_bytes());
            common.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&common);
            // NumPy leaves room for 64-bit sizes here.
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&[0; 20]);
            out.extend_from_slice(data);
            list.extend_from_slice(b"PK\x01\x02\x14\x00");
            list.extend_from_slice(&common);
            list.extend_from_slice(&[0; 12]);
            list.extend_from_slice(&offset.to_le_bytes());
            list.extend_from_slice(name.as_bytes());
        }
        let start = out.len() as u32;
        out.extend_from_slice(&list);
        out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&(list.len() as u32).to_le_bytes());
        out.extend_from_slice(&start.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out
    }

    #[test]
    fn npz_lists() {
        let a = npy("<f8", false, "(1,)", &2.5f64.to_le_bytes());
        let z = zip(&[("a.npy", 0, a.len() as u32, &a), ("notes.txt", 0, 2, b"hi"), ("b.npy", 8, 900, &[1, 2, 3])]);
        let (start, size) = listing(&z, z.len() as u64).unwrap();
        let all = entries(&z[start as usize..(start + size) as usize]);
        assert_eq!(all.iter().map(|e| (e.name.as_str(), e.packed)).collect::<Vec<_>>(), [("a", false), ("b", true)]);
        let at = all[0].data_start(&z[all[0].offset() as usize..], z.len() as u64).unwrap() as usize;
        assert_eq!(header(&z[at..]).unwrap().shape, [1]);
        // Cut short, or with any byte changed: no panic, and nothing outside the file.
        for n in 0..z.len() {
            if let Ok((s, l)) = listing(&z[..n], n as u64) {
                let _ = entries(&z[s as usize..(s + l) as usize]);
            }
            let mut bad = z.clone();
            bad[n] = 0xFF;
            if let Ok((s, l)) = listing(&bad, bad.len() as u64) {
                for e in entries(&bad[s as usize..(s + l) as usize]) {
                    let local = bad.get(e.offset() as usize..).unwrap_or(&[]);
                    if let Ok(at) = e.data_start(local, bad.len() as u64) {
                        assert!(at + e.size_packed <= bad.len() as u64);
                    }
                }
            }
        }
    }
}
