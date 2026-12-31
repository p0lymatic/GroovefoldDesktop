# AGENTS.md — Groovefold Desktop

This file defines mandatory design, UI, and engineering rules for all coding agents working in this repository. Violating the anti-slop rules below is treated as a regression.

## Product Direction

- **Product.** Native desktop music client for self-hosted Navidrome and Groovefold libraries (Rust + GPUI).
- **Character.** Tactile, quiet, album-first.
- **World.** Record sleeves, hi-fi stereo decks, and matte studio hardware — neutral surfaces where album artwork carries the color.
- **Moments.** Visual richness belongs strictly in two places: (1) crisp album artwork across the library, daily featured album, and fullscreen stage; (2) the fullscreen synchronized lyrics stream illuminating active words on a calm backdrop.
- **Signature.** Quiet hairlines, monospace numerals (`mono()`) for timecodes/counts/audio specs, the custom Groovefold folded-vinyl monogram (`design/icons/monogram/`), and the original sign-in vinyl sleeve artwork (`Deck::record` in `src/shell.rs`). Never replace or redraw the brand SVG files or the sign-in vinyl sleeve artwork.

## Hard Anti-Slop Prohibitions

Agents are **explicitly forbidden** from introducing any of the following AI-slop patterns:

1. **No glows, halos, or colored shadows.**
   - Never add colored `BoxShadow` glows (`accent.opacity(...)`, `ambient.opacity(...)`) to buttons, album covers, sidebar indicators, palette tiles, or cards.
   - Never add pulsing play-button halos or neon active indicators.
   - On dark themes, depth comes strictly from surface steps (`base` -> `nav` -> `card` -> `raised`) and 1px hairlines (`p.line`). Light themes may use small, soft neutral black shadows only.
2. **No blurred orbs, blobs, or decorative background shapes.**
   - Never place blurred radial orbs/blobs (`540px`/`280px` glowing circles) behind fullscreen or page content.
   - Never stamp decorative concentric rings, grids, or filler shapes into hero cards or panels.
3. **No fake glassmorphism.**
   - Orbit translucency uses flat translucent surfaces (`base.a`, `nav.a`, `card.a`) with a 1px hairline (`p.line`) and OS compositor blur (`WindowBackgroundAppearance::Blurred`).
   - Never add milky white gradients (`glass_top`/`glass_bot`), white specular inset rims (`inset: true`), or heavy 28px blurred drop shadows to islands or cards.
4. **No hue gradients or ambient color washes on chrome.**
   - Sidebars, headers, bottom docks, drawers, hero cards, and settings panels use flat neutral surfaces from `skin::Paint`.
   - Dynamic album-cover tinting (`p.album_tint`) is allowed **only** for the Fullscreen player backdrop (`src/fullscreen.rs`), never on main chrome.
5. **No emojis in the interface.**
   - Never use emoji as icons, status indicators, or label decoration. Use the bundled Lucide SVG icon set in `assets/icons/`.
6. **No uppercase tracked labels.**
   - Use sentence case everywhere (`"Альбом дня"`, `"Сейчас играет"`, `"Прямой эфир"`). Never write ALL CAPS section/eyebrow labels (`"АЛЬБОМ ДНЯ"`, `"СЕЙЧАС ИГРАЕТ"`).
   - Codec acronyms (`FLAC`, `OPUS`, `MP3`) stay uppercase as technical identifiers.
7. **No heavy bold weights or chaotic font sizes.**
   - Never use `FontWeight::BOLD` (700) or heavier in UI.
   - Use `400` (`text`), `500` (`medium`), and `600` (`semibold`) sparingly for top-level page/hero titles and the active fullscreen lyric line.
   - Never use fractional font sizes (`12.5`, `13.5`) or text smaller than `12px`.
8. **No pills on rectangular controls or metadata.**
   - Reserve `rounded_full()` strictly for circular icon-only play buttons, round artist avatars, toggle switches, and scrub bar tracks/thumbs.
   - Standard buttons, hero actions, segmented controls, badges, and retry buttons use the control radius (`8px` / `12px` outer).
