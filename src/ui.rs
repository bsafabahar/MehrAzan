use crate::{
    calendar,
    config::{Config, CITIES},
    solar,
};
use chrono::{Days, NaiveDate};
use std::{
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::Dialogs::*, HiDpi::GetDpiForSystem, Shell::ShellExecuteW, WindowsAndMessaging::*,
    },
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn px(v: i32) -> i32 {
    (v * unsafe { GetDpiForSystem() } as i32 + 48) / 96
}
pub const INK: u32 = 0x00243a29;
const GREEN: u32 = 0x00535718;
const SOFT: u32 = 0x00e7eee3;
const SURFACE: u32 = 0x00f6f7f3;
const HEIGHT: i32 = 666;
const WIDTH: i32 = 668;
const SS_CENTER: u32 = 1;
const SS_START: u32 = 0;
const PROJECT_URL: &str = include_str!("project_url.in");
const PROJECT_SEARCH_URL: &str = "https://github.com/search?q=MehrAzan&type=repositories";

pub fn surface() -> HBRUSH {
    static BRUSH: OnceLock<usize> = OnceLock::new();
    *BRUSH.get_or_init(|| unsafe { CreateSolidBrush(SURFACE) as usize }) as HBRUSH
}

pub fn font(size: i32) -> HFONT {
    static BODY: OnceLock<usize> = OnceLock::new();
    static HEADING: OnceLock<usize> = OnceLock::new();
    static TITLE: OnceLock<usize> = OnceLock::new();
    let cache = match size {
        25 => &TITLE,
        18 => &HEADING,
        _ => &BODY,
    };
    *cache.get_or_init(|| unsafe {
        CreateFontW(
            -px(size),
            0,
            0,
            0,
            if size >= 18 { 700 } else { 400 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            wide("Tahoma").as_ptr(),
        ) as usize
    }) as HFONT
}

pub unsafe fn center(h: HWND) {
    let mut cursor: POINT = std::mem::zeroed();
    GetCursorPos(&mut cursor);
    let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTOPRIMARY);
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    let mut frame: RECT = std::mem::zeroed();
    if GetMonitorInfoW(monitor, &mut info) == 0 || GetWindowRect(h, &mut frame) == 0 {
        return;
    }
    let work = info.rcWork;
    let x = work.left + ((work.right - work.left - (frame.right - frame.left)) / 2).max(0);
    let y = work.top + ((work.bottom - work.top - (frame.bottom - frame.top)) / 2).max(0);
    SetWindowPos(
        h,
        null_mut(),
        x,
        y,
        0,
        0,
        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
    );
}

pub unsafe fn clock_tip() -> HWND {
    let tip = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_RTLREADING,
        wide("STATIC").as_ptr(),
        null(),
        WS_POPUP | WS_BORDER | WS_DISABLED | SS_CENTER,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    );
    SendMessageW(tip, WM_SETFONT, font(15) as usize, 0);
    tip
}

pub unsafe fn show_clock_tip(tip: HWND, point: POINT, text: &str, date_only: bool) -> bool {
    let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(monitor, &mut info) == 0 {
        return false;
    }
    let screen = info.rcMonitor;
    let work = info.rcWork;
    let width = px(320).min(screen.right - screen.left);
    let height = px(if date_only { 34 } else { 52 });
    let gap = px(76);
    let x = (point.x - width / 2).clamp(screen.left, screen.right - width);
    let y = if point.y < work.top {
        work.top + gap
    } else {
        point.y.min(work.bottom) - gap - height
    }
    .clamp(screen.top, (screen.bottom - height).max(screen.top));
    SetWindowTextW(tip, wide(text).as_ptr()) != 0
        && SetWindowPos(
            tip,
            HWND_TOPMOST,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        ) != 0
}

pub unsafe fn static_color(dc: HDC) -> isize {
    SetTextColor(dc, INK);
    SetBkMode(dc, TRANSPARENT as i32);
    surface() as isize
}

