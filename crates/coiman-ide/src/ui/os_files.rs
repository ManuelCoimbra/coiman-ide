//! Files shared with other programs: the system clipboard's files, files dragged out of the
//! window, dropped into it, and shown or opened by the system. Windows' own calls where there
//! are some (no crate needed), else `arboard` and the desktop's programs.

use std::path::{Path, PathBuf};

use egui::{Pos2, Rect};

/// What takes a file dropped on it from another program.
#[derive(Clone, Debug, PartialEq)]
pub enum Spot {
    Folder(PathBuf),
    /// A terminal, by its tab.
    Terminal(u64),
}

/// The spots drawn in a frame, the ones in front last.
#[derive(Clone, Default)]
struct Spots {
    frame: u64,
    spots: Vec<(Rect, Spot)>,
}

fn spots_id() -> egui::Id {
    egui::Id::unique("os_file_spots")
}

/// Says that `rect`, drawn this frame, takes dropped files.
pub fn spot(ctx: &egui::Context, rect: Rect, what: Spot) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        let all: &mut Spots = d.get_temp_mut_or_default(spots_id());
        if all.frame != frame {
            *all = Spots { frame, spots: Vec::new() };
        }
        all.spots.push((rect, what));
    });
}

/// The spot at `at`, of those drawn this frame.
pub fn spot_at(ctx: &egui::Context, at: Pos2) -> Option<(Rect, Spot)> {
    let all: Spots = ctx.data(|d| d.get_temp(spots_id()))?;
    all.spots.into_iter().rev().find(|(rect, _)| rect.contains(at))
}

/// Where the pointer is in the window. While files are dragged in from elsewhere the system
/// doesn't say, so it is asked.
pub fn pointer(ctx: &egui::Context) -> Option<Pos2> {
    #[cfg(windows)]
    if let Some((x, y)) = win::cursor() {
        let inner = ctx.input(|i| i.viewport().inner_rect)?;
        let ppp = ctx.pixels_per_point();
        return Some(Pos2::new(x as f32 / ppp - inner.min.x, y as f32 / ppp - inner.min.y));
    }
    ctx.pointer_latest_pos()
}

/// A path as a word of a shell's command line. `None` for a name that could do more than name
/// a file (a line break would run what's typed).
pub fn shell_word(path: &Path) -> Option<String> {
    let text = path.to_string_lossy().into_owned();
    if text.chars().any(char::is_control) {
        return None;
    }
    let plain = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '/' | '\\' | '~' | '+' | '=');
    if text.chars().all(plain) {
        return Some(text);
    }
    if cfg!(windows) {
        // No double quote can be in a Windows name. `$` and backquotes still mean something to
        // PowerShell in double quotes; its single quotes mean nothing to cmd.
        if text.contains(['$', '`', '%']) {
            return Some(format!("'{}'", text.replace('\'', "''")));
        }
        Some(format!("\"{text}\""))
    } else {
        Some(format!("'{}'", text.replace('\'', "'\\''")))
    }
}

/// Files the system would run rather than show: not opened from here.
pub fn runs(path: &Path) -> bool {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    matches!(
        ext.as_str(),
        "exe"
            | "com"
            | "bat"
            | "cmd"
            | "ps1"
            | "psm1"
            | "msi"
            | "msix"
            | "appx"
            | "msc"
            | "scr"
            | "pif"
            | "cpl"
            | "vbs"
            | "vbe"
            | "js"
            | "jse"
            | "wsf"
            | "wsh"
            | "hta"
            | "lnk"
            | "url"
            | "reg"
            | "jar"
            | "jnlp"
            | "chm"
            | "application"
            | "gadget"
            | "inf"
            | "scf"
            | "settingcontent-ms"
            | "desktop"
            | "appimage"
            | "command"
            | "app"
            | "sh"
            | "run"
            | "workflow"
            | "tool"
            | "py"
            | "pyw"
            | "pyc"
            | "pyz"
            | "rb"
            | "rbw"
            | "pl"
            | "ahk"
            | "au3"
            | "tcl"
    )
}

