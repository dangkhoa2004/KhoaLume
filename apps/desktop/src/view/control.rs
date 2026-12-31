//! Control Center và các trang con.

use khoalume_core::color::{BLACK, Color, MUTED, OK, TILE, WARN, WHITE};
use khoalume_core::control::Awake;
use khoalume_core::data::{
    BtDevice, DeviceKind, Display, Layout, Net, PowerMode, Secret, Wifi, WifiAbout, WifiIssue, WifiNet,
};
use khoalume_core::fmt;
use khoalume_core::msg::{Action, Card, ControlPage, Nav, Place, Set, Sys};
use khoalume_core::wifi::{Do, Joining, KeyView, band};
use khoalume_core::{t, tf};
use khoalume_ui::layout;
use khoalume_ui::node::{
    Align, Fill, Key, Kind, Len, Live, Motion, Node, Shape, TextStyle, col, icon, pic, row, shape, space, stack, text,
};

use super::{Cx, ellipsis, single_line, small_button, speaker_icon, wifi_icon};

const W: f32 = 380.0;
const PAD: f32 = 12.0;
const GAP: f32 = 10.0;
/// Hai cột của trang chính.
const HALF: f32 = 173.0;
const FULL: f32 = W - 2.0 * PAD;
/// Lề trong của một ô.
const INNER: f32 = 13.0;
const CARD_TOP: f32 = 52.0;
const EDGE: f32 = 14.0;
/// Góc của các khối trên trang chính, và khe hẹp giữa chúng.
const BLOCK: f32 = 20.0;
const SMALL_GAP: f32 = 8.0;
/// Icon nằm trên phần trắng của thanh trượt.
/// Icon on the filled part of a thick slider.
pub(crate) const ON_WHITE: Color = Color::rgb(0x3a3a3c);
const SHADE: Color = WHITE.alpha(0.15);
const HOVER: Color = WHITE.alpha(0.07);

/// Rộng 380, bo 30. Nền và góc bo đặt ở nút gốc như các thẻ khác.
pub fn control(cx: &Cx, page: ControlPage) -> Node<Action> {
    let kids = match page {
        ControlPage::Main => main(cx),
        ControlPage::Wifi => wifi(cx),
        ControlPage::Bluetooth => bluetooth(cx),
        ControlPage::Batteries => batteries_page(cx),
        ControlPage::Sound => sound(cx),
        ControlPage::Display => display(cx),
        ControlPage::Power => power_page(cx),
        ControlPage::Awake => awake(cx),
    };
    let screen = cx
        .app
        .monitors
        .get(cx.monitor)
        .map_or(1080.0, |m| m.rect.h as f32 / m.scale);
    let room = screen - CARD_TOP - EDGE - 2.0 * PAD;
    let motion = if cx.app.back {
        Motion::PageBack
    } else {
        Motion::PageForward
    };
    let mut right = PAD;
    let mut body = col(kids).key(Key::at("control", page as u8), motion);
    super::button_feedback(&mut body, Some("control-button"));
    if layout(cx.ink, &body, FULL, f32::INFINITY).rect.h > room {
        // As in the other cards: the right margin belongs to the scrolling area and holds the scrollbar.
        body = body.pad(0.0, 0.0, PAD, 0.0).max_h(room).scroll();
        right = 0.0;
    }
    col([body])
        .w(Len::Px(W))
        .pad(PAD, PAD, right, PAD)
        .fill(Fill::Down(vec![
            (0.0, cx.theme().top),
            (190.0, cx.theme().surface.bottom),
        ]))
        .radius(30.0)
}

// ---- Mảnh dùng chung ----

fn blank(w: f32, h: f32) -> Node<Action> {
    Node::new(Kind::Space).size(w, h)
}

fn go(page: ControlPage) -> Action {
    Action::Open(Place::Card(Card::Control(page)))
}

/// Tên của ô, dòng thấp hơn chữ thường để hai dòng vừa 34 px.
fn tight(s: &str) -> Node<Action> {
    Node::new(Kind::Text(
        single_line(s),
        TextStyle {
            line: 1.2,
            ..TextStyle::new(14.0, 600)
        },
    ))
}

fn tile(kids: Vec<Node<Action>>) -> Node<Action> {
    col(kids).pad(INNER, 12.0, INNER, 12.0).bg(TILE).radius(18.0)
}

/// Tiêu đề của ô. `more` là chữ bên phải và trang nó mở.
fn head(name: &str, right: Node<Action>) -> Node<Action> {
    row([text(name, 13.0, 600).color(MUTED), space(), right])
        .h(Len::Px(16.25))
        .pad(0.0, 0.0, 0.0, 0.0)
}

fn more(label: &str, page: ControlPage, max_w: f32) -> Node<Action> {
    // Vùng bấm rộng hơn chữ, nhưng chữ vẫn thẳng lề với ô.
    row([
        ellipsis(label, 13.0, 600).max_w(max_w),
        icon("f-chevron-right", 13.0).color(MUTED),
    ])
    .h(Len::Px(28.0))
    .gap(3.0)
    .pad(4.0, 0.0, 0.0, 0.0)
    .radius(9.0)
    .key(Key::at("control-more", page as u8), Motion::Slide)
    .button(label, go(page))
}

/// Nút tròn bật tắt. Màu nhấn nở ra từ giữa.
fn round(cx: &Cx, key: Key, image: &'static str, on: bool) -> Node<Action> {
    let d = if on { 34.0 } else { 0.0 };
    let glow = Node::new(Kind::Space)
        .size(d, d)
        .bg(cx.theme().accent)
        .radius(17.0)
        .key(key, Motion::Stretch);
    stack([
        blank(34.0, 34.0).bg(SHADE).radius(17.0),
        row([glow]).center().size(34.0, 34.0),
        row([icon(image, 18.0).color(if on { BLACK } else { WHITE })])
            .center()
            .size(34.0, 34.0),
    ])
    .size(34.0, 34.0)
}

fn round_button(cx: &Cx, name: &str, image: &'static str, on: bool, action: Action) -> Node<Action> {
    round(cx, Key::at("control-round", name), image, on)
        .radius(17.0)
        .hover(HOVER)
        .key(Key::at("control-press", name), Motion::Slide)
        .button(name, action)
}

fn switch(cx: &Cx, name: &str, on: bool, action: Action) -> Node<Action> {
    // Vùng bấm cao 28 px, công tắc vẽ 25 px.
    row([super::cards::switch(cx, name, on)])
        .center()
        .size(42.0, 28.0)
        .radius(14.0)
        .button(name, action)
}

struct Slider {
    name: String,
    value: u8,
    w: f32,
    slot: u64,
    make: fn(u64, f32) -> Action,
}

fn percent(v: f32) -> u8 {
    (v * 100.0).round() as u8
}

impl Slider {
    /// Thanh dày có icon. Các phần động là lớp màu trơn riêng, nên kéo không phải vẽ lại gì.
    fn thick(self, image: Node<Action>) -> Node<Action> {
        let at = 16.0 + (self.w - 32.0) * f32::from(self.value.min(100)) / 100.0;
        let part = |name: &str, w: f32, h: f32, c: Color| {
            blank(w, h)
                .bg(c)
                .color(c)
                .radius(h * 0.5)
                .key(Key::at(name, format!("{}/{}", self.name, self.slot)), Motion::Jump)
        };
        stack([
            blank(self.w, 32.0).bg(SHADE).radius(16.0),
            part("slider-fill", at + 16.0, 32.0, WHITE),
            row([part("slider-shade", 33.0, 32.0, BLACK.alpha(0.1))]).pad(at - 17.5, 0.0, 0.0, 0.0),
            row([part("slider-knob", 32.0, 32.0, WHITE)]).pad(at - 16.0, 0.0, 0.0, 0.0),
            row([row([image.color(ON_WHITE)]).center().size(18.0, 18.0)]).pad(10.0, 7.0, 0.0, 0.0),
        ])
        .size(self.w, 32.0)
        .radius(16.0)
        .hover(HOVER)
        .drag(self.slot, 16.0, self.make)
        .tip_name(self.name)
    }

    /// Cần trượt đứng, đầy dần từ dưới lên. Phần đầy cũng là lớp màu trơn riêng.
    fn tall(self, image: Node<Action>, color: Color) -> Node<Action> {
        const H: f32 = MIXER_H - FOOT_H - 8.0;
        let r = (self.w * 0.5).min(24.0);
        let fill = 2.0 * r + (H - 2.0 * r) * f32::from(self.value.min(100)) / 100.0;
        // Con số nằm ở đầu trên, phần đầy tới đó thì chữ đổi sang màu tối.
        let covered = H - fill < 22.0;
        let part = blank(self.w, fill).bg(color).color(color).radius(r).key(
            Key::at("fader-fill", format!("{}/{}", self.name, self.slot)),
            Motion::Jump,
        );
        stack([
            blank(self.w, H).bg(SHADE).radius(r),
            row([part]).pad(0.0, H - fill, 0.0, 0.0),
            row([text(self.value.to_string(), 13.0, 700).color(if covered { ON_WHITE } else { WHITE })])
                .justify(Align::Center)
                .size(self.w, H)
                .pad(0.0, 13.0, 0.0, 0.0)
                .align(Align::Start),
            row([row([image.color(ON_WHITE)]).center().size(24.0, 24.0)])
                .justify(Align::Center)
                .size(self.w, 24.0 + H - 36.0)
                .pad(0.0, H - 36.0, 0.0, 0.0),
        ])
        .size(self.w, H)
        .radius(r)
        .hover(HOVER)
        .drag_y(self.slot, r, self.make)
        .tip_name(self.name)
    }

