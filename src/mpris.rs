use super::*;
use glib::Variant;
use std::collections::BTreeMap;

const PATH: &str = "/org/mpris/MediaPlayer2";
const IFACE: &str = "org.mpris.MediaPlayer2.Player";
const XML: &str = r#"<node>
<interface name="org.mpris.MediaPlayer2">
<method name="Raise"/><method name="Quit"/>
<property name="CanQuit" type="b" access="read"/>
<property name="CanRaise" type="b" access="read"/>
<property name="HasTrackList" type="b" access="read"/>
<property name="Identity" type="s" access="read"/>
<property name="DesktopEntry" type="s" access="read"/>
<property name="SupportedUriSchemes" type="as" access="read"/>
<property name="SupportedMimeTypes" type="as" access="read"/>
</interface>
<interface name="org.mpris.MediaPlayer2.Player">
<method name="PlayPause"/><method name="Play"/><method name="Pause"/>
<method name="Next"/><method name="Previous"/><method name="Stop"/>
<method name="Seek"><arg type="x" direction="in"/></method>
<property name="Metadata" type="a{sv}" access="read"/>
<property name="PlaybackStatus" type="s" access="read"/>
<property name="Position" type="x" access="read"/>
<property name="CanGoNext" type="b" access="read"/>
<property name="CanGoPrevious" type="b" access="read"/>
<property name="CanPlay" type="b" access="read"/>
<property name="CanPause" type="b" access="read"/>
<property name="CanControl" type="b" access="read"/>
<property name="CanSeek" type="b" access="read"/>
</interface></node>"#;
fn property(key: &str) -> Variant {
    PLAYER.with_borrow(|slot| {
        let p = slot.as_ref();
        match key {
            "Identity" => "Groovefold".to_variant(),
            "DesktopEntry" => "io.github.p0lymatic.Groovefold".to_variant(),
            "SupportedUriSchemes" | "SupportedMimeTypes" => Vec::<String>::new().to_variant(),
            "HasTrackList" => false.to_variant(),
            "CanRaise" | "CanQuit" | "CanControl" => true.to_variant(),
            "PlaybackStatus" => match p {
                Some(p) if p.active && p.paused => "Paused",
                Some(p) if p.active => "Playing",
                _ => "Stopped",
            }
            .to_variant(),
            "Position" => ((p
                .filter(|p| p.active)
                .map_or(0., |p| p.audio.number("time-pos"))
                * 1e6) as i64)
                .to_variant(),
            "Metadata" => {
                let mut m = BTreeMap::new();
                if let Some(p) = p
                    && let Some(v) = p.queue.get(p.index)
                {
                    m.insert("xesam:title", name(v).to_variant());
                    m.insert("xesam:artist", vec![field(v, "artist")].to_variant());
                    m.insert("xesam:album", field(v, "album").to_variant());
                    m.insert(
                        "mpris:length",
                        ((v["duration"].as_f64().unwrap_or_default() * 1e6) as i64).to_variant(),
                    );
                    m.insert(
                        "mpris:trackid",
                        glib::variant::ObjectPath::try_from(format!("{PATH}/track/{}", p.index))
                            .unwrap()
                            .to_variant(),
                    );
                }
                m.to_variant()
            }
            _ => p.is_some_and(|p| !p.queue.is_empty()).to_variant(),
        }
    })
}
pub fn register(win: &gtk::ApplicationWindow) -> Result<(), glib::Error> {
    let bus = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>)?;
    let node = gio::DBusNodeInfo::for_xml(XML)?;
    for iface in node.interfaces() {
        let weak = win.downgrade();
        bus.register_object(PATH, iface)
            .property(|_, _, _, _, k| property(k))
            .method_call(move |_, _, _, _, method, args, reply| {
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
                reply.return_value(None)
            })
            .build()?;
    }
    gio::bus_own_name_on_connection(
        &bus,
        "org.mpris.MediaPlayer2.groovefold",
        gio::BusNameOwnerFlags::NONE,
        |_, _| {},
        |_, _| {},
    );
    let mut last = None;
    glib::timeout_add_local(Duration::from_millis(450), move || {
        let props = BTreeMap::from([
            ("PlaybackStatus", property("PlaybackStatus")),
            ("Metadata", property("Metadata")),
        ]);
        if last.as_ref() != Some(&props) {
            let args = (IFACE, &props, Vec::<String>::new()).to_variant();
            let _ = bus.emit_signal(
                None,
                PATH,
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
                Some(&args),
            );
            last = Some(props)
        }
        glib::ControlFlow::Continue
    });
    Ok(())
}
