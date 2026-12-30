//! What the app asks of the system. Android answers through `MainActivity`; the desktop preview
//! has no native text box, so the app shows its own there.
use crate::theme::Theme;
use eframe::egui::Context;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

/// What arrived from the system since the last frame.
#[derive(Default)]
struct Inbox {
    /// `Some(None)`: the text box was cancelled.
    text: Option<Option<String>>,
    /// Left, top, right, bottom, in pixels.
    insets: [i32; 4],
}

static INBOX: Mutex<Inbox> = Mutex::new(Inbox { text: None, insets: [0; 4] });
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

/// The parts of the window under system bars and cut-outs, in pixels.
pub fn insets() -> [i32; 4] {
    inbox().insets
}

#[cfg(not(target_os = "android"))]
mod sys {
    use super::Theme;

    /// False: there is no native text box here.
    pub fn ask_text(_theme: &Theme, _title: &str, _initial: &str, _ok: &str, _cancel: &str) -> bool {
        false
    }
    pub fn set_light_bars(_light: bool) {}
    pub fn leave() {}
}

#[cfg(target_os = "android")]
mod sys {
    use super::{CTX, Theme, inbox};
    use crate::theme::BUTTON;
    use jni::objects::{JClass, JObject, JString, JValue};
    use jni::sys::jint;
    use jni::{JNIEnv, JavaVM};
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

    pub fn ask_text(theme: &Theme, title: &str, initial: &str, ok: &str, cancel: &str) -> bool {
        with_activity(|env, activity| {
            let mut args = Vec::new();
            for s in [title, initial, ok, cancel] {
                args.push(env.new_string(s)?);
            }
            // In the order `MainActivity.askText` reads them.
            let colors = [theme.panel, theme.sunken, theme.line, theme.edge, theme.pressed, theme.text, BUTTON]
                .map(|c| jint::from_be_bytes([0xff, c.r(), c.g(), c.b()]));
            let array = env.new_int_array(colors.len() as jint)?;
            env.set_int_array_region(&array, 0, &colors)?;
            let mut args: Vec<JValue> = args.iter().map(|s| JValue::Object(s)).collect();
            args.push(JValue::Object(&array));
            let string = "Ljava/lang/String;";
            env.call_method(activity, "askText", format!("({string}{string}{string}{string}[I)V"), &args)?;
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

    fn wake() {
        if let Some(ctx) = CTX.get() {
            ctx.request_repaint();
        }
    }

    // SAFETY (both): the names match `MainActivity`'s native methods and no other symbol.
    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_luminal_1apps_organizer_MainActivity_onText(mut env: JNIEnv, _: JClass, text: JString) {
        let text = if text.is_null() { None } else { env.get_string(&text).ok().map(String::from) };
        inbox().text = Some(text);
        wake();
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
}

pub use sys::*;
