//! Cửa sổ Tệp trong `Shell`: dựng cửa sổ, phím tắt, kéo thanh cuộn và chuyển việc xuống `platform`.

use super::*;
use khoalume_core::browse::Menu;
use khoalume_core::browse::{Ask, Do};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_A, VK_APPS, VK_BACK, VK_C, VK_D, VK_F2, VK_F3, VK_F4, VK_F5, VK_F10, VK_F11, VK_L, VK_MENU, VK_N, VK_P, VK_T,
    VK_TAB, VK_V, VK_W, VK_X, VK_Y, VK_Z,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HTCAPTION, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, LoadCursorW, SetCursor, WM_CHAR, WM_MOUSEWHEEL,
    WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_SETCURSOR, WM_XBUTTONDOWN,
};

/// Kéo trong khoảng này quanh mép là đổi cỡ cửa sổ.
const EDGE: f32 = 6.0;
const CORNER: f32 = 16.0;
const MIN_SIZE: (f32, f32) = (760.0, 480.0);
/// Kéo quá khoảng này trên chỗ trống mới tính là kéo chọn.
const DRAG_START: f32 = 5.0;

/// Mép đang nắm: −1 là trái hoặc trên, 1 là phải hoặc dưới.
type Edge = (i8, i8);

struct Resize {
    edge: Edge,
    from: POINT,
    rect: windows::Win32::Foundation::RECT,
}

#[derive(Default)]
pub(super) struct Ui {
    hwnd: HWND,
    scale: f32,
    scrollbar: Option<RectF>,
    max_scroll: f32,
    dragging: bool,
    /// Ô tìm nằm ở đâu, và người dùng có đang gõ trong đó không.
    search: Option<RectF>,
    typing: bool,
    /// Đang ở ô đổi tên hoặc ô đường dẫn: mọi phím là của ô đó.
    renaming: bool,
    menu: bool,
    picked: bool,
    page: i32,
    zoomed: bool,
    /// Chỗ của danh sách và của từng mục đang thấy.
    list: RectF,
    cells: Vec<RectF>,
    resize: Option<Resize>,
    /// Góc trên bên trái mới khi kéo mép trái hoặc mép trên.
    origin: Option<(i32, i32)>,
    /// Chỗ bấm xuống trên khoảng trống, và đã thành kéo chọn chưa.
    marquee: Option<((f32, f32), bool)>,
}

pub(super) fn item(what: Do) -> Item {
    Item::Msg(Msg::Do(0, Action::Browse(what)))
}

fn down(key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) -> bool {
    // SAFETY: Chỉ đọc trạng thái phím ngay lúc xử lý sự kiện.
    unsafe { GetAsyncKeyState(i32::from(key.0)) < 0 }
}

/// Ctrl và Shift lúc bấm chuột.
pub(super) fn modifiers() -> (bool, bool) {
    (down(VK_CONTROL), down(VK_SHIFT))
}

impl Ui {
    /// Con trỏ đang ở đâu trong cửa sổ, theo đơn vị của khung vẽ.
    pub(super) fn pointer(&self) -> Option<(f32, f32)> {
        let (mut p, mut r) = (POINT::default(), windows::Win32::Foundation::RECT::default());
        // SAFETY: Cửa sổ thuộc luồng này, hai vùng ghi hợp lệ.
        let known = unsafe { GetCursorPos(&mut p).is_ok() && GetWindowRect(self.hwnd, &mut r).is_ok() };
        (known && self.scale > 0. && p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom)
            .then(|| ((p.x - r.left) as f32 / self.scale, (p.y - r.top) as f32 / self.scale))
    }

    /// Con trỏ ở mép nào của cửa sổ, để đổi cỡ.
    fn edge_at(&self) -> Option<Edge> {
        if self.zoomed || self.scale <= 0. {
            return None;
        }
        let (x, y) = self.pointer()?;
        let mut r = windows::Win32::Foundation::RECT::default();
        // SAFETY: Cửa sổ thuộc luồng này, vùng ghi hợp lệ.
        unsafe { GetWindowRect(self.hwnd, &mut r) }.ok()?;
        let (w, h) = (
            (r.right - r.left) as f32 / self.scale,
            (r.bottom - r.top) as f32 / self.scale,
        );
        edge_of((x, y), (w, h))
    }

