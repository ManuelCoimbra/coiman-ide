//! What a project tree and a search in all files need of Coiman: work on files that takes long or needs its libraries, news of the disk, icons,
//! and the search itself. What is done with them, and what is said about it, is for the program in CM.

use std::ffi::c_char;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use coiman_core::appearance::file_icons;
use coiman_core::editor::document::{DiskState, Document};
use coiman_core::editor::find::{self, FindOptions};
use coiman_core::editor::safe_save;
use coiman_core::launch::run::program_lines;
use coiman_core::project::file_ops::{copy_all, moved_path, remove_all};
use coiman_core::project::file_undo::{self, Action, FileUndo};
use coiman_core::project::finder::{rank, walker};
use coiman_core::project::project_tree::TEMPLATES;
use coiman_core::project::search::{Msg, Query, SearchHandle};
use coiman_core::project::watcher::{FileWatcher, same_path};
use coiman_core::t;
use serde_json::{Value, json};

use crate::frame::{folder_of, lend};
use crate::{Engine, c_text, given, with};

#[derive(Default)]
pub struct Project {
    watcher: Option<FileWatcher>,
    root: Option<PathBuf>,
    undo: FileUndo,
    /// What is being done to files, in a thread. One thing at a time.
    job: Option<Receiver<Done>>,
    search: Option<SearchHandle>,
    /// The paths of all files, for the filter of the tree, and a walk that finds them anew.
    index: Vec<String>,
    indexed: Option<PathBuf>,
    walk: Option<Receiver<Vec<String>>>,
    stale: bool,
}

/// How something went that was done to files.
#[derive(Default)]
struct Done {
    kind: &'static str,
    /// What was undone, or done again.
    label: String,
    moved: Vec<(PathBuf, PathBuf)>,
    gone: Vec<PathBuf>,
    made: Vec<PathBuf>,
    failed: Vec<String>,
    count: usize,
    files: usize,
    /// What can be undone now, and whether that is so because it was undone (`false`) or done again (`true`).
    left: Option<(Action, Option<bool>)>,
}

