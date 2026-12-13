//! The screen that programs with windows draw on where the system has none for them: on Android,
//! a virtual one (Xvnc) inside the app's Linux, which Coiman shows in a tab. This is the client of
//! its protocol (RFB 3.8, RFC 6143), with only what a screen on the same device needs: no password
//! and plain pixels, over a socket in the app's own folder.

use std::io::{self, BufReader, Read, Write};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// No screen is larger: a size past it is a mistake of the server's, not memory to take.
const MAX_SIDE: usize = 8192;
/// The longest text kept of what a program copied.
const MAX_COPIED: usize = 16 * 1024 * 1024;

const RAW: i32 = 0;
const COPY: i32 = 1;
const NEW_SIZE: i32 = -223;
const NEW_LAYOUT: i32 = -308;

/// What the screen shows.
#[derive(Default)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    /// Red, green, blue and 255, row by row.
    pub rgba: Vec<u8>,
    /// Goes up with each change.
    pub version: u64,
    /// Something covers the empty screen: a window is open.
    pub in_use: bool,
    /// The screen can be given another size.
    pub resizable: bool,
    /// Text a program copied, until it is taken.
    pub copied: Option<String>,
    /// Why it ended, once it has.
    pub ended: Option<String>,
    layout: [u8; 16],
}

/// A connection to a screen.
pub struct Screen {
    frame: Arc<Mutex<Frame>>,
    to: Arc<Mutex<Box<dyn Write + Send>>>,
}

fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Screen {
    /// Greets the server, then reads it on a thread. `changed` is called after each change.
    pub fn start(
        from: impl Read + Send + 'static,
        to: impl Write + Send + 'static,
        changed: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let (mut from, mut to) = (BufReader::with_capacity(1 << 16, from), to);
        let frame = greet(&mut from, &mut to)?;
        let (frame, to) = (Arc::new(Mutex::new(frame)), Arc::new(Mutex::new(Box::new(to) as Box<dyn Write + Send>)));
        let screen = Self { frame: frame.clone(), to: to.clone() };
        std::thread::spawn(move || {
            let why = loop {
                if let Err(e) = message(&mut from, &to, &frame) {
                    break e.to_string();
                }
                changed();
            };
            lock(&frame).ended = Some(why);
            changed();
        });
        Ok(screen)
    }

    pub fn frame(&self) -> MutexGuard<'_, Frame> {
        lock(&self.frame)
    }

    /// The pointer, in the screen's pixels. `buttons`: 1 left, 2 middle, 4 right, 8 and 16 wheel up and down.
    pub fn pointer(&self, x: usize, y: usize, buttons: u8) {
        let mut m = vec![5, buttons];
        m.extend((x.min(0xffff) as u16).to_be_bytes());
        m.extend((y.min(0xffff) as u16).to_be_bytes());
        self.send(&m);
    }

    /// A key goes down or up, by its X11 number ([`key_of`] for a character's).
    pub fn key(&self, keysym: u32, down: bool) {
        let mut m = vec![4, u8::from(down), 0, 0];
        m.extend(keysym.to_be_bytes());
        self.send(&m);
    }

    /// Types `text`, character by character.
    pub fn type_text(&self, text: &str) {
        for c in text.chars() {
            self.key(key_of(c), true);
            self.key(key_of(c), false);
        }
    }

    /// Asks for another size. The server answers with the one it took.
    pub fn resize(&self, width: usize, height: usize) {
        let (w, h) = (width.clamp(64, MAX_SIDE) as u16, height.clamp(64, MAX_SIDE) as u16);
        let mut layout = lock(&self.frame).layout;
        layout[4..8].fill(0);
        layout[8..10].copy_from_slice(&w.to_be_bytes());
        layout[10..12].copy_from_slice(&h.to_be_bytes());
        let mut m = vec![251, 0];
        m.extend(w.to_be_bytes());
        m.extend(h.to_be_bytes());
        m.extend([1, 0]);
        m.extend(layout);
        self.send(&m);
    }

    /// A lost connection is the reading thread's to tell.
    fn send(&self, message: &[u8]) {
        let mut to = lock(&self.to);
        let _ = to.write_all(message).and_then(|()| to.flush());
    }
}

