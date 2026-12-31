use super::*;

pub(super) fn hello(cx: &Cx, s: &Settings) -> Vec<N> {
    let app = cx.app;
    let c = &app.config;
    let shape = |name, v: BarShape, key| (name, c.pill.shape == v, choose("pill", "shape", key));

    use khoalume_core::config::AutoHide;
    let hide = |name, value, key| (name, c.bar.auto_hide == value, choose("bar", "auto_hide", key));
    let size = |name, value, key| (name, c.appearance.size == value, choose("appearance", "size", key));
    // Bấm vào tên thì tới đúng dòng đó ở trang của nó.
    let item = |id, label: &str, control: N| {
        let r = spec(id);
        let jump = row([ellipsis(label, 14., 600), icon("f-chevron-right", 9.).color(MUTED)])
            .gap(7.)
            .align(Align::Center)
            .h(Len::Px(30.))
            .button(
                label,
                act(Do::Jump {
                    tab: r.tab,
                    row: (r.title)().into(),
                }),
            )
            .tip(r.tab.path());
        line(vec![jump, space(), control]).h(Len::Px(46.))
    };
    let language = Tab::Language.name();
    let mut quick = vec![item(
        175,
        language,
        language_trigger(language, c.appearance.language, s.language_menu),
    )];
    if s.language_menu {
        quick.push(language_menu_items(cx, language, c.appearance.language).pad(14., 0., 14., 6.));
    }
    let choices = |id, options: &[(&str, bool, Action)]| {
        let name = (spec(id).title)();
        item(id, name, segments(cx, name, options))
    };
    quick.extend([
        choices(1, &edge_choices(cx)),
        choices(
            4,
            &[
                hide(t!("Không", "Off"), AutoHide::Never, "never"),
                hide(t!("Luôn", "Always"), AutoHide::Always, "always"),
                hide(t!("Phóng to", "Maximized"), AutoHide::Maximized, "maximized"),
                hide(t!("Chạm thanh", "Overlap"), AutoHide::Touching, "touching"),
            ],
        ),
        choices(
            36,
            &[
                shape(t!("Nổi", "Floating"), BarShape::Floating, "floating"),
                shape("Notch", BarShape::Notch, "notch"),
            ],
        ),
        item(
            49,
            t!("Chủ đề", "Theme"),
            button(
                look::preset(&c.appearance.theme).map_or(Tab::Look.name(), |p| p.name),
                act(Do::Open(Tab::Look)),
            ),
        ),
        choices(
            65,
            &[
                size(t!("Nhỏ", "Small"), UiSize::Small, "small"),
                size(t!("Vừa", "Medium"), UiSize::Medium, "medium"),
                size(t!("Lớn", "Large"), UiSize::Large, "large"),
                size(t!("Rất lớn", "Extra large"), UiSize::ExtraLarge, "extra_large"),
            ],
        ),
        item(
            176,
            (spec(176).title)(),
            onoff(
                cx,
                (spec(176).title)(),
                app.autostart,
                Action::Autostart(!app.autostart),
            ),
        ),
        item(
            135,
            (spec(135).title)(),
            button(
                if c.weather.place.is_empty() {
                    t!("Chọn", "Choose")
                } else {
                    &c.weather.place
                },
                act(Do::Open(Tab::Weather)),
            ),
        ),
    ]);
    let done = row([text(t!("Xong", "Done"), 14.0, 600).color(BLACK)])
        .h(Len::Px(36.0))
        .pad(24.0, 0.0, 24.0, 0.0)
        .center()
        .bg(cx.theme().accent)
        .hover(WHITE.alpha(0.15))
        .radius(10.0)
        .button(t!("Xong", "Done"), act(Do::Close));

    let mut status = Vec::new();
    if matches!(app.update, Update::Ready(_)) {
        status.push(update_row(app));
    }
    if app.taskbar_shown {
        status.push(setting(
            t!("Taskbar Windows đang hiện", "Windows taskbar is visible"),
            t!(
                "Khi thoát KhoaLume, taskbar sẽ hiện lại",
                "It will return when you exit KhoaLume"
            ),
            button(t!("Ẩn đi", "Hide it"), Action::ShowTaskbar),
        ));
    }
    let mut out = vec![hero(cx), blank(Len::Px(1.), 16.)];
    if !status.is_empty() {
        out.push(group("", status));
    }
    out.push(group(t!("Hay chỉnh nhất", "Most asked"), quick));
    let recent: Vec<_> = app
        .recent_settings
        .iter()
        .filter(|change| change.recorded())
        .map(|change| {
            let state = Settings {
                tab: change.tab,
                advanced: true,
                ..Settings::default()
            };
            let nodes = body(cx, &state);
            let label = recent_title(&nodes, change.field).unwrap_or(change.tab.name());
            let jump = row([icon("f-chevron-right", 14.)])
                .size(32., 32.)
                .center()
                .radius(8.)
                .hover(HOVER)
                .button(
                    change.tab.path(),
                    act(Do::Jump {
                        tab: change.tab,
                        row: label.into(),
                    }),
                );
            let detail = tf!(
                "{} · Trước đó: {}",
                "{} · Previously: {}",
                change.tab.path(),
                change.previous_label()
            );
            setting(
                label,
                &detail,
                row([
                    button(t!("Hoàn tác", "Undo"), act(Do::UndoChange(change.clone()))),
                    jump,
                ])
                .gap(6.),
            )
        })
        .collect();
    if !recent.is_empty() {
        out.push(group(t!("Vừa thay đổi", "Recently changed"), recent));
    }
    if s.hello {
        out.push(row([done]).w(Len::Px(W)).justify(Align::End));
    }
    out
}

/// Đầu trang Tổng quan: màn hình thu nhỏ vẽ đúng thanh đang dùng, cạnh vài con số chung.
fn hero(cx: &Cx) -> N {
    let c = &cx.app.config;
    let count: usize = Tab::ALL
        .iter()
        .map(|&tab| khoalume_core::config::page::changed(tab, c).len())
        .sum();
    let theme = look::preset(&c.appearance.theme).map_or(Tab::Look.name(), |p| p.name);
    let fact = |name: &str, value: String| {
        row([
            text(name, 13., 500).color(MUTED),
            space(),
            ellipsis(value, 13., 600).max_w(240.),
        ])
        .align(Align::Center)
        .h(Len::Px(26.))
    };
    let facts = col([
        ellipsis(format!("KhoaLume {}", env!("CARGO_PKG_VERSION")), 16., 700),
        blank(Len::Px(1.), 6.),
        fact(t!("Chủ đề", "Theme"), theme.into()),
        fact(t!("Đã đổi so với mặc định", "Changed from default"), count.to_string()),
    ])
    .grow();
    row([tiny_screen(cx, c.pill.shape, 236.), facts])
        .gap(24.)
        .align(Align::Center)
        .size(W, 112.)
        .pad(13., 0., 24., 0.)
        .radius(16.)
        .bg(WHITE.alpha(0.05))
        .key(Key::of("overview-hero"), Motion::Jump)
}

fn recent_title(nodes: &[N], field: khoalume_core::config::page::Field) -> Option<&str> {
    nodes.iter().find_map(|node| {
        if let Some((name, _)) = row_title(node)
            && !name.is_empty()
            && changed(node, &[field])
        {
            return Some(name);
        }
        match &node.kind {
            Kind::Row(k) | Kind::Col(k) | Kind::Stack(k) => recent_title(k, field),
            _ => None,
        }
    })
}