impl Project {
    pub fn watch_file(&mut self, path: &Path) {
        if let Some(w) = &mut self.watcher {
            w.watch_file(path);
        }
    }
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn to_trash(path: &Path) -> Result<(), String> {
    #[cfg(not(target_os = "android"))]
    return trash::delete(path).map_err(|e| e.to_string());
    #[cfg(target_os = "android")]
    {
        let _ = path;
        Err(t!("there's no Trash here: use Delete Permanently").to_owned())
    }
}

/// Takes what was deleted between two moments out of the Recycle Bin, as Coiman's own `restore` does. Gives what came back, and what did not.
#[cfg(any(windows, target_os = "linux"))]
fn restore(paths: &[PathBuf], since: i64, until: i64) -> (Vec<PathBuf>, Vec<String>) {
    let (mut back, mut failed) = (Vec::new(), Vec::new());
    let items = match trash::os_limited::list() {
        Ok(items) => items,
        Err(e) => return (back, vec![t!("the Recycle Bin can't be read: {e}", e = e)]),
    };
    let known: Vec<(PathBuf, i64)> = items.iter().map(|i| (i.original_path(), i.time_deleted)).collect();
    // Last deleted first, so that what was in a folder finds it back.
    for path in paths.iter().rev() {
        let why = if path.symlink_metadata().is_ok() {
            Some(t!("something else has that name now").to_owned())
        } else if !path.parent().is_some_and(Path::is_dir) {
            Some(t!("the folder it was in is gone").to_owned())
        } else if let Some(i) = file_undo::binned_item(&known, path, since, until) {
            match trash::os_limited::restore_all([items[i].clone()]) {
                Err(e) => Some(e.to_string()),
                Ok(()) if path.symlink_metadata().is_err() => Some(t!("the Recycle Bin kept it").to_owned()),
                Ok(()) => None,
            }
        } else {
            Some(t!("it wasn't found in the Recycle Bin").to_owned())
        };
        match why {
            None => back.push(path.clone()),
            Some(why) => failed.push(format!("{}: {why}", name(path))),
        }
    }
    back.reverse();
    (back, failed)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn restore(_: &[PathBuf], _: i64, _: i64) -> (Vec<PathBuf>, Vec<String>) {
    (Vec::new(), vec![t!("this system's Trash can't be asked to put things back: do it there").to_owned()])
}

/// Does `f` to each, and gives those for which it went well, and what went wrong.
fn each(paths: &[PathBuf], f: impl Fn(&Path) -> Result<(), String>) -> (Vec<PathBuf>, Vec<String>) {
    let (mut done, mut failed) = (Vec::new(), Vec::new());
    for path in paths {
        match f(path) {
            Ok(()) => done.push(path.clone()),
            Err(why) => failed.push(format!("{}: {why}", name(path))),
        }
    }
    (done, failed)
}

/// What somebody asks to be done to files. All of it happens in a thread.
enum Job {
    Copy(Vec<(PathBuf, PathBuf)>),
    Move(Vec<(PathBuf, PathBuf)>),
    Bin(Vec<PathBuf>),
    Delete(Vec<PathBuf>),
    Undo { action: Action, redo: bool },
    Replace { paths: Vec<PathBuf>, options: FindOptions, with: String },
}

impl Job {
    fn run(self) -> Done {
        match self {
            Job::Copy(pairs) => {
                let mut done = Done { kind: "copy", ..Done::default() };
                for (from, to) in pairs {
                    // The name was free a moment ago. Nothing is written over if it no longer is.
                    let did = if to.symlink_metadata().is_ok() {
                        Err(t!("something else has that name now").to_owned())
                    } else {
                        copy_all(&from, &to).map_err(|e| e.to_string())
                    };
                    match did {
                        Ok(()) => done.made.push(to),
                        Err(why) => done.failed.push(format!("{}: {why}", name(&from))),
                    }
                }
                done
            }
            Job::Move(pairs) => {
                let (moved, failed) = file_undo::move_pairs(&pairs);
                Done {
                    kind: "move",
                    left: Some((Action::Moved(moved.clone()), None)),
                    moved,
                    failed,
                    ..Done::default()
                }
            }
            Job::Bin(paths) => {
                let since = now();
                let (gone, failed) = each(&paths, to_trash);
                let left = Action::Binned { paths: gone.clone(), since, until: now() };
                Done { kind: "bin", gone, failed, left: Some((left, None)), ..Done::default() }
            }
            Job::Delete(paths) => {
                let (gone, failed) = each(&paths, |p| remove_all(p).map_err(|e| e.to_string()));
                Done { kind: "delete", gone, failed, ..Done::default() }
            }
            Job::Undo { action, redo } => {
                let mut done =
                    Done { kind: if redo { "redo" } else { "undo" }, label: action.label(), ..Done::default() };
                let left = match action {
                    Action::Moved(pairs) => {
                        let wanted = if redo { pairs } else { file_undo::reversed(&pairs) };
                        (done.moved, done.failed) = file_undo::move_pairs(&wanted);
                        Action::Moved(if redo { done.moved.clone() } else { file_undo::reversed(&done.moved) })
                    }
                    Action::Binned { paths, .. } if redo => {
                        let since = now();
                        (done.gone, done.failed) = each(&paths, to_trash);
                        Action::Binned { paths: done.gone.clone(), since, until: now() }
                    }
                    Action::Binned { paths, since, until } => {
                        (done.made, done.failed) = restore(&paths, since, until);
                        Action::Binned { paths: done.made.clone(), since, until }
                    }
                };
                done.left = Some((left, Some(redo)));
                done
            }
            Job::Replace { paths, options, with } => {
                let mut done = Done { kind: "replace", ..Done::default() };
                for path in paths {
                    // Only UTF-8: anything else would be damaged when it is written again.
                    let did = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| {
                        let (new, n) = find::replace_in_text(&text, &options, &with)?;
                        if n > 0 {
                            safe_save::write(&path, new).map_err(|e| e.to_string())?;
                        }
                        Ok(n)
                    });
                    match did {
                        Ok(n) => {
                            done.count += n;
                            done.files += usize::from(n > 0);
                        }
                        Err(_) => done.failed.push(name(&path)),
                    }
                }
                done
            }
        }
    }
}

fn options(v: &Value) -> FindOptions {
    let on = |key: &str| v[key].as_bool().unwrap_or(false);
    FindOptions {
        query: v["text"].as_str().unwrap_or_default().to_owned(),
        match_case: on("match_case"),
        whole_word: on("whole_word"),
        regex: on("regex"),
    }
}

impl Engine {
    /// Whether an open text is that of a file.
    fn has_open(&self, path: &Path) -> bool {
        self.open.iter().flatten().any(|o| o.doc.path.as_deref().is_some_and(|p| same_path(p, path)))
    }

