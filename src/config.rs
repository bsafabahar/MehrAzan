use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::os::windows::ffi::OsStrExt;
use std::{
    fs,
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};

pub const CITIES: &[(&str, f64, f64)] = &[
    ("تهران", 35.6892, 51.3890),
    ("مشهد", 36.2605, 59.6168),
    ("اصفهان", 32.6546, 51.6680),
    ("شیراز", 29.5918, 52.5837),
    ("تبریز", 38.0800, 46.2919),
    ("قم", 34.6416, 50.8746),
    ("اهواز", 31.3183, 48.6706),
    ("رشت", 37.2808, 49.5832),
    ("کرمان", 30.2839, 57.0834),
    ("یزد", 31.8974, 54.3569),
    ("کرمانشاه", 34.3142, 47.0650),
    ("بندرعباس", 27.1832, 56.2666),
];
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Slot {
    pub mode: u8,
    pub volume: u8,
    pub file: String,
    pub reminder: i64,
}
impl Default for Slot {
    fn default() -> Self {
        Self {
            mode: 2,
            volume: 75,
            file: String::new(),
            reminder: 0,
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Config {
    pub lat: f64,
    pub lon: f64,
    pub timezone: String,
    pub adjust: [i64; 6],
    pub slots: [Slot; 3],
    pub hover: bool,
    pub date_only: bool,
    pub startup: bool,
    pub clock_anchor: Option<[i32; 2]>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            lat: CITIES[0].1,
            lon: CITIES[0].2,
            timezone: "Asia/Tehran".into(),
            adjust: [0; 6],
            slots: Default::default(),
            hover: true,
            date_only: false,
            startup: false,
            clock_anchor: None,
        }
    }
}
pub fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into())).join("MehrAzan")
}
pub fn asset() -> PathBuf {
    std::env::current_exe()
        .unwrap_or_default()
        .with_file_name("assets")
        .join("maahur.mp3")
}
pub fn atomic(path: &Path, data: &str) -> Result<(), String> {
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data).map_err(|e| e.to_string())?;
    let wide = |p: &Path| {
        p.as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>()
    };
    if unsafe {
        MoveFileExW(
            wide(&tmp).as_ptr(),
            wide(path).as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}
impl Config {
    pub fn zone(&self) -> Tz {
        self.timezone.parse().expect("validated timezone")
    }
    pub fn validate(&self) -> Result<(), String> {
        if !(-90.0..=90.0).contains(&self.lat) || !(-180.0..=180.0).contains(&self.lon) {
            return Err("مختصات جغرافیایی خارج از محدوده است.".into());
        }
        if self.timezone.parse::<Tz>().is_err() {
            return Err("منطقهٔ زمانی معتبر وارد کنید، مانند Asia/Tehran".into());
        }
        if self.adjust.iter().any(|n| !(-120..=120).contains(n))
            || self
                .slots
                .iter()
                .any(|s| s.mode > 2 || s.volume > 100 || !(0..=120).contains(&s.reminder))
        {
            return Err("اصلاح و یادآوری حداکثر ۱۲۰ دقیقه و صدا بین صفر و صد است.".into());
        }
        Ok(())
    }
    pub fn load() -> Result<Self, String> {
        let path = dir().join("settings.toml");
        if !path.exists() {
            return Ok(Self::default());
        }
        let c: Self = toml::from_str(&fs::read_to_string(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        c.validate()?;
        Ok(c)
    }
    pub fn save(&self) -> Result<(), String> {
        self.validate()?;
        atomic(
            &dir().join("settings.toml"),
            &toml::to_string(self).map_err(|e| e.to_string())?,
        )
    }
}
