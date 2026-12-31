//! Ba nút tròn vàng, xanh, đỏ thay cho nút thu nhỏ, phóng to và đóng của cửa sổ mọi chương trình.
//!
//! KhoaLume không chèn mã vào chương trình khác. Nó đặt một mảnh cửa sổ nhỏ ngay trên cụm nút gốc, tô bằng màu của thanh
//! tiêu đề sát bên rồi vẽ ba nút, và gửi đúng lệnh Windows vẫn gửi khi bấm nút gốc. Tắt đi hay thoát thì nút gốc lộ ra như cũ.
//! Cửa sổ chạy quyền cao hơn thì không nhận lệnh của KhoaLume, nên giữ nguyên nút gốc.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    ffi::c_void,
    mem::size_of,
    sync::{Once, mpsc},
    thread::{self, JoinHandle},
};

use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            LibraryLoader::GetModuleHandleW,
            Threading::*,
        },
        UI::{
            Accessibility::*,
            Controls::WM_MOUSELEAVE,
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent},
            WindowsAndMessaging::*,
        },
    },
    core::{Interface, PCWSTR, w},
};

mod floating;
const HOST: PCWSTR = w!("KhoaLume.Captions");
const COVER: PCWSTR = w!("KhoaLume.CaptionButtons");
/// `wparam` là cửa sổ, `lparam` là mã sự kiện.
const WM_CHANGED: u32 = WM_APP + 1;
/// Mã giờ hẹn chung. Giờ hẹn riêng của một cửa sổ dùng chính số của cửa sổ đó.
const TICK: usize = 1;
const TICK_MS: u32 = 1_000;
/// Windows đổi màu thanh tiêu đề dần dần, và hiệu ứng mở cửa sổ chạy chừng một phần tư giây.
const AFTER_MS: [u32; 3] = [60, 180, 450];

/// Cỡ ở 100%: đường kính, khoảng cách hai tâm, tâm nút cuối cách mép phải.
const DOT: f32 = 12.;
const PITCH: f32 = 24.;
const MARGIN: f32 = 20.;

const HANG_MS: u32 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    Minimize,
    Maximize,
    Close,
}

impl Button {
    fn color(self) -> [f32; 3] {
        match self {
            Self::Minimize => [254., 188., 46.],
            Self::Maximize => [40., 200., 64.],
            Self::Close => [255., 95., 87.],
        }
    }
}

/// Cụm nút gốc: khoảng cách tới mép phải và mép trên của khung nhìn thấy, để dời cửa sổ thì không phải dò lại.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Area {
    left: i32,
    right: i32,
    top: i32,
    h: i32,
    minimize: bool,
    maximize: bool,
}

impl Area {
    fn w(&self) -> i32 {
        self.left - self.right
    }

    fn buttons(&self) -> impl DoubleEndedIterator<Item = Button> + use<> {
        [
            self.minimize.then_some(Button::Minimize),
            self.maximize.then_some(Button::Maximize),
            Some(Button::Close),
        ]
        .into_iter()
        .flatten()
    }

    /// Tâm ngang của từng nút trong mảnh che, từ phải sang.
    fn spots(&self, scale: f32) -> impl Iterator<Item = (Button, f32)> + use<> {
        let edge = self.w() as f32 - MARGIN * scale;
        self.buttons()
            .rev()
            .enumerate()
            .map(move |(i, b)| (b, edge - i as f32 * PITCH * scale))
    }

    fn at(&self, scale: f32, x: f32) -> Option<Button> {
        let half = PITCH * scale * 0.5;
        self.spots(scale)
            .find(|&(b, c)| x >= c - half && (x < c + half || b == Button::Close))
            .map(|(b, _)| b)
    }
}

/// Những gì đổi thì phải dò lại cụm nút.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Shape {
    w: i32,
    h: i32,
    dpi: u32,
    zoomed: bool,
    style: i32,
}

struct Target {
    floating: floating::Layout,
    cover: HWND,
    shape: Option<Shape>,
    area: Option<Area>,
    /// Cột màu nền của thanh tiêu đề bên trái cụm nút.
    strip: Vec<u32>,
    radius: f32,
    painted: bool,
    hover: Option<Button>,
    pressed: Option<Button>,
    tid: u32,
    after: usize,
}

struct State {
    buttons: bool,
    floating: bool,
    host: HWND,
    only: Option<isize>,
    elevated: bool,
    targets: HashMap<isize, Target>,
    refused: HashSet<isize>,
    moves: HashMap<u32, HWINEVENTHOOK>,
    front: isize,
    ui: Option<IUIAutomation2>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static HOST_HWND: RefCell<HWND> = const { RefCell::new(HWND(std::ptr::null_mut())) };
    /// Cửa sổ đang có tin dời chờ xử lý, để kéo nhanh không dồn hàng trăm tin.
    static MOVING: RefCell<HashSet<isize>> = RefCell::new(HashSet::new());
}

/// Giữ giá trị này thì các nút tròn còn hiện.
pub struct Captions {
    thread: Option<(u32, JoinHandle<()>)>,
}

impl Captions {
    pub fn configured(buttons: bool, floating: bool) -> Option<Self> {
        (buttons || floating).then(|| Self::watch(None, buttons, floating))
    }

    fn watch(only: Option<isize>, buttons: bool, floating: bool) -> Self {
        let (tx, rx) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("captions".into())
            .spawn(move || run(only, buttons, floating, tx))
            .ok();
        let tid = rx.recv().unwrap_or_default();
        Self {
            thread: thread.map(|t| (tid, t)),
        }
    }
}

impl Drop for Captions {
    fn drop(&mut self) {
        if let Some((tid, thread)) = self.thread.take() {
            // SAFETY: Nhờ vòng tin của luồng do chính đối tượng này mở tự thoát.
            unsafe {
                let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
            }
            let _ = thread.join();
        }
    }
}

