use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

pub const CLIP_RATE: u32 = 44100;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PackKind {
    Classic,
    V2,
    Custom,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PackType {
    Keyboard,
    Mouse,
}

#[derive(Clone)]
pub struct PackInfo {
    pub id: String,
    pub name: String,
    pub author: String,
    pub kind: PackKind,
    pub ptype: PackType,
    pub dir: PathBuf,
    pub keys: usize,
    pub sounds: usize,
    pub has_release: bool,
    pub custom: bool,
}

#[derive(Clone)]
pub struct Clip {
    pub label: String,
    pub frames: usize,
    pub samples: Arc<Vec<f32>>, // stéréo entrelacé 44,1 kHz
}

impl Clip {
    pub fn new(label: String, samples: Vec<f32>) -> Self {
        let frames = samples.len() / 2;
        Self {
            label,
            frames,
            samples: Arc::new(samples),
        }
    }
}

pub struct LoadedPack {
    pub press: HashMap<String, Vec<Clip>>,
    pub release: HashMap<String, Vec<Clip>>,
    pub key_press: HashMap<String, Clip>,
    pub key_release: HashMap<String, Clip>,
    pub bindings: Option<HashMap<String, String>>,
    pub kind: PackKind,
    pub ptype: PackType,
}

impl LoadedPack {
    fn add(&mut self, release: bool, group: &str, label: String, data: Vec<f32>) {
        if data.len() < 32 {
            return;
        }
        let clip = Clip::new(label, data);
        let table = if release {
            &mut self.release
        } else {
            &mut self.press
        };
        table.entry(group.to_string()).or_default().push(clip);
    }

    /// Son pour une touche ou un bouton de souris précis (packs v2). Repli sur le groupe pour les packs classic/custom.
    pub fn clip_for_key(&mut self, key: &str, release: bool, rand: &mut dyn FnMut(usize) -> usize) -> Option<Clip> {
        let (kp, kr) = (&self.key_press, &self.key_release);
        if release {
            if let Some(c) = kr.get(key) {
                return Some(c.clone());
            }
        } else if let Some(c) = kp.get(key) {
            return Some(c.clone());
        }
        if self.ptype == PackType::Mouse {
            let fallback = if release { &self.release } else { &self.press };
            let list = fallback.get("mouse").filter(|v| !v.is_empty())?;
            return Some(list[rand(list.len())].clone());
        }
        let group = crate::vkeys::key_group(key);
        let table = if release { &self.release } else { &self.press };
        let list = table.get(group).filter(|v| !v.is_empty()).or_else(|| {
            if !release {
                table.get("keys").filter(|v| !v.is_empty())
            } else {
                None
            }
        })?;
        Some(list[rand(list.len())].clone())
    }

    pub fn test_order(&self) -> Vec<String> {
        let base: [&str; 4] = if self.kind == PackKind::V2 {
            ["keys", "space", "enter", "backspace"]
        } else {
            ["keys", "space", "enter", "mouse"]
        };
        base.iter().map(|s| s.to_string()).collect()
    }
}

pub fn key_group(key: &str) -> &'static str {
    match key {
        "Space" => "space",
        "Enter" | "NumpadEnter" => "enter",
        "Backspace" => "backspace",
        _ => "keys",
    }
}

fn key_label(key: &str, group: &str) -> String {
    match group {
        "space" => "espace".into(),
        "enter" => "entrée".into(),
        "backspace" => "retour".into(),
        _ => format!("touche {}", key),
    }
}

// ------------------------------------------------------------------ décodage

pub fn decode_file(path: &Path) -> Result<Vec<f32>, String> {
    let file = File::open(path).map_err(|e| format!("ouvrir {}: {e}", path.display()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions {
                enable_gapless: false,
                ..Default::default()
            },
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("format {}: {e}", path.display()))?;
    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| format!("piste audio absente: {}", path.display()))?;
    let track_id = track.id;
    let params = track.codec_params.clone();
    let mut decoder = symphonia::default::get_codecs()
        .make(&params, &DecoderOptions::default())
        .map_err(|e| format!("décodeur {}: {e}", path.display()))?;
    let mut out: Vec<f32> = Vec::new();
    let mut channels = 0usize;
    let mut rate = 0u32;
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SymError::ResetRequired) => break,
            Err(e) => return Err(format!("lecture {}: {e}", path.display())),
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                channels = spec.channels.count().max(1);
                rate = spec.rate;
                let mut sb = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                sb.copy_interleaved_ref(decoded);
                out.extend_from_slice(sb.samples());
            }
            Err(SymError::DecodeError(_)) => continue,
            Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(format!("décodage {}: {e}", path.display())),
        }
    }
    if channels == 0 || rate == 0 {
        return Ok(out);
    }
    Ok(to_stereo_44k(&out, channels, rate))
}

