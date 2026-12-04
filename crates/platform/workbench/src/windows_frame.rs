//! Windows keeps the resize frame and system commands, while the workbench
//! paints the caption. Only blank caption space and the actual painted
//! buttons are non-client hit targets; menu controls remain client input.

use std::cell::RefCell;
use std::collections::HashMap;

use gpui::{Bounds, Pixels, Window, WindowId};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{InvalidateRect, ScreenToClient, UpdateWindow};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

const SUBCLASS: usize = 0x4f584652;

struct Frame {
    window_id: WindowId,
    regions: Vec<(Bounds<Pixels>, u32)>,
    pressed: Option<u32>,
}

thread_local! {
    static FRAMES: RefCell<HashMap<usize, Frame>> = RefCell::default();
    static HANDLES: RefCell<HashMap<WindowId, usize>> = RefCell::default();
}

fn cached_hwnd(window: &Window) -> Option<HWND> {
    let id = window.window_handle().window_id();
    HANDLES.with_borrow(|handles| handles.get(&id).map(|handle| HWND(*handle as *mut _)))
}

/// Called once for each real main window, never for a dialog or a popup.
pub(crate) fn install(window: &Window) {
    // The existing bootstrap capability is set only by Application::run,
    // before it opens any main window. init/open_main_window alone do not
    // grant native access to headless windows.
    if !crate::shot::native_windows() {
        return;
    }
    // This is the only raw-handle query. TestWindow panics rather than
    // returning an error, so the launcher capability must precede it.
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(handle.hwnd.get() as *mut _);
    let window_id = window.window_handle().window_id();
    // SAFETY: this is the UI thread owning the live HWND. The subclass owns
    // no borrowed pointer; its per-window state is removed at WM_NCDESTROY.
    unsafe {
        if !SetWindowSubclass(hwnd, Some(procedure), SUBCLASS, 0).as_bool() {
            return;
        }
        FRAMES.with_borrow_mut(|frames| {
            frames.insert(
                hwnd.0 as usize,
                Frame {
                    window_id,
                    regions: Vec::new(),
                    pressed: None,
                },
            );
        });
        HANDLES.with_borrow_mut(|handles| {
            handles.insert(window_id, hwnd.0 as usize);
        });
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

pub(crate) fn begin_frame(window: &Window) {
    if let Some(hwnd) = cached_hwnd(window) {
        FRAMES.with_borrow_mut(|frames| {
            if let Some(frame) = frames.get_mut(&(hwnd.0 as usize)) {
                frame.regions.clear();
            }
        });
    }
}

pub(crate) fn region(window: &Window, bounds: Bounds<Pixels>, hit: u32) {
    if let Some(hwnd) = cached_hwnd(window) {
        FRAMES.with_borrow_mut(|frames| {
            if let Some(frame) = frames.get_mut(&(hwnd.0 as usize)) {
                frame.regions.push((bounds, hit));
            }
        });
    }
}

pub(crate) const CAPTION: u32 = HTCAPTION;
pub(crate) const MINIMIZE: u32 = HTMINBUTTON;
pub(crate) const MAXIMIZE: u32 = HTMAXBUTTON;
pub(crate) const CLOSE: u32 = HTCLOSE;

/// Windows 11 ships Fluent; Windows 10 ships MDL2 with the same caption
/// codepoints. Fonts remain system resources, never bundled product assets.
pub(crate) fn caption_font(available: &[String]) -> &'static str {
    if available.iter().any(|name| name == "Segoe Fluent Icons") {
        "Segoe Fluent Icons"
    } else {
        "Segoe MDL2 Assets"
    }
}

/// Microsoft title-bar design guidance assigns these four system glyphs:
/// https://learn.microsoft.com/windows/apps/design/basics/titlebar-design
pub(crate) fn caption_glyph(hit: u32, maximized: bool) -> &'static str {
    match hit {
        MINIMIZE => "\u{e921}",
        MAXIMIZE if maximized => "\u{e923}",
        MAXIMIZE => "\u{e922}",
        CLOSE => "\u{e8bb}",
        _ => "",
    }
}

pub(crate) fn pressed(window: &Window, hit: u32) -> bool {
    cached_hwnd(window).is_some_and(|hwnd| {
        FRAMES.with_borrow(|frames| {
            frames
                .get(&(hwnd.0 as usize))
                .is_some_and(|frame| frame.pressed == Some(hit))
        })
    })
}

/// Mirror only pointer motion so the caption can repaint its native press
/// state. No client button event is generated, so commands still run once.
fn repaint_press(hwnd: HWND, pressed: Option<u32>) {
    let exists = FRAMES.with_borrow_mut(|frames| {
        if let Some(frame) = frames.get_mut(&(hwnd.0 as usize)) {
            frame.pressed = pressed;
            true
        } else {
            false
        }
    });
    if !exists {
        return;
    }
    // SAFETY: called by the owning window's subclass, outside any state borrow.
    unsafe {
        let mut point = POINT::default();
        if GetCursorPos(&mut point).is_ok() && ScreenToClient(hwnd, &mut point).as_bool() {
            let packed = (point.x as u16 as u32) | ((point.y as u16 as u32) << 16);
            SendMessageW(
                hwnd,
                WM_MOUSEMOVE,
                Some(WPARAM(0)),
                Some(LPARAM(packed as isize)),
            );
            // Paint before DefWindowProc enters its non-client tracking loop.
            let _ = InvalidateRect(Some(hwnd), None, false);
            let _ = UpdateWindow(hwnd);
        }
    }
}