    /// Bắt đầu đổi cỡ nếu con trỏ đang ở mép.
    fn grab_edge(&mut self) -> bool {
        let Some(edge) = self.edge_at() else { return false };
        let (mut from, mut rect) = (POINT::default(), windows::Win32::Foundation::RECT::default());
        // SAFETY: Cửa sổ thuộc luồng này, hai vùng ghi hợp lệ.
        let ok = unsafe { GetCursorPos(&mut from).is_ok() && GetWindowRect(self.hwnd, &mut rect).is_ok() };
        if ok {
            self.resize = Some(Resize { edge, from, rect });
        }
        ok
    }

    fn scroll_at(&self, y: f32) -> Option<Do> {
        let bar = self.scrollbar?;
        Some(Do::ScrollTo(
            ((y - bar.y) / bar.h.max(1.)).clamp(0., 1.) * self.max_scroll,
        ))
    }
}

fn edge_of((x, y): (f32, f32), (w, h): (f32, f32)) -> Option<Edge> {
    let side = |v: f32, len: f32, by: f32| match v {
        v if v < by => -1,
        v if v >= len - by => 1,
        _ => 0,
    };
    match (side(x, w, EDGE), side(y, h, EDGE)) {
        (0, 0) => None,
        // Gần góc thì kéo được cả hai chiều.
        (0, v) => Some((side(x, w, CORNER), v)),
        (v, 0) => Some((v, side(y, h, CORNER))),
        both => Some(both),
    }
}

/// Khung mới khi con trỏ dời đi `by` pixel. Cạnh đối diện đứng yên, kể cả khi đã nhỏ hết mức.
fn resized(r: windows::Win32::Foundation::RECT, edge: Edge, by: (i32, i32), min: (i32, i32)) -> [i32; 4] {
    let axis = |a: i32, b: i32, side: i8, by: i32, min: i32| match side {
        -1 => ((a + by).min(b - min), b),
        1 => (a, (b + by).max(a + min)),
        _ => (a, b),
    };
    let (x0, x1) = axis(r.left, r.right, edge.0, by.0, min.0);
    let (y0, y1) = axis(r.top, r.bottom, edge.1, by.1, min.1);
    [x0, y0, x1 - x0, y1 - y0]
}

/// Phím tắt giống File Explorer. Trả `None` thì để ô gõ và khung vẽ tự xử lý.
fn shortcut(ui: &Ui, vk: u16, ctrl: bool, shift: bool, alt: bool) -> Option<Do> {
    let is = |k: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY| vk == k.0;
    if ui.renaming || is(VK_ESCAPE) {
        return None;
    }
    if (ctrl && is(VK_F)) || is(VK_F3) {
        return Some(Do::FocusSearch);
    }
    if (ctrl && is(VK_L)) || (alt && is(VK_D)) || (is(VK_F4) && !alt) {
        return Some(Do::AddressEdit);
    }
    if is(VK_F11) {
        return Some(Do::Maximize);
    }
    if ctrl && !alt {
        match vk {
            _ if is(VK_T) => return Some(Do::TabNew(None)),
            _ if is(VK_N) && !shift => return Some(Do::TabNew(None)),
            _ if is(VK_W) => return Some(Do::TabClose(None)),
            _ if is(VK_TAB) => return Some(Do::TabNext { back: shift }),
            _ => {}
        }
    }
    if is(VK_F5) {
        return Some(Do::Reload);
    }
    if alt {
        return match vk {
            _ if is(VK_LEFT) => Some(Do::Back),
            _ if is(VK_RIGHT) => Some(Do::Forward),
            _ if is(VK_UP) => Some(Do::Up),
            _ if is(VK_P) => Some(Do::Pane),
            _ if is(VK_RETURN) => Some(Do::Properties),
            _ => None,
        };
    }
    if ui.menu {
        return None;
    }
    let step = |delta| Some(Do::MoveCursor { delta, shift });
    let side = |delta| Some(Do::MoveSide { delta, shift });
    let page = ui.page.max(1);
    match vk {
        _ if is(VK_UP) => step(-1),
        _ if is(VK_DOWN) => step(1),
        _ if is(VK_PRIOR) => step(-page),
        _ if is(VK_NEXT) => step(page),
        _ if ui.typing => None,
        _ if ctrl && is(VK_A) => Some(Do::SelectAll),
        _ if ctrl && shift && is(VK_C) => Some(Do::CopyPath),
        _ if ctrl && is(VK_Z) => Some(Do::Undo),
        _ if ctrl && is(VK_Y) => Some(Do::Redo),
        _ if is(VK_LEFT) => side(-1),
        _ if is(VK_RIGHT) => side(1),
        _ if is(VK_APPS) || (shift && is(VK_F10)) => {
            Some(Do::OpenMenu(if ui.picked { Menu::Item } else { Menu::Blank }))
        }
        _ if ctrl && is(VK_C) => Some(Do::Copy),
        _ if ctrl && is(VK_X) => Some(Do::Cut),
        _ if ctrl && is(VK_V) => Some(Do::Paste),
        _ if ctrl && shift && is(VK_N) => Some(Do::NewFolder),
        _ if is(VK_HOME) => Some(Do::Edge { last: false, shift }),
        _ if is(VK_END) => Some(Do::Edge { last: true, shift }),
        _ if is(VK_RETURN) => Some(Do::OpenSelected),
        _ if is(VK_BACK) => Some(Do::Back),
        _ if is(VK_F2) => Some(Do::RenameStart),
        // Xoá hẳn thì Windows luôn hỏi lại.
        _ if shift && is(VK_DELETE) => Some(Do::Delete),
        _ if is(VK_DELETE) => Some(Do::Trash),
        _ => None,
    }
}

