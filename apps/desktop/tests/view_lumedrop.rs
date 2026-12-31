//! Trang LumeDrop và ô hạn mức nhiều công cụ. Đặt KHOALUME_OUT để xuất ảnh.
use khoalume::{
    frames,
    view::{Cx, panel::panel},
};
use khoalume_core::{
    app::App,
    config::PillPage,
    data::{Quota, QuotaKind, QuotaState, QuotaWindow, Tool},
    lang,
    lumedrop::{Do, Item, PAGE, Step, Update},
    msg::{Action, Event, Msg, Page, Place},
    sample,
};
use khoalume_ui::{
    Ink, layout,
    node::{Kind, Node},
    paint, sample_pic, save_png,
};

fn texts(n: &Node<Action>, out: &mut Vec<String>) {
    if let Kind::Text(s, _) = &n.kind {
        out.push(s.clone());
    }
    if let Kind::Row(c) | Kind::Col(c) | Kind::Stack(c) = &n.kind {
        c.iter().for_each(|k| texts(k, out));
    }
}

fn clicks(n: &Node<Action>, out: &mut Vec<Action>) {
    out.extend(n.on.iter().map(|(_, a)| a.clone()));
    if let Kind::Row(c) | Kind::Col(c) | Kind::Stack(c) = &n.kind {
        c.iter().for_each(|k| clicks(k, out));
    }
}

fn shot(app: &App, ink: &Ink, name: &str) -> (Vec<String>, Vec<Action>) {
    let f = frames::pill(&Cx::new(app, 0, ink), 1920.).remove(0);
    let n = f.content.fill(f.fill);
    let l = layout(ink, &n, 438., 1000.);
    if let Some(dir) = std::env::var_os("KHOALUME_OUT") {
        let to = std::path::Path::new(&dir).join(format!("lume-{name}.png"));
        save_png(&paint(ink, &n, &l, 1.5), &to).unwrap();
    }
    let (mut words, mut acts) = (vec![], vec![]);
    texts(&n, &mut words);
    clicks(&n, &mut acts);
    (words, acts)
}

fn drop_app(ink: &Ink) -> App {
    let mut app = sample::coding(&|name| sample_pic(ink, name));
    app.config.pill.pages = ["lyrics", PAGE]
        .map(|id| PillPage {
            id: id.into(),
            ..Default::default()
        })
        .into();
    app.pill_page = 2;
    app.on(100, Msg::Do(0, Action::Open(Place::Panel(Page::Home))));
    app
}

#[test]
fn page_goes_from_closed_to_code_to_received_files() {
    let ink = Ink::new().unwrap();
    for english in [false, true] {
        lang::set_english(english);
        let tag = if english { "en" } else { "vi" };
        let mut app = drop_app(&ink);
        let (_, acts) = shot(&app, &ink, &format!("{tag}-tat"));
        assert!(acts.contains(&Action::LumeDrop(Do::Start)));
        app.on(101, Msg::Do(0, Action::LumeDrop(Do::Start)));
        // Đang mở thì không bấm được lần nữa.
        assert!(
            !shot(&app, &ink, &format!("{tag}-dang mo"))
                .1
                .contains(&Action::LumeDrop(Do::Start))
        );
        let url = "http://192.168.1.20:51234/abcdefghijkmnpqr";
        app.on(102, Msg::Event(Event::LumeDrop(Update::On(url.into()))));
        let (_, acts) = shot(&app, &ink, &format!("{tag}-ma"));
        assert!(acts.contains(&Action::LumeDrop(Do::Stop)) && acts.contains(&Action::Copy(url.into())));
        for (id, name, step, got) in [
            (1, "IMG_2041.jpeg", Step::Done, 3_400_000),
            (
                2,
                "hop dong rat dai ten khong the nao hien het duoc tren mot dong.pdf",
                Step::Failed,
                9,
            ),
            (3, "video sinh nhật.mov", Step::Coming, 1_500_000),
        ] {
            app.on(
                103,
                Msg::Event(Event::LumeDrop(Update::Item(Item {
                    id,
                    name: name.into(),
                    path: if step == Step::Done {
                        format!(r"C:\T\{name}")
                    } else {
                        String::new()
                    },
                    size: 3_400_000,
                    got,
                    step,
                }))),
            );
        }
        let (words, acts) = shot(&app, &ink, &format!("{tag}-nhan"));
        assert!(words.iter().any(|w| w.starts_with("44%")), "{words:?}");
        let shows: Vec<_> = acts
            .iter()
            .filter(|a| matches!(a, Action::LumeDrop(Do::Show(_))))
            .collect();
        assert_eq!(shows, [&Action::LumeDrop(Do::Show(1))]);
        app.on(
            104,
            Msg::Event(Event::LumeDrop(Update::Off(Some(
                "Máy tính chưa nối mạng trong nhà".into(),
            )))),
        );
        let (words, _) = shot(&app, &ink, &format!("{tag}-loi"));
        assert!(words.iter().any(|w| w.contains("chưa nối mạng")));
    }
    lang::set_english(false);
}

#[test]
fn quota_tile_shows_every_tool() {
    let ink = Ink::new().unwrap();
    let mut app = sample::coding(&|name| sample_pic(&ink, name));
    let base = app.quotas[0].clone();
    let quota = |tool, used: &[(QuotaKind, u8)]| Quota {
        tool,
        state: QuotaState::Ok,
        windows: used
            .iter()
            .map(|(kind, used)| QuotaWindow {
                kind: kind.clone(),
                used: *used as _,
                ..base.windows[0].clone()
            })
            .collect(),
        ..base.clone()
    };
    app.quotas = vec![
        quota(Tool::Claude, &[(QuotaKind::Week, 54), (QuotaKind::FiveHours, 9)]),
        quota(Tool::Codex, &[(QuotaKind::Week, 16), (QuotaKind::FiveHours, 2)]),
    ];
    for (name, tiles) in [("hep", vec!["quota", "todos"]), ("rong", vec!["quota"])] {
        app.config.pill.tiles = tiles.into_iter().map(String::from).collect();
        app.on(100, Msg::Do(0, Action::Open(Place::Panel(Page::Home))));
        let mut words = vec![];
        texts(&panel(&Cx::new(&app, 0, &ink), Page::Home), &mut words);
        shot(&app, &ink, &format!("han muc-{name}"));
        assert!(
            words.contains(&"54%".into()) && words.contains(&"16%".into()),
            "{words:?}"
        );
    }
    // Ba công cụ trong ô hẹp: giữ hai cái dùng nhiều nhất.
    app.quotas.push(quota(Tool::Cursor, &[(QuotaKind::Week, 80)]));
    app.config.pill.tiles = ["quota", "todos"].map(String::from).into();
    let mut words = vec![];
    texts(&panel(&Cx::new(&app, 0, &ink), Page::Home), &mut words);
    assert!(words.contains(&"80%".into()) && words.contains(&"54%".into()) && !words.contains(&"16%".into()));
}
