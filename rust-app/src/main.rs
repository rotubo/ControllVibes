#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod config;
mod packs;
mod pad;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eframe::egui;
use egui::{Align, Align2, Color32, CursorIcon, FontId, Layout, Rect, RichText, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use include_dir::{include_dir, Dir};

use audio::AudioEngine;
use config::Config;
use pad::{PadEvent, PadState};
use packs::{Clip, LoadedPack, PackInfo, PackKind};

static SOUNDS_EMBED: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../sounds");
static ICONS_EMBED: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../assets/pack_icons");
static ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");

const BG: Color32 = Color32::from_rgb(0xf4, 0xef, 0xe6);
const CARD: Color32 = Color32::from_rgb(0xfb, 0xf7, 0xef);
const INK: Color32 = Color32::from_rgb(0x2a, 0x26, 0x22);
const SOFT: Color32 = Color32::from_rgb(0x7a, 0x70, 0x66);
const RULE: Color32 = Color32::from_rgb(0xdd, 0xd3, 0xc0);
const ACCENT: Color32 = Color32::from_rgb(0xb0, 0x53, 0x2c);
const ACCENT_DARK: Color32 = Color32::from_rgb(0x8e, 0x3f, 0x1e);
const MOSS: Color32 = Color32::from_rgb(0x5c, 0x6b, 0x3a);
const GOLD: Color32 = Color32::from_rgb(0xb0, 0x86, 0x40);
const CREAM: Color32 = Color32::from_rgb(0xff, 0xf7, 0xec);
const SELECTED: Color32 = Color32::from_rgb(0xea, 0xdc, 0xc4);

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
    let runtime = exe_dir.join("runtime").join("sounds_v1");
    if runtime.join(".ok").is_file() {
        return runtime;
    }
    if extract_dir(&SOUNDS_EMBED, &runtime).is_ok() {
        let _ = std::fs::write(runtime.join(".ok"), b"1");
        return runtime;
    }
    let fallback = config::appdata_dir().join("runtime").join("sounds_v1");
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
    human: String,
    label: String,
}

struct App {
    cfg: Config,
    cfg_path: PathBuf,
    custom_dir: PathBuf,
    icon_bytes: HashMap<String, Vec<u8>>,
    textures: HashMap<String, TextureHandle>,
    packs: Vec<PackInfo>,
    loaded: Option<LoadedPack>,
    loaded_id: String,
    engine: AudioEngine,
    pad: Option<PadState>,
    feed: VecDeque<FeedItem>,
    save_at: Option<f64>,
    toast: Option<(String, f64, bool)>,
    test_queue: VecDeque<(f64, String, bool)>,
    rng: u64,
    selected_out: String,
    selected_in: String,
    window_icon_sent: bool,
    always_on_top: bool,
    pending_human: Option<String>,
    pending_sym: Option<String>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg_path = config::config_path();
        let cfg = Config::load(&cfg_path);
        let custom_dir = resolve_custom_dir();
        let sounds_dir = ensure_sounds();
        let packs = packs::discover_packs(&sounds_dir, &custom_dir);
        let icon_bytes = load_icons();