fn raw_input(queue: &Arc<Queue>, ui: &Rc<RefCell<Ui>>, msg: u32, wp: usize, lp: isize) -> bool {
    let push = |what| queue.push(item(what));
    let at = |scale: f32| {
        let s = scale.max(0.5);
        ((lp & 0xffff) as i16 as f32 / s, ((lp >> 16) & 0xffff) as i16 as f32 / s)
    };
    match msg {
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let mut st = ui.borrow_mut();
            let (ctrl, shift) = modifiers();
            let what = shortcut(&st, wp as u16, ctrl, shift, down(VK_MENU));
            if wp == usize::from(VK_ESCAPE.0) {
                st.typing = false;
            }
            drop(st);
            let handled = what.is_some();
            what.map(push);
            handled
        }
        // Gõ chữ khi không ở trong ô nào: nhảy tới tên bắt đầu như vậy.
        WM_CHAR => {
            let st = ui.borrow();
            if st.typing || st.renaming {
                return false;
            }
            let c = char::from_u32(wp as u32).filter(|c| !c.is_control());
            if let Some(c) = c.filter(|_| !st.menu) {
                push(Do::TypeAhead(c));
            }
            true
        }
        WM_MOUSEWHEEL if modifiers().0 => {
            push(Do::LookStep(if (wp >> 16) as i16 > 0 { 1 } else { -1 }));
            true
        }
        WM_NCLBUTTONDBLCLK if wp == HTCAPTION as usize => {
            push(Do::Maximize);
            true
        }
        // Dải trên cùng là chỗ kéo cửa sổ, nên bấm vào mép ở đó thì tin tới bằng đường này.
        WM_NCLBUTTONDOWN => {
            let mut st = ui.borrow_mut();
            if !st.grab_edge() {
                return false;
            }
            let hwnd = st.hwnd;
            drop(st);
            // SAFETY: Giữ chuột trong lúc kéo mép của chính cửa sổ này.
            unsafe { SetCapture(hwnd) };
            true
        }
        WM_SETCURSOR => {
            let st = ui.borrow();
            let edge = st.resize.as_ref().map(|r| r.edge).or_else(|| st.edge_at());
            let shape = match edge {
                Some((x, y)) if x * y > 0 => IDC_SIZENWSE,
                Some((x, y)) if x * y < 0 => IDC_SIZENESW,
                Some((0, _)) => IDC_SIZENS,
                Some(_) => IDC_SIZEWE,
                None => return false,
            };
            // SAFETY: Con trỏ chuột có sẵn của hệ thống, không cần trả lại.
            unsafe {
                if let Ok(c) = LoadCursorW(None, shape) {
                    SetCursor(Some(c));
                }
            }
            true
        }
        // Hai nút bên hông chuột: lùi và tới.
        WM_XBUTTONDOWN => {
            push(if (wp >> 16) & 0xffff == 1 {
                Do::Back
            } else {
                Do::Forward
            });
            true
        }
        WM_LBUTTONDOWN => {
            let mut st = ui.borrow_mut();
            let (x, y) = at(st.scale);
            if st.grab_edge() {
                let hwnd = st.hwnd;
                drop(st);
                // SAFETY: Giữ chuột trong lúc kéo mép của chính cửa sổ này.
                unsafe { SetCapture(hwnd) };
                return true;
            }
            let inside = |r: &RectF, by: f32| x >= r.x - by && x <= r.x + r.w + by && y >= r.y && y <= r.y + r.h;
            st.typing = st.search.as_ref().is_some_and(|r| inside(r, 4.));
            let grab = !st.menu && st.max_scroll > 0. && st.scrollbar.as_ref().is_some_and(|r| inside(r, 2.));
            if !grab {
                let on_blank = !st.menu && inside(&st.list, 0.) && !st.cells.iter().any(|r| inside(r, 0.));
                if !on_blank {
                    return false;
                }
                st.marquee = Some(((x, y), false));
                let hwnd = st.hwnd;
                drop(st);
                // SAFETY: Giữ chuột trong lúc kéo chọn trên chính cửa sổ này.
                unsafe { SetCapture(hwnd) };
                return true;
            }
            st.dragging = true;
            let (hwnd, what) = (st.hwnd, st.scroll_at(y));
            drop(st);
            // SAFETY: Giữ chuột trong lúc kéo thanh cuộn trên chính cửa sổ này.
            unsafe { SetCapture(hwnd) };
            what.map(push);
            true
        }
        WM_MOUSEMOVE => {
            let mut st = ui.borrow_mut();
            if let Some(r) = &st.resize {
                let mut p = POINT::default();
                // SAFETY: Vùng ghi nằm trên stack.
                if unsafe { GetCursorPos(&mut p) }.is_err() {
                    return true;
                }
                let s = st.scale;
                let min = ((MIN_SIZE.0 * s) as i32, (MIN_SIZE.1 * s) as i32);
                let [x, y, w, h] = resized(r.rect, r.edge, (p.x - r.from.x, p.y - r.from.y), min);
                st.origin = Some((x, y));
                drop(st);
                push(Do::Resize(w as f32 / s, h as f32 / s));
                return true;
            }
            if let Some((from, started)) = st.marquee {
                let to = at(st.scale);
                if !started && (to.0 - from.0).hypot(to.1 - from.1) < DRAG_START {
                    return true;
                }
                st.marquee = Some((from, true));
                let (ox, oy) = (st.list.x, st.list.y);
                drop(st);
                push(Do::Marquee {
                    from: (from.0 - ox, from.1 - oy),
                    to: (to.0 - ox, to.1 - oy),
                    add: modifiers().0,
                });
                return true;
            }
            if !st.dragging {
                return false;
            }
            let what = st.scroll_at(at(st.scale).1);
            drop(st);
            what.map(push);
            true
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            let mut st = ui.borrow_mut();
            let sized = st.resize.take().is_some();
            let marquee = st.marquee.take();
            let dragged = std::mem::take(&mut st.dragging);
            drop(st);
            if let Some((_, started)) = marquee {
                // Chỉ bấm một cái vào chỗ trống thì bỏ chọn, như File Explorer.
                push(if started { Do::MarqueeEnd } else { Do::ClearSelection });
            }
            if !sized && !dragged && marquee.is_none() {
                return false;
            }
            if msg == WM_LBUTTONUP {
                // SAFETY: Nhả chuột sau khi kéo xong.
                let _ = unsafe { ReleaseCapture() };
            }
            msg == WM_LBUTTONUP
        }
        _ => false,
    }
}

