//! Files that aren't Coiman's own: from other apps, the system's file chooser and the device's
//! storage. Android's side is `Outside.java`.

use coiman_ide::hooks::{self, News, Outside, Storage};
use jni::JNIEnv;
use jni::objects::{JClass, JObject, JObjectArray, JString};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use winit::platform::android::activity::AndroidApp;

pub fn set_up(app: &AndroidApp) {
    let (asks, allows, chooses, saves, recents, ticks) =
        (app.clone(), app.clone(), app.clone(), app.clone(), app.clone(), app.clone());
    hooks::set_key_tick(Box::new(move || _ = with_activity(&ticks, |env, a| call(env, a, "tick"))));
    let known: std::sync::Mutex<Option<(Instant, Storage)>> = std::sync::Mutex::new(None);
    hooks::set_outside(Outside {
        storage: Box::new(move || {
            let mut known = known.lock().unwrap_or_else(|e| e.into_inner());
            // Asked at each frame of the File Manager.
            match &*known {
                Some((at, storage)) if at.elapsed() < Duration::from_secs(1) => storage.clone(),
                _ => {
                    let now = with_activity(&asks, storage).unwrap_or_default();
                    *known = Some((Instant::now(), now.clone()));
                    now
                }
            }
        }),
        allow: Box::new(move || _ = with_activity(&allows, |env, a| call(env, a, "allowStorage"))),
        choose: Box::new(move || _ = with_activity(&chooses, |env, a| call(env, a, "chooseOutside"))),
        saved: Box::new(move |path| {
            let path = path.to_string_lossy().into_owned();
            with_activity(&saves, |env, activity| {
                let path = env.new_string(&path)?;
                env.call_method(activity, "saved", "(Ljava/lang/String;)V", &[(&path).into()])?;
                Ok(())
            });
        }),
        recent: Box::new(move |projects| {
            with_activity(&recents, |env, activity| {
                let nothing = JObject::null();
                let all = env.new_object_array(projects.len() as i32, "java/lang/String", &nothing)?;
                for (i, path) in projects.iter().enumerate() {
                    let path = env.new_string(path.to_string_lossy())?;
                    env.set_object_array_element(&all, i as i32, &path)?;
                }
                env.call_method(activity, "recent", "([Ljava/lang/String;)V", &[(&all).into()])?;
                Ok(())
            });
        }),
    });
}

/// Calls Java with the app's activity, and says in the log when that fails.
fn with_activity<T>(app: &AndroidApp, f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<T>) -> Option<T> {
    // SAFETY: both are the running app's, and stay for as long as it does.
    let (vm, activity) = unsafe {
        (jni::JavaVM::from_raw(app.vm_as_ptr().cast()).ok()?, JObject::from_raw(app.activity_as_ptr().cast()))
    };
    let mut env = vm.attach_current_thread().ok()?;
    // In a frame of its own: this thread never goes back to Java, which would free what is made here.
    let result = env.with_local_frame(32, |env| f(env, &activity));
    if let Err(e) = &result {
        let _ = env.exception_clear();
        coiman_core::applog::warn(&format!("files of other apps: {e}"));
    }
    result.ok()
}

fn call(env: &mut JNIEnv, activity: &JObject, name: &str) -> jni::errors::Result<()> {
    env.call_method(activity, name, "()V", &[])?;
    Ok(())
}

fn storage(env: &mut JNIEnv, activity: &JObject) -> jni::errors::Result<Storage> {
    let all = env.call_method(activity, "storage", "()[Ljava/lang/String;", &[])?.l()?;
    if all.is_null() {
        return Ok(Storage::NotAllowed);
    }
    let all = JObjectArray::from(all);
    let count = env.get_array_length(&all)?;
    let mut text = |at| -> jni::errors::Result<String> {
        let one = JString::from(env.get_object_array_element(&all, at)?);
        let one = env.get_string(&one)?;
        Ok(one.into())
    };
    let mut places = Vec::new();
    for at in (0..count - 1).step_by(2) {
        places.push((text(at)?, PathBuf::from(text(at + 1)?)));
    }
    Ok(Storage::Allowed(places))
}

fn tell(env: &mut JNIEnv, text: &JString, news: impl FnOnce(String) -> News) {
    let text = env.get_string(text).map(String::from).unwrap_or_default();
    hooks::outside_news(news(text));
    if let Some(ctx) = crate::FRAME.get() {
        ctx.request_repaint();
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_manuelcoimbra_coimanide_Outside_opened(
    mut env: JNIEnv,
    _class: JClass,
    path: JString,
) {
    tell(&mut env, &path, |path| News::Opened(path.into()));
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_manuelcoimbra_coimanide_Outside_project(
    mut env: JNIEnv,
    _class: JClass,
    path: JString,
) {
    tell(&mut env, &path, |path| News::Project(path.into()));
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_manuelcoimbra_coimanide_Outside_failed(
    mut env: JNIEnv,
    _class: JClass,
    why: JString,
) {
    tell(&mut env, &why, News::Failed);
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_manuelcoimbra_coimanide_Outside_notGivenBack(
    mut env: JNIEnv,
    _class: JClass,
    why: JString,
) {
    tell(&mut env, &why, News::NotGivenBack);
}