        // style minimaliste
        let mut visuals = egui::Visuals::light();
        visuals.panel_fill = BG;
        visuals.window_fill = CARD;
        visuals.extreme_bg_color = Color32::from_rgb(0xe9, 0xe1, 0xd2);
        visuals.override_text_color = Some(INK);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, RULE);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(0xf7, 0xf2, 0xe8);
        visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(0xf7, 0xf2, 0xe8);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, RULE);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(0xef, 0xe6, 0xd6);
        visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0xef, 0xe6, 0xd6);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0xbf, 0xb3, 0x9d));
        visuals.widgets.active.bg_fill = Color32::from_rgb(0xe6, 0xd9, 0xc4);
        visuals.widgets.active.weak_bg_fill = Color32::from_rgb(0xe6, 0xd9, 0xc4);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, INK);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, INK);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, INK);
        visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0xb0, 0x53, 0x2c, 40);
        visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
        visuals.window_shadow = egui::epaint::Shadow::NONE;
        cc.egui_ctx.set_visuals(visuals);

        let mut style = (*cc.egui_ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(14.0, 7.0);
        style.spacing.interact_size.y = 26.0;
        use egui::{FontFamily, TextStyle};
        style.text_styles = [
            (TextStyle::Heading, FontId::new(26.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(11.5, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(11.5, FontFamily::Monospace)),
        ]
        .into();
        cc.egui_ctx.set_style(style);

        // textures des icônes
        let mut textures: HashMap<String, TextureHandle> = HashMap::new();
        for (id, bytes) in &icon_bytes {
            if let Ok(img) = image::load_from_memory(bytes) {
                let small = image::imageops::resize(&img.to_rgba8(), 64, 64, image::imageops::FilterType::Triangle);
                let color = egui::ColorImage::from_rgba_unmultiplied([64, 64], small.as_raw());
                let tex = cc.egui_ctx.load_texture(format!("icon_{id}"), color, TextureOptions::LINEAR);
                textures.insert(id.clone(), tex);
            }
        }

        let mut engine = AudioEngine::new();
        let actual_out = engine.set_output(&cfg.audio_device).unwrap_or_else(|e| {
            eprintln!("sortie audio: {e}");
            String::new()
        });
        engine.set_volume(cfg.volume);
        let mut cfg = cfg;
        let mut toast: Option<(String, f64, bool)> = None;
        if !actual_out.is_empty() {
            cfg.audio_device = actual_out;
        }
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

        let seed = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0x9E3779B97F4A7C15);
        let mut app = Self {
            cfg,
            cfg_path,
            custom_dir,
            icon_bytes,
            textures,
            packs,
            loaded: None,
            loaded_id: String::new(),
            engine,
            pad,
            feed: VecDeque::new(),
            save_at: None,
            toast,
            test_queue: VecDeque::new(),
            rng: seed | 1,
            selected_out: String::new(),
            selected_in,
            window_icon_sent: false,
            always_on_top: false,
            pending_human: None,
            pending_sym: None,
        };
        app.selected_out = app.engine.current_out.clone();
        let wanted = app.cfg.pack.clone();
        if app.packs.iter().any(|p| p.id == wanted) {
            app.load_pack(&wanted);
        } else if let Some(first) = app.packs.first().map(|p| p.id.clone()) {
            app.load_pack(&first);
        }
        app
    }

    fn rand(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        ((x.wrapping_mul(0x2545F4914F6CDD1D)) >> 32) as usize % bound
    }

    fn now_string() -> String {
        // HH:MM:SS UTC+1 approximé via heure locale du système
        let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let h = (secs / 3600) % 24;
        let m = (secs / 60) % 60;
        let s = secs % 60;
        format!("{h:02}:{m:02}:{s:02}")
    }

    fn save_soon(&mut self, ctx: &egui::Context) {
        self.save_at = Some(ctx.input(|i| i.time) + 0.3);
    }

    fn set_toast(&mut self, ctx: &egui::Context, msg: impl Into<String>, error: bool) {
        self.toast = Some((msg.into(), ctx.input(|i| i.time) + 4.0, error));
    }

    fn load_pack(&mut self, id: &str) {
        let Some(info) = self.packs.iter().find(|p| p.id == id).cloned() else { return };
        match packs::load_pack(&info, self.cfg.boost, self.cfg.normalize) {
            Ok(loaded) => {
                self.loaded = Some(loaded);
                self.loaded_id = id.to_string();
                self.cfg.pack = id.to_string();
                self.feed.clear();
            }
            Err(e) => {
                self.toast = Some((format!("Chargement impossible : {e}"), 0.0, true));
            }
        }
    }

    fn refresh_packs(&mut self) {
        let sounds_dir = ensure_sounds();
        self.packs = packs::discover_packs(&sounds_dir, &self.custom_dir);
    }

    fn apply_output(&mut self, ctx: &egui::Context, device: String) {
        let previous = self.engine.current_out.clone();
        match self.engine.set_output(&device) {
            Ok(actual) => {
                self.cfg.audio_device = actual.clone();
                self.selected_out = actual;
                self.engine.set_volume(self.cfg.volume);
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
            self.set_toast(ctx, "Micro virtuel déjà actif : choisis « CABLE Output » comme micro dans Discord / ton jeu.", false);
            return;
        }
        if let Some(virtual_out) = audio::find_virtual_output(&self.engine.out_devices) {
            self.apply_output(ctx, virtual_out);
            return;
        }
        let _ = webbrowser::open("https://vb-audio.com/Cable/");
        self.set_toast(ctx, "Installe VB-Audio Virtual Cable, puis clique à nouveau ici.", false);
    }

    fn start_test(&mut self, ctx: &egui::Context) {
        let Some(loaded) = &self.loaded else { return };
        let now = ctx.input(|i| i.time);
        let mut delay = 0.05;
        let mut queue: VecDeque<(f64, String, bool)> = VecDeque::new();
        for group in loaded.test_order() {
            if !loaded.press.get(&group).map(|v| !v.is_empty()).unwrap_or(false) {
                continue;
            }
            queue.push_back((now + delay, group.clone(), false));
            delay += 0.30;
            if loaded.release.get(&group).map(|v| !v.is_empty()).unwrap_or(false) {
                queue.push_back((now + delay, group, true));
                delay += 0.22;
            }
        }
        self.test_queue = queue;
    }

    fn play_group(&mut self, ctx: &egui::Context, group: &str, release: bool, from_test: bool) {
        let list: Option<Vec<Clip>> = {
            let Some(loaded) = &self.loaded else { return };
            let table = if release { &loaded.release } else { &loaded.press };
            let clips = table.get(group).filter(|v| !v.is_empty()).or_else(|| {
                if !release {
                    loaded.press.get("keys").filter(|v| !v.is_empty())
                } else {
                    None
                }
            });
            clips.cloned()
        };
        let _ = ctx;
        let Some(list) = list else { return };
        let idx = self.rand(list.len());
        let clip = list[idx].clone();
        let monitor = self.engine.has_monitor();
        self.engine.play_clip(&clip, monitor);
        if !release {
            let label = if from_test { format!("{} (test)", clip.label) } else { clip.label.clone() };
            let human = if from_test {
                "Test".to_string()
            } else {
                self.pending_human.clone().unwrap_or_default()
            };
            let sym = if from_test { "♪".to_string() } else { self.pending_sym.clone().unwrap_or_default() };
            self.feed.push_front(FeedItem {
                time: Self::now_string(),
                sym,
                human,
                label,
            });
            while self.feed.len() > 6 {
                self.feed.pop_back();
            }
        }
    }

    fn fire_key(&mut self, ctx: &egui::Context, key: &str, human: &str, sym: &str, release: bool) {
        let group = {
            let Some(loaded) = &self.loaded else { return };
            let bindings = loaded.bindings.as_ref().unwrap_or(&self.cfg.bindings);
            match bindings.get(key) {
                Some(g) if !g.is_empty() => g.clone(),
                _ => return,
            }
        };
        self.pending_human = Some(human.to_string());
        self.pending_sym = Some(sym.to_string());
        self.play_group(ctx, &group, release, false);
    }

    fn handle_pad(&mut self, ctx: &egui::Context) {
        let events: Vec<PadEvent> = match &mut self.pad {
            Some(pad) => pad.poll(),
            None => return,
        };
        for ev in events {
            match ev {
                PadEvent::Press { key, human, sym } => self.fire_key(ctx, key, human, sym, false),
                PadEvent::Release { key } => self.fire_key(ctx, key, "", "", true),
            }
        }
    }

    fn handle_timers(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        while let Some(&(at, _, _)) = self.test_queue.front() {
            if at <= now {
                let (_, group, release) = self.test_queue.pop_front().unwrap();
                self.play_group(ctx, &group, release, true);
            } else {
                break;
            }
        }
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
        if !self.window_icon_sent {
            self.window_icon_sent = true;
            self.apply_viewport(ctx);
        }
    }

    fn apply_viewport(&mut self, ctx: &egui::Context) {
        self.always_on_top = self.cfg.always_on_top;
        let level = if self.cfg.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
    }

    fn import_dialog(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Pack ControllVibes", &["mechpack", "zip"])
            .set_title("Importer un pack (.mechpack)")
            .pick_file()
        else {
            return;
        };
        let ids: Vec<String> = self.packs.iter().map(|p| p.id.clone()).collect();
        match packs::import_mechpack(&path, &self.custom_dir, &ids) {
            Ok(id) => {
                self.refresh_packs();
                self.load_pack(&id);
                self.set_toast(ctx, format!("Pack importé : {id}"), false);
                self.save_soon(ctx);
            }
            Err(e) => self.set_toast(ctx, format!("Import impossible : {e}"), true),
        }
    }

    // ------------------------------------------------------------------ UI

    fn ui_header(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Controll").size(23.0).strong().color(INK));
            ui.add_space(-6.0);
            ui.label(RichText::new("Vibes").size(23.0).strong().color(ACCENT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut top = self.cfg.always_on_top;
                if ui.checkbox(&mut top, RichText::new("Rester au-dessus").size(11.5).color(SOFT)).changed() {
                    self.cfg.always_on_top = top;
                    self.apply_viewport(ctx);
                    self.save_soon(ctx);
                }
                ui.add_space(10.0);
                let status = match self.pad.as_ref().and_then(|p| p.pad_name.as_ref()) {
                    Some(name) => (format!("●  {name}"), MOSS),
                    None => ("○  manette en attente".to_string(), SOFT),
                };
                ui.label(RichText::new(status.0).size(12.0).color(status.1));
            });
        });
        ui.label(
            RichText::new("Choisis ta sonorité, appuie sur les boutons de la manette.")
                .size(12.5)
                .color(SOFT),
        );
    }

    fn ui_packs_column(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, body_h: f32) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("PACKS").size(10.5).strong().color(ACCENT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(self.packs.len().to_string()).size(11.0).color(SOFT));
            });
        });
        ui.add_space(4.0);
        let list_h = (body_h - 64.0).max(120.0);
        let mut clicked: Option<String> = None;
        egui::ScrollArea::vertical()
            .id_salt("packs_scroll")
            .auto_shrink([false, false])
            .max_height(list_h)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let width = ui.available_width();
                let packs = self.packs.clone();
                for info in &packs {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 44.0), Sense::click());
                    let painter = ui.painter();
                    let selected = info.id == self.loaded_id;
                    if selected {
                        painter.rect_filled(rect, 2.0, SELECTED);
                        painter.rect_filled(Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())), 0.0, ACCENT);
                    } else if resp.hovered() {
                        painter.rect_filled(rect, 2.0, Color32::from_rgb(0xf8, 0xf3, 0xea));
                    }
                    let icon_rect = Rect::from_min_size(rect.min + Vec2::new(9.0, 7.0), Vec2::new(30.0, 30.0));
                    if let Some(tex) = self.textures.get(&info.id) {
                        painter.image(tex.id(), icon_rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                    } else {
                        painter.rect_filled(icon_rect, 4.0, ACCENT);
                        painter.text(icon_rect.center(), Align2::CENTER_CENTER, monogram(info), FontId::proportional(12.0), CREAM);
                    }
                    let text_x = rect.left() + 48.0;
                    painter.text(egui::pos2(text_x, rect.top() + 7.0), Align2::LEFT_TOP, &info.name, FontId::proportional(13.5), if selected { ACCENT_DARK } else { INK });
                    let sub = if info.kind == PackKind::Classic {
                        "touches + souris".to_string()
                    } else {
                        format!("{}  ·  {} sons", info.author, info.sounds)
                    };
                    painter.text(egui::pos2(text_x, rect.top() + 24.0), Align2::LEFT_TOP, sub, FontId::proportional(11.0), SOFT);
                    if resp.clicked() {
                        clicked = Some(info.id.clone());
                    }
                }
            });
        if let Some(id) = clicked {
            if id != self.loaded_id {
                self.load_pack(&id);
                self.save_soon(ctx);
            }
        }
        ui.add_space(6.0);
        let import = ui.add(egui::Button::new(RichText::new("＋ Importer un .mechpack").size(12.0).color(ACCENT)).frame(false));
        if import.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.import_dialog(ctx);
        }
    }

    fn ui_combo(ui: &mut egui::Ui, id: &str, selected: &str, options: &[String], width: f32) -> Option<String> {
        let mut chosen: Option<String> = None;
        egui::ComboBox::from_id_salt(id)
            .selected_text(RichText::new(selected).size(13.0))
            .width(width)
            .show_ui(ui, |ui| {
                for opt in options {
                    if ui.selectable_label(opt == selected, RichText::new(opt).size(13.0)).clicked() {
                        chosen = Some(opt.clone());
                    }
                }
            });
        chosen
    }

    fn ui_detail_column(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let info = self.packs.iter().find(|p| p.id == self.loaded_id).cloned();
        if let Some(info) = &info {
            ui.label(RichText::new(&info.name).size(25.0).strong().color(INK));
            let mut meta = vec![info.author.clone()];
            if info.kind == PackKind::Classic {
                meta.push("touches + souris".into());
            } else {
                meta.push(format!("{} touches", info.keys));
            }
            meta.push(format!("{} sons", info.sounds));
            if info.kind != PackKind::Classic && !info.has_release {
                meta.push("appui seul".into());
            }
            ui.label(RichText::new(meta.join("  ·  ")).size(12.5).color(SOFT));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let btn = egui::Button::new(RichText::new("Tester le pack").color(CREAM).strong().size(13.5))
                    .fill(ACCENT)
                    .stroke(Stroke::NONE);
                if ui.add(btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.start_test(ctx);
                }
                ui.add_space(6.0);
                let hint = if info.has_release { "joue un exemple de chaque son" } else { "joue un exemple de chaque son (appui seul)" };
                ui.label(RichText::new(hint).size(12.0).color(SOFT));
            });
        } else {
            ui.label(RichText::new("Aucun pack trouvé").size(20.0).color(INK));
            ui.label(RichText::new("Place des packs dans le dossier sounds/packs ou importe un .mechpack.").size(12.5).color(SOFT));
        }

        ui.add_space(16.0);
        ui.separator();
        ui.add_space(12.0);

        // ---- SON
        ui.label(RichText::new("SON").size(10.5).strong().color(ACCENT));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_sized([104.0, 22.0], egui::Label::new(RichText::new("Volume").size(13.5)));
            let mut vol = self.cfg.volume;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(230.0, 22.0), Sense::click_and_drag());
            if resp.dragged() || resp.clicked() {
                if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                    let t = ((pos.x - rect.left() - 8.0) / (rect.width() - 16.0)).clamp(0.0, 1.0);
                    vol = t;
                }
            }
            let painter = ui.painter();
            let cy = rect.center().y;
            let x0 = rect.left() + 8.0;
            let x1 = rect.right() - 8.0;
            painter.line_segment([egui::pos2(x0, cy), egui::pos2(x1, cy)], Stroke::new(3.0_f32, RULE));
            let xt = x0 + (x1 - x0) * vol;
            painter.line_segment([egui::pos2(x0, cy), egui::pos2(xt, cy)], Stroke::new(3.0_f32, ACCENT));
            painter.circle_filled(egui::pos2(xt, cy), 6.5, ACCENT);
            painter.circle_stroke(egui::pos2(xt, cy), 6.5, Stroke::new(2.0_f32, BG));
            if (vol - self.cfg.volume).abs() > 0.0005 {
                self.cfg.volume = (vol * 1000.0).round() / 1000.0;
                self.engine.set_volume(self.cfg.volume);
                self.save_soon(ctx);
            }
            ui.label(RichText::new(format!("{:>3}%", (self.cfg.volume * 100.0).round() as i32)).size(13.0).color(INK));
            let mut tags = Vec::new();
            if self.cfg.normalize {
                tags.push("normalisé".to_string());
            }
            if self.cfg.boost > 1.001 {
                tags.push(format!("boost ×{}", self.cfg.boost));
            }
            ui.label(RichText::new(tags.join("  ·  ")).size(11.5).color(GOLD));
        });
        ui.add_space(10.0);

        // Sortie audio
        ui.horizontal(|ui| {
            ui.add_sized([104.0, 22.0], egui::Label::new(RichText::new("Sortie audio").size(13.5)));
            let mut options: Vec<String> = vec!["Par défaut".to_string()];
            options.extend(self.engine.out_devices.iter().cloned());
            let current_label = if self.selected_out.is_empty() { "Par défaut".to_string() } else { self.selected_out.clone() };
            if let Some(choice) = Self::ui_combo(ui, "out_devices", &current_label, &options, 250.0) {
                let device = if choice == "Par défaut" { String::new() } else { choice };
                self.apply_output(ctx, device);
            }
            if ui.add(egui::Button::new(RichText::new("Actualiser").size(11.5).color(SOFT)).frame(false)).clicked() {
                self.engine.refresh_devices();
            }
            let virtual_active = audio::is_virtual_output(&self.cfg.audio_device);
            let has_virtual = audio::find_virtual_output(&self.engine.out_devices).is_some();
            if virtual_active {
                ui.label(RichText::new("● Micro virtuel actif").size(12.0).color(MOSS));
            } else if has_virtual {
                let b = egui::Button::new(RichText::new("Envoyer dans le micro").color(CREAM).strong().size(12.0)).fill(MOSS).stroke(Stroke::NONE);
                if ui.add(b).clicked() {
                    self.micro_action(ctx);
                }
            } else {
                let b = egui::Button::new(RichText::new("Configurer le micro virtuel").color(CREAM).strong().size(12.0)).fill(ACCENT).stroke(Stroke::NONE);
                if ui.add(b).clicked() {
                    self.micro_action(ctx);
                }
            }
        });
        ui.add_space(10.0);

        // Entrée audio
        ui.horizontal(|ui| {
            ui.add_sized([104.0, 22.0], egui::Label::new(RichText::new("Entrée audio").size(13.5)));
            let mut options: Vec<String> = vec!["Désactivée".to_string()];
            options.extend(self.engine.in_devices.iter().cloned());
            let current_label = if self.selected_in.is_empty() { "Désactivée".to_string() } else { self.selected_in.clone() };
            if let Some(choice) = Self::ui_combo(ui, "in_devices", &current_label, &options, 250.0) {
                let name = if choice == "Désactivée" { String::new() } else { choice };
                self.apply_input(ctx, name);
            }
            if self.engine.has_input() {
                ui.label(RichText::new("● micro ouvert").size(12.0).color(MOSS));
            } else {
                ui.label(RichText::new("voix + clics mélangés").size(12.0).color(SOFT));
            }
        });
        ui.add_space(4.0);
        ui.indent("audio_hint", |ui| {
            let device = self.cfg.audio_device.clone();
            let hint = if audio::is_virtual_output(&device) && self.engine.has_input() {
                "Micro virtuel actif : ta voix + les sons partent dans le câble (choisis « CABLE Output » comme micro dans Discord/jeu) et tu entends les clics dans ton casque.".to_string()
            } else if audio::is_virtual_output(&device) {
                format!("Micro virtuel actif ({device}) : dans Discord/jeu, choisis « CABLE Output » comme micro.")
            } else if audio::find_virtual_output(&self.engine.out_devices).is_some() {
                "Micro virtuel détecté : choisis « CABLE Input » en sortie, puis ton micro en entrée.".to_string()
            } else {
                "Micro : installe VB-Audio Virtual Cable, puis choisis « CABLE Input » en sortie et ton micro en entrée.".to_string()
            };
            ui.label(RichText::new(hint).size(11.5).color(SOFT));
        });

        ui.add_space(14.0);
        ui.separator();
        ui.add_space(12.0);

        // ---- DERNIERS APPUIS
        ui.label(RichText::new("DERNIERS APPUIS").size(10.5).strong().color(ACCENT));
        ui.add_space(4.0);
        if self.feed.is_empty() {
            ui.label(RichText::new("Appuie sur un bouton de la manette…").size(12.5).color(SOFT));
        } else {
            for item in &self.feed {
                ui.horizontal(|ui| {
                    ui.add_sized([58.0, 18.0], egui::Label::new(RichText::new(&item.time).monospace().size(11.0).color(SOFT)));
                    ui.add_sized([24.0, 18.0], egui::Label::new(RichText::new(&item.sym).size(13.0).strong().color(INK)));
                    ui.add_sized([112.0, 18.0], egui::Label::new(RichText::new(&item.human).size(12.5).color(INK)));
                    ui.label(RichText::new("→").size(12.5).color(SOFT));
                    ui.label(RichText::new(&item.label).size(12.5).color(MOSS));
                });
            }
        }

        // ---- pied : toast / statut
        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            if let Some((msg, _, error)) = &self.toast {
                ui.label(RichText::new(msg).size(11.5).color(if *error { ACCENT } else { MOSS }));
            }
        });
    }
}

