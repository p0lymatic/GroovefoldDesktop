use super::*;
use gio::glib;
use std::cell::RefCell;

// Dispatch GLib callbacks on the UI thread, outside any mutable player borrow.
thread_local! {
 static COMMANDS:RefCell<Vec<(String,f64)>>=const{RefCell::new(Vec::new())};
 static STATUS:RefCell<Option<(V,usize,bool,bool,f64)>>=const{RefCell::new(None)};
}
fn property(key: &str) -> glib::Variant {
    STATUS.with_borrow(|p| {
        media::property(
            p.as_ref()
                .map(|(song, index, active, paused, position)| media::State {
                    song: (!song.is_null()).then_some(song),
                    index: *index,
                    active: *active,
                    paused: *paused,
                    position: *position,
                }),
            key,
        )
    })
}
pub fn init() -> Result<(), glib::Error> {
    media::register(property, |command, args| {
        let offset = if command == "Seek" {
            args.child_get::<i64>(0) as f64 / 1e6
        } else {
            0.
        };
        COMMANDS.with_borrow_mut(|q| q.push((command.into(), offset)))
    })
}
pub fn poll(deck: &mut Deck, cx: &mut Cx) {
    STATUS.with_borrow_mut(|slot| {
        *slot = deck.music.as_ref().map(|p| {
            (
                p.current().cloned().unwrap_or_default(),
                p.index,
                p.active,
                p.paused,
                p.position,
            )
        })
    });
    let context = glib::MainContext::default();
    for _ in 0..64 {
        if !context.iteration(false) {
            break;
        }
    }
    for (method, offset) in COMMANDS.take() {
        match method.as_str() {
            "Raise" => cx.activate(true),
            "Quit" => cx.quit(),
            "PlayPause" => deck.toggle(cx),
            "Next" => deck.step(1, cx),
            "Previous" => deck.step(-1, cx),
            _ => {
                if let Some(p) = deck.music.as_mut() {
                    match method.as_str() {
                        "Play" if !p.active || p.paused => deck.toggle(cx),
                        "Pause" if p.active => p.pause(true),
                        "Stop" => p.stop(),
                        "Seek" => p.seek((p.position + offset).clamp(0., p.duration.max(0.))),
                        _ => (),
                    }
                }
            }
        }
        cx.notify()
    }
}
