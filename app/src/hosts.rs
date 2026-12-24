//! What each platform provides: where progress is saved, vibration, speech, window settings.

use fuera_ui::Host;
use winit::window::WindowAttributes;

/// Top and bottom safe-area insets, in pixels.
pub fn safe_insets() -> (f32, f32) {
    (0.0, 0.0)
}


// ------------------------------------------------------------------------------------------------ desktop

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn window_attributes() -> WindowAttributes {
    WindowAttributes::default()
        .with_title("¡Fuera!")
        .with_inner_size(winit::dpi::LogicalSize::new(440.0, 900.0))
        .with_min_inner_size(winit::dpi::LogicalSize::new(320.0, 520.0))
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub struct DesktopHost {
    file: crate::savefile::SaveFile,
    speech: Option<std::process::Child>,
    /// macOS: name of an installed voice for each locale asked for (es-ES, es-MX, fr-FR), looked up once.
    #[cfg(target_os = "macos")]
    voices: std::collections::HashMap<String, Option<String>>,
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
impl DesktopHost {
    /// macOS: an installed voice for `lang`, or the nearest one of the same language.
    #[cfg(target_os = "macos")]
    fn voice(&mut self, lang: &str) -> Option<String> {
        if let Some(v) = self.voices.get(lang) {
            return v.clone();
        }
        let (l, region) = lang.split_once('-').unwrap_or((lang, ""));
        let out = std::process::Command::new("say").args(["-v", "?"]).output().ok();
        let list = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
        // Lines like "Mónica              es_ES    # Hola…": take the name before the locale.
        let pick = |loc: &str| {
            list.lines().find(|x| x.contains(loc)).map(|x| x.split(loc).next().unwrap_or("").trim().to_string()).filter(|n| !n.is_empty())
        };
        let mut v = pick(&format!(" {l}_{region}"));
        if v.is_none() && l == "es" && region != "ES" {
            v = pick(" es_US").or_else(|| pick(" es_419"));
        }
        let v = v.or_else(|| pick(&format!(" {l}_")));
        self.voices.insert(lang.to_string(), v.clone());
        v
    }

    pub fn new() -> DesktopHost {
        let dir = std::env::var_os("FUERA_DATA")
            .map(std::path::PathBuf::from)
            .or_else(|| directories::ProjectDirs::from("fr", "guiwald", "fuera").map(|d| d.data_dir().to_path_buf()))
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        DesktopHost {
            file: crate::savefile::SaveFile::new(&dir),
            speech: None,
            #[cfg(target_os = "macos")]
            voices: Default::default(),
        }
    }
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
impl Default for DesktopHost {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
impl Host for DesktopHost {
    fn load(&mut self) -> Option<String> {
        self.file.load()
    }

    fn store(&mut self, text: &str) -> bool {
        self.file.store(text)
    }

    fn locale(&self) -> String {
        sys_locale::get_locale().unwrap_or_else(|| "en".into())
    }

    fn today(&self) -> i64 {
        now_days_local().floor() as i64
    }

    fn now_days(&self) -> f64 {
        now_days_local()
    }

    /// Speech through the system's own voices: `say` (macOS), System.Speech (Windows), espeak-ng (Linux), in the
    /// language of the course (`es-ES`, `es-MX`, `fr-FR`; the nearest voice of the same language otherwise).
    fn speak(&mut self, text: &str, lang: &str) {
        if let Some(mut c) = self.speech.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        let (l, region) = lang.split_once('-').unwrap_or((lang, ""));
        #[cfg(target_os = "macos")]
        if let Some(v) = self.voice(lang) {
            self.speech = std::process::Command::new("say").args(["-v", &v, "-r", "165", text]).spawn().ok();
        }
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let t = text.replace('\'', "''");
            let script = format!(
                "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $all = $s.GetInstalledVoices(); $v = $all | Where-Object {{ $_.VoiceInfo.Culture.Name -eq '{lang}' }} | Select-Object -First 1; if (-not $v) {{ $v = $all | Where-Object {{ $_.VoiceInfo.Culture.Name -like '{l}-*' }} | Select-Object -First 1 }}; if ($v) {{ $s.SelectVoice($v.VoiceInfo.Name); $s.Rate = -1; $s.Speak('{t}') }}"
            );
            self.speech = std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script]).creation_flags(0x0800_0000).spawn().ok();
        }
        #[cfg(target_os = "linux")]
        {
            let voice = if l == "es" && region != "ES" { "es-419" } else { l };
            self.speech = std::process::Command::new("espeak-ng")
                .args(["-v", voice, "-s", "150", text])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .or_else(|_| std::process::Command::new("spd-say").args(["-l", l, text]).spawn())
                .ok();
        }
        let _ = (l, region);
    }

    /// macOS: a voice is installed. Linux: one of the two speech programs is. Windows: not known, asking PowerShell
    /// would freeze the game for a second.
    fn can_speak(&mut self, lang: &str) -> bool {
        #[cfg(target_os = "macos")]
        return self.voice(lang).is_some();
        #[cfg(target_os = "linux")]
        return std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("espeak-ng").is_file() || d.join("spd-say").is_file()));
        #[allow(unreachable_code)]
        {
            let _ = lang;
            false
        }
    }

    /// Opens a link (the feedback mail) with the system.
    fn open_url(&mut self, url: &str) {
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(url).spawn();
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).creation_flags(0x0800_0000).spawn();
        }
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

