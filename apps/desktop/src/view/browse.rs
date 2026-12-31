//! Cửa sổ Tệp: duyệt thư mục cùng kiểu với cửa sổ Cài đặt và Tác vụ.

use khoalume_core::browse::{
    BIN, BrowseState, Do, Drive, Entry, FileKind, Known, Look, Menu, NETWORK, PC, Preview, RECENT, Shot, SortBy,
    crumbs, is_virtual, kind_name, parent, place_name, up,
};
use khoalume_core::color::{BAD, BLACK, Color, MUTED, WHITE};
use khoalume_core::fmt;
use khoalume_core::msg::Action;
use khoalume_core::taskmgr::ROW_H;
use khoalume_core::{t, tf};
use khoalume_ui::RectF;
use khoalume_ui::node::{
    Align, Fill, Gesture, Key, Kind, Len, Live, Motion, Node, TextStyle, col, icon, pic, row, space, stack, text,
};

use super::cards::blank;
use super::taskmgr::virtual_scrollbar;
use super::taskmgr::{CHIP, CHIP_HOVER, HOVER, PAD, SCROLLBAR_W, SIDE_W, SIZE, menu_item, menu_rule};
use super::{Cx, ellipsis};

/// Dải thẻ trên cùng, hàng đường dẫn, và hàng nút.
const TAB_H: f32 = 50.0;
const NAV_H: f32 = 36.0;
const CELL_GAP: f32 = 4.0;
const TOOL_H: f32 = 34.0;
const TABLE_HEAD_H: f32 = 30.0;
const FOOT_H: f32 = 36.0;
const BANNER_H: f32 = 40.0;
const GAP: f32 = 8.0;
const DATE_W: f32 = 132.0;
const KIND_W: f32 = 84.0;
const SIZE_W: f32 = 84.0;
const MENU_W: f32 = 232.0;
const CRUMB_MAX: f32 = 190.0;
/// Khoảng giữa danh sách và khung xem trước, và lề trong của khung.
const PANE_GAP: f32 = 14.0;
const PANE_PAD: f32 = 12.0;
/// Chỗ cho tên và bốn dòng thông tin dưới hình.
const PANE_INFO_H: f32 = 148.0;

type N = Node<Action>;

fn act(what: Do) -> Action {
    Action::Browse(what)
}

pub fn window_size(cx: &Cx) -> (f32, f32) {
    cx.app.browse_size.unwrap_or_else(|| {
        (
            SIZE.0.min((cx.screen_w() - 32.0).max(760.0)),
            SIZE.1.min((cx.screen_h() - 56.0).max(460.0)),
        )
    })
}

fn has_banner(b: &BrowseState) -> bool {
    b.rename.is_some() || b.notice.is_some()
}

/// Mép trên của phần dưới hàng nút.
fn body_top(b: &BrowseState) -> f32 {
    TAB_H + NAV_H + GAP + TOOL_H + GAP + if has_banner(b) { BANNER_H + GAP } else { 0.0 }
}

/// Chỗ cho tên các cột. Chỉ kiểu xem Chi tiết mới có.
fn head_h(b: &BrowseState) -> f32 {
    if b.look == Look::Details {
        TABLE_HEAD_H + 2.0
    } else {
        0.0
    }
}

/// Mép trên và chiều cao của danh sách.
pub fn list_bounds(win_h: f32, b: &BrowseState) -> (f32, f32) {
    let top = body_top(b) + head_h(b);
    (top, (win_h - top - FOOT_H).max(ROW_H * 3.0))
}

/// Chỗ của danh sách trong cửa sổ, không tính thanh cuộn.
pub fn list_rect(cx: &Cx, b: &BrowseState) -> RectF {
    let bar = scrollbar_rect(cx, b);
    RectF {
        x: SIDE_W + PAD,
        w: bar.x - SIDE_W - PAD,
        ..bar
    }
}

/// Bề rộng khung xem trước. Cửa sổ hẹp thì nhường hết cho danh sách.
fn pane_width(inner_w: f32) -> f32 {
    if inner_w < 600.0 {
        0.0
    } else {
        (inner_w * 0.33).clamp(210.0, 420.0).floor()
    }
}

/// Phần của danh sách bị khung xem trước lấy mất, kể cả khoảng hở.
fn pane_room(inner_w: f32, b: &BrowseState) -> f32 {
    match pane_width(inner_w) {
        w if w > 0.0 && b.preview.is_some() => w + PANE_GAP,
        _ => 0.0,
    }
}

fn picture_box(pane_w: f32, pane_h: f32) -> (f32, f32) {
    let w = pane_w - PANE_PAD * 2.0;
    (w, (pane_h - PANE_PAD * 2.0 - PANE_INFO_H).clamp(60.0, w * 1.25).floor())
}

/// Ô chứa hình trong khung xem trước, để `shell` xin hình vừa cỡ.
pub fn preview_box(cx: &Cx) -> (f32, f32) {
    let (w, h) = window_size(cx);
    let top = TAB_H + NAV_H + TOOL_H + GAP * 2.0;
    picture_box(pane_width(w - SIDE_W - PAD * 2.0).max(210.0), h - top - FOOT_H)
}

/// Chỗ thanh cuộn, để `shell` cho kéo trực tiếp.
pub fn scrollbar_rect(cx: &Cx, b: &BrowseState) -> RectF {
    let (w, h) = window_size(cx);
    let (y, list_h) = list_bounds(h, b);
    RectF {
        x: w - PAD - SCROLLBAR_W - pane_room(w - SIDE_W - PAD * 2.0, b),
        y,
        w: SCROLLBAR_W,
        h: list_h,
    }
}

pub fn browse(cx: &Cx, b: &BrowseState) -> N {
    let (w, h) = window_size(cx);
    let theme = cx.theme();
    let main_w = w - SIDE_W;
    let inner_w = main_w - PAD * 2.0;

    let mut body = vec![nav(b, inner_w), tools(b, inner_w)];
    if let Some(bar) = banner(b, inner_w) {
        body.push(bar);
    }
    let list_h = list_bounds(h, b).1;
    let room = pane_room(inner_w, b);
    let list = table(cx, b, inner_w - room, list_h);
    body.push(match &b.preview {
        Some(p) if room > 0.0 => row([list, pane(p, room - PANE_GAP, list_h + head_h(b))])
            .gap(PANE_GAP)
            .align(Align::Start),
        _ => list,
    });
    let main = row([
        sidebar(cx, b, h),
        col([
            tab_strip(cx, b, main_w),
            col(body).gap(GAP).pad(PAD, 0.0, PAD, 0.0),
            footer(b, main_w),
        ])
        .size(main_w, h),
    ])
    .align(Align::Start)
    .size(w, h);

    let mut layers = vec![main];
    if let Some(menu) = &b.menu {
        layers.push(open_menu(theme.surface.menu, b, menu, w, h));
    }
    stack(layers)
        .size(w, h)
        .fill(Fill::Down(vec![(0.0, theme.top), (300.0, theme.surface.window_bottom)]))
}

