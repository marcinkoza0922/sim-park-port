//! Persistent user settings (`config.ini`), simple `key = value` format with no external
//! dependencies. CLI flags override file settings; toggling Sound Off, Background Sounds Off
//! or Rizzo Off in the in-game menu updates and saves the file when config persistence is
//! enabled.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Default window scale when neither CLI nor config specifies one.
pub const DEFAULT_SCALE: u32 = 2;

/// Persistent user settings read from and written to `config.ini`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "independent user preference flags")]
pub struct UserConfig {
    pub game_dir: Option<PathBuf>,
    pub save_dir: Option<PathBuf>,
    pub scale: Option<u32>,
    pub fullscreen: Option<bool>,
    pub sound_off: bool,
    pub music_off: bool,
    pub rizzo_off: bool,
    pub resizable_park_view: bool,
    /// Presentation scaling mode: `false` = crisp integer scaling (`scaling = integer`),
    /// `true` = fill-window aspect-preserving scaling (`scaling = fit`).
    pub scaling_fit: bool,
    /// Allow W/A/S/D keys to pan the park viewport (arrow keys always pan).
    pub wasd_scroll: bool,
    /// Sound-effects bus volume in `0..=100` percent.
    pub effects_volume: u8,
    /// Background-music bus volume in `0..=100` percent.
    pub music_volume: u8,
    /// On touch screens, dragging People Stuff buildings previews the footprint and releasing
    /// places them instead of placing immediately on touch-down.
    pub touch_place_on_release: bool,
    /// Preferred logical park-view UI scale (`0` = automatic DPI-aware choice, `1..=4` = fixed).
    pub ui_scale: u8,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            game_dir: None,
            save_dir: None,
            scale: None,
            fullscreen: None,
            sound_off: false,
            music_off: false,
            rizzo_off: false,
            resizable_park_view: true,
            scaling_fit: false,
            wasd_scroll: true,
            effects_volume: 100,
            music_volume: 100,
            touch_place_on_release: true,
            ui_scale: 0,
        }
    }
}

/// Command-line overrides applied on top of [`UserConfig`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliOverrides {
    pub game_dir: Option<PathBuf>,
    pub save_dir: Option<PathBuf>,
    pub scale: Option<u32>,
    pub fullscreen: bool,
    pub scaling_fit: Option<bool>,
}

/// Effective startup settings after merging [`UserConfig`] with [`CliOverrides`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "resolved user preference flags")]
pub struct EffectiveConfig {
    pub game_dir: Option<PathBuf>,
    pub save_dir: Option<PathBuf>,
    pub scale: u32,
    pub fullscreen: bool,
    pub sound_off: bool,
    pub music_off: bool,
    pub rizzo_off: bool,
    pub resizable_park_view: bool,
    pub scaling_fit: bool,
    pub wasd_scroll: bool,
    pub effects_volume: u8,
    pub music_volume: u8,
}