/// Local time in days since 1970-01-01 (with the fraction of the day).
#[cfg(not(target_arch = "wasm32"))]
fn now_days_local() -> f64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    (secs + local_offset_secs()) / 86_400.0
}

/// Seconds to add to UTC for the device's local time, now (0 if the system does not tell).
#[cfg(unix)]
fn local_offset_secs() -> f64 {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() { 0.0 } else { tm.tm_gmtoff as f64 }
    }
}

#[cfg(windows)]
fn local_offset_secs() -> f64 {
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    unsafe {
        let mut z: TIME_ZONE_INFORMATION = std::mem::zeroed();
        // Minutes from local time to UTC; the result tells whether standard (1) or daylight (2) time is in force.
        let bias = match GetTimeZoneInformation(&mut z) {
            0 => z.Bias,
            1 => z.Bias + z.StandardBias,
            2 => z.Bias + z.DaylightBias,
            _ => 0,
        };
        bias as f64 * -60.0
    }
}

// ------------------------------------------------------------------------------------------------ web

#[cfg(target_arch = "wasm32")]
pub fn window_attributes() -> WindowAttributes {
    use winit::platform::web::WindowAttributesExtWebSys;
    WindowAttributes::default().with_title("¡Fuera!").with_append(true)
}

#[cfg(target_arch = "wasm32")]
#[derive(Default)]
pub struct WebHost {
    /// The last save read or written by this tab.
    last: String,
}

