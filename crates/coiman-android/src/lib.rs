//! Coiman IDE as an Android app: the system starts the native Activity, which calls
//! [`android_main`]; that opens the same editor the desktop has, in the phone's window.
//!
//! Coiman opens and edits files in its own storage (step 1 of `docs/ANDROID-APP.md`), and its
//! terminal runs a shell: the APK's own Linux system when it carries one (step 4, unpacked into
//! `files/usr` on the first start), else Android's `/system/bin/sh`.

#[cfg(target_os = "android")]
use winit::platform::android::activity::{AndroidApp, ndk};

#[cfg(target_os = "android")]
mod outside;

/// Where the system starts the app.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    // Settings, the session and the log go in the app's own folder: Android sets no HOME.
    if let Some(dir) = home(&app) {
        let projects = dir.join("projects");
        let _ = std::fs::create_dir_all(&projects);
        // SAFETY: first thing in the app, before any thread starts.
        unsafe {
            std::env::set_var("HOME", &dir);
            std::env::set_var("XDG_CONFIG_HOME", dir.join("config"));
            std::env::set_var("TMPDIR", dir.join("tmp"));
        }
        let _ = std::fs::create_dir_all(dir.join("tmp"));
    }
    let unpacked = home(&app).and_then(|dir| system(&app, &dir));
    coiman_core::applog::start();
    coiman_core::applog::info("started on Android");
    if let Some(line) = unpacked {
        coiman_core::applog::info(&line);
    }
    // The project open last time comes back by itself.
    let open = coiman_core::project::session::load().and_then(|s| s.root).is_some_and(|r| r.is_dir());
    let home_dir = std::env::var_os("HOME").filter(|_| !open);
    let start = home_dir.map(|home| std::path::PathBuf::from(home).join("projects"));
    if let Some(dir) = home(&app) {
        // Beside the window: it takes some seconds, once.
        std::thread::spawn(move || match coiman_core::terminal::bootstrap::set_up(&dir.join("usr")) {
            Ok(true) => coiman_core::applog::info("set up the Linux system's packages"),
            Ok(false) => {}
            Err(e) => coiman_core::applog::warn(&format!("the Linux system's packages weren't all set up: {e}")),
        });
    }
    if let Some(dir) = home(&app) {
        // Where programs of the Ubuntu in `linux` draw their windows (android/linux/linux).
        let at = dir.join("linux/ubuntu/tmp/coiman-screen");
        coiman_ide::hooks::set_screen(Box::new(move || {
            let from = std::os::unix::net::UnixStream::connect(&at).ok()?;
            let to = from.try_clone().ok()?;
            Some((Box::new(from), Box::new(to)))
        }));
    }
    let (from, to) = (app.clone(), app.clone());
    coiman_ide::hooks::set_clipboard(coiman_ide::hooks::Clipboard {
        get: Box::new(move || clipboard(&from, None).unwrap_or_default()),
        set: Box::new(move |text| drop(clipboard(&to, Some(text)))),
    });
    let bars = app.clone();
    coiman_ide::hooks::set_theme_told(Box::new(move |dark| {
        let app = bars.clone();
        // Only Android's own thread may touch the window.
        bars.run_on_java_main_thread(Box::new(move || status_bar(&app, dark)));
    }));
    let window = app.clone();
    coiman_ide::hooks::set_clear_area(Box::new(move || {
        let r = window.content_rect();
        Some([r.left, r.top, r.right, r.bottom])
    }));
    let typing = app.clone();
    coiman_ide::hooks::set_keyboard(Box::new(move |now| {
        if let Err(e) = tell_typing(&typing, now) {
            coiman_core::applog::warn(&format!("the keyboard: {e}"));
        }
    }));
    outside::set_up(&app);
    let jobs = app.clone();
    std::thread::spawn(move || tell_jobs(&jobs));
    let window = app.clone();
    let options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    let result = eframe::run_native(
        "Coiman IDE",
        options,
        Box::new(move |cc| {
            let _ = FRAME.set(cc.egui_ctx.clone());
            // winit doesn't say when the keyboard or a bar comes or goes, so it is looked at here.
            let ctx = cc.egui_ctx.clone();
            std::thread::spawn(move || {
                let mut before = window.content_rect();
                let keys = || {
                    let now = window.config();
                    now.keyboard() == ndk::configuration::Keyboard::Qwerty
                        && now.keys_hidden() != ndk::configuration::KeysHidden::Yes
                };
                coiman_ide::hooks::set_hard_keyboard(keys());
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(150));
                    coiman_ide::hooks::set_hard_keyboard(keys());
                    let now = window.content_rect();
                    if now != before {
                        before = now;
                        ctx.request_repaint();
                    }
                }
            });
            Ok(Box::new(coiman_ide::CodeApp::new(start, &cc.egui_ctx)))
        }),
    );
    if let Err(e) = result {
        coiman_core::applog::warn(&format!("the window closed with an error: {e}"));
    }
    coiman_core::applog::close();
}

