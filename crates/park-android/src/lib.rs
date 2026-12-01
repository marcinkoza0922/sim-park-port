//! Android `NativeActivity` entry point for SimPark.
//!
//! Resolves Android internal/external app storage directories for `config.ini`, saves, and the
//! player's `SIMPARK/` files, then launches [`park_game::touch_ui::BootstrapGame`] inside
//! [`park_platform::run_android`]. When `SIMPARK/` is not yet present on the device, the app
//! opens a touch-friendly setup screen instead of exiting.

pub mod picker;

use std::path::PathBuf;

use park_game::config::UserConfig;
use park_game::shell::PACING;
use park_game::touch_ui::HostPaths;
use park_platform::{Config, ScalingMode, Size};

/// Resolves Android storage paths from `AndroidApp::internal_data_path` and
/// `AndroidApp::external_data_path`.
///
/// External app-specific storage (`/Android/data/<pkg>/files/`) is preferred for `SIMPARK/`
/// and `saves/` because users can copy files there over USB or with a file manager without root.
/// Internal app storage is preferred for `config.ini` and kept as a fallback search location.
pub fn resolve_host_paths(internal: Option<PathBuf>, external: Option<PathBuf>) -> HostPaths {
    let external = external.filter(|p| !p.as_os_str().is_empty());
    let internal = internal.filter(|p| !p.as_os_str().is_empty());

    let user_root =
        external.clone().or_else(|| internal.clone()).unwrap_or_else(|| PathBuf::from("."));
    let cfg_root = internal.clone().or_else(|| external.clone());

    let recommended_dir = user_root.join("SIMPARK");
    let save_dir = user_root.join("saves");
    let config_path = cfg_root.map(|r| r.join("config.ini"));

    let mut search_dirs = Vec::new();
    let mut push_unique = |p: PathBuf| {
        if !search_dirs.contains(&p) {
            search_dirs.push(p);
        }
    };
    if let Some(ext) = &external {
        push_unique(ext.join("SIMPARK"));
        push_unique(ext.clone());
    }
    if let Some(int) = &internal {
        push_unique(int.join("SIMPARK"));
        push_unique(int.clone());
    }
    drop(push_unique);
    if search_dirs.is_empty() {
        search_dirs.push(recommended_dir.clone());
    }

    HostPaths { search_dirs, recommended_dir, save_dir, config_path }
}

/// Builds the platform [`Config`] for Android, defaulting to [`ScalingMode::Fit`] when no
/// `config.ini` exists yet so 640 × 480 launch screens fill phone displays cleanly.
pub fn android_config(user_config: &UserConfig, has_saved_config: bool) -> Config {
    let scaling_fit = if has_saved_config { user_config.scaling_fit } else { true };
    Config {
        title: "SimPark".to_owned(),
        framebuffer: Size::DEFAULT,
        window_scale: 1,
        scaling: if scaling_fit { ScalingMode::Fit } else { ScalingMode::Integer },
        resizable: true,
        fullscreen: true,
        exit_on_close: false,
        pacing: PACING,
        ..Config::default()
    }
}

/// `NativeActivity` entry point invoked by `android-activity`.
#[cfg(target_os = "android")]
#[expect(unsafe_code, reason = "no_mangle entry point required by android-activity")]
#[unsafe(no_mangle)]
pub extern "Rust" fn android_main(app: park_platform::AndroidApp) {
    let paths = resolve_host_paths(app.internal_data_path(), app.external_data_path());
    // Ensure expected folders exist so players copying SIMPARK/ via USB see them immediately.
    drop(std::fs::create_dir_all(&paths.recommended_dir));
    drop(std::fs::create_dir_all(&paths.save_dir));

    let has_saved = paths.config_path.as_deref().is_some_and(std::path::Path::exists);
    let user_config =
        paths.config_path.as_deref().map_or_else(UserConfig::default, UserConfig::load);
    let config = android_config(&user_config, has_saved);
    let picker = Box::new(picker::AndroidFolderPicker::new(app.clone()));
    let game = park_game::touch_ui::BootstrapGame::start_with_picker(paths, true, Some(picker));

    if let Err(err) = park_platform::run_android(app, config, game) {
        log::error!("SimPark Android runtime exited with error: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_external_for_user_files_and_internal_for_config() {
        let int = PathBuf::from("/data/user/0/io.github.simparkport/files");
        let ext = PathBuf::from("/storage/emulated/0/Android/data/io.github.simparkport/files");
        let paths = resolve_host_paths(Some(int.clone()), Some(ext.clone()));

        assert_eq!(paths.recommended_dir, ext.join("SIMPARK"));
        assert_eq!(paths.save_dir, ext.join("saves"));
        assert_eq!(paths.config_path, Some(int.join("config.ini")));
        assert_eq!(paths.search_dirs, [ext.join("SIMPARK"), ext, int.join("SIMPARK"), int]);
    }

    #[test]
    fn falls_back_cleanly_when_external_storage_unavailable() {
        let int = PathBuf::from("/data/user/0/io.github.simparkport/files");
        let paths = resolve_host_paths(Some(int.clone()), None);

        assert_eq!(paths.recommended_dir, int.join("SIMPARK"));
        assert_eq!(paths.save_dir, int.join("saves"));
        assert_eq!(paths.config_path, Some(int.join("config.ini")));
        assert_eq!(paths.search_dirs, [int.join("SIMPARK"), int]);
    }

    #[test]
    fn android_config_defaults_to_fit_scaling_until_overridden() {
        let def = UserConfig::default();
        assert_eq!(android_config(&def, false).scaling, ScalingMode::Fit);
        assert_eq!(android_config(&def, true).scaling, ScalingMode::Integer);

        let fit = UserConfig { scaling_fit: true, ..def };
        assert_eq!(android_config(&fit, true).scaling, ScalingMode::Fit);
    }
}