impl UserConfig {
    /// Parses `key = value` lines. Blank lines, `#` / `;` comments, `[section]` headers,
    /// invalid values and unknown keys are ignored.
    pub fn parse(text: &str) -> Self {
        let mut cfg = Self::default();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty()
                || line.starts_with('#')
                || line.starts_with(';')
                || line.starts_with('[')
            {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            match key.as_str() {
                "game_dir" => cfg.game_dir = (!val.is_empty()).then(|| PathBuf::from(val)),
                "save_dir" => cfg.save_dir = (!val.is_empty()).then(|| PathBuf::from(val)),
                "scale" => {
                    if let Ok(n) = val.parse::<u32>()
                        && n >= 1
                    {
                        cfg.scale = Some(n);
                    }
                }
                "fullscreen" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.fullscreen = Some(b);
                    }
                }
                "sound_off" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.sound_off = b;
                    }
                }
                "music_off" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.music_off = b;
                    }
                }
                "rizzo_off" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.rizzo_off = b;
                    }
                }
                "resizable_park_view" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.resizable_park_view = b;
                    }
                }
                "scaling" => match val.to_ascii_lowercase().as_str() {
                    "fit" => cfg.scaling_fit = true,
                    "integer" => cfg.scaling_fit = false,
                    _ => {}
                },
                "wasd_scroll" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.wasd_scroll = b;
                    }
                }
                "effects_volume" => {
                    if let Ok(n) = val.parse::<u8>() {
                        cfg.effects_volume = n.min(100);
                    }
                }
                "music_volume" => {
                    if let Ok(n) = val.parse::<u8>() {
                        cfg.music_volume = n.min(100);
                    }
                }
                "touch_place_on_release" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.touch_place_on_release = b;
                    }
                }
                "ui_scale" => {
                    if let Ok(n) = val.parse::<u8>() {
                        cfg.ui_scale = n.min(4);
                    }
                }
                _ => {}
            }
        }
        cfg
    }

    /// Formats the configuration as a human-readable `key = value` file.
    pub fn format(&self) -> String {
        let mut lines = vec!["# SimPark configuration".to_owned()];
        if let Some(dir) = &self.game_dir {
            lines.push(format!("game_dir = {}", dir.display()));
        }
        if let Some(dir) = &self.save_dir {
            lines.push(format!("save_dir = {}", dir.display()));
        }
        if let Some(scale) = self.scale {
            lines.push(format!("scale = {scale}"));
        }
        if let Some(fullscreen) = self.fullscreen {
            lines.push(format!("fullscreen = {fullscreen}"));
        }
        lines.push(format!("sound_off = {}", self.sound_off));
        lines.push(format!("music_off = {}", self.music_off));
        lines.push(format!("rizzo_off = {}", self.rizzo_off));
        lines.push(format!("resizable_park_view = {}", self.resizable_park_view));
        lines.push(format!("scaling = {}", if self.scaling_fit { "fit" } else { "integer" }));
        lines.push(format!("wasd_scroll = {}", self.wasd_scroll));
        lines.push(format!("effects_volume = {}", self.effects_volume.min(100)));
        lines.push(format!("music_volume = {}", self.music_volume.min(100)));
        lines.push(format!("touch_place_on_release = {}", self.touch_place_on_release));
        lines.push(format!("ui_scale = {}", self.ui_scale.min(4)));
        lines.push(String::new());
        lines.join("\n")
    }

    /// Loads configuration from `path`, returning defaults if the file is missing or unreadable.
    pub fn load(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(e) => {
                log::warn!("reading config {}: {e}", path.display());
                Self::default()
            }
        }
    }

    /// Writes configuration to `path`, creating parent directories as needed.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.format())
    }

    /// Merges CLI overrides on top of this config (CLI always wins when specified).
    pub fn resolve(&self, cli: &CliOverrides) -> EffectiveConfig {
        EffectiveConfig {
            game_dir: cli.game_dir.clone().or_else(|| self.game_dir.clone()),
            save_dir: cli.save_dir.clone().or_else(|| self.save_dir.clone()),
            scale: cli.scale.or(self.scale).unwrap_or(DEFAULT_SCALE).max(1),
            fullscreen: if cli.fullscreen { true } else { self.fullscreen.unwrap_or(false) },
            sound_off: self.sound_off,
            music_off: self.music_off,
            rizzo_off: self.rizzo_off,
            resizable_park_view: self.resizable_park_view,
            scaling_fit: cli.scaling_fit.unwrap_or(self.scaling_fit),
            wasd_scroll: self.wasd_scroll,
            effects_volume: self.effects_volume.min(100),
            music_volume: self.music_volume.min(100),
        }
    }
}

fn parse_bool(val: &str) -> Option<bool> {
    match val.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Default per-user config path for the target platform (`None` on Android / unknown targets).
#[cfg(target_os = "macos")]
pub fn default_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    if home.is_empty() {
        return None;
    }
    Some(PathBuf::from(home).join("Library/Application Support/SimPark/config.ini"))
}

/// Default per-user config path on Unix (`$XDG_CONFIG_HOME/simpark/config.ini` or
/// `$HOME/.config/simpark/config.ini`).
#[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
pub fn default_path() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return Some(PathBuf::from(xdg).join("simpark/config.ini"));
    }
    let home = std::env::var_os("HOME")?;
    if home.is_empty() {
        return None;
    }
    Some(PathBuf::from(home).join(".config/simpark/config.ini"))
}

/// Default per-user config path on Windows (`%APPDATA%\SimPark\config.ini`).
#[cfg(windows)]
pub fn default_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    if appdata.is_empty() {
        return None;
    }
    Some(PathBuf::from(appdata).join("SimPark").join("config.ini"))
}