// ---- Thanh bên ----

fn sidebar(cx: &Cx, b: &BrowseState, h: f32) -> N {
    const TITLE_H: f32 = 54.0;
    let inner_w = SIDE_W - 24.0;
    let accent = cx.theme().accent;
    let here = |p: &str| b.path.eq_ignore_ascii_case(p);
    let place = |ic: &'static str, name: &str, path: &str| {
        let on = here(path);
        row([
            icon(ic, 15.0).color(if on { WHITE } else { MUTED }),
            ellipsis(name, 13.5, if on { 600 } else { 500 }).grow(),
        ])
        .gap(10.0)
        .pad(11.0, 0.0, 8.0, 0.0)
        .size(inner_w, 32.0)
        .radius(9.0)
        .bg(if on { WHITE.alpha(0.13) } else { BLACK.alpha(0.0) })
        .hover(HOVER)
        .button(name, act(Do::Go(path.into())))
        .on(Gesture::Middle, act(Do::TabNew(Some(path.into()))))
        .on(Gesture::Right, act(Do::OpenMenu(Menu::Place(path.into()))))
        .key(Key::at("fw-place", path), Motion::Jump)
    };
    let section = |name: &str| {
        row([text(name, 12.0, 600).color(MUTED)])
            .h(Len::Px(30.0))
            .pad(11.0, 6.0, 0.0, 0.0)
    };
    let mut kids: Vec<N> = b
        .places
        .known
        .iter()
        .map(|(known, path)| place(known_icon(*known), known.name(), path))
        .collect();
    kids.insert(kids.len().min(1), place("f-history", &place_name(RECENT), RECENT));
    if !b.places.pins.is_empty() {
        kids.push(section(t!("Đã ghim", "Pinned")));
        kids.extend(b.places.pins.iter().map(|p| place("f-pin", &place_name(p), p)));
    }
    if !b.places.recent.is_empty() {
        kids.push(section(t!("Gần đây", "Recent")));
        kids.extend(b.places.recent.iter().map(|p| place("f-folder", &place_name(p), p)));
    }
    kids.push(section(t!("Máy tính", "Computer")));
    kids.push(place("f-server", &place_name(PC), PC));
    kids.push(place("f-globe", &place_name(NETWORK), NETWORK));
    kids.push(place("f-delete", &place_name(BIN), BIN));
    if !b.places.drives.is_empty() {
        kids.push(section(t!("Ổ đĩa", "Drives")));
        kids.extend(b.places.drives.iter().map(|d| drive(d, here(&d.path), inner_w, accent)));
    }
    col([
        row([icon("f-folder", 17.0).color(WHITE), text(t!("Tệp", "Files"), 16.0, 600)])
            .gap(9.0)
            .h(Len::Px(TITLE_H))
            .pad(10.0, 0.0, 0.0, 0.0),
        col(kids)
            .gap(2.0)
            .size(inner_w, h - TITLE_H - 10.0)
            .scroll()
            .key(Key::of("fw-places"), Motion::Jump),
    ])
    .pad(12.0, 0.0, 12.0, 0.0)
    .size(SIDE_W, h)
    .bg(BLACK.alpha(0.22))
}

fn known_icon(k: Known) -> &'static str {
    match k {
        Known::Home => "f-home",
        Known::Desktop => "f-desktop",
        Known::Downloads => "f-arrow-download",
        Known::Documents => "f-document",
        Known::Pictures => "f-image",
        Known::Music => "f-music",
        Known::Videos => "f-video",
    }
}

fn drive(d: &Drive, on: bool, w: f32, accent: Color) -> N {
    let letter = d.path.trim_end_matches('\\');
    let name = if d.label.is_empty() {
        tf!("Ổ {letter}", "Drive {letter}")
    } else {
        format!("{} ({letter})", d.label)
    };
    let ic = if d.removable { "f-usb-stick" } else { "f-hard-drive" };
    let mut lines = vec![ellipsis(&name, 13.5, if on { 600 } else { 500 })];
    if let Some((free, total)) = d.room {
        let bar_w = w - 45.0;
        let used = 1.0 - free as f32 / total as f32;
        lines.push(
            stack([
                blank(Len::Px(bar_w), 3.0).radius(1.5).bg(WHITE.alpha(0.12)),
                blank(Len::Px((bar_w * used).max(3.0)), 3.0)
                    .radius(1.5)
                    .bg(if used > 0.92 { BAD } else { accent }),
            ])
            .size(bar_w, 3.0),
        );
        let free = fmt::bytes(free);
        lines.push(ellipsis(tf!("Trống {free}", "{free} free"), 11.5, 500).color(MUTED));
    }
    let tall = lines.len() > 1;
    row([
        icon(ic, 15.0).color(if on { WHITE } else { MUTED }),
        col(lines).gap(3.0).justify(Align::Center).grow(),
    ])
    .gap(10.0)
    .pad(11.0, 0.0, 8.0, 0.0)
    .size(w, if tall { 52.0 } else { 32.0 })
    .radius(9.0)
    .bg(if on { WHITE.alpha(0.13) } else { BLACK.alpha(0.0) })
    .hover(HOVER)
    .button(name, act(Do::Go(d.path.clone())))
    .on(Gesture::Middle, act(Do::TabNew(Some(d.path.clone()))))
    .on(Gesture::Right, act(Do::OpenMenu(Menu::Place(d.path.clone()))))
}

// ---- Đầu cửa sổ ----

/// Nút vuông chỉ có biểu tượng. Chưa dùng được thì mờ đi và không bấm được.
fn tool(ic: &'static str, label: &str, on: bool, what: Do) -> N {
    let n = row([icon(ic, 14.0).color(if on { WHITE } else { WHITE.alpha(0.28) })])
        .size(32.0, 32.0)
        .center()
        .radius(8.0);
    if on {
        n.hover(CHIP_HOVER).button(label, act(what)).tip(label)
    } else {
        n
    }
}

