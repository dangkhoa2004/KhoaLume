//! Cửa sổ Tệp: mọi trạng thái đều nằm gọn trong khung, nút đủ lớn để bấm, và bấm đúng việc.

use khoalume::{
    frames,
    view::{self, Cx},
};
use khoalume_core::app::App;
use khoalume_core::browse::{Ask, BIN, Data, Do, Drive, Entry, Known, Look, Menu, Op, PC, Places, Shot};
use khoalume_core::msg::{Action, Effect, Event, Msg};
use khoalume_core::sample;
use khoalume_ui::node::{Gesture, Kind, Node};
use khoalume_ui::{Ink, Laid, layout, paint, sample_pic, save_png};

const HOME: &str = r"C:\Users\ban";

fn send(app: &mut App, what: Do) -> Vec<Effect> {
    app.on(1_000_000, Msg::Do(0, Action::Browse(what)))
}

fn answer(app: &mut App, data: Data) -> Vec<Effect> {
    app.on(1_000_000, Msg::Event(Event::Browse(data)))
}

fn entry(dir: &str, name: &str, folder: bool, size: u64) -> Entry {
    Entry {
        name: name.into(),
        path: format!(r"{dir}\{name}"),
        dir: folder,
        size,
        modified: [2026, 12, 1 + (size % 28) as u16, 9, 5],
        ..Entry::default()
    }
}

fn listed(app: &mut App, list: Vec<Entry>) {
    let seq = app.browse.as_ref().unwrap().seq;
    answer(app, Data::Listed { seq, list: Ok(list) });
}