fn run(only: Option<isize>, buttons: bool, floating: bool, ready: mpsc::SyncSender<u32>) {
    let _com = crate::icons::ComGuard::init();
    let host = window(HOST, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE);
    // SAFETY: Chỉ đọc số của luồng hiện tại, hàng đợi tin đã có vì luồng vừa tạo cửa sổ.
    let _ = ready.send(unsafe { GetCurrentThreadId() });
    if host.is_invalid() {
        return;
    }
    HOST_HWND.set(host);
    // SAFETY: Mã tiến trình hiện tại luôn hợp lệ.
    let elevated = elevated(unsafe { GetCurrentProcessId() }).unwrap_or(false);
    STATE.set(Some(State {
        buttons,
        floating,
        host,
        only,
        elevated,
        targets: HashMap::new(),
        refused: HashSet::new(),
        moves: HashMap::new(),
        front: 0,
        ui: None,
    }));
    let hooks: Vec<_> = [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        (EVENT_OBJECT_DESTROY, EVENT_OBJECT_REORDER),
        (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
    ]
    .into_iter()
    .map(|(a, b)| hook(a, b, 0))
    .collect();
    let mut found: Vec<isize> = Vec::new();
    let mut msg = MSG::default();
    // SAFETY: `collect` chỉ ghi vào `found` trong lúc `EnumWindows` chạy. Vòng tin chuẩn trên cửa sổ của luồng này.
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&raw mut found as isize));
        for hwnd in found {
            let _ = PostMessageW(
                Some(host),
                WM_CHANGED,
                WPARAM(hwnd as usize),
                LPARAM(EVENT_OBJECT_SHOW as isize),
            );
        }
        SetTimer(Some(host), TICK, TICK_MS, None);
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            DispatchMessageW(&msg);
        }
    }
    let state = STATE.take();
    // SAFETY: Gỡ hook và huỷ cửa sổ do chính luồng này tạo.
    unsafe {
        for h in hooks {
            let _ = UnhookWinEvent(h);
        }
        if let Some(state) = state {
            for h in state.moves.into_values() {
                let _ = UnhookWinEvent(h);
            }
            for (id, mut t) in state.targets {
                let hwnd = HWND(id as *mut c_void);
                if GetWindowThreadProcessId(hwnd, None) == t.tid {
                    t.floating.restore(hwnd);
                }
                let _ = DestroyWindow(t.cover);
            }
        }
        let _ = DestroyWindow(host);
    }
}

fn hook(first: u32, last: u32, tid: u32) -> HWINEVENTHOOK {
    let flags = WINEVENT_OUTOFCONTEXT;
    // SAFETY: Hook ngoài tiến trình, gọi về trong vòng tin của luồng này, không chèn DLL vào đâu.
    unsafe { SetWinEventHook(first, last, None, Some(changed), 0, tid, flags) }
}

unsafe extern "system" fn collect(hwnd: HWND, out: LPARAM) -> windows::core::BOOL {
    // SAFETY: `out` là `Vec` của `run`, sống suốt lần gọi `EnumWindows`.
    unsafe { (*(out.0 as *mut Vec<isize>)).push(hwnd.0 as isize) };
    true.into()
}

unsafe extern "system" fn changed(_: HWINEVENTHOOK, event: u32, hwnd: HWND, object: i32, child: i32, _: u32, _: u32) {
    let host = HOST_HWND.with_borrow(|h| *h);
    let id = hwnd.0 as isize;
    if event == EVENT_OBJECT_REORDER {
        // SAFETY: Chỉ so sánh với cửa sổ nền của Windows.
        if hwnd != unsafe { GetDesktopWindow() } {
            return;
        }
    } else if hwnd.is_invalid() || object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 {
        return;
    }
    if matches!(event, EVENT_OBJECT_LOCATIONCHANGE | EVENT_OBJECT_REORDER) {
        let key = if event == EVENT_OBJECT_REORDER { 0 } else { id };
        if !MOVING.with_borrow_mut(|m| m.insert(key)) {
            return;
        }
    }
    // SAFETY: Gửi tin không chờ tới cửa sổ của chính luồng này.
    unsafe {
        let _ = PostMessageW(Some(host), WM_CHANGED, WPARAM(id as usize), LPARAM(event as isize));
    }
}

fn window(class: PCWSTR, ex: WINDOW_EX_STYLE) -> HWND {
    static ONCE: Once = Once::new();
    // SAFETY: Đăng ký hai lớp cửa sổ một lần rồi tạo cửa sổ ẩn trên luồng này.
    unsafe {
        let Ok(inst) = GetModuleHandleW(None) else {
            return HWND::default();
        };
        ONCE.call_once(|| {
            for (name, proc) in [
                (HOST, host_proc as unsafe extern "system" fn(_, _, _, _) -> _),
                (COVER, cover_proc),
            ] {
                RegisterClassW(&WNDCLASSW {
                    lpfnWndProc: Some(proc),
                    hInstance: inst.into(),
                    lpszClassName: name,
                    hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                    ..Default::default()
                });
            }
        });
        CreateWindowExW(
            ex,
            class,
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(inst.into()),
            None,
        )
        .unwrap_or_default()
    }
}

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let with = |f: &mut dyn FnMut(&mut State)| {
        STATE.with(|s| {
            if let Ok(mut s) = s.try_borrow_mut()
                && let Some(s) = s.as_mut()
            {
                f(s);
            }
        });
    };
    match msg {
        WM_CHANGED => with(&mut |s| s.changed(w.0 as isize, l.0 as u32)),
        WM_TIMER if w.0 == TICK => with(&mut |s| s.tick()),
        WM_TIMER => {
            // SAFETY: Giờ hẹn của chính cửa sổ này.
            unsafe {
                let _ = KillTimer(Some(hwnd), w.0);
            }
            with(&mut |s| s.again(w.0 as isize));
        }
        // SAFETY: Tin khác do Windows xử lý.
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    LRESULT(0)
}

unsafe extern "system" fn cover_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    if matches!(
        msg,
        WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CAPTURECHANGED
    ) {
        let x = (l.0 & 0xffff) as i16 as f32;
        let y = ((l.0 >> 16) & 0xffff) as i16 as f32;
        // Việc gửi cho cửa sổ khác làm sau khi trả `STATE`, vì nó có thể gọi lại hàm này.
        let todo = STATE.with(|s| s.try_borrow_mut().ok()?.as_mut()?.mouse(hwnd, msg, x, y));
        if let Some((target, what)) = todo {
            act(target, what);
        }
        return LRESULT(0);
    }
    // SAFETY: Tin khác do Windows xử lý.
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