/// Dải thẻ. Nhiều thẻ quá thì chỉ hiện những thẻ quanh thẻ đang xem.
fn tab_strip(cx: &Cx, b: &BrowseState, w: f32) -> N {
    const MIN: f32 = 72.0;
    const GAP: f32 = 4.0;
    let names = b.tab_names();
    let room = w - (PAD - 6.0) - 16.0 - 76.0 - 32.0 - 3.0 * GAP;
    let fits = ((room / (MIN + GAP)) as usize).clamp(1, names.len());
    let from = b.tab.saturating_sub(fits / 2).min(names.len() - fits);
    let tab_w = (room / fits as f32 - GAP).min(190.0).floor();
    let tab = |(i, name): (usize, &String)| {
        let on = i == b.tab;
        let mut label = vec![
            ellipsis(name, 13.0, if on { 600 } else { 500 })
                .color(if on { WHITE } else { MUTED })
                .grow(),
        ];
        // Thẻ hẹp thì nhường chỗ cho tên.
        if tab_w >= 110.0 {
            label.insert(
                0,
                icon("f-folder", 13.0).color(if on { cx.theme().accent } else { MUTED }),
            );
        }
        let mut kids = vec![
            row(label)
                .gap(8.0)
                .grow()
                .h(Len::Px(34.0))
                .pad(11.0, 0.0, 4.0, 0.0)
                .radius(11.0)
                .hover(HOVER)
                .button(name, act(Do::TabPick(i)))
                .on(Gesture::Middle, act(Do::TabClose(Some(i))))
                .key(Key::at("fw-tab", i), Motion::Jump),
        ];
        if on || tab_w >= 110.0 {
            kids.push(
                row([icon("f-dismiss", 10.0).color(MUTED)])
                    .size(28.0, 28.0)
                    .center()
                    .radius(8.0)
                    .hover(CHIP_HOVER)
                    .button(t!("Đóng thẻ", "Close tab"), act(Do::TabClose(Some(i))))
                    .key(Key::at("fw-tab-close", i), Motion::Jump),
            );
        }
        row(kids)
            .size(tab_w, 34.0)
            .pad(0.0, 0.0, 3.0, 0.0)
            .align(Align::Center)
            .radius(11.0)
            .bg(if on { WHITE.alpha(0.13) } else { WHITE.alpha(0.04) })
    };
    let mut kids: Vec<N> = names.iter().enumerate().skip(from).take(fits).map(tab).collect();
    kids.push(tool(
        "f-add",
        t!("Thẻ mới (Ctrl+T)", "New tab (Ctrl+T)"),
        true,
        Do::TabNew(None),
    ));
    kids.push(space());
    kids.push(super::window_dots(
        cx,
        act(Do::Minimize),
        act(Do::Maximize),
        act(Do::Close),
    ));
    row(kids)
        .gap(GAP)
        .size(w, TAB_H)
        .pad(PAD - 6.0, 0.0, 16.0, 0.0)
        .align(Align::Center)
}

fn nav(b: &BrowseState, w: f32) -> N {
    let search_w = if w < 640.0 { 176.0 } else { 224.0 };
    row([
        row([
            tool("f-chevron-left", t!("Lùi", "Back"), b.can_back(), Do::Back),
            tool("f-chevron-right", t!("Tới", "Forward"), b.can_forward(), Do::Forward),
            tool(
                "f-arrow-up",
                t!("Thư mục cha", "Parent folder"),
                up(&b.path).is_some(),
                Do::Up,
            ),
            tool("f-arrow-clockwise", t!("Đọc lại", "Refresh"), true, Do::Reload),
        ]),
        path_bar(b, w - 4.0 * 32.0 - search_w - 2.0 * GAP),
        search_box(b, search_w),
    ])
    .gap(GAP)
    .size(w, NAV_H)
    .align(Align::Center)
}

/// Đường dẫn cắt thành từng chặng bấm được. Dài quá thì bớt từ đầu, chặng đang đứng luôn còn.
/// Bấm vào khoảng trống bên phải là gõ đường dẫn.
fn path_bar(b: &BrowseState, w: f32) -> N {
    let frame = |n: N| n.size(w, NAV_H).align(Align::Center).bg(BLACK.alpha(0.24)).radius(11.0);
    if let Some(typed) = &b.address {
        let field = input(
            t!("Gõ đường dẫn rồi nhấn Enter", "Type a path and press Enter"),
            |s| act(Do::AddressGo(s)),
            Live {
                value: typed.clone(),
                turn: 0,
                typed: |s| act(Do::AddressTyped(s)),
                nav: |_| None,
            },
        )
        .key(Key::of("fw-address"), Motion::Slide);
        return frame(
            row([icon("f-folder-open", 13.0).color(MUTED), field])
                .gap(8.0)
                .pad(12.0, 0.0, 8.0, 0.0),
        );
    }
    const EDIT_W: f32 = 30.0;
    let w_in = w - EDIT_W - 8.0;
    let all = crumbs(&b.path);
    let width = |name: &str| (name.chars().count() as f32 * 7.8).min(CRUMB_MAX) + 36.0;
    let (mut from, mut used) = (all.len(), 44.0);
    while from > 0 && (from == all.len() || used + width(&all[from - 1].0) <= w_in) {
        from -= 1;
        used += width(&all[from].0);
    }
    let crumb = |name: &str, path: &str, last: bool| {
        row([ellipsis(name, 13.0, if last { 600 } else { 500 })
            .color(if last { WHITE } else { MUTED })
            .max_w(CRUMB_MAX.min(w_in - 24.0))])
        .h(Len::Px(28.0))
        .pad(10.0, 0.0, 10.0, 0.0)
        .radius(8.0)
        .align(Align::Center)
        .hover(HOVER)
        .button(name, act(Do::Go(path.into())))
        .key(Key::at("fw-crumb", path), Motion::Jump)
    };
    let mut kids = Vec::new();
    if from > 0 {
        kids.push(crumb("…", &all[from - 1].1, false));
    }
    for (i, (name, path)) in all.iter().enumerate().skip(from) {
        if !kids.is_empty() {
            kids.push(icon("f-chevron-right", 9.0).color(MUTED));
        }
        kids.push(crumb(name, path, i + 1 == all.len()));
    }
    let edit = row([space(), icon("f-edit", 11.0).color(MUTED)])
        .h(Len::Px(28.0))
        .grow()
        .pad(0.0, 0.0, 9.0, 0.0)
        .align(Align::Center)
        .radius(8.0)
        .hover(HOVER)
        .button(t!("Gõ đường dẫn", "Type a path"), act(Do::AddressEdit))
        .key(Key::of("fw-address-edit"), Motion::Jump);
    frame(
        row([row(kids).gap(2.0).align(Align::Center), edit])
            .gap(2.0)
            .pad(4.0, 0.0, 4.0, 0.0),
    )
}

