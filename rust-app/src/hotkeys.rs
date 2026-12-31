//! Écoute globale du clavier et de la souris sous Windows (low-level hooks).

use std::collections::HashSet;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread;

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, SetWindowsHookExW, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONDOWN,
    WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use crate::vkeys::key_name;

pub enum RawEvent {
    KeyDown(&'static str),
    KeyUp(&'static str),
    MouseDown(&'static str),
    MouseUp(&'static str),
    MuteHotkey,
}

static SENDER: OnceLock<Sender<RawEvent>> = OnceLock::new();
static PRESSED: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();

pub struct Hooks {
    rx: Receiver<RawEvent>,
}

impl Hooks {
    pub fn start() -> Option<Self> {
        let (tx, rx) = channel();
        if SENDER.set(tx).is_err() {
            return None;
        }
        PRESSED.get_or_init(|| Mutex::new(HashSet::new()));
        thread::Builder::new()
            .name("cv-hooks".into())
            .spawn(|| unsafe {
                let hmod = GetModuleHandleW(std::ptr::null());
                let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_proc), hmod, 0);
                let ms = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hmod, 0);
                if kb.is_null() || ms.is_null() {
                    eprintln!("hooks: échec d'installation ({:?})", std::io::Error::last_os_error());
                }
                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
                if !kb.is_null() {
                    UnhookWindowsHookEx(kb);
                }
                if !ms.is_null() {
                    UnhookWindowsHookEx(ms);
                }
            })
            .ok()?;
        Some(Self { rx })
    }

    pub fn poll(&self) -> Vec<RawEvent> {
        self.rx.try_iter().collect()
    }
}

fn send(ev: RawEvent) {
    if let Some(tx) = SENDER.get() {
        let _ = tx.send(ev);
    }
}

unsafe extern "system" fn kb_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let kb = *(lparam as *const KBDLLHOOKSTRUCT);
        let vk = kb.vkCode;
        let flags = wparam as u32;
        let down = flags == WM_KEYDOWN || flags == WM_SYSKEYDOWN;
        let up = flags == WM_KEYUP || flags == WM_SYSKEYUP;
        if down && vk == 0x4D {
            // Ctrl+Alt+M : couper / remettre tous les sons
            let ctrl = (GetAsyncKeyState(0x11) as u16 & 0x8000) != 0;
            let alt = (GetAsyncKeyState(0x12) as u16 & 0x8000) != 0;
            if ctrl && alt {
                send(RawEvent::MuteHotkey);
                return 1;
            }
        }
        if let Some(name) = key_name(vk) {
            let mutex = PRESSED.get().unwrap();
            if let Ok(mut pressed) = mutex.lock() {
                if down {
                    if pressed.insert(vk) {
                        drop(pressed);
                        send(RawEvent::KeyDown(name));
                    }
                } else if up {
                    if pressed.remove(&vk) {
                        drop(pressed);
                        send(RawEvent::KeyUp(name));
                    }
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam as u32;
        let (name, down) = match msg {
            WM_LBUTTONDOWN => (Some("MouseLeft"), true),
            WM_LBUTTONUP => (Some("MouseLeft"), false),
            WM_RBUTTONDOWN => (Some("MouseRight"), true),
            WM_RBUTTONUP => (Some("MouseRight"), false),
            WM_MBUTTONDOWN => (Some("MouseMiddle"), true),
            WM_MBUTTONUP => (Some("MouseMiddle"), false),
            _ => (None, false),
        };
        if let Some(name) = name {
            if down {
                send(RawEvent::MouseDown(name));
            } else {
                send(RawEvent::MouseUp(name));
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}