/// Bấm vào `None` là bấm chỗ trống giữa các nút, tức là nắm thanh tiêu đề.
fn act(target: HWND, what: Option<Button>) {
    // SAFETY: Chỉ gửi không chờ các lệnh mà nút gốc vẫn gửi. Cửa sổ đã đóng thì lệnh hỏng và bị bỏ qua.
    unsafe {
        let command = match what {
            None => {
                let _ = ReleaseCapture();
                let _ = SetForegroundWindow(target);
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let at = LPARAM(((p.y as u16 as isize) << 16) | p.x as u16 as isize);
                let _ = PostMessageW(Some(target), WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), at);
                return;
            }
            Some(Button::Minimize) => SC_MINIMIZE,
            Some(Button::Maximize) => {
                let _ = SetForegroundWindow(target);
                if IsZoomed(target).as_bool() {
                    SC_RESTORE
                } else {
                    SC_MAXIMIZE
                }
            }
            Some(Button::Close) => SC_CLOSE,
        };
        let _ = PostMessageW(Some(target), WM_SYSCOMMAND, WPARAM(command as usize), LPARAM(0));
    }
}

fn elevated(pid: u32) -> Option<bool> {
    // SAFETY: Mở quyền đọc tối thiểu, bộ đệm đúng cỡ, đóng cả hai handle trước khi trả về.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut token = HANDLE::default();
        let opened = OpenProcessToken(process, TOKEN_QUERY, &mut token);
        let _ = CloseHandle(process);
        opened.ok()?;
        let mut info = TOKEN_ELEVATION::default();
        let mut len = 0;
        let read = GetTokenInformation(
            token,
            TokenElevation,
            Some((&raw mut info).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        );
        let _ = CloseHandle(token);
        read.ok()?;
        Some(info.TokenIsElevated != 0)
    }
}

fn attribute<T: Default>(hwnd: HWND, what: DWMWINDOWATTRIBUTE) -> Option<T> {
    let mut value = T::default();
    // SAFETY: Bộ đệm đúng cỡ của kiểu mà nơi gọi chọn theo tài liệu của thuộc tính.
    unsafe { DwmGetWindowAttribute(hwnd, what, (&raw mut value).cast::<c_void>(), size_of::<T>() as u32) }.ok()?;
    Some(value)
}

fn style(hwnd: HWND, what: WINDOW_LONG_PTR_INDEX) -> i32 {
    // SAFETY: Chỉ đọc kiểu cửa sổ, cửa sổ đã mất thì trả 0.
    unsafe { GetWindowLongPtrW(hwnd, what) as i32 }
}

fn same_root(hwnd: HWND, x: i32, y: i32) -> bool {
    // SAFETY: Chỉ hỏi cửa sổ nào đang nằm ở điểm này.
    unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) == hwnd }
}

/// Hỏi chính cửa sổ xem điểm này là nút nào. `None` là nó không trả lời kịp.
fn hit(hwnd: HWND, x: i32, y: i32) -> Option<u32> {
    let at = LPARAM(((y as u16 as isize) << 16) | x as u16 as isize);
    let mut answer = 0usize;
    // SAFETY: Có hạn chờ và bỏ ngay nếu cửa sổ đang treo.
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_NCHITTEST,
            WPARAM(0),
            at,
            SMTO_ABORTIFHUNG,
            HANG_MS,
            Some(&mut answer),
        )
    };
    (ok.0 != 0).then_some(answer as u32)
}

/// Tìm cụm nút bằng cách hỏi cửa sổ, rồi bù bằng chỗ Windows tự vẽ nút.
fn probe(hwnd: HWND, frame: RECT, scale: f32, border: i32) -> Option<Area> {
    let px = |v: f32| (v * scale).round() as i32;
    let style = style(hwnd, GWL_STYLE) as u32;
    let y = frame.top + px(14.);
    let step = px(6.).max(1);
    let (mut left, mut close) = (None::<i32>, None::<i32>);
    let (mut minimize, mut maximize) = (false, false);
    let mut x = frame.right - border - 2;
    while x > (frame.right - px(260.)).max(frame.left) {
        match hit(hwnd, x, y)? {
            HTCLOSE => close = Some(x),
            HTMINBUTTON => minimize = true,
            HTMAXBUTTON => maximize = true,
            _ if left.is_some() => break,
            _ => {
                x -= step;
                continue;
            }
        }
        left = Some(x);
        x -= step;
    }
    let mut bottom = frame.top + px(30.);
    if let (Some(at), Some(mid)) = (left.as_mut(), close) {
        while *at > frame.left && matches!(hit(hwnd, *at - 1, y)?, HTCLOSE | HTMINBUTTON | HTMAXBUTTON) {
            *at -= 1;
        }
        bottom = y;
        while bottom < frame.top + px(64.) && hit(hwnd, mid, bottom)? == HTCLOSE {
            bottom += 1;
        }
    }
    if close.is_none() {
        left = None;
    }
    let mut rect = RECT::default();
    // SAFETY: Chỉ đọc khung của cửa sổ.
    unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
    let drawn: RECT = attribute(hwnd, DWMWA_CAPTION_BUTTON_BOUNDS).unwrap_or_default();
    if drawn.right > drawn.left && style & WS_CAPTION.0 == WS_CAPTION.0 && (left.is_some() || style & WS_SYSMENU.0 != 0)
    {
        let at = rect.left + drawn.left;
        let low = rect.top + drawn.bottom;
        if at < frame.right && at > frame.right - px(260.) && low > frame.top {
            if left.is_none() {
                minimize = style & WS_MINIMIZEBOX.0 != 0;
                maximize = style & WS_MAXIMIZEBOX.0 != 0;
                bottom = low;
            }
            left = Some(left.map_or(at, |l| l.min(at)));
            bottom = bottom.max(low);
        }
    }
    area(frame, border, left?, bottom, minimize, maximize)
}