fn input(hint: &str, make: fn(String) -> Action, live: Live<Action>) -> N {
    Node::new(Kind::Input {
        hint: hint.into(),
        style: TextStyle::new(13.0, 500),
        make,
        live: Some(live),
        secret: false,
    })
    .grow()
    .h(Len::Px(30.0))
    .align(Align::Center)
}

fn search_box(b: &BrowseState, w: f32) -> N {
    let field = if b.rename.is_some() || b.address.is_some() {
        // Chỉ được có một ô gõ một lúc, không thì tên mới lại rơi vào ô tìm.
        ellipsis(&b.query, 13.0, 500).color(MUTED).grow()
    } else {
        input(
            t!("Tìm, hoặc dán đường dẫn", "Search or paste a path"),
            |s| act(Do::Search(s)),
            Live {
                value: b.query.clone(),
                turn: b.query_turn,
                typed: |s| act(Do::Query(s)),
                nav: |_| None,
            },
        )
        .key(Key::of("fw-search"), Motion::Slide)
    };
    let mut parts = vec![icon("f-search", 13.0).color(MUTED), field];
    if !b.query.is_empty() {
        parts.push(
            row([icon("f-dismiss", 12.0).color(MUTED)])
                .size(28.0, 28.0)
                .center()
                .radius(7.0)
                .hover(HOVER)
                .button(t!("Xoá tìm kiếm", "Clear search"), act(Do::ClearQuery)),
        );
    }
    row(parts)
        .gap(7.0)
        .size(w, NAV_H)
        .pad(12.0, 0.0, 4.0, 0.0)
        .align(Align::Center)
        .bg(BLACK.alpha(0.24))
        .radius(11.0)
}

/// Nút có chữ, `drop` là có mũi tên mở menu.
fn chip(ic: &'static str, label: &str, drop: bool, on: bool, what: Do) -> N {
    let mut kids = vec![icon(ic, 12.5).color(WHITE), text(label, 13.0, 600)];
    if drop {
        kids.push(icon("f-chevron-down", 9.0).color(MUTED));
    }
    let n = row(kids)
        .gap(7.0)
        .h(Len::Px(32.0))
        .pad(11.0, 0.0, 11.0, 0.0)
        .align(Align::Center)
        .radius(10.0)
        .bg(CHIP);
    if on {
        n.hover(CHIP_HOVER).button(label, act(what))
    } else {
        n.opacity(0.4)
    }
}

fn tools(b: &BrowseState, w: f32) -> N {
    let n = b.picked().len();
    let real = !is_virtual(&b.path);
    let mut kids = if b.path == BIN {
        vec![
            chip("f-arrow-swap", t!("Khôi phục", "Restore"), false, n > 0, Do::Restore),
            chip(
                "f-delete",
                t!("Xoá hẳn", "Delete permanently"),
                false,
                n > 0,
                Do::Delete,
            ),
            chip(
                "f-broom",
                t!("Dọn sạch", "Empty bin"),
                false,
                !b.entries.is_empty(),
                Do::EmptyBin,
            ),
        ]
    } else {
        vec![
            // Đang xem kết quả tìm thì không rõ tạo ở đâu.
            chip("f-add", t!("Mới", "New"), true, b.writable(), Do::OpenMenu(Menu::New)),
            blank(Len::Px(2.0), 1.0),
            tool("f-cut", t!("Cắt", "Cut"), n > 0 && real, Do::Cut),
            tool("f-copy", t!("Chép", "Copy"), n > 0, Do::Copy),
            tool("f-clipboard", t!("Dán", "Paste"), b.writable(), Do::Paste),
            tool("f-edit", t!("Đổi tên", "Rename"), n > 0 && real, Do::RenameStart),
            tool(
                "f-delete",
                t!("Bỏ vào Thùng rác", "Move to Recycle Bin"),
                n > 0 && real,
                Do::Trash,
            ),
        ]
    };
    kids.extend([
        space(),
        chip(
            "f-text-bullet-list",
            t!("Xếp", "Sort"),
            true,
            true,
            Do::OpenMenu(Menu::Sort),
        ),
        chip(
            look_icon(b.look),
            t!("Xem", "View"),
            true,
            true,
            Do::OpenMenu(Menu::Look),
        ),
        tool(
            "f-more-horizontal",
            t!("Menu đầy đủ của Windows", "Full Windows menu"),
            b.path != RECENT || n > 0,
            Do::Native,
        ),
    ]);
    row(kids).gap(4.0).size(w, TOOL_H).align(Align::Center)
}

fn look_icon(look: Look) -> &'static str {
    match look {
        Look::Details => "f-layout-row-two",
        Look::List => "f-apps-list",
        Look::Icons => "f-grid",
        Look::Big => "f-image",
    }
}

/// Dải đổi tên, hoặc dải báo lỗi của thao tác vừa làm.
fn banner(b: &BrowseState, w: f32) -> Option<N> {
    let button = |label: &str, bg: Color, hover: Color, what| {
        row([text(label, 12.5, 600)])
            .h(Len::Px(28.0))
            .pad(12.0, 0.0, 12.0, 0.0)
            .center()
            .bg(bg)
            .hover(hover)
            .radius(8.0)
            .button(label, act(what))
    };
    let (kids, bg) = if let Some(r) = &b.rename {
        let field = input(
            t!("Tên mới", "New name"),
            |s| act(Do::RenameSave(Some(s))),
            Live {
                value: r.value.clone(),
                turn: 0,
                typed: |s| act(Do::RenameTyped(s)),
                nav: |_| None,
            },
        )
        .key(Key::at("fw-rename", &r.path), Motion::Slide);
        let mut kids = vec![icon("f-edit", 13.0).color(MUTED), field];
        if !r.more.is_empty() {
            let n = r.more.len() + 1;
            kids.push(text(tf!("{n} mục, tự đánh số", "{n} items, numbered"), 12.5, 500).color(MUTED));
        }
        if let Some(why) = r.problem {
            kids.push(text(why, 12.5, 500).color(BAD));
        }
        kids.push(button(
            t!("Đổi tên", "Rename"),
            CHIP_HOVER,
            WHITE.alpha(0.26),
            Do::RenameSave(None),
        ));
        kids.push(button(t!("Huỷ", "Cancel"), CHIP, CHIP_HOVER, Do::RenameCancel));
        (kids, BLACK.alpha(0.32))
    } else {
        let kids = vec![
            icon("f-warning", 15.0).color(BAD),
            ellipsis(b.notice.as_ref()?, 13.0, 600).grow(),
            button(t!("Đóng", "Close"), CHIP, CHIP_HOVER, Do::Escape),
        ];
        (kids, BAD.alpha(0.18))
    };
    Some(
        row(kids)
            .gap(GAP)
            .size(w, BANNER_H)
            .pad(12.0, 0.0, 6.0, 0.0)
            .align(Align::Center)
            .bg(bg)
            .radius(10.0),
    )
}

