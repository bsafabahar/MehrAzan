use windows_sys::Win32::Foundation::{HWND, POINT as ScreenPoint, RECT};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn class(hwnd: HWND) -> String {
    let mut s = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, s.as_mut_ptr(), 128) };
    String::from_utf16_lossy(&s[..n as usize])
}
pub fn anchor_at(x: i32, y: i32) -> Option<[i32; 2]> {
    unsafe {
        let hwnd = WindowFromPoint(windows_sys::Win32::Foundation::POINT { x, y });
        let root = GetAncestor(hwnd, GA_ROOT);
        if !matches!(
            class(root).as_str(),
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return None;
        }
        let mut r = std::mem::zeroed();
        if GetWindowRect(root, &mut r) == 0 {
            return None;
        }
        let edge = |v: i32, a: i32, b: i32| if v - a < b - v { v - a } else { v - b };
        Some([edge(x, r.left, r.right), edge(y, r.top, r.bottom)])
    }
}
pub fn contains(x: i32, y: i32) -> bool {
    unsafe {
        let point = ScreenPoint { x, y };
        let hwnd = WindowFromPoint(point);
        let root = GetAncestor(hwnd, GA_ROOT);
        if !matches!(
            class(root).as_str(),
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }
        if matches!(class(hwnd).as_str(), "TrayClockWClass" | "ClockButton") {
            return true;
        }
        // Classic taskbars expose the exact clock bounds even if the direct
        // hit test returns a child of the clock.
        let tray = FindWindowExW(
            root,
            std::ptr::null_mut(),
            crate::ui::wide("TrayNotifyWnd").as_ptr(),
            std::ptr::null(),
        );
        if tray.is_null() {
            return false;
        }
        let legacy = FindWindowExW(
            tray,
            std::ptr::null_mut(),
            crate::ui::wide("TrayClockWClass").as_ptr(),
            std::ptr::null(),
        );
        let mut bounds: RECT = std::mem::zeroed();
        if !legacy.is_null()
            && IsWindowVisible(legacy) != 0
            && GetWindowRect(legacy, &mut bounds) != 0
        {
            return contains_point(bounds, point);
        }
        // Windows 11 may expose the clock only as part of its tray.
        GetWindowRect(tray, &mut bounds) != 0
            && in_clock_area(
                bounds,
                point,
                GetDpiForWindow(root),
                GetWindowLongPtrW(root, GWL_EXSTYLE) & WS_EX_LAYOUTRTL as isize != 0,
            )
    }
}
fn contains_point(rect: RECT, point: ScreenPoint) -> bool {
    (rect.left..rect.right).contains(&point.x) && (rect.top..rect.bottom).contains(&point.y)
}

fn in_clock_area(tray: RECT, point: ScreenPoint, dpi: u32, mirrored: bool) -> bool {
    let dpi = if dpi == 0 { 96 } else { dpi };
    let end_width = (112 * dpi / 96) as i32;
    let show_desktop_width = (5 * dpi / 96) as i32;
    let from_edge = if mirrored {
        point.x - tray.left
    } else {
        tray.right - 1 - point.x
    };
    // Current XAML taskbars are horizontal. Classic vertical taskbars use the exact HWND.
    tray.right - tray.left > tray.bottom - tray.top
        && point.x >= tray.left
        && point.x < tray.right
        && point.y >= tray.top
        && point.y < tray.bottom
        && (show_desktop_width..end_width).contains(&from_edge)
}

#[cfg(test)]
#[test]
fn clock_fallback_stays_within_notification_area() {
    let tray = RECT {
        left: 1662,
        top: 1032,
        right: 1920,
        bottom: 1080,
    };
    assert!(in_clock_area(
        tray,
        ScreenPoint { x: 1859, y: 1054 },
        96,
        false
    ));
    assert!(!in_clock_area(
        tray,
        ScreenPoint { x: 1710, y: 1054 },
        96,
        false
    ));
    assert!(!in_clock_area(
        tray,
        ScreenPoint { x: 1859, y: 1031 },
        96,
        false
    ));
    assert!(in_clock_area(
        tray,
        ScreenPoint { x: 1700, y: 1054 },
        96,
        true
    ));
}
