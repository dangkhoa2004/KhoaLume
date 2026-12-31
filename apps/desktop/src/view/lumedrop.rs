//! Trang LumeDrop trong bảng chính: bật nhận tệp, mã QR cho điện thoại và các tệp vừa nhận.

use khoalume_core::color::{BAD, BLACK, MUTED, OK, TILE, WHITE};
use khoalume_core::fmt;
use khoalume_core::lumedrop::{Do, Item, Step};
use khoalume_core::msg::Action;
use khoalume_core::{t, tf};
use khoalume_ui::node::{Align, Kind, Len, Node, Shape, TextStyle, col, icon, pic, row, shape, space, text};

use super::{Cx, ellipsis};

type N = Node<Action>;

const QR: f32 = 156.0;

fn act(what: Do) -> Action {
    Action::LumeDrop(what)
}

fn lines(words: impl Into<String>, size: f32, weight: u32, lines: u32) -> N {
    let style = TextStyle {
        font: Default::default(),
        size,
        weight,
        spacing: 0.0,
        line: 1.35,
        lines,
    };
    Node::new(Kind::Text(words.into(), style))
}

/// Nội dung trang, chưa gồm tiêu đề. Rộng theo khung chứa nó.
pub(super) fn body(cx: &Cx) -> N {
    let state = &cx.app.lumedrop;
    let mut kids = vec![match &state.live {
        Some((url, code)) => open(url, code),
        None => closed(cx),
    }];
    if !state.items.is_empty() {
        kids.push(
            row([
                text(t!("Vừa nhận", "Received"), 14.0, 600).color(MUTED),
                space(),
                small(t!("Mở thư mục", "Open folder"), Do::Folder),
                small(t!("Xoá danh sách", "Clear list"), Do::Clear),
            ])
            .gap(4.0)
            .align(Align::Center)
            .pad(4.0, 0.0, 0.0, 0.0)
            .h(Len::Px(30.0)),
        );
        kids.extend(state.items.iter().map(|i| received(cx, i)));
    }
    col(kids).gap(8.0)
}

fn small(label: &'static str, what: Do) -> N {
    row([text(label, 13.0, 550).color(MUTED)])
        .h(Len::Px(28.0))
        .pad(10.0, 0.0, 10.0, 0.0)
        .center()
        .radius(9.0)
        .hover(WHITE.alpha(0.10))
        .button(label, act(what))
}

fn closed(cx: &Cx) -> N {
    let state = &cx.app.lumedrop;
    let accent = cx.theme().accent;
    let device = |name| {
        row([icon(name, 26.0).color(WHITE)])
            .size(58.0, 58.0)
            .center()
            .radius(20.0)
            .bg(WHITE.alpha(0.10))
    };
    let art = row([
        device("f-phone"),
        icon("f-chevron-right", 18.0).color(accent),
        device("f-laptop"),
    ])
    .gap(12.0)
    .align(Align::Center);
    let label = if state.starting {
        t!("Đang mở", "Opening")
    } else {
        t!("Bật nhận tệp", "Start receiving")
    };
    let mut start = row([text(label, 15.0, 650).color(BLACK)])
        .h(Len::Px(42.0))
        .pad(22.0, 0.0, 22.0, 0.0)
        .center()
        .radius(15.0)
        .bg(accent);
    if state.starting {
        start = start.opacity(0.6);
    } else {
        start = start.button(label, act(Do::Start));
    }
    let mut kids = vec![
        art,
        col([
            row([text(t!("Gửi tệp từ điện thoại", "Send files from your phone"), 17.0, 650).color(WHITE)]).center(),
            row([lines(
                t!(
                    "Quét mã bằng điện thoại cùng Wi-Fi, không cần cài gì.",
                    "Scan a code on the same Wi-Fi. Nothing to install."
                ),
                13.5,
                500,
                2,
            )
            .color(MUTED)
            .max_w(330.0)])
            .center(),
        ])
        .gap(4.0),
    ];
    if let Some(why) = &state.why {
        kids.push(row([lines(why.as_str(), 13.0, 550, 2).color(BAD).max_w(330.0)]).center());
    }
    let mut buttons = vec![start];
    if state.items.is_empty() {
        buttons.push(small(t!("Mở thư mục", "Open folder"), Do::Folder).h(Len::Px(42.0)));
    }
    kids.push(row(buttons).gap(6.0).align(Align::Center));
    col(kids)
        .gap(16.0)
        .align(Align::Center)
        .pad(18.0, 26.0, 18.0, 24.0)
        .radius(22.0)
        .bg(TILE)
}

