use super::*;
use std::fs;

pub const LAYOUTS: [&str; 3] = ["Apple Music", "Spotify", "Orbit"];
// canvas, navigation, surface, foreground, secondary, highlight
pub const COLORS: &[(&str, [u32; 6])] = &[
    (
        "Apple Dark",
        [0x141416, 0x1c1c1f, 0x29292e, 0xf6f5f7, 0xaaa9b1, 0xff4968],
    ),
    (
        "Apple Light",
        [0xfdfdfd, 0xf3f3f6, 0xe9e9ee, 0x19191c, 0x666671, 0xd71641],
    ),
    (
        "Spotify",
        [0x111111, 0x070707, 0x242424, 0xffffff, 0xaaaaaa, 0x1ed760],
    ),
    (
        "Системная",
        [0x151925, 0x191e2c, 0x293044, 0xe9eef9, 0xa2aec6, 0x91bcff],
    ),
    (
        "Catppuccin Mocha",
        [0x1e1e2e, 0x181825, 0x313244, 0xcdd6f4, 0xa6adc8, 0xcba6f7],
    ),
    (
        "Catppuccin Latte",
        [0xeff1f5, 0xe6e9ef, 0xdce0e8, 0x4c4f69, 0x6c6f85, 0x8839ef],
    ),
    (
        "Gruvbox",
        [0x282828, 0x1d2021, 0x3c3836, 0xfbf1c7, 0xbdae93, 0xfabd2f],
    ),
    (
        "Gruvbox Light",
        [0xfbf1c7, 0xf2e5bc, 0xebdbb2, 0x3c3836, 0x665c54, 0xaf3a03],
    ),
    (
        "Nord",
        [0x2e3440, 0x252a34, 0x3b4252, 0xeceff4, 0xb0bccf, 0x88c0d0],
    ),
    (
        "Tokyo Night",
        [0x1a1b26, 0x16161e, 0x292e42, 0xc0caf5, 0x9aa5ce, 0x7aa2f7],
    ),
    (
        "Rosé Pine",
        [0x191724, 0x1f1d2e, 0x302d41, 0xe0def4, 0xaaa4bf, 0xebbcba],
    ),
    (
        "Dracula",
        [0x282a36, 0x21222c, 0x44475a, 0xf8f8f2, 0xb8bdd5, 0xff79c6],
    ),
    (
        "Everforest",
        [0x2d353b, 0x232a2e, 0x3d484d, 0xd3c6aa, 0xa7b0a2, 0xa7c080],
    ),
    (
        "Orbit Mint",
        [0x11111b, 0x171727, 0x292943, 0xe4e4fb, 0xaba8ce, 0xa6e3a1],
    ),
    (
        "Solarized",
        [0x002b36, 0x00212a, 0x073642, 0xeee8d5, 0x93a1a1, 0x2aa198],
    ),
];
#[derive(Clone, Copy)]
pub struct Paint {
    pub base: Hsla,
    pub nav: Hsla,
    pub card: Hsla,
    pub fg: Hsla,
    pub dim: Hsla,
    pub accent: Hsla,
    pub line: Hsla,
    pub on: Hsla,
}
impl Global for Paint {}
pub fn paint(cx: &App) -> Paint {
    *cx.global::<Paint>()
}
pub fn palette(i: usize, light: bool) -> [u32; 6] {
    if i == 3 && light {
        [0xf5f7fb, 0xebeef6, 0xe1e6f0, 0x1b2537, 0x546179, 0x305ec7]
    } else {
        COLORS[i].1
    }
}
pub fn path() -> std::path::PathBuf {
    dirs::config_dir()
        .unwrap_or_default()
        .join("groovefold-desktop/desktop.json")
}
pub fn read() -> V {
    fs::read(path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_else(|| json!({}))
}
pub fn save(v: &V) -> std::io::Result<()> {
    let p = path();
    fs::create_dir_all(p.parent().unwrap())?;
    fs::write(p, v.to_string())
}
impl Deck {
    pub fn layout(&self) -> usize {
        (self.prefs["layout"].as_u64().unwrap_or(0) as usize).min(2)
    }
    pub fn scheme(&self) -> usize {
        (self.prefs["scheme"].as_u64().unwrap_or(0) as usize).min(COLORS.len() - 1)
    }
    pub fn restyle(&mut self, w: &mut Window, cx: &mut App) {
        let light = matches!(
            w.appearance(),
            WindowAppearance::Light | WindowAppearance::VibrantLight
        );
        self.light = light;
        let mut pal = palette(self.scheme(), light);
        for (i, key) in ["base", "nav", "card", "fg", "dim", "accent"]
            .iter()
            .enumerate()
        {
            if let Some(v) = self.prefs["custom"][key].as_u64() {
                pal[i] = v as u32
            }
        }
        let [mut base, mut nav, card, fg, dim, accent] = pal.map(|c| Hsla::from(rgb(c)));
        self.logo = mark(accent);
        let dark = base.l < 0.5;
        let orbit = self.layout() == 2;
        if orbit {
            base.a = self.prefs["opacity"]
                .as_f64()
                .unwrap_or(0.82)
                .clamp(0.45, 1.0) as f32;
            nav.a = 0.63;
        }
        let on = if accent.to_rgb().g > 0.65 || accent.l > 0.73 {
            rgb(0x10131a).into()
        } else {
            white()
        };
        let line = fg.opacity(0.092);
        Theme::change(
            if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            Some(w),
            cx,
        );
        let theme = Theme::global_mut(cx);
        theme.tokens.background = transparent_black().into();
        theme.colors.background = base;
        theme.colors.foreground = fg;
        theme.colors.primary = accent;
        theme.colors.title_bar = nav;
        theme.colors.title_bar_border = line;
        cx.set_global(Paint {
            base,
            nav,
            card,
            fg,
            dim,
            accent,
            line,
            on,
        });
    }
    pub fn persist(&mut self) {
        if let Err(e) = save(&self.prefs) {
            self.message = e.to_string()
        }
    }
}

// Tint only the original gradient stops. The fold stays lighter than the grooves
// even for muted accents, and the SVG is built once per theme change.
fn tinted_mark(accent: Hsla) -> String {
    let mut svg = include_str!("../design/icons/monogram/groovefold.svg").to_string();
    let l = accent.l.clamp(0.34, 0.78);
    for (stop, shift, light) in [
        ("ff7565", 0.033, l + 0.12),
        ("ed2042", 0., l),
        ("920332", -0.025, l * 0.56),
        ("57052a", -0.04, l * 0.31),
        ("c40f43", -0.018, l * 0.74),
        ("ff9e59", 0.075, l + 0.14),
        ("fb3342", 0.02, l * 0.88),
        ("ffeabb", 0.095, 0.90),
    ] {
        let c = hsla(
            (accent.h + shift).rem_euclid(1.),
            accent.s,
            light.min(0.95),
            1.,
        )
        .to_rgb();
        let byte = |v: f32| (v * 255.).round() as u8;
        svg = svg.replace(
            &format!("#{}", stop),
            &format!("#{:02X}{:02X}{:02X}", byte(c.r), byte(c.g), byte(c.b)),
        )
    }
    svg
}
pub fn mark(accent: Hsla) -> Arc<Image> {
    Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        tinted_mark(accent).into_bytes(),
    ))
}
#[::core::prelude::v1::test]
fn logo_follows_accent() {
    for (_, colors) in COLORS {
        let svg = tinted_mark(rgb(colors[5]).into());
        assert!(!svg.contains("#ed2042"));
        assert!(svg.contains("url(#fold)"));
    }
    assert_ne!(
        tinted_mark(rgb(0x1ed760).into()),
        tinted_mark(rgb(0xff4968).into())
    );
}