fn opened(ink: &Ink) -> App {
    let mut app = sample::app(&|name| sample_pic(ink, name));
    app.home_dir = HOME.into();
    let fx = send(&mut app, Do::Open(None));
    assert!(
        fx.iter()
            .any(|e| matches!(e, Effect::Browse(Ask::List { path, .. }) if path == HOME))
    );
    let known = [
        (Known::Home, ""),
        (Known::Desktop, r"\Desktop"),
        (Known::Downloads, r"\Downloads"),
        (Known::Documents, r"\Documents"),
        (Known::Pictures, r"\Pictures"),
        (Known::Music, r"\Music"),
        (Known::Videos, r"\Videos"),
    ];
    let drive = |path: &str, label: &str, removable, room| Drive {
        path: path.into(),
        label: label.into(),
        removable,
        room,
    };
    answer(
        &mut app,
        Data::Places(Places {
            known: known.map(|(k, p)| (k, format!("{HOME}{p}"))).into(),
            pins: vec![r"D:\Dự án".into()],
            recent: vec![r"D:\Ảnh chụp".into()],
            drives: vec![
                drive(r"C:\", "Windows", false, Some((38 << 30, 476 << 30))),
                drive(r"D:\", "Dữ liệu", false, Some((712 << 30, 931 << 30))),
                drive(r"E:\", "", true, None),
            ],
        }),
    );
    let files = [
        ("Desktop", true, 0),
        ("Downloads", true, 0),
        ("Dự án KhoaLume", true, 0),
        ("Báo cáo quý 4.docx", false, 482_113),
        ("Kế hoạch 2027.xlsx", false, 91_220),
        ("anh bia 2.png", false, 3_400_000),
        ("anh bia 10.png", false, 2_900_000),
        ("nhạc nền.mp3", false, 8_200_000),
        ("quay man hinh.mp4", false, 1_900_000_000),
        ("sao luu.zip", false, 640_000_000),
        ("main.rs", false, 4_096),
        ("ghi chú", false, 12),
    ];
    listed(&mut app, files.map(|(n, d, s)| entry(HOME, n, d, s)).into());
    app
}

fn walk(n: &Node<Action>, l: &Laid, scrolled: bool, f: &mut impl FnMut(&Node<Action>, &Laid, bool)) {
    f(n, l, scrolled);
    if let Kind::Row(k) | Kind::Col(k) | Kind::Stack(k) = &n.kind {
        k.iter()
            .zip(&l.kids)
            .for_each(|(c, l)| walk(c, l, scrolled || n.scroll, f));
    }
}

/// Dựng một khung, soát nó và lưu ảnh khi có chỗ lưu.
fn shot(ink: &Ink, app: &mut App, name: &str) -> Vec<Action> {
    let h = view::browse::window_size(&Cx::new(app, 0, ink)).1;
    let b = app.browse.as_mut().unwrap();
    let list_h = view::browse::list_bounds(h, b).1;
    b.set_viewport(list_h);
    let list = view::browse::list_rect(&Cx::new(app, 0, ink), app.browse.as_ref().unwrap());
    app.browse.as_mut().unwrap().set_width(list.w);
    let cx = Cx::new(app, 0, ink);
    let f = frames::browse(&cx, app.browse.as_ref().unwrap());
    let (w, h) = (f.rect.w, f.rect.h);
    let node: Node<Action> = f.content.fill(f.fill);
    let laid = layout(ink, &node, w, h);
    assert_eq!((laid.rect.w, laid.rect.h), (w, h), "{name}");
    if let Some(dir) = std::env::var_os("KHOALUME_OUT") {
        let to = std::path::Path::new(&dir).join(format!("tep-{name}.png"));
        save_png(&paint(ink, &node, &laid, 1.5), &to).unwrap();
    }
    let mut out = Vec::new();
    walk(&node, &laid, false, &mut |n, l, scrolled| {
        let Some((_, a)) = n.on.iter().find(|(g, _)| *g == Gesture::Click) else {
            return;
        };
        let r = l.rect;
        assert!(r.w >= 28. && r.h >= 28., "{name}: nút quá nhỏ {:?} {a:?}", n.label);
        assert!(
            scrolled || (r.x >= -0.5 && r.y >= -0.5 && r.x + r.w <= w + 0.5 && r.y + r.h <= h + 0.5),
            "{name}: nút lọt ra ngoài {:?}",
            n.label
        );
        out.push(a.clone());
    });
    out
}

#[test]
fn zoomed_files_has_rounded_frame_and_visible_buttons() {
    let ink = Ink::new().unwrap();
    let mut app = opened(&ink);
    app.browse_zoomed = true;
    app.config.appearance.floating_maximize = true;
    app.browse_size = Some((1900., 1004.));
    let f = frames::browse(&Cx::new(&app, 0, &ink), app.browse.as_ref().unwrap());
    assert_eq!(f.radius, [18.; 4]);
    assert_eq!((f.rect.w, f.rect.h), (1900., 1004.));
    let actions = shot(&ink, &mut app, "floating-maximized");
    assert!(actions.contains(&Action::Browse(Do::Maximize)));
    app.config.appearance.floating_maximize = false;
    let plain = frames::browse(&Cx::new(&app, 0, &ink), app.browse.as_ref().unwrap());
    assert_eq!(plain.radius, [0.; 4]);
}

#[test]
fn every_state_fits_and_offers_the_right_buttons() {
    let ink = Ink::new().unwrap();
    let mut app = opened(&ink);
    let on = shot(&ink, &mut app, "thuong");
    let has = |all: &[Action], what: Do| all.contains(&Action::Browse(what));
    assert!(has(&on, Do::Up) && has(&on, Do::OpenMenu(Menu::New)) && has(&on, Do::Go(r"D:\".into())));
    assert!(
        !has(&on, Do::Trash) && !has(&on, Do::Back),
        "chưa chọn gì thì không có nút xoá"
    );

    let click = |name: &str, ctrl| Do::RowClick {
        path: format!(r"{HOME}\{name}"),
        ctrl,
        shift: false,
    };
    send(&mut app, click("sao luu.zip", false));
    assert!(has(&shot(&ink, &mut app, "chon mot"), Do::RenameStart));
    send(&mut app, click("main.rs", true));
    let on = shot(&ink, &mut app, "chon hai");
    assert!(has(&on, Do::Trash) && has(&on, Do::RenameStart));

    app.browse.as_mut().unwrap().menu_at = Some((940., 600.));
    send(&mut app, Do::Menu(Some(format!(r"{HOME}\main.rs"))));
    shot(&ink, &mut app, "menu");
    send(&mut app, Do::Menu(None));
    assert!(has(&shot(&ink, &mut app, "menu trong"), Do::Paste));
    send(&mut app, Do::Escape);

    send(&mut app, click("main.rs", false));
    send(&mut app, Do::RenameStart);
    send(&mut app, Do::RenameTyped("a?b".into()));
    send(&mut app, Do::RenameSave(None));
    assert!(has(&shot(&ink, &mut app, "doi ten"), Do::RenameCancel));
    send(&mut app, Do::RenameCancel);

    let error = Some("Windows không cho phép truy cập".to_string());
    answer(
        &mut app,
        Data::Done {
            made: vec![],
            rename: false,
            error,
            step: None,
        },
    );
    shot(&ink, &mut app, "loi");
    send(&mut app, Do::Escape);

    send(&mut app, Do::Query("khong co dau".into()));
    shot(&ink, &mut app, "khong thay");
    send(&mut app, Do::Search("bao cao".into()));
    shot(&ink, &mut app, "dang tim");
    let seq = app.browse.as_ref().unwrap().seq;
    let far = format!(r"{HOME}\Documents\Công ty\Năm 2026");
    let list = (0..40)
        .map(|i| entry(&far, &format!("bao cao thang {i}.pdf"), false, i * 9_999))
        .collect();
    answer(
        &mut app,
        Data::Found {
            seq,
            list,
            cut_short: false,
            done: true,
        },
    );
    shot(&ink, &mut app, "ket qua");

    // Đường dẫn dài vẫn chừa chỗ cho ba nút cửa sổ.
    let deep = format!(r"D:\{}", ["Một thư mục có tên rất dài để thử"; 9].join("\\"));
    send(&mut app, Do::Go(deep));
    listed(&mut app, vec![]);
    let on = shot(&ink, &mut app, "duong dan dai");
    assert!(has(&on, Do::Close));
}

#[test]
fn one_picked_image_shows_beside_the_list() {
    let ink = Ink::new().unwrap();
    let mut app = opened(&ink);
    let pick = |app: &mut App, name: &str| {
        let path = format!(r"{HOME}\{name}");
        let what = Do::RowClick {
            path: path.clone(),
            ctrl: false,
            shift: false,
        };
        let fx = send(app, what);
        fx.into_iter().find_map(|e| match e {
            Effect::Browse(Ask::Preview { id, path: p }) if p == path => Some((id, p)),
            _ => None,
        })
    };
    let bar = |app: &App| view::browse::scrollbar_rect(&Cx::new(app, 0, &ink), app.browse.as_ref().unwrap()).x;
    let wide = bar(&app);
    let pics = |app: &App| {
        let f = frames::browse(&Cx::new(app, 0, &ink), app.browse.as_ref().unwrap());
        let laid = layout(&ink, &f.content, f.rect.w, f.rect.h);
        let mut out = Vec::new();
        walk(&f.content, &laid, false, &mut |n, l, _| {
            if matches!(n.kind, Kind::Pic(_)) {
                out.push(l.rect);
            }
        });
        out
    };
    let (id, path) = pick(&mut app, "anh bia 2.png").expect("phải xin hình");
    shot(&ink, &mut app, "xem truoc dang doc");
    let image = sample_pic(&ink, "cover");
    for (name, real) in [("ngang", (4032, 2268)), ("doc", (2268, 4032)), ("nho", (64, 64))] {
        let shot_data = Shot::Ready(image.clone(), Some(real));
        let (id, path) = (id, path.clone());
        answer(
            &mut app,
            Data::Preview {
                id,
                path,
                shot: shot_data,
            },
        );
        let on = shot(&ink, &mut app, &format!("xem truoc {name}"));
        assert!(on.contains(&Action::Browse(Do::OpenSelected)));
        let r = pics(&app)[0];
        assert!(
            (r.w / r.h - real.0 as f32 / real.1 as f32).abs() < 0.05,
            "{name}: hình bị méo {r:?}"
        );
        assert!(r.w <= real.0 as f32 + 0.5, "{name}: ảnh nhỏ bị phóng to");
        assert!(r.x > bar(&app), "hình nằm bên phải danh sách");
    }
    assert!(bar(&app) < wide - 200.);
    app.browse_size = Some((760., 460.));
    shot(&ink, &mut app, "xem truoc hep");
    assert!(pics(&app).is_empty(), "cửa sổ hẹp thì danh sách giữ hết chỗ");
    app.browse_size = Some((900., 460.));
    shot(&ink, &mut app, "xem truoc thap");
    app.browse_size = None;
    let (id, path) = pick(&mut app, "anh bia 10.png").unwrap();
    answer(
        &mut app,
        Data::Preview {
            id,
            path,
            shot: Shot::Failed,
        },
    );
    shot(&ink, &mut app, "xem truoc hong");
    // Tệp chữ thì hiện mấy dòng đầu, thư mục thì không có khung nào.
    let (id, path) = pick(&mut app, "main.rs").unwrap();
    let lines = (0..60).map(|i| format!("    let dong_{i} = \"một dòng khá dài để xem có bị cắt gọn không\";"));
    let shot_data = Shot::Text(lines.collect());
    answer(
        &mut app,
        Data::Preview {
            id,
            path,
            shot: shot_data,
        },
    );
    shot(&ink, &mut app, "xem truoc chu");
    assert!(pick(&mut app, "Desktop").is_none());
    assert_eq!(bar(&app), wide);
    pick(&mut app, "main.rs");
    send(&mut app, Do::Pane);
    assert_eq!(bar(&app), wide, "tắt khung xem trước");
}

#[test]
fn tabs_grids_and_menus_stay_inside_the_window() {
    let ink = Ink::new().unwrap();
    let mut app = opened(&ink);
    let has = |all: &[Action], what: Do| all.contains(&Action::Browse(what));
    for look in Look::ALL {
        send(&mut app, Do::Look(look));
        let cover = sample_pic(&ink, "cover");
        let turn = app.browse.as_ref().unwrap().pics_turn;
        let data = Data::Pic {
            turn,
            path: format!(r"{HOME}\anh bia 2.png"),
            pic: cover,
        };
        shot(&ink, &mut app, &format!("kieu {look:?} chua hinh"));
        answer(&mut app, data);
        let on = shot(&ink, &mut app, &format!("kieu {look:?}"));
        let rows = on
            .iter()
            .filter(|a| matches!(a, Action::Browse(Do::RowClick { .. })))
            .count();
        assert!(rows >= 8, "{look:?}: {rows}");
        // Chỗ của từng ô mà phần kéo chọn dùng phải đúng bằng chỗ đã vẽ.
        let b = app.browse.as_ref().unwrap();
        let cx = Cx::new(&app, 0, &ink);
        let list = view::browse::list_rect(&cx, b);
        let f = frames::browse(&cx, b);
        let laid = layout(&ink, &f.content, f.rect.w, f.rect.h);
        let mut at = Vec::new();
        walk(&f.content, &laid, false, &mut |n, l, _| {
            if n.on
                .iter()
                .any(|(_, a)| matches!(a, Action::Browse(Do::RowClick { .. })))
            {
                at.push(l.rect);
            }
        });
        for (i, r) in at.iter().enumerate() {
            let [x, y, w, h] = b.cell_rect(b.window().start + i);
            let want = [list.x + x, list.y + y, w, h];
            let got = [r.x, r.y, r.w, r.h];
            let off = want.iter().zip(got).map(|(a, b)| (a - b).abs()).fold(0., f32::max);
            // Ô trong lưới chừa khe 4 px, chia đều các phía.
            assert!(off < 4.5, "{look:?} ô {i}: {want:?} khác {got:?}");
        }
    }
    let to = (420., 260.);
    send(
        &mut app,
        Do::Marquee {
            from: (20., 30.),
            to,
            add: false,
        },
    );
    assert!(!app.browse.as_ref().unwrap().selected.is_empty());
    shot(&ink, &mut app, "keo chon");
    send(&mut app, Do::MarqueeEnd);
    send(&mut app, Do::Dropping(true));
    shot(&ink, &mut app, "dang tha");
    send(&mut app, Do::Dropping(false));

    app.browse_size = Some((760., 480.));
    for (name, menu) in [
        ("muc", Menu::Item),
        ("trong", Menu::Blank),
        ("moi", Menu::New),
        ("xep", Menu::Sort),
        ("xem", Menu::Look),
        ("cho", Menu::Place(r"D:\Dự án".into())),
    ] {
        send(&mut app, Do::SelectAll);
        app.browse.as_mut().unwrap().menu_at = Some((700., 470.));
        send(&mut app, Do::OpenMenu(menu));
        shot(&ink, &mut app, &format!("menu {name}"));
        send(&mut app, Do::Escape);
    }
    // Một thư mục có nhiều mục menu nhất.
    send(&mut app, Do::ClearSelection);
    let path = format!(r"{HOME}\Desktop");
    app.browse.as_mut().unwrap().menu_at = Some((700., 470.));
    send(&mut app, Do::Menu(Some(path)));
    let on = shot(&ink, &mut app, "menu thu muc");
    assert!(has(&on, Do::Terminal) && has(&on, Do::Native));
    send(&mut app, Do::Escape);

    send(&mut app, Do::AddressEdit);
    shot(&ink, &mut app, "go duong dan");
    send(&mut app, Do::Escape);
    app.browse_size = None;
    send(&mut app, Do::TabNew(Some(PC.into())));
    listed(
        &mut app,
        vec![Entry {
            name: "Windows (C:)".into(),
            path: r"C:\".into(),
            dir: true,
            ..Entry::default()
        }],
    );
    let on = shot(&ink, &mut app, "may nay");
    assert!(has(&on, Do::TabPick(0)) && !has(&on, Do::OpenMenu(Menu::New)));
    send(&mut app, Do::Go(BIN.into()));
    let mut gone = entry(r"C:\$Recycle.Bin\S-1", "$R1.txt", false, 9);
    (gone.name, gone.from) = ("ghi chú cũ.txt".into(), format!(r"{HOME}\Documents"));
    let path = gone.path.clone();
    listed(&mut app, vec![gone]);
    send(&mut app, Do::Look(Look::Details));
    let click = Do::RowClick {
        path,
        ctrl: false,
        shift: false,
    };
    send(&mut app, click);
    let on = shot(&ink, &mut app, "thung rac");
    assert!(has(&on, Do::Restore) && has(&on, Do::EmptyBin) && !has(&on, Do::Trash));
    for _ in 0..12 {
        send(&mut app, Do::TabNew(None));
    }
    let on = shot(&ink, &mut app, "nhieu the");
    let tab = app.browse.as_ref().unwrap().tab;
    assert!(has(&on, Do::TabPick(tab)) && has(&on, Do::Close));
}

#[test]
fn the_folder_icon_opens_our_window_and_the_setting_turns_that_off() {
    let ink = Ink::new().unwrap();
    let mut app = sample::app(&|name| sample_pic(&ink, name));
    let id = "Microsoft.Windows.Explorer";
    let mut entry = app.apps[0].clone();
    entry.id = id.into();
    entry.windows.clear();
    app.apps = vec![entry];
    let click = |app: &mut App| app.on(1_000, Msg::Do(0, Action::AppClick(id.into())));
    app.config.dock.own_files = false;
    assert!(click(&mut app).contains(&Effect::Launch(id.into())));
    assert!(app.browse.is_none());
    app.config.dock.own_files = true;
    let fx = click(&mut app);
    assert!(app.browse.is_some() && !fx.contains(&Effect::Launch(id.into())));
    assert!(click(&mut app).contains(&Effect::Browse(Ask::Toggle)));
    app.on(1_100, Msg::Do(0, Action::Browse(Do::Close)));
    assert!(app.browse.is_none());
}

#[test]
fn deleting_asks_for_exactly_the_rows_on_screen() {
    let ink = Ink::new().unwrap();
    let mut app = opened(&ink);
    send(&mut app, Do::SelectAll);
    send(&mut app, Do::Query("anh bia".into()));
    let fx = send(&mut app, Do::Trash);
    let want = ["anh bia 2.png", "anh bia 10.png"].map(|n| format!(r"{HOME}\{n}"));
    assert!(fx.contains(&Effect::Browse(Ask::Run(Op::Trash(want.into())))));
}
