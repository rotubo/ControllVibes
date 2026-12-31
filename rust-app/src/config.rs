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
fn d_kb() -> String {
    "eg-oreo".into()
}
fn d_mouse() -> String {
    "mouse-wooden".into()
}
fn d_lang() -> String {
    "fr".into()
}
fn d_theme() -> String {
    "default".into()
}
fn d_starred() -> Vec<String> {
    ["eg-oreo", "cherrymx-blue-abs", "topre-purple-hybrid-pbt", "classic", "mouse-wooden", "mouse-ping"]
        .iter()
        .map(|s| s.to_string())
        .collect()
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
    // --- packs
    #[serde(default = "default_pack")]
    pub pack: String, // pack manette
    #[serde(default = "d_kb")]
    pub keyboard_pack: String,
    #[serde(default = "d_mouse")]
    pub mouse_pack: String,
    #[serde(default = "d_starred")]
    pub starred: Vec<String>,
    // --- volumes
    #[serde(default = "one")]
    pub volume: f32, // volume principal
    #[serde(default = "one")]
    pub keyboard_volume: f32,
    #[serde(default = "one")]
    pub mouse_volume: f32,
    #[serde(default = "one")]
    pub gamepad_volume: f32,
    #[serde(default)]
    pub muted: bool,
    // --- options de jeu
    #[serde(default = "two")]
    pub boost: f32,
    #[serde(default = "yes")]
    pub normalize: bool,
    #[serde(default)]
    pub random_pitch: bool,
    #[serde(default = "yes")]
    pub keyboard_enabled: bool,
    #[serde(default = "yes")]
    pub mouse_enabled: bool,
    #[serde(default = "yes")]
    pub gamepad_enabled: bool,
    #[serde(default = "yes")]
    pub hotkey_enabled: bool,
    #[serde(default)]
    pub always_on_top: bool,
    #[serde(default)]
    pub start_minimized: bool,
    #[serde(default)]
    pub start_at_login: bool,
    // --- audio
    #[serde(default)]
    pub audio_device: String,
    #[serde(default)]
    pub input_device: String,
    // --- ambiance (clé -> volume 0..1, présence = en lecture)
    #[serde(default)]
    pub ambient: HashMap<String, f32>,
    // --- apparence / langue
    #[serde(default = "d_lang")]
    pub lang: String,
    #[serde(default = "d_theme")]
    pub theme: String,
    #[serde(default)]
    pub accent: String,
    // --- manette
    #[serde(default = "default_bindings")]
    pub bindings: HashMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            pack: default_pack(),
            keyboard_pack: d_kb(),
            mouse_pack: d_mouse(),
            starred: d_starred(),
            volume: 1.0,
            keyboard_volume: 1.0,
            mouse_volume: 1.0,
            gamepad_volume: 1.0,
            muted: false,
            boost: 2.0,
            normalize: true,
            random_pitch: false,
            keyboard_enabled: true,
            mouse_enabled: true,
            gamepad_enabled: true,
            hotkey_enabled: true,
            always_on_top: false,
            start_minimized: false,
            start_at_login: false,
            audio_device: String::new(),
            input_device: String::new(),
            ambient: HashMap::new(),
            lang: d_lang(),
            theme: d_theme(),
            accent: String::new(),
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
                cfg.keyboard_volume = cfg.keyboard_volume.clamp(0.0, 1.0);
                cfg.mouse_volume = cfg.mouse_volume.clamp(0.0, 1.0);
                cfg.gamepad_volume = cfg.gamepad_volume.clamp(0.0, 1.0);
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

    pub fn is_starred(&self, id: &str) -> bool {
        self.starred.iter().any(|s| s == id)
    }

    pub fn toggle_star(&mut self, id: &str) {
        if let Some(pos) = self.starred.iter().position(|s| s == id) {
            self.starred.remove(pos);
        } else {
            self.starred.push(id.to_string());
        }
    }
}
