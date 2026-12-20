//! Config, log, and XDG directory resolution.
//!
//! Windows stores app files under `%APPDATA%\Blink\`.
//! Linux follows the XDG base directories. Empty env vars are treated as unset.

use std::path::PathBuf;

/// Directory name used under AppData / XDG homes.
pub const APP_DIR_NAME: &str = "Blink";

/// `%APPDATA%\Blink` on Windows. `None` when `APPDATA` is unset.
#[cfg(windows)]
pub fn windows_app_dir() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join(APP_DIR_NAME))
}

/// `$XDG_CONFIG_HOME` or `~/.config`. Empty `XDG_CONFIG_HOME` falls back to home.
#[cfg(not(windows))]
pub fn xdg_config_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
}

/// `$XDG_STATE_HOME` or `~/.local/state`. Empty `XDG_STATE_HOME` falls back to home.
#[cfg(not(windows))]
pub fn xdg_state_home() -> Option<PathBuf> {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("state"))
        })
}

/// `$XDG_RUNTIME_DIR` when set and non-empty.
#[cfg(target_os = "linux")]
pub fn xdg_runtime_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

/// User config file: `config.json` under the app data directory.
pub fn config_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        Some(windows_app_dir()?.join("config.json"))
    }
    #[cfg(not(windows))]
    {
        Some(xdg_config_home()?.join(APP_DIR_NAME).join("config.json"))
    }
}

/// Diagnostic log file under AppData (Windows) or the XDG state dir (elsewhere).
pub fn log_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        Some(windows_app_dir()?.join("blink.log"))
    }
    #[cfg(not(windows))]
    {
        Some(xdg_state_home()?.join(APP_DIR_NAME).join("blink.log"))
    }
}
