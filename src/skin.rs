use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{
        Controls::{DRAWITEMSTRUCT, EM_SETSEL, ODS_FOCUS, ODS_SELECTED, WM_MOUSELEAVE},
        Input::KeyboardAndMouse::{
            GetFocus, GetKeyState, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL,
        },
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

use crate::ui::{font, px};

const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | (g << 8) | (b << 16)
}
const CANVAS: u32 = rgb(241, 246, 249);
const CARD: u32 = rgb(253, 254, 255);
const LINE: u32 = rgb(219, 230, 236);
const INK: u32 = rgb(22, 42, 52);
const MUTED: u32 = rgb(77, 99, 109);
const TEAL: u32 = rgb(7, 82, 88);
const TEAL_PRESSED: u32 = rgb(5, 66, 73);
const HOVER: u32 = rgb(226, 240, 242);
const FIELD: u32 = rgb(246, 250, 252);
const ERROR: u32 = rgb(150, 52, 44);
const WHITE: u32 = rgb(255, 255, 255);

pub const CALENDAR: isize = 1;
pub const SETTINGS: isize = 2;
pub const ACTIVE: isize = 1;
pub const TODAY: isize = 2;
const HOT: isize = 4;
const PHASE_SHIFT: u32 = 3;
const PHASES: isize = 6;
const HOVER_TIMER: usize = 21;
const EDIT_CONTROL: isize = 4096;

pub fn canvas() -> HBRUSH {
    static BRUSH: OnceLock<usize> = OnceLock::new();
    *BRUSH.get_or_init(|| unsafe { CreateSolidBrush(CANVAS) as usize }) as HBRUSH
}

fn card() -> HBRUSH {
    static BRUSH: OnceLock<usize> = OnceLock::new();
    *BRUSH.get_or_init(|| unsafe { CreateSolidBrush(CARD) as usize }) as HBRUSH
}

fn field() -> HBRUSH {
    static BRUSH: OnceLock<usize> = OnceLock::new();
    *BRUSH.get_or_init(|| unsafe { CreateSolidBrush(FIELD) as usize }) as HBRUSH
}

pub unsafe fn control_color(parent: HWND, control: HWND, dc: HDC, edit: bool) -> isize {
    let id = GetDlgCtrlID(control);
    SetTextColor(
        dc,
        match id {
            34 | 35 => ERROR,
            54 | 55 | 57 | 44 => MUTED,
            _ => INK,
        },
    );
    if edit {
        SetBkMode(dc, OPAQUE as i32);
        SetBkColor(dc, FIELD);
        return field() as isize;
    }
    SetBkMode(dc, TRANSPARENT as i32);
    (if GetWindowLongPtrW(parent, GWLP_USERDATA) == 0 {
        canvas()
    } else {
        card()
    }) as isize
}

fn scaled(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: px(x),
        top: px(y),
        right: px(x + w),
        bottom: px(y + h),
    }
}

unsafe fn rounded(dc: HDC, bounds: RECT, radius: i32, fill: u32, edge: Option<u32>) {
    let brush = CreateSolidBrush(fill);
    let pen = edge.map(|color| CreatePen(PS_SOLID, 1, color));
    let prior_brush = SelectObject(dc, brush);
    let prior_pen = SelectObject(dc, pen.unwrap_or_else(|| GetStockObject(NULL_PEN)));
    RoundRect(
        dc,
        bounds.left,
        bounds.top,
        bounds.right,
        bounds.bottom,
        px(radius),
        px(radius),
    );
    SelectObject(dc, prior_pen);
    SelectObject(dc, prior_brush);
    DeleteObject(brush);
    if let Some(pen) = pen {
        DeleteObject(pen);
    }
}

unsafe fn line(dc: HDC, x: i32, y: i32, w: i32) {
    let brush = CreateSolidBrush(LINE);
    let mut rect = scaled(x, y, w, 1);
    rect.bottom = rect.top + 1;
    FillRect(dc, &rect, brush);
    DeleteObject(brush);
}

pub unsafe fn paint(h: HWND) {
    let mut info: PAINTSTRUCT = zeroed();
    let dc = BeginPaint(h, &mut info);
    FillRect(dc, &info.rcPaint, canvas());
    match GetWindowLongPtrW(h, GWLP_USERDATA) {
        CALENDAR => {
            rounded(dc, scaled(0, 0, 414, 474), 20, CARD, Some(LINE));
            rounded(dc, scaled(426, 0, 306, 474), 20, CARD, Some(LINE));
            line(dc, 20, 118, 374);
            for row in 0..6 {
                line(dc, 448, 154 + row * 44, 262);
            }
        }
        SETTINGS => {
            for (top, height) in [(0, 104), (112, 180), (300, 94), (402, 110)] {
                rounded(dc, scaled(0, top, 732, height), 20, CARD, Some(LINE));
            }
            paint_fields(h, dc);
        }
        _ => {
            rounded(dc, scaled(518, 26, 238, 42), 18, rgb(228, 237, 242), None);
            line(dc, 24, 608, 732);
        }
    }
    EndPaint(h, &info);
}

