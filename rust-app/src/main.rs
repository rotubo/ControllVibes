#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod config;
mod hotkeys;
mod packs;
mod pad;
mod themes;
mod vkeys;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eframe::egui;
use egui::{Align, Align2, Color32, CursorIcon, FontId, Layout, Rect, RichText, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use include_dir::{include_dir, Dir};

use audio::{AudioEngine, GainSrc};
use config::Config;
use hotkeys::{Hooks, RawEvent};
use pad::{PadEvent, PadState};
use packs::{Clip, LoadedPack, PackInfo, PackType};
use themes::Palette;

static SOUNDS_EMBED: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../sounds");
static ICONS_EMBED: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../assets/pack_icons");
static ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");

const APP_VERSION: &str = "3.0.0";
const SITE_URL: &str = "https://controllvibes.vercel.app";
const GITHUB_URL: &str = "https://github.com/rotubo/ControllVibes";
const LIBRARY_URL: &str = "https://mechvibes.com/sound-packs";

/// (clé fichier, nom FR, nom EN, glyphe)
const AMBIENTS: [(&str, &str, &str, &str); 10] = [
    ("rain", "Pluie", "Rain", "☔"),
    ("forest", "Forêt", "Forest", "🌲"),
    ("ocean", "Océan", "Ocean", "🌊"),
    ("fire", "Feu de cheminée", "Fireplace", "🔥"),
    ("river", "Rivière", "River", "〰"),
    ("stream", "Ruisseau", "Stream", "💧"),
    ("thunderstorm", "Orage", "Thunderstorm", "⚡"),
    ("wind", "Vent", "Wind", "🍂"),
    ("cricket", "Grillons", "Crickets", "🦗"),
    ("chatter", "Bavardages", "Chatter", "☕"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum PacksTab {
    Keyboard,
    Mouse,
    Controller,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Packs,
    Mood,
    Customize,
    Settings,
}

// ------------------------------------------------------------------ ressources embarquées

fn extract_dir(dir: &Dir<'static>, target: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(target)?;
    for entry in dir.entries() {
        match entry {
            include_dir::DirEntry::Dir(sub) => extract_dir(sub, target)?,
            include_dir::DirEntry::File(file) => {
                let out = target.join(file.path());
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                if !out.is_file() || std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0) != file.contents().len() as u64 {
                    std::fs::write(&out, file.contents())?;
                }
            }
        }
    }
    Ok(())
}

fn ensure_sounds() -> PathBuf {
    let exe_dir = config::app_dir();
    let local = exe_dir.join("sounds");
    if local.join("packs").is_dir() {
        return local;
    }
    let runtime = exe_dir.join("runtime").join("sounds_v2");
    if runtime.join(".ok").is_file() {
        return runtime;
    }
    if extract_dir(&SOUNDS_EMBED, &runtime).is_ok() {
        let _ = std::fs::write(runtime.join(".ok"), b"1");
        return runtime;
    }
    let fallback = config::appdata_dir().join("runtime").join("sounds_v2");
    if !fallback.join(".ok").is_file() {
        let _ = extract_dir(&SOUNDS_EMBED, &fallback);
        let _ = std::fs::write(fallback.join(".ok"), b"1");
    }
    fallback
}

fn resolve_custom_dir() -> PathBuf {
    let a = config::app_dir().join("packs");
    if std::fs::create_dir_all(&a).is_ok() {
        let probe = a.join(".write_test");
        if std::fs::write(&probe, b"ok").is_ok() {
            let _ = std::fs::remove_file(&probe);
            return a;
        }
    }
    let b = config::appdata_dir().join("packs");
    let _ = std::fs::create_dir_all(&b);
    b
}

fn load_icons() -> HashMap<String, Vec<u8>> {
    let mut map = HashMap::new();
    for f in ICONS_EMBED.files() {
        if let Some(stem) = f.path().file_stem().and_then(|s| s.to_str()) {
            map.insert(stem.to_string(), f.contents().to_vec());
        }
    }
    map
}

// ------------------------------------------------------------------ app

struct FeedItem {
    time: String,
    sym: String,
    label: String,
}

struct App {
    cfg: Config,
    cfg_path: PathBuf,
    sounds_dir: PathBuf,
    custom_dir: PathBuf,
    textures: HashMap<String, TextureHandle>,
    packs: Vec<PackInfo>,
    kb_pack: Option<LoadedPack>,
    kb_id: String,
    mouse_pack: Option<LoadedPack>,
    mouse_id: String,
    pad_pack: Option<LoadedPack>,
    pad_id: String,
    ambient_clips: HashMap<String, Arc<Vec<f32>>>,
    engine: AudioEngine,
    hooks: Option<Hooks>,
    pad: Option<PadState>,
    feed: VecDeque<FeedItem>,
    save_at: Option<f64>,
    toast: Option<(String, f64, bool)>,
    rng: u64,
    page: Page,
    packs_tab: PacksTab,
    pal: Palette,
    applied_theme: Option<String>,
    lang_en: bool,
    selected_out: String,
    selected_in: String,
    always_on_top_sent: bool,
    brand_tex: Option<TextureHandle>,
    lit_keys: HashMap<String, f64>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg_path = config::config_path();
        let cfg = Config::load(&cfg_path);
        let custom_dir = resolve_custom_dir();
        let sounds_dir = ensure_sounds();
        let packs = packs::discover_packs(&sounds_dir, &custom_dir);
        let pal = themes::resolve(&cfg.theme, &cfg.accent);
        let lang_en = cfg.lang == "en";

        let mut style = (*cc.egui_ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(6.0, 5.0);
        style.spacing.button_padding = Vec2::new(10.0, 5.0);
        style.spacing.interact_size.y = 24.0;
        use egui::{FontFamily, TextStyle};
        style.text_styles = [
            (TextStyle::Heading, FontId::new(24.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(13.5, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(11.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(11.0, FontFamily::Monospace)),
        ]
        .into();
        cc.egui_ctx.set_style(style);

        let mut textures: HashMap<String, TextureHandle> = HashMap::new();
        for (id, bytes) in load_icons() {
            if let Ok(img) = image::load_from_memory(&bytes) {
                let small = image::imageops::resize(&img.to_rgba8(), 64, 64, image::imageops::FilterType::Triangle);
                let color = egui::ColorImage::from_rgba_unmultiplied([64, 64], small.as_raw());
                let tex = cc.egui_ctx.load_texture(format!("icon_{id}"), color, TextureOptions::LINEAR);
                textures.insert(id, tex);
            }
        }
        let brand_tex = image::load_from_memory(ICON_PNG).ok().map(|img| {
            let small = image::imageops::resize(&img.to_rgba8(), 32, 32, image::imageops::FilterType::Triangle);
            let color = egui::ColorImage::from_rgba_unmultiplied([32, 32], small.as_raw());
            cc.egui_ctx.load_texture("brand", color, TextureOptions::LINEAR)
        });

        let mut engine = AudioEngine::new();
        let mut toast: Option<(String, f64, bool)> = None;
        let mut cfg = cfg;
        let actual_out = engine.set_output(&cfg.audio_device).unwrap_or_else(|e| {
            eprintln!("sortie audio: {e}");
            String::new()
        });
        if !actual_out.is_empty() {
            cfg.audio_device = actual_out;
        }
        engine.set_gains(if cfg.muted { 0.0 } else { cfg.volume }, cfg.keyboard_volume, cfg.mouse_volume, cfg.gamepad_volume);
        let selected_in = cfg.input_device.clone();
        if !selected_in.is_empty() {
            let monitor = if audio::is_virtual_output(&cfg.audio_device) { Some("") } else { None };
            if let Err(e) = engine.set_input(&selected_in, monitor) {
                toast = Some((format!("Micro indisponible : {e}"), 0.0, true));
                cfg.input_device.clear();
            }
        }

        std::env::set_var("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        let pad = PadState::new();
        let hooks = Hooks::start();

        let seed = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0x9E3779B97F4A7C15);
        let mut app = Self {
            cfg,
            cfg_path,
            sounds_dir,
            custom_dir,
            textures,
            packs,
            kb_pack: None,
            kb_id: String::new(),
            mouse_pack: None,
            mouse_id: String::new(),
            pad_pack: None,
            pad_id: String::new(),
            ambient_clips: HashMap::new(),
            engine,
            hooks,
            pad,
            feed: VecDeque::new(),
            save_at: None,
            toast,
            rng: seed | 1,
            page: Page::Home,
            packs_tab: PacksTab::Keyboard,
            pal,
            applied_theme: None,
            lang_en,
            selected_out: String::new(),
            selected_in,
            always_on_top_sent: false,
            brand_tex,
            lit_keys: HashMap::new(),
        };
        app.selected_out = app.engine.current_out.clone();
        app.apply_theme(&cc.egui_ctx);
        app.reload_keyboard_pack();
        app.reload_mouse_pack();
        app.reload_pad_pack();
        app.restore_ambient();
        app
    }

    // ------------------------------------------------------------ helpers

    fn tr(&self, fr: &'static str, en: &'static str) -> &'static str {
        if self.lang_en { en } else { fr }
    }

    fn rand(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        ((x.wrapping_mul(0x2545F4914F6CDD1D)) >> 32) as usize % bound
    }

    fn now_string() -> String {
        let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        format!("{:02}:{:02}:{:02}", (secs / 3600) % 24, (secs / 60) % 60, secs % 60)
    }

    fn save_soon(&mut self, ctx: &egui::Context) {
        self.save_at = Some(ctx.input(|i| i.time) + 0.3);
    }

    fn set_toast(&mut self, ctx: &egui::Context, msg: impl Into<String>, error: bool) {
        self.toast = Some((msg.into(), ctx.input(|i| i.time) + 4.0, error));
    }

    fn push_feed(&mut self, sym: &str, label: &str) {
        self.feed.push_front(FeedItem { time: Self::now_string(), sym: sym.to_string(), label: label.to_string() });
        while self.feed.len() > 6 {
            self.feed.pop_back();
        }
    }

    fn pitch(&mut self) -> f32 {
        if self.cfg.random_pitch {
            0.93 + (self.rand(1000) as f32 / 1000.0) * 0.14
        } else {
            1.0
        }
    }

    // ------------------------------------------------------------ packs

    fn find_pack(&self, id: &str) -> Option<PackInfo> {
        self.packs.iter().find(|p| p.id == id).cloned()
    }

    fn preferred(&self, wanted: &str, ptype: PackType) -> Option<PackInfo> {
        if let Some(p) = self.find_pack(wanted) {
            if p.ptype == ptype {
                return Some(p);
            }
        }
        self.packs.iter().find(|p| p.ptype == ptype).cloned()
    }

    fn reload_keyboard_pack(&mut self) {
        let id = self.cfg.keyboard_pack.clone();
        if let Some(info) = self.preferred(&id, PackType::Keyboard) {
            match packs::load_pack(&info, self.cfg.boost, self.cfg.normalize) {
                Ok(pack) => {
                    self.kb_pack = Some(pack);
                    self.kb_id = info.id.clone();
                    self.cfg.keyboard_pack = info.id;
                }
                Err(e) => self.toast = Some((format!("Clavier : {e}"), 0.0, true)),
            }
        }
    }

    fn reload_mouse_pack(&mut self) {
        let id = self.cfg.mouse_pack.clone();
        if let Some(info) = self.preferred(&id, PackType::Mouse) {
            match packs::load_pack(&info, self.cfg.boost, self.cfg.normalize) {
                Ok(pack) => {
                    self.mouse_pack = Some(pack);
                    self.mouse_id = info.id.clone();
                    self.cfg.mouse_pack = info.id;
                }
                Err(e) => self.toast = Some((format!("Souris : {e}"), 0.0, true)),
            }
        }
    }

    fn reload_pad_pack(&mut self) {
        let id = self.cfg.pack.clone();
        if let Some(info) = self.preferred(&id, PackType::Keyboard) {
            match packs::load_pack(&info, self.cfg.boost, self.cfg.normalize) {
                Ok(pack) => {
                    self.pad_pack = Some(pack);
                    self.pad_id = info.id.clone();
                }
                Err(e) => self.toast = Some((format!("Manette : {e}"), 0.0, true)),
            }
        }
    }

    fn set_keyboard_pack(&mut self, ctx: &egui::Context, id: &str) {
        self.cfg.keyboard_pack = id.to_string();
        self.reload_keyboard_pack();
        self.save_soon(ctx);
    }

    fn set_mouse_pack(&mut self, ctx: &egui::Context, id: &str) {
        self.cfg.mouse_pack = id.to_string();
        self.reload_mouse_pack();
        self.save_soon(ctx);
    }

    fn set_pad_pack(&mut self, ctx: &egui::Context, id: &str) {
        self.cfg.pack = id.to_string();
        self.reload_pad_pack();
        self.save_soon(ctx);
    }

    fn refresh_packs(&mut self) {
        self.packs = packs::discover_packs(&self.sounds_dir, &self.custom_dir);
    }

    // ------------------------------------------------------------ audio / thème

    fn update_gains(&self) {
        let master = if self.cfg.muted { 0.0 } else { self.cfg.volume };
        self.engine.set_gains(master, self.cfg.keyboard_volume, self.cfg.mouse_volume, self.cfg.gamepad_volume);
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        let key = format!("{}|{}", self.cfg.theme, self.cfg.accent);
        if self.applied_theme.as_deref() == Some(key.as_str()) {
            return;
        }
        self.applied_theme = Some(key);
        let p = themes::resolve(&self.cfg.theme, &self.cfg.accent);
        self.pal = p;
        let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = p.bg();
        v.window_fill = p.panel();
        v.extreme_bg_color = p.card();
        v.override_text_color = Some(p.ink());
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.rule());
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.soft());
        v.widgets.inactive.bg_fill = p.card();
        v.widgets.inactive.weak_bg_fill = p.card();
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.rule());
        v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.ink());
        v.widgets.hovered.bg_fill = p.hover();
        v.widgets.hovered.weak_bg_fill = p.hover();
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.soft());
        v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.ink());
        v.widgets.active.bg_fill = p.selected();
        v.widgets.active.weak_bg_fill = p.selected();
        v.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.ink());
        v.selection.bg_fill = p.accent().linear_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0_f32, p.accent());
        v.hyperlink_color = p.accent();
        v.window_shadow = egui::epaint::Shadow::NONE;
        ctx.set_visuals(v);
    }

    fn apply_output(&mut self, ctx: &egui::Context, device: String) {
        let previous = self.engine.current_out.clone();
        match self.engine.set_output(&device) {
            Ok(actual) => {
                self.cfg.audio_device = actual.clone();
                self.selected_out = actual;
                self.update_gains();
                if self.engine.has_input() || !self.cfg.input_device.is_empty() {
                    let monitor = if audio::is_virtual_output(&self.cfg.audio_device) { Some("") } else { None };
                    let input = self.cfg.input_device.clone();
                    if !input.is_empty() {
                        if let Err(e) = self.engine.set_input(&input, monitor) {
                            self.set_toast(ctx, format!("Micro : {e}"), true);
                            self.cfg.input_device.clear();
                            self.selected_in.clear();
                        }
                    }
                }
                self.save_soon(ctx);
            }
            Err(e) => {
                let _ = self.engine.set_output(&previous);
                self.selected_out = previous;
                self.set_toast(ctx, format!("Sortie audio : {e}"), true);
            }
        }
    }

    fn apply_input(&mut self, ctx: &egui::Context, name: String) {
        if name.is_empty() {
            self.engine.stop_input();
            self.cfg.input_device.clear();
            self.selected_in.clear();
            self.save_soon(ctx);
            return;
        }
        let monitor = if audio::is_virtual_output(&self.cfg.audio_device) { Some("") } else { None };
        match self.engine.set_input(&name, monitor) {
            Ok(()) => {
                self.cfg.input_device = name.clone();
                self.selected_in = name;
                self.save_soon(ctx);
            }
            Err(e) => {
                self.set_toast(ctx, format!("Micro : {e}"), true);
                self.engine.stop_input();
                self.cfg.input_device.clear();
                self.selected_in.clear();
            }
        }
    }

    fn micro_action(&mut self, ctx: &egui::Context) {
        if audio::is_virtual_output(&self.cfg.audio_device) {
            let msg = self.tr(
                "Micro virtuel déjà actif : choisis « CABLE Output » comme micro dans Discord / ton jeu.",
                "Virtual mic already active: pick \"CABLE Output\" as the mic in Discord / your game.",
            );
            self.set_toast(ctx, msg, false);
            return;
        }
        if let Some(virtual_out) = audio::find_virtual_output(&self.engine.out_devices) {
            self.apply_output(ctx, virtual_out);
            return;
        }
        let _ = webbrowser::open("https://vb-audio.com/Cable/");
        let msg = self.tr(
            "Installe VB-Audio Virtual Cable, puis clique à nouveau ici.",
            "Install VB-Audio Virtual Cable, then click here again.",
        );
        self.set_toast(ctx, msg, false);
    }

    fn toggle_mute(&mut self, ctx: &egui::Context) {
        self.cfg.muted = !self.cfg.muted;
        self.update_gains();
        self.save_soon(ctx);
    }

    // ------------------------------------------------------------ ambiance

    fn ambient_clip(&mut self, key: &str) -> Option<Arc<Vec<f32>>> {
        if let Some(c) = self.ambient_clips.get(key) {
            return Some(c.clone());
        }
        let path = self.sounds_dir.join("ambient").join(format!("{key}.mp3"));
        if !path.is_file() {
            return None;
        }
        match packs::decode_file(&path) {
            Ok(data) => {
                let arc = Arc::new(data);
                self.ambient_clips.insert(key.to_string(), arc.clone());
                Some(arc)
            }
            Err(e) => {
                eprintln!("ambiance {key}: {e}");
                None
            }
        }
    }

    fn restore_ambient(&mut self) {
        let keys: Vec<String> = self.cfg.ambient.keys().cloned().collect();
        for key in keys {
            let vol = self.cfg.ambient.get(&key).copied().unwrap_or(0.5);
            if let Some(clip) = self.ambient_clip(&key) {
                self.engine.ambient_set(&key, clip, vol);
            } else {
                self.cfg.ambient.remove(&key);
            }
        }
    }

    fn toggle_ambient(&mut self, key: &str) {
        if self.cfg.ambient.contains_key(key) {
            self.cfg.ambient.remove(key);
            self.engine.ambient_remove(key);
        } else if let Some(clip) = self.ambient_clip(key) {
            self.cfg.ambient.insert(key.to_string(), 0.5);
            self.engine.ambient_set(key, clip, 0.5);
        }
    }

    fn set_ambient_vol(&mut self, key: &str, vol: f32) {
        self.cfg.ambient.insert(key.to_string(), vol);
        self.engine.ambient_set_gain(key, vol);
    }

    // ------------------------------------------------------------ entrées

    fn play_pack_key(&mut self, mouse: bool, key: &str, release: bool) {
        if self.cfg.muted {
            return;
        }
        let pitch = self.pitch();
        let monitor = self.engine.has_monitor();
        let picked: Option<Clip> = {
            let mut rng = self.rng;
            let pack = if mouse { self.mouse_pack.as_mut() } else { self.kb_pack.as_mut() };
            let res = match pack {
                Some(p) => p.clip_for_key(key, release, &mut |n| {
                    let mut x = rng;
                    x ^= x >> 12;
                    x ^= x << 25;
                    x ^= x >> 27;
                    rng = x;
                    ((x.wrapping_mul(0x2545F4914F6CDD1D)) >> 32) as usize % n.max(1)
                }),
                None => None,
            };
            self.rng = rng;
            res
        };
        let Some(clip) = picked else { return };
        let src = if mouse { GainSrc::Mouse } else { GainSrc::Keyboard };
        self.engine.play_clip(&clip, monitor, 1.0, src, pitch);
        if !release {
            let glyph = if mouse { "🖱" } else { "⌨" };
            let label = format!("{} · {}", vkeys::key_label(key), clip.label);
            self.push_feed(glyph, &label);
        }
    }

    fn play_group(&mut self, group: &str, release: bool, test: bool) {
        let pitch = self.pitch();
        let monitor = self.engine.has_monitor();
        let list: Option<Vec<Clip>> = {
            let Some(loaded) = &self.pad_pack else { return };
            let table = if release { &loaded.release } else { &loaded.press };
            table
                .get(group)
                .filter(|v| !v.is_empty())
                .or_else(|| if !release { loaded.press.get("keys") } else { None })
                .cloned()
        };
        let Some(list) = list else { return };
        let idx = self.rand(list.len());
        let clip = list[idx].clone();
        self.engine.play_clip(&clip, monitor, 1.0, GainSrc::Gamepad, pitch);
        if !release {
            let label = if test { format!("{} (test)", clip.label) } else { clip.label.clone() };
            self.push_feed("🎮", &label);
        }
    }

    fn fire_gamepad(&mut self, key: &str, release: bool) {
        if !self.cfg.gamepad_enabled || self.cfg.muted {
            return;
        }
        let group = {
            let bindings = self
                .pad_pack
                .as_ref()
                .and_then(|p| p.bindings.as_ref())
                .unwrap_or(&self.cfg.bindings);
            match bindings.get(key) {
                Some(g) if !g.is_empty() => g.clone(),
                _ => return,
            }
        };
        self.play_group(&group, release, false);
    }

    fn handle_inputs(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if let Some(hooks) = &self.hooks {
            let events = hooks.poll();
            for ev in events {
                match ev {
                    RawEvent::KeyDown(k) => {
                        self.lit_keys.insert(k.to_string(), now + 0.22);
                        if self.cfg.keyboard_enabled {
                            self.play_pack_key(false, k, false);
                        }
                    }
                    RawEvent::KeyUp(k) => {
                        if self.cfg.keyboard_enabled {
                            self.play_pack_key(false, k, true);
                        }
                    }
                    RawEvent::MouseDown(k) => {
                        if self.cfg.mouse_enabled {
                            self.play_pack_key(true, k, false);
                        }
                    }
                    RawEvent::MouseUp(k) => {
                        if self.cfg.mouse_enabled {
                            self.play_pack_key(true, k, true);
                        }
                    }
                    RawEvent::MuteHotkey => {
                        if self.cfg.hotkey_enabled {
                            self.toggle_mute(ctx);
                        }
                    }
                }
            }
        }
        let events: Vec<PadEvent> = match &mut self.pad {
            Some(pad) => pad.poll(),
            None => Vec::new(),
        };
        for ev in events {
            match ev {
                PadEvent::Press { key, .. } => self.fire_gamepad(key, false),
                PadEvent::Release { key } => self.fire_gamepad(key, true),
            }
        }
    }

    fn handle_timers(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        self.lit_keys.retain(|_, until| *until > now);
        if let Some(at) = self.save_at {
            if now >= at {
                self.save_at = None;
                self.cfg.save(&self.cfg_path);
            }
        }
        if let Some((_, until, _)) = &self.toast {
            if now >= *until && *until > 0.0 {
                self.toast = None;
            }
        }
        if !self.always_on_top_sent {
            self.always_on_top_sent = true;
            let level = if self.cfg.always_on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
        }
    }

    fn send_topmost(&self, ctx: &egui::Context) {
        let level = if self.cfg.always_on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
    }

    fn import_dialog(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Sound pack (ZIP)", &["zip", "mechpack"])
            .set_title(self.tr("Ajouter un pack de sons", "Add a sound pack"))
            .pick_file()
        else {
            return;
        };
        let ids: Vec<String> = self.packs.iter().map(|p| p.id.clone()).collect();
        match packs::import_mechpack(&path, &self.custom_dir, &ids) {
            Ok(id) => {
                self.refresh_packs();
                self.set_toast(ctx, format!("Pack importé : {id}"), false);
                self.save_soon(ctx);
            }
            Err(e) => self.set_toast(ctx, format!("Import : {e}"), true),
        }
    }

    fn delete_pack(&mut self, ctx: &egui::Context, id: &str) {
        let Some(info) = self.find_pack(id) else { return };
        if !info.custom {
            return;
        }
        let dir = info.dir.clone();
        if std::fs::remove_dir_all(&dir).is_ok() {
            self.cfg.starred.retain(|s| s != id);
            self.refresh_packs();
            if self.cfg.keyboard_pack == id {
                self.cfg.keyboard_pack.clear();
                self.reload_keyboard_pack();
            }
            if self.cfg.mouse_pack == id {
                self.cfg.mouse_pack.clear();
                self.reload_mouse_pack();
            }
            if self.cfg.pack == id {
                self.cfg.pack.clear();
                self.reload_pad_pack();
            }
            self.set_toast(ctx, format!("{} supprimé", id), false);
            self.save_soon(ctx);
        }
    }

    fn preview_pack(&mut self, id: &str) {
        let Some(info) = self.find_pack(id) else { return };
        let Ok(pack) = packs::load_pack(&info, self.cfg.boost, self.cfg.normalize) else { return };
        let monitor = self.engine.has_monitor();
        let clip = if info.ptype == PackType::Mouse {
            pack.key_press.get("MouseLeft").cloned().or_else(|| pack.press.get("mouse").and_then(|v| v.first().cloned()))
        } else {
            ["KeyA", "KeyC", "KeyM", "KeyF", "KeyJ", "KeyL", "Space"]
                .iter()
                .find_map(|k| pack.key_press.get(*k).cloned())
                .or_else(|| pack.press.get("keys").and_then(|v| v.first().cloned()))
        };
        if let Some(clip) = clip {
            let src = if info.ptype == PackType::Mouse { GainSrc::Mouse } else { GainSrc::Keyboard };
            self.engine.play_clip(&clip, monitor, 1.0, src, 1.0);
            self.push_feed("♪", &format!("{} · {}", info.name, clip.label));
        }
    }

    fn open_custom_folder(&self) {
        let _ = std::process::Command::new("explorer").arg(&self.custom_dir).spawn();
    }

    fn set_start_at_login(&mut self, ctx: &egui::Context, enable: bool) {
        let exe = std::env::current_exe().unwrap_or_default();
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        let status = if enable {
            std::process::Command::new("reg")
                .args(["add", key, "/v", "ControllVibes", "/t", "REG_SZ", "/d", &format!("\"{}\"", exe.display()), "/f"])
                .output()
        } else {
            std::process::Command::new("reg").args(["delete", key, "/v", "ControllVibes", "/f"]).output()
        };
        if status.map(|o| o.status.success()).unwrap_or(false) {
            self.cfg.start_at_login = enable;
            self.save_soon(ctx);
        } else {
            self.set_toast(ctx, self.tr("Impossible de modifier le démarrage automatique", "Could not change startup setting"), true);
        }
    }

    // ============================================================ UI (format 444 x 960)

    fn volume_slider(&self, ui: &mut egui::Ui, value: &mut f32, width: f32) -> bool {
        let p = self.pal;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::click_and_drag());
        let mut changed = false;
        if resp.dragged() || resp.clicked() || resp.drag_started() {
            if let Some(pos) = ui.ctx().input(|i| i.pointer.interact_pos()) {
                let t = ((pos.x - rect.left() - 8.0) / (rect.width() - 16.0)).clamp(0.0, 1.0);
                let v = (t * 1000.0).round() / 1000.0;
                if (v - *value).abs() > 0.0005 {
                    *value = v;
                    changed = true;
                }
            }
        }
        let painter = ui.painter();
        let cy = rect.center().y;
        let x0 = rect.left() + 8.0;
        let x1 = rect.right() - 8.0;
        painter.line_segment([egui::pos2(x0, cy), egui::pos2(x1, cy)], Stroke::new(3.0_f32, p.rule()));
        let xt = x0 + (x1 - x0) * value.clamp(0.0, 1.0);
        painter.line_segment([egui::pos2(x0, cy), egui::pos2(xt, cy)], Stroke::new(3.0_f32, p.accent()));
        painter.circle_filled(egui::pos2(xt, cy), 6.5, p.accent());
        painter.circle_stroke(egui::pos2(xt, cy), 6.5, Stroke::new(2.0_f32, p.bg()));
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        changed
    }

    fn paint_icon(&self, painter: &egui::Painter, info: &PackInfo, rect: Rect) {
        if let Some(tex) = self.textures.get(&info.id) {
            painter.image(tex.id(), rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        } else {
            let p = self.pal;
            painter.rect_filled(rect, 6.0, p.accent());
            let words: Vec<&str> = info.name.split_whitespace().collect();
            let mono: String = words.iter().take(2).filter_map(|w| w.chars().next()).collect::<String>().to_uppercase();
            painter.text(rect.center(), Align2::CENTER_CENTER, mono, FontId::proportional(rect.height() * 0.36), p.cream());
        }
    }

    fn icon_canvas(&self, ui: &mut egui::Ui, info: &PackInfo, size: f32) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(size, size), Sense::hover());
        self.paint_icon(ui.painter(), info, rect);
    }

    fn section(&self, ui: &mut egui::Ui, text: &str) {
        let p = self.pal;
        ui.add_space(7.0);
        ui.label(RichText::new(text.to_uppercase()).size(10.0).strong().color(p.accent()));
        ui.add_space(2.0);
    }

    fn disabled_link(&self, ui: &mut egui::Ui, text: &str, url: &str) {
        let p = self.pal;
        let b = egui::Button::new(RichText::new(text).size(12.0).color(p.accent())).frame(false);
        if ui.add(b).on_hover_cursor(CursorIcon::PointingHand).clicked() {
            let _ = webbrowser::open(url);
        }
    }

    fn combo(&self, ui: &mut egui::Ui, id: &str, current: &str, options: &[String], width: f32) -> Option<String> {
        let p = self.pal;
        let mut chosen = None;
        egui::ComboBox::from_id_salt(id)
            .selected_text(RichText::new(current).size(12.5).color(p.ink()))
            .width(width)
            .show_ui(ui, |ui| {
                for opt in options {
                    if ui.selectable_label(opt == current, RichText::new(opt).size(12.5)).clicked() {
                        chosen = Some(opt.clone());
                    }
                }
            });
        chosen
    }

    fn top_brand(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        ui.horizontal(|ui| {
            if let Some(tex) = &self.brand_tex {
                ui.add(egui::Image::new(tex).fit_to_exact_size(Vec2::new(24.0, 24.0)));
            }
            ui.label(RichText::new("Controll").size(17.0).strong().color(p.ink()));
            ui.add_space(-4.0);
            ui.label(RichText::new("Vibes").size(17.0).strong().color(p.accent()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (txt, col, fill) = if self.cfg.muted {
                    ("🔇", p.cream(), p.accent())
                } else {
                    ("🔊", p.ink(), p.card())
                };
                let b = egui::Button::new(RichText::new(txt).size(13.0).color(col)).fill(fill).stroke(Stroke::new(1.0_f32, p.rule()));
                if ui.add(b).on_hover_text(self.tr("Couper / réactiver les sons (Ctrl+Alt+M)", "Mute / unmute sounds (Ctrl+Alt+M)")).clicked() {
                    self.toggle_mute(ctx);
                }
            });
        });
        ui.add_space(3.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(r, 0.0, p.rule());
        ui.add_space(8.0);
    }

    fn page_title(&mut self, ui: &mut egui::Ui, title: &str, subtitle: &str) {
        let p = self.pal;
        ui.label(RichText::new(title).size(22.0).strong().color(p.ink()));
        ui.label(RichText::new(subtitle).size(11.5).color(p.soft()));
        ui.add_space(6.0);
    }

    // ------------------------------------------------------------ Accueil

    fn ui_pack_block(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, mouse: bool) {
        let p = self.pal;
        let id = if mouse { self.mouse_id.clone() } else { self.kb_id.clone() };
        let Some(info) = self.find_pack(&id) else { return };
        ui.horizontal(|ui| {
            self.icon_canvas(ui, &info, 40.0);
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.add(egui::Label::new(RichText::new(&info.name).size(14.5).strong().color(p.ink())).truncate());
                let sub = if mouse {
                    format!("{} · {} sons", info.author, info.sounds)
                } else {
                    format!("{} · {} touches · {} sons", info.author, info.keys, info.sounds)
                };
                ui.add(egui::Label::new(RichText::new(sub).size(10.5).color(p.soft())).truncate());
            });
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.tr("Volume", "Volume")).size(11.5).color(p.soft()));
            let cur = if mouse { self.cfg.mouse_volume } else { self.cfg.keyboard_volume };
            let mut v = cur;
            if self.volume_slider(ui, &mut v, 210.0) {
                if mouse {
                    self.cfg.mouse_volume = v;
                } else {
                    self.cfg.keyboard_volume = v;
                }
                self.update_gains();
                self.save_soon(ctx);
            }
            ui.label(RichText::new(format!("{:>3}%", (cur * 100.0).round() as i32)).size(12.0).color(p.ink()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let b = egui::Button::new(RichText::new(format!("▶ {}", self.tr("Écouter", "Preview"))).size(11.5).color(p.ink()))
                    .fill(p.card())
                    .stroke(Stroke::new(1.0_f32, p.rule()));
                if ui.add(b).clicked() {
                    if mouse {
                        if self.mouse_pack.as_ref().map(|pk| pk.key_press.contains_key("MouseLeft")).unwrap_or(false) {
                            self.play_pack_key(true, "MouseLeft", false);
                        } else {
                            self.play_group("mouse", false, true);
                        }
                    } else {
                        let keys = ["KeyA", "KeyS", "KeyD", "KeyF", "KeyJ", "KeyK", "KeyL", "Space"];
                        let k = keys[self.rand(keys.len())];
                        if self.kb_pack.as_ref().map(|pk| pk.key_press.is_empty()).unwrap_or(true) {
                            self.play_group("keys", false, true);
                        } else {
                            self.play_pack_key(false, k, false);
                            if let Some(info) = self.find_pack(&self.kb_id) {
                                let _ = info;
                            }
                            if let Some(clip) = self.kb_pack.as_ref().and_then(|pk| pk.key_press.get(k)) {
                                let label = format!("{} · {}", vkeys::key_label(k), clip.label);
                                let _ = label;
                            }
                        }
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.tr("Pack", "Pack")).size(11.5).color(p.soft()));
            let mut starred: Vec<PackInfo> = self
                .packs
                .iter()
                .filter(|pk| pk.ptype == if mouse { PackType::Mouse } else { PackType::Keyboard } && self.cfg.is_starred(&pk.id))
                .cloned()
                .collect();
            if starred.is_empty() {
                starred = self
                    .packs
                    .iter()
                    .filter(|pk| pk.ptype == if mouse { PackType::Mouse } else { PackType::Keyboard })
                    .cloned()
                    .collect();
            }
            let options: Vec<String> = starred.iter().map(|pk| pk.name.clone()).collect();
            let cur_name = self.find_pack(&id).map(|i| i.name).unwrap_or_default();
            if !options.is_empty() {
                if let Some(choice) = self.combo(ui, if mouse { "home_mouse_pack" } else { "home_kb_pack" }, &cur_name, &options, 240.0) {
                    if let Some(pk) = starred.iter().find(|pk| pk.name == choice) {
                        let pid = pk.id.clone();
                        if mouse {
                            self.set_mouse_pack(ctx, &pid);
                        } else {
                            self.set_keyboard_pack(ctx, &pid);
                        }
                    }
                }
            }
            ui.label(RichText::new(if starred.len() > 1 { "★" } else { "" }).size(11.0).color(p.gold()));
        });
    }

    fn ui_pad_block(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        let id = self.pad_id.clone();
        if let Some(info) = self.find_pack(&id) {
            ui.horizontal(|ui| {
                self.icon_canvas(ui, &info, 40.0);
                ui.add_space(2.0);
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(RichText::new(&info.name).size(14.5).strong().color(p.ink())).truncate());
                    let sub = format!("{} · {} touches · {} sons", info.author, info.keys, info.sounds);
                    ui.add(egui::Label::new(RichText::new(sub).size(10.5).color(p.soft())).truncate());
                });
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.tr("Volume", "Volume")).size(11.5).color(p.soft()));
                let cur = self.cfg.gamepad_volume;
                let mut v = cur;
                if self.volume_slider(ui, &mut v, 180.0) {
                    self.cfg.gamepad_volume = v;
                    self.update_gains();
                    self.save_soon(ctx);
                }
                ui.label(RichText::new(format!("{:>3}%", (cur * 100.0).round() as i32)).size(12.0).color(p.ink()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let b = egui::Button::new(RichText::new(format!("▶ {}", self.tr("Écouter", "Preview"))).size(11.5).color(p.ink()))
                        .fill(p.card())
                        .stroke(Stroke::new(1.0_f32, p.rule()));
                    if ui.add(b).clicked() {
                        self.play_group("keys", false, true);
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.tr("Pack", "Pack")).size(11.5).color(p.soft()));
                let mut starred: Vec<PackInfo> = self
                    .packs
                    .iter()
                    .filter(|pk| pk.ptype == PackType::Keyboard && self.cfg.is_starred(&pk.id))
                    .cloned()
                    .collect();
                if starred.is_empty() {
                    starred = self.packs.iter().filter(|pk| pk.ptype == PackType::Keyboard).cloned().collect();
                }
                let options: Vec<String> = starred.iter().map(|pk| pk.name.clone()).collect();
                let cur_name = info.name.clone();
                if let Some(choice) = self.combo(ui, "home_pad_pack", &cur_name, &options, 230.0) {
                    if let Some(pk) = starred.iter().find(|pk| pk.name == choice) {
                        let pid = pk.id.clone();
                        self.set_pad_pack(ctx, &pid);
                    }
                }
                let mut gp = self.cfg.gamepad_enabled;
                if ui.checkbox(&mut gp, RichText::new(self.tr("actif", "on")).size(10.5)).changed() {
                    self.cfg.gamepad_enabled = gp;
                    self.save_soon(ctx);
                }
            });
        } else {
            ui.label(RichText::new(self.tr("Aucun pack clavier disponible pour la manette.", "No keyboard pack available for the controller.")).size(12.0).color(p.soft()));
        }
        ui.horizontal(|ui| {
            let status = match self.pad.as_ref().and_then(|pd| pd.pad_name.as_ref()) {
                Some(n) => (format!("🎮  {n}"), p.moss()),
                None => (self.tr("🎮  manette en attente — branche-la en USB ou Bluetooth", "🎮  controller idle — connect it over USB or Bluetooth").to_string(), p.soft()),
            };
            ui.add(egui::Label::new(RichText::new(status.0).size(11.0).color(status.1)).truncate());
        });
    }

    fn draw_keyboard(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        let now = ctx.input(|i| i.time);
        let width = ui.available_width();
        let rows: [&[(&str, &str)]; 4] = [
            &[("KeyQ", "Q"), ("KeyW", "W"), ("KeyE", "E"), ("KeyR", "R"), ("KeyT", "T"), ("KeyY", "Y"), ("KeyU", "U"), ("KeyI", "I"), ("KeyO", "O"), ("KeyP", "P")],
            &[("KeyA", "A"), ("KeyS", "S"), ("KeyD", "D"), ("KeyF", "F"), ("KeyG", "G"), ("KeyH", "H"), ("KeyJ", "J"), ("KeyK", "K"), ("KeyL", "L")],
            &[("KeyZ", "Z"), ("KeyX", "X"), ("KeyC", "C"), ("KeyV", "V"), ("KeyB", "B"), ("KeyN", "N"), ("KeyM", "M")],
            &[("Space", "Espace")],
        ];
        let gap = 3.0;
        let key_h = 25.0;
        let total_h = 4.0 * key_h + 3.0 * gap;
        let (area, _) = ui.allocate_exact_size(Vec2::new(width, total_h), Sense::hover());
        let painter = ui.painter();
        let mut y = area.top();
        for (ri, row) in rows.iter().enumerate() {
            if ri == 3 {
                // rangée espace : barre large centrée
                let w = (width * 0.55).min(220.0);
                let x = area.left() + (width - w) / 2.0;
                let r = Rect::from_min_size(egui::pos2(x, y), Vec2::new(w, key_h));
                let lit = self.lit_keys.get("Space").map(|t| *t > now).unwrap_or(false);
                painter.rect_filled(r, 4.0, if lit { p.accent() } else { p.card() });
                painter.rect_stroke(r, 4.0, Stroke::new(1.0_f32, if lit { p.accent() } else { p.rule() }), egui::StrokeKind::Inside);
                painter.text(r.center(), Align2::CENTER_CENTER, row[0].1, FontId::proportional(10.5), if lit { p.cream() } else { p.soft() });
                break;
            }
            let n = row.len();
            let kw = (width - gap * (n as f32 - 1.0)) / n as f32;
            for (i, (name, label)) in row.iter().enumerate() {
                let x = area.left() + i as f32 * (kw + gap);
                let r = Rect::from_min_size(egui::pos2(x, y), Vec2::new(kw, key_h));
                let lit = self.lit_keys.get(*name).map(|t| *t > now).unwrap_or(false);
                painter.rect_filled(r, 4.0, if lit { p.accent() } else { p.card() });
                painter.rect_stroke(r, 4.0, Stroke::new(1.0_f32, if lit { p.accent() } else { p.rule() }), egui::StrokeKind::Inside);
                painter.text(r.center(), Align2::CENTER_CENTER, *label, FontId::proportional(11.0), if lit { p.cream() } else { p.ink() });
            }
            y += key_h + gap;
        }
    }

    fn page_home(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        self.top_brand(ui, ctx);
        egui::ScrollArea::vertical().id_salt("home_scroll").auto_shrink([false, false]).show(ui, |ui| {
            // volume principal
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.tr("Volume principal", "Master volume")).size(12.5).color(p.soft()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(format!("{:>3}%", (self.cfg.volume * 100.0).round() as i32)).size(12.5).strong().color(p.ink()));
                });
            });
            let mut v = self.cfg.volume;
            if self.volume_slider(ui, &mut v, ui.available_width()) {
                self.cfg.volume = v;
                self.update_gains();
                self.save_soon(ctx);
            }

            // clavier
            self.section(ui, &self.tr("Clavier", "Keyboard").to_string());
            self.ui_pack_block(ui, ctx, false);
            ui.add_space(6.0);
            self.draw_keyboard(ui, ctx);
            ui.horizontal(|ui| {
                let k1 = self.lit_keys.len();
                let _ = k1;
                ui.label(RichText::new(self.tr("Clavier visuel : les touches s'allument quand tu tapes.", "Live keyboard: keys light up as you type.")).size(10.5).color(p.soft()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut en = self.cfg.keyboard_enabled;
                    if ui.checkbox(&mut en, RichText::new(self.cfg.keyboard_enabled.then(|| self.tr("actif", "on")).unwrap_or(self.tr("coupé", "off"))).size(10.5)).changed() {
                        self.cfg.keyboard_enabled = en;
                        self.save_soon(ctx);
                    }
                });
            });

            // souris
            self.section(ui, &self.tr("Souris", "Mouse").to_string());
            self.ui_pack_block(ui, ctx, true);
            ui.horizontal(|ui| {
                let mut en = self.cfg.mouse_enabled;
                if ui.checkbox(&mut en, RichText::new(self.tr("Sons de la souris", "Mouse sounds")).size(12.0)).changed() {
                    self.cfg.mouse_enabled = en;
                    self.save_soon(ctx);
                }
            });
            // manette
            self.section(ui, &self.tr("Manette", "Controller").to_string());
            self.ui_pad_block(ui, ctx);

            // ambiance
            self.section(ui, &self.tr("Ambiance", "Mood").to_string());
            if self.cfg.ambient.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(self.tr("Aucune ambiance en cours.", "No ambience playing.")).size(12.0).color(p.soft()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let b = egui::Button::new(RichText::new(self.tr("Ouvrir Ambiance »", "Open Mood »")).size(11.5).color(p.accent())).frame(false);
                        if ui.add(b).clicked() {
                            self.page = Page::Mood;
                        }
                    });
                });
            } else {
                let mut keys: Vec<String> = self.cfg.ambient.keys().cloned().collect();
                keys.sort();
                ui.horizontal_wrapped(|ui| {
                    for key in &keys {
                        let label = AMBIENTS.iter().find(|a| a.0 == key).map(|a| if self.lang_en { a.2 } else { a.1 }).unwrap_or(key);
                        let b = egui::Button::new(RichText::new(format!("{}  {}", label, self.tr("· arrêter", "· stop"))).size(11.5).color(p.ink()))
                            .fill(p.card())
                            .stroke(Stroke::new(1.0_f32, p.rule()));
                        if ui.add(b).clicked() {
                            self.toggle_ambient(key);
                            self.save_soon(ctx);
                        }
                    }
                });
            }

            // derniers appuis
            self.section(ui, &self.tr("Derniers appuis", "Recent hits").to_string());
            if self.feed.is_empty() {
                ui.label(RichText::new(self.tr("Tape sur ton clavier, clique ou appuie sur la manette…", "Type on your keyboard, click or press the controller…")).size(12.0).color(p.soft()));
            } else {
                for item in &self.feed {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&item.time).monospace().size(10.5).color(p.soft()));
                        ui.label(RichText::new(&item.sym).size(12.0).color(p.ink()));
                        ui.add(egui::Label::new(RichText::new(&item.label).size(12.0).color(p.moss())).truncate());
                    });
                }
            }
            ui.add_space(12.0);
        });
    }

    // ------------------------------------------------------------ Packs de sons

    fn page_packs(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        self.top_brand(ui, ctx);
        self.page_title(
            ui,
            self.tr("Packs de sons", "Sound packs"),
            self.tr("Choisis ce que jouent ton clavier et ta souris. ★ = sur l'Accueil.", "Pick what your keyboard and mouse play. ★ = shown on Home."),
        );

        ui.horizontal(|ui| {
            for (pt, glyph, label) in [
                (PacksTab::Keyboard, "⌨", self.tr("Clavier", "Keyboard")),
                (PacksTab::Mouse, "🖱", self.tr("Souris", "Mouse")),
                (PacksTab::Controller, "🎮", self.tr("Manette", "Controller")),
            ] {
                let active = self.packs_tab == pt;
                let fill = if active { p.accent() } else { p.card() };
                let col = if active { p.cream() } else { p.ink() };
                let b = egui::Button::new(RichText::new(format!("{glyph} {label}")).size(12.5).color(col)).fill(fill).stroke(Stroke::new(1.0_f32, p.rule()));
                if ui.add(b).clicked() && !active {
                    self.packs_tab = pt;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let want = match self.packs_tab {
                    PacksTab::Mouse => PackType::Mouse,
                    _ => PackType::Keyboard,
                };
                let n = self.packs.iter().filter(|pk| pk.ptype == want).count();
                ui.label(RichText::new(format!("{n}")).size(11.5).color(p.soft()));
            });
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            let add = egui::Button::new(RichText::new(format!("＋ {}", self.tr("Ajouter un ZIP", "Add a ZIP"))).size(12.0).color(p.cream())).fill(p.accent()).stroke(Stroke::NONE);
            if ui.add(add).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.import_dialog(ctx);
            }
            let folder = egui::Button::new(RichText::new(self.tr("Dossier des packs", "Packs folder")).size(12.0).color(p.ink())).fill(p.card()).stroke(Stroke::new(1.0_f32, p.rule()));
            if ui.add(folder).clicked() {
                self.open_custom_folder();
            }
            let lib = egui::Button::new(RichText::new(self.tr("mechvibes.com ↗", "mechvibes.com ↗")).size(12.0).color(p.ink())).fill(p.card()).stroke(Stroke::new(1.0_f32, p.rule()));
            if ui.add(lib).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                let _ = webbrowser::open(LIBRARY_URL);
            }
        });
        ui.add_space(4.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(r, 0.0, p.rule());

        let tab = self.packs_tab;
        let want_type = match tab {
            PacksTab::Mouse => PackType::Mouse,
            _ => PackType::Keyboard,
        };
        let packs: Vec<PackInfo> = self.packs.iter().filter(|pk| pk.ptype == want_type).cloned().collect();
        let active_id = match tab {
            PacksTab::Mouse => self.mouse_id.clone(),
            PacksTab::Controller => self.pad_id.clone(),
            PacksTab::Keyboard => self.kb_id.clone(),
        };
        enum Act {
            None,
            Use(String),
            Preview(String),
            Star(String),
            Delete(String),
        }
        let mut act = Act::None;

        egui::ScrollArea::vertical().id_salt("packs_scroll").auto_shrink([false, false]).show(ui, |ui| {
            for info in &packs {
                let is_active = info.id == active_id;
                let is_star = self.cfg.is_starred(&info.id);
                ui.horizontal(|ui| {
                    self.icon_canvas(ui, info, 38.0);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            let col = if is_active { p.accent() } else { p.ink() };
                            ui.add(egui::Label::new(RichText::new(&info.name).size(13.5).strong().color(col)).truncate());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let star_txt = if is_star { "★" } else { "☆" };
                                let star_col = if is_star { p.gold() } else { p.soft() };
                                let b = egui::Button::new(RichText::new(star_txt).size(15.0).color(star_col)).frame(false);
                                if ui.add(b).on_hover_text(self.tr("Épingler sur l'Accueil", "Show on Home")).clicked() {
                                    act = Act::Star(info.id.clone());
                                }
                            });
                        });
                        let badge = if info.custom { format!(" · {}", self.tr("perso", "custom")) } else { String::new() };
                        let sub = if info.ptype == PackType::Mouse {
                            format!("{} · {} sons{}", info.author, info.sounds, badge)
                        } else {
                            format!("{} · {} touches · {} sons{}", info.author, info.keys, info.sounds, badge)
                        };
                        ui.add(egui::Label::new(RichText::new(sub).size(10.5).color(p.soft())).truncate());
                    });
                });
                ui.horizontal(|ui| {
                    ui.add_space(40.0);
                    let use_label = if is_active { self.tr("✓ Actif", "✓ Active") } else { self.tr("Utiliser", "Use") };
                    let use_fill = if is_active { p.moss() } else { p.card() };
                    let use_col = if is_active { p.cream() } else { p.ink() };
                    let use_btn = egui::Button::new(RichText::new(use_label).size(11.5).strong().color(use_col)).fill(use_fill).stroke(Stroke::new(1.0_f32, p.rule()));
                    if ui.add_enabled(!is_active, use_btn).clicked() {
                        act = Act::Use(info.id.clone());
                    }
                    let prev = egui::Button::new(RichText::new(format!("▶ {}", self.tr("Écouter", "Preview"))).size(11.5).color(p.ink())).fill(p.card()).stroke(Stroke::new(1.0_f32, p.rule()));
                    if ui.add(prev).clicked() {
                        act = Act::Preview(info.id.clone());
                    }
                    if info.custom {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let del = egui::Button::new(RichText::new("✕").size(12.0).color(p.soft())).frame(false);
                            if ui.add(del).on_hover_text(self.tr("Supprimer ce pack", "Delete this pack")).clicked() {
                                act = Act::Delete(info.id.clone());
                            }
                        });
                    }
                });
                ui.add_space(3.0);
                let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(r, 0.0, p.rule());
                ui.add_space(4.0);
            }
            if packs.is_empty() {
                ui.add_space(16.0);
                ui.label(RichText::new(self.tr("Aucun pack dans cet onglet.", "No packs in this tab.")).size(12.5).color(p.soft()));
            }
            ui.add_space(14.0);
        });

        match act {
            Act::None => {}
            Act::Use(id) => match tab {
                PacksTab::Mouse => self.set_mouse_pack(ctx, &id),
                PacksTab::Controller => self.set_pad_pack(ctx, &id),
                PacksTab::Keyboard => self.set_keyboard_pack(ctx, &id),
            },
            Act::Preview(id) => self.preview_pack(&id),
            Act::Star(id) => {
                self.cfg.toggle_star(&id);
                self.save_soon(ctx);
            }
            Act::Delete(id) => self.delete_pack(ctx, &id),
        }
    }

    // ------------------------------------------------------------ Ambiance

    fn page_mood(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        self.top_brand(ui, ctx);
        self.page_title(
            ui,
            self.tr("Ambiance", "Mood"),
            self.tr("Des sons d'ambiance qui se mélangent à tes clics.", "Ambient sounds mixed with your clicks."),
        );
        egui::ScrollArea::vertical().id_salt("mood_scroll").auto_shrink([false, false]).show(ui, |ui| {
            for (idx, (key, fr, en, glyph)) in AMBIENTS.iter().enumerate() {
                let playing = self.cfg.ambient.contains_key(*key);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::hover());
                if playing {
                    ui.painter().rect_filled(rect, 4.0, p.selected());
                }
                ui.painter().text(egui::pos2(rect.left() + 8.0, rect.center().y), Align2::LEFT_CENTER, *glyph, FontId::proportional(15.0), p.ink());
                ui.painter().text(egui::pos2(rect.left() + 32.0, rect.center().y), Align2::LEFT_CENTER, if self.lang_en { *en } else { *fr }, FontId::proportional(12.5), p.ink());
                let ctrl = Rect::from_min_size(egui::pos2(rect.right() - 196.0, rect.top() + 10.0), Vec2::new(190.0, 28.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(ctrl), |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if playing {
                            let stop = egui::Button::new(RichText::new("■").size(12.0).color(p.cream())).fill(p.accent()).stroke(Stroke::NONE);
                            if ui.add(stop).on_hover_text(self.tr("Arrêter", "Stop")).clicked() {
                                self.toggle_ambient(key);
                                self.save_soon(ctx);
                            }
                            let mut v = self.cfg.ambient.get(*key).copied().unwrap_or(0.5);
                            let vv = v;
                            if self.volume_slider(ui, &mut v, 110.0) {
                                self.set_ambient_vol(key, v);
                                self.save_soon(ctx);
                            }
                            ui.label(RichText::new(format!("{:>3}%", (vv * 100.0).round() as i32)).size(10.5).color(p.ink()));
                        } else {
                            let play = egui::Button::new(RichText::new("▶").size(12.0).color(p.ink())).fill(p.card()).stroke(Stroke::new(1.0_f32, p.rule()));
                            if ui.add(play).on_hover_text(self.tr("Écouter", "Play")).clicked() {
                                self.toggle_ambient(key);
                                self.save_soon(ctx);
                            }
                        }
                    });
                });
                if idx + 1 < AMBIENTS.len() {
                    ui.painter().rect_filled(Rect::from_min_size(egui::pos2(rect.left() + 4.0, rect.bottom() - 1.0), Vec2::new(rect.width() - 8.0, 1.0)), 0.0, p.rule());
                }
                ui.add_space(1.0);
            }
            ui.add_space(10.0);
            ui.label(RichText::new(self.tr("Le volume principal (Accueil) s'applique aussi aux ambiances.", "Master volume (Home) also applies to ambience.")).size(11.0).color(p.soft()));
        });
    }

    // ------------------------------------------------------------ Personnaliser

    fn page_customize(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        self.top_brand(ui, ctx);
        self.page_title(
            ui,
            self.tr("Personnaliser", "Customize"),
            self.tr("Un thème, une couleur d'accent, et l'app est à toi.", "A theme, an accent colour, and the app is yours."),
        );
        egui::ScrollArea::vertical().id_salt("custom_scroll").auto_shrink([false, false]).show(ui, |ui| {
            self.section(ui, &self.tr("Thèmes", "Themes").to_string());
            let card_w = (ui.available_width() - 8.0) / 2.0;
            let themes_list: Vec<themes::Palette> = themes::THEMES.to_vec();
            let mut chosen_theme: Option<&'static str> = None;
            for chunk in themes_list.chunks(2) {
                ui.horizontal(|ui| {
                    for theme in chunk {
                        let active = self.cfg.theme == theme.id && self.cfg.accent.is_empty();
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, 92.0), Sense::click());
                        let painter = ui.painter();
                        painter.rect_filled(rect, 8.0, theme.card());
                        let border = if active { Stroke::new(2.5_f32, p.accent()) } else { Stroke::new(1.0_f32, p.rule()) };
                        painter.rect_stroke(rect, 8.0, border, egui::StrokeKind::Inside);
                        for (i, c) in theme.swatches().iter().enumerate() {
                            let cx = rect.left() + 18.0 + i as f32 * 20.0;
                            painter.circle_filled(egui::pos2(cx, rect.top() + 20.0), 7.0, *c);
                            painter.circle_stroke(egui::pos2(cx, rect.top() + 20.0), 7.0, Stroke::new(1.0_f32, theme.rule()));
                        }
                        painter.text(egui::pos2(rect.left() + 14.0, rect.top() + 40.0), Align2::LEFT_TOP, theme.name, FontId::proportional(13.5), theme.ink());
                        let sub = if active { self.tr("thème actif", "active theme") } else { self.tr("cliquer pour appliquer", "click to apply") };
                        painter.text(egui::pos2(rect.left() + 14.0, rect.top() + 62.0), Align2::LEFT_TOP, sub, FontId::proportional(10.0), theme.soft());
                        if resp.clicked() {
                            chosen_theme = Some(theme.id);
                        }
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        ui.add_space(0.0);
                    }
                });
                ui.add_space(0.0);
            }
            if let Some(id) = chosen_theme {
                self.cfg.theme = id.to_string();
                self.cfg.accent.clear();
                self.apply_theme(ctx);
                self.save_soon(ctx);
            }
            ui.add_space(6.0);
            self.section(ui, &self.tr("Couleur d'accent", "Accent colour").to_string());
            let mut chosen_accent: Option<String> = None;
            let mut reset_accent = false;
            ui.horizontal_wrapped(|ui| {
                for (_name, hex) in themes::ACCENTS {
                    let col = Color32::from_rgb(
                        u8::from_str_radix(&hex[1..3], 16).unwrap_or(0),
                        u8::from_str_radix(&hex[3..5], 16).unwrap_or(0),
                        u8::from_str_radix(&hex[5..7], 16).unwrap_or(0),
                    );
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(31.0, 31.0), Sense::click());
                    ui.painter().circle_filled(rect.center(), 12.5, col);
                    if self.cfg.accent.eq_ignore_ascii_case(hex) {
                        ui.painter().circle_stroke(rect.center(), 15.0, Stroke::new(2.0_f32, p.ink()));
                    }
                    if resp.clicked() {
                        chosen_accent = Some(hex.to_string());
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                }
                let reset = egui::Button::new(RichText::new(self.tr("Couleur du thème", "Theme colour")).size(11.5).color(p.ink())).fill(p.card()).stroke(Stroke::new(1.0_f32, p.rule()));
                if ui.add(reset).clicked() {
                    reset_accent = true;
                }
            });
            if let Some(hex) = chosen_accent {
                self.cfg.accent = hex;
                self.apply_theme(ctx);
                self.save_soon(ctx);
            }
            if reset_accent {
                self.cfg.accent.clear();
                self.apply_theme(ctx);
                self.save_soon(ctx);
            }
            ui.add_space(8.0);
            self.section(ui, &self.tr("Aperçu", "Preview").to_string());
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 78.0), Sense::hover());
            ui.painter().rect_filled(rect, 8.0, p.card());
            ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0_f32, p.rule()), egui::StrokeKind::Inside);
            ui.painter().rect_filled(Rect::from_min_size(rect.min + Vec2::new(13.0, 16.0), Vec2::new(4.0, 46.0)), 2.0, p.accent());
            ui.painter().text(egui::pos2(rect.left() + 28.0, rect.top() + 15.0), Align2::LEFT_TOP, self.tr("ControllVibes — à ta façon.", "ControllVibes — your way."), FontId::proportional(15.0), p.ink());
            ui.painter().text(egui::pos2(rect.left() + 28.0, rect.top() + 40.0), Align2::LEFT_TOP, self.tr("Appliqué et mémorisé aussitôt.", "Applied and saved instantly."), FontId::proportional(11.0), p.soft());
            ui.add_space(14.0);
        });
    }

    // ------------------------------------------------------------ Réglages

    fn page_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        self.top_brand(ui, ctx);
        self.page_title(
            ui,
            self.tr("Réglages", "Settings"),
            self.tr("Général, clavier & souris, son, à propos.", "General, keyboard & mouse, sound, about."),
        );
        egui::ScrollArea::vertical().id_salt("settings_scroll").auto_shrink([false, false]).show(ui, |ui| {
            // ---- GENERAL
            self.section(ui, &self.tr("Général", "General").to_string());
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.tr("Langue", "Language")).size(12.5).color(p.ink()));
                let opts = vec!["Français".to_string(), "English".to_string()];
                let cur = if self.lang_en { "English" } else { "Français" };
                if let Some(choice) = self.combo(ui, "set_lang", cur, &opts, 150.0) {
                    self.lang_en = choice == "English";
                    self.cfg.lang = if self.lang_en { "en".into() } else { "fr".into() };
                    self.save_soon(ctx);
                }
            });
            let mut login = self.cfg.start_at_login;
            if ui.checkbox(&mut login, RichText::new(self.tr("Démarrer avec Windows", "Start with Windows")).size(12.5)).changed() {
                self.set_start_at_login(ctx, login);
            }
            let mut top = self.cfg.always_on_top;
            if ui.checkbox(&mut top, RichText::new(self.tr("Rester au-dessus des fenêtres", "Always on top")).size(12.5)).changed() {
                self.cfg.always_on_top = top;
                self.send_topmost(ctx);
                self.save_soon(ctx);
            }

            // ---- CLAVIER & SOURIS
            self.section(ui, &self.tr("Clavier & souris", "Keyboard & mouse").to_string());
            let mut kb = self.cfg.keyboard_enabled;
            if ui.checkbox(&mut kb, RichText::new(self.tr("Sons du clavier (écoute globale)", "Keyboard sounds (global listening)")).size(12.5)).changed() {
                self.cfg.keyboard_enabled = kb;
                self.save_soon(ctx);
            }
            let mut ms = self.cfg.mouse_enabled;
            if ui.checkbox(&mut ms, RichText::new(self.tr("Sons de la souris (clics gauche / droit / molette)", "Mouse sounds (left / right / middle click)")).size(12.5)).changed() {
                self.cfg.mouse_enabled = ms;
                self.save_soon(ctx);
            }
            let mut gp = self.cfg.gamepad_enabled;
            if ui.checkbox(&mut gp, RichText::new(self.tr("Sons de la manette", "Controller sounds")).size(12.5)).changed() {
                self.cfg.gamepad_enabled = gp;
                self.save_soon(ctx);
            }
            let mut hk = self.cfg.hotkey_enabled;
            if ui.checkbox(&mut hk, RichText::new(self.tr("Raccourci Ctrl+Alt+M (couper / réactiver)", "Ctrl+Alt+M shortcut (mute / unmute)")).size(12.5)).changed() {
                self.cfg.hotkey_enabled = hk;
                self.save_soon(ctx);
            }
            let mut rp = self.cfg.random_pitch;
            if ui.checkbox(&mut rp, RichText::new(self.tr("Hauteur aléatoire (±7 % par son)", "Random pitch (±7% per sound)")).size(12.5)).changed() {
                self.cfg.random_pitch = rp;
                self.save_soon(ctx);
            }

            // ---- SON
            self.section(ui, &self.tr("Son", "Sound").to_string());
            ui.label(RichText::new(self.tr("Sortie audio", "Output device")).size(11.5).color(p.soft()));
            ui.horizontal(|ui| {
                let mut options: Vec<String> = vec![self.tr("Par défaut", "Default").to_string()];
                options.extend(self.engine.out_devices.iter().cloned());
                let cur_label = if self.selected_out.is_empty() { self.tr("Par défaut", "Default").to_string() } else { self.selected_out.clone() };
                if let Some(choice) = self.combo(ui, "set_out", &cur_label, &options, 245.0) {
                    let device = if choice == options[0] { String::new() } else { choice };
                    self.apply_output(ctx, device);
                }
                let rb = egui::Button::new(RichText::new(self.tr("Actualiser", "Refresh")).size(11.5).color(p.ink())).fill(p.card()).stroke(Stroke::new(1.0_f32, p.rule()));
                if ui.add(rb).clicked() {
                    self.engine.refresh_devices();
                }
            });
            ui.horizontal_wrapped(|ui| {
                let virtual_active = audio::is_virtual_output(&self.cfg.audio_device);
                let has_virtual = audio::find_virtual_output(&self.engine.out_devices).is_some();
                if virtual_active {
                    ui.label(RichText::new(self.tr("● Micro virtuel actif", "● Virtual mic active")).size(11.5).color(p.moss()));
                } else if has_virtual {
                    let b = egui::Button::new(RichText::new(self.tr("Envoyer dans le micro", "Send to mic")).size(11.5).color(p.cream())).fill(p.moss()).stroke(Stroke::NONE);
                    if ui.add(b).clicked() {
                        self.micro_action(ctx);
                    }
                } else {
                    let b = egui::Button::new(RichText::new(self.tr("Configurer le micro virtuel", "Set up virtual mic")).size(11.5).color(p.cream())).fill(p.accent()).stroke(Stroke::NONE);
                    if ui.add(b).clicked() {
                        self.micro_action(ctx);
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new(self.tr("Entrée audio (micro)", "Input device (mic)")).size(11.5).color(p.soft()));
            ui.horizontal(|ui| {
                let mut options: Vec<String> = vec![self.tr("Désactivée", "Disabled").to_string()];
                options.extend(self.engine.in_devices.iter().cloned());
                let cur_label = if self.selected_in.is_empty() { self.tr("Désactivée", "Disabled").to_string() } else { self.selected_in.clone() };
                if let Some(choice) = self.combo(ui, "set_in", &cur_label, &options, 300.0) {
                    let name = if choice == options[0] { String::new() } else { choice };
                    self.apply_input(ctx, name);
                }
            });
            ui.add_space(2.0);
            if self.engine.has_input() {
                ui.label(RichText::new(self.tr("● Micro ouvert — voix + sons mélangés", "● Mic open — voice + sounds mixed")).size(11.5).color(p.moss()));
            } else {
                ui.label(RichText::new(self.tr("Choisis un micro pour mélanger ta voix aux clics.", "Pick a mic to mix your voice with the clicks.")).size(11.5).color(p.soft()));
            }
            let hint = {
                let device = self.cfg.audio_device.clone();
                if audio::is_virtual_output(&device) && self.engine.has_input() {
                    self.tr(
                        "Micro virtuel actif : ta voix + les sons partent dans le câble. Choisis « CABLE Output » comme micro dans Discord/jeu ; tu entends les clics dans ton casque.",
                        "Virtual mic active: voice + sounds go into the cable. Pick \"CABLE Output\" as the mic in Discord/game; you hear clicks in your headphones.",
                    ).to_string()
                } else if audio::is_virtual_output(&device) {
                    self.tr("Micro virtuel actif : dans Discord/jeu, choisis « CABLE Output » comme micro.", "Virtual mic active: in Discord/game, pick \"CABLE Output\" as the mic.").to_string()
                } else if audio::find_virtual_output(&self.engine.out_devices).is_some() {
                    self.tr("Micro virtuel détecté : clique sur « Envoyer dans le micro », puis choisis ton micro en entrée.", "Virtual mic found: click \"Send to mic\", then pick your mic as input.").to_string()
                } else {
                    self.tr("Micro : installe VB-Audio Virtual Cable, puis clique sur « Configurer le micro virtuel ».", "Mic: install VB-Audio Virtual Cable, then click \"Set up virtual mic\".").to_string()
                }
            };
            ui.label(RichText::new(hint).size(10.5).color(p.soft()));

            // ---- A PROPOS
            self.section(ui, &self.tr("À propos", "About").to_string());
            ui.label(RichText::new(format!("ControllVibes v{APP_VERSION}")).size(12.5).strong().color(p.ink()));
            ui.label(RichText::new(self.tr("Réécrit en Rust (egui, cpal, SDL2) — clavier, souris, manette, ambiances et thèmes.", "Rewritten in Rust (egui, cpal, SDL2) — keyboard, mouse, controller, ambience and themes.")).size(11.0).color(p.soft()));
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                self.disabled_link(ui, self.tr("Site web ↗", "Website ↗"), SITE_URL);
                self.disabled_link(ui, "GitHub ↗", GITHUB_URL);
                let b = egui::Button::new(RichText::new(self.tr("Dossier config", "Config folder")).size(12.0).color(p.accent())).frame(false);
                if ui.add(b).clicked() {
                    if let Some(parent) = self.cfg_path.parent() {
                        let _ = std::process::Command::new("explorer").arg(parent).spawn();
                    }
                }
            });
            ui.add_space(2.0);
            ui.label(
                RichText::new(self.tr(
                    "Sons : packs Mechvibes (Cherry MX, Topre, EG, Classic), souris et ambiances Mechvibes + bibliothèque mechvibes.com. Projet indépendant.",
                    "Sounds: Mechvibes packs (Cherry MX, Topre, EG, Classic), Mechvibes mouse packs and ambience + mechvibes.com library. Independent project.",
                ))
                .size(10.5)
                .color(p.soft()),
            );
            ui.add_space(14.0);
        });
    }

    fn page_content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        match self.page {
            Page::Home => self.page_home(ui, ctx),
            Page::Packs => self.page_packs(ui, ctx),
            Page::Mood => self.page_mood(ui, ctx),
            Page::Customize => self.page_customize(ui, ctx),
            Page::Settings => self.page_settings(ui, ctx),
        }
    }

    fn ui_bottom_nav(&mut self, ctx: &egui::Context) {
        let p = self.pal;
        let items = [
            (Page::Home, "🏠", self.tr("Accueil", "Home")),
            (Page::Packs, "📦", self.tr("Packs", "Packs")),
            (Page::Mood, "☁", self.tr("Ambiance", "Mood")),
            (Page::Customize, "🎨", self.tr("Thème", "Theme")),
            (Page::Settings, "⚙", self.tr("Réglages", "Settings")),
        ];
        let mut chosen: Option<Page> = None;
        egui::TopBottomPanel::bottom("nav")
            .exact_height(56.0)
            .frame(egui::Frame::NONE.fill(p.panel()))
            .show(ctx, |ui| {
                let w = ui.available_width();
                let (line, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
                ui.painter().rect_filled(line, 0.0, p.rule());
                let cell = w / items.len() as f32;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    for (page, glyph, label) in items.iter() {
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(cell, 52.0), Sense::click());
                        let active = self.page == *page;
                        let col = if active { p.accent() } else { p.soft() };
                        if active {
                            ui.painter().rect_filled(
                                Rect::from_min_size(rect.min + Vec2::new(cell * 0.28, 0.0), Vec2::new(cell * 0.44, 2.5)),
                                1.0,
                                p.accent(),
                            );
                        }
                        ui.painter().text(egui::pos2(rect.center().x, rect.top() + 20.0), Align2::CENTER_CENTER, *glyph, FontId::proportional(15.0), col);
                        ui.painter().text(egui::pos2(rect.center().x, rect.top() + 39.0), Align2::CENTER_CENTER, *label, FontId::proportional(10.5), col);
                        if resp.clicked() {
                            chosen = Some(*page);
                        }
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                    }
                });
            });
        if let Some(page) = chosen {
            self.page = page;
        }
    }
}

