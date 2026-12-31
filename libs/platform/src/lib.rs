//! Mọi lời gọi Windows của KhoaLume. Mỗi nguồn dữ liệu là một module có hàm `start`, gửi `Event` qua `Emit`.

pub mod agents;
pub mod apps;
pub mod arrange;
mod art_worker;
pub mod artwork;
pub mod ask;
pub mod autostart;
pub mod banners;
pub mod browse;
mod busy;
pub mod captions;
pub mod catalog;
pub mod clean;
pub mod clips;
pub mod control;
pub mod desktop;
pub mod dev;
pub mod dl;
pub mod downloads;
pub mod files;
pub mod find;
pub mod focus;
mod gamepad;
pub mod github;
pub mod google;
mod hid;
pub mod hooks;
pub mod http;
pub mod icons;
pub mod idle;
pub mod install;
pub mod keys;
pub mod landing;
pub mod lumedrop;
pub mod lyrics;
pub mod machine;
pub mod media;
pub mod notices;
pub mod oauth;
pub mod picker;
pub mod plugins;
mod process_names;
pub mod procs;
pub mod quota;
mod raise;
pub mod repos;
pub mod screens;
pub mod secrets;
pub mod shelf;
pub mod sites;
pub mod snap;
pub mod status;
pub mod steam;
pub mod system;
pub mod taskbar;

/// GUI binaries have no attached console. Help never starts the shell.
pub fn show_help() {
    use windows::{
        Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MessageBoxW},
        core::w,
    };
    // SAFETY: No owner, modal call with static NUL-terminated UTF-16 text.
    unsafe {
        let _ = MessageBoxW(
            None,
            w!(
                "khoalume.exe  —  Start the guarded taskbar\n--keep-taskbar  —  Keep the Windows taskbar visible\n--restore  —  Stop and restore Windows\n--uninstall  —  Uninstall this copy"
            ),
            w!("KhoaLume"),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
pub mod taskmgr;
pub mod term;
pub mod tokens;
pub mod tray;
pub mod update;
pub mod wallpaper;
mod wallpaper_engine;
pub mod walls;
pub mod widgets;
pub mod worker;
pub mod worktrees;

pub mod sort;
pub mod sweep;

pub mod elevation;
