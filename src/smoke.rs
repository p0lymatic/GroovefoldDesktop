use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

fn wait_until(check: impl Fn(&Player) -> bool) {
    let ctx = glib::MainContext::default();
    for _ in 0..500 {
        while ctx.pending() {
            ctx.iteration(false);
        }
        if PLAYER.with_borrow(|p| check(p.as_ref().unwrap())) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10))
    }
    panic!("timeout")
}

#[test]
#[ignore = "requires GTK display and loopback"]
fn desktop() {
    init_locale();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/listen", server.local_addr().unwrap());
    std::thread::spawn(move || {
        for conn in server.incoming() {
            let mut conn = conn.unwrap();
            let req = BufReader::new(&conn)
                .lines()
                .map_while(Result::ok)
                .take_while(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
            let mut mime = "application/json";
            let body = if req.starts_with("GET /listen/rest/ping.view") {
                b"{}".to_vec()
            } else if req.starts_with("POST /listen/api/login ") {
                assert!(req.contains("X-Player: 1"));
                assert!(req.contains("Origin: http://127.0.0.1:"));
                b"{}".to_vec()
            } else {
                assert!(req.contains("groovefold=mock"), "{req}");
                if req.contains("/stream?") {
                    mime = "audio/wav";
                    let mut data=b"RIFF\x24\x7d\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\0\x7d\0\0".to_vec();
                    data.resize(32044, 0);
                    data
                } else if req.contains("getCoverArt") {
                    mime = "image/png";
                    let px = gtk::gdk_pixbuf::Pixbuf::new(
                        gtk::gdk_pixbuf::Colorspace::Rgb,
                        false,
                        8,
                        128,
                        128,
                    )
                    .unwrap();
                    px.fill(0x235566ff);
                    px.save_to_bufferv("png", &[]).unwrap()
                } else if req.contains("getAlbumList2") {
                    json!({"albumList2":{"album":vec![json!({"id":"1","coverArt":"abc","name":"Mock","artist":"Artist"});30]}}).to_string().into_bytes()
                } else {
                    json!({"album":{"song":[{"id":"test","title":"Silence","duration":2}]}})
                        .to_string()
                        .into_bytes()
                }
            };
            write!(conn,"HTTP/1.1 200 OK\r\nConnection: close\r\nSet-Cookie: groovefold=mock; HttpOnly\r\nContent-Type: {mime}\r\nContent-Length: {}\r\n\r\n",body.len()).unwrap();
            let _ = conn.write_all(&body);
        }
    });
    let api = Api::login(base, "test".into(), "test".into()).unwrap();
    gtk::init().unwrap();
    let app = gtk::Application::builder()
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>).unwrap();
    let win = gtk::ApplicationWindow::builder()
        .application(&app)
        .default_width(1140)
        .default_height(770)
        .build();
    theme::init(&win);
    let brand = theme::brand(32);
    assert!(brand.first_child().unwrap().is::<gtk::DrawingArea>());
    assert!(
        brand.measure(gtk::Orientation::Vertical, -1).1 <= 54,
        "{:?}",
        brand.measure(gtk::Orientation::Vertical, -1)
    );
    let mpris_test = std::env::var_os("TEST_PLAYERCTL").is_some();
    if mpris_test {
        mpris::register(&win).unwrap()
    }
    login(&win);
    win.present();
    enter(&win, api).unwrap();
    wait_until(|p| p.status.text().is_empty());
    wait_until(|p| {
        let hero = p.page.first_child().unwrap().next_sibling().unwrap();
        hero.first_child()
            .unwrap()
            .downcast::<gtk::Picture>()
            .unwrap()
            .paintable()
            .is_some()
    });
    wait_until(|_| PENDING.get() == 0);
    let root = win.child().unwrap().downcast::<Panel>().unwrap();
    let bar = root.first_child().unwrap().downcast::<Panel>().unwrap();
    theme::preview(&root, &bar);
    assert_eq!(root.last_child().unwrap(), bar);
    with(|p| p.go("Mock", "getAlbum?id=1"));
    wait_until(|p| p.status.text().is_empty());
    with(|p| {
        let controls = p.page.last_child().unwrap().prev_sibling().unwrap();
        let b = controls
            .first_child()
            .unwrap()
            .downcast::<Button>()
            .unwrap();
        glib::idle_add_local_once(move || b.emit_clicked());
    });
    wait_until(|p| p.audio.number("time-pos") > 0.);
    if mpris_test {
        let cmd = std::thread::spawn(|| {
            for args in [vec!["metadata", "title"], vec!["pause"]] {
                let out = std::process::Command::new("playerctl")
                    .args(["-p", "groovefold"])
                    .args(&args)
                    .output()
                    .unwrap();
                assert!(out.status.success(), "{:?}", out);
                if args.len() == 2 {
                    assert_eq!(out.stdout, b"Silence\n");
                }
            }
        });
        wait_until(|_| cmd.is_finished());
        cmd.join().unwrap();
    } else {
        with(Player::toggle)
    }
    with(|p| {
        assert!(p.paused);
        p.go("Очередь", "queue");
        assert_eq!(p.queue.len(), 1)
    });
    println!(
        "{}",
        std::fs::read_to_string("/proc/self/smaps_rollup")
            .unwrap()
            .lines()
            .filter(|l| l.starts_with("Rss") || l.starts_with("Private") || l.starts_with("Pss:"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    PLAYER.take();
    win.close()
}

#[test]
#[ignore = "requires a test account; reads the password on stdin"]
fn live_library() {
    let mut password = String::new();
    std::io::stdin().read_line(&mut password).unwrap();
    let api = Api::login(
        std::env::var("GF_SERVER").unwrap(),
        std::env::var("GF_USER").unwrap(),
        password.trim_end_matches(['\r', '\n']).to_owned(),
    )
    .unwrap();
    println!(
        "signed in via {}",
        if api.cookie.is_empty() {
            "Navidrome"
        } else {
            "Groovefold"
        }
    );
    let albums = api
        .request("getAlbumList2?type=newest&size=1", None)
        .unwrap();
    let album = &albums["albumList2"]["album"][0];
    let detail = api
        .request(&format!("getAlbum?id={}", encode(field(album, "id"))), None)
        .unwrap();
    let song = &detail["album"]["song"][0];
    assert!(!field(song, "id").is_empty());
    println!("catalog ok");
    let audio = Audio::new(&api.cookie).unwrap();
    audio.cmd(&[
        "loadfile",
        &api.url(&format!("stream?id={}", encode(field(song, "id")))),
        "replace",
    ]);
    for _ in 0..200 {
        if audio.number("time-pos") > 0. {
            break;
        }
        if audio.ended().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let played = audio.number("time-pos") > 0.;
    drop(audio);
    api.request("logout", Some(json!({}))).unwrap();
    assert!(played, "no playback");
}
