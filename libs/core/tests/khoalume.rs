use khoalume_core::{config, look, plugin::Spec, search, widget};

#[test]
fn theme_paste_round_trips() {
    let theme = look::Look::resolve(&config::Config::default(), &[]).to_share();
    let code = look::encode_share(&theme);
    assert_eq!(look::encode_share(&look::decode_share(&code).unwrap()), code);
}

#[test]
fn plugin_compatibility_and_registry() {
    let text = include_str!("../../../plugins/stripe/plugin.toml");
    let plugin = Spec::parse("stripe", text).unwrap();
    assert_eq!(plugin.api_version, 1);
    assert_eq!(plugin.version, "1.0.0");
    assert!(Spec::parse("../stripe", text).is_err());
    assert!(Spec::parse("stripe", &format!("api_version=2\n{text}")).is_err());
    assert!(Spec::parse("stripe", &format!("version='1.bad'\n{text}")).is_err());
    let mut ids = std::collections::HashSet::new();
    for meta in widget::ALL.iter().chain(widget::PILL_ONLY.iter()) {
        assert!(ids.insert(meta.id));
        assert_eq!(widget::find_tile(meta.id).unwrap().id, meta.id);
    }
}

#[test]
fn launcher_index_ignores_case_and_marks() {
    assert_eq!(search::bare("ĐẶNG Khoa"), search::bare("dang khoa"));
}

#[test]
fn duplicate_windows_do_not_create_duplicate_group_members() {
    let mut apps = config::Config::default().apps;
    apps.groups.push(config::AppGroup {
        name: "Code".into(),
        apps: vec!["editor".into(), "editor".into(), "shell".into()],
    });
    apps.sanitize_groups();
    assert_eq!(apps.groups[0].apps, ["editor", "shell"]);
}