// ---- Danh sách ----

fn table(cx: &Cx, b: &BrowseState, w: f32, h: f32) -> N {
    let list_w = w - SCROLLBAR_W;
    let accent = cx.theme().accent;
    let vw = b.window();
    let mut parts = Vec::new();
    // Khung xem trước đã ghi loại tệp, nên nhường cột đó cho tên.
    let kinds = pane_room(window_size(cx).0 - SIDE_W - PAD * 2.0, b) == 0.0;
    let shown = (vw.start..vw.end).filter_map(|i| Some((i, b.row(i)?)));
    let rows: Vec<N> = if b.look == Look::Details {
        parts.push(table_head(b, list_w, kinds));
        shown.map(|(_, e)| entry_row(b, e, list_w, accent, kinds)).collect()
    } else {
        let cells: Vec<N> = shown.map(|(_, e)| entry_cell(b, e, accent)).collect();
        cells.chunks(b.cols()).map(|line| row(line.to_vec())).collect()
    };
    let list = if rows.is_empty() {
        col([empty(b)])
            .align(Align::Center)
            .pad(0.0, (h * 0.32).floor(), 0.0, 0.0)
    } else {
        col(rows)
    };
    let list = list
        .size(list_w, h)
        .scroll()
        .wheel(|steps| act(Do::ScrollSteps(steps)))
        .on(Gesture::Click, act(Do::ClearSelection))
        .on(Gesture::Right, act(Do::Menu(None)))
        .key(Key::of("fw-list"), Motion::Jump);
    let mut layers = vec![list];
    if b.dropping {
        layers.push(blank(Len::Px(list_w), h).bg(accent.alpha(0.10)).radius(12.0));
    }
    if let Some(([x0, y0, x1, y1], _)) = &b.marquee {
        let (x0, x1) = (x0.clamp(0.0, list_w), x1.clamp(0.0, list_w));
        let (y0, y1) = (y0.clamp(0.0, h), y1.clamp(0.0, h));
        let mark = blank(Len::Px((x1 - x0).max(1.0)), (y1 - y0).max(1.0))
            .bg(accent.alpha(0.22))
            .radius(5.0)
            .key(Key::of("fw-marquee"), Motion::Jump);
        layers.push(row([mark]).pad(x0, y0, 0.0, 0.0));
    }
    let bar = virtual_scrollbar(h, vw.thumb_h, vw.thumb_y, vw.max_scroll > 0.0);
    parts.push(row([stack(layers).size(list_w, h), bar]).align(Align::Start).size(w, h));
    col(parts).gap(2.0).w(Len::Px(w))
}

fn table_head(b: &BrowseState, list_w: f32, kinds: bool) -> N {
    let head = |by: SortBy, label: &str, w: Len, right: bool| {
        let on = b.sort == by;
        let label_node = text(label, 12.5, 600).color(if on { WHITE } else { MUTED });
        let mut parts = vec![label_node];
        if on {
            let arrow = if b.desc { "f-chevron-down" } else { "f-chevron-up" };
            parts.insert(usize::from(!right), icon(arrow, 9.5).color(WHITE));
        }
        if right {
            parts.insert(0, space());
        }
        row(parts)
            .gap(5.0)
            .w(w)
            .h(Len::Px(28.0))
            .pad(8.0, 0.0, 8.0, 0.0)
            .align(Align::Center)
            .radius(7.0)
            .hover(HOVER)
            .button(tf!("Xếp theo {label}", "Sort by {label}"), act(Do::Sort(by)))
    };
    let mut heads = vec![
        head(SortBy::Name, t!("Tên", "Name"), Len::Fill(1.0), false),
        head(
            SortBy::Modified,
            if b.path == BIN {
                t!("Ngày xoá", "Deleted")
            } else {
                t!("Ngày sửa", "Modified")
            },
            Len::Px(DATE_W),
            false,
        ),
    ];
    if kinds {
        heads.push(head(SortBy::Kind, t!("Loại", "Type"), Len::Px(KIND_W), false));
    }
    heads.push(head(SortBy::Size, t!("Cỡ", "Size"), Len::Px(SIZE_W), true));
    row(heads).size(list_w, TABLE_HEAD_H).align(Align::Center)
}

fn kind_icon(e: &Entry) -> &'static str {
    match FileKind::of(e) {
        FileKind::Folder if e.path.ends_with(":\\") => "f-hard-drive",
        FileKind::Folder => "f-folder",
        FileKind::Image => "f-image",
        FileKind::Video => "f-video",
        FileKind::Music => "f-music",
        FileKind::Archive => "f-archive",
        FileKind::Code => "f-code",
        FileKind::App => "f-window",
        FileKind::Document | FileKind::Other => "f-document",
    }
}

/// Màu của biểu tượng trong lưới, để nhìn lướt là phân biệt được loại tệp.
fn kind_color(e: &Entry, accent: Color) -> Color {
    match FileKind::of(e) {
        FileKind::Folder => accent,
        FileKind::Image => Color::rgb(0x8fd3a8),
        FileKind::Video => Color::rgb(0xc9a5f2),
        FileKind::Music => Color::rgb(0xf2a0b9),
        FileKind::Archive => Color::rgb(0xe8c474),
        FileKind::Code => Color::rgb(0x8cc8f0),
        _ => WHITE.alpha(0.62),
    }
}

/// Phần chung của một mục ở mọi kiểu xem: bấm, bấm phải, bấm giữa và kéo ra ngoài.
fn entry_button(n: N, b: &BrowseState, e: &Entry, accent: Color) -> N {
    let on = b.selected.contains(&e.path);
    let faded = e.hidden || b.cut.contains(&e.path);
    let click = Do::RowClick {
        path: e.path.clone(),
        ctrl: false,
        shift: false,
    };
    let n = n
        .bg(if on { accent.alpha(0.22) } else { BLACK.alpha(0.0) })
        .hover(HOVER)
        .opacity(if faded { 0.5 } else { 1.0 })
        .button(&e.name, act(click))
        .on(Gesture::Right, act(Do::Menu(Some(e.path.clone()))))
        .key(Key::at("fw-row", &e.path), Motion::Jump);
    let n = if e.dir && b.path != BIN {
        n.on(Gesture::Middle, act(Do::TabNew(Some(e.path.clone()))))
    } else {
        n
    };
    if b.path == BIN || b.path == PC || b.path == NETWORK {
        return n;
    }
    n.drag_files(khoalume_core::shelf::DragFiles {
        path: e.path.clone(),
        group: (on && b.selected.len() > 1).then(|| b.picked().into()),
    })
}