fn area(frame: RECT, border: i32, left: i32, bottom: i32, minimize: bool, maximize: bool) -> Option<Area> {
    let area = Area {
        left: frame.right - left,
        right: border,
        top: border,
        h: bottom - frame.top - border,
        minimize,
        maximize,
    };
    (area.w() >= 16 && area.h >= 16).then_some(area)
}

/// Chương trình tự vẽ nút mà không báo cho Windows: nhờ cây trợ năng tìm các nút liền nhau ở góc trên phải.
fn probe_drawn(ui: &IUIAutomation2, hwnd: HWND, frame: RECT, scale: f32, border: i32) -> Option<Area> {
    let px = |v: f32| (v * scale).round() as i32;
    let style = style(hwnd, GWL_STYLE) as u32;
    let y = frame.top + px(14.);
    let button = |x: i32| {
        if !same_root(hwnd, x, y) {
            return None;
        }
        // SAFETY: Đối tượng COM của luồng này, có hạn chờ, chỉ đọc loại và khung.
        let r = unsafe {
            let e = ui.ElementFromPoint(POINT { x, y }).ok()?;
            if e.CurrentControlType().ok()? != UIA_ButtonControlTypeId {
                return None;
            }
            e.CurrentBoundingRectangle().ok()?
        };
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        ((px(20.)..=px(80.)).contains(&w) && h >= px(16.) && h <= px(64.) && r.left <= x && x < r.right).then_some(r)
    };
    let close = button(frame.right - px(16.))?;
    if frame.right - close.right > px(12.) {
        return None;
    }
    let w = close.right - close.left;
    let mut row = vec![close];
    for _ in 0..2 {
        let next = row[row.len() - 1];
        match button(next.left - w / 2) {
            Some(r) if (r.right - next.left).abs() <= px(6.) && (r.right - r.left - w).abs() <= px(6.) => row.push(r),
            _ => break,
        }
    }
    let boxes = usize::from(style & WS_MINIMIZEBOX.0 != 0) + usize::from(style & WS_MAXIMIZEBOX.0 != 0);
    // Chưa thấy đủ nút thì có thể cây trợ năng còn đang dựng. Thà để nút gốc còn hơn che nhầm.
    if row.len() != boxes + 1 {
        return None;
    }
    let left = row.iter().map(|r| r.left).min()?;
    area(
        frame,
        border,
        left,
        close.bottom,
        style & WS_MINIMIZEBOX.0 != 0,
        style & WS_MAXIMIZEBOX.0 != 0,
    )
}

impl State {
    /// Cửa sổ có nút để thay và nghe lệnh của KhoaLume.
    fn wants(&self, hwnd: HWND) -> bool {
        // SAFETY: Chỉ đọc trạng thái cửa sổ, `pid` là vùng ghi hợp lệ.
        unsafe {
            if self.only.is_some_and(|h| h != hwnd.0 as isize)
                || !IsWindowVisible(hwnd).as_bool()
                || GetAncestor(hwnd, GA_ROOT) != hwnd
            {
                return false;
            }
            let (style, ex) = (style(hwnd, GWL_STYLE) as u32, style(hwnd, GWL_EXSTYLE) as u32);
            // Electron and other custom title bars often have no system menu.
            let layout_only = self.floating && floating::eligible(style);
            if (!layout_only && style & WS_SYSMENU.0 == 0) || ex & (WS_EX_TOOLWINDOW | WS_EX_LAYOUTRTL).0 != 0 {
                return false;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if self.only.is_some() {
                return true;
            }
            pid != GetCurrentProcessId() && (self.elevated || elevated(pid) == Some(false))
        }
    }

    fn changed(&mut self, id: isize, event: u32) {
        let hwnd = HWND(id as *mut c_void);
        match event {
            EVENT_OBJECT_REORDER => {
                MOVING.with_borrow_mut(|m| m.remove(&0));
                self.restack();
            }
            EVENT_OBJECT_DESTROY => self.forget(id),
            EVENT_OBJECT_HIDE | EVENT_OBJECT_CLOAKED | EVENT_SYSTEM_MINIMIZESTART => self.hide(id),
            EVENT_OBJECT_LOCATIONCHANGE => {
                MOVING.with_borrow_mut(|m| m.remove(&id));
                self.update(id, false);
            }
            EVENT_SYSTEM_FOREGROUND => {
                let old = std::mem::replace(&mut self.front, id);
                self.add(hwnd);
                self.restack();
                for w in [old, id] {
                    self.settle(w);
                }
            }
            _ => {
                self.add(hwnd);
                self.settle(id);
            }
        }
    }

    fn add(&mut self, hwnd: HWND) {
        let id = hwnd.0 as isize;
        if self.targets.contains_key(&id) || self.refused.contains(&id) || !self.wants(hwnd) {
            return;
        }
        let cover = window(COVER, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED);
        if cover.is_invalid() {
            return;
        }
        // SAFETY: Chỉ đọc luồng của cửa sổ.
        let tid = unsafe { GetWindowThreadProcessId(hwnd, None) };
        self.moves
            .entry(tid)
            .or_insert_with(|| hook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, tid));
        self.targets.insert(
            id,
            Target {
                floating: Default::default(),
                cover,
                shape: None,
                area: None,
                strip: Vec::new(),
                radius: 0.,
                painted: false,
                hover: None,
                pressed: None,
                tid,
                after: 0,
            },
        );
    }

    fn forget(&mut self, id: isize) {
        self.refused.remove(&id);
        let Some(t) = self.targets.remove(&id) else { return };
        // SAFETY: Huỷ mảnh che, giờ hẹn và hook do chính luồng này tạo.
        unsafe {
            let _ = KillTimer(Some(self.host), id as usize);
            let _ = DestroyWindow(t.cover);
            if !self.targets.values().any(|o| o.tid == t.tid)
                && let Some(h) = self.moves.remove(&t.tid)
            {
                let _ = UnhookWinEvent(h);
            }
        }
    }

