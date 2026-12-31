//! Disk diagnostics use a closed vocabulary. Raw service messages can contain
//! values from a config, URLs, clipboard text or notification contents.
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

fn threshold() -> Level {
    static THRESHOLD: OnceLock<Level> = OnceLock::new();
    *THRESHOLD.get_or_init(|| {
        match std::env::var("KHOALUME_LOG")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "error" => Level::Error,
            "warn" => Level::Warn,
            "debug" => Level::Debug,
            "trace" => Level::Trace,
            _ => Level::Info,
        }
    })
}

/// The level is a property of the entry, not of the caller. Counters are not failures, and neither is a PC without Wi-Fi.
pub(super) fn level(source: &str, detail: &str) -> Level {
    match source {
        "ram" | "cpu" | "tray-stats" => Level::Info,
        "wlan" if detail == NO_WLAN_SERVICE => Level::Info,
        "plugin" | "wlan" | "update" => Level::Warn,
        _ => Level::Error,
    }
}

/// `ERROR_SERVICE_NOT_ACTIVE`: Windows does not start the Wi-Fi service on a PC without a Wi-Fi card.
const NO_WLAN_SERVICE: &str = "WlanOpenHandle 1062";

/// Details that KhoaLume builds from its own names and numbers. Anything shaped like a sentence, path or URL stays out.
fn is_code(component: &str, detail: &str) -> bool {
    let word = |s: &str| (1..=48).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    match component {
        "taskbar" | "update" => word(detail),
        "wlan" => detail
            .split_once(' ')
            .is_some_and(|(api, code)| word(api) && code.parse::<u32>().is_ok()),
        "ram" | "cpu" | "tray-stats" => detail.len() <= 2048 && detail.bytes().all(|b| (b' '..=b'~').contains(&b)),
        _ => false,
    }
}

pub(super) fn line(level: Level, source: &str, detail: &str) -> Option<String> {
    if level > threshold() {
        return None;
    }
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Every caller names itself with a literal. Anything else, such as a label with spaces, is not one of ours.
    let named = (1..=24).contains(&source.len()) && source.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
    let component = if named { source } else { "service" };
    let event = match detail {
        "ok" | "settings-loaded" | "profile-created" => detail,
        _ if is_code(component, detail) => detail,
        _ if component == "config" => "settings-error",
        _ => "operation-failed",
    };
    Some(format!("{at} [{level:?}] [{component}] {event}\n"))
}

#[test]
fn logs_do_not_include_payloads_or_untrusted_labels() {
    for source in ["clipboard", "notifications", "plugin", "config", "secret\nlabel"] {
        let output = line(Level::Error, source, "secret-token\nmessage").unwrap();
        assert_eq!(output.lines().count(), 1);
        assert!(!output.contains("secret"));
    }
}

#[test]
fn own_codes_are_kept_and_sentences_are_not() {
    for (source, detail) in [
        ("taskbar", "tray-still-visible"),
        ("update", "TimedOut"),
        ("wlan", "WlanOpenHandle 5"),
        ("ram", "1 2 3"),
        ("cpu", "tong 12 | loc=[1, 2] glass=3/4"),
        ("tray-stats", "[1, 2] [(4a, 3)]"),
    ] {
        let output = line(Level::Error, source, detail).unwrap();
        assert!(output.ends_with(&format!("[{source}] {detail}\n")), "{output}");
    }
    for (source, detail) in [
        ("taskbar", "Notes is using this edge"),
        ("update", "https://host/x?key=1"),
        ("wlan", "my network 5"),
        ("ram", "1\n2"),
    ] {
        let output = line(Level::Error, source, detail).unwrap();
        assert!(output.ends_with("operation-failed\n"), "{output}");
    }
}

#[test]
fn counters_and_a_missing_wifi_service_are_not_errors() {
    for (source, detail, want) in [
        ("ram", "1 2", Level::Info),
        ("cpu", "tong 1", Level::Info),
        ("tray-stats", "[]", Level::Info),
        ("wlan", "WlanOpenHandle 1062", Level::Info),
        ("wlan", "WlanOpenHandle 5", Level::Warn),
        ("update", "TimedOut", Level::Warn),
        ("taskbar", "tray-still-visible", Level::Error),
    ] {
        assert_eq!(level(source, detail), want, "{source}");
    }
}
