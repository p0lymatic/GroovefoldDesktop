use std::ffi::{CString, c_char, c_void};
type Handle = *mut c_void;
#[repr(C)]
struct Event {
    id: i32,
    error: i32,
    userdata: u64,
    data: Handle,
}
#[link(name = "mpv")]
unsafe extern "C" {
    fn mpv_create() -> Handle;
    fn mpv_initialize(h: Handle) -> i32;
    fn mpv_set_option_string(h: Handle, k: *const c_char, v: *const c_char) -> i32;
    fn mpv_command_async(h: Handle, id: u64, a: *const *const c_char) -> i32;
    fn mpv_get_property(h: Handle, k: *const c_char, f: i32, v: Handle) -> i32;
    fn mpv_wait_event(h: Handle, t: f64) -> *const Event;
    fn mpv_terminate_destroy(h: Handle);
}
pub struct Audio(Handle);
impl Audio {
    pub fn new(cookie: &str) -> Result<Self, String> {
        // The handle stays on the GTK thread and owns all options after each call.
        unsafe {
            let h = mpv_create();
            if h.is_null() {
                return Err("Не удалось создать аудиоплеер libmpv".into());
            }
            let audio = Self(h);
            for (k, v) in [
                ("vid", "no"),
                #[cfg(test)]
                ("ao", "null"),
                ("audio-display", "no"),
                ("ytdl", "no"),
                ("demuxer-max-bytes", "4MiB"),
                ("demuxer-max-back-bytes", "1MiB"),
                ("network-timeout", "12"),
                ("tls-verify", "yes"),
                ("http-header-fields", &format!("Cookie: {cookie}")),
            ] {
                if cookie.is_empty() && k == "http-header-fields" {
                    continue;
                }
                let value = CString::new(v).map_err(|_| "Недопустимый заголовок аудиопотока")?;
                if mpv_set_option_string(h, CString::new(k).unwrap().as_ptr(), value.as_ptr()) < 0 {
                    return Err(format!("libmpv не поддерживает параметр {k}"));
                }
            }
            if mpv_initialize(h) < 0 {
                return Err("Ошибка инициализации libmpv".into());
            }
            Ok(audio)
        }
    }
    pub fn cmd(&self, args: &[&str]) {
        let strings: Vec<_> = args.iter().map(|s| CString::new(*s).unwrap()).collect();
        let mut p: Vec<_> = strings.iter().map(|s| s.as_ptr()).collect();
        p.push(std::ptr::null());
        unsafe {
            mpv_command_async(self.0, 0, p.as_ptr());
        }
    }
    pub fn number(&self, k: &str) -> f64 {
        let mut v = 0f64;
        unsafe {
            mpv_get_property(
                self.0,
                CString::new(k).unwrap().as_ptr(),
                5,
                (&mut v as *mut f64).cast(),
            );
        }
        v
    }
    pub fn ended(&self) -> Option<bool> {
        unsafe {
            loop {
                let e = &*mpv_wait_event(self.0, 0.);
                match e.id {
                    0 => return None,
                    // mpv_event_end_file starts with an integer reason. Ignore replacements.
                    7 if !e.data.is_null() => match *e.data.cast::<i32>() {
                        0 => return Some(true),
                        4 => return Some(false),
                        _ => (),
                    },
                    5 if e.error < 0 => return Some(false),
                    _ => (),
                }
            }
        }
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        unsafe { mpv_terminate_destroy(self.0) }
    }
}
#[test]
fn init() {
    let a = Audio::new("test=x").unwrap();
    a.cmd(&["stop"]);
    assert_eq!(a.number("time-pos"), 0.);
}
