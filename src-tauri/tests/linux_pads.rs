#![cfg(target_os = "linux")]
#[path = "../src/native_pads.rs"]
mod native_pads;
use libloading::Library;
use std::{ffi::c_void, path::Path, time::Duration};
#[test]
fn virtual_gamepad() {
    let path = Path::new("platform/linux/libSDL3.so.0");
    let mut reader = native_pads::Reader::new(path).unwrap();
    unsafe {
        let lib = Library::new(path).unwrap();
        let attach = lib
            .get::<unsafe extern "C" fn(*const u64) -> u32>(b"SDL_AttachVirtualJoystick")
            .unwrap();
        let detach = lib
            .get::<unsafe extern "C" fn(u32) -> bool>(b"SDL_DetachVirtualJoystick")
            .unwrap();
        let open = lib
            .get::<unsafe extern "C" fn(u32) -> *mut c_void>(b"SDL_OpenJoystick")
            .unwrap();
        let close = lib
            .get::<unsafe extern "C" fn(*mut c_void)>(b"SDL_CloseJoystick")
            .unwrap();
        let axis = lib
            .get::<unsafe extern "C" fn(*mut c_void, i32, i16) -> bool>(
                b"SDL_SetJoystickVirtualAxis",
            )
            .unwrap();
        let button = lib
            .get::<unsafe extern "C" fn(*mut c_void, i32, bool) -> bool>(
                b"SDL_SetJoystickVirtualButton",
            )
            .unwrap();
        // SDL_VirtualJoystickDesc on x86_64. Version/size, gamepad type, six axes, 15 buttons.
        let mut desc = [0u64; 17];
        desc[0] = 136 | (1 << 32);
        desc[1] = (6 << 32) | (15 << 48);
        for _ in 0..2 {
            let id = attach(desc.as_ptr());
            assert_ne!(id, 0);
            let joy = open(id);
            assert!(!joy.is_null());
            std::thread::sleep(Duration::from_millis(450));
            let discovered = reader.read();
            assert!(
                discovered.pads.iter().any(|p| p.instance == id),
                "{discovered:?}"
            );
            assert!(axis(joy, 0, 32767) && axis(joy, 1, -32768) && axis(joy, 5, 32767));
            assert!(button(joy, 0, true) && button(joy, 9, true));
            let moved = reader.read();
            let p = moved.pads.iter().find(|p| p.instance == id).unwrap();
            assert_eq!(p.axes, [1., -1., 0., 0.]);
            assert_eq!([p.buttons[0], p.buttons[4], p.buttons[7]], [1.; 3]);
            close(joy);
            assert!(detach(id));
            assert!(!reader.read().pads.iter().any(|p| p.instance == id));
        }
    }
}