/// What "show it where it is" is called here.
pub fn reveal_label() -> &'static str {
    if cfg!(windows) {
        "Reveal in File Explorer"
    } else if cfg!(target_os = "macos") {
        "Reveal in Finder"
    } else {
        "Open Containing Folder"
    }
}

/// Shows a file in the system's file manager, picked in its folder where it can be.
pub fn reveal(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    return win::reveal(path);
    #[cfg(target_os = "macos")]
    return start("open", &[std::ffi::OsStr::new("-R"), path.as_os_str()]);
    #[cfg(not(any(windows, target_os = "macos")))]
    return start("xdg-open", &[path.parent().unwrap_or(path).as_os_str()]);
}

/// Opens a file with the program the system has for it. One that would run is refused.
pub fn open_default(path: &Path) -> Result<(), String> {
    if runs(path) {
        return Err("Programs and scripts aren't started from here: use Run, or reveal the file".to_owned());
    }
    #[cfg(windows)]
    return win::open(path);
    #[cfg(target_os = "macos")]
    return start("open", &[path.as_os_str()]);
    #[cfg(not(any(windows, target_os = "macos")))]
    return start("xdg-open", &[path.as_os_str()]);
}

#[cfg(not(windows))]
fn start(program: &str, args: &[&std::ffi::OsStr]) -> Result<(), String> {
    let child = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    match child {
        Ok(mut child) => {
            // Waited for, so it doesn't stay as a zombie.
            std::thread::spawn(move || child.wait());
            Ok(())
        }
        Err(e) => Err(format!("{program}: {e}")),
    }
}

/// Windows' "Open with" dialog for a file.
pub fn open_with(owner: isize, path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    return win::open_with(owner, path);
    #[cfg(not(windows))]
    {
        let _ = (owner, path);
        Err("Only Windows has this".to_owned())
    }
}

/// Windows' properties of a file or folder.
pub fn properties(owner: isize, path: &Path) {
    #[cfg(windows)]
    win::properties(owner, path);
    #[cfg(not(windows))]
    let _ = (owner, path);
}

/// Files on the system clipboard, and whether they were cut.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipFiles {
    pub files: Vec<PathBuf>,
    pub cut: bool,
}

/// Puts files on the system clipboard for any program, with their paths as text where both
/// can be there. Returns what tells them from later contents.
pub fn write_clipboard(owner: isize, files: &[PathBuf], cut: bool) -> Result<u32, String> {
    #[cfg(windows)]
    return win::write_clipboard(owner, files, cut);
    #[cfg(not(any(windows, target_os = "android")))]
    {
        let _ = (owner, cut);
        other::write(files)
    }
    #[cfg(target_os = "android")]
    {
        let _ = (owner, files, cut);
        Err("Android keeps no files on its clipboard".to_owned())
    }
}

pub fn read_clipboard() -> Option<ClipFiles> {
    #[cfg(windows)]
    return win::read_clipboard();
    #[cfg(not(any(windows, target_os = "android")))]
    return other::read();
    #[cfg(target_os = "android")]
    None
}

/// The clipboard's contents by number, where the system counts them.
pub fn clipboard_number() -> Option<u32> {
    #[cfg(windows)]
    return Some(win::clipboard_number());
    #[cfg(not(windows))]
    None
}

/// Empties the clipboard, after cut files were moved or the cut was given up.
pub fn clear_clipboard(owner: isize) {
    #[cfg(windows)]
    win::clear_clipboard(owner);
    #[cfg(not(any(windows, target_os = "android")))]
    {
        let _ = owner;
        other::clear();
    }
    #[cfg(target_os = "android")]
    let _ = owner;
}

/// Whether there may be something to paste as files: cheap enough for every frame.
pub fn may_paste() -> bool {
    #[cfg(windows)]
    return win::has_files_or_picture();
    // Asking takes a round trip to the clipboard's owner.
    #[cfg(not(any(windows, target_os = "android")))]
    return true;
    #[cfg(target_os = "android")]
    false
}

