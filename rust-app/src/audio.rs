use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, Stream, StreamConfig};

use crate::packs::{Clip, CLIP_RATE};

pub const VIRTUAL_HINTS: &[&str] = &[
    "cable input",
    "vb-audio",
    "voicemeeter input",
    "voicemeeter aux input",
    "virtual cable",
    "virtual audio cable",
    "cable-a",
    "cable-b",
];

pub fn is_virtual_output(name: &str) -> bool {
    let low = name.to_lowercase();
    VIRTUAL_HINTS.iter().any(|h| low.contains(h))
}

pub fn find_virtual_output(devices: &[String]) -> Option<String> {
    for hint in ["cable input", "cable-a", "cable-b", "voicemeeter input", "voicemeeter aux input"] {
        if let Some(d) = devices.iter().find(|d| d.to_lowercase().contains(hint)) {
            return Some(d.clone());
        }
    }
    devices.iter().find(|d| is_virtual_output(d)).cloned()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GainSrc {
    Keyboard,
    Mouse,
    Gamepad,
    Fixed,
}

struct Voice {
    samples: Arc<Vec<f32>>,
    pos: f64,
    gain: f32,
    src: GainSrc,
    pitch: f32,
}

struct AmbientVoice {
    key: String,
    samples: Arc<Vec<f32>>,
    pos_main: f64,
    pos_mon: f64,
}

pub struct MixState {
    main_voices: Vec<Voice>,
    mon_voices: Vec<Voice>,
    ambient: Vec<AmbientVoice>,
    ambient_gain: std::collections::HashMap<String, f32>,
    mic: VecDeque<f32>,
    master: f32,
    kb: f32,
    mouse: f32,
    pad: f32,
    out_rate: f64,
    mon_rate: f64,
}

impl MixState {
    fn new(out_rate: f64) -> Self {
        Self {
            main_voices: Vec::new(),
            mon_voices: Vec::new(),
            ambient: Vec::new(),
            ambient_gain: std::collections::HashMap::new(),
            mic: VecDeque::new(),
            master: 1.0,
            kb: 1.0,
            mouse: 1.0,
            pad: 1.0,
            out_rate,
            mon_rate: 48000.0,
        }
    }
}

fn render_voices(voices: &mut Vec<Voice>, out: &mut [f32], frames: usize, channels: usize, rate: f64, master: f32, kb: f32, mouse: f32, pad: f32) {
    let base_step = CLIP_RATE as f64 / rate.max(8000.0);
    let mut finished: Vec<usize> = Vec::new();
    for vi in 0..voices.len() {
        let v = &mut voices[vi];
        let total = v.samples.len() / 2;
        if total < 2 {
            finished.push(vi);
            continue;
        }
        let vol = v.gain
            * master
            * match v.src {
                GainSrc::Keyboard => kb,
                GainSrc::Mouse => mouse,
                GainSrc::Gamepad => pad,
                GainSrc::Fixed => 1.0,
            };
        if vol <= 0.0001 {
            continue;
        }
        let mut pos = v.pos;
        let step = base_step * v.pitch.clamp(0.5, 2.0) as f64;
        for i in 0..frames {
            if pos >= (total - 1) as f64 {
                finished.push(vi);
                break;
            }
            let i0 = pos.floor() as usize;
            let f = (pos - i0 as f64) as f32;
            let i1 = i0 + 1;
            let l = v.samples[i0 * 2] * (1.0 - f) + v.samples[i1 * 2] * f;
            let r = v.samples[i0 * 2 + 1] * (1.0 - f) + v.samples[i1 * 2 + 1] * f;
            pos += step;
            if channels == 1 {
                out[i] += (l + r) * 0.5 * vol;
            } else {
                out[i * channels] += l * vol;
                out[i * channels + 1] += r * vol;
            }
        }
        v.pos = pos;
    }
    finished.sort_unstable();
    finished.dedup();
    for vi in finished.into_iter().rev() {
        voices.swap_remove(vi);
    }
}

fn render_ambient(st: &mut MixState, out: &mut [f32], frames: usize, channels: usize, rate: f64, monitor: bool) {
    let step = CLIP_RATE as f64 / rate.max(8000.0);
    let master = st.master;
    for a in st.ambient.iter_mut() {
        let vol = master * st.ambient_gain.get(&a.key).copied().unwrap_or(1.0);
        if vol <= 0.0001 {
            continue;
        }
        let total = a.samples.len() / 2;
        if total < 2 {
            continue;
        }
        let pos_ref = if monitor { &mut a.pos_mon } else { &mut a.pos_main };
        let mut pos = *pos_ref;
        for i in 0..frames {
            if pos >= (total - 1) as f64 {
                pos = 0.0;
            }
            let i0 = pos.floor() as usize;
            let f = (pos - i0 as f64) as f32;
            let i1 = (i0 + 1).min(total - 1);
            let l = a.samples[i0 * 2] * (1.0 - f) + a.samples[i1 * 2] * f;
            let r = a.samples[i0 * 2 + 1] * (1.0 - f) + a.samples[i1 * 2 + 1] * f;
            pos += step;
            if channels == 1 {
                out[i] += (l + r) * 0.5 * vol;
            } else {
                out[i * channels] += l * vol;
                out[i * channels + 1] += r * vol;
            }
        }
        *pos_ref = pos;
    }
}

fn render_main(state: &Arc<Mutex<MixState>>, data: &mut [f32], channels: usize) {
    for s in data.iter_mut() {
        *s = 0.0;
    }
    let frames = data.len() / channels;
    if let Ok(mut guard) = state.lock() {
        let st = &mut *guard;
        let (rate, master, kb, mouse, pad) = (st.out_rate, st.master, st.kb, st.mouse, st.pad);
        render_voices(&mut st.main_voices, data, frames, channels, rate, master, kb, mouse, pad);
        render_ambient(st, data, frames, channels, rate, false);
        for i in 0..frames {
            if st.mic.len() < 2 {
                break;
            }
            let l = st.mic.pop_front().unwrap_or(0.0);
            let r = st.mic.pop_front().unwrap_or(0.0);
            if channels == 1 {
                data[i] += (l + r) * 0.5;
            } else {
                data[i * channels] += l;
                data[i * channels + 1] += r;
            }
        }
    }
    for s in data.iter_mut() {
        *s = s.clamp(-1.0, 1.0);
    }
}

fn render_mon(state: &Arc<Mutex<MixState>>, data: &mut [f32], channels: usize) {
    for s in data.iter_mut() {
        *s = 0.0;
    }
    let frames = data.len() / channels;
    if let Ok(mut guard) = state.lock() {
        let st = &mut *guard;
        let (rate, master, kb, mouse, pad) = (st.mon_rate, st.master, st.kb, st.mouse, st.pad);
        render_voices(&mut st.mon_voices, data, frames, channels, rate, master, kb, mouse, pad);
        render_ambient(st, data, frames, channels, rate, true);
    }
    for s in data.iter_mut() {
        *s = s.clamp(-1.0, 1.0);
    }
}

fn build_output(
    device: &Device,
    config: &StreamConfig,
    format: SampleFormat,
    state: Arc<Mutex<MixState>>,
    channels: usize,
    monitor: bool,
) -> Result<Stream, String> {
    let err_fn = |e| eprintln!("flux de sortie : {e}");
    match format {
        SampleFormat::F32 => {
            let mut scratch: Vec<f32> = Vec::new();
            device
                .build_output_stream(
                    config,
                    move |data: &mut [f32], _| {
                        let _ = &mut scratch;
                        if monitor {
                            render_mon(&state, data, channels);
                        } else {
                            render_main(&state, data, channels);
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| e.to_string())
        }
        SampleFormat::I16 => {
            let mut scratch: Vec<f32> = Vec::new();
            device
                .build_output_stream(
                    config,
                    move |data: &mut [i16], _| {
                        if scratch.len() != data.len() {
                            scratch.resize(data.len(), 0.0);
                        }
                        if monitor {
                            render_mon(&state, &mut scratch, channels);
                        } else {
                            render_main(&state, &mut scratch, channels);
                        }
                        for (dst, src) in data.iter_mut().zip(scratch.iter()) {
                            *dst = (src.clamp(-1.0, 1.0) * 32767.0) as i16;
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| e.to_string())
        }
        other => Err(format!("format de sortie non supporté : {other:?}")),
    }
}

fn push_mic(state: &Mutex<MixState>, samples: &[f32], in_channels: usize, in_rate: u32) {
    if in_channels == 0 || in_rate == 0 || samples.is_empty() {
        return;
    }
    let frames = samples.len() / in_channels;
    if frames == 0 {
        return;
    }
    let Ok(mut guard) = state.lock() else { return };
    let st = &mut *guard;
    let out_rate = st.out_rate;
    let ratio = in_rate as f64 / out_rate;
    let last = frames - 1;
    let out_frames = ((frames as f64) * out_rate / in_rate as f64).round() as usize;
    for i in 0..out_frames {
        let x = i as f64 * ratio;
        let i0 = (x.floor() as usize).min(last);
        let i1 = (i0 + 1).min(last);
        let f = (x - i0 as f64) as f32;
        let l0 = samples[i0 * in_channels];
        let l1 = samples[i1 * in_channels];
        let r0 = if in_channels > 1 { samples[i0 * in_channels + 1] } else { l0 };
        let r1 = if in_channels > 1 { samples[i1 * in_channels + 1] } else { l1 };
        st.mic.push_back(l0 * (1.0 - f) + l1 * f);
        st.mic.push_back(r0 * (1.0 - f) + r1 * f);
    }
    let max_len = (out_rate as usize * 2 * 4) / 10;
    while st.mic.len() > max_len {
        st.mic.pop_front();
    }
}

fn build_input(
    device: &Device,
    config: &StreamConfig,
    format: SampleFormat,
    state: Arc<Mutex<MixState>>,
    channels: usize,
    in_rate: u32,
) -> Result<Stream, String> {
    let err_fn = |e| eprintln!("flux d'entrée : {e}");
    match format {
        SampleFormat::F32 => device
            .build_input_stream(
                config,
                move |data: &[f32], _| push_mic(&state, data, channels, in_rate),
                err_fn,
                None,
            )
            .map_err(|e| e.to_string()),
        SampleFormat::I16 => {
            let mut scratch: Vec<f32> = Vec::new();
            device
                .build_input_stream(
                    config,
                    move |data: &[i16], _| {
                        if scratch.len() != data.len() {
                            scratch.resize(data.len(), 0.0);
                        }
                        for (dst, src) in scratch.iter_mut().zip(data.iter()) {
                            *dst = *src as f32 / 32768.0;
                        }
                        push_mic(&state, &scratch, channels, in_rate);
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| e.to_string())
        }
        other => Err(format!("format d'entrée non supporté : {other:?}")),
    }
}

pub struct AudioEngine {
    host: cpal::Host,
    state: Arc<Mutex<MixState>>,
    main_stream: Option<Stream>,
    mon_stream: Option<Stream>,
    input_stream: Option<Stream>,
    pub out_devices: Vec<String>,
    pub in_devices: Vec<String>,
    pub out_rate: f64,
    pub current_out: String,
    pub current_in: String,
}

fn dedupe(names: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in names {
        if !out.iter().any(|x| x == &n) {
            out.push(n);
        }
    }
    out
}

impl AudioEngine {
    pub fn new() -> Self {
        let host = cpal::default_host();
        let mut engine = Self {
            host,
            state: Arc::new(Mutex::new(MixState::new(48000.0))),
            main_stream: None,
            mon_stream: None,
            input_stream: None,
            out_devices: Vec::new(),
            in_devices: Vec::new(),
            out_rate: 48000.0,
            current_out: String::new(),
            current_in: String::new(),
        };
        engine.refresh_devices();
        engine
    }

    pub fn refresh_devices(&mut self) {
        let outs: Vec<String> = self
            .host
            .output_devices()
            .map(|ds| ds.filter_map(|d| d.name().ok()).collect())
            .unwrap_or_default();
        let ins: Vec<String> = self
            .host
            .input_devices()
            .map(|ds| ds.filter_map(|d| d.name().ok()).collect())
            .unwrap_or_default();
        self.out_devices = dedupe(outs);
        self.in_devices = dedupe(ins);
    }

    fn find_output(&self, name: &str) -> Option<Device> {
        let want = name.trim().to_lowercase();
        if want.is_empty() {
            return None;
        }
        let devices: Vec<Device> = self.host.output_devices().ok()?.collect();
        if let Some(d) = devices.iter().find(|d| d.name().map(|n| n.to_lowercase() == want).unwrap_or(false)) {
            return Some(d.clone());
        }
        devices
            .into_iter()
            .find(|d| {
                d.name()
                    .map(|n| {
                        let low = n.to_lowercase();
                        let a = &low[..low.len().min(20)];
                        let b = &want[..want.len().min(20)];
                        low.contains(b) || want.contains(a)
                    })
                    .unwrap_or(false)
            })
    }

    fn find_input(&self, name: &str) -> Option<Device> {
        let want = name.trim().to_lowercase();
        if want.is_empty() {
            return None;
        }
        let devices: Vec<Device> = self.host.input_devices().ok()?.collect();
        if let Some(d) = devices.iter().find(|d| d.name().map(|n| n.to_lowercase() == want).unwrap_or(false)) {
            return Some(d.clone());
        }
        devices.into_iter().find(|d| {
            d.name()
                .map(|n| {
                    let low = n.to_lowercase();
                    let short = &low[..low.len().min(20)];
                    let want_short = &want[..want.len().min(20)];
                    low.contains(want_short) || want.contains(short)
                })
                .unwrap_or(false)
        })
    }

    pub fn set_output(&mut self, name: &str) -> Result<String, String> {
        self.mon_stream = None;
        self.main_stream = None;
        let device = match self.find_output(name) {
            Some(d) => d,
            None => self
                .host
                .default_output_device()
                .ok_or_else(|| "aucune sortie audio par défaut".to_string())?,
        };
        let actual = device.name().unwrap_or_default();
        let supported = device.default_output_config().map_err(|e| format!("config sortie : {e}"))?;
        let format = supported.sample_format();
        let config: StreamConfig = supported.config();
        let channels = config.channels.max(1) as usize;
        let rate = config.sample_rate.0 as f64;
        {
            let mut st = self.state.lock().map_err(|_| "état audio verrouillé".to_string())?;
            st.out_rate = rate;
            st.main_voices.clear();
            st.mon_voices.clear();
            st.mic.clear();
        }
        self.out_rate = rate;
        let stream = build_output(&device, &config, format, self.state.clone(), channels, false)?;
        stream.play().map_err(|e| format!("lecture sortie : {e}"))?;
        self.main_stream = Some(stream);
        self.current_out = actual.clone();
        Ok(actual)
    }

    pub fn set_input(&mut self, input_name: &str, monitor_name: Option<&str>) -> Result<(), String> {
        self.input_stream = None;
        self.mon_stream = None;
        self.current_in.clear();
        if let Ok(mut st) = self.state.lock() {
            st.mic.clear();
        }
        if input_name.trim().is_empty() {
            return Ok(());
        }
        let device = self
            .find_input(input_name)
            .ok_or_else(|| format!("micro introuvable : {input_name}"))?;
        let actual_in = device.name().unwrap_or_default();
        let supported = device.default_input_config().map_err(|e| format!("config micro : {e}"))?;
        let format = supported.sample_format();
        let config: StreamConfig = supported.config();
        let channels = config.channels.max(1) as usize;
        let in_rate = config.sample_rate.0;
        let input = build_input(&device, &config, format, self.state.clone(), channels, in_rate)?;
        input.play().map_err(|e| format!("lecture micro : {e}"))?;
        self.input_stream = Some(input);
        self.current_in = actual_in;
        if let Some(mon_name) = monitor_name {
            if let Ok(mon_device) = self.choose_monitor(mon_name) {
                let mon_actual = mon_device.name().unwrap_or_default();
                if !mon_actual.eq_ignore_ascii_case(&self.current_out) {
                    if let Ok(sup) = mon_device.default_output_config() {
                        let mfmt = sup.sample_format();
                        let mcfg: StreamConfig = sup.config();
                        let mch = mcfg.channels.max(1) as usize;
                        if let Ok(mut st) = self.state.lock() {
                            st.mon_rate = mcfg.sample_rate.0 as f64;
                            st.mon_voices.clear();
                        }
                        if let Ok(stream) = build_output(&mon_device, &mcfg, mfmt, self.state.clone(), mch, true) {
                            if stream.play().is_ok() {
                                self.mon_stream = Some(stream);
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn choose_monitor(&self, name: &str) -> Result<Device, String> {
        if let Some(d) = self.find_output(name) {
            return Ok(d);
        }
        self.host
            .default_output_device()
            .ok_or_else(|| "aucune sortie par défaut".to_string())
    }

    pub fn stop_input(&mut self) {
        self.input_stream = None;
        self.mon_stream = None;
        self.current_in.clear();
        if let Ok(mut st) = self.state.lock() {
            st.mic.clear();
        }
    }

    pub fn has_input(&self) -> bool {
        self.input_stream.is_some()
    }

    pub fn has_monitor(&self) -> bool {
        self.mon_stream.is_some()
    }

    pub fn set_gains(&self, master: f32, kb: f32, mouse: f32, pad: f32) {
        if let Ok(mut st) = self.state.lock() {
            st.master = master.clamp(0.0, 1.0);
            st.kb = kb.clamp(0.0, 1.0);
            st.mouse = mouse.clamp(0.0, 1.0);
            st.pad = pad.clamp(0.0, 1.0);
        }
    }

    pub fn play_clip(&self, clip: &Clip, monitor: bool, gain: f32, src: GainSrc, pitch: f32) {
        if let Ok(mut st) = self.state.lock() {
            let mk = || Voice {
                samples: clip.samples.clone(),
                pos: 0.0,
                gain,
                src,
                pitch,
            };
            st.main_voices.push(mk());
            if monitor && self.mon_stream.is_some() {
                st.mon_voices.push(mk());
            }
        }
    }

    // ------------------------------------------------------------ ambiance (Mood)

    pub fn ambient_set(&self, key: &str, samples: Arc<Vec<f32>>, gain: f32) {
        if let Ok(mut st) = self.state.lock() {
            st.ambient_gain.insert(key.to_string(), gain.clamp(0.0, 1.0));
            if !st.ambient.iter().any(|a| a.key == key) {
                st.ambient.push(AmbientVoice {
                    key: key.to_string(),
                    samples,
                    pos_main: 0.0,
                    pos_mon: 0.0,
                });
            }
        }
    }

    pub fn ambient_remove(&self, key: &str) {
        if let Ok(mut st) = self.state.lock() {
            st.ambient.retain(|a| a.key != key);
            st.ambient_gain.remove(key);
        }
    }

    pub fn ambient_set_gain(&self, key: &str, gain: f32) {
        if let Ok(mut st) = self.state.lock() {
            st.ambient_gain.insert(key.to_string(), gain.clamp(0.0, 1.0));
        }
    }

    pub fn ambient_active(&self) -> Vec<String> {
        if let Ok(st) = self.state.lock() {
            st.ambient.iter().map(|a| a.key.clone()).collect()
        } else {
            Vec::new()
        }
    }
}
