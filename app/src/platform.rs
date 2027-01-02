//! What the app asks of the system. Android answers through `MainActivity`; the desktop preview
//! has no native text box, so the app shows its own there.
use crate::theme::Theme;
use eframe::egui::Context;
use organizer_core::DateTime;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

/// What arrived from the system since the last frame.
#[derive(Default)]
struct Inbox {
    /// `Some(None)`: the text box was cancelled.
    text: Option<Option<String>>,
    /// The name and date from "Task adjustments". `Some(None)`: cancelled.
    task: Option<Option<(String, Option<DateTime>)>>,
    /// The time picked for `pick_date`.
    date: Option<DateTime>,
    /// Left, top, right, bottom, in pixels.
    insets: [i32; 4],
    /// The place picked for an export, as the system names it.
    export_to: Option<String>,
    /// Whether the export was written.
    exported: Option<bool>,
    /// The content of the file picked for an import. `Some(None)`: it could not be read.
    import: Option<Option<Vec<u8>>>,
}

/// What "Task adjustments" says.
#[cfg_attr(not(target_os = "android"), expect(dead_code, reason = "the preview draws its own window"))]
pub struct TaskTexts {
    pub title: &'static str,
    pub name: &'static str,
    pub date: &'static str,
    /// Stands in the date field when there is no date.
    pub no_date: &'static str,
    /// What the cross in the date field does, for screen readers.
    pub clear_date: &'static str,
    pub save: &'static str,
    pub cancel: &'static str,
}

static INBOX: Mutex<Inbox> =
    Mutex::new(Inbox { text: None, task: None, date: None, insets: [0; 4], export_to: None, exported: None, import: None });
static CTX: OnceLock<Context> = OnceLock::new();

fn inbox() -> MutexGuard<'static, Inbox> {
    INBOX.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn set_context(ctx: &Context) {
    let _ = CTX.set(ctx.clone());
}

pub fn take_text() -> Option<Option<String>> {
    inbox().text.take()
}

pub fn take_task() -> Option<Option<(String, Option<DateTime>)>> {
    inbox().task.take()
}

pub fn take_date() -> Option<DateTime> {
    inbox().date.take()
}

pub fn take_export_target() -> Option<String> {
    inbox().export_to.take()
}

pub fn take_exported() -> Option<bool> {
    inbox().exported.take()
}

pub fn take_import() -> Option<Option<Vec<u8>>> {
    inbox().import.take()
}

/// The parts of the window under system bars and cut-outs, in pixels.
pub fn insets() -> [i32; 4] {
    inbox().insets
}

#[cfg(not(target_os = "android"))]
mod sys {
    use super::{TaskTexts, Theme, inbox};
    use organizer_core::{DateTime, Lang, TimeFormat};

    /// False: there is no native text box here.
    pub fn ask_text(_theme: &Theme, _title: &str, _caption: &str, _initial: &str, _ok: &str, _cancel: &str) -> bool {
        false
    }
    pub fn adjust_task(
        _theme: &Theme,
        _texts: &TaskTexts,
        _name: &str,
        _when: Option<DateTime>,
        _lang: Lang,
        _format: TimeFormat,
    ) -> bool {
        false
    }
    /// The preview has no date picker.
    pub fn pick_date(_when: DateTime, _lang: Lang, _light: bool, _format: TimeFormat) {}
    pub fn set_light_bars(_light: bool) {}
    pub fn leave() {}
    pub fn open_page(url: &str) -> bool {
        std::process::Command::new("xdg-open").arg(url).spawn().is_ok()
    }

    /// The preview has no file picker: it always uses this file.
    fn export_file() -> std::path::PathBuf {
        std::env::temp_dir().join("luminal-organizer-export.json")
    }
    pub fn pick_export() {
        inbox().export_to = Some(export_file().to_string_lossy().into_owned());
    }
    pub fn write_export(target: &str, data: &[u8]) {
        inbox().exported = Some(std::fs::write(target, data).is_ok());
    }
    pub fn pick_import() {
        inbox().import = Some(std::fs::read(export_file()).ok());
    }
}

#[cfg(target_os = "android")]
mod sys {
    use super::{CTX, TaskTexts, Theme, inbox};
    use crate::theme::{BUTTON, CLOSE};
    use jni::objects::{JByteArray, JClass, JObject, JString, JValue};
    use jni::sys::{jboolean, jint, jstring};
    use jni::{JNIEnv, JavaVM};
    use organizer_core::{DateTime, Lang, TimeFormat, i18n};
    use std::sync::OnceLock;
    use winit::platform::android::activity::AndroidApp;