/// Một ô trong lưới hoặc trong danh sách nhiều cột.
fn entry_cell(b: &BrowseState, e: &Entry, accent: Color) -> N {
    // Chừa khe giữa các ô, để nhiều ô được chọn không dính thành một mảng.
    let (w, h) = b.cell_size();
    let (w, h) = (w - CELL_GAP, h - CELL_GAP);
    let cell = |n: N| {
        row([n])
            .pad(CELL_GAP / 2.0, CELL_GAP / 2.0, 0.0, 0.0)
            .size(w + CELL_GAP, h + CELL_GAP)
    };
    let weight = if b.selected.contains(&e.path) { 600 } else { 500 };
    let tint = kind_color(e, accent);
    let Some(side) = b.look.picture() else {
        let n = row([
            row([icon(kind_icon(e), 15.0).color(tint)]).size(20.0, 28.0).center(),
            ellipsis(&e.name, 13.0, weight).grow(),
        ])
        .gap(8.0)
        .size(w, h)
        .pad(8.0, 0.0, 8.0, 0.0)
        .align(Align::Center)
        .radius(9.0);
        return cell(entry_button(n, b, e, accent));
    };
    let picture = match b.pics.get(&e.path) {
        Some(Some(p)) => {
            let (iw, ih) = (p.0.w.max(1) as f32, p.0.h.max(1) as f32);
            let fit = (side / iw).min(side / ih).min(1.0);
            pic(p, (iw * fit).max(1.0), (ih * fit).max(1.0)).radius(6.0)
        }
        _ => icon(kind_icon(e), (side * 0.72).floor()).color(tint),
    };
    let n = col([
        row([picture]).size(w - 12.0, side).center(),
        row([ellipsis(&e.name, 12.5, weight).max_w(w - 16.0)])
            .size(w - 12.0, 20.0)
            .center(),
    ])
    .gap(8.0)
    .size(w, h)
    .pad(6.0, 10.0, 6.0, 0.0)
    .radius(12.0);
    cell(entry_button(n, b, e, accent).tip(&e.name))
}

/// Khung xem trước: hình hoặc mấy dòng đầu, tên và thông tin của tệp đang chọn. Bấm vào hình thì mở tệp.
fn pane(p: &Preview, w: f32, h: f32) -> N {
    let (box_w, box_h) = picture_box(w, h);
    let mut size = None;
    let image = FileKind::of(&p.entry) == FileKind::Image;
    let picture = match &p.shot {
        Shot::Ready(image, real) => {
            size = *real;
            let (iw, ih) = real.unwrap_or((image.0.w, image.0.h));
            // Ảnh nhỏ thì để nguyên cỡ, phóng lên chỉ thấy vỡ hạt.
            let fit = (box_w / iw.max(1) as f32).min(box_h / ih.max(1) as f32).min(1.0);
            pic(image, (iw as f32 * fit).max(1.0), (ih as f32 * fit).max(1.0)).radius(6.0)
        }
        Shot::Text(lines) => {
            const LINE: f32 = 16.0;
            let lines = lines.iter().take((box_h / LINE) as usize);
            let line =
                |s: &String| row([ellipsis(s, 11.5, 500).color(WHITE.alpha(0.78)).max_w(box_w)]).size(box_w, LINE);
            col(lines.map(line).collect::<Vec<_>>()).size(box_w, box_h)
        }
        Shot::Loading => icon(kind_icon(&p.entry), 30.0).color(WHITE.alpha(0.16)),
        Shot::Failed => col([
            icon(kind_icon(&p.entry), 30.0).color(WHITE.alpha(0.24)),
            ellipsis(
                if image {
                    t!("Không xem trước được ảnh này", "Can’t preview this image")
                } else {
                    t!("Không có bản xem trước", "No preview available")
                },
                12.5,
                500,
            )
            .color(MUTED),
        ])
        .gap(10.0)
        .align(Align::Center),
    };
    let open = if image {
        t!("Mở ảnh", "Open image")
    } else {
        t!("Mở tệp", "Open file")
    };
    let line = |label: &str, value: String| {
        row([text(label, 12.5, 500).color(MUTED), space(), ellipsis(value, 12.5, 500)])
            .gap(10.0)
            .size(box_w, 22.0)
            .align(Align::Center)
    };
    let e = &p.entry;
    let mut info = vec![ellipsis(&e.name, 13.5, 600).max_w(box_w).h(Len::Px(28.0))];
    if let Some((iw, ih)) = size {
        info.push(line(t!("Kích thước", "Dimensions"), format!("{iw} × {ih}")));
    }
    info.push(line(t!("Loại", "Type"), kind_name(e)));
    info.push(line(t!("Cỡ", "Size"), fmt::bytes(e.size)));
    info.push(line(t!("Ngày sửa", "Modified"), date_text(e.modified)));
    col([
        row([picture])
            .size(box_w, box_h)
            .center()
            .radius(8.0)
            .button(open, act(Do::OpenSelected))
            .tip(open),
        col(info),
    ])
    .gap(14.0)
    .size(w, h)
    .pad(PANE_PAD, PANE_PAD, PANE_PAD, PANE_PAD)
    .bg(BLACK.alpha(0.14))
    .radius(12.0)
    .key(Key::of("fw-preview"), Motion::Jump)
}

fn empty(b: &BrowseState) -> N {
    let (ic, line): (_, &str) = if b.loading {
        if b.deep {
            (
                "f-search",
                t!("Đang tìm trong các thư mục con…", "Searching subfolders…"),
            )
        } else {
            ("f-folder-open", t!("Đang đọc thư mục…", "Reading folder…"))
        }
    } else if let Some(e) = &b.error {
        ("f-warning", e)
    } else if b.deep {
        ("f-search", t!("Không tìm thấy tệp nào", "No files found"))
    } else if !b.query.is_empty() {
        (
            "f-search",
            t!(
                "Thư mục này không có. Nhấn Enter để tìm cả thư mục con.",
                "Not in this folder. Press Enter to search subfolders."
            ),
        )
    } else {
        ("f-folder-open", t!("Thư mục trống", "This folder is empty"))
    };
    col([
        icon(ic, 30.0).color(WHITE.alpha(0.24)),
        ellipsis(line, 13.5, 500).color(MUTED),
    ])
    .gap(12.0)
    .align(Align::Center)
}