    /// Open texts go where their files went.
    fn follow(&mut self, moved: &[(PathBuf, PathBuf)]) {
        for id in 0..self.open.len() {
            let mut path = self.open[id].as_ref().and_then(|o| o.doc.path.clone());
            let before = path.clone();
            for (from, to) in moved {
                path = path.map(|p| moved_path(&p, from, to).unwrap_or(p));
            }
            if path == before {
                continue;
            }
            if let Some(p) = &path {
                self.project.watch_file(p);
            }
            if let Some(Some(o)) = self.open.get_mut(id) {
                o.doc.path = path;
                o.doc.apply_rules(self.frame.settings());
            }
            self.sync(id as i64);
        }
    }

    pub fn doc(&mut self, id: i64) -> Option<&mut Document> {
        self.get(id).map(|o| &mut o.doc)
    }
}

/// Tells from now on what changes in a folder, or in none if it is empty. Of the folders in it, those that `engine_watch_folders` got are
/// watched. What was done to files in another folder can no longer be undone.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_watch(engine: *mut Engine, folder: *const c_char) {
    unsafe {
        with(engine, (), |e| {
            let root = folder_of(folder);
            let wake = e.wake;
            let watcher = e.project.watcher.get_or_insert_with(|| {
                FileWatcher::new(move || {
                    if let Some(wake) = wake {
                        wake();
                    }
                })
            });
            watcher.set_root(root.as_deref());
            if e.project.root != root {
                e.project.undo.clear();
                e.project.root = root;
            }
            let open: Vec<PathBuf> = e.open.iter().flatten().filter_map(|o| o.doc.path.clone()).collect();
            for path in open {
                e.project.watch_file(&path);
            }
        });
    }
}

/// Watches these folders too, one in each line, but not those in them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_watch_folders(engine: *mut Engine, folders: *const c_char) {
    unsafe {
        with(engine, (), |e| {
            if let Some(w) = &mut e.project.watcher {
                given(folders).lines().filter(|l| !l.is_empty()).for_each(|f| w.watch_dir(Path::new(f)));
            }
        });
    }
}

/// What changed on the disk since the last time: nothing (0), what is in some files (1), or which files there are (2). Open texts without changes
/// of their own are as their files are now. For the others see `engine_disk`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_changes(engine: *mut Engine) -> i32 {
    unsafe {
        with(engine, 0, |e| {
            // What moves now is told of once it has: an open text would seem to be deleted until then.
            if e.project.job.is_some() {
                return 0;
            }
            let Some(w) = &mut e.project.watcher else { return 0 };
            let changes = w.drain();
            for id in 0..e.open.len() {
                let Some(Some(o)) = e.open.get_mut(id) else { continue };
                let Some(path) = o.doc.path.clone() else { continue };
                if changes.paths.iter().any(|p| same_path(p, &path)) {
                    o.doc.check_disk();
                    e.sync(id as i64);
                }
            }
            if changes.structure {
                e.project.stale = true;
                e.frame.files_changed();
            }
            if changes.structure { 2 } else { i32::from(!changes.paths.is_empty()) }
        })
    }
}

/// How the file of a text is: as the text was when it was read or saved (0), changed by another program while the text has changes of its
/// own (1), or deleted (2).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_disk(engine: *mut Engine, id: i64) -> i32 {
    unsafe {
        with(engine, 0, |e| {
            e.doc(id).map_or(0, |d| match d.disk {
                DiskState::InSync => 0,
                DiskState::Changed => 1,
                DiskState::Deleted => 2,
            })
        })
    }
}

/// Takes the file as it is now instead of the text, or keeps the text, so that saving writes over the file.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_settle(engine: *mut Engine, id: i64, reload: bool) -> bool {
    unsafe {
        with(engine, false, |e| {
            let Some(doc) = e.doc(id) else { return false };
            let done = if reload {
                doc.reload_from_disk()
            } else {
                doc.keep_mine();
                Ok(())
            };
            e.sync(id);
            if let Err(why) = &done {
                e.error = c_text(why.to_string());
            }
            done.is_ok()
        })
    }
}

