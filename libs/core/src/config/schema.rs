//! Versioned TOML interchange. Legacy files remain untouched until explicit import.
use serde::{Deserialize, Deserializer};
use toml_edit::{DocumentMut, value};

pub const CURRENT: u16 = 1;

/// An absent version denotes the compatible legacy schema.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Version;

impl<'de> Deserialize<'de> for Version {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        match u16::deserialize(d)? {
            CURRENT => Ok(Self),
            _ => Err(serde::de::Error::custom("unsupported KhoaLume settings schema")),
        }
    }
}

/// Validate before and after adding the schema version.
/// The caller owns the backup and atomic replacement of the destination.
pub fn import(text: String) -> Result<String, String> {
    let safe = super::imported_chat_defaults(text)?;
    let mut doc = safe
        .trim_start_matches('\u{feff}')
        .parse::<DocumentMut>()
        .map_err(|_| "Invalid settings document".to_owned())?;
    if !doc.contains_key("schema_version") {
        doc["schema_version"] = value(i64::from(CURRENT));
    }
    let migrated = doc.to_string();
    super::parse(&migrated)?;
    Ok(migrated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DEFAULT, parse};
    #[test]
    fn old_exports_are_idempotent_and_future_versions_rejected() {
        let legacy = "# mine\n[start]\nterminal='khoalume'\n[screenshot]\ntool='khoalume'\n";
        let current = import(legacy.into()).unwrap();
        assert!(current.contains("# mine") && current.contains("schema_version = 1"));
        assert_eq!(parse(&current).unwrap().start.terminal, "khoalume");
        assert_eq!(current, import(current.clone()).unwrap());
        for bad in ["schema_version=2", "schema_version=-1", "schema_version='1'", "["] {
            assert!(import(bad.into()).is_err());
        }
    }
    #[test]
    fn new_settings_do_not_send_track_or_account_data() {
        for cfg in [parse(DEFAULT).unwrap(), parse("").unwrap(), Default::default()] {
            assert!(!cfg.music.lyrics && !cfg.music.motion_cover && !cfg.github.enabled && !cfg.updates.auto);
        }
    }
}
