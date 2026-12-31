//! Native Win32 overlay helpers: `WS_EX_LAYERED | WS_EX_TRANSPARENT` click-through toggle
//! and global hotkeys (`Ctrl+Shift+H` Edit Mode, `Ctrl+Shift+O` Master Visibility).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowLongW, PeekMessageW, SetWindowLongW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST, MSG,
    PM_REMOVE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WM_HOTKEY, WS_EX_LAYERED,
    WS_EX_TRANSPARENT,
};

const HOTKEY_ID_EDIT_MODE: i32 = 1;
const HOTKEY_ID_VISIBILITY: i32 = 2;
const VK_H: u32 = 0x48;
const VK_O: u32 = 0x4F;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyAction {
    ToggleEditMode,
    ToggleVisibility,
}

/// Applies Win32 click-through (`WS_EX_TRANSPARENT`) while always preserving `WS_EX_LAYERED`
/// so transparent rendering never breaks across toggles (Section 6.1).
pub fn set_click_through(hwnd: isize, enable: bool) {
    unsafe {
        let h = hwnd as *mut core::ffi::c_void;
        let initial_style = GetWindowLongW(h, GWL_EXSTYLE);
        let layered = WS_EX_LAYERED as i32;
        let transparent = WS_EX_TRANSPARENT as i32;
        let new_style = if enable {
            initial_style | layered | transparent
        } else {
            (initial_style | layered) & !transparent
        };
        SetWindowLongW(h, GWL_EXSTYLE, new_style);
        SetWindowPos(
            h,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

/// Background listener for OS-level global hotkeys (`Ctrl+Shift+H` and `Ctrl+Shift+O`).
/// Uses `PeekMessageW` with a short sleep so shutdown is instantaneous and clean.
pub struct GlobalHotkeyListener {
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    warning: Option<String>,
}

impl GlobalHotkeyListener {
    pub fn spawn<F>(on_action: F) -> Self
    where
        F: Fn(HotkeyAction) + Send + 'static,
    {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_flag);
        let (status_tx, status_rx) = std::sync::mpsc::sync_channel::<Option<String>>(1);

        let worker = thread::Builder::new()
            .name("r3e-win32-hotkeys".to_string())
            .spawn(move || unsafe {
                let mods = MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT;
                let ok_edit = RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID_EDIT_MODE, mods, VK_H);
                let ok_vis = RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID_VISIBILITY, mods, VK_O);

                let mut warnings = Vec::new();
                if ok_edit == 0 {
                    warnings.push("Ctrl+Shift+H no pudo registrarse (ya está en uso)".to_string());
                }
                if ok_vis == 0 {
                    warnings.push("Ctrl+Shift+O no pudo registrarse (ya está en uso)".to_string());
                }
                let _ = status_tx.send(if warnings.is_empty() {
                    None
                } else {
                    Some(warnings.join("; "))
                });

                let mut msg = std::mem::zeroed::<MSG>();
                while !stop_clone.load(Ordering::Relaxed) {
                    while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                        if msg.message == WM_HOTKEY {
                            match msg.wParam as i32 {
                                HOTKEY_ID_EDIT_MODE => on_action(HotkeyAction::ToggleEditMode),
                                HOTKEY_ID_VISIBILITY => on_action(HotkeyAction::ToggleVisibility),
                                _ => {}
                            }
                        }
                    }
                    thread::sleep(Duration::from_millis(40));
                }

                if ok_edit != 0 {
                    UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID_EDIT_MODE);
                }
                if ok_vis != 0 {
                    UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID_VISIBILITY);
                }
            })
            .expect("Failed to spawn global hotkey listener thread");

        let warning = status_rx.recv().ok().flatten();

        Self {
            stop_flag,
            worker: Some(worker),
            warning,
        }
    }

    pub fn warning(&self) -> Option<&str> {
        self.warning.as_deref()
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for GlobalHotkeyListener {
    fn drop(&mut self) {
        self.stop();
    }
}