/// Where the file of a text is. It goes along when the file is moved here.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_path(engine: *mut Engine, id: i64) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            lend(e.doc(id).and_then(|d| d.path.as_ref()).map(|p| p.display().to_string()).unwrap_or_default())
        })
    }
}

/// Starts something with files in a thread, for which the window is woken. `job` is JSON: `do` is `copy` or `move` with `pairs`, `bin` or
/// `delete` with `paths`, `undo`, `redo`, or `replace` with `paths`, `query` and `with`. False if something is still being done, or there is nothing to undo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_files_do(engine: *mut Engine, job: *const c_char) -> bool {
    unsafe {
        with(engine, false, |e| {
            if e.project.job.is_some() {
                e.error = c_text(t!("Files are still being deleted or put back").to_owned());
                return false;
            }
            let v: Value = serde_json::from_str(&given(job)).unwrap_or_default();
            let path = |v: &Value| PathBuf::from(v.as_str().unwrap_or_default());
            let list = |key: &str| v[key].as_array().cloned().unwrap_or_default();
            let paths = || list("paths").iter().map(path).filter(|p| p.is_absolute()).collect::<Vec<_>>();
            let pairs = || {
                let all = list("pairs").iter().map(|p| (path(&p[0]), path(&p[1]))).collect::<Vec<_>>();
                all.into_iter().filter(|(from, to)| from.is_absolute() && to.is_absolute()).collect::<Vec<_>>()
            };
            let job = match v["do"].as_str().unwrap_or_default() {
                "copy" => Job::Copy(pairs()),
                "move" => Job::Move(pairs()),
                "bin" => Job::Bin(paths()),
                "delete" => Job::Delete(paths()),
                "replace" => Job::Replace {
                    // Those that are open change in the editor.
                    paths: paths().into_iter().filter(|p| !e.has_open(p)).collect(),
                    options: options(&v["query"]),
                    with: v["with"].as_str().unwrap_or_default().to_owned(),
                },
                what @ ("undo" | "redo") => {
                    let redo = what == "redo";
                    let undo = &mut e.project.undo;
                    match if redo { undo.take_redo() } else { undo.take_undo() } {
                        Some(action) => Job::Undo { action, redo },
                        None => {
                            let none = if redo {
                                t!("No move, rename or delete to do again")
                            } else {
                                t!("No move, rename or delete to undo")
                            };
                            e.error = c_text(none.to_owned());
                            return false;
                        }
                    }
                }
                other => {
                    e.error = c_text(format!("nothing is done for `{other}`"));
                    return false;
                }
            };
            let (tell, done) = channel();
            let wake = e.wake;
            std::thread::spawn(move || {
                // If it panics, that is told too, so that the next thing can be done.
                let did = catch_unwind(AssertUnwindSafe(|| job.run()));
                let _ = tell.send(did.unwrap_or_else(|_| Done {
                    kind: "error",
                    failed: vec!["something went wrong in the engine".to_owned()],
                    ..Done::default()
                }));
                if let Some(wake) = wake {
                    wake();
                }
            });
            e.project.job = Some(done);
            true
        })
    }
}

/// What the next `redo` deletes, one path in each line, so that the texts of those that are open can be saved first.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_redo_deletes(engine: *mut Engine) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            let Some(action) = e.project.undo.take_redo() else { return lend(String::new()) };
            let text = match &action {
                Action::Binned { paths, .. } => {
                    paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n")
                }
                Action::Moved(_) => String::new(),
            };
            e.project.undo.undid(action);
            lend(text)
        })
    }
}