    fn hide(&self, id: isize) {
        if let Some(t) = self.targets.get(&id) {
            // SAFETY: Mảnh che thuộc luồng này.
            unsafe {
                let _ = ShowWindow(t.cover, SW_HIDE);
            }
        }
    }

    /// Xem lại cửa sổ vài lần trong nửa giây tới, cho tới khi hiệu ứng của Windows chạy xong.
    fn settle(&mut self, id: isize) {
        if let Some(t) = self.targets.get_mut(&id) {
            t.after = 0;
            self.wait(id);
        }
    }

    fn wait(&self, id: isize) {
        if let Some(ms) = self.targets.get(&id).and_then(|t| AFTER_MS.get(t.after)) {
            // SAFETY: Giờ hẹn trên cửa sổ của luồng này.
            unsafe {
                SetTimer(Some(self.host), id as usize, *ms, None);
            }
        }
    }

    fn again(&mut self, id: isize) {
        if let Some(t) = self.targets.get_mut(&id) {
            t.after += 1;
            if t.area.is_none() {
                t.shape = None;
            }
        }
        self.update(id, true);
        self.wait(id);
    }

    fn tick(&mut self) {
        // SAFETY: Chỉ hỏi cửa sổ đang ở trước.
        self.front = unsafe { GetForegroundWindow() }.0 as isize;
        self.update(self.front, true);
        if self.floating {
            let zoomed: Vec<_> = self
                .targets
                .keys()
                .copied()
                .filter(|&id| {
                    id != self.front
                        && (self.targets[&id].floating.active()
                            || unsafe { IsZoomed(HWND(id as *mut c_void)).as_bool() })
                })
                .collect();
            for id in zoomed {
                self.update(id, false);
            }
        }
        self.restack();
    }

    fn restack(&self) {
        for (&id, t) in &self.targets {
            // SAFETY: Chỉ đọc trạng thái mảnh che của luồng này.
            if unsafe { IsWindowVisible(t.cover) }.as_bool() {
                over(t.cover, HWND(id as *mut c_void));
            }
        }
    }

    fn update(&mut self, id: isize, look: bool) {
        let hwnd = HWND(id as *mut c_void);
        if !self.targets.contains_key(&id) {
            return;
        }
        // SAFETY: Chỉ đọc trạng thái cửa sổ.
        let (alive, away, dpi, zoomed) = unsafe {
            (
                IsWindow(Some(hwnd)).as_bool(),
                IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool(),
                GetDpiForWindow(hwnd).max(96),
                IsZoomed(hwnd).as_bool(),
            )
        };
        if !alive {
            return self.forget(id);
        }
        if away || attribute::<u32>(hwnd, DWMWA_CLOAKED).unwrap_or(0) != 0 {
            return self.hide(id);
        }
        let Some(mut frame) = attribute::<RECT>(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS) else {
            return self.hide(id);
        };
        let scale = dpi as f32 / 96.;
        let mut radius = None;
        if self.floating {
            let t = self.targets.get_mut(&id).expect("tracked window");
            if let Some((visible, r)) = t.floating.update(hwnd, zoomed, scale) {
                frame = visible;
                radius = Some(r as f32);
            }
        }
        if !self.buttons || style(hwnd, GWL_STYLE) as u32 & WS_SYSMENU.0 == 0 {
            return self.hide(id);
        }
        let shape = Shape {
            w: frame.right - frame.left,
            h: frame.bottom - frame.top,
            dpi,
            zoomed,
            style: style(hwnd, GWL_STYLE),
        };
        let border = i32::from(!zoomed);
        let old = self.targets[&id].shape;
        if old != Some(shape) {
            // Kéo mép chỉ đổi cỡ thì cụm nút vẫn bám góc phải, dò một lần sau cùng là đủ.
            let resized = old.is_some_and(|o| {
                Shape {
                    w: shape.w,
                    h: shape.h,
                    ..o
                } == shape
            });
            if !(resized && !look && self.targets[&id].area.is_some()) {
                let mut area = probe(hwnd, frame, scale, border);
                if area.is_none() && shape.style as u32 & WS_MINIMIZEBOX.0 != 0 && self.front == id && look {
                    self.ui = self.ui.take().or_else(automation);
                    area = self
                        .ui
                        .as_ref()
                        .and_then(|ui| probe_drawn(ui, hwnd, frame, scale, border));
                }
                // SAFETY: Chỉ hỏi cửa sổ có đang được ghim vào mép không.
                let square = zoomed || unsafe { IsWindowArranged(hwnd) }.as_bool();
                let corner = attribute::<i32>(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE).unwrap_or(0);
                let t = self.targets.get_mut(&id).expect("vừa kiểm tra");
                t.radius = radius.unwrap_or(match corner {
                    _ if square => 0.,
                    1 => 0.,
                    3 => 4. * scale,
                    _ => 8. * scale,
                });
                t.shape = Some(shape);
                if t.area != area {
                    t.area = area;
                    t.strip.clear();
                    t.painted = false;
                }
                if !look {
                    t.after = 0;
                    self.wait(id);
                }
            }
        }
        let t = self.targets.get_mut(&id).expect("vừa kiểm tra");
        let Some(area) = t.area else {
            return self.hide(id);
        };
        let (x, y) = (frame.right - area.left, frame.top + area.top);
        if (look || t.strip.is_empty())
            && same_root(hwnd, x - 2, y + area.h / 2)
            && let Some(strip) = title_strip(hwnd, frame.left, x - 1, y, area.h, scale)
            && t.strip != strip
        {
            t.strip = strip;
            t.painted = false;
        }
        if t.strip.is_empty() {
            return self.hide(id);
        }
        if !t.painted {
            t.painted = present(t, area, scale);
        }
        // SAFETY: Dời mảnh che của luồng này, không đổi cửa sổ đang nhận phím.
        unsafe {
            let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW;
            let _ = SetWindowPos(t.cover, None, x, y, 0, 0, flags);
        }
        over(t.cover, hwnd);
    }

