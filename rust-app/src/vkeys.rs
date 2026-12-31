//! Correspondance touches virtuelles Windows -> noms de touches des sound packs Mechvibes.

const LETTERS: [&str; 26] = [
    "KeyA", "KeyB", "KeyC", "KeyD", "KeyE", "KeyF", "KeyG", "KeyH", "KeyI", "KeyJ", "KeyK", "KeyL", "KeyM", "KeyN",
    "KeyO", "KeyP", "KeyQ", "KeyR", "KeyS", "KeyT", "KeyU", "KeyV", "KeyW", "KeyX", "KeyY", "KeyZ",
];
const DIGITS: [&str; 10] = ["Digit0", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9"];
const FKEYS: [&str; 12] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"];
const NUMPAD: [&str; 10] = ["Numpad0", "Numpad1", "Numpad2", "Numpad3", "Numpad4", "Numpad5", "Numpad6", "Numpad7", "Numpad8", "Numpad9"];

/// vkCode -> nom de touche (format packs Mechvibes)
pub fn key_name(vk: u32) -> Option<&'static str> {
    match vk {
        0x41..=0x5A => Some(LETTERS[(vk - 0x41) as usize]),
        0x30..=0x39 => Some(DIGITS[(vk - 0x30) as usize]),
        0x70..=0x7B => Some(FKEYS[(vk - 0x70) as usize]),
        0x60..=0x69 => Some(NUMPAD[(vk - 0x60) as usize]),
        0x20 => Some("Space"),
        0x0D => Some("Enter"),
        0x08 => Some("Backspace"),
        0x09 => Some("Tab"),
        0x14 => Some("CapsLock"),
        0xA0 => Some("ShiftLeft"),
        0xA1 => Some("ShiftRight"),
        0xA2 => Some("ControlLeft"),
        0xA3 => Some("ControlRight"),
        0xA4 => Some("AltLeft"),
        0xA5 => Some("AltRight"),
        0x5B => Some("MetaLeft"),
        0x5C => Some("MetaRight"),
        0x1B => Some("Escape"),
        0xC0 => Some("Backquote"),
        0xBD => Some("Minus"),
        0xBB => Some("Equal"),
        0xDB => Some("BracketLeft"),
        0xDD => Some("BracketRight"),
        0xDC => Some("Backslash"),
        0xBA => Some("Semicolon"),
        0xDE => Some("Quote"),
        0xBC => Some("Comma"),
        0xBE => Some("Period"),
        0xBF => Some("Slash"),
        0x26 => Some("ArrowUp"),
        0x28 => Some("ArrowDown"),
        0x25 => Some("ArrowLeft"),
        0x27 => Some("ArrowRight"),
        0x2D => Some("Insert"),
        0x2E => Some("Delete"),
        0x24 => Some("Home"),
        0x23 => Some("End"),
        0x21 => Some("PageUp"),
        0x22 => Some("PageDown"),
        0x90 => Some("NumLock"),
        0x6B => Some("NumpadAdd"),
        0x6D => Some("NumpadSubtract"),
        0x6A => Some("NumpadMultiply"),
        0x6F => Some("NumpadDivide"),
        0x6E => Some("NumpadDecimal"),
        0x92 => Some("Pause"),
        0x2C => Some("PrintScreen"),
        0x91 => Some("ScrollLock"),
        0x5D => Some("ContextMenu"),
        _ => None,
    }
}

/// Libellé lisible pour l'affichage (français)
pub fn key_label(name: &str) -> String {
    match name {
        "Space" => "Espace".into(),
        "Enter" | "NumpadEnter" => "Entrée".into(),
        "Backspace" => "Retour".into(),
        "Tab" => "Tab".into(),
        "CapsLock" => "Verr. Maj".into(),
        "ShiftLeft" => "Maj G".into(),
        "ShiftRight" => "Maj D".into(),
        "ControlLeft" => "Ctrl G".into(),
        "ControlRight" => "Ctrl D".into(),
        "AltLeft" => "Alt G".into(),
        "AltRight" => "Alt D".into(),
        "MetaLeft" | "MetaRight" => "Windows".into(),
        "Escape" => "Échap".into(),
        "Backquote" => "`".into(),
        "Minus" => "-".into(),
        "Equal" => "=".into(),
        "BracketLeft" => "[".into(),
        "BracketRight" => "]".into(),
        "Backslash" => "\\".into(),
        "Semicolon" => ";".into(),
        "Quote" => "'".into(),
        "Comma" => ",".into(),
        "Period" => ".".into(),
        "Slash" => "/".into(),
        "ArrowUp" => "↑".into(),
        "ArrowDown" => "↓".into(),
        "ArrowLeft" => "←".into(),
        "ArrowRight" => "→".into(),
        "Insert" => "Inser".into(),
        "Delete" => "Suppr".into(),
        "Home" => "Début".into(),
        "End" => "Fin".into(),
        "PageUp" => "Pg préc.".into(),
        "PageDown" => "Pg suiv.".into(),
        "NumLock" => "Verr. Num".into(),
        "NumpadAdd" => "Num +".into(),
        "NumpadSubtract" => "Num -".into(),
        "NumpadMultiply" => "Num *".into(),
        "NumpadDivide" => "Num /".into(),
        "NumpadDecimal" => "Num .".into(),
        "PrintScreen" => "Impr. écran".into(),
        "ScrollLock" => "Arrêt défil".into(),
        "Pause" => "Pause".into(),
        "ContextMenu" => "Menu".into(),
        "MouseLeft" => "Clic gauche".into(),
        "MouseRight" => "Clic droit".into(),
        "MouseMiddle" => "Molette".into(),
        other => {
            if let Some(rest) = other.strip_prefix("Key") {
                if rest.len() == 1 {
                    return rest.to_string();
                }
            }
            if let Some(rest) = other.strip_prefix("Digit") {
                if rest.len() == 1 {
                    return rest.to_string();
                }
            }
            if let Some(rest) = other.strip_prefix("Numpad") {
                if rest.len() == 1 {
                    return format!("Num {rest}");
                }
            }
            other.to_string()
        }
    }
}

/// Groupe (utilisé pour la manette et le pack classic)
pub fn key_group(name: &str) -> &'static str {
    match name {
        "Space" => "space",
        "Enter" | "NumpadEnter" => "enter",
        "Backspace" => "backspace",
        _ => "keys",
    }
}