fn to_stereo_44k(samples: &[f32], channels: usize, rate: u32) -> Vec<f32> {
    let frames = samples.len() / channels;
    if frames == 0 {
        return Vec::new();
    }
    let out_frames = ((frames as f64) * (CLIP_RATE as f64) / (rate as f64)).round() as usize;
    let mut out = Vec::with_capacity(out_frames.max(1) * 2);
    if rate == CLIP_RATE && channels == 2 {
        out.extend_from_slice(&samples[..frames * 2]);
        return out;
    }
    let ratio = rate as f64 / CLIP_RATE as f64;
    let last = frames - 1;
    for i in 0..out_frames.max(1) {
        let x = i as f64 * ratio;
        let i0 = (x.floor() as usize).min(last);
        let i1 = (i0 + 1).min(last);
        let f = (x - i0 as f64) as f32;
        let l0 = samples[i0 * channels];
        let l1 = samples[i1 * channels];
        let r0 = if channels > 1 { samples[i0 * channels + 1] } else { l0 };
        let r1 = if channels > 1 { samples[i1 * channels + 1] } else { l1 };
        out.push(l0 * (1.0 - f) + l1 * f);
        out.push(r0 * (1.0 - f) + r1 * f);
    }
    out
}

// ------------------------------------------------------------------ gain

fn process_gain(samples: &mut Vec<f32>, boost: f32, normalize: bool) {
    if samples.is_empty() {
        return;
    }
    if normalize {
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        if peak > 1e-6 {
            let scale = 0.97 / peak;
            for s in samples.iter_mut() {
                *s *= scale;
            }
        }
    }
    if boost > 1.001 {
        let k = boost;
        let denom = k.tanh();
        for s in samples.iter_mut() {
            let x = *s;
            *s = (k * x).tanh() / denom;
        }
    }
}

// ------------------------------------------------------------------ découverte

fn dir_has_sounds(dir: &Path) -> bool {
    dir.is_dir()
}

