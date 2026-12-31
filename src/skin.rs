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
    (
        "Catppuccin Blue",
        [0x1e1e2e, 0x181825, 0x313244, 0xcdd6f4, 0xa6adc8, 0x89b4fa],
    ),
    (
        "Kanagawa",
        [0x1f1f28, 0x16161d, 0x2a2a37, 0xdcd7ba, 0xa6a69c, 0x7e9cd8],
    ),
    (
        "Oxocarbon",
        [0x161616, 0x101010, 0x262626, 0xf2f4f8, 0x9ea5b0, 0x78a9ff],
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
    pub glass_edge: Hsla,
    pub glass_top: Hsla,
    pub glass_bot: Hsla,
    pub rim: Hsla,
    pub shade: Hsla,
    pub dark: bool,
    pub orbit: bool,
    pub transparent: bool,
    pub frost: bool,
    pub glow: bool,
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
pub fn window_background_for(prefs: &V) -> WindowBackgroundAppearance {
    let orbit = prefs["layout"].as_u64().unwrap_or(0) == 2;
    let transparent = prefs["transparent"].as_bool().unwrap_or(true);
    let frost = prefs["frost"].as_bool().unwrap_or(true);
    if !orbit || !transparent {
        WindowBackgroundAppearance::Opaque
    } else if frost {
        WindowBackgroundAppearance::Blurred
    } else {
        WindowBackgroundAppearance::Transparent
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

fn frost_tint(base: Hsla, fg: Hsla, mix: f32, alpha: f32) -> Hsla {
    let a = base.to_rgb();
    let b = fg.to_rgb();
    let mut c = Hsla::from(Rgba {
        r: a.r + (b.r - a.r) * mix,
        g: a.g + (b.g - a.g) * mix,
        b: a.b + (b.b - a.b) * mix,
        a: 1.0,
    });
    c.a = alpha;
    c
}

pub fn extract_tint(render: &RenderImage, dark: bool) -> Option<Hsla> {
    let bytes = render.as_bytes(0)?;
    let pixels = bytes.len() / 4;
    if pixels == 0 {
        return None;
    }
    let step = (pixels / 256).max(1);
    let mut sum_cos = 0.0f32;
    let mut sum_sin = 0.0f32;
    let mut sum_s = 0.0f32;
    let mut sum_l = 0.0f32;
    let mut weight = 0.0f32;
    for idx in (0..pixels).step_by(step) {
        let o = idx * 4;
        let a = bytes[o + 3];
        if a < 180 {
            continue;
        }
        // GPUI RenderImage stores BGRA8 bytes.
        let c = Hsla::from(Rgba {
            r: bytes[o + 2] as f32 / 255.0,
            g: bytes[o + 1] as f32 / 255.0,
            b: bytes[o] as f32 / 255.0,
            a: 1.0,
        });
        if c.s < 0.16 || c.l < 0.10 || c.l > 0.90 {
            continue;
        }
        let w = c.s * c.s * (1.0 - (c.l - 0.5).abs() * 1.35).max(0.1);
        let angle = c.h * std::f32::consts::TAU;
        sum_cos += angle.cos() * w;
        sum_sin += angle.sin() * w;
        sum_s += c.s * w;
        sum_l += c.l * w;
        weight += w;
    }
    if weight < 0.15 {
        return None;
    }
    let h = (sum_sin.atan2(sum_cos) / std::f32::consts::TAU).rem_euclid(1.0);
    let s = (sum_s / weight).clamp(0.48, 0.84);
    let l = if dark {
        (sum_l / weight).clamp(0.56, 0.72)
    } else {
        (sum_l / weight).clamp(0.38, 0.54)
    };
    Some(hsla(h, s, l, 1.0))
}

impl Deck {
    pub fn layout(&self) -> usize {
        (self.prefs["layout"].as_u64().unwrap_or(0) as usize).min(2)
    }
    pub fn scheme(&self) -> usize {
        (self.prefs["scheme"].as_u64().unwrap_or(0) as usize).min(COLORS.len() - 1)
    }
    pub fn transparent(&self) -> bool {
        self.prefs["transparent"].as_bool().unwrap_or(true)
    }
    pub fn frost(&self) -> bool {
        self.prefs["frost"].as_bool().unwrap_or(true)
    }
    pub fn opacity(&self) -> f32 {
        self.prefs["opacity"]
            .as_f64()
            .unwrap_or(0.80)
            .clamp(0.35, 0.98) as f32
    }
    pub fn glow(&self) -> bool {
        self.prefs["glow"].as_bool().unwrap_or(true)
    }
    pub fn reduce_motion(&self) -> bool {
        self.prefs["reduce_motion"] == true
    }
    pub fn restyle(&mut self, w: &mut Window, cx: &mut App) {
        let light = matches!(
            w.appearance(),
            WindowAppearance::Light | WindowAppearance::VibrantLight
        );
        self.light = light;
        w.set_background_appearance(window_background_for(&self.prefs));
        let mut pal = palette(self.scheme(), light);
        for (i, key) in ["base", "nav", "card", "fg", "dim", "accent"]
            .iter()
            .enumerate()
        {
            if let Some(v) = self.prefs["custom"][key].as_u64() {
                pal[i] = v as u32
            }
        }
        let [mut base, mut nav, mut card, fg, dim, accent] = pal.map(|c| Hsla::from(rgb(c)));
        self.logo = mark(accent);
        let dark = base.l < 0.5;
        let orbit = self.layout() == 2;
        let transparent = orbit && self.transparent();
        let frost = transparent && self.frost();
        let glow = self.glow();
        let line = fg.opacity(if dark { 0.095 } else { 0.11 });

        let (glass_edge, glass_top, glass_bot, rim, shade) = if frost {
            let alpha = self.opacity();
            // Frosted acrylic glass: subtle milky diffusion veil + crisp specular highlight
            base = frost_tint(base, fg, if dark { 0.025 } else { 0.14 }, alpha);
            let island_alpha = (alpha * 0.78).clamp(0.34, 0.88);
            nav = frost_tint(nav, fg, if dark { 0.045 } else { 0.22 }, island_alpha);
            card = frost_tint(
                card,
                fg,
                if dark { 0.05 } else { 0.18 },
                (alpha * 0.74).clamp(0.34, 0.86),
            );
            let edge = if dark {
                white().opacity(0.15)
            } else {
                white().opacity(0.72)
            };
            let top = frost_tint(
                nav,
                white(),
                if dark { 0.08 } else { 0.45 },
                (island_alpha + 0.04).min(0.92),
            );
            let bot = nav.opacity((island_alpha - 0.05).max(0.28));
            let rim = if dark {
                white().opacity(0.11)
            } else {
                white().opacity(0.78)
            };
            let shade = black().opacity(if dark { 0.34 } else { 0.12 });
            (edge, top, bot, rim, shade)
        } else if transparent {
            let alpha = self.opacity();
            // Clear transparency: crisp pure color tint without milky frosted sheen
            base.a = alpha;
            let island_alpha = (alpha * 0.72).clamp(0.26, 0.84);
            nav.a = island_alpha;
            card.a = (alpha * 0.68).clamp(0.28, 0.82);
            let edge = fg.opacity(if dark { 0.11 } else { 0.14 });
            let shade = black().opacity(if dark { 0.24 } else { 0.09 });
            (edge, nav, nav, transparent_black(), shade)
        } else {
            let edge = line;
            let shade = black().opacity(if dark { 0.22 } else { 0.08 });
            (edge, nav, nav, transparent_black(), shade)
        };

        let on = if accent.to_rgb().g > 0.65 || accent.l > 0.73 {
            rgb(0x10131a).into()
        } else {
            white()
        };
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
        theme.colors.primary_foreground = on;
        theme.colors.ring = accent.opacity(0.7);
        theme.colors.caret = accent;
        theme.colors.selection = accent.opacity(0.26);
        theme.colors.border = glass_edge;
        theme.colors.input = if transparent {
            glass_edge
        } else {
            fg.opacity(0.14)
        };
        theme.colors.muted = card;
        theme.colors.muted_foreground = dim;
        theme.colors.popover = if transparent { nav.opacity(0.94) } else { nav };
        theme.colors.popover_foreground = fg;
        theme.colors.title_bar = nav;
        theme.colors.title_bar_border = if transparent { glass_edge } else { line };
        theme.colors.scrollbar = transparent_black();
        theme.colors.scrollbar_thumb = fg.opacity(if dark { 0.18 } else { 0.22 });
        theme.colors.scrollbar_thumb_hover = accent.opacity(0.65);

        cx.set_global(Paint {
            base,
            nav,
            card,
            fg,
            dim,
            accent,
            line,
            on,
            glass_edge,
            glass_top,
            glass_bot,
            rim,
            shade,
            dark,
            orbit,
            transparent,
            frost,
            glow,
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
    assert_eq!(COLORS.len() % 2, 0);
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
#[::core::prelude::v1::test]
fn orbit_background_modes() {
    assert_eq!(
        window_background_for(&json!({"layout": 0})),
        WindowBackgroundAppearance::Opaque
    );
    assert_eq!(
        window_background_for(&json!({"layout": 2})),
        WindowBackgroundAppearance::Blurred
    );
    assert_eq!(
        window_background_for(&json!({"layout": 2, "transparent": true, "frost": false})),
        WindowBackgroundAppearance::Transparent
    );
    assert_eq!(
        window_background_for(&json!({"layout": 2, "transparent": false, "frost": true})),
        WindowBackgroundAppearance::Opaque
    );
}