pub unsafe fn draw_button(data: &windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT) {
    use windows_sys::Win32::UI::Controls::{ODS_FOCUS, ODS_SELECTED};
    let dc = data.hDC;
    let rect = data.rcItem;
    let id = data.CtlID;
    let primary = GetWindowLongPtrW(data.hwndItem, GWLP_USERDATA) == 1 || id == 30;
    let pressed = data.itemState & ODS_SELECTED != 0;
    let color = if primary {
        GREEN
    } else if pressed {
        0x00d9e6d3
    } else {
        SOFT
    };
    FillRect(dc, &rect, surface());
    let brush = CreateSolidBrush(color);
    let old_brush = SelectObject(dc, brush);
    let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
    RoundRect(
        dc,
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
        px(11),
        px(11),
    );
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);
    DeleteObject(brush);
    let old_font = SelectObject(dc, font(15));
    SetTextColor(dc, if primary { 0x00ffffff } else { INK });
    SetBkMode(dc, TRANSPARENT as i32);
    let mut text = [0u16; 180];
    let len = GetWindowTextW(data.hwndItem, text.as_mut_ptr(), text.len() as i32);
    let mut bounds = rect;
    DrawTextW(
        dc,
        text.as_mut_ptr(),
        len,
        &mut bounds,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_RTLREADING | DT_NOPREFIX,
    );
    if data.itemState & ODS_FOCUS != 0 {
        InflateRect(&mut bounds, -px(3), -px(3));
        DrawFocusRect(dc, &bounds);
    }
    SelectObject(dc, old_font);
}

unsafe fn active(h: HWND, id: i32, enabled: bool) {
    let control = GetDlgItem(h, id);
    SetWindowLongPtrW(control, GWLP_USERDATA, isize::from(enabled));
    InvalidateRect(control, null(), 0);
}

pub unsafe fn select_tab(h: HWND, settings: bool) {
    active(h, 50, !settings);
    active(h, 51, settings);
}
pub unsafe fn set(h: HWND, id: i32, s: &str) {
    SetDlgItemTextW(h, id, wide(s).as_ptr());
}
fn get(h: HWND, id: i32) -> String {
    unsafe {
        let c = GetDlgItem(h, id);
        let mut b = vec![0; GetWindowTextLengthW(c) as usize + 1];
        let n = GetWindowTextW(c, b.as_mut_ptr(), b.len() as i32);
        String::from_utf16_lossy(&b[..n as usize])
    }
}
pub unsafe fn msg(h: HWND, id: i32, m: u32, w: usize, l: isize) -> isize {
    SendDlgItemMessageW(h, id, m, w, l)
}
pub unsafe fn alert(h: HWND, s: &str) {
    MessageBoxW(
        h,
        wide(s).as_ptr(),
        wide("مهراذان").as_ptr(),
        MB_OK | MB_RTLREADING | MB_RIGHT,
    );
}
pub unsafe fn window() -> HWND {
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    let extended = WS_EX_LAYOUTRTL | WS_EX_CONTROLPARENT;
    let mut frame = RECT {
        left: 0,
        top: 0,
        right: px(WIDTH),
        bottom: px(HEIGHT),
    };
    AdjustWindowRectEx(&mut frame, style, 0, extended);
    let h = CreateWindowExW(
        extended,
        wide("MehrAzanWindow").as_ptr(),
        wide("مهراذان").as_ptr(),
        style,
        0,
        0,
        frame.right - frame.left,
        frame.bottom - frame.top,
        null_mut(),
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    );
    heading(h, "مهراذان", -1, 26, 12, 260, 36, 25);
    label(h, "اوقات شرعی به روش دانشگاه تهران", 26, 52, 280);
    button(h, 50, "تقویم", 402, 28, 110);
    button(h, 51, "تنظیمات", 522, 28, 118);
    label(h, "توسعه‌دهنده · بابک صفابهار", 26, 623, 290);
    let url = PROJECT_URL.trim();
    let link_label = url
        .strip_prefix("https://")
        .unwrap_or("جست‌وجوی مهراذان در GitHub");
    button(h, 53, link_label, 330, 616, 310);
    h
}

pub unsafe fn open_project(h: HWND) {
    let address = PROJECT_URL.trim();
    let url = if address.is_empty() {
        PROJECT_SEARCH_URL
    } else {
        address
    };
    ShellExecuteW(
        h,
        wide("open").as_ptr(),
        wide(url).as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    );
}