fn detect_ptype(meta: &Value, id: &str) -> PackType {
    let flag = meta
        .get("soundpack_type")
        .or_else(|| meta.get("ptype"))
        .or_else(|| meta.get("type"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    if flag.contains("mouse") || id.starts_with("mouse-") {
        PackType::Mouse
    } else {
        PackType::Keyboard
    }
}

pub fn discover_packs(sounds_dir: &Path, custom_dir: &Path) -> Vec<PackInfo> {
    let mut packs: Vec<PackInfo> = Vec::new();
    let classic = sounds_dir.join("classic");
    if dir_has_sounds(&classic.join("keyboard")) {
        packs.push(PackInfo {
            id: "classic".into(),
            name: "Classic Keyboard".into(),
            author: "Mechvibes".into(),
            kind: PackKind::Classic,
            ptype: PackType::Keyboard,
            dir: classic,
            keys: 24,
            sounds: 28,
            has_release: true,
            custom: false,
        });
    }
    let packs_root = sounds_dir.join("packs");
    if packs_root.is_dir() {
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(&packs_root)
            .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        dirs.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
        for dir in dirs {
            if !dir.is_dir() {
                continue;
            }
            let cfg_path = dir.join("config.json");
            let Ok(text) = std::fs::read_to_string(&cfg_path) else {
                continue;
            };
            let Ok(meta) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            let audio = meta
                .get("audio_file")
                .and_then(|v| v.as_str())
                .unwrap_or("sound.ogg");
            if !dir.join(audio).is_file() {
                continue;
            }
            let defs = meta
                .get("definitions")
                .or_else(|| meta.get("defs"))
                .and_then(|v| v.as_object());
            let Some(defs) = defs else { continue };
            let mut downs = 0usize;
            let mut ups = 0usize;
            for d in defs.values() {
                if let Some(t) = d.get("timing").and_then(|v| v.as_array()) {
                    match t.len() {
                        1 => downs += 1,
                        2 => {
                            downs += 1;
                            ups += 1;
                        }
                        _ => {}
                    }
                }
            }
            let id = dir
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            packs.push(PackInfo {
                id: id.clone(),
                name: meta
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&id)
                    .to_string(),
                author: meta
                    .get("author")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Mechvibes")
                    .to_string(),
                kind: PackKind::V2,
                ptype: detect_ptype(&meta, &id),
                dir,
                keys: defs.len(),
                sounds: downs + ups,
                has_release: ups > 0,
                custom: false,
            });
        }
    }
    if custom_dir.is_dir() {
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(custom_dir)
            .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        dirs.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
        for dir in dirs {
            let meta_path = dir.join("pack.json");
            let Ok(text) = std::fs::read_to_string(&meta_path) else {
                continue;
            };
            let Ok(meta) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            let Some(groups) = meta.get("groups").and_then(|v| v.as_object()) else {
                continue;
            };
            let mut press = 0usize;
            let mut rele = 0usize;
            for spec in groups.values() {
                for (key, counter) in [("press", &mut press), ("release", &mut rele)] {
                    if let Some(arr) = spec.get(key).and_then(|v| v.as_array()) {
                        for rel in arr {
                            if let Some(rel) = rel.as_str() {
                                if dir.join(rel).is_file() {
                                    *counter += 1;
                                }
                            }
                        }
                    }
                }
            }
            if press == 0 {
                continue;
            }
            let id = dir
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            packs.push(PackInfo {
                id: id.clone(),
                name: meta
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&id)
                    .to_string(),
                author: meta
                    .get("author")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Pack custom")
                    .to_string(),
                kind: PackKind::Custom,
                ptype: detect_ptype(&meta, &id),
                dir,
                keys: groups.get("keys").and_then(|k| k.get("press")).and_then(|p| p.as_array()).map(|a| a.len()).unwrap_or(0),
                sounds: press + rele,
                has_release: rele > 0,
                custom: true,
            });
        }
    }
    packs
}

// ------------------------------------------------------------------ chargement

pub fn load_pack(info: &PackInfo, boost: f32, normalize: bool) -> Result<LoadedPack, String> {
    let mut pack = LoadedPack {
        press: HashMap::new(),
        release: HashMap::new(),
        key_press: HashMap::new(),
        key_release: HashMap::new(),
        bindings: None,
        kind: info.kind,
        ptype: info.ptype,
    };
    match info.kind {
        PackKind::Classic => load_classic(info, &mut pack, boost, normalize)?,
        PackKind::V2 => load_v2(info, &mut pack, boost, normalize)?,
        PackKind::Custom => load_custom(info, &mut pack, boost, normalize)?,
    }
    if !pack.press.contains_key("mouse") {
        let alias = pack.press.get("backspace").or_else(|| pack.press.get("keys")).cloned();
        if let Some(a) = alias {
            pack.press.insert("mouse".into(), a);
        }
    }
    if !pack.release.contains_key("mouse") {
        let alias = pack.release.get("backspace").or_else(|| pack.release.get("keys")).cloned();
        if let Some(a) = alias {
            pack.release.insert("mouse".into(), a);
        }
    }
    Ok(pack)
}

fn load_classic(info: &PackInfo, pack: &mut LoadedPack, boost: f32, normalize: bool) -> Result<(), String> {
    let base = &info.dir;
    let mut keys: Vec<Clip> = Vec::new();
    for i in 1..=24 {
        let p = base.join("keyboard").join(format!("{i}.wav"));
        if !p.is_file() {
            continue;
        }
        if let Ok(mut data) = decode_file(&p) {
            process_gain(&mut data, boost, normalize);
            keys.push(Clip::new(format!("touche {i:02}"), data));
        }
    }
    if !keys.is_empty() {
        pack.press.insert("keys".into(), keys);
    }
    for (group, rel) in [("space", "keyboard/space.wav"), ("enter", "keyboard/enter.wav"), ("mouse", "mouse/down.wav")] {
        let p = base.join(rel);
        if p.is_file() {
            if let Ok(mut data) = decode_file(&p) {
                process_gain(&mut data, boost, normalize);
                pack.add(false, group, label_for_group(group), data);
            }
        }
    }
    let up = base.join("mouse").join("up.wav");
    if up.is_file() {
        if let Ok(mut data) = decode_file(&up) {
            process_gain(&mut data, boost, normalize);
            pack.add(true, "mouse", "relâchement souris".into(), data);
        }
    }
    Ok(())
}