    fn thin(self) -> Node<Action> {
        let at = 10.0 + (self.w - 20.0) * f32::from(self.value.min(100)) / 100.0;
        let part = |name: &str, w: f32, h: f32| {
            let key = Key::at(name, format!("{}/{}", self.name, self.slot));
            blank(w, h)
                .bg(WHITE)
                .color(WHITE)
                .radius(h * 0.5)
                .key(key, Motion::Jump)
        };
        stack([
            row([blank(self.w, 6.0).bg(WHITE.alpha(0.18)).radius(3.0)]).pad(0.0, 11.0, 0.0, 0.0),
            row([part("thin-fill", at, 6.0)]).pad(0.0, 11.0, 0.0, 0.0),
            row([part("thin-knob", 16.0, 16.0)]).pad(at - 8.0, 6.0, 0.0, 0.0),
        ])
        .size(self.w, 28.0)
        .radius(14.0)
        .hover(HOVER)
        .drag(self.slot, 10.0, self.make)
        .tip_name(self.name)
    }
}

trait Named {
    fn tip_name(self, name: String) -> Self;
}

impl Named for Node<Action> {
    /// Tên cho công cụ hỗ trợ, không hiện khi rê chuột.
    fn tip_name(mut self, name: String) -> Self {
        self.label = Some(name);
        self
    }
}

fn back(name: &str, right: Option<Node<Action>>) -> Node<Action> {
    let button = row([icon("f-chevron-left", 16.0)])
        .size(28.0, 28.0)
        .center()
        .radius(14.0)
        .bg(WHITE.alpha(0.12))
        .hover(WHITE.alpha(0.18))
        .button(t!("Quay lại", "Back"), Action::Back);
    let mut kids = vec![button, text(name, 16.0, 600).grow()];
    kids.extend(right);
    row(kids).gap(10.0).h(Len::Px(28.0)).pad(2.0, 0.0, 2.0, 0.0)
}

fn below(n: Node<Action>, top: f32) -> Node<Action> {
    col([n]).pad(0.0, top, 0.0, 0.0)
}

fn heading(s: &str, top: f32) -> Node<Action> {
    row([text(s, 13.0, 600).color(MUTED)]).pad(4.0, top, 4.0, 6.0)
}

fn note(s: &str) -> Node<Action> {
    row([text(s, 13.0, 500).color(MUTED)]).pad(4.0, 6.0, 4.0, 6.0)
}

