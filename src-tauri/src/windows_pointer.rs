//! One owner per authenticated pointer stream. Never start a shell for pointer data.
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

const BUTTONS: [(u32, u32, u32); 5] = [
    (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
    (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
    (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
    (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
    (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
];

fn input(flags: u32, data: u32, dx: i32, dy: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

#[derive(Default)]
struct Batch {
    events: [INPUT; 7],
    len: usize,
}
impl Batch {
    fn push(&mut self, event: INPUT) {
        self.events[self.len] = event;
        self.len += 1;
    }
    fn new(previous: i32, mask: i32, dx: i32, dy: i32, wheel: i32) -> Self {
        let mut batch = Self::default();
        for (i, (down, up, data)) in BUTTONS.into_iter().enumerate() {
            let bit = 1 << i;
            if (previous ^ mask) & bit != 0 {
                batch.push(input(if mask & bit != 0 { down } else { up }, data, 0, 0))
            }
        }
        if dx != 0 || dy != 0 {
            batch.push(input(MOUSEEVENTF_MOVE, 0, dx, dy))
        }
        if wheel != 0 {
            batch.push(input(MOUSEEVENTF_WHEEL, (wheel * 120) as u32, 0, 0))
        }
        batch
    }
    fn submit(&self) -> bool {
        if self.len == 0 {
            return true;
        }
        // SAFETY: the initialized prefix is contiguous and valid for this synchronous call.
        let sent = unsafe {
            SendInput(
                self.len as u32,
                self.events.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            )
        };
        sent as usize == self.len
    }
}
#[derive(Default)]
pub struct Pointer {
    held: i32,
}
impl Pointer {
    pub fn send(&mut self, dx: i32, dy: i32, wheel: i32, mask: i32) -> super::Res<()> {
        if !Batch::new(self.held, mask, dx, dy, wheel).submit() {
            // A partially submitted batch can leave either set of buttons down.
            self.held |= mask;
            return Err("Windows rejected pointer input.".into());
        }
        self.held = mask;
        Ok(())
    }
}
impl Drop for Pointer {
    fn drop(&mut self) {
        if self.held != 0 {
            Batch::new(self.held, 0, 0, 0, 0).submit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_relative_motion_and_release() {
        let batch = Batch::new(0, 31, -25, 14, -2);
        assert_eq!(batch.len, 7);
        // All events above are constructed with the mouse union member.
        let events = batch.events.map(|e| unsafe { e.Anonymous.mi });
        assert_eq!((events[3].mouseData, events[4].mouseData), (1, 2));
        assert_eq!(
            (events[5].dx, events[5].dy, events[5].dwFlags),
            (-25, 14, MOUSEEVENTF_MOVE)
        );
        assert_eq!(events[6].mouseData as i32, -240);
        assert_eq!(Batch::new(31, 31, 0, 0, 0).len, 0);
        assert_eq!(Batch::new(31, 0, 0, 0, 0).len, 5);
        let horizontal = Batch::new(0, 0, 100, 0, 0);
        assert_eq!(unsafe { horizontal.events[0].Anonymous.mi.dy }, 0);
    }
}
