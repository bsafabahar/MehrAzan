#![windows_subsystem = "windows"]
mod app;
mod audio;
mod calendar;
mod clock;
mod config;
mod scheduler;
mod skin;
mod solar;
mod ui;
fn main() {
    unsafe { app::run() }
}