fn open(url: &str, code: &khoalume_core::data::Pic) -> N {
    let step = |n: &'static str, words: &'static str| {
        row([
            row([text(n, 12.0, 700).color(WHITE)])
                .size(22.0, 22.0)
                .center()
                .radius(11.0)
                .bg(WHITE.alpha(0.12)),
            lines(words, 13.5, 550, 2).color(WHITE).grow(),
        ])
        .gap(9.0)
        .align(Align::Center)
    };
    let stop = t!("Tắt", "Stop");
    let copy = t!("Chép địa chỉ", "Copy address");
    let chip = |label: &'static str, action: Action| {
        row([text(label, 13.0, 600).color(WHITE)])
            .h(Len::Px(32.0))
            .pad(12.0, 0.0, 12.0, 0.0)
            .center()
            .radius(11.0)
            .bg(WHITE.alpha(0.12))
            .hover(WHITE.alpha(0.20))
            .button(label, action)
    };
    let steps = col([
        step("1", t!("Dùng cùng mạng Wi-Fi", "Join the same Wi-Fi")),
        step("2", t!("Mở máy ảnh, quét mã này", "Scan with the camera")),
        step("3", t!("Chọn ảnh hoặc tệp để gửi", "Pick photos or files")),
        row([chip(copy, Action::Copy(url.into())), chip(stop, act(Do::Stop))])
            .gap(6.0)
            .pad(0.0, 4.0, 0.0, 0.0),
    ])
    .gap(9.0)
    .grow();
    col([
        row([pic(code, QR, QR).radius(16.0), steps])
            .gap(16.0)
            .align(Align::Center),
        lines(
            t!(
                "Windows hỏi về tường lửa thì chọn Cho phép. Tự tắt sau 10 phút không dùng. Chỉ bật ở mạng bạn tin, vì tệp gửi đi không mã hoá.",
                "If Windows Firewall asks, choose Allow. Stops after 10 idle minutes. Use a network you trust: files are sent unencrypted."
            ),
            12.5,
            500,
            3,
        )
        .color(MUTED),
    ])
    .gap(12.0)
    .pad(14.0, 14.0, 14.0, 13.0)
    .radius(22.0)
    .bg(TILE)
}

fn received(cx: &Cx, item: &Item) -> N {
    let share = if item.size == 0 {
        1.0
    } else {
        (item.got as f64 / item.size as f64).clamp(0.0, 1.0) as f32
    };
    let (name, tint, note) = match item.step {
        Step::Coming => (
            "f-arrow-download",
            cx.theme().accent,
            tf!("{}% của {}", "{}% of {}", (share * 100.0) as u32, fmt::bytes(item.size)),
        ),
        Step::Done => ("f-checkmark-circle", OK, fmt::bytes(item.size)),
        Step::Failed => ("f-error-circle", BAD, t!("Chưa nhận được", "Not received").into()),
    };
    let mut words = vec![
        ellipsis(super::single_line(&item.name), 14.5, 600).color(WHITE),
        ellipsis(note, 12.5, 500).color(MUTED),
    ];
    if item.step == Step::Coming {
        let bar = Shape::Bar {
            value: share,
            color: tint,
            track: WHITE.alpha(0.12),
        };
        words.push(shape(bar, Len::Fill(1.0), Len::Px(4.0)));
    }
    let line = row([icon(name, 20.0).color(tint), col(words).gap(3.0).grow()])
        .gap(12.0)
        .align(Align::Center)
        .pad(14.0, 9.0, 14.0, 9.0)
        .radius(16.0)
        .bg(TILE);
    if item.step == Step::Done {
        let label = tf!("Mở thư mục chứa {}", "Show {} in folder", item.name);
        line.hover(WHITE.alpha(0.14))
            .button(label, act(Do::Show(item.id)))
            .drag_file(item.path.clone())
    } else {
        line
    }
}