unsafe fn panel(parent: HWND) -> HWND {
    CreateWindowExW(
        WS_EX_LAYOUTRTL | WS_EX_CONTROLPARENT,
        wide("MehrAzanWindow").as_ptr(),
        null(),
        WS_CHILD | WS_CLIPCHILDREN,
        px(12),
        px(88),
        px(644),
        px(520),
        parent,
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    )
}
#[allow(clippy::too_many_arguments)]
unsafe fn item(
    h: HWND,
    class: &str,
    title: &str,
    id: i32,
    x: i32,
    y: i32,
    w: i32,
    height: i32,
    style: u32,
) -> HWND {
    let c = CreateWindowExW(
        match class {
            "EDIT" => WS_EX_NOINHERITLAYOUT | WS_EX_LTRREADING,
            _ => WS_EX_RTLREADING,
        },
        wide(class).as_ptr(),
        wide(title).as_ptr(),
        WS_CHILD | WS_VISIBLE | style,
        px(x),
        px(y),
        px(w),
        px(height),
        h,
        id as _,
        GetModuleHandleW(null()),
        null(),
    );
    if class == "EDIT" {
        let ex_style = GetWindowLongPtrW(c, GWL_EXSTYLE);
        SetWindowLongPtrW(c, GWL_EXSTYLE, ex_style & !(WS_EX_LAYOUTRTL as isize));
    }
    SendMessageW(c, WM_SETFONT, font(15) as usize, 1);
    c
}
unsafe fn label(h: HWND, text: &str, x: i32, y: i32, w: i32) {
    item(h, "STATIC", text, -1, x, y, w, 24, SS_START);
}
#[allow(clippy::too_many_arguments)]
unsafe fn heading(
    h: HWND,
    text: &str,
    id: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    size: i32,
) {
    let control = item(h, "STATIC", text, id, x, y, width, height, SS_START);
    SendMessageW(control, WM_SETFONT, font(size) as usize, 1);
}
unsafe fn edit(h: HWND, id: i32, text: &str, x: i32, y: i32, w: i32) {
    item(
        h,
        "EDIT",
        text,
        id,
        x,
        y,
        w,
        24,
        WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
    );
}
unsafe fn button(h: HWND, id: i32, text: &str, x: i32, y: i32, w: i32) {
    item(
        h,
        "BUTTON",
        text,
        id,
        x,
        y,
        w,
        29,
        WS_TABSTOP | BS_OWNERDRAW as u32,
    );
}
unsafe fn check(h: HWND, id: i32, text: &str, x: i32, y: i32, w: i32, value: bool) {
    item(
        h,
        "BUTTON",
        text,
        id,
        x,
        y,
        w,
        25,
        WS_TABSTOP | BS_AUTOCHECKBOX as u32,
    );
    msg(h, id, BM_SETCHECK, value as usize, 0);
}
unsafe fn combo(h: HWND, id: i32, choices: &[&str], selected: usize, x: i32, y: i32, w: i32) {
    item(
        h,
        "COMBOBOX",
        "",
        id,
        x,
        y,
        w,
        230,
        WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
    );
    for s in choices {
        msg(h, id, CB_ADDSTRING, 0, wide(s).as_ptr() as isize);
    }
    msg(h, id, CB_SETCURSEL, selected, 0);
}
pub unsafe fn city(h: HWND) {
    let i = msg(h, 10, CB_GETCURSEL, 0, 0);
    if i > 0 {
        let (_, lat, lon) = CITIES[i as usize - 1];
        set(h, 11, &lat.to_string());
        set(h, 12, &lon.to_string());
        set(h, 13, "Asia/Tehran");
    }
}
pub unsafe fn settings(parent: HWND, c: &Config) -> HWND {
    let h = panel(parent);
    let mut cities = vec!["مختصات دلخواه"];
    cities.extend(CITIES.iter().map(|v| v.0));
    let current = CITIES
        .iter()
        .position(|v| v.1 == c.lat && v.2 == c.lon && c.timezone == "Asia/Tehran")
        .map_or(0, |i| i + 1);
    heading(h, "مکان و منطقهٔ زمانی", -1, 16, 12, 600, 28, 18);
    for (s, x, w) in [
        ("شهر", 16, 150),
        ("عرض", 180, 90),
        ("طول", 280, 90),
        ("منطقهٔ زمانی", 380, 225),
    ] {
        label(h, s, x, 42, w);
    }
    combo(h, 10, &cities, current, 16, 65, 150);
    edit(h, 11, &c.lat.to_string(), 180, 65, 90);
    edit(h, 12, &c.lon.to_string(), 280, 65, 90);
    edit(h, 13, &c.timezone, 380, 65, 230);
    heading(h, "پخش و یادآوری اذان", -1, 16, 108, 600, 28, 18);
    for (s, x, w) in [
        ("نوبت", 16, 64),
        ("حالت", 82, 96),
        ("صدا ٪", 183, 47),
        ("دقیقه قبل", 238, 62),
        ("فایل صوتی", 308, 215),
    ] {
        label(h, s, x, 142, w);
    }
    for (i, slot) in c.slots.iter().enumerate() {
        let y = 165 + i as i32 * 38;
        let id = 100 + i as i32 * 10;
        label(h, solar::NAMES[solar::SLOTS[i]], 16, y + 3, 65);
        combo(
            h,
            id,
            &["خاموش", "فقط اعلان", "پخش اذان"],
            slot.mode as usize,
            82,
            y,
            94,
        );
        edit(h, id + 1, &slot.volume.to_string(), 183, y, 45);
        edit(h, id + 2, &slot.reminder.to_string(), 238, y, 60);
        edit(h, id + 3, &slot.file, 308, y, 183);
        button(h, id + 4, "فایل…", 498, y, 48);
        button(h, id + 5, "پخش", 552, y, 53);
    }
    heading(h, "اصلاح دقیقه‌ای اوقات شرعی", -1, 16, 285, 610, 28, 18);
    for (i, n) in solar::NAMES.iter().enumerate() {
        let x = 16 + i as i32 * 100;
        label(h, n, x, 315, 98);
        edit(h, 200 + i as i32, &c.adjust[i].to_string(), x, 338, 85);
    }
    check(h, 20, "تقویم روی ساعت ویندوز", 16, 384, 195, c.hover);
    check(h, 21, "فقط تاریخ در متن شناور", 217, 384, 190, c.date_only);
    check(h, 22, "اجرا با ورود به ویندوز", 413, 384, 195, c.startup);
    button(h, 30, "ذخیره", 16, 434, 95);
    button(h, 31, "انصراف", 118, 434, 90);
    button(h, 32, "توقف صدا", 220, 434, 95);
    button(h, 33, "تعیین جای ساعت با مکث ۳ ثانیه", 328, 434, 280);
    item(
        h,
        "STATIC",
        "یادآوری صفر یعنی خاموش. برای صدای ماهور، کادر فایل را خالی بگذارید.",
        34,
        16,
        476,
        606,
        38,
        SS_START,
    );
    h
}
fn number<T: std::str::FromStr>(h: HWND, id: i32) -> Result<T, String> {
    let s = get(h, id)
        .trim()
        .chars()
        .map(|c| match c {
            '۰'..='۹' => char::from_u32('0' as u32 + c as u32 - '۰' as u32).unwrap(),
            '٫' => '.',
            '−' => '-',
            _ => c,
        })
        .collect::<String>();
    s.parse().map_err(|_| "عدد معتبر وارد کنید.".into())
}
pub unsafe fn read(h: HWND) -> Result<Config, String> {
    let checked = |id| msg(h, id, BM_GETCHECK, 0, 0) == 1;
    let mut c = Config {
        lat: number(h, 11)?,
        lon: number(h, 12)?,
        timezone: get(h, 13).trim().into(),
        hover: checked(20),
        date_only: checked(21),
        startup: checked(22),
        ..Config::default()
    };
    for (i, s) in c.slots.iter_mut().enumerate() {
        let id = 100 + i as i32 * 10;
        s.mode = msg(h, id, CB_GETCURSEL, 0, 0) as u8;
        s.volume = number(h, id + 1)?;
        s.reminder = number(h, id + 2)?;
        s.file = get(h, id + 3).trim().into();
        if !s.file.is_empty() && !std::path::Path::new(&s.file).is_file() {
            return Err("فایل صوتی انتخاب‌شده پیدا نشد.".into());
        }
    }
    for (i, n) in c.adjust.iter_mut().enumerate() {
        *n = number(h, 200 + i as i32)?;
    }
    c.validate()?;
    Ok(c)
}
pub unsafe fn browse(h: HWND, id: i32) {
    let mut path = vec![0u16; 32768];
    let mut of: OPENFILENAMEW = std::mem::zeroed();
    let filter = wide("MP3, WAV\0*.mp3;*.wav\0\0");
    of.lStructSize = std::mem::size_of_val(&of) as u32;
    of.hwndOwner = GetAncestor(h, GA_ROOT);
    of.lpstrFilter = filter.as_ptr();
    of.lpstrFile = path.as_mut_ptr();
    of.nMaxFile = path.len() as u32;
    of.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR;
    if GetOpenFileNameW(&mut of) != 0 {
        SetDlgItemTextW(h, id, path.as_ptr());
    }
}
pub unsafe fn calendar_panel(parent: HWND) -> HWND {
    let h = panel(parent);
    heading(h, "", 43, 16, 18, 338, 36, 25);
    button(h, 40, "ماه پیش", 16, 65, 94);
    button(h, 41, "ماه بعد", 119, 65, 94);
    button(h, 42, "امروز", 222, 65, 90);
    for (i, name) in ["ش", "ی", "د", "س", "چ", "پ", "ج"].iter().enumerate() {
        item(
            h,
            "STATIC",
            name,
            -1,
            16 + i as i32 * 49,
            119,
            44,
            25,
            SS_CENTER,
        );
    }
    for i in 0..42 {
        item(
            h,
            "BUTTON",
            "",
            300 + i,
            16 + (i % 7) * 49,
            148 + (i / 7) * 44,
            44,
            38,
            WS_TABSTOP | BS_OWNERDRAW as u32,
        );
    }
    heading(h, "اوقات شرعی", -1, 383, 25, 235, 32, 18);

    item(h, "STATIC", "", 44, 383, 62, 235, 28, SS_START);
    for (i, name) in solar::NAMES.iter().enumerate() {
        let y = 116 + i as i32 * 44;
        label(h, name, 383, y, 139);
        heading(h, "", 450 + i as i32, 524, y - 3, 92, 29, 18);
    }
    button(h, 52, "توقف صدا", 383, 398, 115);
    h
}
pub unsafe fn draw_month(h: HWND, date: NaiveDate, c: &Config) {
    use chrono::Datelike;
    let Some((y, m, _)) = calendar::parts(date) else {
        return;
    };
    let first = calendar::first(y, m).unwrap();
    let offset = (first.weekday().num_days_from_monday() + 2) % 7;
    set(
        h,
        43,
        &calendar::digits(format!("{} {}", calendar::MONTHS[m as usize - 1], y)),
    );
    for i in 0..42 {
        let id = 300 + i;
        let d = i - offset as i32;
        let day = first.checked_add_days(Days::new(d.max(0) as u64)).unwrap();
        let visible = d >= 0 && calendar::parts(day).map(|p| p.1) == Some(m);
        ShowWindow(GetDlgItem(h, id), if visible { SW_SHOW } else { SW_HIDE });
        if visible {
            set(h, id, &calendar::digits(d + 1));
            active(h, id, day == date);
        }
    }
    set(h, 44, &calendar::label(date));
    for (i, time) in solar::times(date, c).into_iter().enumerate() {
        let display = time
            .map(|t| calendar::digits(t.with_timezone(&c.zone()).format("%H:%M")))
            .unwrap_or_else(|| "—".into());
        set(h, 450 + i as i32, &display);
    }
}

#[cfg(test)]
#[test]
fn clock_tip_shows_persian_date_above_the_taskbar() {
    unsafe {
        let tip = clock_tip();
        assert!(!tip.is_null(), "clock popup HWND");
        let mut monitor: MONITORINFO = std::mem::zeroed();
        monitor.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let primary = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        assert_ne!(GetMonitorInfoW(primary, &mut monitor), 0);
        let point = POINT {
            x: monitor.rcMonitor.right - 50,
            y: monitor.rcMonitor.bottom - 20,
        };
        let date = "شنبه ۷ آذر ۱۴۰۵";
        assert!(show_clock_tip(tip, point, date, true));
        assert_ne!(IsWindowVisible(tip), 0);
        let mut buffer = [0u16; 48];
        let len = GetWindowTextW(tip, buffer.as_mut_ptr(), buffer.len() as i32);
        assert_eq!(String::from_utf16_lossy(&buffer[..len as usize]), date);
        let mut bounds: RECT = std::mem::zeroed();
        assert_ne!(GetWindowRect(tip, &mut bounds), 0);
        assert!(bounds.bottom <= monitor.rcWork.bottom);
        DestroyWindow(tip);
    }
}