fn label_for_group(group: &str) -> String {
    match group {
        "space" => "espace".into(),
        "enter" => "entrée".into(),
        "mouse" => "clic souris".into(),
        _ => group.into(),
    }
}

fn slice_frames(all: &[f32], start_ms: f64, end_ms: f64) -> Vec<f32> {
    let total = all.len() / 2;
    let first = ((start_ms / 1000.0 * CLIP_RATE as f64).round() as isize).max(0) as usize;
    let last = ((end_ms / 1000.0 * CLIP_RATE as f64).round() as isize).max(0) as usize;
    let first = first.min(total);
    let last = last.min(total);
    if last <= first + 8 {
        return Vec::new();
    }
    all[first * 2..last * 2].to_vec()
}

fn load_v2(info: &PackInfo, pack: &mut LoadedPack, boost: f32, normalize: bool) -> Result<(), String> {
    let text = std::fs::read_to_string(info.dir.join("config.json")).map_err(|e| e.to_string())?;
    let meta: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let audio_name = meta
        .get("audio_file")
        .and_then(|v| v.as_str())
        .unwrap_or("sound.ogg");
    let all = decode_file(&info.dir.join(audio_name))?;
    let defs = meta
        .get("definitions")
        .or_else(|| meta.get("defs"))
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    let mut keys: Vec<(&String, &Value)> = defs.iter().collect();
    keys.sort_by(|a, b| a.0.cmp(b.0));
    for (key, definition) in keys {
        if key == "NumpadEnter" {
            continue;
        }
        let Some(timing) = definition.get("timing").and_then(|v| v.as_array()) else {
            continue;
        };
        if timing.len() != 1 && timing.len() != 2 {
            continue;
        }
        let is_mouse_key = key.starts_with("Mouse");
        let group = if is_mouse_key { "mouse" } else { key_group(key) };
        let label = if is_mouse_key {
            crate::vkeys::key_label(key)
        } else {
            key_label(key, group)
        };
        let mut segs: Vec<Option<Vec<f32>>> = Vec::new();
        for seg in timing {
            let Some(arr) = seg.as_array() else {
                segs.push(None);
                continue;
            };
            let (Some(a), Some(b)) = (
                arr.first().and_then(|v| v.as_f64()),
                arr.get(1).and_then(|v| v.as_f64()),
            ) else {
                segs.push(None);
                continue;
            };
            if b <= a {
                segs.push(None);
                continue;
            }
            let mut chunk = slice_frames(&all, a, b);
            if chunk.is_empty() {
                segs.push(None);
            } else {
                process_gain(&mut chunk, boost, normalize);
                segs.push(Some(chunk));
            }
        }
        if let Some(Some(down)) = segs.first() {
            pack.add(false, group, label.clone(), down.clone());
            pack.key_press.insert(key.clone(), Clip::new(label.clone(), down.clone()));
        }
        if segs.len() == 2 {
            if let Some(Some(up)) = segs.get(1) {
                pack.add(true, group, label.clone(), up.clone());
                pack.key_release.insert(key.clone(), Clip::new(label, up.clone()));
            }
        }
    }
    Ok(())
}

fn load_custom(info: &PackInfo, pack: &mut LoadedPack, boost: f32, normalize: bool) -> Result<(), String> {
    let text = std::fs::read_to_string(info.dir.join("pack.json")).map_err(|e| e.to_string())?;
    let meta: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if let Some(groups) = meta.get("groups").and_then(|v| v.as_object()) {
        for (group, spec) in groups {
            for (release, key) in [(false, "press"), (true, "release")] {
                let Some(arr) = spec.get(key).and_then(|v| v.as_array()) else {
                    continue;
                };
                for (i, rel) in arr.iter().enumerate() {
                    let Some(rel) = rel.as_str() else { continue };
                    let path = info.dir.join(rel);
                    if !path.is_file() {
                        continue;
                    }
                    let Ok(mut data) = decode_file(&path) else { continue };
                    process_gain(&mut data, boost, normalize);
                    let label = match group.as_str() {
                        "keys" => format!("touche {:02}", i + 1),
                        "space" => "espace".into(),
                        "enter" => "entrée".into(),
                        "mouse" => "clic souris".into(),
                        other => other.to_string(),
                    };
                    pack.add(release, group, label, data);
                }
            }
        }
    }
    if let Some(bindings) = meta.get("bindings").and_then(|v| v.as_object()) {
        let map: HashMap<String, String> = bindings
            .iter()
            .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
            .collect();
        pack.bindings = Some(map);
    }
    Ok(())
}