#[cfg(target_arch = "wasm32")]
impl Host for WebHost {
    fn platform(&self) -> &'static str {
        "web"
    }

    /// `navigator.share` where the browser has it (phones): the system's share sheet.
    fn share(&mut self, subject: &str, body: &str) -> bool {
        use wasm_bindgen::JsCast;
        let Some(w) = web_sys::window() else { return false };
        let nav = w.navigator();
        let Ok(f) = js_sys::Reflect::get(&nav, &"share".into()) else { return false };
        let Some(f) = f.dyn_ref::<js_sys::Function>() else { return false };
        let data = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&data, &"title".into(), &subject.into());
        let _ = js_sys::Reflect::set(&data, &"text".into(), &body.into());
        match f.call1(&nav, &data) {
            Ok(p) => {
                // The promise rejects when the player closes the sheet: nothing to do.
                if let Ok(p) = p.dyn_into::<js_sys::Promise>() {
                    let ignore = wasm_bindgen::closure::Closure::<dyn FnMut(wasm_bindgen::JsValue)>::new(|_| {});
                    let _ = p.catch(&ignore);
                    ignore.forget();
                }
                true
            }
            Err(_) => false,
        }
    }

    fn open_url(&mut self, url: &str) {
        if let Some(w) = web_sys::window() {
            let _ = w.location().set_href(url);
        }
    }

    fn load(&mut self) -> Option<String> {
        let s = web_sys::window()?.local_storage().ok()??;
        let t = s.get_item("fuera-progress").ok()?;
        self.last = t.clone().unwrap_or_default();
        t
    }

    fn store(&mut self, text: &str) -> bool {
        let Some(Ok(Some(s))) = web_sys::window().map(|w| w.local_storage()) else { return false };
        // Something else than what this tab left there: another tab has saved since.
        let ok = match s.get_item("fuera-progress") {
            Ok(Some(t)) if t != self.last => s.set_item("fuera-progress", &fuera_ui::save::merge(&self.last, text, &t)).is_ok(),
            _ => s.set_item("fuera-progress", text).is_ok(),
        };
        if ok {
            self.last = text.to_string();
        }
        ok
    }

    fn speak(&mut self, text: &str, lang: &str) {
        let Some(w) = web_sys::window() else { return };
        let Ok(synth) = w.speech_synthesis() else { return };
        if let Ok(u) = web_sys::SpeechSynthesisUtterance::new_with_text(text) {
            u.set_lang(lang);
            u.set_rate(0.9);
            synth.cancel();
            synth.speak(&u);
        }
    }

    /// Some browsers list their voices a moment after the first call: until then, "not known".
    fn can_speak(&mut self, lang: &str) -> bool {
        use wasm_bindgen::JsCast;
        let l = lang.split('-').next().unwrap_or(lang);
        let Some(Ok(synth)) = web_sys::window().map(|w| w.speech_synthesis()) else { return false };
        synth.get_voices().iter().any(|v| v.dyn_into::<web_sys::SpeechSynthesisVoice>().is_ok_and(|v| v.lang().to_lowercase().starts_with(l)))
    }

    fn vibrate(&mut self, ms: u32) {
        if let Some(w) = web_sys::window() {
            let _ = w.navigator().vibrate_with_duration(ms);
        }
    }

    fn locale(&self) -> String {
        web_sys::window().and_then(|w| w.navigator().language()).unwrap_or_else(|| "en".into())
    }

    fn today(&self) -> i64 {
        self.now_days().floor() as i64
    }

    fn now_days(&self) -> f64 {
        let d = js_sys::Date::new_0();
        let local_ms = js_sys::Date::now() - d.get_timezone_offset() * 60_000.0;
        local_ms / 86_400_000.0
    }
}

// ------------------------------------------------------------------------------------------------ android

#[cfg(target_os = "android")]
pub fn window_attributes() -> WindowAttributes {
    WindowAttributes::default()
}

#[cfg(target_os = "android")]
pub struct AndroidHost {
    app: winit::platform::android::activity::AndroidApp,
    file: crate::savefile::SaveFile,
    /// android.speech.tts.TextToSpeech, created at start-up so that it is ready when needed.
    tts: Option<jni::objects::GlobalRef>,
}

#[cfg(target_os = "android")]
impl AndroidHost {
    pub fn new(app: winit::platform::android::activity::AndroidApp) -> AndroidHost {
        let dir = app.internal_data_path().unwrap_or_else(|| std::path::PathBuf::from("/data/local/tmp/fuera"));
        let mut h = AndroidHost { file: crate::savefile::SaveFile::new(&dir), app, tts: None };
        h.tts = h.with_env(|env, activity| {
            // No listener: TextToSpeech checks for null before calling it.
            let tts = env.new_object(
                "android/speech/tts/TextToSpeech",
                "(Landroid/content/Context;Landroid/speech/tts/TextToSpeech$OnInitListener;)V",
                &[jni::objects::JValue::Object(activity), jni::objects::JValue::Object(&jni::objects::JObject::null())],
            )?;
            env.new_global_ref(tts)
        });
        h
    }

    fn with_env<T>(&self, f: impl FnOnce(&mut jni::JNIEnv, &jni::objects::JObject) -> jni::errors::Result<T>) -> Option<T> {
        with_env(&self.app, f)
    }
}

#[cfg(target_os = "android")]
fn with_env<T>(
    app: &winit::platform::android::activity::AndroidApp,
    f: impl FnOnce(&mut jni::JNIEnv, &jni::objects::JObject) -> jni::errors::Result<T>,
) -> Option<T> {
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut jni::sys::JavaVM) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
    // The thread stays attached to the JVM: without a frame, every local reference would live as long as the game.
    let r = env.with_local_frame(16, |env| f(env, &activity));
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    r.map_err(|e| log::warn!("JNI: {e}")).ok()
}

