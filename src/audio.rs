use crate::config::{asset, Slot};
use rodio::{Decoder, OutputStream, Sink};
use std::{cell::RefCell, fs::File, io::BufReader, path::Path};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

pub const AUDIO_TIMER: usize = 3;
struct Playing {
    sink: Sink,
    _stream: OutputStream,
    window: HWND,
}
thread_local! { static PLAYER:RefCell<Option<Playing>>=const {RefCell::new(None)}; }

pub fn stop() {
    PLAYER.with(|cell| {
        if let Some(p) = cell.borrow_mut().take() {
            unsafe {
                KillTimer(p.window, AUDIO_TIMER);
            }
            p.sink.stop();
        }
    });
}
pub fn release_if_finished() {
    let done = PLAYER.with(|cell| cell.borrow().as_ref().is_some_and(|p| p.sink.empty()));
    if done {
        stop();
    }
}
pub fn play(s: &Slot, hwnd: isize) -> Result<(), String> {
    stop();
    let builtin = asset();
    let path = if s.file.is_empty() {
        builtin.as_path()
    } else {
        Path::new(&s.file)
    };
    let file = File::open(path).map_err(|e| format!("بازکردن فایل صوتی ممکن نشد. {e}"))?;
    let decoder = Decoder::new(BufReader::new(file))
        .map_err(|e| format!("خواندن صدای اذان ممکن نشد. {e}"))?;
    let (stream, handle) =
        OutputStream::try_default().map_err(|e| format!("خروجی صدا در دسترس نیست. {e}"))?;
    let sink = Sink::try_new(&handle).map_err(|e| e.to_string())?;
    sink.set_volume(f32::from(s.volume) / 100.0);
    sink.append(decoder);
    PLAYER.with(|cell| {
        *cell.borrow_mut() = Some(Playing {
            sink,
            _stream: stream,
            window: hwnd as HWND,
        })
    });
    unsafe {
        SetTimer(hwnd as HWND, AUDIO_TIMER, 500, None);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    #[test]
    fn bundled_audio_decodes_to_end() {
        use rodio::Source;
        let data = include_bytes!("../assets/maahur.mp3");
        let decoder = rodio::Decoder::new(std::io::Cursor::new(&data[..])).unwrap();
        let rate = decoder.sample_rate() as usize * decoder.channels() as usize;
        let seconds = decoder.count() / rate;
        assert!((165..=171).contains(&seconds), "duration {seconds}");
    }
}
