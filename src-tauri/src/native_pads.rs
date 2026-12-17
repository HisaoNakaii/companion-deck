//! Linux SDL input. Keep the library, IDs and handles on a single worker.
//! The WebView never receives pointers or opens devices.
use libloading::Library;
use serde::Serialize;
use std::{
    ffi::{c_char, c_void, CStr},
    path::Path,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pad {
    pub name: String,
    pub instance: u32,
    pub axes: [f32; 4],
    pub buttons: [f32; 17],
    pub steam: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
pub struct Snapshot {
    pub pads: Vec<Pad>,
    pub message: String,
}

type Handle = *mut c_void;
// Function signatures follow SDL 3.2 SDL_gamepad.h. Keep the library loaded
// for the entire lifetime of the function table and all opened handles.
macro_rules! bindings {
    ($($name:ident ($($arg:ty),*) -> $res:ty;)+) => {
        #[allow(non_snake_case)]
        struct Api { $($name: unsafe extern "C" fn($($arg),*) -> $res,)+ _lib:Library }
        impl Api {
            unsafe fn load(path:&Path)->Result<Self,libloading::Error>{
                let lib=Library::new(path)?;
                Ok(Self { $($name:*lib.get(concat!(stringify!($name),"\0").as_bytes())?,)+ _lib:lib })
            }
        }
    }
}
bindings! {
    SDL_InitSubSystem(u32)->bool;
    SDL_QuitSubSystem(u32)->();
    SDL_GetError()->*const c_char;
    SDL_SetHint(*const c_char,*const c_char)->bool;
    SDL_SetGamepadEventsEnabled(bool)->();
    SDL_SetJoystickEventsEnabled(bool)->();
    SDL_UpdateGamepads()->();
    SDL_GetGamepads(*mut i32)->*mut u32;
    SDL_free(Handle)->();
    SDL_OpenGamepad(u32)->Handle;
    SDL_CloseGamepad(Handle)->();
    SDL_GamepadConnected(Handle)->bool;
    SDL_GetGamepadName(Handle)->*const c_char;
    SDL_GetGamepadSteamHandle(Handle)->u64;
    SDL_GetGamepadAxis(Handle,i32)->i16;
    SDL_GetGamepadButton(Handle,i32)->bool;
}
const GAMEPAD: u32 = 0x2000;
struct OpenPad {
    handle: Handle,
    state: Pad,
}
pub struct Reader {
    api: Api,
    open: Vec<OpenPad>,
    next_scan: Instant,
    message: String,
}
fn diagnosis() -> String {
    match std::fs::read_dir("/dev/input"){
        Err(e) if e.kind()==std::io::ErrorKind::PermissionDenied => "Linux denied access to /dev/input. Check Flatpak input permissions.",
        Ok(entries) => {
            if entries.filter_map(Result::ok).any(|e|e.file_name().as_encoded_bytes().starts_with(b"event")) {
                "Input devices visible, but SDL found no gamepad. Check the Steam Gamepad layout and device access."
            } else { "No input events visible. Check Flatpak input access and version (1.15.6 or newer)." }
        },
        _ => "No Linux input devices visible. Check Flatpak input access and version (1.15.6 or newer).",
    }.into()
}
impl Reader {
    pub fn new(path: &Path) -> Result<Self, String> {
        unsafe {
            let api = Api::load(path).map_err(|e| format!("SDL3 unavailable: {e}"))?;
            (api.SDL_SetHint)(c"SDL_JOYSTICK_DISABLE_UDEV".as_ptr(), c"1".as_ptr());
            if !(api.SDL_InitSubSystem)(GAMEPAD) {
                return Err(format!(
                    "SDL3 initialization failed: {}",
                    CStr::from_ptr((api.SDL_GetError)()).to_string_lossy()
                ));
            }
            (api.SDL_SetJoystickEventsEnabled)(false);
            (api.SDL_SetGamepadEventsEnabled)(false);
            Ok(Self {
                api,
                open: vec![],
                next_scan: Instant::now(),
                message: String::new(),
            })
        }
    }
    unsafe fn scan(&mut self) {
        let a = &self.api;
        self.next_scan = Instant::now() + Duration::from_millis(400);
        let mut count = 0;
        let ids = (a.SDL_GetGamepads)(&mut count);
        if ids.is_null() {
            self.message = format!(
                "SDL scan failed: {}",
                CStr::from_ptr((a.SDL_GetError)()).to_string_lossy()
            );
            return;
        }
        let mut error = None;
        for &id in std::slice::from_raw_parts(ids, count as usize) {
            if self.open.iter().any(|p| p.state.instance == id) {
                continue;
            }
            let h = (a.SDL_OpenGamepad)(id);
            if h.is_null() {
                error = Some(format!(
                    "Can't open gamepad: {}",
                    CStr::from_ptr((a.SDL_GetError)()).to_string_lossy()
                ));
                continue;
            }
            let name = (a.SDL_GetGamepadName)(h);
            let name = if name.is_null() {
                "Gamepad".into()
            } else {
                CStr::from_ptr(name).to_string_lossy().into_owned()
            };
            let steam = (a.SDL_GetGamepadSteamHandle)(h) != 0
                || name.to_ascii_lowercase().contains("steam virtual");
            self.open.push(OpenPad {
                handle: h,
                state: Pad {
                    name,
                    instance: id,
                    axes: [0.; 4],
                    buttons: [0.; 17],
                    steam,
                },
            });
        }
        (a.SDL_free)(ids.cast());
        self.message = error.unwrap_or_else(|| {
            if self.open.is_empty() {
                diagnosis()
            } else {
                "SDL3 · Native Linux input".into()
            }
        });
    }
    pub fn read(&mut self) -> Snapshot {
        unsafe {
            let a = &self.api;
            (a.SDL_UpdateGamepads)();
            self.open.retain(|pad| {
                if (a.SDL_GamepadConnected)(pad.handle) {
                    true
                } else {
                    (a.SDL_CloseGamepad)(pad.handle);
                    false
                }
            });
            if Instant::now() >= self.next_scan {
                self.scan()
            }
            let a = &self.api;
            for pad in &mut self.open {
                let h = pad.handle;
                for (i, v) in pad.state.axes.iter_mut().enumerate() {
                    let raw = (a.SDL_GetGamepadAxis)(h, i as i32);
                    *v = raw as f32 / if raw < 0 { 32768. } else { 32767. };
                }
                // Convert SDL's physical button order to the Web standard
                // consumed by the existing XUSB encoder. Triggers are analog.
                for (i, button) in [0, 1, 2, 3, 9, 10, -1, -1, 4, 6, 7, 8, 11, 12, 13, 14, 5]
                    .into_iter()
                    .enumerate()
                {
                    pad.state.buttons[i] = if button < 0 {
                        (a.SDL_GetGamepadAxis)(h, i as i32 - 2).max(0) as f32 / 32767.
                    } else {
                        (a.SDL_GetGamepadButton)(h, button) as u8 as f32
                    };
                }
            }
        }
        Snapshot {
            pads: self.open.iter().map(|p| p.state.clone()).collect(),
            message: self.message.clone(),
        }
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        unsafe {
            for pad in self.open.drain(..) {
                (self.api.SDL_CloseGamepad)(pad.handle)
            }
            (self.api.SDL_QuitSubSystem)(GAMEPAD);
        }
    }
}
