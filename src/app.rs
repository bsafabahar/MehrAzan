use crate::{
    audio,
    calendar::{self, digits},
    clock,
    config::Config,
    scheduler::{self, Event},
    skin,
    solar::{NAMES, SLOTS},
    ui::{self, wide},
};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use std::{
    collections::VecDeque,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    time::Instant,
};

use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
};

pub(crate) fn now_utc() -> DateTime<Utc> {
    std::time::SystemTime::now().into()
}

// Timer messages carry a screen position even when direct cursor reads
// are unavailable on the current Windows desktop.
unsafe fn cursor_for_message(message_point: POINT) -> POINT {
    let mut cursor = message_point;
    if GetCursorPos(&mut cursor) != 0 {
        cursor
    } else {
        message_point
    }
}
const TRAY: u32 = WM_APP + 1;
const CLOSE: u32 = WM_APP + 2;
const COMMAND: u32 = WM_APP + 3;
const TRAY_EVENT: u32 = WM_APP + 10;
const SHELL_READY: u32 = WM_APP + 11;
const OPEN_MAIN: u32 = WM_APP + 12;
static SHELL_MSG: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
const T_SCHEDULE: usize = 1;
const T_HOVER: usize = 2;
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    if SHELL_MSG.get() == Some(&m) {
        PostMessageW(h, SHELL_READY, 0, 0);
        return 0;
    }
    match m {
        WM_PAINT => {
            skin::paint(h);
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT => {
            skin::control_color(h, l as HWND, w as HDC, m == WM_CTLCOLOREDIT)
        }
        WM_DRAWITEM => {
            skin::draw_button(&*(l as *const _));
            1
        }
        TRAY => {
            PostMessageW(h, TRAY_EVENT, w, l);
            0
        }
        WM_TIMECHANGE | WM_SETTINGCHANGE => {
            PostMessageW(h, SYS_CHANGE, 0, 0);
            0
        }
        WM_POWERBROADCAST => {
            if matches!(w, 4 | 7 | 18) {
                PostMessageW(h, SYS_CHANGE, w, 0);
            }
            1
        }
        WM_CLOSE => {
            PostMessageW(h, CLOSE, 0, 0);
            0
        }
        WM_COMMAND => {
            PostMessageW(h, COMMAND, w, l);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
fn copy16<const N: usize>(dst: &mut [u16; N], s: &str) {
    for (d, c) in dst.iter_mut().take(N - 1).zip(s.encode_utf16()) {
        *d = c;
    }
}
fn icon() -> HICON {
    static ICON: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *ICON.get_or_init(|| unsafe {
        let data = &include_bytes!("../assets/mehr.ico")[22..];
        CreateIconFromResourceEx(data.as_ptr(), data.len() as u32, 1, 0x30000, 32, 32, 0) as usize
    }) as HICON
}
unsafe fn tray(h: HWND, op: u32, tip: &str, balloon: &str) {
    let mut n: NOTIFYICONDATAW = zeroed();
    n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = h;
    n.uID = 1;
    n.uFlags = NIF_TIP | NIF_MESSAGE | NIF_ICON;
    n.uCallbackMessage = TRAY;
    n.hIcon = icon();
    copy16(&mut n.szTip, tip);
    if !balloon.is_empty() {
        n.uFlags |= NIF_INFO;
        n.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
        copy16(&mut n.szInfoTitle, "مهراذان");
        copy16(&mut n.szInfo, balloon);
    }
    Shell_NotifyIconW(op, &n);
}
struct App {
    h: HWND,
    form: HWND,
    month: HWND,
    popup: HWND,
    config: Config,
    selected: NaiveDate,
    queue: Vec<Event>,
    history: VecDeque<Event>,
    mute: Option<Event>,

    last_point: Option<(i32, i32)>,
    entered: Instant,
    hovered: bool,
    popup_minute: i64,
    tray_minute: i64,
    day: NaiveDate,
    suspended: bool,
    draft_anchor: Option<[i32; 2]>,
}
impl App {
    fn today(&self) -> NaiveDate {
        now_utc().with_timezone(&self.config.zone()).date_naive()
    }
    fn tip(&self) -> String {
        let now = now_utc();
        let mut tip = calendar::label(self.today());
        if !self.config.date_only {
            if let Some(e) = self.queue.iter().find(|e| !e.reminder && e.at >= now) {
                let min = (e.at - now).num_seconds().max(0).div_euclid(60);
                tip.push_str(&digits(format!(
                    "\r\n{} {}  •  {} ساعت و {} دقیقه دیگر",
                    NAMES[SLOTS[e.slot]],
                    e.at.with_timezone(&self.config.zone()).format("%H:%M"),
                    min / 60,
                    min % 60
                )));
            }
        }
        tip
    }
    unsafe fn rebuild(&mut self) {
        let now = now_utc();
        self.day = self.today();
        self.queue = scheduler::upcoming(now, &self.config);
        self.arm(now);
        tray(self.h, NIM_MODIFY, &self.tip(), "");
        self.popup_minute = -1;
    }
    unsafe fn arm(&self, now: DateTime<Utc>) {
        let tomorrow = self.day.succ_opt().unwrap();
        use chrono::TimeZone;
        let midnight = self
            .config
            .zone()
            .from_local_datetime(&tomorrow.and_hms_opt(0, 0, 0).unwrap())
            .earliest()
            .map(|t| t.with_timezone(&Utc))
            .unwrap_or(now + Duration::hours(1));
        let target = self.queue.first().map_or(midnight, |e| e.at.min(midnight));
        SetTimer(
            self.h,
            T_SCHEDULE,
            (target - now).num_milliseconds().clamp(20, 86400000) as u32,
            None,
        );
    }
    unsafe fn due(&mut self, quiet: bool) {
        let now = now_utc();
        let end = self.queue.partition_point(|e| e.at <= now);
        let mut missed = None;
        for e in self.queue.drain(..end).collect::<Vec<_>>() {
            if self
                .history
                .iter()
                .any(|h| h.day == e.day && h.slot == e.slot && h.reminder == e.reminder)
            {
                continue;
            }
            self.history.push_back(e);
            if self.history.len() > 64 {
                self.history.pop_front();
            }
            if quiet || (now - e.at).num_seconds() > 65 {
                if !e.reminder {
                    missed = Some(e);
                }
                continue;
            }
            let name = NAMES[SLOTS[e.slot]];
            let slot = &self.config.slots[e.slot];
            let mut title = if e.reminder {
                digits(format!("{} دقیقه تا {}", slot.reminder, name))
            } else {
                name.into()
            };
            if !e.reminder && slot.mode == 2 && self.mute != Some(e) {
                if let Err(err) = audio::play(slot, self.h as isize) {
                    title = format!("{name} • {err}");
                }
            }
            tray(self.h, NIM_MODIFY, &self.tip(), &title);
        }
        if let Some(e) = missed {
            tray(
                self.h,
                NIM_MODIFY,
                &self.tip(),
                &format!("وقت {} گذشته است.", NAMES[SLOTS[e.slot]]),
            );
        }
        self.rebuild();
    }
    unsafe fn hover(&mut self, p: POINT) {
        let point = Some((p.x, p.y));
        if self.last_point.is_none_or(|(x, y)| {
            x.abs_diff(p.x) > ui::px(4) as u32 || y.abs_diff(p.y) > ui::px(4) as u32
        }) {
            self.last_point = point;
            self.entered = Instant::now();
            self.hovered = false;
            ShowWindow(self.popup, SW_HIDE);
            return;
        }
        let elapsed = self.entered.elapsed().as_millis();
        if elapsed < 400 {
            return;
        }
        let minute = now_utc().timestamp() / 60;
        if self.hovered && self.popup_minute == minute {
            return;
        }
        self.hovered = true;
        self.popup_minute = minute;
        let calibrated = self
            .config
            .clock_anchor
            .zip(crate::clock::anchor_at(p.x, p.y))
            .is_some_and(|(a, b)| {
                a[0].abs_diff(b[0]) <= ui::px(34) as u32 && a[1].abs_diff(b[1]) <= ui::px(18) as u32
            });
        if !calibrated && !clock::contains(p.x, p.y) {
            ShowWindow(self.popup, SW_HIDE);
            return;
        }
        ui::show_clock_tip(self.popup, p, &self.tip(), self.config.date_only);
    }
    unsafe fn hover_timer(&mut self) {
        KillTimer(self.h, T_HOVER);
        ShowWindow(self.popup, SW_HIDE);
        self.last_point = None;
        if self.config.hover {
            SetTimer(self.h, T_HOVER, 250, None);
        }
    }
    unsafe fn menu(&mut self) {
        let m = CreatePopupMenu();
        for (id, name) in [
            (1, "تقویم و اوقات ماه"),
            (2, "تنظیمات"),
            (3, "قطع صدای اذان"),
            (
                4,
                if self.mute.is_some()
                    && self.mute == self.queue.iter().find(|e| !e.reminder).copied()
                {
                    "لغو بی‌صدا کردن نوبت بعدی"
                } else {
                    "فقط نوبت بعد بی‌صدا"
                },
            ),
            (5, "خروج"),
        ] {
            AppendMenuW(m, MF_STRING, id, wide(name).as_ptr());
        }
        let mut p: POINT = zeroed();
        GetCursorPos(&mut p);
        SetForegroundWindow(self.h);
        let cmd = TrackPopupMenu(
            m,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            self.h,
            null(),
        );
        PostMessageW(self.h, WM_NULL, 0, 0);
        DestroyMenu(m);
        self.action(cmd);
    }
    unsafe fn action(&mut self, id: i32) {
        match id {
            1 => {
                if self.month.is_null() {
                    self.selected = self.today();
                    self.month = ui::calendar_panel(self.h);
                }
                ui::draw_month(self.month, self.selected, &self.config);
                ShowWindow(self.form, SW_HIDE);
                ShowWindow(self.month, SW_SHOW);
                self.show(false);
            }
            2 => {
                if self.form.is_null() {
                    self.draft_anchor = self.config.clock_anchor;
                    self.form = ui::settings(self.h, &self.config);
                }
                ShowWindow(self.month, SW_HIDE);
                ShowWindow(self.form, SW_SHOW);
                self.show(true);
            }
            3 => audio::stop(),
            4 => {
                let next = self.queue.iter().find(|e| !e.reminder).copied();
                self.mute = if self.mute == next { None } else { next };
            }
            5 => {
                PostQuitMessage(0);
            }
            _ => {}
        }
    }
    unsafe fn show(&self, settings: bool) {
        ui::select_tab(self.h, settings);
        if IsWindowVisible(self.h) == 0 || IsIconic(self.h) != 0 {
            ui::center(self.h);
            ShowWindow(self.h, SW_RESTORE);
        }
        SetForegroundWindow(self.h);
    }
    unsafe fn command(&mut self, h: HWND, w: usize) {
        let id = (w & 65535) as i32;
        let notification = ((w >> 16) & 65535) as u32;
        if h == self.h && notification == 0 {
            match id {
                50 => self.action(1),
                51 => self.action(2),
                53 => ui::open_project(self.h),
                _ => {}
            }
        } else if h == self.form {
            match (id, notification) {
                (10, 1) => ui::city(h),
                (11..=13, EN_CHANGE) => ui::location_status(h),
                (30, 0) => {
                    let result = ui::read(h).and_then(|mut c| {
                        c.clock_anchor = self.draft_anchor;
                        if c.startup != self.config.startup {
                            startup(c.startup)?;
                        }
                        if let Err(e) = c.save() {
                            if c.startup != self.config.startup {
                                let _ = startup(self.config.startup);
                            }
                            return Err(e);
                        }
                        self.config = c;
                        Ok(())
                    });
                    match result {
                        Ok(()) => {
                            self.close(h);
                            self.rebuild();
                            self.hover_timer();
                            if !self.month.is_null() {
                                ui::draw_month(self.month, self.selected, &self.config);
                            }
                        }
                        Err(e) => ui::set(h, 34, &e),
                    }
                }
                (31, 0) => self.close(h),
                (32, 0) => audio::stop(),
                (33, 0) => {
                    ui::set(h, 33, "اکنون ماوس را روی ساعت ببرید…");
                    SetTimer(self.h, 4, 3000, None);
                }
                (104 | 114 | 124, 0) => {
                    // The file picker owns its modal loop; keep the prayer timer on this thread.
                    let owner = h as usize;
                    std::thread::spawn(move || unsafe {
                        ui::browse(owner as HWND, id - 1);
                    });
                }
                (105 | 115 | 125, 0) => {
                    let i = ((id - 105) / 10) as usize;
                    if let Err(e) =
                        ui::read(h).and_then(|c| audio::play(&c.slots[i], self.h as isize))
                    {
                        ui::set(h, 34, &e)
                    }
                }
                _ => {}
            }
        } else if h == self.month && notification == 0 {
            if id == 52 {
                audio::stop();
                return;
            }
            let Some((y, m, _)) = calendar::parts(self.selected) else {
                return;
            };
            let first = calendar::first(y, m).unwrap();
            let next = match id {
                40 => first.pred_opt(),
                41 => (first + Duration::days(32)).into(),
                42 => Some(self.today()),
                300..=341 => Some(
                    first
                        + Duration::days(
                            (id - 300) as i64
                                - ((first.weekday().num_days_from_monday() + 2) % 7) as i64,
                        ),
                ),
                _ => None,
            };
            if let Some(d) = next {
                if let Some((yy, mm, _)) = calendar::parts(d) {
                    self.selected = if id == 40 || id == 41 {
                        calendar::first(yy, mm).unwrap()
                    } else {
                        d
                    };
                    ui::draw_month(h, self.selected, &self.config);
                }
            }
        }
    }
    unsafe fn close(&mut self, h: HWND) {
        if h == self.h {
            ShowWindow(h, SW_HIDE);
        } else if h == self.form {
            KillTimer(self.h, 4);
            audio::stop();
            self.form = null_mut();
            DestroyWindow(h);
            self.action(1);
        }
    }
}
const STARTUP_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

fn startup_registered() -> bool {
    use std::{os::windows::process::CommandExt, process::Command};
    Command::new("reg.exe")
        .args(["query", STARTUP_KEY, "/v", "MehrAzan"])
        .creation_flags(0x08000000)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn startup(on: bool) -> Result<(), String> {
    use std::{os::windows::process::CommandExt, process::Command};
    let mut cmd = Command::new("reg.exe");
    if on {
        cmd.args([
            "add",
            STARTUP_KEY,
            "/v",
            "MehrAzan",
            "/t",
            "REG_SZ",
            "/d",
            &format!(
                "\"{}\" --background",
                std::env::current_exe()
                    .map_err(|e| e.to_string())?
                    .display()
            ),
            "/f",
        ]);
    } else {
        if !startup_registered() {
            return Ok(());
        }
        cmd.args(["delete", STARTUP_KEY, "/v", "MehrAzan", "/f"]);
    }
    if cmd
        .creation_flags(0x08000000)
        .status()
        .map_err(|e| e.to_string())?
        .success()
    {
        Ok(())
    } else {
        Err("تغییر اجرای خودکار ممکن نشد.".into())
    }
}
pub unsafe fn run() {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
    let args: Vec<_> = std::env::args().skip(1).collect();
    let background = args.iter().any(|arg| arg == "--background");
    let page = if args.iter().any(|arg| arg == "--settings") {
        2
    } else {
        1
    };
    let lock = CreateMutexW(null(), 0, wide("Local\\MehrAzan.SingleInstance").as_ptr());
    if lock.is_null() {
        return;
    }
    if GetLastError() == ERROR_ALREADY_EXISTS {
        if !background {
            let main = FindWindowW(wide("MehrAzanWindow").as_ptr(), wide("مهراذان").as_ptr());
            if !main.is_null() {
                let mut pid = 0;
                GetWindowThreadProcessId(main, &mut pid);
                if pid != 0 {
                    AllowSetForegroundWindow(pid);
                }
                PostMessageW(main, OPEN_MAIN, page, 0);
            }
        }
        CloseHandle(lock);
        return;
    }

    let _ = SHELL_MSG.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
    let class = wide("MehrAzanWindow");
    let mut wc: WNDCLASSW = zeroed();
    wc.lpfnWndProc = Some(proc);
    wc.hIcon = icon();
    wc.lpszClassName = class.as_ptr();
    wc.hInstance = GetModuleHandleW(null());
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.hbrBackground = skin::canvas();
    if RegisterClassW(&wc) == 0 {
        return;
    }
    let h = ui::window();
    let popup = ui::clock_tip();
    let mut config = match Config::load() {
        Ok(c) => c,
        Err(e) => {
            ui::alert(h, &e);
            return;
        }
    };
    if startup_registered() {
        config.startup = true;
    }
    let today = now_utc().with_timezone(&config.zone()).date_naive();
    let mut a = App {
        h,
        form: null_mut(),
        month: null_mut(),
        popup,
        config,
        selected: today,
        queue: vec![],
        history: VecDeque::new(),
        mute: None,

        last_point: None,
        entered: Instant::now(),
        hovered: false,
        popup_minute: -1,
        tray_minute: -1,
        day: today,
        suspended: false,
        draft_anchor: None,
    };
    tray(h, NIM_ADD, "مهراذان", "");
    a.rebuild();
    a.hover_timer();
    if !background {
        a.action(page as i32);
    }
    let mut m: MSG = zeroed();
    while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
        if m.hwnd == h && m.message == SHELL_READY {
            tray(h, NIM_ADD, &a.tip(), "");
            continue;
        }
        match m.message {
            OPEN_MAIN if m.hwnd == h => a.action(m.wParam as i32),
            WM_TIMER if m.hwnd == h && m.wParam == 4 => {
                KillTimer(h, 4);
                let p = cursor_for_message(m.pt);
                if !a.form.is_null() {
                    if let Some(anchor) = crate::clock::anchor_at(p.x, p.y) {
                        a.draft_anchor = Some(anchor);
                        ui::set(a.form, 33, "جای ساعت مشخص شد • ذخیره کنید");
                    } else {
                        ui::set(a.form, 33, "ماوس روی نوار وظیفه نبود • تکرار");
                    }
                }
            }
            CLOSE => a.close(m.hwnd),
            COMMAND => a.command(m.hwnd, m.wParam),
            TRAY_EVENT => match m.lParam as u32 {
                WM_MOUSEMOVE => {
                    let minute = now_utc().timestamp() / 60;
                    if a.tray_minute != minute {
                        a.tray_minute = minute;
                        tray(h, NIM_MODIFY, &a.tip(), "");
                    }
                }
                WM_RBUTTONUP => a.menu(),
                WM_LBUTTONUP => a.action(1),
                _ => {}
            },
            WM_TIMER if m.hwnd == h && m.wParam == T_SCHEDULE => a.due(a.suspended),
            WM_TIMER if m.hwnd == h && m.wParam == T_HOVER => a.hover(cursor_for_message(m.pt)),
            WM_TIMER if m.hwnd == h && m.wParam == audio::AUDIO_TIMER => {
                audio::release_if_finished()
            }
            _ => {
                if (WM_KEYFIRST..=WM_KEYLAST).contains(&m.message)
                    && IsWindowVisible(h) != 0
                    && IsDialogMessageW(h, &m) != 0
                {
                    continue;
                }
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        if m.message == SYS_CHANGE && m.hwnd == h {
            if m.wParam == 4 {
                a.suspended = true
            } else {
                a.due(true);
                a.suspended = false;
            }
        }
    }
    audio::stop();
    tray(h, NIM_DELETE, "", "");
    DestroyWindow(popup);
    DestroyWindow(h);
    CloseHandle(lock);
}
const SYS_CHANGE: u32 = WM_APP + 9;