/// How what `engine_files_do` started went, once, as JSON. Empty until then. Open texts are at the new places of their files then.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_files_done(engine: *mut Engine) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            let Some(done) = e.project.job.as_ref().and_then(|j| j.try_recv().ok()) else { return lend(String::new()) };
            e.project.job = None;
            e.project.stale = true;
            e.frame.files_changed();
            e.follow(&done.moved);
            match done.left {
                Some((action, None)) => e.project.undo.did(action),
                Some((action, Some(true))) => e.project.undo.redid(action),
                Some((action, Some(false))) => e.project.undo.undid(action),
                None => {}
            }
            let text = |p: &PathBuf| p.display().to_string();
            let all = json!({
                "kind": done.kind, "label": done.label, "count": done.count, "files": done.files, "failed": done.failed,
                "moved": done.moved.iter().map(|(from, to)| [text(from), text(to)]).collect::<Vec<_>>(),
                "gone": done.gone.iter().map(text).collect::<Vec<_>>(),
                "made": done.made.iter().map(text).collect::<Vec<_>>(),
            });
            lend(all.to_string())
        })
    }
}

/// The name of the icon of a file (0), a folder (1), one that is open (2), or the folder of the project (3). Empty if the icons have none
/// for it. See `engine_svg`. Any thread can call this one and the next two.
///
/// # Safety
/// `path` is null or ends with a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_icon(path: *const c_char, kind: i32, light: bool) -> *const c_char {
    let path = unsafe { given(path) };
    let icon = match kind {
        0 => Some(file_icons::icon_for(&path, light)),
        _ => file_icons::folder_icon_for(&path, kind >= 2, kind == 3, light),
    };
    // A picture that is no SVG is its own name, and long.
    lend(icon.unwrap_or_default().to_owned())
}

/// An icon as SVG, or `data:image/png;base64,…`. Empty if there is none with that name.
///
/// # Safety
/// As in `engine_icon`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_svg(icon: *const c_char) -> *const c_char {
    lend(file_icons::svg(&unsafe { given(icon) }).unwrap_or_default().to_owned())
}

/// Whether a file with this text starts a program.
///
/// # Safety
/// As in `engine_icon`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_starts(path: *const c_char, text: *const c_char) -> bool {
    let (path, text) = unsafe { (given(path), given(text)) };
    catch_unwind(AssertUnwindSafe(|| !program_lines(Path::new(&*path), &text).is_empty())).unwrap_or(false)
}

/// Another number when the icons are others.
#[unsafe(no_mangle)]
pub extern "C" fn engine_icons() -> i64 {
    file_icons::generation() as i64
}

/// What a new file can be, one in each line with tabs between: what it is called, the ending of its name, what `package.json` has to ask for, and the
/// name that it always has.
#[unsafe(no_mangle)]
pub extern "C" fn engine_templates() -> *const c_char {
    let line = |t: &coiman_core::project::project_tree::Template| {
        format!("{}\t{}\t{}\t{}", t.label, t.extension, t.needs, t.fixed_name().unwrap_or_default())
    };
    lend(TEMPLATES.iter().map(line).collect::<Vec<_>>().join("\n"))
}

/// The files of the folder that fit to what somebody typed, the best first. The first line is how many fit, with a 1 behind it while there can be
/// more, for which the window is woken. Each other one is a path in the folder.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_filter(
    engine: *mut Engine,
    folder: *const c_char,
    query: *const c_char,
    most: i64,
) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            let (root, wake, p) = (folder_of(folder), e.wake, &mut e.project);
            let Some(root) = root else { return lend("0\t0".to_owned()) };
            let other = p.indexed.as_ref() != Some(&root);
            if other || p.stale && p.walk.is_none() {
                if other {
                    p.index.clear();
                }
                p.stale = false;
                p.indexed = Some(root.clone());
                let (tell, found) = channel();
                p.walk = Some(found);
                std::thread::spawn(move || {
                    let files = walker(&root).build().flatten();
                    let files = files.filter(|f| f.file_type().is_some_and(|t| t.is_file()));
                    let _ = tell.send(
                        files
                            .filter_map(|f| f.path().strip_prefix(&root).ok().map(|p| p.to_string_lossy().into_owned()))
                            .collect(),
                    );
                    if let Some(wake) = wake {
                        wake();
                    }
                });
            }
            if let Some(found) = p.walk.as_ref().and_then(|w| w.try_recv().ok()) {
                (p.index, p.walk) = (found, None);
            }
            let found = rank(p.index.iter().map(String::as_str), &given(query));
            let mut out = format!("{}\t{}", found.len(), i32::from(p.walk.is_some()));
            for (i, _) in found.into_iter().take(usize::try_from(most).unwrap_or(0)) {
                out.push('\n');
                out += &p.index[i];
            }
            lend(out)
        })
    }
}