/// Dark or light text in the status and navigation bars, to be seen on Coiman's page.
#[cfg(target_os = "android")]
fn status_bar(app: &AndroidApp, dark: bool) {
    use jni::objects::JObject;
    // `View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR` and `…_NAVIGATION_BAR`.
    const LIGHT: i32 = 0x2000 | 0x10;
    // SAFETY: both are the running app's, and stay for as long as it does.
    let (vm, activity) = unsafe {
        let Ok(vm) = jni::JavaVM::from_raw(app.vm_as_ptr().cast()) else { return };
        (vm, JObject::from_raw(app.activity_as_ptr().cast()))
    };
    let Ok(mut env) = vm.attach_current_thread() else { return };
    let result = env.with_local_frame(8, |env| -> jni::errors::Result<()> {
        let window = env.call_method(&activity, "getWindow", "()Landroid/view/Window;", &[])?.l()?;
        let view = env.call_method(&window, "getDecorView", "()Landroid/view/View;", &[])?.l()?;
        let now = env.call_method(&view, "getSystemUiVisibility", "()I", &[])?.i()?;
        let wanted = if dark { now & !LIGHT } else { now | LIGHT };
        env.call_method(&view, "setSystemUiVisibility", "(I)V", &[wanted.into()])?;
        Ok(())
    });
    if let Err(e) = result {
        let _ = env.exception_clear();
        coiman_core::applog::warn(&format!("the status bar: {e}"));
    }
}

/// Keeps Android told about what runs in the terminals, for as long as the app lives: while
/// something does, a service with a notification keeps the app from being ended.
#[cfg(target_os = "android")]
fn tell_jobs(app: &AndroidApp) {
    let mut told = String::new();
    let mut waited = 0;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let mut names: Vec<String> = coiman_core::terminal::jobs::running().into_iter().map(|j| j.name).collect();
        names.dedup();
        let names = names.join(", ");
        // Most commands are over at once: no notification for those.
        waited = if names.is_empty() { 0 } else { waited + 1 };
        if names == told || (waited < 4 && told.is_empty()) {
            continue;
        }
        match jobs_service(app, &names) {
            Ok(()) => told = names,
            Err(e) => coiman_core::applog::warn(&format!("the notification about what runs: {e}")),
        }
    }
}

/// Starts, changes or (with no names) ends the service.
#[cfg(target_os = "android")]
fn jobs_service(app: &AndroidApp, names: &str) -> jni::errors::Result<()> {
    use jni::objects::{JClass, JObject, JValue};
    // SAFETY: both are the running app's, and stay for as long as it does.
    let (vm, activity) =
        unsafe { (jni::JavaVM::from_raw(app.vm_as_ptr().cast())?, JObject::from_raw(app.activity_as_ptr().cast())) };
    let mut env = vm.attach_current_thread()?;
    let result = env.with_local_frame(16, |env| -> jni::errors::Result<()> {
        // A thread of Rust's finds only Android's own classes: the app's come from its loader.
        let kind = "()Ljava/lang/ClassLoader;";
        let loader = env.call_method(&activity, "getClassLoader", kind, &[])?.l()?;
        let name = env.new_string("io.github.manuelcoimbra.coimanide.JobsService")?;
        let kind = "(Ljava/lang/String;)Ljava/lang/Class;";
        let class: JClass = env.call_method(&loader, "loadClass", kind, &[(&name).into()])?.l()?.into();
        let [title, stop] = coiman_ide::hooks::jobs_words();
        let (title, stop) = (env.new_string(title)?, env.new_string(stop)?);
        let names: JObject = if names.is_empty() { JObject::null() } else { env.new_string(names)?.into() };
        let kind = "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
        let values = [(&activity).into(), (&title).into(), JValue::Object(&names), (&stop).into()];
        env.call_static_method(&class, "show", kind, &values)?;
        Ok(())
    });
    if result.is_err() {
        let _ = env.exception_clear();
    }
    result
}

