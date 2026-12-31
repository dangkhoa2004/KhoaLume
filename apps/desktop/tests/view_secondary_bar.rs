//! Thanh phụ ở màn hình khác: chỉ có Start, cửa sổ đang mở ở đó và đồng hồ.

use khoalume::{
    frames,
    view::{Cluster, Cx},
};
use khoalume_core::app::{App, Open};
use khoalume_core::color::BLACK;
use khoalume_core::color::Color;
use khoalume_core::config::{AppScreens, Edge};
use khoalume_core::data::Bitmap;
use khoalume_core::data::{MonitorInfo, Rect};
use khoalume_core::msg::{Action, Msg, Page, Place};
use khoalume_core::sample;
use khoalume_ui::{Frame, Ink, layout, paint, sample_pic, save_png};

fn compose_frames(ink: &Ink, frames: &[Frame<Action>], w: f32, h: f32, scale: f32, bg: Color) -> Bitmap {
    let pw = (w * scale).ceil().max(1.0) as u32;
    let ph = (h * scale).ceil().max(1.0) as u32;
    let mut px = vec![0u8; (pw * ph * 4) as usize];
    for chunk in px.as_chunks_mut::<4>().0 {
        chunk[0] = bg.b;
        chunk[1] = bg.g;
        chunk[2] = bg.r;
        chunk[3] = 255;
    }
    for f in frames {
        let mut node = f.content.clone();
        if node.fill.is_none() && !frames::is_clear(&f.fill) {
            node.fill = Some(f.fill.clone());
        }
        if node.radius == 0.0 {
            node.radius = f.radius[0].max(f.radius[2]);
        }
        let laid = layout(ink, &node, f.rect.w, f.rect.h);
        let sub = paint(ink, &node, &laid, scale);
        let ox = (f.rect.x * scale).round() as i32;
        let oy = (f.rect.y * scale).round() as i32;
        for sy in 0..sub.h {
            let dy = oy + sy as i32;
            if dy < 0 || dy >= ph as i32 {
                continue;
            }
            for sx in 0..sub.w {
                let dx = ox + sx as i32;
                if dx < 0 || dx >= pw as i32 {
                    continue;
                }
                let si = ((sy * sub.w + sx) * 4) as usize;
                let di = ((dy as u32 * pw + dx as u32) * 4) as usize;
                let sa = sub.px[si + 3] as u32;
                let inv = 255 - sa;
                for c in 0..3 {
                    let v = sub.px[si + c] as u32 + (px[di + c] as u32 * inv + 127) / 255;
                    px[di + c] = v.min(255) as u8;
                }
                px[di + 3] = 255;
            }
        }
    }
    Bitmap { w: pw, h: ph, px }
}

fn two_screens(ink: &Ink) -> App {
    let mut app = sample::app(&|name| sample_pic(ink, name));
    app.monitors = [0, 1920]
        .map(|x| MonitorInfo {
            rect: Rect {
                x,
                y: 0,
                w: 1920,
                h: 1080,
            },
            scale: 1.,
            hz: 60,
        })
        .to_vec();
    app.fullscreen = vec![false; 2];
    // Cửa sổ của app đang mở đầu tiên chuyển sang màn hình thứ hai.
    let far = app.apps.iter_mut().find(|a| !a.windows.is_empty()).unwrap();
    far.windows.iter_mut().for_each(|w| w.monitor = 1);
    app
}

#[test]
fn other_screens_show_only_their_windows_and_the_clock() {
    let ink = Ink::new().unwrap();
    let mut app = two_screens(&ink);
    app.config.bar.apps_per_screen = AppScreens::Open;
    for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
        app.config.bar.position = edge;
        let clusters = |i| {
            let list = frames::bar(&Cx::new(&app, i, &ink), 1920.).1;
            list.into_iter().map(|c| c.0).collect::<Vec<_>>()
        };
        let mut second = clusters(1);
        second.sort_by_key(|c| *c != Cluster::Apps);
        assert_eq!(second, [Cluster::Apps, Cluster::Status], "{edge:?}");
        assert!(clusters(0).len() > 2, "{edge:?}: thanh chính giữ đủ cụm");
        assert!(!frames::pill(&Cx::new(&app, 0, &ink), 1920.).is_empty());
        assert!(
            frames::pill(&Cx::new(&app, 1, &ink), 1920.).is_empty(),
            "{edge:?}: thanh phụ không có pill"
        );
        for i in 0..2 {
            if let Some(dir) = std::env::var_os("KHOALUME_OUT") {
                let cx = Cx::new(&app, i, &ink);
                let mut all = frames::bar(&cx, 1920.).0;
                all.extend(frames::pill(&cx, 1920.));
                let bmp = compose_frames(&ink, &all, 1920., 1080., 1., BLACK);
                save_png(
                    &bmp,
                    &std::path::Path::new(&dir).join(format!("thanh-{edge:?}-{i}.png")),
                )
                .unwrap();
            }
        }
    }
    app.config.bar.secondary_bars = false;
    assert!(!frames::pill(&Cx::new(&app, 1, &ink), 1920.).is_empty());
}

#[test]
fn panels_opened_there_stay_clear_of_the_secondary_bar() {
    let ink = Ink::new().unwrap();
    let mut app = two_screens(&ink);
    for edge in [Edge::Top, Edge::Bottom] {
        app.config.bar.position = edge;
        for place in [Place::Panel(Page::Home), Place::Start] {
            app.open = Some(Open {
                monitor: 1,
                place: place.clone(),
                held: true,
            });
            let cx = Cx::new(&app, 1, &ink);
            let panel = frames::pill(&cx, 1920.).remove(0).rect;
            assert!(
                panel.y >= 0. && panel.y + panel.h <= 1080.,
                "{edge:?} {place:?} {panel:?}"
            );
            for (c, r) in frames::bar(&cx, 1920.).1 {
                let r = if edge == Edge::Bottom { 1080. - r.y - r.h } else { r.y };
                let clear = panel.y + panel.h <= r || panel.y >= r + 30.;
                assert!(clear, "{edge:?} {place:?} đè lên {c:?}: {panel:?} {r}");
            }
        }
    }
    app.on(5_000, Msg::Do(1, Action::Dismiss));
    assert!(frames::pill(&Cx::new(&app, 1, &ink), 1920.).is_empty());
}