/// Searches all files of a folder in threads, instead of what was searched before. `query` is JSON with `text`, `match_case`, `whole_word`, `regex`,
/// `include`, `exclude` and `docs_only`. An empty text only stops the last search.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_search(engine: *mut Engine, folder: *const c_char, query: *const c_char) {
    unsafe {
        with(engine, (), |e| {
            e.project.search = None;
            let v: Value = serde_json::from_str(&given(query)).unwrap_or_default();
            let o = options(&v);
            let text = |key: &str| v[key].as_str().unwrap_or_default().to_owned();
            let (Some(root), false) = (folder_of(folder), o.query.is_empty()) else { return };
            let query = Query {
                text: o.query,
                match_case: o.match_case,
                whole_word: o.whole_word,
                regex: o.regex,
                include: text("include"),
                exclude: text("exclude"),
                docs_only: v["docs_only"].as_bool().unwrap_or(false),
            };
            let wake = e.wake;
            e.project.search = Some(SearchHandle::spawn(query, root, move || {
                if let Some(wake) = wake {
                    wake();
                }
            }));
        });
    }
}

/// What the search found since the last time, in lines, with tabs between the parts. `F` starts a file with its path, and `M` is a match in it: the line from 1,
/// the first and last character in it, the bytes of all matches in the text that follows, as `3-5,8-10`, and that text. `D` is the end, with the number of files and
/// whether there were too many matches, and `E` why it does not work. After `most` matches the rest waits for the next time, and the last line is `+`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_search_news(engine: *mut Engine, most: i64) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            let (mut out, mut count, most) = (String::new(), 0, usize::try_from(most).unwrap_or(0));
            let Some(search) = &e.project.search else { return lend(out) };
            let mut over = false;
            loop {
                if count >= most {
                    out += "+\n";
                    break;
                }
                match search.try_recv() {
                    Some(Msg::File(f)) => {
                        out += &format!("F\t{}\n", f.path.display());
                        count += f.matches.len();
                        for m in f.matches {
                            let ranges: Vec<String> =
                                m.ranges.iter().map(|(from, to)| format!("{from}-{to}")).collect();
                            let text = m.text.replace(['\n', '\r', '\0'], " ");
                            out +=
                                &format!("M\t{}\t{}\t{}\t{}\t{text}\n", m.line, m.cols.0, m.cols.1, ranges.join(","));
                        }
                    }
                    Some(Msg::Done { files_searched, truncated }) => {
                        out += &format!("D\t{files_searched}\t{}\n", i32::from(truncated));
                        over = true;
                        break;
                    }
                    Some(Msg::Error(why)) => {
                        out += &format!("E\t{}\n", why.replace('\n', " "));
                        over = true;
                        break;
                    }
                    None => break,
                }
            }
            if over {
                e.project.search = None;
            }
            lend(out)
        })
    }
}

/// Selects characters of a line, which starts at 0, as far as they are there.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_select(engine: *mut Engine, id: i64, line: i64, from: i64, to: i64) {
    unsafe {
        with(engine, (), |e| {
            if let Some(doc) = e.doc(id) {
                let b = &doc.buffer;
                let line = usize::try_from(line).unwrap_or(0).min(b.len_lines() - 1);
                let (start, end) = (b.line_start(line), b.line_end(line));
                let at = |c: i64| start.saturating_add(usize::try_from(c).unwrap_or(0)).min(end);
                let (from, to) = (at(from), at(to));
                doc.select(from, to);
            }
            e.sync(id);
        });
    }
}

/// Replaces all matches in a text, as one step that can be undone, and gives how many, or -1 if it does not work. `query` is as in `engine_search`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_replace(
    engine: *mut Engine,
    id: i64,
    query: *const c_char,
    replacement: *const c_char,
) -> i64 {
    unsafe {
        with(engine, -1, |e| {
            let v: Value = serde_json::from_str(&given(query)).unwrap_or_default();
            let Some(doc) = e.doc(id) else { return -1 };
            let done = doc.replace_all(&options(&v), &given(replacement));
            e.sync(id);
            done.map_or_else(
                |why| {
                    e.error = c_text(why);
                    -1
                },
                |n| n as i64,
            )
        })
    }
}
