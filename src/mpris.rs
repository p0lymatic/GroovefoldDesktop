use super::*;
fn property(key: &str) -> glib::Variant {
    PLAYER.with_borrow(|slot| {
        media::property(
            slot.as_ref().map(|p| media::State {
                song: p.queue.get(p.index),
                position: p.audio.number("time-pos"),
                active: p.active,
                paused: p.paused,
                index: p.index,
            }),
            key,
        )
    })
}
pub fn register(win: &gtk::ApplicationWindow) -> Result<(), glib::Error> {
    let weak = win.downgrade();
    media::register(property, move |method, args| {
        if let Some(w) = weak.upgrade() {
            match method {
                "Raise" => w.present(),
                "Quit" => w.close(),
                _ => with(|p| match method {
                    "PlayPause" => p.toggle(),
                    "Play" if !p.active || p.paused => p.toggle(),
                    "Pause" if p.active => p.pause(true),
                    "Stop" => {
                        p.audio.cmd(&["stop"]);
                        p.active = false;
                        p.pause(true)
                    }
                    "Next" => p.step(1),
                    "Previous" => p.step(-1),
                    "Seek" if p.active => p.audio.cmd(&[
                        "seek",
                        &(args.child_get::<i64>(0) as f64 / 1e6).to_string(),
                        "relative",
                    ]),
                    _ => (),
                }),
            }
        }
    })
}