    static APP: OnceLock<AndroidApp> = OnceLock::new();

    pub fn set_app(app: AndroidApp) {
        let _ = APP.set(app);
    }

    fn with_activity(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<()>) -> bool {
        let Some(app) = APP.get() else { return false };
        // SAFETY: android-activity keeps the VM pointer valid for the life of the process.
        let Ok(vm) = (unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }) else { return false };
        let Ok(mut env) = vm.attach_current_thread() else { return false };
        // SAFETY: a global reference android-activity holds as long as `app` lives.
        let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
        let result = env.with_local_frame(16, |env| f(env, &activity));
        if let Err(e) = &result {
            log::error!("calling MainActivity: {e}");
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_describe();
                let _ = env.exception_clear();
            }
        }
        result.is_ok()
    }

    /// The code of the phone's language, such as `de` or `fil`; empty if Android doesn't say.
    /// Not `AndroidApp::config().language()`: it panics on codes of three letters.
    pub fn language() -> String {
        let mut code = String::new();
        with_activity(|env, activity| {
            let resources = env.call_method(activity, "getResources", "()Landroid/content/res/Resources;", &[])?.l()?;
            let config = env.call_method(&resources, "getConfiguration", "()Landroid/content/res/Configuration;", &[])?.l()?;
            let locales = env.call_method(&config, "getLocales", "()Landroid/os/LocaleList;", &[])?.l()?;
            let locale = env.call_method(&locales, "get", "(I)Ljava/util/Locale;", &[JValue::Int(0)])?.l()?;
            let language = JString::from(env.call_method(&locale, "getLanguage", "()Ljava/lang/String;", &[])?.l()?);
            code = env.get_string(&language)?.into();
            Ok(())
        });
        code
    }

    pub fn ask_text(theme: &Theme, title: &str, caption: &str, initial: &str, ok: &str, cancel: &str) -> bool {
        open_box("askText", theme, &[title, caption, initial, ok, cancel], &[])
    }

    pub fn adjust_task(theme: &Theme, t: &TaskTexts, name: &str, when: Option<DateTime>, lang: Lang, format: TimeFormat) -> bool {
        let when = when.map_or(String::new(), String::from);
        let texts = [t.title, t.name, name, t.date, &when, t.no_date, t.clear_date, t.save, t.cancel, lang.code()];
        open_box("adjustTask", theme, &texts, &[theme.light, format == TimeFormat::H24])
    }

    /// Opens Android's date and time pickers, over what the app shows. The answer is `take_date`, if one is picked.
    pub fn pick_date(when: DateTime, lang: Lang, light: bool, format: TimeFormat) {
        with_activity(|env, activity| {
            let (when, lang) = (env.new_string(String::from(when))?, env.new_string(lang.code())?);
            let hours24 = format == TimeFormat::H24;
            let args = [(&when).into(), (&lang).into(), JValue::Bool(light.into()), JValue::Bool(hours24.into())];
            env.call_method(activity, "pickDate", "(Ljava/lang/String;Ljava/lang/String;ZZ)V", &args)?;
            Ok(())
        });
    }

    /// Calls a method of `MainActivity` that takes these texts, then the colours, then these flags.
    fn open_box(method: &str, theme: &Theme, texts: &[&str], flags: &[bool]) -> bool {
        with_activity(|env, activity| {
            let mut args = Vec::new();
            for s in texts {
                args.push(env.new_string(s)?);
            }
            // In the order `MainActivity.Colors` reads them.
            let colors = [
                theme.panel,
                theme.field,
                theme.field_edge,
                theme.pressed,
                theme.text,
                BUTTON,
                theme.main_pressed,
                theme.title,
                theme.border,
                theme.button_edge,
                CLOSE,
                theme.focus,
                theme.faint,
            ]
            .map(|c| jint::from_be_bytes([0xff, c.r(), c.g(), c.b()]));
            let array = env.new_int_array(colors.len() as jint)?;
            env.set_int_array_region(&array, 0, &colors)?;
            let mut args: Vec<JValue> = args.iter().map(|s| JValue::Object(s)).collect();
            args.push(JValue::Object(&array));
            args.extend(flags.iter().map(|f| JValue::Bool((*f).into())));
            let signature = format!("({}[I{})V", "Ljava/lang/String;".repeat(texts.len()), "Z".repeat(flags.len()));
            env.call_method(activity, method, signature, &args)?;
            Ok(())
        })
    }

    pub fn set_light_bars(light: bool) {
        with_activity(|env, activity| {
            env.call_method(activity, "setLightBars", "(Z)V", &[JValue::Bool(light.into())])?;
            Ok(())
        });
    }

    /// Goes to the home screen and keeps running.
    pub fn leave() {
        with_activity(|env, activity| {
            env.call_method(activity, "leave", "()V", &[])?;
            Ok(())
        });
    }

    /// Opens a web page in the browser, which needs no permission. False when there is none.
    pub fn open_page(url: &str) -> bool {
        let mut opened = false;
        with_activity(|env, activity| {
            let url = env.new_string(url)?;
            let args = [JValue::Object(&url)];
            opened = env.call_method(activity, "openPage", "(Ljava/lang/String;)Z", &args)?.z()?;
            Ok(())
        });
        opened
    }

    /// Lets the user choose where to export. The answer is `take_export_target`, if they do.
    pub fn pick_export() {
        let asked = with_activity(|env, activity| {
            env.call_method(activity, "pickExport", "()V", &[])?;
            Ok(())
        });
        if !asked {
            inbox().exported = Some(false);
        }
    }

    /// Writes in the background. The answer is `take_exported`.
    pub fn write_export(target: &str, data: &[u8]) {
        let asked = with_activity(|env, activity| {
            let target = env.new_string(target)?;
            let data = env.byte_array_from_slice(data)?;
            let args = [JValue::Object(&target), JValue::Object(&data)];
            env.call_method(activity, "writeExport", "(Ljava/lang/String;[B)V", &args)?;
            Ok(())
        });
        if !asked {
            inbox().exported = Some(false);
        }
    }

    /// Lets the user choose a file to import. The answer is `take_import`, if they do.
    pub fn pick_import() {
        let asked = with_activity(|env, activity| {
            env.call_method(activity, "pickImport", "()V", &[])?;
            Ok(())
        });
        if !asked {
            inbox().import = Some(None);
        }
    }

    fn wake() {
        if let Some(ctx) = CTX.get() {
            ctx.request_repaint();
        }
    }

    // SAFETY (all): the names match `MainActivity`'s native methods and no other symbol.
    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_luminal_1apps_organizer_MainActivity_onText(mut env: JNIEnv, _: JClass, text: JString) {
        let text = if text.is_null() { None } else { env.get_string(&text).ok().map(String::from) };
        inbox().text = Some(text);
        wake();
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_luminal_1apps_organizer_MainActivity_onTask(
        mut env: JNIEnv,
        _: JClass,
        name: JString,
        when: JString,
    ) {
        let name = if name.is_null() { None } else { env.get_string(&name).ok().map(String::from) };
        let when = env.get_string(&when).ok().and_then(|w| String::from(w).parse().ok());
        inbox().task = Some(name.map(|name| (name, when)));
        wake();
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_luminal_1apps_organizer_MainActivity_onDate(mut env: JNIEnv, _: JClass, when: JString) {
        inbox().date = env.get_string(&when).ok().and_then(|w| String::from(w).parse().ok());
        wake();
    }

    /// The date as the field shows it.
    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_luminal_1apps_organizer_MainActivity_dateText(
        mut env: JNIEnv,
        _: JClass,
        when: JString,
        lang: JString,
        hours24: jboolean,
    ) -> jstring {
        let mut read = |s: &JString| env.get_string(s).map(String::from).unwrap_or_default();
        let (when, lang) = (read(&when), Lang::from_code(&read(&lang)));
        let format = if hours24 != 0 { TimeFormat::H24 } else { TimeFormat::H12 };
        let text = when.parse().map_or(String::new(), |when| i18n::date_time(lang, format, when, true));
        env.new_string(text).map_or(std::ptr::null_mut(), |s| s.into_raw())
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_luminal_1apps_organizer_MainActivity_onInsets(
        _: JNIEnv,
        _: JClass,
        left: jint,
        top: jint,
        right: jint,
        bottom: jint,
    ) {
        inbox().insets = [left, top, right, bottom];
        wake();
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_luminal_1apps_organizer_MainActivity_onExportPicked(
        mut env: JNIEnv,
        _: JClass,
        target: JString,
    ) {
        let target = env.get_string(&target).ok().map(String::from);
        inbox().export_to = target;
        wake();
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_luminal_1apps_organizer_MainActivity_onExported(_: JNIEnv, _: JClass, ok: jboolean) {
        inbox().exported = Some(ok != 0);
        wake();
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_luminal_1apps_organizer_MainActivity_onImport(env: JNIEnv, _: JClass, data: JByteArray) {
        let data = if data.is_null() { None } else { env.convert_byte_array(&data).ok() };
        inbox().import = Some(data);
        wake();
    }
}

pub use sys::*;