/// `java.util.Locale` of a language like "es-ES".
#[cfg(target_os = "android")]
fn java_locale<'a>(env: &mut jni::JNIEnv<'a>, lang: &str) -> jni::errors::Result<jni::objects::JObject<'a>> {
    use jni::objects::JValue;
    let (l, region) = lang.split_once('-').unwrap_or((lang, ""));
    let l = env.new_string(l)?;
    let region = env.new_string(region)?;
    env.new_object("java/util/Locale", "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&l), JValue::Object(&region)])
}

/// Ends the process if Android has destroyed the activity (setting change it recreates the activity for, "don't keep
/// activities", memory…). Its main thread is then waiting for the game loop to finish, but winit ignores the
/// destruction and refuses a second loop in the same process: without this, the app opened again stays frozen.
/// Progress is saved as it is made; Android starts a new process when the player comes back.
#[cfg(target_os = "android")]
pub fn end_if_destroyed(app: &winit::platform::android::activity::AndroidApp) {
    with_env(app, |env, activity| {
        if env.call_method(activity, "isDestroyed", "()Z", &[])?.z()? {
            log::info!("activity destroyed: end of the process");
            let pid = env.call_static_method("android/os/Process", "myPid", "()I", &[])?;
            env.call_static_method("android/os/Process", "killProcess", "(I)V", &[pid.borrow()])?;
        }
        Ok(())
    });
}

#[cfg(target_os = "android")]
impl Host for AndroidHost {
    fn load(&mut self) -> Option<String> {
        self.file.load()
    }

    fn store(&mut self, text: &str) -> bool {
        self.file.store(text)
    }

    fn vibrate(&mut self, ms: u32) {
        use jni::objects::JValue;
        self.with_env(|env, activity| {
            let name = env.new_string("vibrator")?;
            let vib = env.call_method(activity, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[JValue::Object(&name)])?.l()?;
            if vib.is_null() {
                return Ok(());
            }
            // Amplitude par défaut (-1) : le réglage d'intensité du téléphone s'applique.
            let effect = env
                .call_static_method("android/os/VibrationEffect", "createOneShot", "(JI)Landroid/os/VibrationEffect;", &[JValue::Long(ms as i64), JValue::Int(-1)])?
                .l()?;
            // Android 13 et plus : usage MEDIA, la vibration d'un jeu. Sans usage, Android 14 la range en retour
            // tactile, et le réglage système des vibrations au toucher, souvent coupé, la fait taire (Bouchon !
            // v0.4.2). Avant Android 13, USAGE_MEDIA et createForUsage n'existent pas : l'exception est effacée et
            // l'on vibre sans usage, comme avant.
            let media = (|| -> jni::errors::Result<()> {
                let usage = env.get_static_field("android/os/VibrationAttributes", "USAGE_MEDIA", "I")?.i()?;
                let attrs = env
                    .call_static_method("android/os/VibrationAttributes", "createForUsage", "(I)Landroid/os/VibrationAttributes;", &[JValue::Int(usage)])?
                    .l()?;
                env.call_method(&vib, "vibrate", "(Landroid/os/VibrationEffect;Landroid/os/VibrationAttributes;)V", &[JValue::Object(&effect), JValue::Object(&attrs)])?;
                Ok(())
            })();
            if media.is_ok() {
                return Ok(());
            }
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
            env.call_method(&vib, "vibrate", "(Landroid/os/VibrationEffect;)V", &[JValue::Object(&effect)])?;
            Ok(())
        });
    }