/// A character's X11 key number.
pub fn key_of(c: char) -> u32 {
    match c {
        '\n' | '\r' => 0xff0d,
        '\t' => 0xff09,
        '\u{8}' => 0xff08,
        ' '..='~' | '\u{a0}'..='\u{ff}' => c as u32,
        _ => 0x0100_0000 | c as u32,
    }
}

fn wrong(why: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.into())
}

fn bytes<const N: usize>(from: &mut impl Read) -> io::Result<[u8; N]> {
    let mut b = [0; N];
    from.read_exact(&mut b)?;
    Ok(b)
}

fn short(b: &[u8]) -> usize {
    usize::from(u16::from_be_bytes([b[0], b[1]]))
}

/// A text after its length.
fn text(from: &mut impl Read) -> io::Result<Vec<u8>> {
    let length = u32::from_be_bytes(bytes(from)?) as usize;
    let mut text = Vec::new();
    from.take(length as u64).read_to_end(&mut text)?;
    if text.len() != length {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(text)
}

fn greet(from: &mut impl Read, to: &mut impl Write) -> io::Result<Frame> {
    let version: [u8; 12] = bytes(from)?;
    if &version[..4] != b"RFB " {
        return Err(wrong("not a screen"));
    }
    to.write_all(b"RFB 003.008\n")?;
    to.flush()?;
    let kinds = usize::from(bytes::<1>(from)?[0]);
    let mut offered = vec![0; kinds];
    from.read_exact(&mut offered)?;
    if kinds == 0 {
        return Err(wrong(String::from_utf8_lossy(&text(from)?)));
    }
    if !offered.contains(&1) {
        return Err(wrong("the screen asks for a password"));
    }
    to.write_all(&[1])?;
    to.flush()?;
    if bytes::<4>(from)? != [0; 4] {
        return Err(wrong(String::from_utf8_lossy(&text(from)?)));
    }
    // Shared with anyone else who looks at it.
    to.write_all(&[1])?;
    to.flush()?;
    let start: [u8; 20] = bytes(from)?;
    text(from)?;
    // Pixels as a texture wants them: 32 bits, red first.
    to.write_all(&[0, 0, 0, 0, 32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 0, 8, 16, 0, 0, 0])?;
    let mut encodings = vec![2, 0, 0, 4];
    encodings.extend([COPY, RAW, NEW_LAYOUT, NEW_SIZE].iter().flat_map(|e| e.to_be_bytes()));
    to.write_all(&encodings)?;
    let mut frame = Frame::default();
    frame.resize(short(&start), short(&start[2..]))?;
    ask(to, &frame, false)?;
    Ok(frame)
}

/// Asks for what changed, or for everything.
fn ask(to: &mut (impl Write + ?Sized), frame: &Frame, changes: bool) -> io::Result<()> {
    let mut m = vec![3, u8::from(changes), 0, 0, 0, 0];
    m.extend((frame.width as u16).to_be_bytes());
    m.extend((frame.height as u16).to_be_bytes());
    to.write_all(&m)?;
    to.flush()
}

/// Reads one message of the server's.
fn message(from: &mut impl Read, to: &Mutex<Box<dyn Write + Send>>, frame: &Mutex<Frame>) -> io::Result<()> {
    match bytes::<1>(from)?[0] {
        0 => {
            let head: [u8; 3] = bytes(from)?;
            let mut new_size = false;
            for _ in 0..short(&head[1..]) {
                new_size |= rectangle(from, frame)?;
            }
            let mut now = lock(frame);
            now.version += 1;
            now.in_use = now.covered();
            ask(&mut **lock(to), &now, !new_size)
        }
        // Colours of a palette, which isn't in use.
        1 => {
            let head: [u8; 5] = bytes(from)?;
            io::copy(&mut from.take(6 * short(&head[3..]) as u64), &mut io::sink()).map(drop)
        }
        // A bell.
        2 => Ok(()),
        3 => {
            let _: [u8; 3] = bytes(from)?;
            let mut copied = text(from)?;
            copied.truncate(MAX_COPIED);
            // Latin-1, by the protocol.
            lock(frame).copied = Some(copied.into_iter().map(char::from).collect());
            Ok(())
        }
        other => Err(wrong(format!("a message of an unknown kind ({other})"))),
    }
}

/// One changed part of the screen. True when the screen's size changed.
fn rectangle(from: &mut impl Read, frame: &Mutex<Frame>) -> io::Result<bool> {
    let head: [u8; 12] = bytes(from)?;
    let [x, y, w, h] = [short(&head), short(&head[2..]), short(&head[4..]), short(&head[6..])];
    let kind = i32::from_be_bytes([head[8], head[9], head[10], head[11]]);
    match kind {
        RAW => {
            lock(frame).holds(x, y, w, h)?;
            // Read a row at a time, so that the window isn't kept waiting for the whole.
            let mut row = vec![0; w * 4];
            for line in y..y + h {
                from.read_exact(&mut row)?;
                for pixel in row.as_chunks_mut::<4>().0 {
                    pixel[3] = 255;
                }
                let mut now = lock(frame);
                let at = (line * now.width + x) * 4;
                now.rgba[at..at + w * 4].copy_from_slice(&row);
            }
            Ok(false)
        }
        COPY => {
            let source: [u8; 4] = bytes(from)?;
            let (sx, sy) = (short(&source), short(&source[2..]));
            let mut now = lock(frame);
            now.holds(x, y, w, h)?;
            now.holds(sx, sy, w, h)?;
            let width = now.width;
            let move_row = |i: usize, now: &mut Frame| {
                let start = ((sy + i) * width + sx) * 4;
                now.rgba.copy_within(start..start + w * 4, ((y + i) * width + x) * 4);
            };
            // From the end that the copy doesn't overwrite first.
            if sy < y {
                (0..h).rev().for_each(|i| move_row(i, &mut now))
            } else {
                (0..h).for_each(|i| move_row(i, &mut now))
            }
            Ok(false)
        }
        NEW_SIZE => {
            lock(frame).resize(w, h)?;
            Ok(true)
        }
        NEW_LAYOUT => {
            let screens = usize::from(bytes::<4>(from)?[0]);
            let mut first = [0; 16];
            for i in 0..screens {
                let screen: [u8; 16] = bytes(from)?;
                if i == 0 {
                    first = screen;
                }
            }
            let mut now = lock(frame);
            now.resizable = true;
            now.layout = first;
            // `y` says why a size asked for was refused: the old one stays.
            if y != 0 || (w, h) == (now.width, now.height) {
                return Ok(false);
            }
            now.resize(w, h)?;
            Ok(true)
        }
        other => Err(wrong(format!("pixels of an unknown kind ({other})"))),
    }
}

impl Frame {
    fn resize(&mut self, width: usize, height: usize) -> io::Result<()> {
        if width > MAX_SIDE || height > MAX_SIDE {
            return Err(wrong(format!("a screen of {width} x {height}")));
        }
        (self.width, self.height) = (width, height);
        self.rgba = [0, 0, 0, 255].repeat(width * height);
        Ok(())
    }

    fn holds(&self, x: usize, y: usize, w: usize, h: usize) -> io::Result<()> {
        if x + w <= self.width && y + h <= self.height { Ok(()) } else { Err(wrong("pixels outside the screen")) }
    }

    /// Whether more than the pointer is on the screen, which is black when empty.
    fn covered(&self) -> bool {
        // Every 13th pixel: enough to see a window.
        let seen = self.rgba.as_chunks::<4>().0.iter().step_by(13);
        let (all, lit) = seen.fold((0, 0), |(all, lit), p| (all + 1, lit + usize::from(p[..3] != [0, 0, 0])));
        lit * 100 > all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};

    /// A server with a 20 x 10 screen; what it does next is the test's.
    fn served(then: impl FnOnce(&mut TcpStream) + Send + 'static) -> (Screen, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            s.write_all(b"RFB 003.008\n").unwrap();
            assert_eq!(&bytes::<12>(&mut s).unwrap(), b"RFB 003.008\n");
            s.write_all(&[2, 2, 1]).unwrap();
            assert_eq!(bytes::<1>(&mut s).unwrap(), [1], "no password");
            s.write_all(&[0; 4]).unwrap();
            assert_eq!(bytes::<1>(&mut s).unwrap(), [1], "shared");
            let mut start = vec![0, 20, 0, 10];
            start.extend([0; 16]);
            start.extend([0, 0, 0, 2, b'h', b'i']);
            s.write_all(&start).unwrap();
            assert_eq!(bytes::<20>(&mut s).unwrap()[..4], [0; 4], "pixels");
            assert_eq!(bytes::<20>(&mut s).unwrap()[..4], [2, 0, 0, 4], "encodings");
            assert_eq!(bytes::<10>(&mut s).unwrap(), [3, 0, 0, 0, 0, 0, 0, 20, 0, 10], "everything");
            then(&mut s);
        });
        let to = TcpStream::connect(address).unwrap();
        (Screen::start(to.try_clone().unwrap(), to, || {}).unwrap(), server)
    }

    fn part(at: [u8; 4], kind: i32) -> Vec<u8> {
        let mut m = vec![0, at[0], 0, at[1], 0, at[2], 0, at[3]];
        m.extend(kind.to_be_bytes());
        m
    }

    fn until(screen: &Screen, done: impl Fn(&Frame) -> bool) {
        for _ in 0..500 {
            if done(&screen.frame()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("it never came");
    }

    #[test]
    fn pixels_copies_sizes_and_text() {
        let (screen, server) = served(|s| {
            let mut m = vec![0, 0, 0, 2];
            m.extend(part([2, 1, 4, 2], RAW));
            m.extend([10, 20, 30, 0].repeat(8));
            m.extend(part([3, 2, 4, 2], COPY));
            m.extend([0, 2, 0, 1]);
            m.extend([3, 0, 0, 0, 0, 0, 0, 3, b'a', 0xe9, b'b']);
            s.write_all(&m).unwrap();
            assert_eq!(bytes::<10>(s).unwrap()[..2], [3, 1], "then only changes");
            assert_eq!(bytes::<1>(s).unwrap(), [9], "the test has looked");
            let mut m = vec![0, 0, 0, 1];
            m.extend(part([0, 0, 30, 5], NEW_LAYOUT));
            m.extend([1, 0, 0, 0]);
            m.extend([0, 0, 0, 7, 0, 0, 0, 0, 0, 30, 0, 5, 0, 0, 0, 0]);
            s.write_all(&m).unwrap();
            assert_eq!(bytes::<10>(s).unwrap(), [3, 0, 0, 0, 0, 0, 0, 30, 0, 5], "a new screen whole");
            let asked: [u8; 24] = bytes(s).unwrap();
            assert_eq!(asked[..8], [251, 0, 0, 100, 0, 80, 1, 0]);
            assert_eq!(asked[8..], [0, 0, 0, 7, 0, 0, 0, 0, 0, 100, 0, 80, 0, 0, 0, 0], "its screen's number kept");
        });
        until(&screen, |f| f.version == 1 && f.copied.is_some());
        {
            let mut f = screen.frame();
            let at = |x: usize, y: usize| f.rgba[(y * 20 + x) * 4..][..4].to_vec();
            assert_eq!(at(2, 1), [10, 20, 30, 255]);
            assert_eq!(at(6, 3), [10, 20, 30, 255], "the copy's last pixel");
            assert_eq!(at(2, 3), [0, 0, 0, 255], "beside the copy");
            assert!(f.in_use);
            assert_eq!(f.copied.take().as_deref(), Some("aéb"));
        }
        screen.send(&[9]);
        until(&screen, |f| (f.width, f.height) == (30, 5) && f.resizable && !f.in_use);
        screen.resize(100, 80);
        server.join().unwrap();
        until(&screen, |f| f.ended.is_some());
    }

    #[test]
    fn pixels_outside_the_screen_end_it() {
        let (screen, server) = served(|s| {
            let mut m = vec![0, 0, 0, 1];
            m.extend(part([18, 0, 4, 1], RAW));
            s.write_all(&m).unwrap();
            let _ = bytes::<1>(s);
        });
        until(&screen, |f| f.ended.as_deref() == Some("pixels outside the screen"));
        drop(screen);
        server.join().unwrap();
    }

    #[test]
    fn keys_and_pointer() {
        let (screen, server) = served(|s| {
            assert_eq!(bytes::<6>(s).unwrap(), [5, 1, 0, 3, 1, 4]);
            assert_eq!(bytes::<8>(s).unwrap(), [4, 1, 0, 0, 1, 0, 0x20, 0xac]);
        });
        screen.pointer(3, 260, 1);
        screen.type_text("€");
        server.join().unwrap();
        assert_eq!([key_of('a'), key_of('\n'), key_of('é')], [0x61, 0xff0d, 0xe9]);
    }
}