unsafe fn paint_fields(h: HWND, dc: HDC) {
    let focus = GetFocus();
    let mut child = GetWindow(h, GW_CHILD);
    while !child.is_null() {
        if GetWindowLongPtrW(child, GWLP_USERDATA) == EDIT_CONTROL {
            let mut bounds: RECT = zeroed();
            if GetWindowRect(child, &mut bounds) != 0 {
                MapWindowPoints(null_mut(), h, (&mut bounds as *mut RECT).cast(), 2);
                InflateRect(&mut bounds, px(6), px(4));
                let edge = if child == focus { TEAL } else { LINE };
                rounded(dc, bounds, 12, FIELD, Some(edge));
            }
        }
        child = GetWindow(child, GW_HWNDNEXT);
    }
}

pub unsafe fn style_edit(h: HWND) {
    SetWindowLongPtrW(h, GWLP_USERDATA, EDIT_CONTROL);
    SetWindowSubclass(h, Some(edit_proc), 1, 0);
}

unsafe extern "system" fn edit_proc(
    h: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    if msg == WM_CHAR && w == 1
        || msg == WM_KEYDOWN && w == b'A' as usize && GetKeyState(VK_CONTROL as i32) < 0
    {
        SendMessageW(h, EM_SETSEL, 0, -1);
        return 0;
    }
    if msg == WM_PAINT {
        let result = DefSubclassProc(h, msg, w, l);
        if GetWindowTextLengthW(h) == 0 && GetFocus() != h {
            let dc = GetDC(h);
            if !dc.is_null() {
                let mut bounds: RECT = zeroed();
                GetClientRect(h, &mut bounds);
                let hint = if matches!(GetDlgCtrlID(h), 103 | 113 | 123) {
                    "اذان ماهور"
                } else {
                    "نامشخص"
                };
                let align = if GetWindowLongPtrW(h, GWL_STYLE) & ES_CENTER as isize != 0 {
                    DT_CENTER
                } else {
                    bounds.right -= px(5);
                    DT_RIGHT
                };
                paint_text(dc, bounds, hint, align, 13, MUTED);
                ReleaseDC(h, dc);
            }
        }
        return result;
    }
    match msg {
        WM_SETFOCUS | WM_KILLFOCUS => {
            InvalidateRect(GetParent(h), null(), 0);
            InvalidateRect(h, null(), 1);
        }
        WM_NCDESTROY => {
            RemoveWindowSubclass(h, Some(edit_proc), 1);
        }
        _ => {}
    }
    DefSubclassProc(h, msg, w, l)
}

unsafe fn paint_text(dc: HDC, mut bounds: RECT, text: &str, align: u32, size: i32, color: u32) {
    let previous = SelectObject(dc, font(size));
    let mut text = crate::ui::wide(text);
    SetTextColor(dc, color);
    SetBkMode(dc, TRANSPARENT as i32);
    DrawTextW(
        dc,
        text.as_mut_ptr(),
        text.len() as i32 - 1,
        &mut bounds,
        align | DT_SINGLELINE | DT_VCENTER | DT_RTLREADING | DT_NOPREFIX | DT_END_ELLIPSIS,
    );
    SelectObject(dc, previous);
}

pub unsafe fn style_combo(h: HWND) {
    SetWindowSubclass(h, Some(combo_proc), 1, 0);
}