9. **No sloppy or layout-thrashing animations.**
   - Never add looping animations (`repeat_synced`, rotation, pulse) on elements that are not live (e.g., idle login vinyl, static badges, play button halo).
   - Never use `SpringAnimation` on seek bars, volume sliders, opacity sliders, or toggle switches.
   - Never animate layout properties (`top`, `left`, `width`, `height`) for entrances, hovers, heart likes, or karaoke word lifts. Use short opacity fades (`<= 180ms`) only when genuinely helpful, and always honor `self.reduce_motion()`.

## Mandatory Design Tokens

### Spacing (Strict 4px Grid)
- Every margin, padding, gap, width, and fixed height must be on the 4px scale (`4, 8, 12, 16, 20, 24, 32, 40, 48, 64`). Only `2px` micro-nudges inside small controls (e.g., switch knob inset, active 2px accent bar) are permitted.
- Sidebar width: `224px` expanded, `56px` compact. Drawer width: `352px`.
- Title bar height: `64px` (Apple layout logged in), `52px` (Spotify/Orbit/login).
- Control heights: `28px` (compact inline), `32px` (default button/tab), `36px` (sidebar row, hero/page actions), `40px` (form submit).
- Page padding: `24px` desktop, `16px` narrow. Grid gap: `16px` horizontal, `20px` vertical.

### Nested Radii
- `4px`: keycaps, compact metadata tags.
- `8px`: buttons, inputs, sidebar rows, track rows, segmented tabs, cover art `< 120px`.
- `12px`: settings sections, genre cards, segmented control outer frames (`p_1` + `8px` inner), cover art `>= 120px`.
- `16px`: hero card, Orbit islands (`p_2` + `8px` inner rows).
- Always obey `inner_radius = outer_radius - padding` (minimum `4px`).

### Color Roles (`src/skin.rs`)
- Surfaces: `p.base`, `p.nav`, `p.card`, `p.raised`, hairline `p.line`.
- Text roles: `p.fg` (primary), `p.dim` (secondary), `p.muted` (timecodes, durations, counts, subtle meta).
- Accent: `p.accent` with WCAG-checked `p.on` foreground. Use accent sparingly: primary action button, active selection indicator, progress bar fill, and active playing track title.
- Icons inherit their text role (`p.dim` or `p.fg`), never custom accent colors on decorative labels or toggle rows.

### Type & Numbers (`src/shell.rs`)
- Scale: `12`, `13`, `14`, `16`, `20`, `24`, `32` (`28` allowed for Apple fullscreen lyrics).
- All timecodes (`time()`), track numbers, counts, percentages, sync offsets, keycaps, and audio specs (`format_badge()`) must use `mono(..., cx)`.
- Track numbers are plain right-aligned integers (`1`, `2`, `3`), never zero-padded (`01`, `02`).
- Durations `>= 1 hour` format as `H:MM:SS` (`1:35:29`), never `95:29`.

### Icons
- Lucide SVGs only (`assets/icons/`).
- Standard size: `16px` everywhere in chrome, nav, inputs, buttons, and rows (`20px`/`24px` only for large fullscreen transport controls; `32px` only for empty states).
- Drop decorative icons that repeat the label (e.g., no icon on `"Альбом дня"`, no disc icon on `"Альбом"` button, no decorative page-title icon).
- Match icons semantically (`"mic-2"` for artist links, `"radio"` for similar tracks, `"disc-3"` for albums).

### Copy & Layout
- UI copy is Russian, concise, sentence case, with no exclamation marks and no trailing periods on short strings (`"Выкл"`, not `"Выкл."`).
- Avoid mixed-language anglicisms (`"оверрайд"`, `"фоллбек"`, `"fullscreen"`, `"Orbit Stage"`).
- Always use a single space around middots: `" · "` (never `"   ·   "`, `"  •  "`, or multiple spaces).
- Use `plural_ru()` for Russian noun counts (`1 трек`, `2 трека`, `5 треков`, `31 трек`).
- Keep Album / Artist / Playlist detail pages unified inside `Deck::summary()` — never orphan the title above a bordered box or duplicate the Play/Queue/Shuffle action bar below it.

## Verification Before Finishing

Before finishing any UI or Rust change, always run:

```sh
cargo fmt --check
cargo test --locked
```

And audit your diff against every prohibition above (`BoxShadow`, `FontWeight::BOLD`, `SpringAnimation`, `rounded_full`, `linear_gradient`, off-grid `px(...)`, ALL CAPS strings).