fn load_window_icon() -> Option<Arc<egui::IconData>> {
    let img = image::load_from_memory(ICON_PNG).ok()?;
    let rgba = image::imageops::resize(&img.to_rgba8(), 64, 64, image::imageops::FilterType::Triangle);
    Some(Arc::new(egui::IconData { rgba: rgba.into_raw(), width: 64, height: 64 }))
}

fn print_devices() {
    let engine = AudioEngine::new();
    println!("Sorties audio :");
    for d in &engine.out_devices {
        println!("  - {d}");
    }
    println!("Entrées micro :");
    for d in &engine.in_devices {
        println!("  - {d}");
    }
    let cfg_path = config::config_path();
    let cfg = Config::load(&cfg_path);
    println!("config: {}", cfg_path.display());
    println!("  clavier={} souris={} manette={}", cfg.keyboard_pack, cfg.mouse_pack, cfg.pack);
    println!("  out={:?} in={:?}", cfg.audio_device, cfg.input_device);
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(16));
        self.handle_inputs(ctx);
        self.handle_timers(ctx);
        self.apply_theme(ctx);

        self.ui_bottom_nav(ctx);

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(self.pal.bg())).show(ctx, |ui| {
            ui.add_space(10.0);
            let avail = ui.available_size();
            let content = Rect::from_min_size(ui.cursor().min + Vec2::new(14.0, 0.0), Vec2::new((avail.x - 28.0).max(200.0), (avail.y - 4.0).max(100.0)));
            ui.scope_builder(egui::UiBuilder::new().max_rect(content).layout(Layout::top_down(Align::LEFT)), |ui| {
                ui.set_clip_rect(content.intersect(ui.clip_rect()));
                self.page_content(ui, ctx);
                if let Some((msg, _, error)) = &self.toast {
                    let p = self.pal;
                    let col = if *error { p.accent() } else { p.moss() };
                    let r = Rect::from_min_size(egui::pos2(content.left(), content.bottom() - 14.0), Vec2::new(content.width(), 14.0));
                    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, msg, FontId::proportional(11.0), col);
                }
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    std::env::set_var("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
    if std::env::args().any(|a| a == "--devices") {
        print_devices();
        return Ok(());
    }
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([444.0, 960.0])
            .with_min_inner_size([420.0, 720.0])
            .with_title("ControllVibes"),
        ..Default::default()
    };
    if let Some(icon) = load_window_icon() {
        options.viewport = options.viewport.with_icon(icon);
    }
    eframe::run_native("ControllVibes", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