impl Shell {
    pub(super) fn render_browse(&mut self) {
        let Some(asked) = self.app.browse.as_ref().map(|b| b.monitor) else {
            // Đóng là bỏ hẳn cửa sổ, để trả lại bộ nhớ vẽ của nó.
            self.browse_frames = Vec::new();
            self.browse = None;
            self.app.browse_size = None;
            return;
        };
        let Some(first) = window_monitor(asked, self.monitors.len()) else {
            return;
        };
        if self.browse.is_none() {
            let queue = self.queue.clone();
            match Win::window(&self.ui, khoalume_core::t!("Tệp", "Files"), move |x| {
                queue.push(super::item(x, Role::Browse, 0));
            }) {
                Ok(win) => {
                    let (queue, ui) = (self.queue.clone(), self.browse_ui.clone());
                    *ui.borrow_mut() = Ui {
                        hwnd: win.hwnd(),
                        ..Ui::default()
                    };
                    if let Err(e) = win.accept_own_files() {
                        self.files.log("files", &e.to_string());
                    }
                    win.raw_input(move |msg, wp, lp| raw_input(&queue, &ui, msg, wp, lp));
                    self.browse = Some(win);
                }
                Err(e) => {
                    diagnostics::record(&e);
                    return self.files.log("files", &e.to_string());
                }
            }
        }
        let Some(hwnd) = self.browse.as_ref().map(Win::hwnd) else {
            return;
        };
        let mon = self.monitor_of_hwnd(hwnd).unwrap_or(first);
        let (w, h) = view::browse::window_size(&self.cx(mon));
        if let Some(b) = &mut self.app.browse {
            let (_, list_h) = view::browse::list_bounds(h, b);
            if (b.viewport_h - list_h).abs() > 0.5 {
                b.set_viewport(list_h);
            }
        }
        let list = self
            .app
            .browse
            .as_ref()
            .map(|b| view::browse::list_rect(&self.cx(mon), b));
        if let (Some(b), Some(list)) = (&mut self.app.browse, list)
            && (b.viewport_w - list.w).abs() > 0.5
        {
            b.set_width(list.w);
        }
        let bring = std::mem::take(&mut self.app.browse_up);
        let (Some(win), Some(b)) = (&self.browse, &self.app.browse) else {
            return;
        };
        let opening = !win.is_visible();
        let screen = &self.monitors[if opening { first } else { mon }].screen;
        let mut scale = screen.info.scale;
        if opening {
            let (x, y, fit) = view::settings::window_placement(usable_rect(screen), scale, (w, h));
            scale = fit;
            win.origin(x, y, scale);
        }
        let cx = self.cx(mon);
        let frames = vec![frames::browse(&cx, b)];
        let bar = view::browse::scrollbar_rect(&cx, b);
        let list = view::browse::list_rect(&cx, b);
        let vw = b.window();
        let cells = (vw.start..vw.end)
            .map(|i| {
                let [x, y, w, h] = b.cell_rect(i);
                RectF {
                    x: list.x + x,
                    y: list.y + y,
                    w,
                    h,
                }
            })
            .collect();
        // Kéo mép trái hoặc mép trên thì góc cửa sổ dời theo, cùng lúc với cỡ mới.
        let moved = self.browse_ui.borrow_mut().origin.take();
        if let Some((x, y)) = moved.filter(|_| !opening) {
            win.origin(x, y, scale);
        }
        if self.browse_frames != frames {
            self.browse_frames.clone_from(&frames);
            if opening {
                win.set(frames);
            } else {
                win.rescale(scale, frames);
            }
        }
        {
            let mut ui = self.browse_ui.borrow_mut();
            ui.scale = scale;
            ui.scrollbar = Some(bar);
            ui.max_scroll = vw.max_scroll;
            ui.page = b.page_rows();
            ui.picked = !b.selected.is_empty();
            ui.zoomed = self.app.browse_zoomed;
            (ui.list, ui.cells) = (list, cells);
            ui.search = win.rect_of(Key::of("fw-search"));
            ui.renaming = b.rename.is_some() || b.address.is_some();
            ui.menu = b.menu.is_some();
        }
        if opening {
            win.visible(true);
        }
        if bring && !self.opt.check {
            win.bring();
            self.claim(win.hwnd());
        }
    }

