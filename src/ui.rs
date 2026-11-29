use crate::{
    calendar,
    config::{Config, CITIES},
    skin, solar,
};
use chrono::{Days, NaiveDate};
use std::{
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{
        Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND},
        Gdi::*,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{Dialogs::*, EM_SETMARGINS},
        HiDpi::GetDpiForSystem,
        Shell::ShellExecuteW,
        WindowsAndMessaging::*,
    },
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
const WIDTH: i32 = 780;
const HEIGHT: i32 = 644;
const SS_CENTER: u32 = 1;
const SS_START: u32 = 0;
const PROJECT_URL: &str = include_str!("project_url.in");
const PROJECT_SEARCH_URL: &str = "https://github.com/search?q=MehrAzan&type=repositories";

pub fn px(value: i32) -> i32 {
    static SCALE: OnceLock<f64> = OnceLock::new();
    let scale = SCALE.get_or_init(|| unsafe {
        let preferred = f64::from(GetDpiForSystem().max(96)) / 96.0;
        let mut work: RECT = std::mem::zeroed();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0) == 0 {
            return preferred;
        }
        // Keep the action row and footer on-screen on short, scaled displays.
        preferred
            .min(f64::from(work.right - work.left - 16) / f64::from(WIDTH + 20))
            .min(f64::from(work.bottom - work.top - 12) / f64::from(HEIGHT + 44))
            .max(0.4)
    });
    (f64::from(value) * scale).round() as i32
}

const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/Vazirmatn-Tabular-Regular.ttf");
const FONT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Vazirmatn-Tabular-SemiBold.ttf");