/// The clipboard's picture as a PNG file's bytes.
pub fn clipboard_picture() -> Option<Vec<u8>> {
    #[cfg(not(target_os = "android"))]
    {
        let picture = arboard::Clipboard::new().ok()?.get_image().ok()?;
        let (w, h) = (u32::try_from(picture.width).ok()?, u32::try_from(picture.height).ok()?);
        let rgba = image::RgbaImage::from_raw(w, h, picture.bytes.into_owned())?;
        let mut png = Vec::new();
        rgba.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
        Some(png)
    }
    #[cfg(target_os = "android")]
    None
}

/// Whether Ctrl+V is held down, asked of the keyboard itself. Windows only.
pub fn paste_keys_down() -> bool {
    #[cfg(windows)]
    return win::paste_keys_down();
    #[cfg(not(windows))]
    false
}

/// Whether the pointer is over another program's window (or the desktop): files dragged there
/// are dragged out. Windows only.
pub fn pointer_is_outside(window: isize) -> bool {
    #[cfg(windows)]
    return window != 0 && win::pointer_is_outside(window);
    #[cfg(not(windows))]
    {
        let _ = window;
        false
    }
}

/// Drags files out to other programs, until they're let go: copies or links of them, never a
/// move, so nothing leaves the project. Returns whether they were dropped. Windows only.
pub fn drag_out(window: isize, files: &[PathBuf]) -> bool {
    #[cfg(windows)]
    return win::drag_out(window, files);
    #[cfg(not(windows))]
    {
        let _ = (window, files);
        false
    }
}

#[cfg(not(any(windows, target_os = "android")))]
mod other {
    use std::path::PathBuf;
    use std::sync::Mutex;

    /// Kept: on Linux the clipboard's contents are its program's to hand out.
    static CLIPBOARD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

    fn with<T>(f: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>) -> Result<T, String> {
        let mut held = CLIPBOARD.lock().unwrap_or_else(|e| e.into_inner());
        if held.is_none() {
            *held = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
        }
        held.as_mut().map_or(Err("no clipboard".to_owned()), |c| f(c).map_err(|e| e.to_string()))
    }

    pub fn write(files: &[PathBuf]) -> Result<u32, String> {
        with(|c| c.set().file_list(files)).map(|()| 0)
    }

    pub fn read() -> Option<super::ClipFiles> {
        let files = with(|c| c.get().file_list()).ok().filter(|f| !f.is_empty())?;
        Some(super::ClipFiles { files, cut: false })
    }

    pub fn clear() {
        let _ = with(|c| c.clear());
    }
}

/// The bytes of a `CF_HDROP`: a header (where the names start, wide), then each path ended by
/// a zero, then one more.
#[cfg(any(windows, test))]
fn drop_files(files: &[PathBuf]) -> Vec<u8> {
    let mut out = vec![0u8; 20];
    out[0] = 20;
    out[16] = 1;
    for f in files {
        for unit in wide(&f.to_string_lossy()) {
            out.extend(unit.to_le_bytes());
        }
    }
    out.extend([0, 0]);
    out
}

/// The paths in a `CF_HDROP`'s bytes.
#[cfg(any(windows, test))]
fn read_drop_files(bytes: &[u8]) -> Vec<PathBuf> {
    let at = |i: usize| bytes.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (Some(start), Some(is_wide)) = (at(0), at(16)) else { return Vec::new() };
    // Programs that give names in the old code pages are none we know of.
    if is_wide == 0 {
        return Vec::new();
    }
    let names = bytes.get(start as usize..).unwrap_or_default();
    let units: Vec<u16> = names.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
    units.split(|&u| u == 0).take_while(|n| !n.is_empty()).map(|n| PathBuf::from(String::from_utf16_lossy(n))).collect()
}