    fn platform(&self) -> &'static str {
        "android"
    }

    /// No engine, an engine still starting, or one without this language: `isLanguageAvailable` is negative.
    fn can_speak(&mut self, lang: &str) -> bool {
        let Some(tts) = self.tts.clone() else { return false };
        self.with_env(|env, _| {
            let locale = java_locale(env, lang)?;
            env.call_method(tts.as_obj(), "isLanguageAvailable", "(Ljava/util/Locale;)I", &[jni::objects::JValue::Object(&locale)])?.i()
        })
        .is_some_and(|r| r >= 0)
    }

    fn speak(&mut self, text: &str, lang: &str) {
        use jni::objects::{JObject, JValue};
        let Some(tts) = self.tts.clone() else { return };
        self.with_env(|env, _| {
            let locale = java_locale(env, lang)?;
            let _ = env.call_method(tts.as_obj(), "setLanguage", "(Ljava/util/Locale;)I", &[JValue::Object(&locale)])?;
            let _ = env.call_method(tts.as_obj(), "setSpeechRate", "(F)I", &[JValue::Float(0.9)])?;
            let t = env.new_string(text)?;
            let id = env.new_string("fuera")?;
            env.call_method(
                tts.as_obj(),
                "speak",
                "(Ljava/lang/CharSequence;ILandroid/os/Bundle;Ljava/lang/String;)I",
                &[JValue::Object(&t), JValue::Int(0), JValue::Object(&JObject::null()), JValue::Object(&id)],
            )?;
            Ok(())
        });
    }

    /// To the background, like the Home button. Not `finish`: it destroys the activity, and the game loop cannot start
    /// again in the same process (see `end_if_destroyed`).
    fn quit(&mut self) {
        self.with_env(|env, activity| {
            env.call_method(activity, "moveTaskToBack", "(Z)Z", &[jni::objects::JValue::Bool(1)])?;
            Ok(())
        });
    }

    /// The system's share sheet (ACTION_SEND, text): the player picks WhatsApp, a mail app… and a person.
    fn share(&mut self, subject: &str, body: &str) -> bool {
        use jni::objects::{JObject, JValue};
        self.with_env(|env, activity| {
            let action = env.new_string("android.intent.action.SEND")?;
            let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;)V", &[JValue::Object(&action)])?;
            let mime = env.new_string("text/plain")?;
            env.call_method(&intent, "setType", "(Ljava/lang/String;)Landroid/content/Intent;", &[JValue::Object(&mime)])?;
            for (k, v) in [("android.intent.extra.SUBJECT", subject), ("android.intent.extra.TEXT", body)] {
                let k = env.new_string(k)?;
                let v = env.new_string(v)?;
                env.call_method(&intent, "putExtra", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;", &[JValue::Object(&k), JValue::Object(&v)])?;
            }
            let title = env.new_string(subject)?;
            let chooser = env
                .call_static_method("android/content/Intent", "createChooser", "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;", &[JValue::Object(&intent), JValue::Object(&title)])?
                .l()?;
            env.call_method(activity, "startActivity", "(Landroid/content/Intent;)V", &[JValue::Object(&chooser)])?;
            let _ = JObject::null();
            Ok(())
        })
        .is_some()
    }

    fn open_url(&mut self, url: &str) {
        use jni::objects::JValue;
        self.with_env(|env, activity| {
            let s = env.new_string(url)?;
            let uri = env.call_static_method("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[JValue::Object(&s)])?.l()?;
            let action = env.new_string("android.intent.action.VIEW")?;
            let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;Landroid/net/Uri;)V", &[JValue::Object(&action), JValue::Object(&uri)])?;
            env.call_method(activity, "startActivity", "(Landroid/content/Intent;)V", &[JValue::Object(&intent)])?;
            Ok(())
        });
    }

    fn locale(&self) -> String {
        sys_locale::get_locale().unwrap_or_else(|| "en".into())
    }

    fn today(&self) -> i64 {
        now_days_local().floor() as i64
    }

    fn now_days(&self) -> f64 {
        now_days_local()
    }
}

#[cfg(all(test, unix))]
mod tests {
    #[test]
    fn days_are_local() {
        // The system's own `date` says how far from UTC this computer is (+0100, -0530…).
        let out = std::process::Command::new("date").arg("+%z").output().unwrap();
        let z = String::from_utf8(out.stdout).unwrap();
        let n: i64 = z.trim().parse().unwrap();
        let want = (n / 100 * 3600 + n % 100 * 60) as f64;
        assert_eq!(super::local_offset_secs(), want, "{z}");
        let utc = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64() / 86_400.0;
        assert!((super::now_days_local() - utc - want / 86_400.0).abs() < 1e-3);
    }
}