pub fn date_text(m: [u16; 5]) -> String {
    let [y, mo, d, h, mi] = m;
    if y == 0 {
        return String::new();
    }
    if khoalume_core::lang::english() {
        format!("{} {d}, {y} {h:02}:{mi:02}", fmt::month(mo as u8))
    } else {
        format!("{d:02}/{mo:02}/{y} {h:02}:{mi:02}")
    }
}

fn entry_row(b: &BrowseState, e: &Entry, w: f32, accent: Color, kinds: bool) -> N {
    let on = b.selected.contains(&e.path);
    let mut name = vec![
        row([icon(kind_icon(e), 16.0).color(if e.dir { accent } else { WHITE.alpha(0.62) })])
            .size(20.0, ROW_H)
            .center(),
        ellipsis(&e.name, 13.5, if on { 600 } else { 500 }),
    ];
    if b.deep {
        // Kết quả tìm nằm rải rác, cần biết nó ở đâu.
        let at = parent(&e.path).unwrap_or_default();
        let at = at
            .strip_prefix(&b.path)
            .unwrap_or(&at)
            .trim_start_matches('\\')
            .to_string();
        name.push(ellipsis(at, 12.0, 500).color(MUTED).grow());
    } else if !e.from.is_empty() {
        name.push(ellipsis(&e.from, 12.0, 500).color(MUTED).grow());
    }
    let cell = |s: String, w: f32| {
        row([ellipsis(s, 12.5, 500).color(MUTED)])
            .size(w, ROW_H)
            .pad(8.0, 0.0, 8.0, 0.0)
            .align(Align::Center)
    };
    let size = if e.dir { String::new() } else { fmt::bytes(e.size) };
    let mut cells = vec![
        row(name)
            .gap(9.0)
            .grow()
            .h(Len::Px(ROW_H))
            .pad(8.0, 0.0, 8.0, 0.0)
            .align(Align::Center),
        cell(date_text(e.modified), DATE_W),
    ];
    if kinds {
        cells.push(cell(kind_name(e), KIND_W));
    }
    cells.push(cell(size, SIZE_W).justify(Align::End));
    entry_button(row(cells).size(w, ROW_H).radius(8.0), b, e, accent)
}

// ---- Chân cửa sổ và menu ----

fn footer(b: &BrowseState, w: f32) -> N {
    let total = b.visible.len();
    let mut line = tf!("{total} mục", "{total} items");
    if b.cut_short {
        line = tf!(
            "{total} kết quả đầu tiên, hãy gõ thêm",
            "First {total} results. Type more to narrow."
        );
    } else if b.deep && b.loading {
        line = tf!("{total} kết quả, đang tìm tiếp…", "{total} results, still searching…");
    }
    let (n, size) = b.picked_size();
    let mut kids = vec![text(line, 12.5, 500).color(MUTED)];
    if n > 0 {
        let size = fmt::bytes(size);
        kids.push(text(
            tf!("Đã chọn {n} mục · {size}", "{n} selected · {size}"),
            12.5,
            600,
        ));
    }
    let link = |ic, label: &str, what| {
        row([icon(ic, 12.0).color(MUTED), text(label, 12.5, 500).color(MUTED)])
            .gap(6.0)
            .h(Len::Px(28.0))
            .pad(8.0, 0.0, 8.0, 0.0)
            .align(Align::Center)
            .radius(7.0)
            .hover(HOVER)
            .button(label, act(what))
    };
    kids.push(space());
    kids.push(if b.hidden {
        link("f-eye-off", t!("Giấu tệp ẩn", "Hide hidden files"), Do::ShowHidden)
    } else {
        link("f-eye", t!("Hiện tệp ẩn", "Show hidden files"), Do::ShowHidden)
    });
    kids.push(link("f-open", "File Explorer", Do::Explorer));
    row(kids)
        .gap(14.0)
        .size(w, FOOT_H)
        .pad(PAD + 8.0, 0.0, PAD, 0.0)
        .align(Align::Center)
}

