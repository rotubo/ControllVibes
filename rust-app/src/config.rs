use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

fn default_pack() -> String {
    "classic".into()
}
fn one() -> f32 {
    1.0
}
fn two() -> f32 {
    2.0
}
fn yes() -> bool {
    true
}
fn default_bindings() -> HashMap<String, String> {
    let pairs = [
        ("cross", "keys"),
        ("circle", "keys"),
        ("square", "keys"),
        ("triangle", "keys"),
        ("create", "keys"),
        ("ps", "enter"),
        ("options", "enter"),
        ("l3", "mouse"),
        ("r3", "mouse"),
        ("l1", "keys"),
        ("r1", "keys"),
        ("dpad_up", "keys"),
        ("dpad_down", "keys"),
        ("dpad_left", "keys"),
        ("dpad_right", "keys"),
        ("touchpad", "space"),
        ("mute", "mouse"),
        ("l2", "space"),
        ("r2", "space"),
    ];
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Config {
    #[serde(default = "default_pack")]
    pub pack: String,
    #[serde(default = "one")]
    pub volume: f32,
    #[serde(default = "two")]
    pub boost: f32,
    #[serde(default = "yes")]
    pub normalize: bool,
    #[serde(default)]
    pub always_on_top: bool,
    #[serde(default)]
    pub audio_device: String,
    #[serde(default)]
    pub input_device: String,
    #[serde(default = "default_bindings")]
    pub bindings: HashMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            pack: default_pack(),
            volume: 1.0,
            boost: 2.0,
            normalize: true,
            always_on_top: false,
            audio_device: String::new(),
            input_device: String::new(),
            bindings: default_bindings(),
        }
    }
}

pub fn app_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            return parent.to_path_buf();
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn appdata_dir() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("ControllVibes")
}

pub fn config_path() -> PathBuf {
    let p = app_dir().join("config.json");
    if p.exists() {
        return p;
    }
    // dossier de l'exe non inscriptible -> repli APPDATA
    let probe = app_dir().join(".cv_write_test");
    match std::fs::write(&probe, b"ok") {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            p
        }
        Err(_) => appdata_dir().join("config.json"),
    }
}

impl Config {
    pub fn load(path: &PathBuf) -> Config {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let mut cfg: Config = serde_json::from_str(&text).unwrap_or_default();
                cfg.volume = cfg.volume.clamp(0.0, 1.0);
                cfg.boost = cfg.boost.clamp(1.0, 6.0);
                if cfg.bindings.is_empty() {
                    cfg.bindings = default_bindings();
                }
                cfg
            }
            Err(_) => Config::default(),
        }
    }

    pub fn save(&self, path: &PathBuf) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, format!("{}\n", text));
        }
    }
}
