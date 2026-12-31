#![windows_subsystem = "windows"]

use std::process::ExitCode;

use khoalume::shell::{self, Options};
use khoalume_platform::{apps, artwork, hooks, install, machine, taskbar};

fn needs_guard(keep_taskbar: bool, guarded: bool) -> bool {
    !keep_taskbar && !guarded
}

#[derive(Debug, PartialEq, Eq)]
enum Launch {
    Guard,
    Worker,
    Preview { check: bool },
    Help,
    Invalid,
}

/// Unknown options must never fall through to shell takeover.
fn launch(args: &[String], guarded: bool) -> Launch {
    let has = |key: &str| args.iter().any(|x| x == key);
    if has("--help") || has("-h") {
        return Launch::Help;
    }
    if args
        .iter()
        .any(|s| !matches!(s.as_str(), "--bar" | "--guard" | "--keep-taskbar" | "--check"))
    {
        return Launch::Invalid;
    }
    if has("--keep-taskbar") || has("--check") {
        return Launch::Preview { check: has("--check") };
    }
    if !has("--bar") || needs_guard(false, guarded) {
        Launch::Guard
    } else {
        Launch::Worker
    }
}

fn main() -> ExitCode {
    #[cfg(feature = "measure")]
    khoalume_ui::measure::startup("main");
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == khoalume_platform::focus::ARG) {
        return if khoalume_platform::focus::helper(&args).is_some() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    if args.first().is_some_and(|arg| arg == apps::SHORTCUT_ARG) {
        return if args.len() == 2 && apps::open_shortcut(args[1].as_ref()).is_ok() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    let has = |flag: &str| args.iter().any(|a| a == flag);
    // Tiến trình đo của thẻ Máy tính: phải rẽ trước khi dựng bất cứ thứ gì.
    if has("--probe") {
        return machine::probe();
    }
    // Tiến trình phụ giải mã bìa album động bằng IMFMediaEngine: phải rẽ sớm để không nạp giao diện.
    if has(artwork::WORKER_ARG) {
        return artwork::run_worker();
    }
    if has(taskbar::KEEP_ARG) {
        taskbar::keep_places();
        return ExitCode::SUCCESS;
    }
    // Claude Code, Codex hoặc Antigravity gọi để báo trạng thái.
    if let Some(at) = args.iter().position(|a| a == "--hook") {
        return hooks::relay(args.get(at + 1).map_or("", String::as_str));
    }
    if has("--uninstall") {
        return install::uninstall_cli(has("--silent"));
    }
    if has("--restore") {
        khoalume_platform::procs::restore_quiet_windows();
        let done = taskbar::restore();
        // Sau khi thanh đã dừng, để nó không tắt lại banner.
        khoalume_platform::banners::restore();
        return done;
    }
    match launch(&args, taskbar::has_guard()) {
        Launch::Guard => {
            // Chỉ khi người dùng tự mở: tự chạy cùng Windows dùng `--guard`.
            // Vẫn đi tiếp để chờ khoá, vì bản cũ có thể đang thoát để nhường chỗ.
            if args.is_empty() {
                shell::show_running();
            }
            taskbar::guard(&["--bar"])
        }
        Launch::Worker => shell::run(Options {
            take_over: true,
            check: false,
        }),
        Launch::Preview { check } => shell::run(Options {
            take_over: false,
            check,
        }),
        Launch::Help => {
            khoalume_platform::show_help();
            ExitCode::SUCCESS
        }
        Launch::Invalid => ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod regression {
    use super::*;
    #[test]
    fn safe_modes_never_take_over() {
        for guarded in [true, false] {
            assert_eq!(
                launch(&["--keep-taskbar".into()], guarded),
                Launch::Preview { check: false }
            );
            assert_eq!(
                launch(&["--bar".into(), "--check".into()], guarded),
                Launch::Preview { check: true }
            );
            assert_eq!(launch(&["--help".into()], guarded), Launch::Help);
            assert_eq!(launch(&["--restor".into()], guarded), Launch::Invalid);
        }
        assert_eq!(launch(&["--bar".into()], false), Launch::Guard);
        assert_eq!(launch(&["--bar".into()], true), Launch::Worker);
    }
    #[test]
    fn direct_bar_requires_guard() {
        assert!(needs_guard(false, false));
        assert!(!needs_guard(true, false));
        assert!(!needs_guard(false, true));
    }
}