    /// Chỗ nằm dưới con trỏ lúc thả tệp. `None` là thư mục đang xem.
    pub(super) fn browse_drop_spot(&self) -> Option<String> {
        let (x, y) = self.browse_ui.borrow().pointer()?;
        let b = self.app.browse.as_ref()?;
        let Some(Action::Browse(what)) = self.browse.as_ref()?.click_at(x, y) else {
            return None;
        };
        match what {
            Do::RowClick { path, .. } => b
                .entries
                .iter()
                .find(|e| e.dir && e.path == path)
                .map(|e| e.path.clone()),
            Do::Go(path) => Some(path),
            Do::TabPick(i) if i != b.tab => b.tabs.get(i).map(|t| t.path.clone()),
            _ => None,
        }
    }

    pub(super) fn browse_ask(&mut self, ask: Ask) {
        let src = &self.src.browse;
        match ask {
            Ask::List { seq, path } => src.list(seq, path),
            Ask::Find { seq, root, query } => src.find(seq, root, query),
            Ask::Stop { seq } => src.stop(seq),
            Ask::Places => src.places(),
            Ask::Preview { id, path } => {
                // Vừa đúng số pixel sẽ hiện: to hơn thì tốn bộ nhớ và răng cưa, nhỏ hơn thì mờ.
                let mon = self
                    .browse
                    .as_ref()
                    .and_then(|w| self.monitor_of_hwnd(w.hwnd()))
                    .unwrap_or(0);
                let (w, h) = view::browse::preview_box(&self.cx(mon));
                let scale = self.monitors.get(mon).map_or(1., |m| m.screen.info.scale);
                src.preview(id, path, (w.max(h) * scale).ceil().clamp(64., 1600.) as u32);
            }
            Ask::Pics { turn, paths, side } => {
                let mon = self
                    .browse
                    .as_ref()
                    .and_then(|w| self.monitor_of_hwnd(w.hwnd()))
                    .unwrap_or(0);
                let scale = self.monitors.get(mon).map_or(1., |m| m.screen.info.scale);
                src.pics(turn, paths, (side as f32 * scale).ceil() as u32);
            }
            Ask::OpenWith(path) => src.open_with(path),
            Ask::Properties(paths) => src.properties(paths),
            Ask::Native { paths, inside } => src.menu(paths, inside),
            Ask::Terminal(dir) => src.terminal(dir),
            Ask::Run(op) => src.run(op),
            Ask::Clip { paths, cut } => self.try_to("clipboard", desktop::copy_files(self.host, &paths, cut)),
            Ask::Paste { dir } => match desktop::clipboard_files(self.host) {
                Ok(Some((paths, cut))) => src.paste(paths, cut, dir),
                Ok(None) => {}
                Err(e) => self.files.log("clipboard", &e.to_string()),
            },
            Ask::Open(paths) => self.aside("file", move || {
                for p in &paths {
                    desktop::open_file(p.as_ref());
                }
                Ok::<_, std::io::Error>(())
            }),
            Ask::Explorer(path) => self.aside("file", move || {
                khoalume_platform::browse::open_in_explorer(&path);
                Ok::<_, std::io::Error>(())
            }),
            Ask::Toggle => {
                let Some(win) = &self.browse else { return };
                // SAFETY: Chỉ hỏi trạng thái cửa sổ thuộc luồng này.
                let front = unsafe { GetForegroundWindow() == win.hwnd() && !IsIconic(win.hwnd()).as_bool() };
                if front {
                    win.minimize();
                } else {
                    win.bring();
                    self.claim(win.hwnd());
                }
            }
            Ask::Minimize => {
                if let Some(win) = &self.browse {
                    win.minimize();
                }
            }
            Ask::Maximize => self.maximize(Role::Browse),
            // Khung đã dựng xong trước khi tới đây, nên ô gõ mới đã có mặt.
            Ask::Focus => {
                if let Some(win) = &self.browse {
                    self.browse_ui.borrow_mut().typing = true;
                    win.focus();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_never_reaches_the_files_while_typing() {
        let mut ui = Ui::default();
        assert_eq!(shortcut(&ui, VK_DELETE.0, false, false, false), Some(Do::Trash));
        assert_eq!(shortcut(&ui, VK_DELETE.0, false, true, false), Some(Do::Delete));
        ui.typing = true;
        assert_eq!(shortcut(&ui, VK_DELETE.0, false, false, false), None);
        assert_eq!(shortcut(&ui, VK_X.0, true, false, false), None);
        assert_eq!(shortcut(&ui, VK_F5.0, false, false, false), Some(Do::Reload));
        ui.renaming = true;
        assert_eq!(shortcut(&ui, VK_DOWN.0, false, false, false), None);
        let ui = Ui {
            menu: true,
            ..Ui::default()
        };
        assert_eq!(shortcut(&ui, VK_DELETE.0, false, false, false), None);
    }

    #[test]
    fn edges_resize_and_the_far_side_stays_put() {
        let size = (900., 600.);
        assert_eq!(edge_of((450., 300.), size), None);
        assert_eq!(edge_of((2., 300.), size), Some((-1, 0)));
        assert_eq!(edge_of((890., 598.), size), Some((1, 1)));
        assert_eq!(edge_of((897., 5.), size), Some((1, -1)));
        let r = windows::Win32::Foundation::RECT {
            left: 100,
            top: 50,
            right: 1000,
            bottom: 650,
        };
        assert_eq!(resized(r, (1, 1), (30, 40), (760, 480)), [100, 50, 930, 640]);
        assert_eq!(resized(r, (-1, 0), (500, 9), (760, 480)), [240, 50, 760, 600]);
        assert_eq!(resized(r, (0, -1), (0, -20), (760, 480)), [100, 30, 900, 620]);
    }
}