/// Android and other targets without a desktop config directory.
#[cfg(not(any(windows, all(unix, not(target_os = "android")))))]
pub fn default_path() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_format_round_trip() {
        let original = UserConfig {
            game_dir: Some(PathBuf::from("/opt/games/SIMPARK")),
            save_dir: Some(PathBuf::from("/home/player/parks")),
            scale: Some(3),
            fullscreen: Some(true),
            sound_off: true,
            music_off: true,
            rizzo_off: true,
            resizable_park_view: false,
            scaling_fit: true,
            wasd_scroll: false,
            effects_volume: 70,
            music_volume: 40,
            touch_place_on_release: false,
            ui_scale: 3,
        };
        let text = original.format();
        assert!(text.contains("scaling = fit"));
        assert!(text.contains("wasd_scroll = false"));
        assert!(text.contains("effects_volume = 70"));
        assert!(text.contains("music_volume = 40"));
        let parsed = UserConfig::parse(&text);
        assert_eq!(parsed, original);
    }

    #[test]
    fn ignores_comments_sections_blank_lines_and_unknown_keys() {
        let text = "
# comment
; semicolon comment
[display]
unknown_key = 42
scale = 2
sound_off = yes
music_off = 0
rizzo_off = ON
resizable_park_view = false
scaling = FIT
wasd_scroll = off
effects_volume = 150
music_volume = notanumber
malformed line without equals
scale = 0
scaling = stretched
";
        let cfg = UserConfig::parse(text);
        assert_eq!(cfg.scale, Some(2), "zero scale is ignored");
        assert!(cfg.sound_off);
        assert!(!cfg.music_off);
        assert!(cfg.rizzo_off);
        assert!(!cfg.resizable_park_view);
        assert!(cfg.scaling_fit, "invalid 'stretched' does not overwrite 'FIT'");
        assert!(!cfg.wasd_scroll);
        assert_eq!(cfg.effects_volume, 100, "volumes above 100 clamp to 100");
        assert_eq!(cfg.music_volume, 100, "invalid volume keeps default");
        assert_eq!(cfg.game_dir, None);
    }

    #[test]
    fn missing_file_returns_defaults() {
        let path = std::env::temp_dir()
            .join(format!("does-not-exist-simpark-cfg-{}.ini", std::process::id()));
        let cfg = UserConfig::load(&path);
        assert_eq!(cfg, UserConfig::default());
        assert!(cfg.resizable_park_view);
        assert!(!cfg.scaling_fit);
        assert!(cfg.wasd_scroll);
        assert_eq!((cfg.effects_volume, cfg.music_volume), (100, 100));
        assert!(!cfg.sound_off && !cfg.music_off && !cfg.rizzo_off);
    }

    #[test]
    fn cli_overrides_take_precedence_over_file_config() {
        let file = UserConfig {
            game_dir: Some(PathBuf::from("/from/file/game")),
            save_dir: Some(PathBuf::from("/from/file/saves")),
            scale: Some(3),
            fullscreen: Some(false),
            sound_off: true,
            music_off: false,
            rizzo_off: true,
            resizable_park_view: true,
            scaling_fit: true,
            wasd_scroll: false,
            effects_volume: 60,
            music_volume: 30,
            touch_place_on_release: true,
            ui_scale: 0,
        };
        let cli = CliOverrides {
            game_dir: Some(PathBuf::from("/from/cli/game")),
            save_dir: None,
            scale: Some(1),
            fullscreen: true,
            scaling_fit: Some(false),
        };
        let eff = file.resolve(&cli);
        assert_eq!(eff.game_dir, Some(PathBuf::from("/from/cli/game")));
        assert_eq!(eff.save_dir, Some(PathBuf::from("/from/file/saves")));
        assert_eq!(eff.scale, 1);
        assert!(eff.fullscreen);
        assert!(eff.sound_off && !eff.music_off && eff.rizzo_off);
        assert!(eff.resizable_park_view);
        assert!(!eff.scaling_fit, "CLI --scaling integer overrides config.ini fit");
        assert!(!eff.wasd_scroll);
        assert_eq!((eff.effects_volume, eff.music_volume), (60, 30));

        let no_scaling_cli = CliOverrides { scaling_fit: None, ..cli };
        assert!(file.resolve(&no_scaling_cli).scaling_fit, "unset CLI scaling keeps config.ini");
    }

    #[test]
    fn save_and_load_from_disk() {
        let dir = std::env::temp_dir().join(format!("simpark-cfg-rt-{}", std::process::id()));
        drop(fs::remove_dir_all(&dir));
        let path = dir.join("nested").join("config.ini");
        let cfg = UserConfig {
            save_dir: Some(PathBuf::from("my-parks")),
            sound_off: true,
            ..UserConfig::default()
        };
        cfg.save(&path).unwrap();
        let loaded = UserConfig::load(&path);
        assert_eq!(loaded, cfg);
        drop(fs::remove_dir_all(&dir));
    }
}