pub fn font(size: i32) -> HFONT {
    static LOADED: OnceLock<bool> = OnceLock::new();
    static FONTS: [OnceLock<usize>; 8] = [const { OnceLock::new() }; 8];
    let style = match size {
        12 => 0,
        13 => 1,
        14 => 2,
        15 => 3,
        18 => 4,
        20 => 5,
        24 => 6,
        30 => 7,
        _ => 3,
    };
    *FONTS[style].get_or_init(|| unsafe {
        let loaded = *LOADED.get_or_init(|| {
            [FONT_REGULAR, FONT_SEMIBOLD]
                .into_iter()
                .map(|bytes| {
                    let mut count = 0;
                    !AddFontMemResourceEx(
                        bytes.as_ptr().cast(),
                        bytes.len() as u32,
                        null(),
                        &mut count,
                    )
                    .is_null()
                })
                .fold(true, |all, valid| all & valid)
        });
        let family = match (loaded, size >= 18) {
            (true, true) => "Vazirmatn MehrAzan Semibold",
            (true, false) => "Vazirmatn MehrAzan",
            _ => "Segoe UI",
        };
        CreateFontW(
            -px(size),
            0,
            0,
            0,
            if size >= 18 { 600 } else { 400 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            wide(family).as_ptr(),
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

unsafe fn selected(h: HWND, id: i32, bits: isize) {
    let control = GetDlgItem(h, id);
    let state = GetWindowLongPtrW(control, GWLP_USERDATA);
    SetWindowLongPtrW(
        control,
        GWLP_USERDATA,
        (state & !(skin::ACTIVE | skin::TODAY)) | bits,
    );
    InvalidateRect(control, null(), 0);
}
pub unsafe fn select_tab(h: HWND, settings: bool) {
    selected(h, 50, isize::from(!settings));
    selected(h, 51, isize::from(settings));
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
    DwmSetWindowAttribute(
        h,
        DWMWA_WINDOW_CORNER_PREFERENCE as u32,
        (&DWMWCP_ROUND as *const i32).cast(),
        std::mem::size_of::<i32>() as u32,
    );
    heading(h, "مهراذان", -1, 24, 12, 330, 40, 30);
    styled_label(h, "اوقات شرعی به روش دانشگاه تهران", 55, 24, 52, 350, 14);
    button(h, 50, "تقویم", 522, 30, 112);
    button(h, 51, "تنظیمات", 638, 30, 114);
    styled_label(h, "توسعه‌دهنده · بابک صفابهار", 54, 24, 618, 300, 12);
    let url = PROJECT_URL.trim();
    let link_label = url
        .strip_prefix("https://")
        .unwrap_or("جست‌وجوی مهراذان در GitHub");
    button(h, 53, link_label, 510, 611, 246);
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

unsafe fn panel(parent: HWND, kind: isize) -> HWND {
    let panel = CreateWindowExW(
        WS_EX_LAYOUTRTL | WS_EX_CONTROLPARENT,
        wide("MehrAzanWindow").as_ptr(),
        null(),
        WS_CHILD | WS_CLIPCHILDREN,
        px(24),
        px(88),
        px(732),
        px(512),
        parent,
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    );
    SetWindowLongPtrW(panel, GWLP_USERDATA, kind);
    panel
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
    styled_label(h, text, -1, x, y, w, 14);
}

unsafe fn styled_label(h: HWND, text: &str, id: i32, x: i32, y: i32, w: i32, size: i32) {
    heading(h, text, id, x, y, w, 23, size);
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
unsafe fn edit(h: HWND, id: i32, text: &str, x: i32, y: i32, w: i32, centered: bool) {
    let control = item(
        h,
        "EDIT",
        text,
        id,
        x + 6,
        y + 4,
        w - 12,
        22,
        WS_TABSTOP | ES_AUTOHSCROLL as u32 | if centered { ES_CENTER as u32 } else { 0 },
    );
    skin::style_edit(control);
    SendMessageW(control, EM_SETMARGINS, 3, (px(6) << 16 | px(6)) as isize);
}

unsafe fn button(h: HWND, id: i32, text: &str, x: i32, y: i32, w: i32) {
    owner_button(h, id, text, x, y, w, 33);
}

#[allow(clippy::too_many_arguments)]
unsafe fn owner_button(h: HWND, id: i32, text: &str, x: i32, y: i32, w: i32, height: i32) {
    let control = item(
        h,
        "BUTTON",
        text,
        id,
        x,
        y,
        w,
        height,
        WS_TABSTOP | BS_OWNERDRAW as u32,
    );
    skin::style_button(control);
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
    let control = item(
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
    msg(h, id, CB_SETITEMHEIGHT, usize::MAX, px(25) as isize);
    msg(h, id, CB_SETCURSEL, selected, 0);
    skin::style_combo(control);
}
fn display_number(value: impl ToString) -> String {
    calendar::digits(value).replace('.', "٫").replace('-', "−")
}

pub unsafe fn city(h: HWND) {
    let i = msg(h, 10, CB_GETCURSEL, 0, 0);
    if i > 0 {
        let (_, lat, lon) = CITIES[i as usize - 1];
        set(h, 11, &display_number(lat));
        set(h, 12, &display_number(lon));
        set(h, 13, "Asia/Tehran");
    }
    location_status(h);
}

pub unsafe fn location_status(h: HWND) {
    let lat = number::<f64>(h, 11).is_ok_and(|n| (-90.0..=90.0).contains(&n));
    let lon = number::<f64>(h, 12).is_ok_and(|n| (-180.0..=180.0).contains(&n));
    let zone = get(h, 13).trim().parse::<chrono_tz::Tz>().is_ok();
    let notice = match (lat, lon, zone) {
        (true, true, true) => "",
        (true, true, false) => "منطقه زمانی نامشخص است",
        (false, true, true) => "عرض جغرافیایی نامشخص است",
        (true, false, true) => "طول جغرافیایی نامشخص است",
        _ => "مکان یا منطقه زمانی نامشخص است",
    };
    set(h, 35, notice);
}

pub unsafe fn settings(parent: HWND, c: &Config) -> HWND {
    let h = panel(parent, skin::SETTINGS);
    let mut cities = vec!["نامشخص / مختصات دلخواه"];
    cities.extend(CITIES.iter().map(|v| v.0));
    let current = CITIES
        .iter()
        .position(|v| v.1 == c.lat && v.2 == c.lon && c.timezone == "Asia/Tehran")
        .map_or(0, |i| i + 1);
    heading(h, "مکان و منطقه زمانی", -1, 18, 9, 320, 29, 18);
    styled_label(h, "", 35, 360, 13, 354, 13);
    for (caption, x, width) in [
        ("شهر", 18, 164),
        ("عرض", 194, 132),
        ("طول", 338, 132),
        ("منطقه زمانی", 482, 232),
    ] {
        label(h, caption, x, 37, width);
    }
    combo(h, 10, &cities, current, 18, 61, 164);
    edit(h, 11, &display_number(c.lat), 194, 61, 132, true);
    edit(h, 12, &display_number(c.lon), 338, 61, 132, true);
    edit(h, 13, &c.timezone, 482, 61, 232, false);

    heading(h, "پخش و یادآوری اذان", -1, 18, 119, 680, 28, 18);
    for (caption, x, width) in [
        ("نوبت", 18, 84),
        ("حالت", 108, 126),
        ("دقیقه قبل", 246, 84),
        ("٪ صدا", 342, 68),
        ("فایل صوتی", 422, 152),
    ] {
        label(h, caption, x, 148, width);
    }
    for (i, slot) in c.slots.iter().enumerate() {
        let y = 173 + i as i32 * 36;
        let id = 100 + i as i32 * 10;
        label(h, solar::NAMES[solar::SLOTS[i]], 18, y + 5, 84);
        combo(
            h,
            id,
            &["خاموش", "فقط اعلان", "پخش اذان"],
            slot.mode as usize,
            108,
            y,
            126,
        );
        edit(h, id + 2, &display_number(slot.reminder), 246, y, 84, true);
        edit(h, id + 1, &display_number(slot.volume), 342, y, 68, true);
        edit(h, id + 3, &slot.file, 422, y, 150, false);
        button(h, id + 4, "فایل…", 582, y - 1, 62);
        button(h, id + 5, "پخش", 652, y - 1, 62);
    }

    heading(h, "اصلاح دقیقه‌ای اوقات شرعی", -1, 18, 306, 680, 28, 18);
    for (i, caption) in [
        "اذان صبح",
        "طلوع آفتاب",
        "اذان ظهر",
        "غروب آفتاب",
        "اذان مغرب",
        "نیمه‌شب",
    ]
    .iter()
    .enumerate()
    {
        let x = 18 + i as i32 * 117;
        label(h, caption, x, 333, 106);
        edit(
            h,
            200 + i as i32,
            &display_number(c.adjust[i]),
            x,
            357,
            106,
            true,
        );
    }

    check(h, 20, "تقویم روی ساعت ویندوز", 18, 408, 222, c.hover);
    check(h, 21, "فقط تاریخ در متن شناور", 255, 408, 223, c.date_only);
    check(h, 22, "اجرا با ورود به ویندوز", 493, 408, 216, c.startup);
    button(h, 30, "ذخیره", 18, 436, 96);
    button(h, 31, "انصراف", 123, 436, 96);
    button(h, 32, "توقف صدا", 228, 436, 112);
    button(h, 33, "تعیین جای ساعت با مکث ۳ ثانیه", 350, 436, 248);
    styled_label(
        h,
        "یادآوری صفر یعنی خاموش. برای صدای ماهور، کادر فایل را خالی بگذارید.",
        57,
        18,
        470,
        695,
        13,
    );
    styled_label(h, "", 34, 18, 489, 695, 13);
    location_status(h);
    h
}
fn number<T: std::str::FromStr>(h: HWND, id: i32) -> Result<T, String> {
    parse_number(&get(h, id))
}

fn parse_number<T: std::str::FromStr>(value: &str) -> Result<T, String> {
    let s = value
        .trim()
        .chars()
        .map(|c| match c {
            '۰'..='۹' => char::from_u32('0' as u32 + c as u32 - '۰' as u32).unwrap(),
            '٠'..='٩' => char::from_u32('0' as u32 + c as u32 - '٠' as u32).unwrap(),
            '٫' => '.',
            '−' => '-',
            _ => c,
        })
        .collect::<String>();
    if s.is_empty() {
        return Err("نامشخص: مقدار عددی را وارد کنید.".into());
    }
    s.parse()
        .map_err(|_| "نامشخص: مقدار عددی معتبر وارد کنید.".into())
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
    let h = panel(parent, skin::CALENDAR);
    heading(h, "", 43, 20, 18, 374, 42, 24);
    button(h, 40, "ماه پیش", 20, 68, 104);
    button(h, 41, "ماه بعد", 132, 68, 104);
    button(h, 42, "امروز", 244, 68, 98);

    for (i, name) in ["ش", "ی", "د", "س", "چ", "پ", "ج"].iter().enumerate() {
        item(
            h,
            "STATIC",
            name,
            -1,
            20 + i as i32 * 54,
            132,
            48,
            21,
            SS_CENTER,
        );
    }
    for i in 0..42 {
        owner_button(
            h,
            300 + i,
            "",
            20 + (i % 7) * 54,
            162 + (i / 7) * 47,
            48,
            41,
        );
    }
    heading(h, "اوقات شرعی", -1, 448, 20, 262, 33, 20);
    styled_label(h, "", 44, 448, 58, 262, 14);
    for (i, name) in solar::NAMES.iter().enumerate() {
        let y = 118 + i as i32 * 44;
        label(h, name, 448, y + 4, 145);
        heading(h, "", 450 + i as i32, 594, y, 116, 30, 18);
    }
    button(h, 52, "توقف صدا", 448, 416, 113);
    h
}
pub unsafe fn draw_month(h: HWND, date: NaiveDate, c: &Config) {
    use chrono::Datelike;
    let Some((y, m, _)) = calendar::parts(date) else {
        return;
    };
    let first = calendar::first(y, m).unwrap();
    let offset = (first.weekday().num_days_from_monday() + 2) % 7;
    let today = crate::app::now_utc().with_timezone(&c.zone()).date_naive();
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

            let selection = if day == date {
                skin::ACTIVE
            } else if day == today {
                skin::TODAY
            } else {
                0
            };
            selected(h, id, selection);
        }
    }
    set(h, 44, &calendar::label(date));
    for (i, time) in solar::times(date, c).into_iter().enumerate() {
        let display = time
            .map(|t| calendar::digits(t.with_timezone(&c.zone()).format("%H:%M")))
            .unwrap_or_else(|| "داده موجود نیست".into());
        let id = 450 + i as i32;
        msg(
            h,
            id,
            WM_SETFONT,
            font(if time.is_some() { 18 } else { 13 }) as usize,
            1,
        );
        set(h, id, &display);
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

#[cfg(test)]
#[test]
fn win32_uses_vazirmatn_with_tabular_persian_digits() {
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        assert!(!dc.is_null());
        for (size, expected) in [
            (15, "Vazirmatn MehrAzan"),
            (18, "Vazirmatn MehrAzan Semibold"),
        ] {
            let old = SelectObject(dc, font(size));
            let mut name = [0u16; 64];
            GetTextFaceW(dc, name.len() as i32, name.as_mut_ptr());
            let end = name.iter().position(|&v| v == 0).unwrap();
            assert_eq!(String::from_utf16_lossy(&name[..end]), expected);
            let widths = ('۰'..='۹')
                .map(|c| {
                    let mut bounds: SIZE = std::mem::zeroed();
                    GetTextExtentPoint32W(dc, &[c as u16] as *const u16, 1, &mut bounds);
                    bounds.cx
                })
                .collect::<Vec<_>>();
            assert!(
                widths[0] > 0 && widths.iter().all(|&v| v == widths[0]),
                "{widths:?}"
            );
            SelectObject(dc, old);
        }
        DeleteDC(dc);
    }
}

#[cfg(test)]
#[test]
fn localized_numeric_inputs_round_trip() {
    assert_eq!(parse_number::<f64>("−۳۵٫۶۸۹۲"), Ok(-35.6892));
    assert_eq!(parse_number::<u32>("٥٠"), Ok(50));
    assert!(parse_number::<u32>("").unwrap_err().contains("نامشخص"));
}