pub(crate) fn maximized(window: &Window) -> bool {
    // SAFETY: a handle obtained from this live window.
    cached_hwnd(window).is_some_and(|hwnd| unsafe { IsZoomed(hwnd).as_bool() })
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: Windows invokes the subclass on the owning UI thread; message
    // parameter pointer types and lifetimes are defined by the Win32 contract.
    unsafe {
        match message {
            WM_NCMOUSEMOVE => {
                // GPUI needs the same pointer position to paint our button
                // hover, while Windows retains non-client tracking/Snap.
                // Never forward button presses: that would activate twice.
                let mut point = POINT {
                    x: lparam.0 as i16 as i32,
                    y: (lparam.0 >> 16) as i16 as i32,
                };
                if ScreenToClient(hwnd, &mut point).as_bool() {
                    let packed = (point.x as u16 as u32) | ((point.y as u16 as u32) << 16);
                    let _ =
                        PostMessageW(Some(hwnd), WM_MOUSEMOVE, WPARAM(0), LPARAM(packed as isize));
                }
            }
            WM_NCMOUSELEAVE => {
                let _ = PostMessageW(Some(hwnd), WM_MOUSELEAVE, WPARAM(0), LPARAM(0));
            }
            WM_NCCALCSIZE if wparam.0 != 0 => {
                let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                let top = params.rgrc[0].top;
                // Preserve the OS's left, right and bottom resize borders.
                DefSubclassProc(hwnd, message, wparam, lparam);
                let dpi = GetDpiForWindow(hwnd);
                let inset = if IsZoomed(hwnd).as_bool() {
                    GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi)
                        + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
                } else {
                    0
                };
                params.rgrc[0].top = top + inset;
                return LRESULT(0);
            }
            WM_NCHITTEST => {
                // GET_X/Y_LPARAM are signed, including on monitors left or
                // above the primary monitor. Do not truncate to unsigned.
                let mut point = POINT {
                    x: lparam.0 as i16 as i32,
                    y: (lparam.0 >> 16) as i16 as i32,
                };
                let mut rect = RECT::default();
                if GetWindowRect(hwnd, &mut rect).is_ok() && !IsZoomed(hwnd).as_bool() {
                    let dpi = GetDpiForWindow(hwnd);
                    let border = GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi)
                        + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    let left = point.x < rect.left + border;
                    let right = point.x >= rect.right - border;
                    let top = point.y < rect.top + border;
                    let bottom = point.y >= rect.bottom - border;
                    let hit = match (left, right, top, bottom) {
                        (true, _, true, _) => Some(HTTOPLEFT),
                        (_, true, true, _) => Some(HTTOPRIGHT),
                        (true, _, _, true) => Some(HTBOTTOMLEFT),
                        (_, true, _, true) => Some(HTBOTTOMRIGHT),
                        (true, _, _, _) => Some(HTLEFT),
                        (_, true, _, _) => Some(HTRIGHT),
                        (_, _, true, _) => Some(HTTOP),
                        (_, _, _, true) => Some(HTBOTTOM),
                        _ => None,
                    };
                    if let Some(hit) = hit {
                        return LRESULT(hit as isize);
                    }
                }
                if ScreenToClient(hwnd, &mut point).as_bool() {
                    let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
                    let point = gpui::point(
                        gpui::px(point.x as f32 / scale),
                        gpui::px(point.y as f32 / scale),
                    );
                    let hit = FRAMES.with_borrow(|frames| {
                        frames.get(&(hwnd.0 as usize)).and_then(|frame| {
                            frame
                                .regions
                                .iter()
                                .rev()
                                .find(|(bounds, _)| bounds.contains(&point))
                                .map(|(_, hit)| *hit)
                        })
                    });
                    // HTMAXBUTTON lets Windows 11 show its native Snap menu.
                    return LRESULT(hit.unwrap_or(HTCLIENT) as isize);
                }
            }
            WM_NCLBUTTONDOWN if matches!(wparam.0 as u32, HTMINBUTTON | HTMAXBUTTON | HTCLOSE) => {
                repaint_press(hwnd, Some(wparam.0 as u32));
                // The OS owns capture, release/cancellation and the system
                // command. It may destroy the window before returning.
                let result = DefWindowProcW(hwnd, message, wparam, lparam);
                repaint_press(hwnd, None);
                return result;
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONUP | WM_NCLBUTTONDBLCLK
                if matches!(
                    wparam.0 as u32,
                    HTCAPTION | HTMINBUTTON | HTMAXBUTTON | HTCLOSE
                ) =>
            {
                // Let Windows track the press, cancellation, double click,
                // drag-to-restore and system commands exactly once.
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
            WM_NCDESTROY => {
                if let Some(frame) =
                    FRAMES.with_borrow_mut(|frames| frames.remove(&(hwnd.0 as usize)))
                {
                    HANDLES.with_borrow_mut(|handles| {
                        handles.remove(&frame.window_id);
                    });
                }
                let _ = RemoveWindowSubclass(hwnd, Some(procedure), SUBCLASS);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_caption_fonts_prefer_fluent_and_fall_back_on_windows_10() {
        let mdl2 = vec!["Segoe MDL2 Assets".to_owned()];
        assert_eq!(caption_font(&mdl2), "Segoe MDL2 Assets");
        let both = vec![
            "Segoe MDL2 Assets".to_owned(),
            "Segoe Fluent Icons".to_owned(),
        ];
        assert_eq!(caption_font(&both), "Segoe Fluent Icons");
    }

    #[test]
    fn maximize_switches_to_the_system_restore_glyph() {
        assert_eq!(caption_glyph(MAXIMIZE, false), "\u{e922}");
        assert_eq!(caption_glyph(MAXIMIZE, true), "\u{e923}");
        for (hit, glyph) in [(MINIMIZE, "\u{e921}"), (CLOSE, "\u{e8bb}")] {
            assert_eq!(caption_glyph(hit, false), glyph);
            assert_eq!(caption_glyph(hit, true), glyph);
        }
    }
}
