use super::*;
use khoalume_core::{
    msg::Set,
    windows_pages::{Kind as PageKind, PAGES},
};

// Mỗi nhóm bắt đầu tại mã trang ổn định trong danh mục Windows.
fn categories() -> [(&'static str, &'static str, &'static str); 13] {
    [
        ("", "f-home", t!("Trang chủ", "Home")),
        ("win:display", "f-desktop", t!("Hệ thống", "System")),
        (
            "win:bluetooth",
            "f-bluetooth",
            t!("Bluetooth và thiết bị", "Bluetooth & devices"),
        ),
        ("win:network", "f-globe", t!("Mạng và Internet", "Network & internet")),
        ("win:personalization", "f-color", t!("Cá nhân hóa", "Personalization")),
        ("win:installed-apps", "f-apps", t!("Ứng dụng", "Apps")),
        ("win:your-info", "f-person", t!("Tài khoản", "Accounts")),
        (
            "win:date-time",
            "f-clock",
            t!("Thời gian và ngôn ngữ", "Time & language"),
        ),
        ("win:gamebar", "f-gamepad", t!("Trò chơi", "Gaming")),
        ("win:text-size", "f-person", t!("Trợ năng", "Accessibility")),
        ("win:security", "f-shield-checkmark", t!("Bảo mật", "Security")),
        ("win:privacy", "f-lock-closed", t!("Quyền riêng tư", "Privacy")),
        ("win:update", "f-arrow-clockwise", "Windows Update"),
    ]
}

pub(super) fn preference(cx: &Cx) -> N {
    toggle(
        cx,
        t!("Cài đặt Windows của KhoaLume", "KhoaLume Windows settings"),
        t!(
            "Dùng cho Win+I và nút Cài đặt Windows trong KhoaLume",
            "Use for Win+I and Windows settings buttons in KhoaLume"
        ),
        cx.app.config.keys.win_i,
        "keys",
        "win_i",
    )
}

fn quick(cx: &Cx) -> N {
    let c = &cx.app.control;
    let v = cx.app.volume;
    let mut rows = vec![setting(
        t!("Âm lượng", "Volume"),
        "",
        row([
            button("−", Action::Set(Set::Volume(v.level.saturating_sub(5)))),
            text(format!("{}%", v.level), 14., 600),
            button("+", Action::Set(Set::Volume(v.level.saturating_add(5).min(100)))),
            button(
                if v.muted {
                    t!("Bật tiếng", "Unmute")
                } else {
                    t!("Tắt tiếng", "Mute")
                },
                Action::Set(Set::Mute(!v.muted)),
            ),
        ])
        .gap(12.)
        .align(Align::Center),
    )];
    for (name, state, set) in [
        ("Wi-Fi", c.radios.wifi, Set::Wifi as fn(bool) -> Set),
        ("Bluetooth", c.radios.bluetooth, Set::Bluetooth),
        (t!("Ánh sáng ban đêm", "Night light"), c.power.night, Set::Night),
        (t!("Không làm phiền", "Do not disturb"), c.power.quiet, Set::Quiet),
    ] {
        if let Some(on) = state {
            rows.push(setting(name, "", onoff(cx, name, on, Action::Set(set(!on)))));
        }
    }
    group(t!("Điều khiển nhanh", "Quick controls"), rows)
}

pub(super) fn dashboard(cx: &Cx, s: &Settings, section: usize) -> N {
    let (w, h) = window_size(cx);
    let theme = cx.theme();
    let accent = theme.accent;
    let groups = categories();
    let section = section.min(groups.len() - 1);
    let query = look::fold_query(s.find.trim());
    let searching = !query.is_empty();
    let input = Node::new(Kind::Input {
        hint: t!("Tìm cài đặt Windows", "Find Windows settings").into(),
        style: TextStyle::new(13., 500),
        make: |v| act(Do::Find(v)),
        live: Some(Live {
            value: s.find.clone(),
            turn: s.turn,
            typed: |v| act(Do::Find(v)),
            nav: |_| None,
        }),
        secret: false,
    })
    .grow()
    .key(Key::of("settings-find"), Motion::Slide);
    let search = row([icon("f-search", 14.).color(accent), input])
        .gap(9.)
        .align(Align::Center)
        .size(SIDE_W - 32., 36.)
        .pad(12., 0., 12., 0.)
        .bg(CHIP)
        .radius(14.);
    let nav = groups
        .iter()
        .enumerate()
        .map(|(i, &(_, glyph, name))| {
            let active = i == section && !searching;
            let face = row([
                icon(glyph, 16.).color(if active { accent } else { MUTED }),
                ellipsis(name, 14., if active { 700 } else { 500 }).grow(),
            ])
            .gap(12.)
            .align(Align::Center)
            .size(SIDE_W - 32., 36.)
            .pad(12., 0., 10., 0.)
            .radius(10.)
            .hover(HOVER)
            .button(name, act(Do::Windows(i)));
            if active {
                face.bg(accent.alpha(0.16))
                    .key(Key::of("windows-selected"), Motion::Jump)
            } else {
                face
            }
        })
        .collect();
    let sidebar = col([
        row([icon("i-windows11", 20.).color(accent), text("KhoaLume", 18., 700)])
            .gap(10.)
            .align(Align::Center)
            .h(Len::Px(54.)),
        search,
        blank(Len::Px(1.), 12.),
        column(nav, 36., h - 158., "windows-nav", "windows-selected", s),
        row([button(
            t!("Cài đặt KhoaLume", "KhoaLume settings"),
            act(Do::Open(Tab::Keys)),
        )])
        .h(Len::Px(56.))
        .align(Align::Center),
    ])
    .size(SIDE_W, h)
    .pad(16., 0., 16., 0.)
    .bg(BLACK.alpha(0.12));
    let title = if searching {
        t!("Kết quả tìm kiếm", "Search results")
    } else {
        groups[section].2
    };
    let header = row([
        ellipsis(title, 23., 700).grow(),
        button(t!("Mở Windows gốc", "Open native settings"), act(Do::NativeWindows)),
        super::super::window_dots(cx, act(Do::Minimize), act(Do::Maximize), act(Do::Close)),
    ])
    .gap(14.)
    .align(Align::Center)
    .size(w - SIDE_W, 68.)
    .pad(PAD, 0., 14., 0.);
    let home = section == 0 && !searching;
    let mut body = vec![];
    if home {
        body.push(
            col([
                preference(cx),
                setting(
                    t!("Khôi phục Windows Settings", "Restore Windows Settings"),
                    t!(
                        "Tắt giao diện riêng và mở Cài đặt gốc",
                        "Turn off this dashboard and open native settings"
                    ),
                    button(t!("Khôi phục", "Restore"), act(Do::RestoreWindows)),
                ),
            ])
            .bg(accent.alpha(0.11))
            .radius(16.),
        );
        body.push(blank(Len::Px(1.), 18.));
        body.push(quick(cx));
    }
    let mut current = 0;
    let mut links = vec![];
    for (index, page) in PAGES.iter().enumerate() {
        if page.kind != PageKind::Settings {
            continue;
        }
        if let Some(i) = groups.iter().position(|g| g.0 == page.id) {
            current = i;
        }
        if !page.available_on(cx.app.start.windows_build) {
            continue;
        }
        let visible = if searching {
            let hay = look::fold_query(&format!(
                "{} {} {} {}",
                page.vi, page.en, page.keywords, groups[current].2
            ));
            query.split_whitespace().all(|q| hay.contains(q))
        } else if home {
            matches!(
                page.id,
                "win:display"
                    | "win:sound"
                    | "win:storage"
                    | "win:wifi"
                    | "win:background"
                    | "win:installed-apps"
                    | "win:update"
            )
        } else {
            current == section
        };
        if visible {
            let (_, glyph, label) = groups[current];
            links.push(
                line(vec![
                    icon(glyph, 17.).color(accent),
                    words(page.name(), if searching || home { label } else { "" }),
                    icon("f-chevron-right", 13.).color(MUTED),
                ])
                .h(Len::Px(if searching || home { 54. } else { 46. }))
                .radius(10.)
                .hover(HOVER)
                .button(page.name(), act(Do::WindowsPage(index))),
            );
        }
    }
    if links.is_empty() {
        body.push(note(t!("Không tìm thấy cài đặt phù hợp.", "No matching settings.")));
    } else {
        body.push(group(t!("Mở trong Windows", "Open in Windows"), links));
    }
    let sheet = col(body)
        .pad(PAD, 0., PAD, PAD)
        .size(SIZE.0 - SIDE_W, h - 68.)
        .scroll()
        .key(Key::at("windows-content", format!("{section}/{query}")), Motion::Jump);
    let main = row([sheet]).justify(Align::Center).size(w - SIDE_W, h - 68.);
    let mut window = row([sidebar, col([header, main]).bg(SHEET)])
        .size(w, h)
        .bg(theme.surface.window_bottom);
    super::super::button_feedback(&mut window, None);
    window
}