    fn mouse(&mut self, cover: HWND, msg: u32, x: f32, y: f32) -> Option<(HWND, Option<Button>)> {
        let (&id, t) = self.targets.iter_mut().find(|(_, t)| t.cover == cover)?;
        let target = HWND(id as *mut c_void);
        let area = t.area?;
        let scale = t.shape?.dpi as f32 / 96.;
        let inside = y >= 0. && y < area.h as f32 && x < area.w() as f32;
        let under = inside.then(|| area.at(scale, x)).flatten();
        let mut todo = None;
        let (was, held) = (t.hover, t.pressed);
        match msg {
            WM_LBUTTONDOWN => {
                t.pressed = under;
                if under.is_none() {
                    todo = Some((target, None));
                } else {
                    // SAFETY: Giữ chuột cho mảnh che của luồng này tới khi thả.
                    unsafe { SetCapture(cover) };
                }
            }
            WM_LBUTTONUP => {
                if let Some(b) = t.pressed.take() {
                    if under == Some(b) {
                        todo = Some((target, Some(b)));
                    }
                    // SAFETY: Trả chuột đã giữ ở trên. `WM_CAPTURECHANGED` tới lúc `STATE` đang bận nên bị bỏ qua.
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                }
            }
            WM_CAPTURECHANGED => t.pressed = None,
            _ => {}
        }
        if msg == WM_MOUSELEAVE {
            t.hover = None;
        } else if msg != WM_CAPTURECHANGED {
            t.hover = under;
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: cover,
                dwHoverTime: 0,
            };
            // SAFETY: Cấu trúc đúng cỡ, cửa sổ thuộc luồng này.
            unsafe {
                let _ = TrackMouseEvent(&mut track);
            }
        }
        if (t.hover, t.pressed) != (was, held) {
            t.painted = present(t, area, scale);
        }
        todo
    }
}

fn automation() -> Option<IUIAutomation2> {
    // SAFETY: COM đã khởi tạo trên luồng này, đối tượng không rời luồng.
    unsafe {
        let ui: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
        ui.SetConnectionTimeout(400).ok()?;
        ui.SetTransactionTimeout(400).ok()?;
        ui.cast().ok()
    }
}

/// Đặt mảnh che ngay trên cửa sổ của nó, để cửa sổ khác che được cả hai.
fn over(cover: HWND, target: HWND) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: Chỉ đổi thứ tự của mảnh che thuộc luồng này.
    unsafe {
        let above = GetWindow(target, GW_HWNDPREV).unwrap_or_default();
        if above == cover {
            return;
        }
        let after = if above.is_invalid() { HWND_TOP } else { above };
        let _ = SetWindowPos(cover, Some(after), 0, 0, 0, 0, flags);
        let top = |h| style(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
        if top(cover) && !top(target) {
            let _ = SetWindowPos(cover, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
        }
    }
}

/// Bộ nhớ ảnh 32 bit, hàng đầu ở trên, tự trả khi xong.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    len: usize,
}

impl Canvas {
    fn new(w: i32, h: i32) -> Option<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: Ảnh và DC bộ nhớ do hàm này tạo, `Drop` trả lại cả hai.
        unsafe {
            let dc = CreateCompatibleDC(None);
            let Ok(bitmap) = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            let old = SelectObject(dc, bitmap.into());
            Some(Self {
                dc,
                bitmap,
                old,
                bits: bits.cast(),
                len: (w * h) as usize,
            })
        }
    }

    fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: Windows cấp đúng `len` điểm ảnh, sống cùng `self`, và không ai khác giữ con trỏ này.
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.len)
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: Trả những gì `new` đã tạo.
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Tìm nền thanh tiêu đề trong chừng này ở 100%, và cách nhau bao nhiêu thì thử một cột.
const REACH: f32 = 220.;
const STRIDE: f32 = 6.;

/// Nền của thanh tiêu đề bên trái cụm nút. Cột sát nút có thể cắt qua thẻ hay nút của chương trình (Chrome), nên xem
/// cả một dải rồi lấy cột trống nhất.
fn title_strip(hwnd: HWND, left: i32, right: i32, y: i32, h: i32, scale: f32) -> Option<Vec<u32>> {
    let w = ((REACH * scale) as i32).min(right - left - 8).max(1);
    let px = sample(right - w, y, w, h)?;
    let step = ((STRIDE * scale) as usize).max(1);
    let columns = (0..w as usize)
        .rev()
        .step_by(step)
        // Chỗ đang bị cửa sổ khác che thì không phải màu của cửa sổ này.
        .filter(|&x| same_root(hwnd, right - w + x as i32, y + h / 2))
        .map(|x| px.iter().skip(x).step_by(w as usize).copied().collect());
    plainest(columns)
}

/// Hai màu khác nhau rõ. Nền kính của Windows đổi rất nhẹ giữa các hàng nên không tính.
fn differs(a: u32, b: u32) -> bool {
    [16, 8, 0].iter().any(|s| (a >> s & 0xff).abs_diff(b >> s & 0xff) > 8)
}

/// Cột ít lần đổi màu nhất. Bằng nhau thì lấy cột giữ màu đầu lâu hơn: cột cắt qua một thẻ đổi màu sớm hơn nền.
/// Vẫn bằng thì lấy cột gần cụm nút nhất, tức là cột tới trước.
fn plainest(columns: impl Iterator<Item = Vec<u32>>) -> Option<Vec<u32>> {
    let mut best: Option<(usize, usize, Vec<u32>)> = None;
    for column in columns {
        let mut turns = (1..column.len()).filter(|&i| differs(column[i - 1], column[i]));
        let first = turns.next().unwrap_or(column.len());
        let count = turns.count() + usize::from(first < column.len());
        if best
            .as_ref()
            .is_none_or(|(c, f, _)| count < *c || (count == *c && first > f + 2))
        {
            best = Some((count, first, column));
        }
    }
    best.map(|b| mend(b.2))
}

/// Bỏ các đoạn khác màu nằm giữa hai đoạn cùng màu: đó là một vật trên thanh tiêu đề, không phải nền.
fn mend(mut column: Vec<u32>) -> Vec<u32> {
    let mut i = 1;
    while i < column.len() {
        let base = column[i - 1];
        if differs(base, column[i])
            && let Some(back) = (i + 1..column.len()).find(|&j| !differs(base, column[j]))
        {
            column[i..back].fill(base);
            i = back;
        }
        i += 1;
    }
    column
}

