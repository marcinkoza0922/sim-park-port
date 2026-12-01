//! Android Storage Access Framework (SAF) folder picker bridge.
//!
//! Invokes `MainActivity.openGameFolderPicker(destDir)` and polls
//! `MainActivity.pollGameFolderPickerState()` via JNI so players can pick their `SIMPARK/` folder
//! from Android's system file picker without needing manual file copies into `/Android/data/`.

use std::path::PathBuf;

use park_game::touch_ui::FolderPickState;

/// Parses the wire-format status string returned by `MainActivity.pollGameFolderPickerState()`.
pub fn parse_picker_state(raw: &str) -> FolderPickState {
    if raw == "idle" {
        return FolderPickState::Idle;
    }
    if raw == "picking" {
        return FolderPickState::Picking;
    }
    if raw == "cancelled" {
        return FolderPickState::Cancelled;
    }
    if let Some(rest) = raw.strip_prefix("done:") {
        return FolderPickState::Done(PathBuf::from(rest));
    }
    if let Some(msg) = raw.strip_prefix("error:") {
        return FolderPickState::Error(msg.to_owned());
    }
    if let Some(rest) = raw.strip_prefix("copying:") {
        let mut parts = rest.splitn(3, ':');
        let done = parts.next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
        let total = parts.next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
        let current = parts.next().unwrap_or_default().to_owned();
        return FolderPickState::Importing { done, total, current };
    }
    FolderPickState::Error(format!("Unexpected picker state: {raw}"))
}

#[cfg(target_os = "android")]
mod android_impl {
    use std::fmt;
    use std::path::Path;

    use jni::objects::{JObject, JString, JValue};
    use jni::{JavaVM, jni_sig, jni_str};
    use park_game::touch_ui::{FolderPickState, FolderPicker};
    use park_platform::AndroidApp;

    use super::parse_picker_state;

    /// JNI-backed [`FolderPicker`] delegating to `MainActivity` on Android.
    pub struct AndroidFolderPicker {
        app: AndroidApp,
        pending_error: Option<String>,
    }

    impl fmt::Debug for AndroidFolderPicker {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("AndroidFolderPicker")
                .field("pending_error", &self.pending_error)
                .finish_non_exhaustive()
        }
    }

    impl AndroidFolderPicker {
        pub const fn new(app: AndroidApp) -> Self {
            Self { app, pending_error: None }
        }

        fn call_open(&self, dest_dir: &Path) -> Result<(), jni::errors::Error> {
            #[expect(unsafe_code, reason = "AndroidApp exposes valid JavaVM and Activity pointers")]
            // SAFETY: AndroidApp guarantees vm_as_ptr() is a valid JavaVM for the app lifetime.
            let vm = unsafe { JavaVM::from_raw(self.app.vm_as_ptr().cast()) };
            let dest = dest_dir.display().to_string();
            vm.attach_current_thread(|env| {
                #[expect(
                    unsafe_code,
                    reason = "AndroidApp exposes a valid non-owning NativeActivity jobject"
                )]
                // SAFETY: activity_as_ptr() is a live global Activity reference for app lifetime,
                // and JObject has no Drop side effects in jni 0.22.
                let activity = unsafe { JObject::from_raw(env, self.app.activity_as_ptr().cast()) };
                let dest_jstr = JString::from_str(env, &dest)?;
                env.call_method(
                    &activity,
                    jni_str!("openGameFolderPicker"),
                    jni_sig!("(Ljava/lang/String;)V"),
                    &[JValue::Object(&dest_jstr)],
                )?;
                Ok(())
            })
        }

        fn call_poll(&self) -> Result<String, jni::errors::Error> {
            #[expect(unsafe_code, reason = "AndroidApp exposes valid JavaVM and Activity pointers")]
            // SAFETY: AndroidApp guarantees vm_as_ptr() is a valid JavaVM for the app lifetime.
            let vm = unsafe { JavaVM::from_raw(self.app.vm_as_ptr().cast()) };
            vm.attach_current_thread(|env| {
                #[expect(
                    unsafe_code,
                    reason = "AndroidApp exposes a valid non-owning NativeActivity jobject"
                )]
                // SAFETY: activity_as_ptr() is a live global Activity reference for app lifetime,
                // and JObject has no Drop side effects in jni 0.22.
                let activity = unsafe { JObject::from_raw(env, self.app.activity_as_ptr().cast()) };
                let ret = env.call_method(
                    &activity,
                    jni_str!("pollGameFolderPickerState"),
                    jni_sig!("()Ljava/lang/String;"),
                    &[],
                )?;
                let obj = ret.l()?;
                if obj.is_null() {
                    return Ok("idle".to_owned());
                }
                let jstr = env.cast_local::<JString<'_>>(obj)?;
                jstr.try_to_string(env)
            })
        }
    }

    impl FolderPicker for AndroidFolderPicker {
        fn start_pick(&mut self, dest_dir: &Path) {
            self.pending_error = None;
            if let Err(err) = self.call_open(dest_dir) {
                log::error!("openGameFolderPicker JNI failed: {err}");
                self.pending_error = Some(format!("Could not open folder picker: {err}"));
            }
        }

        fn poll(&mut self) -> FolderPickState {
            if let Some(err) = self.pending_error.take() {
                return FolderPickState::Error(err);
            }
            match self.call_poll() {
                Ok(raw) => parse_picker_state(&raw),
                Err(err) => {
                    log::error!("pollGameFolderPickerState JNI failed: {err}");
                    FolderPickState::Error(format!("Folder picker error: {err}"))
                }
            }
        }
    }
}

#[cfg(target_os = "android")]
pub use android_impl::AndroidFolderPicker;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_picker_states() {
        assert_eq!(parse_picker_state("idle"), FolderPickState::Idle);
        assert_eq!(parse_picker_state("picking"), FolderPickState::Picking);
        assert_eq!(parse_picker_state("cancelled"), FolderPickState::Cancelled);
        assert_eq!(
            parse_picker_state("done:/storage/emulated/0/SIMPARK"),
            FolderPickState::Done(PathBuf::from("/storage/emulated/0/SIMPARK"))
        );
        assert_eq!(
            parse_picker_state("error:DATA/SIMPARK.SPD missing"),
            FolderPickState::Error("DATA/SIMPARK.SPD missing".to_owned())
        );
        assert_eq!(
            parse_picker_state("copying:12:48:DATA/SIMPARK.SPD"),
            FolderPickState::Importing {
                done: 12,
                total: 48,
                current: "DATA/SIMPARK.SPD".to_owned(),
            }
        );
        assert_eq!(
            parse_picker_state("copying:1:2:dir:with:colons/file.spd"),
            FolderPickState::Importing {
                done: 1,
                total: 2,
                current: "dir:with:colons/file.spd".to_owned(),
            }
        );
    }
}