/// Danh sách chỉ chọn được một dòng. Nền của dòng đang chọn trượt theo.
fn choices(cx: &Cx, key: &str, rows: Vec<(&'static str, String, bool, Action)>) -> Node<Action> {
    let picked = rows.iter().position(|r| r.2);
    let mark = picked.map(|i| {
        let back = blank(FULL, 38.0)
            .bg(TILE)
            .radius(12.0)
            .key(Key::of(key), Motion::Stretch);
        row([back]).pad(0.0, i as f32 * 38.0, 0.0, 0.0)
    });
    let accent = cx.theme().accent;
    let lines = rows.into_iter().map(|(image, name, on, action)| {
        let mut kids = vec![icon(image, 18.0).color(MUTED), ellipsis(&name, 14.0, 600).grow()];
        if on {
            kids.push(icon("f-checkmark", 18.0).color(accent));
        }
        line(kids).button(name, action)
    });
    let list = col(lines.collect::<Vec<_>>());
    stack(mark.into_iter().chain([list]).collect::<Vec<_>>()).w(Len::Px(FULL))
}

fn line(kids: Vec<Node<Action>>) -> Node<Action> {
    row(kids)
        .h(Len::Px(38.0))
        .gap(12.0)
        .pad(10.0, 0.0, 10.0, 0.0)
        .radius(12.0)
        .hover(HOVER)
}

use khoalume_core::widget::machine::{DeviceBattery, device_batteries, device_icon};

fn screen_name(monitor: usize) -> String {
    match monitor {
        0 => t!("Màn chính", "Main").into(),
        1 => t!("Màn phụ", "Second").into(),
        n => tf!("Màn {}", "Display {}", n + 1),
    }
}

// ---- Trang chính ----

fn main(cx: &Cx) -> Vec<Node<Action>> {
    let mut rows = vec![links(cx, nets(cx)), mixer(cx)];
    rows.extend(power(cx));
    rows.push(actions(cx));
    let mut out: Vec<Node<Action>> = Vec::with_capacity(rows.len());
    for (i, n) in rows.into_iter().enumerate() {
        out.push(if i == 0 { n } else { below(n, GAP) });
    }
    out
}

/// Một đường kết nối: Wi-Fi, Bluetooth, chế độ máy bay hoặc mạng dây.
struct Link {
    name: &'static str,
    sub: String,
    image: &'static str,
    on: bool,
    set: Action,
    page: Option<ControlPage>,
}

/// Một hoặc hai kết nối thì nằm ngang, ba kết nối thì đứng thành ba cột.
fn links(cx: &Cx, list: Vec<Link>) -> Node<Action> {
    let n = list.len().max(1) as f32;
    let w = (FULL - (n - 1.0) * SMALL_GAP) / n;
    let cell = if list.len() > 2 { link_tall } else { link_wide };
    row(list.into_iter().map(|l| cell(cx, l, w)).collect::<Vec<_>>()).gap(SMALL_GAP)
}

/// Phần chữ của kết nối. Có trang con thì bấm vào chữ là mở.
fn link_words(words: Node<Action>, name: &str, page: Option<ControlPage>) -> Node<Action> {
    match page {
        Some(page) => words
            .radius(10.0)
            .hover(HOVER)
            .button(tf!("Mở {name}", "Open {name}"), go(page)),
        None => words,
    }
}

fn link_wide(cx: &Cx, l: Link, w: f32) -> Node<Action> {
    let mut kids = vec![col([tight(l.name), ellipsis(&l.sub, 12.0, 500).color(MUTED)]).grow()];
    if l.page.is_some() {
        kids.push(icon("f-chevron-right", 13.0).color(MUTED));
    }
    let words = row(kids).h(Len::Px(36.0)).gap(6.0).grow();
    row([
        round_button(cx, l.name, l.image, l.on, l.set),
        link_words(words, l.name, l.page),
    ])
    .gap(11.0)
    .size(w, 58.0)
    .pad(12.0, 0.0, 10.0, 0.0)
    .bg(TILE)
    .radius(BLOCK)
}

fn link_tall(cx: &Cx, l: Link, w: f32) -> Node<Action> {
    let line = |n: Node<Action>| row([n.max_w(w - 16.0)]).justify(Align::Center);
    let words = col([line(tight(l.name)), line(ellipsis(&l.sub, 12.0, 500).color(MUTED))])
        .justify(Align::Center)
        .size(w - 12.0, 40.0);
    col([
        row([round_button(cx, l.name, l.image, l.on, l.set)]).justify(Align::Center),
        link_words(words, l.name, l.page),
    ])
    .gap(5.0)
    .size(w, 100.0)
    .pad(6.0, 12.0, 6.0, 0.0)
    .bg(TILE)
    .radius(BLOCK)
}

fn nets(cx: &Cx) -> Vec<Link> {
    let c = &cx.app.control;
    let mut nets = Vec::new();
    // Windows có thể báo kết nối trước khi đọc được công tắc Wi-Fi.
    let connected_without_radio = c.radios.wifi.is_none() && matches!(cx.app.net, Net::Wifi(_));
    if connected_without_radio {
        nets.push(Link {
            name: "Wi-Fi",
            sub: t!("Đã kết nối", "Connected").into(),
            image: wifi_icon(cx.app.net),
            on: true,
            set: go(ControlPage::Wifi),
            page: Some(ControlPage::Wifi),
        });
    } else if c.radios.wifi.is_none() && c.wifi.as_ref().is_some_and(|w| w.issue != Some(WifiIssue::NoAdapter)) {
        nets.push(Link {
            name: "Wi-Fi",
            sub: t!("Xem trạng thái", "View status").into(),
            image: "f-wifi-1",
            on: false,
            set: go(ControlPage::Wifi),
            page: Some(ControlPage::Wifi),
        });
    } else if let Some(on) = c.radios.wifi {
        let sub = match &c.wifi {
            _ if !on => t!("Đang tắt", "Off").to_string(),
            Some(w) if w.connected => w.name.clone().unwrap_or_else(|| t!("Đã kết nối", "Connected").into()),
            _ => t!("Chưa kết nối", "Offline").into(),
        };
        nets.push(Link {
            name: "Wi-Fi",
            sub,
            image: if on { "f-wifi-1" } else { "f-wifi-off" },
            on,
            set: Action::Set(Set::Wifi(!on)),
            page: Some(ControlPage::Wifi),
        });
    }
    if let Some(on) = c.radios.bluetooth {
        let used: Vec<&BtDevice> = c.devices.iter().filter(|d| d.connected).collect();
        let sub = match used.as_slice() {
            _ if !on => t!("Đang tắt", "Off").to_string(),
            [] => t!("Chưa có thiết bị", "No devices").into(),
            [one] => one.name.clone(),
            many => tf!("{} thiết bị", "{} devices", many.len()),
        };
        nets.push(Link {
            name: "Bluetooth",
            sub,
            image: "f-bluetooth",
            on,
            set: Action::Set(Set::Bluetooth(!on)),
            page: Some(ControlPage::Bluetooth),
        });
    }
    if nets.is_empty() {
        let on = !matches!(cx.app.net, Net::Offline | Net::Airplane);
        let (name, sub) = if on {
            (t!("Mạng dây", "Ethernet"), t!("Đã kết nối", "Connected"))
        } else {
            (t!("Mạng", "Network"), t!("Mất kết nối", "Disconnected"))
        };
        nets.push(Link {
            name,
            sub: sub.into(),
            image: wifi_icon(cx.app.net),
            on,
            set: Action::Sys(Sys::SettingsWifi),
            page: None,
        });
    } else if !connected_without_radio || c.radios.bluetooth.is_some() {
        let flying = !connected_without_radio && c.radios.wifi != Some(true) && c.radios.bluetooth != Some(true);
        nets.push(Link {
            name: t!("Máy bay", "Airplane"),
            sub: if flying {
                t!("Đang bật", "On").into()
            } else {
                t!("Đang tắt", "Off").into()
            },
            image: "f-airplane",
            on: flying,
            set: Action::Set(Set::Airplane(!flying)),
            page: None,
        });
    }
    nets
}

// ---- Bàn trộn: cần trượt đứng bên trái, công tắc bên phải ----

const MIXER_H: f32 = 248.0;
/// Chỗ dưới mỗi cần trượt: tên màn hình, hoặc nút micro.
const FOOT_H: f32 = 34.0;

fn mixer(cx: &Cx) -> Node<Action> {
    let displays = cx.app.control.displays.as_ref();
    let bright: Vec<(&Display, u8)> = displays
        .iter()
        .flat_map(|d| &d.list)
        .filter_map(|s| Some((s, s.brightness?)))
        .collect();
    let n = bright.len() + 1;
    // Từ năm cần trở lên thì chiếm cả hàng, công tắc xuống dưới.
    let zone = match n {
        1 => 92.0,
        2..=3 => 192.0,
        4 => 210.0,
        _ => FULL,
    };
    let gap = if n > 2 { 6.0 } else { SMALL_GAP };
    let w = (zone - gap * (n - 1) as f32) / n as f32;
    let mut faders: Vec<_> = bright
        .iter()
        .map(|(s, level)| {
            screen_fader(s, *level, w, displays.is_some_and(|d| d.list.len() == 1))
                .key(Key::at("control-bright", s.monitor), Motion::Slide)
        })
        .collect();
    faders.push(volume_fader(cx, w));
    let faders = row(faders).gap(gap).align(Align::Start);
    if zone == FULL {
        return col([faders, below(switches(cx, FULL), SMALL_GAP)]);
    }
    row([faders, switches(cx, FULL - zone - GAP)])
        .gap(GAP)
        .align(Align::Start)
}

fn screen_fader(d: &Display, level: u8, w: f32, only: bool) -> Node<Action> {
    let screen = screen_name(d.monitor);
    let sun = icon("f-weather-sunny", 20.0 * (0.78 + f32::from(level) / 360.0));
    let bar = Slider {
        name: tf!("Độ sáng {}", "{} brightness", screen),
        value: level,
        w,
        slot: d.monitor as u64,
        make: |slot, v| Action::Set(Set::Brightness(slot as usize, percent(1.0 - v))),
    }
    .tall(sun, WHITE);
    // Máy một màn hình thì không cần gọi tên màn nào.
    let screen = if only {
        t!("Độ sáng", "Brightness").into()
    } else {
        screen
    };
    let name = row([ellipsis(&screen, 12.0, 600).color(MUTED).max_w(w)])
        .size(w, FOOT_H - 4.0)
        .center()
        .radius(10.0)
        .hover(HOVER)
        .key(Key::at("control-screen", d.monitor), Motion::Slide)
        .button(screen, go(ControlPage::Display));
    col([bar, name]).gap(8.0)
}

fn volume_fader(cx: &Cx, w: f32) -> Node<Action> {
    let vol = cx.app.volume;
    let bar = Slider {
        name: t!("Âm lượng", "Volume").into(),
        value: if vol.muted { 0 } else { vol.level },
        w,
        slot: 0,
        make: |_, v| Action::Set(Set::Volume(percent(1.0 - v))),
    }
    .tall(icon(speaker_icon(vol), 20.0), cx.theme().accent)
    .wheel(Action::Scroll);
    let foot = match cx.app.control.sound.as_ref().and_then(|s| s.mic.as_ref()) {
        Some(m) => round_button(
            cx,
            t!("Micro", "Mic"),
            if m.muted { "f-mic-off" } else { "f-mic" },
            !m.muted,
            Action::Set(Set::MicMute(!m.muted)),
        ),
        None => ellipsis(t!("Âm lượng", "Volume"), 12.0, 600).color(MUTED).max_w(w),
    };
    col([bar, row([foot]).center().size(w, FOOT_H)]).gap(8.0)
}

fn switches(cx: &Cx, w: f32) -> Node<Action> {
    let c = &cx.app.control;
    let (on, sub) = awake_state(cx);
    let next = if on {
        Awake::Off
    } else if cx.app.agents_busy() {
        Awake::Agents
    } else {
        Awake::Always
    };
    let label = col([
        tight(t!("Giữ máy thức", "Stay awake")),
        ellipsis(sub, 12.0, 500).color(MUTED),
    ])
    .justify(Align::Center)
    .h(Len::Px(38.0))
    .radius(10.0)
    .hover(HOVER)
    .grow()
    .button(
        t!("Chọn cách giữ máy thức", "Choose how to stay awake"),
        go(ControlPage::Awake),
    );
    let link_h = 46.0;
    // Không đọc được màn hình thì ô trên cùng cao lên cho kín cột.
    let spare = if c.displays.is_some() { 0.0 } else { link_h + SMALL_GAP };
    let keep = row([
        round_button(
            cx,
            t!("Giữ máy thức", "Stay awake"),
            "f-drink-coffee",
            on,
            Action::Awake(next),
        ),
        label,
    ])
    .size(w, 58.0 + spare)
    .gap(8.0)
    .pad(10.0, 0.0, 6.0, 0.0)
    .bg(TILE)
    .radius(BLOCK);

    let half = (w - SMALL_GAP) * 0.5;
    let square = |name: &str, image, on: Option<bool>, set: fn(bool) -> Set| {
        let is_on = on == Some(true);
        let h = MIXER_H - 58.0 - 2.0 * link_h - 3.0 * SMALL_GAP;
        let (gw, gh) = if is_on { (half, h) } else { (0.0, 0.0) };
        // Bật thì màu nhấn nở ra kín cả ô.
        let glow = blank(gw, gh)
            .bg(cx.theme().accent)
            .radius(BLOCK)
            .key(Key::at("control-square-glow", name), Motion::Stretch);
        let ink = if is_on { BLACK } else { WHITE };
        stack([
            row([glow]).center().size(half, h),
            col([
                row([icon(image, 21.0).color(ink)]).justify(Align::Center),
                row([text(name, 12.0, 600).color(ink)]).justify(Align::Center),
            ])
            .size(half, h)
            .gap(7.0)
            .justify(Align::Center),
        ])
        .size(half, h)
        .bg(TILE)
        .hover(HOVER)
        .radius(BLOCK)
        .key(Key::at("control-square", name), Motion::Slide)
        .button(name, Action::Set(set(!is_on)))
    };
    let pair = row([
        square(t!("Yên lặng", "Quiet"), "f-alert-off", c.power.quiet, Set::Quiet),
        square(
            t!("Ánh đêm", "Night light"),
            "f-weather-moon",
            c.power.night,
            Set::Night,
        ),
    ])
    .gap(SMALL_GAP);

    let link = |image, name: &str, value: &str, page: ControlPage| {
        row([
            icon(image, 17.0).color(MUTED),
            col([ellipsis(name, 11.0, 500).color(MUTED), ellipsis(value, 13.0, 600)]).grow(),
            icon("f-chevron-right", 12.0).color(MUTED),
        ])
        .gap(9.0)
        .size(w, link_h)
        .pad(12.0, 0.0, 9.0, 0.0)
        .bg(TILE)
        .hover(HOVER)
        .radius(16.0)
        .key(Key::at("control-more", page as u8), Motion::Slide)
        .button(tf!("Mở {name}", "Open {name}"), go(page))
    };
    let mut kids = vec![keep, pair];
    if let Some(d) = &c.displays {
        let value = d
            .layout
            .map_or(t!("Chi tiết", "Details"), |l| layout_name(l, d.laptop).1);
        kids.push(link(
            "f-desktop",
            t!("Màn hình", "Display"),
            value,
            ControlPage::Display,
        ));
    }
    let output = c
        .sound
        .as_ref()
        .and_then(|s| s.outputs.iter().find(|o| o.active))
        .map_or(t!("Chi tiết", "Details"), |o| &o.name);
    kids.push(link("f-speaker-2", t!("Âm thanh", "Sound"), output, ControlPage::Sound));
    col(kids).gap(SMALL_GAP).w(Len::Px(w))
}

fn awake_state(cx: &Cx) -> (bool, String) {
    match cx.app.control.awake {
        Awake::Off => (false, t!("Đang tắt", "Off").into()),
        Awake::Agents => (true, t!("Tới khi agent xong", "Until agent finishes").into()),
        Awake::Until(at) => (true, tf!("Tới {}", "Until {}", fmt::reset(&cx.app.clock, at))),
        Awake::Always => (true, t!("Tới khi tắt", "Until disabled").into()),
    }
}

fn layout_name(l: Layout, laptop: bool) -> (&'static str, &'static str) {
    match l {
        Layout::Internal if laptop => ("f-laptop", t!("Chỉ laptop", "Laptop only")),
        Layout::Internal => ("f-desktop", t!("Chỉ màn chính", "Main only")),
        Layout::Clone => ("f-copy", t!("Nhân đôi", "Duplicate")),
        Layout::Extend => ("f-desktop-arrow-right", t!("Mở rộng", "Extend")),
        Layout::External if laptop => ("f-desktop", t!("Chỉ màn rời", "External only")),
        Layout::External => ("f-desktop", t!("Chỉ màn phụ", "Second only")),
    }
}

fn brightness(d: &Display, level: u8, w: f32) -> Node<Action> {
    let sun = icon("f-weather-sunny", 18.0 * (0.78 + f32::from(level) / 360.0));
    Slider {
        name: tf!("Độ sáng {}", "{} brightness", screen_name(d.monitor)),
        value: level,
        w,
        slot: d.monitor as u64,
        make: |slot, v| Action::Set(Set::Brightness(slot as usize, percent(v))),
    }
    .thick(sun)
}

fn main_volume(cx: &Cx, w: f32) -> Node<Action> {
    let vol = cx.app.volume;
    Slider {
        name: t!("Âm lượng", "Volume").into(),
        value: if vol.muted { 0 } else { vol.level },
        w,
        slot: 0,
        make: |_, v| Action::Set(Set::Volume(percent(v))),
    }
    .thick(icon(speaker_icon(vol), 18.0))
    .wheel(Action::Scroll)
}

fn batteries(cx: &Cx) -> Vec<DeviceBattery> {
    let mut list = device_batteries(cx.app);
    if let Some(b) = cx.app.battery {
        list.insert(
            0,
            DeviceBattery {
                id: "system".into(),
                name: t!("Máy tính", "Computer").into(),
                kind: DeviceKind::Laptop,
                percent: Some(b.percent),
                level: None,
                charging: b.charging,
            },
        );
    }
    list
}

fn battery_status(d: &DeviceBattery) -> String {
    match (d.percent, d.level) {
        (Some(p), _) if d.charging => tf!("Đang sạc · {p}%", "Charging · {p}%"),
        (Some(p @ 0..20), _) => tf!("Sắp hết · {p}%", "Low · {p}%"),
        (Some(p), _) => format!("{p}%"),
        (None, Some(lvl)) if d.charging => tf!("Đang sạc · {}", "Charging · {}", lvl.label()),
        (None, Some(lvl)) => lvl.label().into(),
        (None, None) => t!("Không báo pin", "No battery data").into(),
    }
}

fn batteries_page(cx: &Cx) -> Vec<Node<Action>> {
    let mut out = vec![back(t!("Pin", "Batteries"), None)];
    let list = batteries(cx);
    if list.is_empty() {
        out.push(note(t!("Chưa có thiết bị", "No devices")));
    }
    for d in list {
        let color = if !d.charging && d.is_low() { WARN } else { MUTED };
        out.push(
            row([
                icon(device_icon(d.kind), 20.0),
                ellipsis(&d.name, 14.0, 600).grow().tip(&d.name),
                row(d
                    .charging
                    .then(|| icon("f-flash", 14.0).color(OK))
                    .into_iter()
                    .chain([text(battery_status(&d), 13.0, 600).color(color)])
                    .collect::<Vec<_>>())
                .gap(5.0),
            ])
            .gap(10.0)
            .h(Len::Px(46.0))
            .key(Key::at("battery-line", &d.id), Motion::Slide),
        );
    }
    out
}

fn power(cx: &Cx) -> Option<Node<Action>> {
    let c = &cx.app.control;
    let mode = c.power.mode;
    let batteries = batteries(cx);
    let mut known: Vec<_> = batteries.iter().filter(|d| d.has_reading()).collect();
    let w = if mode.is_some() && !known.is_empty() {
        HALF
    } else {
        FULL
    };

    let mode = mode.map(|now| {
        let all = [
            (PowerMode::Saver, "f-leaf-one", t!("Tiết kiệm", "Saver")),
            (PowerMode::Balanced, "f-scales", t!("Cân bằng", "Balanced")),
            (PowerMode::Performance, "f-rocket", t!("Hiệu suất", "Performance")),
        ];
        let picked = all.iter().position(|m| m.0 == now).unwrap_or(1);
        let right = more(all[picked].2, ControlPage::Power, 76.0);
        if w == FULL {
            return power_line(
                all.map(|(m, image, name)| (image, name, Action::Set(Set::Mode(m)))),
                picked,
            );
        }
        let options = all.map(|(m, image, name)| (Some(image), name.to_string(), Action::Set(Set::Mode(m))));
        let body = segments("control-mode", w - 2.0 * INNER, 46.0, picked, options.into());
        tile(vec![head(t!("Nguồn điện", "Power"), right), below(body, 9.0)]).size(w, 99.25)
    });
    let battery = (!known.is_empty()).then(|| {
        let title = if cx.app.battery.is_some() {
            t!("Pin", "Battery")
        } else {
            t!("Pin thiết bị", "Devices")
        };
        let limit = if w == HALF { 3 } else { 6 };
        // Không đủ chỗ thì thiết bị sắp hết pin đứng trước, chỉ sau pin của máy.
        if known.len() > limit {
            known.sort_by_key(|d| (d.id != "system", d.charging || !d.is_low()));
        }
        let left = batteries.len().saturating_sub(limit.min(known.len()));
        let right = match (left, cx.app.battery, c.power.left) {
            (1.., _, _) => format!("+{left}"),
            (_, Some(b), _) if b.charging => t!("Đang sạc", "Charging").into(),
            (_, Some(_), Some(minutes)) => fmt::until(0, i64::from(minutes) * 60),
            _ => String::new(),
        };
        let rings = known
            .iter()
            .take(limit)
            .map(|d| battery_ring(cx, d))
            .collect::<Vec<_>>();
        let align = if rings.len() < 3 { Align::Start } else { Align::Between };
        tile(vec![
            head(
                title,
                row([
                    text(right, 13.0, 600).color(MUTED),
                    icon("f-chevron-right", 13.0).color(MUTED),
                ]),
            ),
            row(rings).gap(12.0).justify(align).pad(0.0, 6.0, 0.0, 0.0),
        ])
        .size(w, 99.25)
        .hover(WHITE.alpha(0.12))
        .button(t!("Xem tất cả pin", "View all batteries"), go(ControlPage::Batteries))
    });
    let missing = (known.is_empty() && !batteries.is_empty()).then(|| {
        let n = batteries.len();
        let label = if n == 1 {
            t!("1 thiết bị không báo pin", "1 device without battery data").to_string()
        } else {
            tf!("{n} thiết bị không báo pin", "{n} devices without battery data")
        };
        small_button(label, go(ControlPage::Batteries))
    });
    let both: Vec<_> = mode.into_iter().chain(battery).collect();
    match (both.is_empty(), missing) {
        (true, button) => button,
        (false, Some(button)) => Some(col([row(both).gap(GAP), button]).gap(6.0)),
        (false, None) => Some(row(both).gap(GAP)),
    }
}

/// Cả hàng cho nguồn điện: chế độ đang chọn mở rộng ra và hiện tên, hai chế độ kia thu thành biểu tượng.
fn power_line(all: [(&'static str, &'static str, Action); 3], picked: usize) -> Node<Action> {
    const SMALL: f32 = 44.0;
    const H: f32 = 36.0;
    let title = t!("Nguồn điện", "Power");
    let w = FULL - 126.0;
    let wide = w - 8.0 - 2.0 * SMALL - 4.0;
    let mark = blank(wide, H)
        .bg(WHITE.alpha(0.2))
        .radius(H * 0.5)
        .key(Key::of("control-mode"), Motion::Stretch);
    let cells = all.into_iter().enumerate().map(|(i, (image, name, action))| {
        let on = i == picked;
        let mut kids = vec![icon(image, 18.0).color(if on { WHITE } else { MUTED })];
        if on {
            kids.push(ellipsis(name, 13.0, 600));
        }
        row(kids)
            .gap(7.0)
            .center()
            .size(if on { wide } else { SMALL }, H)
            .radius(H * 0.5)
            .hover(HOVER)
            .key(Key::at("control-mode", i), Motion::Slide)
            .button(name, action)
    });
    let modes = stack([
        row([mark]).pad(4.0 + picked as f32 * (SMALL + 2.0), 4.0, 0.0, 0.0),
        row(cells.collect::<Vec<_>>()).gap(2.0).pad(4.0, 4.0, 4.0, 4.0),
    ])
    .size(w, H + 8.0)
    .bg(BLACK.alpha(0.28))
    .radius(H * 0.5 + 4.0);
    row([
        row([text(title, 13.0, 600), icon("f-chevron-right", 12.0).color(MUTED)])
            .gap(4.0)
            .size(108.0, 36.0)
            .center()
            .radius(12.0)
            .hover(HOVER)
            .key(Key::at("control-more", ControlPage::Power as u8), Motion::Slide)
            .button(tf!("Mở {title}", "Open {title}"), go(ControlPage::Power)),
        modes,
    ])
    .gap(4.0)
    .size(FULL, 58.0)
    .pad(7.0, 0.0, 7.0, 0.0)
    .bg(TILE)
    .radius(29.0)
}

fn battery_ring(cx: &Cx, d: &DeviceBattery) -> Node<Action> {
    let image = device_icon(d.kind);
    let color = if d.is_low() && !d.charging {
        WARN
    } else {
        cx.theme().accent
    };
    let (value, label) = match (d.percent, d.level) {
        (Some(v), _) => (f32::from(v.min(100)) / 100.0, format!("{v}%")),
        (None, Some(lvl)) => (lvl.fill(), lvl.short_label().into()),
        (None, None) => (0.0, String::new()),
    };
    let ring = shape(
        Shape::Ring {
            radius: 17.5,
            width: 3.5,
            value,
            color,
            track: WHITE.alpha(0.16),
        },
        Len::Px(40.0),
        Len::Px(40.0),
    )
    .key(Key::at("control-battery", &d.id), Motion::Value);
    col([
        stack([ring, row([icon(image, 16.0)]).center().size(40.0, 40.0)]).size(40.0, 40.0),
        row(d
            .charging
            .then(|| icon("f-flash", 11.0).color(OK))
            .into_iter()
            .chain([text(label, 12.0, 600)])
            .collect::<Vec<_>>())
        .gap(1.0)
        .justify(Align::Center)
        .pad(0.0, 1.0, 0.0, 0.0),
    ])
    .w(Len::Px(40.0))
    .tip(format!("{} · {}", d.name, battery_status(d)))
}

/// Nhiều nút hơn thì xuống hàng.
const PER_ROW: usize = 4;

/// Các nút cạnh nhau, chỉ chọn một. Nút không có icon thì hiện tên.
fn segments(
    key: &str,
    w: f32,
    h: f32,
    picked: usize,
    all: Vec<(Option<&'static str>, String, Action)>,
) -> Node<Action> {
    let rows = all.len().div_ceil(PER_ROW) as f32;
    let n = all.len().min(PER_ROW) as f32;
    let cell = (w - 4.0 - 2.0 * (n - 1.0)) / n;
    let mark = blank(cell, h)
        .bg(WHITE.alpha(0.2))
        .radius(10.0)
        .key(Key::of(key), Motion::Stretch);
    let buttons = all.into_iter().enumerate().map(|(i, (image, name, action))| {
        let color = if i == picked { WHITE } else { MUTED };
        let inside = match image {
            Some(image) => icon(image, 18.0),
            None => text(&name, 13.0, 600),
        };
        row([inside.color(color)])
            .center()
            .size(cell, h)
            .radius(10.0)
            .hover(HOVER)
            .key(Key::at(key, i), Motion::Slide)
            .button(name, action)
    });
    let at = |i: usize, size: f32| 2.0 + i as f32 * (size + 2.0);
    let buttons = buttons.collect::<Vec<_>>();
    stack([
        row([mark]).pad(at(picked % PER_ROW, cell), at(picked / PER_ROW, h), 0.0, 0.0),
        col(buttons
            .chunks(PER_ROW)
            .map(|line| row(line.to_vec()).gap(2.0))
            .collect::<Vec<_>>())
        .gap(2.0)
        .pad(2.0, 2.0, 2.0, 2.0),
    ])
    .size(w, rows * (h + 2.0) + 2.0)
    .bg(BLACK.alpha(0.28))
    .radius(12.0)
}

fn actions(cx: &Cx) -> Node<Action> {
    let sure = cx.app.control.confirm == Some(Sys::ShutDown);
    let all = [
        ("f-screenshot", t!("Chụp", "Capture"), Sys::Screenshot),
        ("f-clipboard", t!("Kho tạm", "Clipboard"), Sys::Clipboard),
        ("f-settings", t!("Cài đặt", "Settings"), Sys::Settings),
        ("f-lock-closed", t!("Khóa", "Lock"), Sys::Lock),
        ("f-sleep", t!("Ngủ", "Sleep"), Sys::Sleep),
        (
            "f-power",
            if sure {
                t!("Tắt máy?", "Shut down?")
            } else {
                t!("Tắt máy", "Shut down")
            },
            Sys::ShutDown,
        ),
    ];
    let w = (FULL - 12.0) / 6.0;
    let cells = all.map(|(image, name, what)| {
        let warn = sure && what == Sys::ShutDown;
        let tint = if warn { WARN } else { WHITE };
        col([
            row([row([icon(image, 19.0).color(tint)])
                .center()
                .size(40.0, 40.0)
                .bg(tint.alpha(if warn { 0.2 } else { 0.1 }))
                .radius(20.0)])
            .justify(Align::Center),
            row([text(name, if warn { 10.5 } else { 11.5 }, 600).color(if warn { WARN } else { MUTED })])
                .justify(Align::Center),
        ])
        .size(w, 66.0)
        .gap(4.0)
        .pad(0.0, 4.0, 0.0, 0.0)
        .radius(18.0)
        .hover(TILE)
        .key(Key::at("control-action", image), Motion::Slide)
        .button(name, Action::Sys(what))
    });
    row(Vec::from(cells))
        .size(FULL, 74.0)
        .pad(6.0, 4.0, 6.0, 4.0)
        .bg(BLACK.alpha(0.24))
        .radius(24.0)
}

// ---- Trang Wi-Fi ----

/// Một dòng thiết bị hoặc mạng: icon tròn, tên, dòng phụ, nút.
fn entry(cx: &Cx, image: &'static str, on: bool, name: &str, sub: Node<Action>, button: Node<Action>) -> Node<Action> {
    row([
        round(cx, Key::at("control-entry", name), image, on),
        col([ellipsis(name, 14.0, 600).h(Len::Px(17.5)), sub]).grow(),
        button,
    ])
    .gap(11.0)
}

fn field(name: &str, value: &str, extra: Option<Node<Action>>) -> Node<Action> {
    let mut kids = vec![text(name, 14.0, 500).color(MUTED), space(), text(value, 14.0, 600)];
    kids.extend(extra);
    row(kids).h(Len::Px(32.0)).gap(10.0)
}

fn rate(bytes: u64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 0.1 {
        format!("{mb:.1} MB/s").replace('.', t!(",", "."))
    } else {
        format!("{} KB/s", bytes / 1_024)
    }
}

fn wifi(cx: &Cx) -> Vec<Node<Action>> {
    let c = &cx.app.control;
    let on = c.radios.wifi == Some(true);
    let issue = c.wifi.as_ref().and_then(|w| w.issue);
    let toggle = c
        .radios
        .wifi
        .filter(|_| !matches!(issue, Some(WifiIssue::Service | WifiIssue::NoAdapter)))
        .map(|_| switch(cx, t!("Bật Wi-Fi", "Turn on Wi-Fi"), on, Action::Set(Set::Wifi(!on))));
    let tools = toggle.map(|switch| {
        row([
            super::icon_button(
                "f-settings",
                14.,
                t!("Thêm hoặc quên mạng Wi-Fi", "Add or forget Wi-Fi networks"),
                Action::Sys(Sys::SettingsKnownNetworks),
            ),
            switch,
        ])
        .gap(8.)
    });
    let mut out = vec![back("Wi-Fi", tools)];
    if c.radios.wifi == Some(false) && issue.is_none() {
        out.push(below(note(t!("Wi-Fi đang tắt", "Wi-Fi is off")), 8.0));
        return out;
    }
    let joined = c.wifi.as_ref().filter(|w| w.connected);
    if let Some(w) = joined {
        out.push(below(tile(connected(cx, w)), 14.0));
    }
    if let Some(issue) = issue {
        let (reason, label, target) = match issue {
            WifiIssue::Location => (
                t!(
                    "Cần quyền Vị trí để xem mạng Wi-Fi xung quanh.",
                    "Allow location access to see nearby Wi-Fi networks."
                ),
                t!("Mở cài đặt Vị trí", "Open location settings"),
                Sys::SettingsLocation,
            ),
            WifiIssue::Service => (
                t!("Dịch vụ WLAN AutoConfig chưa chạy.", "WLAN AutoConfig is not running."),
                t!("Cài đặt Wi-Fi", "Wi-Fi settings"),
                Sys::SettingsWifi,
            ),
            WifiIssue::NoAdapter => (
                t!("Không tìm thấy bộ điều hợp Wi-Fi.", "No Wi-Fi adapter found."),
                t!("Cài đặt Wi-Fi", "Wi-Fi settings"),
                Sys::SettingsWifi,
            ),
            WifiIssue::Unavailable => (
                t!(
                    "Windows không thể đọc trạng thái Wi-Fi.",
                    "Windows could not read Wi-Fi status."
                ),
                t!("Cài đặt Wi-Fi", "Wi-Fi settings"),
                Sys::SettingsWifi,
            ),
        };
        out.push(below(note(reason), 10.0));
        out.push(row([small_button(label, Action::Sys(target))]).pad(4., 4., 4., 4.));
        if c.wifi.as_ref().is_none_or(|w| w.others.is_empty()) {
            return out;
        }
    }
    let others = c.wifi.as_ref().map_or(&[][..], |w| &w.others);
    out.push(heading(
        if joined.is_some() {
            t!("Mạng khác", "Other networks")
        } else {
            t!("Mạng quanh đây", "Nearby networks")
        },
        if joined.is_some() { 15.0 } else { 14.0 },
    ));
    if others.is_empty() {
        out.push(note(t!("Chưa thấy mạng nào", "No networks found")));
    }
    out.extend(others.iter().map(|n| network(cx, n)));
    out
}

fn connected(cx: &Cx, w: &Wifi) -> Vec<Node<Action>> {
    let ui = &cx.app.control.wifi_ui;
    let sub = match w.locked {
        Some(true) => t!("Đã kết nối, có mật khẩu", "Connected, secured"),
        Some(false) => t!("Đã kết nối, mạng mở", "Connected, open"),
        None => t!("Đã kết nối", "Connected"),
    };
    let name = w.name.as_deref().unwrap_or("Wi-Fi");
    let sub = text(sub, 13.0, 500).color(MUTED);
    let mut kids = vec![
        entry(
            cx,
            "f-wifi-1",
            true,
            name,
            sub,
            small_button(t!("Ngắt", "Disconnect"), Action::Set(Set::WifiLeave)),
        )
        .h(Len::Px(41.0))
        .align(Align::Start),
    ];
    if w.about.as_ref().is_some_and(|a| a.saved) {
        let (value, eye) = match &ui.key {
            KeyView::Shown(key) => (key.0.as_str(), ("f-eye-off", t!("Che mật khẩu", "Hide password"))),
            KeyView::Denied => (
                t!("Windows không cho xem", "Blocked by Windows"),
                ("f-eye", t!("Hiện mật khẩu", "Show password")),
            ),
            KeyView::Hidden | KeyView::Reading(_) => ("••••••••", ("f-eye", t!("Hiện mật khẩu", "Show password"))),
        };
        kids.push(
            row([
                text(t!("Mật khẩu", "Password"), 14.0, 500).color(MUTED),
                row([ellipsis(value, 14.0, 600)]).justify(Align::End).grow(),
                super::icon_button(eye.0, 16.0, eye.1, Action::Wifi(Do::ShowKey)),
                super::icon_button(
                    "f-copy",
                    16.0,
                    t!("Chép mật khẩu", "Copy password"),
                    Action::Wifi(Do::CopyKey),
                ),
            ])
            .h(Len::Px(32.0))
            .gap(10.0),
        );
    }
    if let Some(ip) = &w.ip {
        let copy = super::icon_button(
            "f-copy",
            16.0,
            t!("Chép địa chỉ IP", "Copy IP address"),
            Action::Wifi(Do::Copy(t!("địa chỉ IP", "IP address"), ip.clone())),
        );
        kids.push(field(t!("Địa chỉ IP", "IP address"), ip, Some(copy)));
    }
    kids.push(field(t!("Tải xuống", "Download"), &rate(w.down), None));
    kids.push(field(t!("Tải lên", "Upload"), &rate(w.up), None));
    if let Some(a) = &w.about {
        let chevron = icon(if ui.more { "f-chevron-up" } else { "f-chevron-down" }, 14.0).color(MUTED);
        kids.push(
            row([
                text(t!("Thông tin chi tiết", "Details"), 14.0, 500).color(MUTED),
                space(),
                chevron,
            ])
            .h(Len::Px(32.0))
            .button(t!("Thông tin chi tiết", "Details"), Action::Wifi(Do::More)),
        );
        if ui.more {
            kids.extend(details(a));
        }
    }
    kids
}

fn details(a: &WifiAbout) -> Vec<Node<Action>> {
    let mut signal = if a.bssid.is_empty() {
        String::new()
    } else {
        format!("{}%", a.quality)
    };
    if let Some(dbm) = a.dbm {
        signal += &format!(", {dbm} dBm");
    }
    let mut out: Vec<_> = [
        (t!("Bảo mật", "Security"), a.security.to_string()),
        (t!("Chuẩn", "Protocol"), a.standard.to_string()),
        (
            t!("Băng tần", "Band"),
            a.mhz.and_then(band).map_or(String::new(), |(name, channel)| {
                tf!("{name}, kênh {channel}", "{name}, channel {channel}")
            }),
        ),
        (t!("Tín hiệu", "Signal"), signal),
        (
            t!("Tốc độ nhận", "Receive speed"),
            if a.rx > 0 {
                format!("{} Mb/s", a.rx)
            } else {
                String::new()
            },
        ),
        (
            t!("Tốc độ gửi", "Send speed"),
            if a.tx > 0 {
                format!("{} Mb/s", a.tx)
            } else {
                String::new()
            },
        ),
        (t!("Mặt nạ mạng", "Subnet mask"), a.prefix.map_or(String::new(), mask)),
    ]
    .into_iter()
    .filter(|(_, value)| !value.is_empty())
    .map(|(name, value)| field(name, &value, None))
    .collect();
    let gateway = a.gateway.clone().unwrap_or_default();
    let ipv6 = a.ipv6.clone().unwrap_or_default();
    out.extend(
        [
            (t!("Cổng mạng", "Gateway"), t!("cổng mạng", "gateway"), gateway),
            ("DNS", "DNS", a.dns.join(", ")),
            (
                t!("MAC máy này", "Local MAC"),
                t!("MAC máy này", "Local MAC"),
                a.mac.clone(),
            ),
            (
                t!("MAC bộ phát", "Router MAC"),
                t!("MAC bộ phát", "Router MAC"),
                a.bssid.clone(),
            ),
            ("IPv6", t!("địa chỉ IPv6", "IPv6 address"), ipv6),
        ]
        .into_iter()
        .filter(|(.., value)| !value.is_empty())
        .map(|(name, said, value)| address(name, said, value)),
    );
    out
}

fn mask(prefix: u8) -> String {
    let bits = u32::MAX.checked_shl(32 - u32::from(prefix.min(32))).unwrap_or(0);
    std::net::Ipv4Addr::from(bits).to_string()
}

/// Địa chỉ dài, bấm cả dòng để chép. Không vừa thì xuống dòng chứ không cắt.
fn address(name: &'static str, said: &'static str, value: String) -> Node<Action> {
    let label = text(name, 14.0, 500).color(MUTED);
    let copy = icon("f-copy", 14.0).color(MUTED);
    let line = if value.chars().count() > 24 {
        let words = col([
            label,
            Node::new(Kind::Text(
                value.clone(),
                TextStyle {
                    lines: 3,
                    ..TextStyle::new(13.0, 600)
                },
            )),
        ])
        .gap(2.0)
        .grow();
        row([words, copy]).pad(0.0, 5.0, 0.0, 5.0)
    } else {
        row([label, space(), text(value.clone(), 14.0, 600), copy]).h(Len::Px(32.0))
    };
    line.gap(10.0)
        .radius(9.0)
        .hover(HOVER)
        .button(tf!("Chép {said}", "Copy {said}"), Action::Wifi(Do::Copy(said, value)))
}

fn network(cx: &Cx, n: &WifiNet) -> Node<Action> {
    let joining = cx.app.control.wifi_ui.joining.as_ref().filter(|j| j.name == n.name);
    let mut kids = vec![
        icon(wifi_icon(Net::Wifi(n.bars)), 18.0).color(MUTED),
        ellipsis(&n.name, 14.0, 600).grow(),
    ];
    if joining.is_some_and(|j| j.busy) {
        kids.push(text(t!("Đang nối…", "Connecting…"), 13.0, 500).color(MUTED));
    }
    if n.locked {
        kids.push(icon("f-lock-closed", 14.0).color(MUTED));
    }
    let head = line(kids).button(tf!("Nối {}", "Join {}", n.name), Action::Wifi(Do::Pick(n.name.clone())));
    let Some(j) = joining else { return head };
    let mut kids = vec![head];
    if j.ask {
        kids.push(password(cx, j));
    }
    if let Some(error) = j.error {
        kids.push(row([text(error, 13.0, 500).color(WARN)]).pad(12.0, 0.0, 12.0, 10.0));
    }
    col(kids).bg(TILE).radius(12.0)
}

/// Ô mật khẩu, nút mắt để xem chữ đang gõ, và nút Nối.
fn password(cx: &Cx, j: &Joining) -> Node<Action> {
    let field = Node::new(Kind::Input {
        hint: t!("Mật khẩu Wi-Fi", "Wi-Fi password").into(),
        style: TextStyle::new(14.0, 500),
        make: |t| Action::Wifi(Do::Typed(Secret(t))),
        live: Some(Live {
            value: j.key.0.clone(),
            turn: 0,
            typed: |t| Action::Wifi(Do::Typed(Secret(t))),
            nav: |n| matches!(n, Nav::Enter { .. }).then_some(Action::Wifi(Do::Join)),
        }),
        secret: !j.shown,
    })
    .grow()
    .key(Key::at("wifi-password", &j.name), Motion::Slide);
    let (image, name) = if j.shown {
        ("f-eye-off", t!("Che mật khẩu", "Hide password"))
    } else {
        ("f-eye", t!("Hiện mật khẩu", "Show password"))
    };
    let eye = row([icon(image, 16.0).color(MUTED)])
        .size(28.0, 28.0)
        .center()
        .radius(8.0)
        .hover(WHITE.alpha(0.1))
        .button(name, Action::Wifi(Do::Reveal));
    let field = row([field, eye])
        .h(Len::Px(34.0))
        .pad(11.0, 0.0, 3.0, 0.0)
        .bg(BLACK.alpha(0.35))
        .radius(10.0)
        .grow();
    let join = row([text(t!("Nối", "Join"), 13.0, 600).color(BLACK)])
        .h(Len::Px(34.0))
        .pad(15.0, 0.0, 15.0, 0.0)
        .center()
        .bg(cx.theme().accent)
        .hover(WHITE.alpha(0.15))
        .radius(10.0)
        .opacity(if j.busy { 0.5 } else { 1.0 })
        .button(t!("Nối mạng này", "Join network"), Action::Wifi(Do::Join));
    row([field, join]).gap(8.0).pad(10.0, 0.0, 10.0, 10.0)
}

// ---- Trang Bluetooth ----

use khoalume_core::bluetooth::{Do as Bt, Failure, Pending, Prompt, Step};

fn bluetooth(cx: &Cx) -> Vec<Node<Action>> {
    let c = &cx.app.control;
    let ui = &c.bt;
    let on = c.radios.bluetooth == Some(true);
    let mut out = vec![back(
        "Bluetooth",
        Some(switch(
            cx,
            t!("Bật Bluetooth", "Turn on Bluetooth"),
            on,
            Action::Set(Set::Bluetooth(!on)),
        )),
    )];
    if !on {
        out.push(below(note(t!("Bluetooth đang tắt", "Bluetooth is off")), 8.0));
    } else if let Some(pending) = &ui.pending {
        out.push(below(pairing(pending, ui.serial), 12.0));
    } else {
        if let Some(error) = ui.error {
            let message = match error {
                Failure::Timeout => t!("Đã hết giờ. Hãy thử ghép lại.", "Timed out. Try pairing again."),
                Failure::Rejected => t!(
                    "Ghép không thành công. Kiểm tra mã và thử lại.",
                    "Pairing failed. Check the code and try again."
                ),
                Failure::Forget => t!(
                    "Chưa quên được thiết bị. Hãy thử lại.",
                    "Could not forget this device. Try again."
                ),
                Failure::Audio => t!(
                    "Không đổi được kết nối. Thử trong Cài đặt.",
                    "Could not change connection. Try Settings."
                ),
            };
            out.push(below(text(message, 13.0, 500).color(WARN), 12.0));
        }
        out.push(heading(t!("Của bạn", "Your devices"), 14.0));
        if c.devices.is_empty() {
            out.push(note(t!("Chưa ghép đôi thiết bị nào", "No paired devices")));
        }
        for d in &c.devices {
            let audio = matches!(d.kind, DeviceKind::Headphones | DeviceKind::Speaker);
            let mut buttons = vec![];
            if audio {
                let label = if d.connected {
                    t!("Ngắt", "Disconnect")
                } else {
                    t!("Kết nối", "Connect")
                };
                buttons.push(small_button(
                    label,
                    Action::Set(Set::BtConnect(d.id.clone(), !d.connected)),
                ));
            }
            buttons.push(small_button(t!("Quên", "Forget"), Action::Bt(Bt::Forget(d.id.clone()))));
            let (status, color) = match (d.connected, d.battery) {
                (true, Some(p @ 0..20)) => (tf!("Sắp hết · {p}%", "Low · {p}%"), WARN),
                (true, Some(p)) => (tf!("Đã nối · {p}%", "Connected · {p}%"), MUTED),
                (true, None) => (t!("Đã nối", "Connected").into(), MUTED),
                _ if audio => (t!("Chưa nối", "Offline").into(), MUTED),
                _ if matches!(d.kind, DeviceKind::Mouse | DeviceKind::Keyboard | DeviceKind::Gamepad) => {
                    (t!("Bật thiết bị để tự nối", "Turn on to reconnect").into(), MUTED)
                }
                _ => (
                    t!("Nối từ thiết bị hoặc Cài đặt", "Connect via device or Settings").into(),
                    MUTED,
                ),
            };
            out.push(device(
                cx,
                d,
                text(status, 12.5, 500).color(color),
                row(buttons).gap(5.0),
            ));
        }
        out.push(heading(t!("Thiết bị khác", "Other devices"), 14.0));
        if ui.scan_failed {
            out.push(note(t!(
                "Không quét được. Kiểm tra Cài đặt.",
                "Scan unavailable. Check Settings."
            )));
        } else {
            out.push(note(t!(
                "Đang quét… Bật chế độ ghép đôi trên thiết bị.",
                "Scanning… Put your device in pairing mode."
            )));
        }
        for d in &ui.nearby {
            let pair = Action::Bt(Bt::Pair(d.id.clone()));
            out.push(
                device(
                    cx,
                    d,
                    text(t!("Có thể ghép đôi", "Available"), 12.5, 500).color(MUTED),
                    small_button(t!("Ghép", "Pair"), pair.clone()),
                )
                .hover(HOVER)
                .radius(10.0)
                .button(&d.name, pair),
            );
        }
    }
    out.push(below(
        small_button(
            t!("Cài đặt Bluetooth", "Bluetooth settings"),
            Action::Sys(Sys::SettingsBluetooth),
        ),
        12.0,
    ));
    out
}

fn device(cx: &Cx, d: &BtDevice, status: Node<Action>, buttons: Node<Action>) -> Node<Action> {
    row([
        round(cx, Key::at("bt-icon", &d.id), device_icon(d.kind), d.connected),
        col([ellipsis(&d.name, 14.0, 600).tip(&d.name), status]).grow(),
        buttons,
    ])
    .gap(9.0)
    .h(Len::Px(50.0))
    .key(Key::at("bt-device", &d.id), Motion::Slide)
}

fn pairing(p: &Pending, serial: u64) -> Node<Action> {
    let mut kids = vec![
        row([
            icon(device_icon(p.device.kind), 20.0),
            ellipsis(&p.device.name, 15.0, 600).grow().tip(&p.device.name),
        ])
        .gap(9.0),
    ];
    let info = match &p.step {
        Step::Waiting => t!("Đang ghép đôi…", "Pairing…"),
        Step::ConfirmForget => t!(
            "Quên thiết bị này? Bạn sẽ cần ghép lại.",
            "Forget this device? You’ll need to pair again."
        ),
        Step::Forgetting => t!("Đang quên thiết bị…", "Forgetting device…"),
        Step::Ask(Prompt::Compare(_)) => t!("Mã trên hai thiết bị có giống nhau?", "Do both devices show this code?"),
        Step::Ask(Prompt::Confirm) => t!("Ghép đôi với thiết bị này?", "Pair with this device?"),
        Step::Ask(Prompt::Display(_)) => t!(
            "Bấm Ghép, rồi gõ mã này trên thiết bị.",
            "Select Pair, then type this code on the device."
        ),
        Step::TypingOnDevice(_) => t!(
            "Gõ mã trên thiết bị rồi nhấn Enter.",
            "Type this code on the device and press Enter."
        ),
        Step::Ask(Prompt::Enter(_)) => t!(
            "Nhập mã PIN của thiết bị (1 tới 16 chữ số).",
            "Enter the device PIN (1 to 16 digits)."
        ),
    };
    kids.push(text(info, 13.0, 500).color(MUTED));
    match &p.step {
        Step::Ask(Prompt::Compare(code) | Prompt::Display(code)) | Step::TypingOnDevice(code) => {
            kids.push(
                row([text(&code.0, 26.0, 600)])
                    .center()
                    .h(Len::Px(46.0))
                    .bg(SHADE)
                    .radius(10.0),
            );
        }
        Step::Ask(Prompt::Enter(pin)) => {
            let input = Node::new(Kind::Input {
                hint: t!("Mã PIN", "PIN").into(),
                style: TextStyle::new(15.0, 500),
                make: |s| Action::Bt(Bt::Typed(Secret(s))),
                live: Some(Live {
                    value: pin.0.clone(),
                    turn: serial as u32,
                    typed: |s| Action::Bt(Bt::Typed(Secret(s))),
                    nav: |n| matches!(n, Nav::Enter { .. }).then_some(Action::Bt(Bt::Accept)),
                }),
                secret: true,
            })
            .grow()
            .key(Key::at("bt-pin", serial), Motion::Slide);
            kids.push(
                row([input])
                    .pad(10.0, 0.0, 10.0, 0.0)
                    .h(Len::Px(38.0))
                    .bg(SHADE)
                    .radius(10.0),
            );
        }
        _ => {}
    }
    let mut actions = vec![space()];
    if p.step != Step::Forgetting {
        actions.push(small_button(t!("Huỷ", "Cancel"), Action::Bt(Bt::Cancel)));
    }
    let label = match &p.step {
        Step::ConfirmForget => Some(t!("Quên", "Forget")),
        Step::Ask(Prompt::Enter(value))
            if !(1..=16).contains(&value.0.len()) || !value.0.bytes().all(|b| b.is_ascii_digit()) =>
        {
            None
        }
        Step::Ask(_) => Some(t!("Ghép", "Pair")),
        _ => None,
    };
    if let Some(label) = label {
        actions.push(small_button(label, Action::Bt(Bt::Accept)).bg(WHITE.alpha(0.24)));
    }
    kids.push(row(actions).gap(8.0));
    tile(kids).gap(12.0)
}

// ---- Trang âm thanh ----

fn sound(cx: &Cx) -> Vec<Node<Action>> {
    let vol = cx.app.volume;
    let shown = if vol.muted { 0 } else { vol.level };
    let line = row([
        main_volume(cx, 320.0),
        row([text(shown.to_string(), 13.0, 500).color(MUTED)])
            .justify(Align::End)
            .w(Len::Px(24.0)),
    ])
    .gap(12.0);
    let mut out = vec![back(t!("Âm thanh", "Sound"), None), below(line, 14.0)];
    let Some(s) = &cx.app.control.sound else {
        out.push(below(
            note(t!("Chưa đọc được thiết bị âm thanh", "Audio devices unavailable")),
            8.0,
        ));
        return out;
    };
    if !s.outputs.is_empty() {
        let rows = s.outputs.iter().map(|o| {
            (
                device_icon(o.kind),
                o.name.clone(),
                o.active,
                Action::Set(Set::Output(o.id.clone())),
            )
        });
        out.push(heading(t!("Phát ra", "Output"), 15.0));
        out.push(choices(cx, "control-output", rows.collect()));
    }
    if !s.apps.is_empty() {
        out.push(heading(t!("Từng ứng dụng", "By app"), 15.0));
    }
    for a in &s.apps {
        let image = match &a.icon {
            Some(p) => pic(p, 21.0, 21.0),
            None => blank(21.0, 21.0),
        };
        let slider = Slider {
            name: tf!("Âm lượng {}", "{} volume", a.name),
            value: if a.muted { 0 } else { a.level },
            w: 150.0,
            slot: a.id,
            make: |slot, v| Action::Set(Set::AppVolume(slot, percent(v))),
        };
        out.push(mix(image, 11.0, &a.name, slider));
    }
    if let Some(m) = &s.mic {
        let image = if m.muted { "f-mic-off" } else { "f-mic" };
        let button = round_button(
            cx,
            t!("Bật micro", "Unmute mic"),
            image,
            !m.muted,
            Action::Set(Set::MicMute(!m.muted)),
        );
        let slider = Slider {
            name: t!("Độ nhạy micro", "Mic sensitivity").into(),
            value: m.level,
            w: 150.0,
            slot: 0,
            make: |_, v| Action::Set(Set::MicVolume(percent(v))),
        };
        out.push(heading(t!("Micro", "Mic"), 15.0));
        out.push(mix(button, 7.0, &m.name, slider).pad(1.0, 0.0, 6.0, 0.0));
    }
    out
}

fn mix(image: Node<Action>, gap: f32, name: &str, slider: Slider) -> Node<Action> {
    let value = slider.value.to_string();
    row([
        row([image, ellipsis(name, 14.0, 600).w(Len::Px(112.0))])
            .gap(gap)
            .grow(),
        slider.thin(),
        row([text(value, 14.0, 600)]).justify(Align::End).w(Len::Px(24.0)),
    ])
    .h(Len::Px(38.0))
    .gap(11.0)
    .pad(10.0, 0.0, 6.0, 0.0)
}

// ---- Trang màn hình ----

fn display(cx: &Cx) -> Vec<Node<Action>> {
    let mut out = vec![back(t!("Màn hình", "Display"), None)];
    let Some(d) = &cx.app.control.displays else {
        out.push(below(note(t!("Chưa đọc được màn hình", "Display unavailable")), 8.0));
        return out;
    };
    if let Some(now) = d.layout {
        let all = [Layout::Internal, Layout::Clone, Layout::Extend, Layout::External];
        let picked = all.iter().position(|l| *l == now).unwrap_or(2);
        let accent = cx.theme().accent;
        let mark = blank(83.0, 66.0)
            .bg(accent)
            .radius(15.0)
            .key(Key::of("control-layout"), Motion::Stretch);
        let back = all.map(|_| blank(83.0, 66.0).bg(TILE).radius(15.0));
        let cells = all.iter().enumerate().map(|(i, l)| {
            let (image, name) = layout_name(*l, d.laptop);
            let on = i == picked;
            col([
                row([icon(image, 20.0).color(if on { BLACK } else { WHITE })]).justify(Align::Center),
                row([text(name, 12.0, 600).color(if on { BLACK } else { MUTED })]).justify(Align::Center),
            ])
            .size(83.0, 66.0)
            .gap(6.0)
            .justify(Align::Center)
            .radius(15.0)
            .button(name, Action::Set(Set::Layout(*l)))
        });
        let four = stack([
            row(Vec::from(back)).gap(8.0),
            row([mark]).pad(picked as f32 * 91.0, 0.0, 0.0, 0.0),
            row(cells.collect::<Vec<_>>()).gap(8.0),
        ]);
        out.push(below(four, 14.0));
    }
    for (i, s) in d.list.iter().enumerate() {
        out.push(below(
            screen(cx, s),
            if i == 0 && d.layout.is_none() { 14.0 } else { GAP },
        ));
    }
    let dark = switch(
        cx,
        t!("Nền tối cho ứng dụng", "Dark mode for apps"),
        d.dark,
        Action::Set(Set::Dark(!d.dark)),
    );
    let line = row([
        text(t!("Nền tối cho ứng dụng", "Dark mode for apps"), 14.0, 500)
            .color(MUTED)
            .grow(),
        dark,
    ])
    .h(Len::Px(32.0));
    out.push(below(line, 12.0));
    out
}

fn screen(cx: &Cx, s: &Display) -> Node<Action> {
    let inner = FULL - 2.0 * INNER;
    let size = text(format!("{} × {}", s.w, s.h), 13.0, 600).color(MUTED);
    let mut kids = vec![row([text(screen_name(s.monitor), 14.0, 600), space(), size]).h(Len::Px(17.5))];
    if let Some(level) = s.brightness {
        kids.push(below(brightness(s, level, inner), 9.0));
    }
    if s.rates.len() > 1 {
        let picked = s.rates.iter().position(|r| *r == s.hz).unwrap_or(s.rates.len() - 1);
        let all = s
            .rates
            .iter()
            .map(|r| (None, format!("{r} Hz"), Action::Set(Set::Rate(s.monitor, *r))));
        let key = format!("control-rate/{}", s.monitor);
        kids.push(below(segments(&key, inner, 34.0, picked, all.collect()), GAP));
    }
    // Tần số vẫn như cũ nghĩa là Windows chưa đổi, hoặc không đổi được.
    if let Some(r) = cx
        .app
        .control
        .rate_checks
        .iter()
        .find(|r| r.monitor == s.monitor && r.old != s.hz)
    {
        let left = r.until.saturating_sub(cx.app.now).div_ceil(1_000);
        let ask = text(
            tf!(
                "Giữ {} Hz? Trở lại sau {left} giây",
                "Keep {} Hz? Revert in {left}s",
                s.hz
            ),
            13.0,
            500,
        )
        .grow();
        let keep = small_button(t!("Giữ", "Keep"), Action::Set(Set::KeepRate(s.monitor)));
        kids.push(below(row([ask, keep]).h(Len::Px(28.0)).gap(GAP), GAP));
    }
    tile(kids)
}

// ---- Trang nguồn ----

fn power_page(cx: &Cx) -> Vec<Node<Action>> {
    let c = &cx.app.control;
    let mut out = vec![back(t!("Nguồn điện", "Power"), None)];
    if let Some(now) = c.power.mode {
        let rows = vec![
            (
                "f-leaf-one",
                t!("Tiết kiệm", "Saver").into(),
                now == PowerMode::Saver,
                Action::Set(Set::Mode(PowerMode::Saver)),
            ),
            (
                "f-scales",
                t!("Cân bằng", "Balanced").into(),
                now == PowerMode::Balanced,
                Action::Set(Set::Mode(PowerMode::Balanced)),
            ),
            (
                "f-rocket",
                t!("Hiệu suất", "Performance").into(),
                now == PowerMode::Performance,
                Action::Set(Set::Mode(PowerMode::Performance)),
            ),
        ];
        out.push(heading(t!("Chế độ", "Mode"), 14.0));
        out.push(choices(cx, "control-power-mode", rows));
    } else {
        out.push(below(
            note(t!("Chưa đọc được chế độ nguồn", "Power mode unavailable")),
            8.0,
        ));
    }
    if c.plans.len() > 1 {
        let rows = c
            .plans
            .iter()
            .map(|p| {
                (
                    "f-flash",
                    p.name.clone(),
                    p.active,
                    Action::Set(Set::PowerPlan(p.id.clone())),
                )
            })
            .collect();
        out.push(heading(t!("Kế hoạch nguồn", "Power plans"), 15.0));
        out.push(choices(cx, "control-power-plan", rows));
    }
    let more = row([text(t!("Thêm cài đặt nguồn", "More power settings"), 14.0, 600)])
        .center()
        .h(Len::Px(36.0))
        .bg(WHITE.alpha(0.12))
        .hover(WHITE.alpha(0.18))
        .radius(12.0)
        .button(
            t!("Thêm cài đặt nguồn", "More power settings"),
            Action::Sys(Sys::SettingsPower),
        );
    out.push(below(more, 14.0));
    out
}

// ---- Trang giữ máy thức ----

fn awake(cx: &Cx) -> Vec<Node<Action>> {
    let now = cx.app.control.awake;
    let hour = cx.app.unix() + 3_600;
    let mut rows = vec![(
        "f-dismiss",
        t!("Tắt", "Off").to_string(),
        now == Awake::Off,
        Action::Awake(Awake::Off),
    )];
    if cx.app.agents.is_some() {
        rows.push((
            "f-bot",
            t!("Tới khi agent xong", "Until agent finishes").into(),
            now == Awake::Agents,
            Action::Awake(Awake::Agents),
        ));
    }
    let until = match now {
        Awake::Until(at) => tf!("Tới {}", "Until {}", fmt::reset(&cx.app.clock, at)),
        _ => t!("1 giờ", "1 hour").into(),
    };
    rows.push((
        "f-timer",
        until,
        matches!(now, Awake::Until(_)),
        Action::Awake(Awake::Until(hour)),
    ));
    rows.push((
        "f-drink-coffee",
        t!("Tới khi tắt", "Until disabled").into(),
        now == Awake::Always,
        Action::Awake(Awake::Always),
    ));
    vec![
        back(t!("Giữ máy thức", "Stay awake"), None),
        below(choices(cx, "control-awake", rows), 14.0),
        note(t!(
            "Máy và màn hình không tự ngủ. Bấm nút Ngủ thì vẫn ngủ.",
            "Stops auto-sleep. You can still choose Sleep."
        )),
    ]
}

#[test]
fn wifi_location_pictures() {
    use khoalume_ui::{Ink, hit, paint, sample_pic, save_png};
    if std::env::var_os("KHOALUME_OUT").is_some() {
        if let Ok(lang) = std::env::var("KHOALUME_WIFI_LANG") {
            khoalume_core::lang::set_english(lang == "en");
        } else {
            for lang in ["vi", "en"] {
                assert!(
                    std::process::Command::new(std::env::current_exe().unwrap())
                        .args(["--exact", "view::control::wifi_location_pictures"])
                        .env("KHOALUME_WIFI_LANG", lang)
                        .status()
                        .unwrap()
                        .success()
                );
            }
            return;
        }
    }
    let ink = Ink::new().unwrap();
    let mut app = khoalume_core::sample::control(&|name| sample_pic(&ink, name), ControlPage::Wifi);
    let wifi = app.control.wifi.as_mut().unwrap();
    wifi.issue = Some(WifiIssue::Location);
    wifi.others.clear();
    wifi.name = None;
    wifi.locked = None;
    wifi.about = Some(Box::default());
    let cx = Cx::new(&app, 0, &ink);
    let node = control(&cx, ControlPage::Wifi).color(WHITE);
    let laid = layout(&ink, &node, W, f32::INFINITY);
    let targets = hit::build(&node, &laid, (0., 0.), &Default::default());
    assert!(
        targets
            .targets
            .iter()
            .any(|t| t.on.iter().any(|(_, cmd)| *cmd == Action::Sys(Sys::SettingsLocation)))
    );
    if let Some(dir) = std::env::var_os("KHOALUME_OUT") {
        let lang = if khoalume_core::lang::english() { "en" } else { "vi" };
        save_png(
            &paint(&ink, &node, &laid, 2.),
            &std::path::Path::new(&dir).join(format!("wifi-location-{lang}.png")),
        )
        .unwrap();
    }
}