/// Màu đang hiện trên màn hình của một vùng.
fn sample(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u32>> {
    let mut canvas = Canvas::new(w, h)?;
    // SAFETY: Mượn DC màn hình rồi trả ngay, chép vào ảnh đúng cỡ.
    let copied = unsafe {
        let screen = GetDC(None);
        let copied = BitBlt(canvas.dc, 0, 0, w, h, Some(screen), x, y, SRCCOPY);
        ReleaseDC(None, screen);
        copied
    };
    copied.ok()?;
    Some(canvas.pixels().iter().map(|p| p | 0xff00_0000).collect())
}

fn present(t: &Target, area: Area, scale: f32) -> bool {
    let (w, h) = (area.w(), area.h);
    let Some(mut canvas) = Canvas::new(w, h) else {
        return false;
    };
    canvas
        .pixels()
        .copy_from_slice(&paint(&area, scale, &t.strip, t.radius, t.hover, t.pressed));
    let size = SIZE { cx: w, cy: h };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let from = POINT::default();
    // SAFETY: Mảnh che thuộc luồng này, ảnh nguồn còn sống tới khi hàm trả về.
    unsafe {
        UpdateLayeredWindow(
            t.cover,
            None,
            None,
            Some(&size),
            Some(canvas.dc),
            Some(&from),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        )
    }
    .is_ok()
}

/// Vẽ cả mảnh che, màu đã nhân sẵn độ trong.
fn paint(
    area: &Area,
    scale: f32,
    strip: &[u32],
    radius: f32,
    hover: Option<Button>,
    pressed: Option<Button>,
) -> Vec<u32> {
    let (w, h) = (area.w() as usize, area.h as usize);
    let spots: Vec<_> = area.spots(scale).collect();
    let cy = h as f32 * 0.5;
    // Đường kính và mép chấm rơi đúng điểm ảnh, không thì mỗi chấm méo một kiểu.
    let d = (DOT * scale).round();
    let r = d * 0.5;
    let snap = |c: f32| (c - r).round() + r;
    let cy = snap(cy);
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let base = strip.get(y).copied().unwrap_or(0xff20_2020);
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut c = [16, 8, 0].map(|s| (base >> s & 0xff) as f32);
            for &(b, cx) in &spots {
                let (dx, dy) = (px - snap(cx), py - cy);
                let far = dx.hypot(dy);
                let cover = (r - far + 0.5).clamp(0., 1.);
                if cover == 0. {
                    continue;
                }
                let dim = match (pressed == Some(b), hover == Some(b)) {
                    (true, true) => 0.72,
                    (_, true) => 0.88,
                    _ => 1.,
                };
                // Ký hiệu chỉ hiện khi chuột ở trên cụm nút: cỡ này mà hiện suốt thì chỉ thấy vệt đen.
                let ink = if hover.is_some() {
                    glyph(b, dx / r, dy / r, r) * 0.62
                } else {
                    0.
                };
                let rim = (far - r + scale + 0.5).clamp(0., 1.) * 0.14;
                let dot = b.color().map(|v| v * dim * (1. - ink) * (1. - rim));
                for (c, d) in c.iter_mut().zip(dot) {
                    *c += (d - *c) * cover;
                }
            }
            // Góc trên phải bo theo góc cửa sổ.
            let (ex, ey) = (px - (w as f32 - radius), radius - py);
            let a = if radius > 0. && ex > 0. && ey > 0. {
                (radius - ex.hypot(ey) + 0.5).clamp(0., 1.)
            } else {
                1.
            };
            let [r8, g8, b8] = c.map(|v| (v * a).round() as u32);
            out.push(((a * 255.).round() as u32) << 24 | r8 << 16 | g8 << 8 | b8);
        }
    }
    out
}