/// For a frame when the keyboard typed something.
#[cfg(target_os = "android")]
static FRAME: std::sync::OnceLock<eframe::egui::Context> = std::sync::OnceLock::new();

/// Tells the view the keyboard types into (TypingView.java) what takes text now.
#[cfg(target_os = "android")]
fn tell_typing(app: &AndroidApp, now: &coiman_ide::hooks::Typing) -> jni::errors::Result<()> {
    use coiman_ide::hooks::TypingKind;
    use jni::objects::{JObject, JValue};
    // SAFETY: both are the running app's, and stay for as long as it does.
    let (vm, activity) =
        unsafe { (jni::JavaVM::from_raw(app.vm_as_ptr().cast())?, JObject::from_raw(app.activity_as_ptr().cast())) };
    let mut env = vm.attach_current_thread()?;
    let kind = match now.kind {
        TypingKind::Code => 0,
        TypingKind::Prose => 1,
        TypingKind::Terminal => 2,
    };
    let result = env.with_local_frame(4, |env| -> jni::errors::Result<()> {
        let (line, cursor): (JObject, usize) = match &now.line {
            Some((line, cursor)) => (env.new_string(line)?.into(), *cursor),
            None => (JObject::null(), 0),
        };
        let values = [
            now.field.into(),
            JValue::Int(kind),
            JValue::Object(&line),
            JValue::Int(cursor as i32),
            now.seen.into(),
            now.again.into(),
        ];
        env.call_method(&activity, "type", "(JILjava/lang/String;IIZ)V", &values)?;
        Ok(())
    });
    if result.is_err() {
        let _ = env.exception_clear();
    }
    result
}

/// What the keyboard typed.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_manuelcoimbra_coimanide_TypingView_typed(
    mut env: jni::JNIEnv,
    _class: jni::objects::JClass,
    change: jni::sys::jint,
    to: jni::sys::jint,
    delete: jni::sys::jint,
    text: jni::objects::JString,
    then: jni::sys::jint,
) {
    let text = env.get_string(&text).map(String::from).unwrap_or_default();
    coiman_ide::hooks::typed(coiman_ide::hooks::Typed { change, to, delete, text, then });
    if let Some(ctx) = FRAME.get() {
        ctx.request_repaint();
    }
}

/// Stop, in the notification.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_manuelcoimbra_coimanide_JobsService_stopJobs(
    _env: jni::JNIEnv,
    _class: jni::objects::JClass,
) {
    coiman_core::terminal::jobs::stop();
}