#[cfg(any(windows, test))]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::path::{Path, PathBuf};

    use super::{ClipFiles, drop_files, read_drop_files, wide};

    type Ptr = *mut c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);

    #[repr(C)]
    struct OpenAsInfo {
        file: *const u16,
        class: *const u16,
        flags: i32,
    }

    #[repr(C)]
    struct FormatEtc {
        format: u16,
        device: Ptr,
        aspect: u32,
        index: i32,
        medium: u32,
    }

    #[repr(C)]
    struct StgMedium {
        kind: u32,
        memory: Ptr,
        release: Ptr,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(owner: isize) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, data: Ptr) -> Ptr;
        fn GetClipboardData(format: u32) -> Ptr;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn GetClipboardSequenceNumber() -> u32;
        fn RegisterClipboardFormatW(name: *const u16) -> u32;
        fn GetAsyncKeyState(key: i32) -> i16;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn ScreenToClient(window: isize, point: *mut Point) -> i32;
        fn WindowFromPoint(point: Point) -> isize;
        fn GetAncestor(window: isize, flags: u32) -> isize;
        fn PostMessageW(window: isize, message: u32, wparam: usize, lparam: isize) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> Ptr;
        fn GlobalFree(data: Ptr) -> Ptr;
        fn GlobalLock(data: Ptr) -> Ptr;
        fn GlobalUnlock(data: Ptr) -> i32;
        fn GlobalSize(data: Ptr) -> usize;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ILCreateFromPathW(path: *const u16) -> Ptr;
        fn ILFree(list: Ptr);
        fn SHCreateDataObject(
            folder: Ptr,
            count: u32,
            items: *const Ptr,
            inner: Ptr,
            iid: *const Guid,
            out: *mut Ptr,
        ) -> i32;
        fn SHDoDragDrop(window: isize, data: Ptr, source: Ptr, allowed: u32, done: *mut u32) -> i32;
        fn SHOpenFolderAndSelectItems(folder: Ptr, count: u32, items: *const Ptr, flags: u32) -> i32;
        fn ShellExecuteW(
            window: isize,
            verb: *const u16,
            file: *const u16,
            args: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
        fn SHObjectProperties(window: isize, kind: u32, name: *const u16, page: *const u16) -> i32;
        fn SHOpenWithDialog(window: isize, info: *const OpenAsInfo) -> i32;
    }

    const CF_DIB: u32 = 8;
    const CF_UNICODETEXT: u32 = 13;
    const CF_HDROP: u32 = 15;
    const GMEM_MOVEABLE: u32 = 2;
    const EFFECT_COPY: u32 = 1;
    const EFFECT_MOVE: u32 = 2;
    const EFFECT_LINK: u32 = 4;
    /// Contents larger than this aren't a list of files anyone copied.
    const MAX_LIST: usize = 16 << 20;

    fn path_wide(path: &Path) -> Vec<u16> {
        // The shell doesn't take `\\?\` paths, nor `/`.
        let text = path.to_string_lossy().replace('/', "\\");
        wide(text.strip_prefix(r"\\?\").unwrap_or(&text))
    }

    /// `bytes` in memory other programs can be given.
    fn global(bytes: &[u8]) -> Option<Ptr> {
        // SAFETY: memory of `bytes`' length, written while locked, freed if it can't be.
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            if memory.is_null() {
                return None;
            }
            let at = GlobalLock(memory);
            if at.is_null() {
                GlobalFree(memory);
                return None;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), at.cast::<u8>(), bytes.len());
            GlobalUnlock(memory);
            Some(memory)
        }
    }

    /// The paths as other programs read them: no `\\?\`, no `/`.
    fn plain(files: &[PathBuf]) -> Vec<PathBuf> {
        files.iter().map(|f| PathBuf::from(String::from_utf16_lossy(&path_wide(f)).trim_end_matches('\0'))).collect()
    }

    /// Adds the plain list of files to dragged data, which the shell's own leaves out for files
    /// not given by their folder, and most programs look for.
    fn add_file_list(data: Ptr, files: &[PathBuf]) {
        type SetData = unsafe extern "system" fn(Ptr, *const FormatEtc, *const StgMedium, i32) -> i32;
        const CONTENT: u32 = 1;
        const IN_MEMORY: u32 = 1;
        let Some(memory) = global(&drop_files(&plain(files))) else { return };
        let format = FormatEtc {
            format: CF_HDROP as u16,
            device: std::ptr::null_mut(),
            aspect: CONTENT,
            index: -1,
            medium: IN_MEMORY,
        };
        let medium = StgMedium { kind: IN_MEMORY, memory, release: std::ptr::null_mut() };
        // SAFETY: an IDataObject's eighth function is SetData; it owns the memory once it has
        // taken it (the last argument), else it is freed here.
        unsafe {
            let table = *data.cast::<*const SetData>();
            if (*table.add(7))(data, &format, &medium, 1) < 0 {
                GlobalFree(memory);
            }
        }
    }

    /// An open clipboard, closed when dropped. Another program may hold it a moment.
    struct Clipboard;

    impl Clipboard {
        fn open(owner: isize) -> Option<Self> {
            for _ in 0..10 {
                // SAFETY: a window of ours, or none.
                if unsafe { OpenClipboard(owner) } != 0 {
                    return Some(Self);
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            None
        }

        fn put(&self, format: u32, bytes: &[u8]) -> bool {
            let Some(memory) = global(bytes) else { return false };
            // SAFETY: the clipboard owns the memory once it has taken it, else it is freed here.
            unsafe {
                if SetClipboardData(format, memory).is_null() {
                    GlobalFree(memory);
                    return false;
                }
            }
            true
        }

        fn get(&self, format: u32) -> Option<Vec<u8>> {
            // SAFETY: the clipboard's memory, read while it's open and locked, its length asked.
            unsafe {
                let memory = GetClipboardData(format);
                if memory.is_null() {
                    return None;
                }
                let size = GlobalSize(memory);
                if size == 0 || size > MAX_LIST {
                    return None;
                }
                let at = GlobalLock(memory);
                if at.is_null() {
                    return None;
                }
                let bytes = std::slice::from_raw_parts(at.cast::<u8>(), size).to_vec();
                GlobalUnlock(memory);
                Some(bytes)
            }
        }
    }

    impl Drop for Clipboard {
        fn drop(&mut self) {
            // SAFETY: it was opened by this thread.
            unsafe { CloseClipboard() };
        }
    }

    fn effect_format() -> u32 {
        // SAFETY: a string ended by a zero.
        unsafe { RegisterClipboardFormatW(wide("Preferred DropEffect").as_ptr()) }
    }

    pub fn write_clipboard(owner: isize, files: &[PathBuf], cut: bool) -> Result<u32, String> {
        let plain = plain(files);
        let text: Vec<String> = plain.iter().map(|p| p.display().to_string()).collect();
        let text: Vec<u8> = wide(&text.join("\r\n")).iter().flat_map(|u| u.to_le_bytes()).collect();
        let effect = if cut { EFFECT_MOVE } else { EFFECT_COPY | EFFECT_LINK };
        {
            let Some(clipboard) = Clipboard::open(owner) else {
                return Err("Another program is using the clipboard: try again".to_owned());
            };
            // SAFETY: open, by this thread.
            unsafe { EmptyClipboard() };
            if !clipboard.put(CF_HDROP, &drop_files(&plain)) {
                return Err("Windows didn't take the files on the clipboard".to_owned());
            }
            clipboard.put(effect_format(), &effect.to_le_bytes());
            clipboard.put(CF_UNICODETEXT, &text);
        }
        Ok(clipboard_number())
    }

    pub fn read_clipboard() -> Option<ClipFiles> {
        if !has(CF_HDROP) {
            return None;
        }
        let clipboard = Clipboard::open(0)?;
        let files = read_drop_files(&clipboard.get(CF_HDROP)?);
        if files.is_empty() {
            return None;
        }
        let effect = clipboard
            .get(effect_format())
            .and_then(|b| b.get(..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])));
        let cut = effect.is_some_and(|e| e & EFFECT_MOVE != 0 && e & EFFECT_COPY == 0);
        Some(ClipFiles { files, cut })
    }

    fn has(format: u32) -> bool {
        // SAFETY: a plain question.
        unsafe { IsClipboardFormatAvailable(format) != 0 }
    }

    pub fn has_files_or_picture() -> bool {
        has(CF_HDROP) || has(CF_DIB)
    }

    pub fn clipboard_number() -> u32 {
        // SAFETY: a plain question.
        unsafe { GetClipboardSequenceNumber() }
    }

    pub fn clear_clipboard(owner: isize) {
        if let Some(_open) = Clipboard::open(owner) {
            // SAFETY: open, by this thread.
            unsafe { EmptyClipboard() };
        }
    }

    pub fn paste_keys_down() -> bool {
        const VK_SHIFT: i32 = 0x10;
        const VK_CONTROL: i32 = 0x11;
        const VK_MENU: i32 = 0x12;
        // SAFETY: plain questions.
        let down = |key: i32| unsafe { GetAsyncKeyState(key) } < 0;
        down(i32::from(b'V')) && down(VK_CONTROL) && !down(VK_SHIFT) && !down(VK_MENU)
    }

    pub fn cursor() -> Option<(i32, i32)> {
        let mut p = Point { x: 0, y: 0 };
        // SAFETY: a point to write to.
        (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
    }

    pub fn pointer_is_outside(window: isize) -> bool {
        const GA_ROOTOWNER: u32 = 3;
        let Some((x, y)) = cursor() else { return false };
        // SAFETY: plain questions about windows. A window we own (the page preview's) counts
        // as ours.
        unsafe { GetAncestor(WindowFromPoint(Point { x, y }), GA_ROOTOWNER) != window }
    }

    /// Paths as the shell knows them, freed when dropped.
    struct Items(Vec<Ptr>);

    impl Items {
        fn of<'a>(paths: impl IntoIterator<Item = &'a PathBuf>) -> Option<Self> {
            let mut items = Items(Vec::new());
            for p in paths {
                // SAFETY: a string ended by a zero.
                let item = unsafe { ILCreateFromPathW(path_wide(p).as_ptr()) };
                if item.is_null() {
                    return None;
                }
                items.0.push(item);
            }
            (!items.0.is_empty()).then_some(items)
        }
    }

    impl Drop for Items {
        fn drop(&mut self) {
            for item in &self.0 {
                // SAFETY: made by ILCreateFromPathW, freed once.
                unsafe { ILFree(*item) };
            }
        }
    }

    pub fn drag_out(window: isize, files: &[PathBuf]) -> bool {
        const IDATAOBJECT: Guid = Guid(0x0000_010E, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
        const DRAGDROP_S_DROP: i32 = 0x0004_0100;
        const WM_LBUTTONUP: u32 = 0x0202;
        let Some(items) = Items::of(files) else { return false };
        let mut data: Ptr = std::ptr::null_mut();
        // SAFETY: as many items as said, alive for the call; COM was started on this thread by
        // the window's own drop target.
        let made = unsafe {
            SHCreateDataObject(
                std::ptr::null_mut(),
                items.0.len() as u32,
                items.0.as_ptr(),
                std::ptr::null_mut(),
                &IDATAOBJECT,
                &mut data,
            )
        };
        if made < 0 || data.is_null() {
            return false;
        }
        add_file_list(data, files);
        let mut done = 0u32;
        // SAFETY: the data object just made; no drop source, so the shell's own is used.
        let result = unsafe { SHDoDragDrop(window, data, std::ptr::null_mut(), EFFECT_COPY | EFFECT_LINK, &mut done) };
        // SAFETY: a COM object's third function is Release, called once for the reference made
        // above. The button's release went to the drag, so the window is told of it.
        unsafe {
            let table = *data.cast::<*const unsafe extern "system" fn(Ptr) -> u32>();
            (*table.add(2))(data);
            let mut p = Point { x: 0, y: 0 };
            GetCursorPos(&mut p);
            ScreenToClient(window, &mut p);
            let at = ((p.y as u16 as u32) << 16 | p.x as u16 as u32) as isize;
            PostMessageW(window, WM_LBUTTONUP, 0, at);
        }
        result == DRAGDROP_S_DROP && done != 0
    }

    pub fn reveal(path: &Path) -> Result<(), String> {
        let path = path.to_path_buf();
        let Some(item) = Items::of([&path]) else { return Err("Windows doesn't find it".to_owned()) };
        // SAFETY: an item that lives for the call; none picked inside it means it is the one
        // picked in its folder.
        let result = unsafe { SHOpenFolderAndSelectItems(item.0[0], 0, std::ptr::null(), 0) };
        if result < 0 { Err(format!("Windows couldn't show it ({result:#x})")) } else { Ok(()) }
    }

    pub fn open(path: &Path) -> Result<(), String> {
        const SW_SHOWNORMAL: i32 = 1;
        // SAFETY: strings ended by a zero, alive for the call.
        let result = unsafe {
            ShellExecuteW(
                0,
                wide("open").as_ptr(),
                path_wide(path).as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if result > 32 { Ok(()) } else { Err("Windows has no program for it: try Open With…".to_owned()) }
    }

    pub fn open_with(owner: isize, path: &Path) -> Result<(), String> {
        const OAIF_EXEC: i32 = 4;
        const CANCELLED: i32 = 0x8007_04C7_u32 as i32;
        let file = path_wide(path);
        let info = OpenAsInfo { file: file.as_ptr(), class: std::ptr::null(), flags: OAIF_EXEC };
        // SAFETY: the struct and its string live for the call.
        let result = unsafe { SHOpenWithDialog(owner, &info) };
        if result < 0 && result != CANCELLED { Err(format!("Windows couldn't ask ({result:#x})")) } else { Ok(()) }
    }

    pub fn properties(owner: isize, path: &Path) {
        const SHOP_FILEPATH: u32 = 2;
        // SAFETY: a string ended by a zero, alive for the call.
        unsafe { SHObjectProperties(owner, SHOP_FILEPATH, path_wide(path).as_ptr(), std::ptr::null()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_file_lists() {
        let files = vec![PathBuf::from(r"C:\a b\é.txt"), PathBuf::from(r"D:\x")];
        let bytes = drop_files(&files);
        assert_eq!(read_drop_files(&bytes), files);
        assert!(bytes.ends_with(&[0, 0, 0, 0]));
        // Cut short, empty, or not wide: nothing, and no panic.
        for n in 0..bytes.len() {
            read_drop_files(&bytes[..n]);
        }
        let mut old = bytes.clone();
        old[16] = 0;
        assert!(read_drop_files(&old).is_empty());
        let mut far = bytes;
        far[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(read_drop_files(&far).is_empty());
    }

    #[test]
    fn paths_as_shell_words() {
        assert_eq!(shell_word(Path::new("/a/b-c.txt")).unwrap(), "/a/b-c.txt");
        assert_eq!(shell_word(Path::new("a\nrm")), None, "a line break would run it");
        let word = shell_word(Path::new("/a b & c")).unwrap();
        assert!(word == "\"/a b & c\"" || word == "'/a b & c'", "{word}");
        let word = shell_word(Path::new("/a/$(x) 'y'")).unwrap();
        assert!(word.starts_with('\'') && word.ends_with('\''), "{word}");
    }

    #[test]
    fn what_runs_is_not_opened() {
        for p in ["a.exe", "B.BAT", "c.ps1", "d.lnk", "e.sh", "f.JS"] {
            assert!(runs(Path::new(p)), "{p}");
            assert!(open_default(Path::new(p)).is_err());
        }
        for p in ["a.png", "b.pdf", "c.docx", "noext"] {
            assert!(!runs(Path::new(p)), "{p}");
        }
    }

    #[test]
    fn the_spot_in_front_takes_the_drop() {
        let ctx = egui::Context::default();
        let rect = |x: f32, w: f32| Rect::from_min_size(Pos2::new(x, 0.0), egui::vec2(w, 10.0));
        spot(&ctx, rect(0.0, 100.0), Spot::Folder("all".into()));
        spot(&ctx, rect(10.0, 10.0), Spot::Folder("row".into()));
        let at = |x: f32| spot_at(&ctx, Pos2::new(x, 5.0)).map(|s| s.1);
        assert_eq!(at(15.0), Some(Spot::Folder("row".into())));
        assert_eq!(at(50.0), Some(Spot::Folder("all".into())));
        assert_eq!(at(150.0), None);
    }

    /// Through the real clipboard, put back after. Run by hand: it's the user's.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn real_clipboard() {
        let files = vec![std::env::current_exe().unwrap()];
        for cut in [false, true] {
            let n = write_clipboard(0, &files, cut).unwrap();
            assert_eq!(clipboard_number(), Some(n));
            assert_eq!(read_clipboard(), Some(ClipFiles { files: files.clone(), cut }));
        }
    }
}