// ------------------------------------------------------------------ import .mechpack

fn slugify(text: &str) -> String {
    let mut out = String::new();
    for ch in text.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if ch == ' ' || ch == '-' || ch == '_' {
            if !out.ends_with('-') {
                out.push('-');
            }
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    let base = if trimmed.is_empty() { "mon-pack".to_string() } else { trimmed };
    base.chars().take(48).collect()
}

pub fn import_mechpack(zip_path: &Path, custom_root: &Path, existing_ids: &[String]) -> Result<String, String> {
    let file = File::open(zip_path).map_err(|e| format!("fichier illisible : {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("archive invalide : {e}"))?;
    let mut pack_text: Option<String> = None;
    {
        let mut names: Vec<String> = (0..archive.len())
            .filter_map(|i| archive.by_index(i).ok().map(|f| f.name().to_string()))
            .collect();
        names.sort();
        if let Some(cfg_name) = names.iter().find(|n| n.as_str() == "pack.json").cloned() {
            let mut s = String::new();
            use std::io::Read;
            archive
                .by_name(&cfg_name)
                .map_err(|e| e.to_string())?
                .read_to_string(&mut s)
                .map_err(|e| e.to_string())?;
            pack_text = Some(s);
        }
    }
    let Some(pack_text) = pack_text else {
        return Err("pack.json manquant : ce n'est pas un pack ControllVibes.".into());
    };
    let mut meta: Value = serde_json::from_str(&pack_text).map_err(|e| format!("pack.json invalide : {e}"))?;
    let groups = meta
        .get("groups")
        .and_then(|v| v.as_object())
        .cloned()
        .ok_or_else(|| "pack.json incomplet (groups manquant).".to_string())?;
    let mut wanted: Vec<String> = Vec::new();
    for spec in groups.values() {
        for key in ["press", "release"] {
            if let Some(arr) = spec.get(key).and_then(|v| v.as_array()) {
                for rel in arr {
                    let Some(rel) = rel.as_str() else { continue };
                    if rel.contains("..") || rel.starts_with('/') || rel.starts_with('\\') || !rel.to_lowercase().ends_with(".wav") {
                        return Err(format!("Chemin de son refusé : {rel}"));
                    }
                    if !wanted.iter().any(|w| w == rel) {
                        wanted.push(rel.to_string());
                    }
                }
            }
        }
    }
    if wanted.is_empty() {
        return Err("Aucun son dans le pack.".into());
    }
    let base_id = slugify(
        meta.get("id")
            .or_else(|| meta.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("mon-pack"),
    );
    let mut pack_id = base_id.clone();
    let mut counter = 2;
    while existing_ids.iter().any(|x| x == &pack_id) || custom_root.join(&pack_id).exists() {
        pack_id = format!("{base_id}-{counter}");
        counter += 1;
    }
    let target = custom_root.join(&pack_id);
    std::fs::create_dir_all(&target).map_err(|e| format!("dossier packs : {e}"))?;
    let result = (|| -> Result<(), String> {
        for rel in &wanted {
            let mut buf: Vec<u8> = Vec::new();
            use std::io::Read;
            let mut entry = archive
                .by_name(rel)
                .map_err(|_| format!("Son manquant dans l'archive : {rel}"))?;
            entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            let out = target.join(rel.replace('\\', "/"));
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&out, buf).map_err(|e| e.to_string())?;
        }
        meta["id"] = Value::String(pack_id.clone());
        std::fs::write(
            target.join("pack.json"),
            format!("{}\n", serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?),
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&target);
        return Err(e);
    }
    Ok(pack_id)
}