unsafe extern "system" fn combo_proc(
    h: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    match msg {
        WM_PAINT => {
            let mut info: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(h, &mut info);
            let mut rect: RECT = zeroed();
            GetClientRect(h, &mut rect);
            let focus = GetFocus() == h;
            FillRect(dc, &rect, card());
            rounded(dc, rect, 12, FIELD, Some(if focus { TEAL } else { LINE }));
            let current = SendMessageW(h, CB_GETCURSEL, 0, 0);
            let detected = if current >= 0 {
                let len = SendMessageW(h, CB_GETLBTEXTLEN, current as usize, 0);
                if len >= 0 {
                    let mut value = vec![0u16; len as usize + 1];
                    let count = SendMessageW(
                        h,
                        CB_GETLBTEXT,
                        current as usize,
                        value.as_mut_ptr() as isize,
                    );
                    Some(String::from_utf16_lossy(&value[..count.max(0) as usize]))
                } else {
                    None
                }
            } else {
                None
            };
            let text_rect = RECT {
                left: px(9),
                top: rect.top,
                right: rect.right - px(27),
                bottom: rect.bottom,
            };
            paint_text(
                dc,
                text_rect,
                detected.as_deref().unwrap_or("نامشخص"),
                DT_LEFT,
                14,
                INK,
            );
            let arrow_x = rect.right - px(14);
            let arrow_y = (rect.top + rect.bottom) / 2;
            let chevron = [
                POINT {
                    x: arrow_x - px(3),
                    y: arrow_y - px(1),
                },
                POINT {
                    x: arrow_x,
                    y: arrow_y + px(2),
                },
                POINT {
                    x: arrow_x + px(3),
                    y: arrow_y - px(1),
                },
            ];
            let pen = CreatePen(PS_SOLID, 1, MUTED);
            let prior = SelectObject(dc, pen);
            Polyline(dc, chevron.as_ptr(), chevron.len() as i32);
            SelectObject(dc, prior);
            DeleteObject(pen);
            EndPaint(h, &info);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_NCDESTROY => {
            RemoveWindowSubclass(h, Some(combo_proc), 1);
        }
        _ => {}
    }
    let result = DefSubclassProc(h, msg, w, l);
    if matches!(
        msg,
        WM_SETFOCUS
            | WM_KILLFOCUS
            | WM_KEYDOWN
            | WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | CB_SETCURSEL
            | CB_SHOWDROPDOWN
    ) {
        InvalidateRect(h, null(), 0);
    }
    result
}

fn mix(from: u32, to: u32, phase: isize) -> u32 {
    let phase = phase.clamp(0, PHASES) as u32;
    [0, 8, 16]
        .into_iter()
        .map(|shift| {
            let start = (from >> shift) & 255;
            let end = (to >> shift) & 255;
            ((start * (6 - phase) + end * phase) / 6) << shift
        })
        .sum()
}

pub unsafe fn draw_button(data: &DRAWITEMSTRUCT) {
    let dc = data.hDC;
    let rect = data.rcItem;
    let id = data.CtlID;
    let state = GetWindowLongPtrW(data.hwndItem, GWLP_USERDATA);
    let active = state & ACTIVE != 0 || id == 30;
    let today = state & TODAY != 0;
    let pressed = data.itemState & ODS_SELECTED != 0;
    let day = (300..=341).contains(&id);
    let tab = matches!(id, 50 | 51);
    let link = id == 53;
    let base = if tab {
        rgb(228, 237, 242)
    } else if link {
        CANVAS
    } else if day && !today {
        CARD
    } else {
        FIELD
    };
    let background = if tab {
        rgb(228, 237, 242)
    } else if link {
        CANVAS
    } else {
        CARD
    };
    let brush = CreateSolidBrush(background);
    FillRect(dc, &rect, brush);
    DeleteObject(brush);
    let phase = state >> PHASE_SHIFT;
    let fill = match (active, pressed) {
        (true, true) => TEAL_PRESSED,
        (true, false) => mix(TEAL, rgb(10, 104, 108), phase),
        (false, true) => HOVER,
        (false, false) => mix(base, HOVER, phase),
    };
    let border = if active || link || tab {
        None
    } else if today {
        Some(TEAL)
    } else if day {
        None
    } else {
        Some(LINE)
    };
    rounded(dc, rect, 14, fill, border);
    let old_font = SelectObject(dc, font(if link { 12 } else { 14 }));
    SetTextColor(
        dc,
        if active {
            WHITE
        } else if link || today {
            TEAL
        } else {
            INK
        },
    );
    SetBkMode(dc, TRANSPARENT as i32);
    let mut text = [0u16; 180];
    let len = GetWindowTextW(data.hwndItem, text.as_mut_ptr(), text.len() as i32);
    let mut text_bounds = rect;
    DrawTextW(
        dc,
        text.as_mut_ptr(),
        len,
        &mut text_bounds,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | if link { 0 } else { DT_RTLREADING },
    );
    if data.itemState & ODS_FOCUS != 0 {
        InflateRect(&mut text_bounds, -px(3), -px(3));
        DrawFocusRect(dc, &text_bounds);
    }
    SelectObject(dc, old_font);
}

pub unsafe fn style_button(h: HWND) {
    SetWindowSubclass(h, Some(button_proc), HOVER_TIMER, 0);
}

unsafe extern "system" fn button_proc(
    h: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    let state = GetWindowLongPtrW(h, GWLP_USERDATA);
    match msg {
        WM_MOUSEMOVE if state & HOT == 0 => {
            let mut tracking = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                dwHoverTime: 0,
            };
            if TrackMouseEvent(&mut tracking) != 0 {
                SetWindowLongPtrW(h, GWLP_USERDATA, state | HOT);
                SetTimer(h, HOVER_TIMER, 16, None);
            }
        }
        WM_MOUSELEAVE => {
            SetWindowLongPtrW(h, GWLP_USERDATA, state & !HOT);
            SetTimer(h, HOVER_TIMER, 16, None);
        }
        WM_TIMER if w == HOVER_TIMER => {
            let phase = state >> PHASE_SHIFT;
            let goal = if state & HOT == 0 { 0 } else { PHASES };
            let next = phase + (goal - phase).signum();
            SetWindowLongPtrW(h, GWLP_USERDATA, (state & 7) | (next << PHASE_SHIFT));
            InvalidateRect(h, null(), 0);
            if next == goal {
                KillTimer(h, HOVER_TIMER);
            }
            return 0;
        }
        WM_SHOWWINDOW if w == 0 => {
            KillTimer(h, HOVER_TIMER);
            SetWindowLongPtrW(h, GWLP_USERDATA, state & (ACTIVE | TODAY));
        }
        WM_NCDESTROY => {
            KillTimer(h, HOVER_TIMER);
            RemoveWindowSubclass(h, Some(button_proc), HOVER_TIMER);
        }
        _ => {}
    }
    DefSubclassProc(h, msg, w, l)
}