/// Puts text on the phone's clipboard, or says what is on it.
#[cfg(target_os = "android")]
fn clipboard(app: &AndroidApp, put: Option<&str>) -> Option<String> {
    use jni::objects::{JObject, JString};
    // SAFETY: both are the running app's, and stay for as long as it does.
    let (vm, activity) = unsafe {
        (jni::JavaVM::from_raw(app.vm_as_ptr().cast()).ok()?, JObject::from_raw(app.activity_as_ptr().cast()))
    };
    let mut env = vm.attach_current_thread().ok()?;
    // In a frame of its own: this thread never goes back to Java, which would free what is made here.
    let result = env.with_local_frame(16, |env| -> jni::errors::Result<String> {
        let service = env.new_string("clipboard")?;
        let kind = "(Ljava/lang/String;)Ljava/lang/Object;";
        let manager = env.call_method(&activity, "getSystemService", kind, &[(&service).into()])?.l()?;
        if let Some(text) = put {
            let (label, text) = (env.new_string("Coiman IDE")?, env.new_string(text)?);
            let kind = "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;";
            let values = [(&label).into(), (&text).into()];
            let clip = env.call_static_method("android/content/ClipData", "newPlainText", kind, &values)?.l()?;
            env.call_method(&manager, "setPrimaryClip", "(Landroid/content/ClipData;)V", &[(&clip).into()])?;
            return Ok(String::new());
        }
        let clip = env.call_method(&manager, "getPrimaryClip", "()Landroid/content/ClipData;", &[])?.l()?;
        if clip.is_null() || env.call_method(&clip, "getItemCount", "()I", &[])?.i()? == 0 {
            return Ok(String::new());
        }
        let item = env.call_method(&clip, "getItemAt", "(I)Landroid/content/ClipData$Item;", &[0.into()])?.l()?;
        let kind = "(Landroid/content/Context;)Ljava/lang/CharSequence;";
        let text = env.call_method(&item, "coerceToText", kind, &[(&activity).into()])?.l()?;
        if text.is_null() {
            return Ok(String::new());
        }
        let text = JString::from(env.call_method(&text, "toString", "()Ljava/lang/String;", &[])?.l()?);
        Ok(env.get_string(&text)?.into())
    });
    if let Err(e) = &result {
        let _ = env.exception_clear();
        coiman_core::applog::warn(&format!("the clipboard: {e}"));
    }
    result.ok()
}

/// The app's own folder as the Linux system was built to find it: Android says `/data/user/0/…`,
/// the same folder as `/data/data/…`.
#[cfg(target_os = "android")]
fn home(app: &AndroidApp) -> Option<std::path::PathBuf> {
    let dir = app.internal_data_path()?;
    let built_for = dir.strip_prefix("/data/user/0").ok().map(|own| std::path::Path::new("/data/data").join(own));
    Some(built_for.filter(|d| d.is_dir()).unwrap_or(dir))
}

/// The APK's Linux system, when it carries one: unpacked into `files/usr` the first time, then
/// its shell and programs are what the terminal and Run start. Without one, Android's shell.
/// Says what an unpacking did, for the log (which isn't started yet: nothing else runs here).
#[cfg(target_os = "android")]
fn system(app: &AndroidApp, home: &std::path::Path) -> Option<String> {
    use coiman_core::terminal::bootstrap;
    // `files/usr`, beside `HOME` (`files`): the folder the system was built for.
    let prefix = home.join("usr");
    let mut said = None;
    let asset = app.asset_manager().open(c"bootstrap-aarch64.zip");
    if let Some(mut asset) = asset
        && let mark = asset.length().to_string()
        && !bootstrap::is_from(&prefix, &mark)
    {
        let started = std::time::Instant::now();
        let mut link = |target: &std::path::Path, at: &std::path::Path| std::os::unix::fs::symlink(target, at);
        let result = match asset.buffer() {
            Err(e) => Err(e.to_string()),
            // From an older Coiman: the programs that came since are added.
            Ok(bytes) if bootstrap::installed(&prefix) => {
                let added = bootstrap::add_missing(std::io::Cursor::new(bytes), &prefix, &mut link);
                added.map(|n| format!("added {n} new files and folders to the Linux system"))
            }
            Ok(bytes) => bootstrap::install(std::io::Cursor::new(bytes), &prefix, &mut link)
                .map(|done| format!("unpacked the Linux system: {} files, {} links", done.files, done.links)),
        };
        said = Some(match result {
            Ok(done) => {
                bootstrap::set_from(&prefix, &mark);
                format!("{done} in {:.1} s", started.elapsed().as_secs_f64())
            }
            Err(e) => format!("the Linux system wasn't unpacked: {e}"),
        });
    }
    let vars = if bootstrap::installed(&prefix) {
        bootstrap::environment(&prefix, home)
    } else {
        vec![("SHELL".to_owned(), "/system/bin/sh".to_owned())]
    };
    for (name, value) in vars {
        // SAFETY: before the log and the window start any thread.
        unsafe { std::env::set_var(name, value) };
    }
    let _ = std::fs::create_dir_all(prefix.join("tmp"));
    if bootstrap::installed(&prefix) {
        bootstrap::program(&prefix, "linux", &include_str!("../../../android/linux/linux").replace('\r', ""));
    }
    said
}