fn monogram(info: &PackInfo) -> String {
    if info.kind == PackKind::Classic {
        return "CK".into();
    }
    let words: Vec<&str> = info.name.split(|c: char| c == ' ' || c == '·' || c == '•').filter(|w| !w.is_empty()).collect();
    let mut out = String::new();
    for w in words.iter().take(2) {
        if let Some(c) = w.chars().next() {
            out.extend(c.to_uppercase());
        }
    }
    if out.is_empty() { "CV".into() } else { out }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(16));
        self.handle_pad(ctx);
        self.handle_timers(ctx);

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(BG)).show(ctx, |ui| {
            let full = ui.available_size();
            let body_h = (full.y - 112.0).max(200.0);
            let body_w = (full.x - 60.0).max(400.0);
            ui.allocate_ui_with_layout(full, Layout::top_down(Align::LEFT), |ui| {
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.add_space(30.0);
                    ui.vertical(|ui| {
                        ui.set_width(body_w);
                        ui.set_min_height(full.y - 32.0);
                        self.ui_header(ui, ctx);
                        ui.add_space(10.0);
                        let (line_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                        ui.painter().rect_filled(line_rect, 0.0, RULE);
                        ui.add_space(12.0);
                        ui.horizontal_top(|ui| {
                            ui.allocate_ui_with_layout(Vec2::new(292.0, body_h), Layout::top_down(Align::LEFT), |ui| {
                                self.ui_packs_column(ui, ctx, body_h);
                            });
                            ui.add_space(20.0);
                            let (vrect, _) = ui.allocate_exact_size(Vec2::new(1.0, body_h - 6.0), Sense::hover());
                            ui.painter().rect_filled(vrect, 0.0, RULE);
                            ui.add_space(20.0);
                            let right_w = (body_w - 292.0 - 41.0).max(240.0);
                            ui.allocate_ui_with_layout(Vec2::new(right_w, body_h), Layout::top_down(Align::LEFT), |ui| {
                                self.ui_detail_column(ui, ctx);
                            });
                        });
                    });
                    ui.add_space(30.0);
                });
            });
        });
    }
}

fn load_window_icon() -> Option<Arc<egui::IconData>> {
    let img = image::load_from_memory(ICON_PNG).ok()?;
    let rgba = image::imageops::resize(&img.to_rgba8(), 64, 64, image::imageops::FilterType::Triangle);
    Some(Arc::new(egui::IconData {
        rgba: rgba.into_raw(),
        width: 64,
        height: 64,
    }))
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
    println!("config: {} | pack={} volume={} boost={} out={:?} in={:?}", cfg_path.display(), cfg.pack, cfg.volume, cfg.boost, cfg.audio_device, cfg.input_device);
    if let Some(pad) = PadState::new() {
        println!("manette: {:?}", pad.pad_name);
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
            .with_inner_size([980.0, 780.0])
            .with_min_inner_size([900.0, 680.0])
            .with_title("ControllVibes"),
        ..Default::default()
    };
    if let Some(icon) = load_window_icon() {
        options.viewport = options.viewport.with_icon(icon);
    }
    eframe::run_native("ControllVibes", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