/// Các mục của menu đang mở, và hàng nút biểu tượng trên đầu nếu có.
fn menu_items(b: &BrowseState, menu: &Menu) -> (Option<N>, Vec<N>) {
    let item = |ic, label: &str, what| menu_item(ic, label, WHITE, None, act(what));
    let bad = |ic, label: &str, what| menu_item(ic, label, BAD, None, act(what));
    let check = |ic, label: &str, on: bool, what| menu_item(ic, label, WHITE, on.then_some("f-checkmark"), act(what));
    let properties = || item("f-info", t!("Thuộc tính", "Properties"), Do::Properties);
    let full = || {
        item(
            "f-more-horizontal",
            t!("Menu đầy đủ của Windows", "Full Windows menu"),
            Do::Native,
        )
    };
    let copy_path = || item("f-code", t!("Chép đường dẫn", "Copy path"), Do::CopyPath);
    let terminal = || {
        item(
            "f-window-console",
            t!("Mở Terminal tại đây", "Open Terminal here"),
            Do::Terminal,
        )
    };
    let new_folder = || item("f-folder", t!("Thư mục mới", "New folder"), Do::NewFolder);
    let new_file = || item("f-document", t!("Tệp văn bản mới", "New text file"), Do::NewFile);
    let mut out = Vec::new();
    match menu {
        Menu::Item if b.path == BIN => {
            out.push(item("f-arrow-swap", t!("Khôi phục", "Restore"), Do::Restore));
            out.push(bad("f-delete", t!("Xoá hẳn", "Delete permanently"), Do::Delete));
            out.push(menu_rule());
            out.push(properties());
        }
        Menu::Item => {
            let one = b.only();
            let real = !is_virtual(&b.path);
            let picked = b.entries.iter().filter(|e| b.selected.contains(&e.path));
            let (dirs, zips) = picked.fold((false, true), |(d, z), e| {
                (d || e.dir, z && FileKind::of(e) == FileKind::Archive)
            });
            out.push(item("f-open", t!("Mở", "Open"), Do::OpenSelected));
            if dirs {
                out.push(item(
                    "f-window-multiple",
                    t!("Mở trong thẻ mới", "Open in new tab"),
                    Do::OpenTabs,
                ));
            }
            if one.is_some_and(|e| !e.dir) {
                out.push(item("f-apps", t!("Mở bằng…", "Open with…"), Do::OpenWith));
            }
            if let Some(e) = one.filter(|e| e.dir) {
                out.push(terminal());
                let on = b.places.pins.iter().any(|p| p.eq_ignore_ascii_case(&e.path));
                out.push(pin_item(&e.path, on));
            }
            out.push(menu_rule());
            out.push(copy_path());
            if real {
                out.push(item(
                    "f-arrow-enter-left",
                    t!("Tạo lối tắt", "Create shortcut"),
                    Do::Link,
                ));
                out.push(item("f-archive", t!("Nén thành ZIP", "Compress to ZIP"), Do::Zip));
                if zips {
                    out.push(item("f-folder-open", t!("Giải nén", "Extract"), Do::Unzip));
                }
                out.push(bad("f-delete", t!("Xoá hẳn", "Delete permanently"), Do::Delete));
            }
            out.push(menu_rule());
            out.push(properties());
            out.push(full());
            let small = |ic, label: &str, on: bool, what| {
                row([tool(ic, label, on, what)])
                    .center()
                    .size((MENU_W - 12.0) / 5.0, 36.0)
            };
            let strip = row([
                small("f-cut", t!("Cắt", "Cut"), real, Do::Cut),
                small("f-copy", t!("Chép", "Copy"), true, Do::Copy),
                small(
                    "f-clipboard",
                    t!("Dán vào đây", "Paste here"),
                    one.map_or(b.writable(), |e| e.dir),
                    Do::PasteInto,
                ),
                small("f-edit", t!("Đổi tên", "Rename"), real, Do::RenameStart),
                small(
                    "f-delete",
                    t!("Bỏ vào Thùng rác", "Move to Recycle Bin"),
                    real,
                    Do::Trash,
                ),
            ]);
            return (Some(strip), out);
        }
        Menu::Blank => {
            if b.writable() {
                out.push(new_folder());
                out.push(new_file());
                out.push(item("f-clipboard", t!("Dán", "Paste"), Do::Paste));
                out.push(menu_rule());
            }
            if b.path == BIN {
                out.push(bad("f-broom", t!("Dọn sạch", "Empty bin"), Do::EmptyBin));
            }
            if b.can_undo() {
                out.push(item("f-history", t!("Hoàn tác", "Undo"), Do::Undo));
            }
            if b.can_redo() {
                out.push(item("f-next", t!("Làm lại", "Redo"), Do::Redo));
            }
            out.push(item("f-arrow-clockwise", t!("Đọc lại", "Refresh"), Do::Reload));
            if !is_virtual(&b.path) {
                out.push(copy_path());
                out.push(terminal());
            }
            out.push(item(
                "f-folder-open",
                t!("Mở trong File Explorer", "Open in File Explorer"),
                Do::Explorer,
            ));
            if b.path != RECENT {
                out.push(menu_rule());
                out.push(properties());
                out.push(full());
            }
        }
        Menu::New => out.extend([new_folder(), new_file()]),
        Menu::Sort => {
            for (by, ic, label) in [
                (SortBy::Name, "f-text-t", t!("Tên", "Name")),
                (SortBy::Modified, "f-calendar-ltr", t!("Ngày sửa", "Modified")),
                (SortBy::Kind, "f-document", t!("Loại", "Type")),
                (SortBy::Size, "f-ruler", t!("Cỡ", "Size")),
            ] {
                let arrow = if b.desc { "f-chevron-down" } else { "f-chevron-up" };
                let mark = (b.sort == by).then_some(arrow);
                out.push(menu_item(ic, label, WHITE, mark, act(Do::Sort(by))));
            }
        }
        Menu::Look => {
            out.extend(Look::ALL.map(|l| check(look_icon(l), l.name(), b.look == l, Do::Look(l))));
            out.push(menu_rule());
            out.push(check(
                "f-layout-column-two-split-right",
                t!("Khung xem trước", "Preview pane"),
                !b.no_pane,
                Do::Pane,
            ));
            out.push(check("f-eye", t!("Tệp ẩn", "Hidden files"), b.hidden, Do::ShowHidden));
            out.push(menu_rule());
            out.push(item(
                "f-checkmark-circle",
                t!("Chọn tất cả", "Select all"),
                Do::SelectAll,
            ));
            out.push(item("f-arrow-swap", t!("Đảo lựa chọn", "Invert selection"), Do::Invert));
        }
        Menu::Place(path) => {
            out.push(item(
                "f-window-multiple",
                t!("Mở trong thẻ mới", "Open in new tab"),
                Do::TabNew(Some(path.clone())),
            ));
            if b.places.pins.iter().any(|p| p == path) {
                out.push(pin_item(path, true));
            }
            if path == BIN {
                out.push(bad("f-broom", t!("Dọn sạch", "Empty bin"), Do::EmptyBin));
            }
        }
    }
    (None, out)
}

fn pin_item(path: &str, on: bool) -> N {
    let (ic, label) = if on {
        ("f-pin-off", t!("Bỏ ghim", "Unpin"))
    } else {
        ("f-pin", t!("Ghim vào thanh bên", "Pin to sidebar"))
    };
    menu_item(ic, label, WHITE, None, act(Do::PinPlace(path.into(), !on)))
}

fn open_menu(bg: Color, b: &BrowseState, menu: &Menu, w: f32, h: f32) -> N {
    let (strip, items) = menu_items(b, menu);
    let tall = items.len() as f32 * 30.0 + 12.0 + if strip.is_some() { 43.0 } else { 0.0 };
    let (x, y) = b.menu_at.unwrap_or((SIDE_W + PAD, body_top(b)));
    let x = x.clamp(8.0, (w - MENU_W - 12.0).max(8.0));
    let y = y.clamp(8.0, (h - tall - 12.0).max(8.0));
    let mut kids = Vec::new();
    if let Some(strip) = strip {
        kids.push(strip);
        kids.push(menu_rule());
    }
    kids.extend(items);
    let card = col(kids).pad(6.0, 6.0, 6.0, 6.0).w(Len::Px(MENU_W)).bg(bg).radius(14.0);
    let backdrop = blank(Len::Px(w), h)
        .on(Gesture::Click, act(Do::CloseMenu))
        .on(Gesture::Right, act(Do::CloseMenu));
    stack([backdrop, row([card]).pad(x, y, 0.0, 0.0)])
        .size(w, h)
        .key(Key::of("fw-menu"), Motion::Jump)
        .over()
}
