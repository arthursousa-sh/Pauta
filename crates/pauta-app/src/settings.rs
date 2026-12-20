//! Per-machine app settings in `~/.config/pauta/config.yaml` (next to `data_root`).
//! Data-folder settings live in `pauta.yaml` instead, so they travel with the data.

use pauta_core::fields::get_str;
use std::path::PathBuf;

use pauta_core::locate::{app_config_path, expand};
use pauta_core::store::write_atomic;
use pauta_core::yaml::{Y, YamlText};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct AppSettings {
    pub close_to_tray: bool,
    pub theme: String,
}

fn read() -> YamlText {
    YamlText::new(std::fs::read_to_string(app_config_path()).unwrap_or_default())
}

pub fn load() -> AppSettings {
    let m = read().parse().unwrap_or_default();
    AppSettings {
        close_to_tray: get_str(&m, "close_to_tray").is_none_or(|v| v != "false"),
        theme: get_str(&m, "theme").unwrap_or_else(|| "system".into()),
    }
}

pub fn set(key: &str, value: Y) -> pauta_core::Result<()> {
    let mut y = read();
    y.set(key, &value);
    write_atomic(&app_config_path(), y.as_str())
}

pub fn unset(key: &str) -> pauta_core::Result<()> {
    let mut y = read();
    y.remove(key);
    write_atomic(&app_config_path(), y.as_str())
}

/// Where a `vault_root` value points. A relative one counts from the home folder: the
/// watcher reports absolute paths, and the app's working directory depends on who started it.
pub fn vault_dir(p: &str) -> PathBuf {
    expand("~").join(expand(p))
}

/// The Obsidian vault for this machine: the one chosen in Settings, else the one
/// Obsidian itself has open. The flag says whether it was detected.
pub fn vault_root() -> (Option<PathBuf>, bool) {
    let m = read().parse().unwrap_or_default();
    if let Some(saved) = get_str(&m, "vault_root").filter(|s| !s.trim().is_empty()) {
        return (Some(vault_dir(&saved)), false);
    }
    let detected = pauta_core::vault::obsidian_json_paths()
        .iter()
        .find_map(|p| pauta_core::vault::detect(&std::fs::read_to_string(p).ok()?));
    let found = detected.is_some();
    (detected, found)
}

pub fn flag(key: &str) -> bool {
    let m = read().parse().unwrap_or_default();
    get_str(&m, key).is_some_and(|v| v == "true")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relative_vault_counts_from_home() {
        assert_eq!(vault_dir(".hermes/vault"), expand("~/.hermes/vault"));
        assert_eq!(vault_dir("~/vault"), expand("~/vault"));
        assert_eq!(vault_dir("/srv/vault"), PathBuf::from("/srv/vault"));
    }
}