/// Độ đậm của ký hiệu tại một điểm, toạ độ tính theo bán kính nút.
fn glyph(b: Button, x: f32, y: f32, r: f32) -> f32 {
    let line = |ax: f32, ay: f32, bx: f32, by: f32| {
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
        (x - ax - t * dx).hypot(y - ay - t * dy) - 0.13
    };
    let far = match b {
        Button::Minimize => line(-0.45, 0., 0.45, 0.),
        Button::Close => line(-0.34, -0.34, 0.34, 0.34).min(line(-0.34, 0.34, 0.34, -0.34)),
        // Hai tam giác quay lưng vào nhau, chỉ ra hai góc.
        Button::Maximize => {
            let half = |x: f32, y: f32| {
                let (x, y) = (x - 0.45, y + 0.45);
                x.max(-y).max((y - x - 0.62) * std::f32::consts::FRAC_1_SQRT_2)
            };
            half(x, y).min(half(-x, -y))
        }
    };
    (0.5 - far * r).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area {
        left: 139,
        right: 1,
        top: 1,
        h: 30,
        minimize: true,
        maximize: true,
    };

    #[test]
    fn buttons_run_yellow_green_red_to_the_right_edge() {
        let at = |x| AREA.at(1., x);
        assert_eq!(at(137.), Some(Button::Close));
        assert_eq!(at(119.), Some(Button::Close));
        assert_eq!(at(94.), Some(Button::Maximize));
        assert_eq!(at(70.), Some(Button::Minimize));
        assert_eq!(at(30.), None);
        let alone = Area {
            left: 47,
            minimize: false,
            maximize: false,
            ..AREA
        };
        assert_eq!(alone.at(1., 27.), Some(Button::Close));
        assert_eq!(alone.at(1., 5.), None);
    }

    #[test]
    fn tabs_and_buttons_beside_the_dots_do_not_streak_across() {
        const BAR: u32 = 0xff2b_1d2a;
        const TAB: u32 = 0xff4b_3548;
        let column = |parts: &[(u32, usize)]| -> Vec<u32> {
            parts.iter().flat_map(|&(c, n)| std::iter::repeat_n(c, n)).collect()
        };
        // Như Chrome: cột gần nhất cắt qua một nút tròn, cột kế cắt qua thẻ đang mở, cột xa là nền trống.
        let button = column(&[(BAR, 12), (TAB, 16), (BAR, 9), (TAB, 4)]);
        let tab = column(&[(BAR, 8), (TAB, 33)]);
        let clean = column(&[(BAR, 37), (TAB, 4)]);
        let all = [button.clone(), tab, clean.clone()];
        assert_eq!(plainest(all.into_iter()).unwrap(), clean);
        // Không còn chỗ trống nào thì vẫn bỏ được vệt.
        assert_eq!(plainest([button].into_iter()).unwrap(), clean);
        // Nền chuyển màu nhẹ giữ nguyên, và lấy cột gần nhất.
        let near: Vec<u32> = (0..30).map(|i| 0xff20_2020 + i).collect();
        let far = column(&[(BAR, 30)]);
        assert_eq!(plainest([near.clone(), far].into_iter()).unwrap(), near);
    }

    #[test]
    fn cover_keeps_the_title_bar_color_and_the_round_corner() {
        let strip = vec![0xff12_3456; 30];
        let px = paint(&AREA, 1., &strip, 8., None, None);
        let at = |x: usize, y: usize| px[y * 138 + x];
        assert_eq!(at(3, 15), 0xff12_3456);
        assert_eq!(at(137, 0), 0);
        assert_eq!(at(137, 29), 0xff12_3456);
        // Chấm trơn khi không rê chuột, rê vào nút nào thì cả ba hiện ký hiệu.
        assert_eq!(at(118, 15), 0xffff_5f57);
        let over = paint(&AREA, 1., &strip, 8., Some(Button::Minimize), None);
        assert_ne!(over[15 * 138 + 118], at(118, 15));
        for scale in [1., 1.25, 1.5, 2.] {
            let area = Area {
                left: (139. * scale) as i32,
                h: (30. * scale) as i32,
                ..AREA
            };
            let (w, h) = (area.w() as usize, area.h as usize);
            let strip = vec![0xffc5_e3ea; h];
            let rest = paint(&area, scale, &strip, 0., None, None);
            // Ba chấm giống hệt nhau về hình: cùng số điểm ảnh khác nền.
            let step = (PITCH * scale).round() as usize;
            let count = |i: usize| {
                let right = w - ((MARGIN - PITCH * 0.5) * scale).round() as usize - i * step;
                (0..h)
                    .flat_map(|y| (right - step..right).map(move |x| y * w + x))
                    .filter(|&i| rest[i] != 0xffc5_e3ea)
                    .count()
            };
            assert_eq!(count(0), count(1), "{scale}");
            assert_eq!(count(1), count(2), "{scale}");
            if let Some(dir) = std::env::var_os("KHOALUME_OUT") {
                for (name, px) in [
                    ("nghi", &rest),
                    ("re", &paint(&area, scale, &strip, 0., Some(Button::Maximize), None)),
                ] {
                    let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
                    ppm.extend(px.iter().flat_map(|p| [16, 8, 0].map(|s| (p >> s) as u8)));
                    std::fs::write(std::path::Path::new(&dir).join(format!("nut-{name}-{scale}.ppm")), ppm).unwrap();
                }
            }
        }
        let held = paint(&AREA, 1., &strip, 8., Some(Button::Close), Some(Button::Close));
        assert_ne!(held[11 * 138 + 118], at(118, 11));
    }

    /// Mở một cửa sổ thật trên màn hình trong chốc lát, chỉ thay nút của đúng cửa sổ đó.
    #[test]
    #[ignore = "hiện một cửa sổ thật trên màn hình"]
    fn real_window_gets_the_buttons() {
        use std::time::{Duration, Instant};
        let pump = |ms: u64| {
            let end = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < end {
                let mut msg = MSG::default();
                // SAFETY: Phát tin của cửa sổ thử trên luồng này.
                unsafe {
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&msg);
                    }
                }
                thread::sleep(Duration::from_millis(5));
            }
        };
        // SAFETY: Cửa sổ thử do luồng này tạo và huỷ.
        unsafe {
            let win = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                w!("Static"),
                w!("KhoaLume caption test"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                200,
                200,
                480,
                200,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            pump(300);
            let captions = Captions::watch(Some(win.0 as isize), true, false);
            pump(900);
            let cover = |r: &RECT| {
                let h = WindowFromPoint(POINT {
                    x: r.right - 20,
                    y: r.top + 14,
                });
                let mut name = [0u16; 64];
                let n = GetClassNameW(h, &mut name) as usize;
                String::from_utf16_lossy(&name[..n]) == "KhoaLume.CaptionButtons"
            };
            let frame = || attribute::<RECT>(win, DWMWA_EXTENDED_FRAME_BOUNDS).unwrap();
            let r = frame();
            assert!(cover(&r), "mảnh che nằm trên nút gốc");
            if let Some(dir) = std::env::var_os("KHOALUME_OUT") {
                let (w, h) = (r.right - r.left, 60);
                let px: Vec<u8> = (0..h)
                    .map(|y| {
                        let mut c = Canvas::new(w, 1).unwrap();
                        let screen = GetDC(None);
                        BitBlt(c.dc, 0, 0, w, 1, Some(screen), r.left, r.top + y, SRCCOPY).unwrap();
                        ReleaseDC(None, screen);
                        c.pixels()
                            .iter()
                            .flat_map(|p| [16, 8, 0].map(|s| (p >> s) as u8))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>()
                    .concat();
                let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
                ppm.extend(px);
                std::fs::write(std::path::Path::new(&dir).join("captions.ppm"), ppm).unwrap();
            }
            let _ = SetWindowPos(win, None, 320, 260, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            pump(300);
            assert!(cover(&frame()), "mảnh che đi theo cửa sổ");
            act(win, Some(Button::Maximize));
            pump(900);
            assert!(IsZoomed(win).as_bool());
            assert!(cover(&frame()), "mảnh che theo cửa sổ phóng to");
            act(win, Some(Button::Minimize));
            pump(600);
            assert!(IsIconic(win).as_bool());
            drop(captions);
            let _ = DestroyWindow(win);
        }
    }
}
