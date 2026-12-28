//! Small fixes for one operating system at a time, kept apart so the rest
//! of the app stays the same everywhere.

/// Makes sure the window gets the keyboard while it is the active window.
///
/// On Windows, the window library opens the window hidden and shows it
/// once the first picture is drawn (to avoid a white flash). Windows
/// makes it the active window while it is still hidden, and a hidden
/// window can't take the keyboard, so after it appears it can be active
/// with *nothing* holding the keyboard. Windows then sends every key as a
/// "system" key: the app still sees it, but Windows plays its error sound,
/// finding no menu for it. Switching to another app and back fixed it,
/// because coming back hands the window the keyboard properly. This does
/// that hand-over whenever the window is active and nothing holds the
/// keyboard ([decision 0026](../../../docs/decisions/0026-windows-keyboard-focus.md)).
///
/// Elsewhere it does nothing.
pub fn keep_keyboard_focus(frame: &eframe::Frame) {
    #[cfg(windows)]
    windows::keep_keyboard_focus(frame);
    #[cfg(not(windows))]
    let _ = frame;
}

/// Lets `--version`, `--help` and error messages reach the terminal the
/// app was started from, if any ([decision 0170](../../../docs/decisions/0170-windows-install-folder-and-no-console.md)).
///
/// On Windows the app is a window program, not a console program, so it
/// opens no console window of its own; started from a terminal, it
/// borrows that terminal for what it prints. Elsewhere programs always
/// print to the terminal they were started from, so it does nothing.
pub fn use_parent_terminal() {
    #[cfg(windows)]
    windows::use_parent_terminal();
}

/// Opens `path` in the program the computer uses for it (decision 0303):
/// a script in the person's own editor, a folder in the file browser.
/// Nothing is run through a shell: the path is handed over as it is.
/// The opener is waited for on a thread of its own, so it never holds up
/// the app.
pub fn open_outside(path: &std::path::Path) -> std::io::Result<()> {
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut child = std::process::Command::new(opener)
        .arg(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    std::thread::Builder::new()
        .name(r"opener".into())
        .spawn(move || {
            let _ = child.wait();
        })?;
    Ok(())
}

/// The computer's memory: how much is free for programs to use, and how
/// much there is, in bytes (decision 0267: tabs sleep sooner when it runs
/// low). `None` where it can't be told.
pub fn memory() -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        windows::memory()
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|text| crate::memory::from_meminfo(&text))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        None
    }
}

/// Whether [`colour_under_the_mouse`] can tell anything here.
pub const READS_SCREENS: bool = cfg!(windows);

/// The colour of the pixel under the mouse, on whichever screen it is and
/// in whichever program ([decision 0359](../../../docs/decisions/0359-colours-from-any-screen.md)).
/// Asked only while the person holds and drags the eyedropper; one pixel,
/// kept nowhere. `None` where it can't be told.
pub fn colour_under_the_mouse() -> Option<[u8; 3]> {
    #[cfg(windows)]
    {
        windows::colour_under_the_mouse()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
mod windows {
    // The one place the app talks to Windows directly. Allowed by
    // decision 0026 (and the memory question, decision 0267, and the
    // colour under the mouse, decision 0359); elsewhere
    // only the tablet's Wintab calls (`tablet::wintab`, decision 0184)
    // may use `unsafe`.
    #![allow(unsafe_code)]

    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

    pub(super) fn use_parent_terminal() {
        // SAFETY: attaches this process to its parent's console, if it has
        // one; it reads and writes no memory of ours, and failing (no
        // parent console, double-clicked from Explorer) changes nothing.
        unsafe {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, GetFocus, SetFocus};

    /// Free and total memory, from Windows (decision 0267).
    pub(super) fn memory() -> Option<(u64, u64)> {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut status = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        // SAFETY: fills in `status`, a structure of ours of the size its
        // first field gives, as the call requires; it touches nothing
        // else.
        let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
        (ok != 0).then_some((status.ullAvailPhys, status.ullTotalPhys))
    }

    pub(super) fn colour_under_the_mouse() -> Option<[u8; 3]> {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
        use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut at = POINT { x: 0, y: 0 };
        // SAFETY: the first call fills in `at`, a structure of ours of the
        // type it asks for. The others borrow Windows' own picture of all
        // the screens (no window: a null handle), read one pixel of it and
        // give it back; they touch no memory of ours, and a place on no
        // screen is answered with a value of its own.
        //
        // The window library makes the app aware of each screen's scaling,
        // so both count the same pixels, below zero on a screen left of or
        // above the first.
        let told = unsafe {
            if GetCursorPos(&mut at) == 0 {
                return None;
            }
            let screens = GetDC(std::ptr::null_mut());
            if screens.is_null() {
                return None;
            }
            let told = GetPixel(screens, at.x, at.y);
            ReleaseDC(std::ptr::null_mut(), screens);
            told
        };
        crate::screen_colour::from_windows(told)
    }

    pub(super) fn keep_keyboard_focus(frame: &eframe::Frame) {
        let Ok(handle) = frame.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return;
        };
        let window = handle.hwnd.get() as HWND;
        // SAFETY: these three calls only ask which window is active and
        // which holds the keyboard, and hand the keyboard to our own
        // window. `window` is the live window eframe gives us, and this
        // runs on the thread that owns it (eframe draws frames there), as
        // the calls require. None of them touch memory we own.
        unsafe {
            if GetActiveWindow() == window && GetFocus().is_null() {
                SetFocus(window);
            }
        }
    }
}
