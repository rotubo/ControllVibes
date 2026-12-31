//! Thèmes de l'application (galerie + couleur d'accent personnalisée).

use eframe::egui::Color32;

#[derive(Clone, Copy)]
pub struct Palette {
    pub id: &'static str,
    pub name: &'static str,
    pub bg: u32,
    pub panel: u32,
    pub card: u32,
    pub ink: u32,
    pub soft: u32,
    pub rule: u32,
    pub accent: u32,
    pub accent_dark: u32,
    pub moss: u32,
    pub gold: u32,
    pub cream: u32,
    pub selected: u32,
    pub hover: u32,
    pub dark: bool,
}

pub const THEMES: &[Palette] = &[
    Palette {
        id: "default",
        name: "Défaut",
        bg: 0xf4efe6,
        panel: 0xf9f4ea,
        card: 0xfbf7ef,
        ink: 0x2a2622,
        soft: 0x7a7066,
        rule: 0xddd3c0,
        accent: 0xb0532c,
        accent_dark: 0x8e3f1e,
        moss: 0x5c6b3a,
        gold: 0xb08640,
        cream: 0xfff7ec,
        selected: 0xeadcc4,
        hover: 0xf4ecdc,
        dark: false,
    },
    Palette {
        id: "midnight-blue",
        name: "Bleu minuit",
        bg: 0x0f1724,
        panel: 0x131c2e,
        card: 0x1a2438,
        ink: 0xe9eef7,
        soft: 0x9fb0c8,
        rule: 0x2a3a55,
        accent: 0x4f8cff,
        accent_dark: 0x3a6fd8,
        moss: 0x6fbf8b,
        gold: 0xe2b45a,
        cream: 0xf5f9ff,
        selected: 0x22324e,
        hover: 0x1b2a44,
        dark: true,
    },
    Palette {
        id: "rainy-cafe",
        name: "Café pluvieux",
        bg: 0x2a211d,
        panel: 0x322722,
        card: 0x3c2f29,
        ink: 0xf1e6d8,
        soft: 0xb7a390,
        rule: 0x4e3f37,
        accent: 0xd98b4a,
        accent_dark: 0xb06a30,
        moss: 0x8fa36a,
        gold: 0xe0b060,
        cream: 0x1f1714,
        selected: 0x4a3a31,
        hover: 0x3a2e28,
        dark: true,
    },
    Palette {
        id: "retro-beige",
        name: "Rétro beige",
        bg: 0xe8dcc3,
        panel: 0xf0e6d2,
        card: 0xf6eedb,
        ink: 0x3a2f1f,
        soft: 0x7c6c52,
        rule: 0xcfbf9f,
        accent: 0x9c6b2f,
        accent_dark: 0x7a5222,
        moss: 0x6b6b3a,
        gold: 0xb08640,
        cream: 0xfff8ea,
        selected: 0xe0cfa9,
        hover: 0xefe3c8,
        dark: false,
    },
    Palette {
        id: "rgb-night",
        name: "Nuit RGB",
        bg: 0x0c0c12,
        panel: 0x111118,
        card: 0x17171f,
        ink: 0xf2f2fa,
        soft: 0xa0a0b8,
        rule: 0x2a2a3a,
        accent: 0xff4d8d,
        accent_dark: 0xd63372,
        moss: 0x3ee6c1,
        gold: 0xffd166,
        cream: 0x1a0d14,
        selected: 0x2a1a2a,
        hover: 0x1b1b26,
        dark: true,
    },
];

pub fn parse_hex(hex: &str) -> Option<u32> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() == 6 {
        u32::from_str_radix(h, 16).ok()
    } else {
        None
    }
}

fn cmp(hex: u32) -> Color32 {
    Color32::from_rgb(((hex >> 16) & 0xff) as u8, ((hex >> 8) & 0xff) as u8, (hex & 0xff) as u8)
}

impl Palette {
    pub fn bg(&self) -> Color32 {
        cmp(self.bg)
    }
    pub fn panel(&self) -> Color32 {
        cmp(self.panel)
    }
    pub fn card(&self) -> Color32 {
        cmp(self.card)
    }
    pub fn ink(&self) -> Color32 {
        cmp(self.ink)
    }
    pub fn soft(&self) -> Color32 {
        cmp(self.soft)
    }
    pub fn rule(&self) -> Color32 {
        cmp(self.rule)
    }
    pub fn accent(&self) -> Color32 {
        cmp(self.accent)
    }
    pub fn accent_dark(&self) -> Color32 {
        cmp(self.accent_dark)
    }
    pub fn moss(&self) -> Color32 {
        cmp(self.moss)
    }
    pub fn gold(&self) -> Color32 {
        cmp(self.gold)
    }
    pub fn cream(&self) -> Color32 {
        cmp(self.cream)
    }
    pub fn selected(&self) -> Color32 {
        cmp(self.selected)
    }
    pub fn hover(&self) -> Color32 {
        cmp(self.hover)
    }
    pub fn swatches(&self) -> [Color32; 5] {
        [self.bg(), self.card(), self.soft(), self.accent(), self.moss()]
    }
}

pub fn resolve(theme_id: &str, custom_accent: &str) -> Palette {
    let mut p = *THEMES.iter().find(|t| t.id == theme_id).unwrap_or(&THEMES[0]);
    if let Some(hex) = parse_hex(custom_accent) {
        p.accent = hex;
        // assombrit l'accent pour le survol
        let r = ((hex >> 16) & 0xff) as f32 * 0.78;
        let g = ((hex >> 8) & 0xff) as f32 * 0.78;
        let b = (hex & 0xff) as f32 * 0.78;
        p.accent_dark = ((r as u32) << 16) | ((g as u32) << 8) | b as u32;
    }
    p
}

/// Couleurs proposées dans « Personnaliser » (couleur d'accent)
pub const ACCENTS: &[(&str, &str)] = &[
    ("Brique", "#b0532c"),
    ("Bleu nuit", "#4f8cff"),
    ("Menthe", "#2fa37a"),
    ("Ambre", "#d99b2b"),
    ("Prune", "#8a4f9e"),
    ("Rose vif", "#ff4d8d"),
    ("Turquoise", "#2ec4c4"),
    ("Olive", "#6b8e23"),
    ("Rouge", "#c0392b"),
    ("Ardoise", "#5b6b7f"),
    ("Corail", "#ff6f61"),
    ("Or", "#c9a227"),
];
