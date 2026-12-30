use super::*;
use std::fs;
fn file() -> std::path::PathBuf {
    glib::user_config_dir().join("groovefold-desktop/theme.json")
}
fn read() -> V {
    fs::read(file())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
fn color(v: &V, k: &str, fallback: &str) -> gtk::gdk::RGBA {
    gtk::gdk::RGBA::parse(field(v, k)).unwrap_or_else(|_| gtk::gdk::RGBA::parse(fallback).unwrap())
}
fn render(css: &gtk::CssProvider, v: &V, layout: Option<(&Panel, &Panel)>) {
    let rice = v["rice"] == true;
    if let Some((root, bar)) = layout {
        if rice {
            root.reorder_child_after(
                bar,
                root.last_child()
                    .filter(|w| w != bar)
                    .or_else(|| bar.prev_sibling())
                    .as_ref(),
            )
        } else {
            root.reorder_child_after(bar, None::<&gtk::Widget>)
        }
    }
    let mut style = include_str!("style.css").to_owned();
    if rice {
        let bg = color(v, "background", "#11111b");
        let fg = color(v, "text", "#cdd6f4");
        let accent = color(v, "accent", "#a6e3a1");
        let r = v["radius"].as_u64().unwrap_or(16).min(30);
        let gap = v["gap"].as_u64().unwrap_or(12).clamp(4, 24);
        style+=&format!("
 window, popover contents {{background:{bg};color:{fg};}}
 .side,.bar,.now,.art,entry,button:hover,.side button:hover {{background:alpha({fg},.065);}}
 .side,.bar,.now,.art,button,entry {{border-radius:{r}px;}}
 .side {{margin:{gap}px 0 0 {gap}px;padding:10px;}}
 .bar {{margin:{gap}px;padding:10px 16px;border:1px solid alpha({accent},.28);}}
 .tools,.hero,.track {{border:0;}}
 .page {{padding:{gap}px;}}
 .heading,.section,button:checked {{color:{accent};font-family:monospace;}}
 .hero {{background:linear-gradient(115deg,alpha({accent},.17),alpha({fg},.02));border-radius:{r}px;padding:18px;}}
 .track:nth-child(odd) {{background:alpha({fg},.03);border-radius:{r}px;}}
 button.primary,highlight {{background:{accent};color:{bg};}}
 ");
    }
    if !rice && v["light"] != true {
        style.push_str(include_str!("dark.css"));
    }
    css.load_from_data(&style)
}
thread_local! {static CSS:gtk::CssProvider=gtk::CssProvider::new();}
pub fn init(win: &gtk::ApplicationWindow) {
    CSS.with(|css| {
        gtk::style_context_add_provider_for_display(
            &gtk::prelude::WidgetExt::display(win),
            css,
            800,
        );
        render(css, &read(), None)
    })
}
pub fn brand(size: i32) -> Panel {
    let row = panel(true, size / 7);
    row.set_halign(gtk::Align::Start);
    row.set_tooltip_text(Some("Groovefold"));
    row.update_property(&[gtk::accessible::Property::Label("Groovefold")]);
    row.add_css_class("brand");
    paint_brand(&row, size, &read());
    row
}

fn paint_brand(row: &Panel, size: i32, settings: &V) {
    const RED: &str = include_str!("../design/icons/monogram/groovefold.svg");
    const ORBIT: &str = include_str!("../design/icons/monogram/groovefold-orbit.svg");
    const NAME: &str = include_str!("../design/icons/monogram/wordmark.svg");
    let (mark, ink) = if settings["rice"] == true {
        (ORBIT, color(settings, "text", "#cdd6f4").to_string())
    } else if settings["light"] == true {
        (RED, "#19191c".to_owned())
    } else {
        (RED, "#f5f5f7".to_owned())
    };
    clear(row);
    let name = NAME.replace("currentColor", &ink);
    for (svg, width) in [(mark, size), (name.as_str(), size * 7 / 2)] {
        let bytes = glib::Bytes::from(svg.as_bytes());
        let stream = gio::MemoryInputStream::from_bytes(&bytes);
        let Ok(px) = gtk::gdk_pixbuf::Pixbuf::from_stream_at_scale(
            &stream,
            width * 2,
            -1,
            true,
            None::<&gio::Cancellable>,
        ) else {
            clear(row);
            row.append(&label("Groovefold", "section"));
            return;
        };
        let image = gtk::DrawingArea::new();
        image.set_content_width(width);
        image.set_content_height((px.height() + 1) / 2);
        image.set_draw_func(move |_, ctx, _, _| {
            ctx.scale(0.5, 0.5);
            ctx.set_source_pixbuf(&px, 0., 0.);
            let _ = ctx.paint();
        });
        image.set_valign(gtk::Align::Center);
        row.append(&image);
    }
}

pub fn menu(root: &Panel, bar: &Panel, brand: &Panel) -> gtk::MenuButton {
    let v = read();
    CSS.with(|css| render(css, &v, Some((root, bar))));
    let btn = gtk::MenuButton::new();
    btn.set_icon_name("preferences-desktop-appearance-symbolic");
    btn.set_tooltip_text(Some("Оформление"));
    let pop = gtk::Popover::new();
    let box_ = panel(false, 10);
    box_.add_css_class("page");
    box_.append(&label("Оформление", "section"));
    let rice = gtk::CheckButton::with_label("Orbit   /   плеер снизу");
    rice.set_active(v["rice"] == true);
    box_.append(&rice);
    let light = gtk::CheckButton::with_label("Светлый режим Apple Music");
    light.set_active(v["light"] == true);
    light.set_sensitive(!rice.is_active());
    box_.append(&light);
    let mut colors = vec![];
    for (title, key, default) in [
        ("Фон", "background", "#11111b"),
        ("Текст", "text", "#cdd6f4"),
        ("Акцент", "accent", "#a6e3a1"),
    ] {
        let row = panel(true, 20);
        let l = label(title, "strong");
        l.set_hexpand(true);
        row.append(&l);
        let c = gtk::ColorButton::with_rgba(&color(&v, key, default));
        row.append(&c);
        box_.append(&row);
        colors.push((key, c));
    }
    let radius = scale(30., 190);
    radius.set_value(v["radius"].as_f64().unwrap_or(16.));
    box_.append(&label("Скругление", "dim"));
    box_.append(&radius);
    let gap = scale(24., 190);
    gap.set_range(4., 24.);
    gap.set_value(v["gap"].as_f64().unwrap_or(12.));
    box_.append(&label("Отступы", "dim"));
    box_.append(&gap);
    let msg = label("Apple Music по умолчанию", "dim");
    box_.append(&msg);
    let brand = brand.downgrade();
    let root = root.downgrade();
    let bar = bar.downgrade();
    let controls = (
        rice.downgrade(),
        light.downgrade(),
        radius.downgrade(),
        gap.downgrade(),
        colors
            .iter()
            .map(|(k, c)| (*k, c.downgrade()))
            .collect::<Vec<_>>(),
    );
    let update = Rc::new(move |refresh_brand: bool| {
        let (Some(root), Some(bar)) = (root.upgrade(), bar.upgrade()) else {
            return;
        };
        let (rice, light, radius, gap, colors) = &controls;
        let mut v = json!({
            "rice": rice.upgrade().unwrap().is_active(),
            "light": light.upgrade().unwrap().is_active(),
            "radius": radius.upgrade().unwrap().value() as u64,
            "gap": gap.upgrade().unwrap().value() as u64
        });
        for (key, c) in colors {
            v[*key] = json!(c.upgrade().unwrap().rgba().to_string())
        }
        if refresh_brand && let Some(row) = brand.upgrade() {
            paint_brand(&row, 32, &v);
        }
        CSS.with(|css| render(css, &v, Some((&root, &bar))));
        let path = file();
        msg.set_text(
            if fs::create_dir_all(path.parent().unwrap())
                .and_then(|_| fs::write(path, v.to_string()))
                .is_ok()
            {
                "Сохранено"
            } else {
                "Не удалось сохранить"
            },
        );
    });
    let u = update.clone();
    light.connect_toggled(move |_| u(true));
    let u = update.clone();
    rice.connect_toggled(move |b| {
        light.set_sensitive(!b.is_active());
        u(true)
    });
    for slider in [radius, gap] {
        let u = update.clone();
        slider.connect_value_changed(move |_| u(false));
    }
    for (key, c) in colors {
        let u = update.clone();
        c.connect_color_set(move |_| u(key == "text"));
    }
    pop.set_child(Some(&box_));
    btn.set_popover(Some(&pop));
    btn
}
#[cfg(test)]
pub fn preview(root: &Panel, bar: &Panel) {
    CSS.with(|css| render(css, &json!({"rice":true}), Some((root, bar))))
}
