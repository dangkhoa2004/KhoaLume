//! Logic thuần cho cửa sổ Tệp: đi lại giữa các thư mục, chọn, xếp, lọc, và các lệnh gửi xuống `platform`.
//! Mọi thao tác trên đĩa đều do Windows làm, ở đây không đụng tới tệp nào.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::app::App;
use crate::data::{MonitorId, Ms, Pic};
use crate::msg::Effect;
use crate::taskmgr::ROW_H;

mod grid;
pub use grid::Look;

/// Hai lần bấm vào cùng một mục trong khoảng này là mở nó.
const DOUBLE_MS: Ms = 500;
/// Mở nhiều tệp một lúc thì dừng ở đây, để lỡ tay không bật hàng trăm cửa sổ.
const OPEN_MAX: usize = 10;
/// Số bước lùi được nhớ.
const HISTORY_MAX: usize = 100;
const TABS_MAX: usize = 20;
const UNDO_MAX: usize = 50;
/// Gõ chữ cái cách nhau quá lâu thì tìm lại từ đầu.
const TYPE_MS: Ms = 1_000;

/// Các chỗ không phải thư mục trên đĩa, gọi bằng tên của Windows Shell.
pub const PC: &str = "shell:MyComputerFolder";
pub const BIN: &str = "shell:RecycleBinFolder";
pub const NETWORK: &str = "shell:NetworkPlacesFolder";
/// Truy cập nhanh của File Explorer: thư mục đã ghim và thư mục hay mở. Chỉ có thư mục, không lẫn tệp vừa dùng.
pub const RECENT: &str = "shell:::{3936e9e4-d92c-4eee-a85a-bc16d5ea0819}";

/// Chỗ do Windows Shell dựng ra, không tạo hay dán tệp vào được.
pub fn is_virtual(path: &str) -> bool {
    path.starts_with("shell:")
}

/// Tên ngắn của một chỗ, dùng cho thẻ và chặng cuối của đường dẫn.
pub fn place_name(path: &str) -> String {
    match path {
        PC => crate::t!("Máy tính này", "This PC").into(),
        BIN => crate::t!("Thùng rác", "Recycle Bin").into(),
        NETWORK => crate::t!("Mạng", "Network").into(),
        RECENT => crate::t!("Gần đây", "Recent").into(),
        _ => {
            let bare = path.trim_end_matches('\\');
            bare.rsplit('\\').next().unwrap_or(bare).into()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub size: u64,
    /// Năm, tháng, ngày, giờ, phút theo giờ máy. Xếp theo thời gian cũng dùng chính nó.
    pub modified: [u16; 5],
    /// Tệp ẩn hoặc tệp hệ thống.
    pub hidden: bool,
    /// Thư mục cũ của mục trong Thùng rác. Mục thường thì để trống.
    pub from: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Known {
    Home,
    Desktop,
    Downloads,
    Documents,
    Pictures,
    Music,
    Videos,
}

impl Known {
    pub fn name(self) -> &'static str {
        match self {
            Self::Home => crate::t!("Thư mục của tôi", "Home folder"),
            Self::Desktop => crate::t!("Màn hình nền", "Desktop"),
            Self::Downloads => crate::t!("Tải về", "Downloads"),
            Self::Documents => crate::t!("Tài liệu", "Documents"),
            Self::Pictures => crate::t!("Ảnh", "Pictures"),
            Self::Music => crate::t!("Nhạc", "Music"),
            Self::Videos => crate::t!("Video", "Videos"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    /// Dạng `C:\`.
    pub path: String,
    pub label: String,
    pub removable: bool,
    /// Chỗ trống và tổng dung lượng. `None` khi ổ chưa có đĩa hoặc máy ở xa không trả lời.
    pub room: Option<(u64, u64)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    pub known: Vec<(Known, String)>,
    /// Thư mục đã ghim vào Truy cập nhanh.
    pub pins: Vec<String>,
    /// Thư mục hay mở mà chưa ghim.
    pub recent: Vec<String>,
    pub drives: Vec<Drive>,
}

/// Loại tệp, chỉ để chọn biểu tượng và tên loại.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileKind {
    Folder,
    Image,
    Video,
    Music,
    Archive,
    Code,
    App,
    Document,
    Other,
}

impl FileKind {
    pub fn of(e: &Entry) -> Self {
        if e.dir {
            return Self::Folder;
        }
        match extension(&e.name).as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "heic" | "avif" | "tif" | "tiff"
            | "psd" => Self::Image,
            "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "flv" => Self::Video,
            "mp3" | "flac" | "wav" | "m4a" | "ogg" | "opus" | "aac" | "wma" => Self::Music,
            "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "bz2" | "zst" | "cab" | "iso" => Self::Archive,
            "rs" | "js" | "mjs" | "ts" | "tsx" | "jsx" | "py" | "c" | "h" | "cpp" | "hpp" | "cs" | "java" | "kt"
            | "go" | "php" | "rb" | "html" | "css" | "json" | "toml" | "yaml" | "yml" | "xml" | "sql" | "sh"
            | "ps1" | "bat" | "cmd" | "lua" => Self::Code,
            "exe" | "msi" | "msix" | "appx" | "lnk" | "url" => Self::App,
            "txt" | "md" | "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "rtf" | "csv"
            | "log" => Self::Document,
            _ => Self::Other,
        }
    }
}

/// Đuôi tệp viết thường, không có dấu chấm. Tệp như `.gitignore` coi là không có đuôi.
pub fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .filter(|(stem, _)| !stem.is_empty())
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default()
}

/// Chữ hiện ở cột Loại.
pub fn kind_name(e: &Entry) -> String {
    if e.dir {
        return crate::t!("Thư mục", "Folder").into();
    }
    let ext = extension(&e.name);
    if ext.is_empty() {
        crate::t!("Tệp", "File").into()
    } else {
        ext.to_uppercase()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SortBy {
    #[default]
    Name,
    Modified,
    Kind,
    Size,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rename {
    pub path: String,
    /// Các mục khác cùng được đổi tên, thêm số phía sau.
    pub more: Vec<String>,
    pub value: String,
    /// Tên không dùng được thì đây là lý do.
    pub problem: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Menu {
    /// Bấm phải trên một mục đang chọn.
    Item,
    /// Bấm phải trên chỗ trống.
    Blank,
    New,
    Sort,
    Look,
    /// Bấm phải trên một chỗ ở thanh bên.
    Place(String),
}

/// Việc vừa làm, đủ để làm ngược lại rồi làm lại.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Tên cũ và tên mới, đều là đường dẫn đủ.
    Renamed(Vec<(String, String)>),
    Moved(Vec<(String, String)>),
    /// Mục mới có: chép tới, tạo mới, nén.
    Made(Vec<String>),
    Trashed(Vec<String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    New,
    Undone,
    Redone,
}

/// Thẻ đang không được xem. Thẻ đang xem nằm ngay trong [`BrowseState`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tab {
    pub path: String,
    back: Vec<String>,
    forward: Vec<String>,
    cursor: Option<String>,
}

/// Cách xem, giữ lại cho lần mở cửa sổ sau.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prefs {
    look: Look,
    sort: SortBy,
    desc: bool,
    hidden: bool,
    no_pane: bool,
}

/// Hình trong khung xem trước.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Shot {
    #[default]
    Loading,
    /// Hình đã thu nhỏ, và kích thước thật của ảnh nếu biết.
    Ready(Pic, Option<(u32, u32)>),
    /// Mấy dòng đầu của tệp chữ.
    Text(Vec<String>),
    Failed,
}

/// Khung xem trước bên phải, có khi đang chọn đúng một tệp.
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    id: u64,
    pub entry: Entry,
    pub shot: Shot,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Mở cửa sổ, hoặc đưa nó lên trước. `None` là về chỗ xem gần nhất.
    Open(Option<String>),
    /// Bấm icon thư mục trên thanh: chưa mở thì mở, đang ở trước thì thu nhỏ.
    Toggle,
    Close,
    Minimize,
    Maximize,
    Escape,
    Go(String),
    Back,
    Forward,
    Up,
    Reload,
    RowClick {
        path: String,
        ctrl: bool,
        shift: bool,
    },
    ClearSelection,
    SelectAll,
    MoveCursor {
        delta: i32,
        shift: bool,
    },
    /// Tới mục đầu hoặc mục cuối.
    Edge {
        last: bool,
        shift: bool,
    },
    OpenSelected,
    Sort(SortBy),
    ShowHidden,
    Query(String),
    /// Enter trong ô tìm: tìm cả trong thư mục con, hoặc đi tới đường dẫn vừa gõ.
    Search(String),
    ClearQuery,
    FocusSearch,
    ScrollSteps(i32),
    ScrollTo(f32),
    Menu(Option<String>),
    OpenMenu(Menu),
    CloseMenu,
    TabNew(Option<String>),
    /// `None` là thẻ đang xem. Đóng thẻ cuối cùng là đóng cửa sổ.
    TabClose(Option<usize>),
    TabPick(usize),
    TabNext {
        back: bool,
    },
    /// Mở các thư mục đang chọn, mỗi thư mục một thẻ.
    OpenTabs,
    OpenWith,
    Look(Look),
    /// Ctrl và con lăn: to hơn hoặc nhỏ hơn một nấc.
    LookStep(i32),
    Pane,
    Invert,
    /// Mũi tên trái và phải khi mỗi hàng có nhiều mục.
    MoveSide {
        delta: i32,
        shift: bool,
    },
    /// Gõ chữ khi không ở trong ô nào: nhảy tới mục có tên bắt đầu như vậy.
    TypeAhead(char),
    /// Khung kéo chọn, tính từ góc trên bên trái của danh sách.
    Marquee {
        from: (f32, f32),
        to: (f32, f32),
        add: bool,
    },
    MarqueeEnd,
    /// Đang kéo tệp trên cửa sổ.
    Dropping(bool),
    /// Thả tệp vào cửa sổ. `cut` là `None` khi người dùng không giữ Ctrl hay Shift.
    Dropped {
        paths: Vec<String>,
        to: Option<String>,
        cut: Option<bool>,
    },
    AddressEdit,
    AddressTyped(String),
    AddressGo(String),
    PasteInto,
    Delete,
    Undo,
    Redo,
    NewFile,
    Link,
    Zip,
    Unzip,
    Pin(bool),
    /// Ghim hoặc bỏ ghim một chỗ ở thanh bên.
    PinPlace(String, bool),
    Restore,
    EmptyBin,
    Properties,
    /// Menu đầy đủ của Windows, gồm cả mục do ứng dụng khác thêm vào.
    Native,
    Terminal,
    Resize(f32, f32),
    Copy,
    Cut,
    Paste,
    CopyPath,
    Trash,
    NewFolder,
    RenameStart,
    RenameTyped(String),
    /// Nhấn Enter thì kèm chữ trong ô, bấm nút thì lấy chữ đã gõ.
    RenameSave(Option<String>),
    RenameCancel,
    Explorer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// Bỏ vào Thùng rác.
    Trash(Vec<String>),
    Rename {
        path: String,
        name: String,
    },
    /// Nhiều mục một lúc: đường dẫn và tên mới của từng mục.
    RenameMany(Vec<(String, String)>),
    NewFolder {
        dir: String,
        name: String,
    },
    NewFile {
        dir: String,
        name: String,
    },
    /// Xoá hẳn. Windows luôn hỏi lại.
    Delete(Vec<String>),
    /// Chép hoặc dời vào `dir`, khi kéo thả.
    Bring {
        paths: Vec<String>,
        dir: String,
        cut: bool,
    },
    Link(Vec<String>),
    Zip {
        paths: Vec<String>,
        dir: String,
    },
    Unzip(Vec<String>),
    /// Đưa các mục trong Thùng rác về chỗ cũ.
    Restore(Vec<String>),
    /// Xoá hẳn các mục trong Thùng rác.
    Purge(Vec<String>),
    EmptyBin,
    Pin {
        path: String,
        on: bool,
    },
    Undo(Step),
    Redo(Step),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    List {
        seq: u64,
        path: String,
    },
    Find {
        seq: u64,
        root: String,
        query: String,
    },
    /// Dừng đọc và dừng để ý thay đổi.
    Stop {
        seq: u64,
    },
    Places,
    /// Lấy hình thu nhỏ của một ảnh.
    Preview {
        id: u64,
        path: String,
    },
    /// Hình thu nhỏ hoặc biểu tượng riêng của các tệp, cạnh `side` trên khung vẽ.
    Pics {
        turn: u64,
        paths: Vec<String>,
        side: u32,
    },
    OpenWith(String),
    Properties(Vec<String>),
    /// Menu của Windows cho các mục, hoặc cho khoảng trống bên trong một thư mục.
    Native {
        paths: Vec<String>,
        inside: bool,
    },
    Terminal(String),
    Run(Op),
    /// Ghi vào clipboard của Windows, nên dán được cả trong File Explorer.
    Clip {
        paths: Vec<String>,
        cut: bool,
    },
    Paste {
        dir: String,
    },
    Open(Vec<String>),
    /// Mở thư mục này bằng File Explorer.
    Explorer(String),
    Toggle,
    Minimize,
    Maximize,
    Focus,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Data {
    Listed {
        seq: u64,
        list: Result<Vec<Entry>, String>,
    },
    Found {
        seq: u64,
        list: Vec<Entry>,
        /// Dừng vì quá nhiều kết quả.
        cut_short: bool,
        done: bool,
    },
    Places(Places),
    Preview {
        id: u64,
        path: String,
        shot: Shot,
    },
    Pic {
        turn: u64,
        path: String,
        pic: Pic,
    },
    /// Thư mục đang xem vừa đổi.
    Changed(String),
    /// Một thao tác vừa xong. `made` là các mục mới nên được chọn.
    Done {
        made: Vec<String>,
        rename: bool,
        error: Option<String>,
        step: Option<(Step, Turn)>,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BrowseState {
    pub monitor: MonitorId,
    pub path: String,
    pub seq: u64,
    pub loading: bool,
    /// Vì sao không đọc được thư mục.
    pub error: Option<String>,
    /// Lỗi của thao tác vừa làm, giữ tới khi người dùng đóng hoặc làm việc khác.
    pub notice: Option<String>,
    pub entries: Vec<Entry>,
    /// Chỉ số trong `entries`, đã lọc và xếp.
    pub visible: Vec<usize>,
    pub selected: HashSet<String>,
    cursor: Option<String>,
    anchor: Option<String>,
    last_click: Option<(String, Ms)>,
    pub sort: SortBy,
    pub desc: bool,
    pub hidden: bool,
    pub query: String,
    pub query_turn: u32,
    /// Danh sách đang là kết quả tìm trong thư mục con.
    pub deep: bool,
    pub cut_short: bool,
    pub scroll_px: f32,
    pub viewport_h: f32,
    pub viewport_w: f32,
    pub look: Look,
    /// Hình của các tệp đang thấy. `None` là đang chờ, hoặc tệp không có hình riêng.
    pub pics: HashMap<String, Option<Pic>>,
    pub pics_turn: u64,
    /// Mọi thẻ theo thứ tự. Phần tử ở `tab` là thẻ đang xem, nội dung của nó đã cũ.
    pub tabs: Vec<Tab>,
    pub tab: usize,
    pub no_pane: bool,
    /// Đang gõ đường dẫn thay cho các chặng.
    pub address: Option<String>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    typed: Option<(String, Ms)>,
    /// Khung kéo chọn và các mục đã chọn từ trước khi kéo.
    pub marquee: Option<([f32; 4], HashSet<String>)>,
    pub dropping: bool,
    back: Vec<String>,
    forward: Vec<String>,
    pub places: Places,
    pub preview: Option<Preview>,
    preview_id: u64,
    pub rename: Option<Rename>,
    pub menu: Option<Menu>,
    /// Chỗ con trỏ lúc bấm phải, theo cửa sổ. Do `shell` điền.
    pub menu_at: Option<(f32, f32)>,
    /// Các mục vừa cắt, hiện mờ đi.
    pub cut: HashSet<String>,
    /// Chọn các mục này khi danh sách đọc xong, và có đổi tên luôn không.
    wanted: Option<(Vec<String>, bool)>,
}

/// Gộp dấu gạch và bỏ gạch thừa ở cuối: `C:/Users/` thành `C:\Users`, `c:` thành `C:\`.
pub fn clean_path(raw: &str) -> String {
    let mut p = raw.trim().trim_matches('"').replace('/', "\\");
    while p.len() > 3 && p.ends_with('\\') {
        p.pop();
    }
    let b = p.as_bytes();
    if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_lowercase() {
        let first = (b[0].to_ascii_uppercase() as char).to_string();
        p.replace_range(..1, &first);
    }
    if p.len() == 2 && p.ends_with(':') {
        p.push('\\');
    }
    p
}

fn looks_like_path(s: &str) -> bool {
    let b = s.trim().trim_matches('"').as_bytes();
    (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
        || s.trim_start().starts_with(r"\\")
        || s.trim_start().starts_with('%')
        || is_virtual(s.trim())
}

/// Thay `%TÊN%` bằng biến môi trường, như thanh địa chỉ của File Explorer.
fn expand(raw: &str) -> String {
    let parts: Vec<&str> = raw.split('%').collect();
    if parts.len() < 3 {
        return raw.into();
    }
    let mut out = parts[0].to_string();
    let mut i = 1;
    while i < parts.len() {
        match (i + 1 < parts.len()).then(|| std::env::var(parts[i]).ok()).flatten() {
            Some(v) => {
                out.push_str(&v);
                out.push_str(parts[i + 1]);
                i += 2;
            }
            None => {
                out.push('%');
                out.push_str(parts[i]);
                i += 1;
            }
        }
    }
    out
}

/// Chỗ của nút Lên: thư mục cha, còn gốc ổ đĩa thì lên Máy tính này.
pub fn up(path: &str) -> Option<String> {
    match parent(path) {
        None if path != PC && !path.is_empty() => Some(PC.into()),
        found => found,
    }
}

/// Hai đường dẫn cùng một ổ đĩa. Kéo thả trong cùng ổ thì dời, khác ổ thì chép.
fn same_drive(a: &str, b: &str) -> bool {
    let root = |p: &str| match p.strip_prefix(r"\\") {
        Some(rest) => rest.split('\\').take(2).collect::<Vec<_>>().join("\\").to_lowercase(),
        None => p.chars().take(2).collect::<String>().to_lowercase(),
    };
    root(a) == root(b)
}

/// Thư mục cha. Gốc ổ đĩa và gốc thư mục chia sẻ `\\máy\tên` thì không có.
pub fn parent(path: &str) -> Option<String> {
    let path = clean_path(path);
    let (head, _) = path.rsplit_once('\\')?;
    if path.starts_with(r"\\") {
        return (head.matches('\\').count() >= 3).then(|| head.into());
    }
    if path.len() <= 3 {
        return None;
    }
    Some(clean_path(head))
}

/// Từng chặng của đường dẫn: tên hiện ra và đường dẫn tới đó.
pub fn crumbs(path: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut at = Some(clean_path(path));
    while let Some(p) = at {
        at = parent(&p);
        let name = match &at {
            Some(_) => p.rsplit('\\').next().unwrap_or(&p).to_string(),
            None if is_virtual(&p) => place_name(&p),
            None => p.trim_end_matches('\\').to_string(),
        };
        out.push((name, p));
    }
    out.reverse();
    out
}

/// Lý do Windows không nhận tên này. `None` là dùng được.
pub fn name_problem(name: &str) -> Option<&'static str> {
    if name.trim().is_empty() {
        Some(crate::t!("Hãy nhập tên", "Enter a name"))
    } else if name.chars().any(|c| "\\/:*?\"<>|".contains(c) || c.is_control()) {
        Some(crate::t!(
            "Tên không được có \\ / : * ? \" < > |",
            "A name can’t contain \\ / : * ? \" < > |"
        ))
    } else if name.ends_with('.') || name.ends_with(' ') {
        Some(crate::t!(
            "Tên không được kết thúc bằng dấu chấm hoặc dấu cách",
            "A name can’t end with a dot or a space"
        ))
    } else {
        None
    }
}

/// So tên như File Explorer: số so theo giá trị nên `ảnh 2` đứng trước `ảnh 10`.
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        let (x, y) = match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) => (x, y),
        };
        let order = if x.is_ascii_digit() && y.is_ascii_digit() {
            let run = |it: &mut std::iter::Peekable<std::str::Chars>| {
                let mut s = String::new();
                while let Some(c) = it.next_if(char::is_ascii_digit) {
                    s.push(c);
                }
                s.trim_start_matches('0').to_string()
            };
            let (m, n) = (run(&mut a), run(&mut b));
            m.len().cmp(&n.len()).then_with(|| m.cmp(&n))
        } else {
            a.next();
            b.next();
            x.to_lowercase().cmp(y.to_lowercase())
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

impl BrowseState {
    pub fn can_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Đang ở một thư mục thật nên tạo và dán vào đây được.
    pub fn writable(&self) -> bool {
        !self.deep && !is_virtual(&self.path) && !self.path.is_empty()
    }

    /// Mục đang chọn, khi chỉ chọn đúng một mục.
    pub fn only(&self) -> Option<&Entry> {
        let picked = self.picked();
        let [one] = &picked[..] else { return None };
        self.entries.iter().find(|e| &e.path == one)
    }

    /// Tên các thẻ, và thẻ nào đang xem.
    pub fn tab_names(&self) -> Vec<String> {
        if self.tabs.is_empty() {
            return vec![place_name(&self.path)];
        }
        let here = |(i, t): (usize, &Tab)| place_name(if i == self.tab { &self.path } else { &t.path });
        self.tabs.iter().enumerate().map(here).collect()
    }

    fn prefs(&self) -> Prefs {
        Prefs {
            look: self.look,
            sort: self.sort,
            desc: self.desc,
            hidden: self.hidden,
            no_pane: self.no_pane,
        }
    }

    pub fn row(&self, i: usize) -> Option<&Entry> {
        self.entries.get(*self.visible.get(i)?)
    }

    pub fn is_cursor(&self, e: &Entry) -> bool {
        self.cursor.as_deref() == Some(&e.path)
    }

    /// Các mục đang chọn, theo thứ tự trên màn hình.
    pub fn picked(&self) -> Vec<String> {
        self.visible
            .iter()
            .map(|&i| &self.entries[i].path)
            .filter(|p| self.selected.contains(*p))
            .cloned()
            .collect()
    }

    /// Số mục đang chọn và tổng cỡ các tệp trong đó.
    pub fn picked_size(&self) -> (usize, u64) {
        self.visible
            .iter()
            .map(|&i| &self.entries[i])
            .filter(|e| self.selected.contains(&e.path))
            .fold((0, 0), |(n, size), e| (n + 1, size + e.size))
    }

    fn index_of(&self, path: &str) -> Option<usize> {
        self.visible.iter().position(|&i| self.entries[i].path == path)
    }

    fn arrange(&mut self) {
        let query = crate::search::bare(self.query.trim());
        let mut list: Vec<usize> = (0..self.entries.len())
            .filter(|&i| {
                let e = &self.entries[i];
                (self.hidden || !e.hidden)
                    && (self.deep || query.is_empty() || crate::search::bare(&e.name).contains(&query))
            })
            .collect();
        let (by, desc, all) = (self.sort, self.desc, &self.entries);
        list.sort_by(|&i, &j| {
            let (a, b) = (&all[i], &all[j]);
            let order = match by {
                SortBy::Name => Ordering::Equal,
                SortBy::Modified => a.modified.cmp(&b.modified),
                SortBy::Kind => extension(&a.name).cmp(&extension(&b.name)),
                SortBy::Size => a.size.cmp(&b.size),
            }
            .then_with(|| natural(&a.name, &b.name));
            // Thư mục luôn đứng trên, dù xếp xuôi hay ngược.
            b.dir.cmp(&a.dir).then(if desc { order.reverse() } else { order })
        });
        self.visible = list;
        // Mục không còn thấy thì không được chọn nữa: xoá nhầm thứ đang ẩn là mất tệp.
        let seen: HashSet<&String> = self.visible.iter().map(|&i| &self.entries[i].path).collect();
        self.selected.retain(|p| seen.contains(p));
        self.cursor = self.cursor.take().filter(|p| seen.contains(p));
        self.anchor = self.anchor.take().filter(|p| seen.contains(p));
        self.scroll(self.scroll_px);
    }

    fn select_only(&mut self, path: String) {
        self.selected = HashSet::from([path.clone()]);
        self.cursor = Some(path.clone());
        self.anchor = Some(path);
    }

    /// Chọn từ mốc tới hàng `to`.
    fn select_to(&mut self, to: usize) {
        let from = self.anchor.as_deref().and_then(|p| self.index_of(p)).unwrap_or(to);
        self.selected = self.visible[from.min(to)..=from.max(to)]
            .iter()
            .map(|&i| self.entries[i].path.clone())
            .collect();
        self.cursor = self.row(to).map(|e| e.path.clone());
        if self.anchor.is_none() {
            self.anchor.clone_from(&self.cursor);
        }
    }

    fn move_to(&mut self, i: usize, shift: bool) {
        let Some(path) = self.row(i).map(|e| e.path.clone()) else {
            return;
        };
        if shift {
            self.select_to(i);
        } else {
            self.select_only(path);
        }
        self.show(i);
    }

    fn list(&mut self, fx: &mut Vec<Effect>) {
        self.seq += 1;
        self.loading = true;
        fx.push(Effect::Browse(Ask::List {
            seq: self.seq,
            path: self.path.clone(),
        }));
    }

    /// Đọc lại đúng thứ đang xem: thư mục, hoặc kết quả tìm.
    fn reload(&mut self, fx: &mut Vec<Effect>) {
        if self.deep {
            self.find(fx);
        } else {
            self.list(fx);
        }
    }

    fn find(&mut self, fx: &mut Vec<Effect>) {
        self.seq += 1;
        self.loading = true;
        self.deep = true;
        fx.push(Effect::Browse(Ask::Find {
            seq: self.seq,
            root: self.path.clone(),
            query: self.query.trim().into(),
        }));
    }

    fn clear_query(&mut self) {
        self.query.clear();
        self.query_turn += 1;
        self.deep = false;
        self.cut_short = false;
    }

    fn enter(&mut self, path: String, fx: &mut Vec<Effect>) {
        self.path = path;
        self.entries.clear();
        self.visible.clear();
        self.selected.clear();
        (self.cursor, self.anchor, self.last_click) = (None, None, None);
        (self.error, self.notice, self.rename, self.menu, self.wanted) = (None, None, None, None, None);
        (self.address, self.typed, self.marquee) = (None, None, None);
        self.scroll_px = 0.0;
        self.forget_pics();
        self.clear_query();
        self.list(fx);
    }

    /// Cất thẻ đang xem vào danh sách, để chuyển sang thẻ khác.
    fn park(&mut self) {
        let now = Tab {
            path: self.path.clone(),
            back: std::mem::take(&mut self.back),
            forward: std::mem::take(&mut self.forward),
            cursor: self.cursor.clone(),
        };
        if self.tabs.is_empty() {
            self.tabs.push(now);
        } else {
            self.tabs[self.tab] = now;
        }
    }

    fn unpark(&mut self, i: usize, fx: &mut Vec<Effect>) {
        self.tab = i;
        let t = std::mem::take(&mut self.tabs[i]);
        self.enter(t.path, fx);
        (self.back, self.forward) = (t.back, t.forward);
        self.wanted = t.cursor.map(|p| (vec![p], false));
    }

    fn tab_new(&mut self, path: String, show: bool, fx: &mut Vec<Effect>) {
        if self.tabs.len() >= TABS_MAX {
            return;
        }
        let tab = Tab {
            path: clean_path(&path),
            ..Tab::default()
        };
        if show {
            self.park();
            self.tabs.push(tab);
            self.unpark(self.tabs.len() - 1, fx);
        } else {
            if self.tabs.is_empty() {
                self.tabs.push(Tab::default());
            }
            self.tabs.push(tab);
        }
    }

    fn tab_close(&mut self, i: usize, fx: &mut Vec<Effect>) {
        if i >= self.tabs.len() || self.tabs.len() < 2 {
            return;
        }
        let here = i == self.tab;
        self.tabs.remove(i);
        if i < self.tab {
            self.tab -= 1;
        }
        if here {
            let next = self.tab.min(self.tabs.len() - 1);
            self.unpark(next, fx);
        }
    }

    fn run(&mut self, op: Op, fx: &mut Vec<Effect>) {
        fx.push(Effect::Browse(Ask::Run(op)));
    }

    /// Ghi việc vừa xong vào danh sách hoàn tác.
    fn remember(&mut self, step: Step, turn: Turn) {
        if turn == Turn::New {
            self.redo.clear();
        }
        let list = if turn == Turn::Undone {
            &mut self.redo
        } else {
            &mut self.undo
        };
        list.push(step);
        if list.len() > UNDO_MAX {
            list.remove(0);
        }
    }

    fn type_ahead(&mut self, now: Ms, c: char) {
        let fresh = self.typed.take().filter(|(_, at)| now.saturating_sub(*at) <= TYPE_MS);
        let again = fresh.is_some();
        let mut text = fresh.map(|t| t.0).unwrap_or_default();
        if c == ' ' && !again {
            return;
        }
        text.extend(c.to_lowercase());
        // Gõ lặp một chữ là đi lần lượt qua các mục bắt đầu bằng chữ đó.
        let first = text.chars().next().unwrap_or(c);
        let repeat = text.chars().all(|x| x == first);
        let want = crate::search::bare(&if repeat { first.to_string() } else { text.clone() });
        let n = self.visible.len();
        let at = self.cursor.as_deref().and_then(|p| self.index_of(p));
        let from = at.map_or(0, |i| if repeat { i + 1 } else { i });
        let found = (0..n).map(|k| (from + k) % n).find(|&i| {
            let name = self.row(i).map(|e| crate::search::bare(&e.name)).unwrap_or_default();
            name.starts_with(&want)
        });
        if let Some(i) = found {
            self.move_to(i, false);
        }
        self.typed = Some((text, now));
    }

    fn go(&mut self, path: &str, fx: &mut Vec<Effect>) {
        let path = clean_path(path);
        if path.is_empty() {
            return;
        }
        if !path.eq_ignore_ascii_case(&self.path) {
            if !self.path.is_empty() {
                self.back.push(std::mem::take(&mut self.path));
                if self.back.len() > HISTORY_MAX {
                    self.back.remove(0);
                }
            }
            self.forward.clear();
        }
        self.enter(path, fx);
    }

    fn open(&mut self, paths: &[String], fx: &mut Vec<Effect>) {
        // Mục trong Thùng rác không mở được, Windows cũng chỉ hiện thông tin của nó.
        if self.path == BIN {
            if !paths.is_empty() {
                fx.push(Effect::Browse(Ask::Properties(paths.to_vec())));
            }
            return;
        }
        let dir = |p: &String| self.entries.iter().any(|e| e.dir && &e.path == p);
        match paths {
            [] => {}
            [one] if dir(one) => {
                let one = one.clone();
                self.go(&one, fx);
            }
            many => {
                let files: Vec<String> = many.iter().filter(|p| !dir(p)).take(OPEN_MAX).cloned().collect();
                if !files.is_empty() {
                    fx.push(Effect::Browse(Ask::Open(files)));
                }
            }
        }
    }

    fn click(&mut self, now: Ms, path: String, ctrl: bool, shift: bool, fx: &mut Vec<Effect>) {
        let Some(i) = self.index_of(&path) else { return };
        self.menu = None;
        if shift {
            self.select_to(i);
        } else if ctrl {
            if !self.selected.remove(&path) {
                self.selected.insert(path.clone());
            }
            self.cursor = Some(path.clone());
            self.anchor = Some(path);
        } else if self
            .last_click
            .take()
            .is_some_and(|(p, at)| p == path && now.saturating_sub(at) <= DOUBLE_MS)
        {
            self.select_only(path.clone());
            self.open(&[path], fx);
            return;
        } else {
            self.last_click = Some((path.clone(), now));
            self.select_only(path);
            return;
        }
        self.last_click = None;
    }

    fn start_rename(&mut self, fx: &mut Vec<Effect>) {
        let picked = self.picked();
        // Mục mang con trỏ đứng đầu khi đổi tên nhiều mục.
        let Some(path) = self.cursor.as_ref().filter(|c| picked.contains(c)).or(picked.first()) else {
            return;
        };
        if is_virtual(&self.path) {
            return;
        }
        let value = self
            .entries
            .iter()
            .find(|e| &e.path == path)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        self.rename = Some(Rename {
            path: path.clone(),
            more: picked.iter().filter(|p| *p != path).cloned().collect(),
            value,
            problem: None,
        });
        fx.push(Effect::Browse(Ask::Focus));
    }

    fn save_rename(&mut self, fx: &mut Vec<Effect>) {
        let Some(r) = &mut self.rename else { return };
        let name = r.value.trim().to_string();
        r.problem = name_problem(&name);
        if r.problem.is_some() {
            return;
        }
        let (path, more) = (r.path.clone(), std::mem::take(&mut r.more));
        self.rename = None;
        if !more.is_empty() {
            // Giữ đuôi riêng của từng tệp, chỉ thay phần tên.
            let dir = |p: &String| self.entries.iter().any(|e| e.dir && &e.path == p);
            let typed = extension(&name);
            let stem = if typed.is_empty() || dir(&path) {
                name.clone()
            } else {
                name[..name.len() - typed.len() - 1].to_string()
            };
            let list = std::iter::once(path)
                .chain(more)
                .enumerate()
                .map(|(i, p)| {
                    let own = p.rsplit('\\').next().unwrap_or_default();
                    let tail = match own.rsplit_once('.') {
                        Some((s, ext)) if !s.is_empty() && !dir(&p) => format!(".{ext}"),
                        _ => String::new(),
                    };
                    (p, format!("{stem} ({}){tail}", i + 1))
                })
                .collect();
            return self.run(Op::RenameMany(list), fx);
        }
        if path.rsplit('\\').next() != Some(&name) {
            fx.push(Effect::Browse(Ask::Run(Op::Rename { path, name })));
        }
    }

    /// Khung xem trước đi theo mục đang chọn.
    fn follow_selection(&mut self, fx: &mut Vec<Effect>) {
        let mut picked = self.selected.iter();
        let one = match (picked.next(), picked.next()) {
            (Some(path), None) => self.entries.iter().find(|e| &e.path == path),
            _ => None,
        };
        let Some(e) = one.filter(|e| !e.dir && !self.no_pane && !is_virtual(&self.path)) else {
            self.preview = None;
            return;
        };
        let old = self.preview.take();
        if old.as_ref().is_some_and(|p| p.entry == *e) {
            self.preview = old;
            return;
        }
        self.preview_id += 1;
        fx.push(Effect::Browse(Ask::Preview {
            id: self.preview_id,
            path: e.path.clone(),
        }));
        self.preview = Some(Preview {
            id: self.preview_id,
            // Vẫn tệp đó mà nội dung vừa đổi thì giữ hình cũ tới khi có hình mới, khỏi nháy.
            shot: old
                .filter(|p| p.entry.path == e.path)
                .map(|p| p.shot)
                .unwrap_or_default(),
            entry: e.clone(),
        });
    }

    fn on_data(&mut self, data: Data, fx: &mut Vec<Effect>) {
        self.take_data(data, fx);
        self.follow_selection(fx);
        self.want_pics(fx);
    }

    fn take_data(&mut self, data: Data, fx: &mut Vec<Effect>) {
        match data {
            Data::Preview { id, path, shot } => {
                if let Some(p) = &mut self.preview
                    && p.id == id
                    && p.entry.path == path
                {
                    p.shot = shot;
                }
            }
            Data::Listed { seq, list } if seq == self.seq => {
                self.loading = false;
                // Tệp vừa bị sửa thì hình cũ của nó không còn đúng.
                if let Ok(new) = &list {
                    let old: HashMap<&String, [u16; 5]> = self.entries.iter().map(|e| (&e.path, e.modified)).collect();
                    for e in new
                        .iter()
                        .filter(|e| old.get(&e.path).is_some_and(|m| *m != e.modified))
                    {
                        self.pics.remove(&e.path);
                    }
                }
                (self.entries, self.error) = match list {
                    Ok(list) => (list, None),
                    Err(e) => (Vec::new(), Some(e)),
                };
                self.arrange();
                let Some((want, rename)) = self.wanted.take() else {
                    return;
                };
                let want: Vec<usize> = want.iter().filter_map(|p| self.index_of(p)).collect();
                if let Some(&first) = want.first() {
                    self.move_to(first, false);
                    self.selected = want
                        .iter()
                        .filter_map(|&i| self.row(i))
                        .map(|e| e.path.clone())
                        .collect();
                    if rename {
                        self.start_rename(fx);
                    }
                }
            }
            Data::Found {
                seq,
                list,
                cut_short,
                done,
            } if seq == self.seq => {
                self.loading = !done;
                self.cut_short = cut_short;
                self.entries = list;
                self.arrange();
            }
            Data::Listed { .. } | Data::Found { .. } => {}
            Data::Places(p) => self.places = p,
            Data::Pic { turn, path, pic } => {
                if turn == self.pics_turn && self.pics.contains_key(&path) {
                    self.pics.insert(path, Some(pic));
                }
            }
            Data::Changed(path) => {
                // Đang gõ tên mới thì để yên, đổi danh sách lúc đó chỉ làm rối.
                if path == self.path && !self.loading && self.rename.is_none() {
                    self.reload(fx);
                }
            }
            Data::Done {
                made,
                rename,
                error,
                step,
            } => {
                self.notice = error;
                if let Some((step, turn)) = step {
                    self.remember(step, turn);
                }
                if self.deep {
                    self.find(fx);
                } else {
                    self.list(fx);
                    if !made.is_empty() {
                        self.wanted = Some((made, rename));
                    }
                }
            }
        }
    }

    fn on_do(&mut self, now: Ms, what: Do, fx: &mut Vec<Effect>) {
        self.take_do(now, what, fx);
        self.follow_selection(fx);
        self.want_pics(fx);
    }

    fn take_do(&mut self, now: Ms, what: Do, fx: &mut Vec<Effect>) {
        let ask = |a| Effect::Browse(a);
        // Mọi lệnh khác đều đóng menu, trừ những lệnh chỉ đổi khung nhìn.
        if !matches!(
            what,
            Do::Menu(_) | Do::OpenMenu(_) | Do::ScrollSteps(_) | Do::ScrollTo(_) | Do::Escape
        ) {
            self.menu = None;
        }
        match what {
            Do::Go(path) => self.go(&path, fx),
            Do::Back => {
                if let Some(p) = self.back.pop() {
                    self.forward.push(std::mem::replace(&mut self.path, p.clone()));
                    self.enter(p, fx);
                }
            }
            Do::Forward => {
                if let Some(p) = self.forward.pop() {
                    self.back.push(std::mem::replace(&mut self.path, p.clone()));
                    self.enter(p, fx);
                }
            }
            Do::Up => {
                if let Some(up) = up(&self.path) {
                    let from = self.path.clone();
                    self.go(&up, fx);
                    self.wanted = Some((vec![from], false));
                }
            }
            Do::Reload => {
                fx.push(ask(Ask::Places));
                self.reload(fx);
            }
            Do::RowClick { path, ctrl, shift } => self.click(now, path, ctrl, shift, fx),
            Do::ClearSelection => self.selected.clear(),
            Do::SelectAll => {
                self.selected = self.visible.iter().map(|&i| self.entries[i].path.clone()).collect();
            }
            Do::MoveCursor { delta, shift } => {
                let last = self.visible.len().saturating_sub(1);
                let at = self.cursor.as_deref().and_then(|p| self.index_of(p));
                let step = delta as isize * self.cols() as isize;
                // Hàng dưới cùng có thể thiếu mục, khi đó tới mục cuối.
                let to = at.map_or(0, |i| match i.checked_add_signed(step) {
                    Some(to) => to.min(last),
                    None if self.cols() == 1 => 0,
                    None => i,
                });
                self.move_to(to, shift);
            }
            Do::MoveSide { delta, shift } => {
                if self.cols() > 1 {
                    let last = self.visible.len().saturating_sub(1);
                    let at = self.cursor.as_deref().and_then(|p| self.index_of(p));
                    let to = at.map_or(0, |i| i.saturating_add_signed(delta as isize).min(last));
                    self.move_to(to, shift);
                }
            }
            Do::Edge { last, shift } => {
                self.move_to(if last { self.visible.len().saturating_sub(1) } else { 0 }, shift);
            }
            Do::OpenSelected => {
                let picked = self.picked();
                self.open(&picked, fx);
            }
            Do::Sort(by) => {
                // Bấm lần đầu vào ngày hoặc cỡ thì mới nhất và lớn nhất lên trên.
                self.desc = if self.sort == by {
                    !self.desc
                } else {
                    matches!(by, SortBy::Modified | SortBy::Size)
                };
                self.sort = by;
                self.arrange();
            }
            Do::ShowHidden => {
                self.hidden = !self.hidden;
                self.arrange();
            }
            Do::Query(q) => {
                self.query = q;
                self.scroll_px = 0.0;
                if std::mem::take(&mut self.deep) {
                    self.cut_short = false;
                    self.list(fx);
                } else {
                    self.arrange();
                }
            }
            Do::Search(q) => {
                if looks_like_path(&q) {
                    self.go(&expand(&q), fx);
                } else if !q.trim().is_empty() {
                    self.query = q;
                    self.scroll_px = 0.0;
                    self.find(fx);
                }
            }
            Do::ClearQuery => {
                self.clear_query();
                self.list(fx);
            }
            Do::FocusSearch => fx.push(ask(Ask::Focus)),
            Do::ScrollSteps(steps) => {
                let step = (ROW_H * 3.0).max(self.cell_size().1);
                self.scroll(self.scroll_px - steps as f32 * step);
            }
            Do::ScrollTo(px) => self.scroll(px),
            Do::Menu(path) => {
                if let Some(p) = &path
                    && !self.selected.contains(p)
                {
                    self.select_only(p.clone());
                } else if path.is_none() {
                    self.selected.clear();
                }
                self.menu = Some(if path.is_some() { Menu::Item } else { Menu::Blank });
            }
            // Bấm lại đúng nút vừa mở menu là đóng nó.
            Do::OpenMenu(menu) => self.menu = Some(menu).filter(|m| self.menu.as_ref() != Some(m)),
            Do::CloseMenu => {}
            Do::TabNew(path) => {
                let path = path.unwrap_or_else(|| self.path.clone());
                self.tab_new(path, true, fx);
            }
            Do::TabClose(i) => self.tab_close(i.unwrap_or(self.tab), fx),
            Do::TabPick(i) => {
                if i != self.tab && i < self.tabs.len() {
                    self.park();
                    self.unpark(i, fx);
                }
            }
            Do::TabNext { back } => {
                let n = self.tabs.len();
                if n > 1 {
                    let to = (self.tab + if back { n - 1 } else { 1 }) % n;
                    self.park();
                    self.unpark(to, fx);
                }
            }
            Do::OpenTabs => {
                let picked = self.picked();
                let dirs = self.entries.iter().filter(|e| e.dir && picked.contains(&e.path));
                for path in dirs.map(|e| e.path.clone()).take(OPEN_MAX).collect::<Vec<_>>() {
                    self.tab_new(path, false, fx);
                }
            }
            Do::Look(look) => self.set_look(look),
            Do::LookStep(steps) => {
                let at = Look::ALL.iter().position(|l| *l == self.look).unwrap_or(0);
                let to = at
                    .saturating_add_signed(steps.signum() as isize)
                    .min(Look::ALL.len() - 1);
                self.set_look(Look::ALL[to]);
            }
            Do::Pane => self.no_pane = !self.no_pane,
            Do::Invert => {
                self.selected = self
                    .visible
                    .iter()
                    .map(|&i| &self.entries[i].path)
                    .filter(|p| !self.selected.contains(*p))
                    .cloned()
                    .collect();
            }
            Do::TypeAhead(c) => self.type_ahead(now, c),
            Do::Marquee { from, to, add } => self.marquee(from, to, add),
            Do::MarqueeEnd => self.marquee = None,
            Do::Dropping(on) => self.dropping = on,
            Do::Dropped { mut paths, to, cut } => {
                self.dropping = false;
                let Some(dir) = to.or_else(|| self.writable().then(|| self.path.clone())) else {
                    return;
                };
                // Thả thư mục lên chính nó thì không có gì để làm.
                paths.retain(|p| !p.eq_ignore_ascii_case(&dir));
                if paths.is_empty() {
                    return;
                }
                if dir == BIN {
                    return self.run(Op::Trash(paths), fx);
                }
                if is_virtual(&dir) {
                    return;
                }
                let cut = cut.unwrap_or_else(|| paths.iter().all(|p| same_drive(p, &dir)));
                self.run(Op::Bring { paths, dir, cut }, fx);
            }
            Do::AddressEdit => {
                let shown = if is_virtual(&self.path) {
                    String::new()
                } else {
                    self.path.clone()
                };
                self.rename = None;
                self.address = Some(shown);
                fx.push(ask(Ask::Focus));
            }
            Do::AddressTyped(s) => {
                if let Some(a) = &mut self.address {
                    *a = s;
                }
            }
            Do::AddressGo(s) => {
                self.address = None;
                let to = expand(s.trim());
                if !to.is_empty() {
                    self.go(&to, fx);
                }
            }
            Do::OpenWith => {
                if let Some(e) = self.only().filter(|e| !e.dir) {
                    fx.push(ask(Ask::OpenWith(e.path.clone())));
                }
            }
            Do::Properties | Do::Native => {
                let mut paths = self.picked();
                let inside = paths.is_empty();
                if inside {
                    paths.push(self.path.clone());
                }
                fx.push(ask(if what == Do::Native {
                    Ask::Native { paths, inside }
                } else {
                    Ask::Properties(paths)
                }));
            }
            Do::Terminal => {
                let dir = self.only().filter(|e| e.dir).map_or(&self.path, |e| &e.path).clone();
                if !is_virtual(&dir) {
                    fx.push(ask(Ask::Terminal(dir)));
                }
            }
            Do::Delete => {
                let paths = self.picked();
                if !paths.is_empty() {
                    let op = if self.path == BIN { Op::Purge } else { Op::Delete };
                    self.run(op(paths), fx);
                }
            }
            Do::Restore => {
                let paths = self.picked();
                if self.path == BIN && !paths.is_empty() {
                    self.run(Op::Restore(paths), fx);
                }
            }
            Do::EmptyBin => self.run(Op::EmptyBin, fx),
            Do::Undo => {
                if let Some(step) = self.undo.pop() {
                    self.run(Op::Undo(step), fx);
                }
            }
            Do::Redo => {
                if let Some(step) = self.redo.pop() {
                    self.run(Op::Redo(step), fx);
                }
            }
            Do::NewFile => {
                if self.writable() {
                    let op = Op::NewFile {
                        dir: self.path.clone(),
                        name: crate::t!("Tệp mới.txt", "New file.txt").into(),
                    };
                    self.run(op, fx);
                }
            }
            Do::Link | Do::Unzip => {
                let paths = self.picked();
                if !paths.is_empty() && !is_virtual(&self.path) {
                    self.run(
                        if what == Do::Link {
                            Op::Link(paths)
                        } else {
                            Op::Unzip(paths)
                        },
                        fx,
                    );
                }
            }
            Do::Zip => {
                let paths = self.picked();
                // Kết quả tìm nằm nhiều nơi, nên tệp nén để cạnh mục đầu tiên.
                if let Some(dir) = paths.first().and_then(|p| parent(p)).filter(|_| self.path != BIN) {
                    self.run(Op::Zip { paths, dir }, fx);
                }
            }
            Do::Pin(on) => {
                let path = self.only().filter(|e| e.dir).map_or(&self.path, |e| &e.path).clone();
                self.run(Op::Pin { path, on }, fx);
            }
            Do::PinPlace(path, on) => self.run(Op::Pin { path, on }, fx),
            Do::Copy | Do::Cut => {
                let cut = what == Do::Cut;
                let paths = self.picked();
                if !paths.is_empty() {
                    self.cut = if cut {
                        paths.iter().cloned().collect()
                    } else {
                        HashSet::new()
                    };
                    fx.push(ask(Ask::Clip { paths, cut }));
                }
            }
            Do::Paste | Do::PasteInto => {
                let into = self
                    .only()
                    .filter(|e| e.dir && what == Do::PasteInto)
                    .map(|e| e.path.clone());
                if let Some(dir) = into.or_else(|| self.writable().then(|| self.path.clone())) {
                    self.cut.clear();
                    fx.push(ask(Ask::Paste { dir }));
                }
            }
            Do::CopyPath => {
                let mut picked = self.picked();
                if picked.is_empty() {
                    picked.push(self.path.clone());
                }
                fx.push(Effect::Copy(picked.join("\r\n")));
            }
            Do::Trash => {
                let paths = self.picked();
                if !paths.is_empty() {
                    // Đang ở trong Thùng rác thì chỉ còn cách xoá hẳn, và Windows sẽ hỏi lại.
                    let op = if self.path == BIN { Op::Purge } else { Op::Trash };
                    self.run(op(paths), fx);
                }
            }
            Do::NewFolder => {
                if self.writable() {
                    fx.push(ask(Ask::Run(Op::NewFolder {
                        dir: self.path.clone(),
                        name: crate::t!("Thư mục mới", "New folder").into(),
                    })));
                }
            }
            Do::RenameStart => self.start_rename(fx),
            Do::RenameTyped(value) => {
                if let Some(r) = &mut self.rename {
                    r.value = value;
                    r.problem = None;
                }
            }
            Do::RenameSave(typed) => {
                if let (Some(r), Some(typed)) = (&mut self.rename, typed) {
                    r.value = typed;
                }
                self.save_rename(fx);
            }
            Do::RenameCancel => self.rename = None,
            Do::Explorer => fx.push(ask(Ask::Explorer(self.path.clone()))),
            Do::Open(_) | Do::Toggle | Do::Close | Do::Minimize | Do::Maximize | Do::Escape | Do::Resize(..) => {}
        }
    }
}

/// Mã app của File Explorer trên thanh.
pub fn is_explorer(id: &str) -> bool {
    id.eq_ignore_ascii_case("Microsoft.Windows.Explorer") || id.to_ascii_lowercase().ends_with(r"\explorer.exe")
}

impl App {
    /// Bấm icon này thì tới cửa sổ Tệp của KhoaLume hay để File Explorer lo.
    /// Đang mở File Explorer thật mà chưa mở cửa sổ Tệp thì vẫn tới File Explorer.
    pub(crate) fn browse_takes(&self, id: &str) -> bool {
        self.config.dock.own_files
            && is_explorer(id)
            && (self.browse.is_some() || self.apps.iter().any(|a| a.id == id && a.windows.is_empty()))
    }

    pub(crate) fn browse_open(&mut self, mon: MonitorId, path: Option<String>, fx: &mut Vec<Effect>) {
        self.browse_up = true;
        let created = self.browse.is_none();
        let b = self.browse.get_or_insert_with(|| BrowseState {
            monitor: mon,
            viewport_h: ROW_H,
            // Số lần đọc nối tiếp lần mở trước, để kết quả đến muộn của lần đó không lọt vào.
            seq: self.browse_seq,
            look: self.browse_prefs.look,
            sort: self.browse_prefs.sort,
            desc: self.browse_prefs.desc,
            hidden: self.browse_prefs.hidden,
            no_pane: self.browse_prefs.no_pane,
            ..Default::default()
        });
        if created {
            fx.push(Effect::Browse(Ask::Places));
        }
        let home = || match self.home_dir.is_empty() {
            true => r"C:\".to_string(),
            false => self.home_dir.clone(),
        };
        match path {
            Some(p) => b.go(&p, fx),
            None if created => b.go(&self.browse_last.clone().unwrap_or_else(home), fx),
            None => {}
        }
    }

    pub(crate) fn browse_do(&mut self, now: Ms, mon: MonitorId, what: Do, fx: &mut Vec<Effect>) {
        match what {
            Do::Open(path) => self.browse_open(mon, path, fx),
            Do::Toggle => {
                if self.browse.is_some() {
                    fx.push(Effect::Browse(Ask::Toggle));
                } else {
                    self.browse_open(mon, None, fx);
                }
            }
            Do::Close => {
                self.browse_zoomed = false;
                if let Some(b) = self.browse.take() {
                    self.browse_prefs = b.prefs();
                    self.browse_seq = b.seq + 1;
                    self.browse_last = Some(b.path);
                    fx.push(Effect::Browse(Ask::Stop { seq: self.browse_seq }));
                }
                self.browse_up = false;
            }
            // Đóng thẻ cuối cùng là đóng cửa sổ, như File Explorer.
            Do::TabClose(_) if self.browse.as_ref().is_some_and(|b| b.tabs.len() < 2) => {
                self.browse_do(now, mon, Do::Close, fx);
            }
            Do::Resize(w, h) => {
                self.browse_zoomed = false;
                self.browse_size = Some((w, h));
            }
            Do::Minimize => fx.push(Effect::Browse(Ask::Minimize)),
            Do::Maximize => fx.push(Effect::Browse(Ask::Maximize)),
            Do::Escape => {
                // Mỗi lần nhấn Esc lùi một bước, không bao giờ đóng cửa sổ.
                if let Some(b) = &mut self.browse {
                    if b.menu.take().is_some()
                        || b.address.take().is_some()
                        || b.rename.take().is_some()
                        || b.notice.take().is_some()
                    {
                    } else if !b.query.is_empty() || b.deep {
                        b.on_do(now, Do::ClearQuery, fx);
                    } else {
                        b.on_do(now, Do::ClearSelection, fx);
                    }
                }
            }
            other => {
                if let Some(b) = &mut self.browse {
                    b.on_do(now, other, fx);
                }
            }
        }
    }

    pub(crate) fn browse_data(&mut self, data: Data, fx: &mut Vec<Effect>) {
        if let Some(b) = &mut self.browse {
            b.on_data(data, fx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, size: u64) -> Entry {
        Entry {
            name: name.into(),
            path: format!(r"C:\a\{name}"),
            size,
            modified: [2026, 12, size as u16, 0, 0],
            ..Default::default()
        }
    }

    fn folder(name: &str) -> Entry {
        Entry {
            dir: true,
            ..file(name, 0)
        }
    }

    fn opened(list: Vec<Entry>) -> (BrowseState, Vec<Effect>) {
        let (mut b, mut fx) = (BrowseState::default(), Vec::new());
        b.set_viewport(ROW_H * 4.0);
        b.go(r"C:\a", &mut fx);
        b.on_data(
            Data::Listed {
                seq: b.seq,
                list: Ok(list),
            },
            &mut fx,
        );
        fx.clear();
        (b, fx)
    }

    fn names(b: &BrowseState) -> Vec<&str> {
        b.visible.iter().map(|&i| b.entries[i].name.as_str()).collect()
    }

    fn click(b: &mut BrowseState, now: Ms, name: &str, ctrl: bool, shift: bool, fx: &mut Vec<Effect>) {
        b.on_do(
            now,
            Do::RowClick {
                path: format!(r"C:\a\{name}"),
                ctrl,
                shift,
            },
            fx,
        );
    }

    #[test]
    fn paths_split_and_climb() {
        assert_eq!(clean_path("c:/Users/"), r"C:\Users");
        assert_eq!(clean_path("d:"), r"D:\");
        assert_eq!(parent(r"C:\Users\ban").as_deref(), Some(r"C:\Users"));
        assert_eq!(parent(r"C:\Users").as_deref(), Some(r"C:\"));
        assert_eq!(parent(r"C:\"), None);
        assert_eq!(parent(r"\\may\chung\a").as_deref(), Some(r"\\may\chung"));
        assert_eq!(parent(r"\\may\chung"), None);
        let c = crumbs(r"C:\Users\ban");
        assert_eq!(
            c.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
            ["C:", "Users", "ban"]
        );
        assert_eq!(c[0].1, r"C:\");
    }

    #[test]
    fn names_windows_refuses_are_caught() {
        for bad in ["", "  ", "a/b", "a?", "ten.", "ten "] {
            assert!(name_problem(bad).is_some(), "{bad:?}");
        }
        assert!(name_problem("Báo cáo (1).txt").is_none());
    }

    #[test]
    fn folders_lead_and_numbers_sort_by_value() {
        let (mut b, mut fx) = opened(vec![file("anh 10.png", 3), file("anh 2.png", 9), folder("z")]);
        assert_eq!(names(&b), ["z", "anh 2.png", "anh 10.png"]);
        b.on_do(0, Do::Sort(SortBy::Name), &mut fx);
        assert_eq!(names(&b), ["z", "anh 10.png", "anh 2.png"]);
        b.on_do(0, Do::Sort(SortBy::Size), &mut fx);
        assert_eq!(names(&b), ["z", "anh 2.png", "anh 10.png"]);
    }

    #[test]
    fn the_preview_follows_a_single_picked_image() {
        let (mut b, mut fx) = opened(vec![file("a.png", 1), file("b.jpg", 2), file("c.txt", 3)]);
        let asked = |fx: &mut Vec<Effect>| {
            fx.drain(..)
                .filter_map(|e| match e {
                    Effect::Browse(Ask::Preview { id, path }) => Some((id, path)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        fx.clear();
        click(&mut b, 1_000, "a.png", false, false, &mut fx);
        let first = asked(&mut fx);
        assert_eq!(first.len(), 1);
        click(&mut b, 5_000, "b.jpg", false, false, &mut fx);
        let (id, path) = asked(&mut fx).remove(0);
        // Hình của ảnh trước đến muộn thì bỏ.
        let late = Data::Preview {
            id: first[0].0,
            path: first[0].1.clone(),
            shot: Shot::Failed,
        };
        b.on_data(late, &mut fx);
        assert_eq!(b.preview.as_ref().unwrap().shot, Shot::Loading);
        let shot = Shot::Failed;
        b.on_data(Data::Preview { id, path, shot }, &mut fx);
        assert_eq!(b.preview.as_ref().unwrap().shot, Shot::Failed);
        b.on_do(6_000, Do::ScrollSteps(1), &mut fx);
        assert!(asked(&mut fx).is_empty(), "không hỏi lại khi vẫn là ảnh đó");
        click(&mut b, 9_000, "a.png", true, false, &mut fx);
        assert!(b.preview.is_none(), "chọn hai mục thì không có gì để xem trước");
        click(&mut b, 12_000, "c.txt", false, false, &mut fx);
        assert_eq!(asked(&mut fx).len(), 1, "tệp chữ cũng xem trước được");
        b.on_do(13_000, Do::Pane, &mut fx);
        assert!(
            b.preview.is_none() && asked(&mut fx).is_empty(),
            "tắt khung thì thôi hỏi"
        );
    }

    #[test]
    fn hiding_a_row_also_unselects_it() {
        let secret = Entry {
            hidden: true,
            ..file("an.txt", 1)
        };
        let (mut b, mut fx) = opened(vec![file("a.txt", 1), file("b.txt", 1), secret]);
        assert_eq!(names(&b), ["a.txt", "b.txt"]);
        b.on_do(0, Do::ShowHidden, &mut fx);
        b.on_do(0, Do::SelectAll, &mut fx);
        assert_eq!(b.selected.len(), 3);
        b.on_do(0, Do::ShowHidden, &mut fx);
        b.on_do(0, Do::Query("a".into()), &mut fx);
        b.on_do(0, Do::Trash, &mut fx);
        assert_eq!(
            fx.last(),
            Some(&Effect::Browse(Ask::Run(Op::Trash(vec![r"C:\a\a.txt".into()]))))
        );
    }

    #[test]
    fn double_click_opens_and_modifiers_select() {
        let (mut b, mut fx) = opened(vec![folder("d"), file("a", 1), file("b", 1), file("c", 1)]);
        click(&mut b, 0, "a", false, false, &mut fx);
        click(&mut b, 900, "a", false, false, &mut fx);
        let opens = |fx: &[Effect]| fx.iter().any(|e| matches!(e, Effect::Browse(Ask::Open(_))));
        assert!(!opens(&fx), "hai lần bấm cách xa nhau không mở tệp");
        click(&mut b, 1_200, "a", false, false, &mut fx);
        assert_eq!(fx.pop(), Some(Effect::Browse(Ask::Open(vec![r"C:\a\a".into()]))));
        click(&mut b, 5_000, "c", false, true, &mut fx);
        assert_eq!(b.picked().len(), 3);
        click(&mut b, 5_100, "b", true, false, &mut fx);
        assert_eq!(b.picked(), [r"C:\a\a", r"C:\a\c"]);
        click(&mut b, 9_000, "d", false, false, &mut fx);
        click(&mut b, 9_100, "d", false, false, &mut fx);
        assert_eq!(b.path, r"C:\a\d");
        b.on_do(9_200, Do::Back, &mut fx);
        assert_eq!(b.path, r"C:\a");
        assert!(b.can_forward() && !b.can_back());
    }

    #[test]
    fn late_answers_are_dropped_and_going_up_marks_where_you_were() {
        let (mut b, mut fx) = opened(vec![folder("d")]);
        let old = b.seq;
        b.on_do(0, Do::Go(r"C:\a\d".into()), &mut fx);
        b.on_data(
            Data::Listed {
                seq: old,
                list: Ok(vec![file("cu", 1)]),
            },
            &mut fx,
        );
        assert!(b.loading && b.entries.is_empty());
        b.on_do(0, Do::Up, &mut fx);
        b.on_data(
            Data::Listed {
                seq: b.seq,
                list: Ok(vec![folder("c"), folder("d")]),
            },
            &mut fx,
        );
        assert_eq!(b.picked(), [r"C:\a\d"]);
    }

    #[test]
    fn new_folder_is_ready_to_be_named() {
        let (mut b, mut fx) = opened(vec![]);
        b.on_do(0, Do::NewFolder, &mut fx);
        b.on_data(
            Data::Done {
                made: vec![r"C:\a\moi".into()],
                rename: true,
                error: None,
                step: None,
            },
            &mut fx,
        );
        b.on_data(
            Data::Listed {
                seq: b.seq,
                list: Ok(vec![folder("moi")]),
            },
            &mut fx,
        );
        assert_eq!(b.rename.as_ref().unwrap().value, "moi");
        b.on_do(0, Do::RenameTyped("a:b".into()), &mut fx);
        b.on_do(0, Do::RenameSave(None), &mut fx);
        assert!(b.rename.as_ref().unwrap().problem.is_some());
        b.on_do(0, Do::RenameTyped("Ảnh cưới".into()), &mut fx);
        b.on_do(0, Do::RenameSave(None), &mut fx);
        assert!(b.rename.is_none());
        assert_eq!(
            fx.last(),
            Some(&Effect::Browse(Ask::Run(Op::Rename {
                path: r"C:\a\moi".into(),
                name: "Ảnh cưới".into()
            })))
        );
    }

    #[test]
    fn keyboard_walks_and_keeps_the_row_in_view() {
        let (mut b, mut fx) = opened((0..20).map(|i| file(&format!("t{i}"), 1)).collect());
        b.on_do(0, Do::MoveCursor { delta: 1, shift: false }, &mut fx);
        assert_eq!(b.picked(), [r"C:\a\t0"]);
        b.on_do(0, Do::MoveCursor { delta: 5, shift: true }, &mut fx);
        assert_eq!(b.picked().len(), 6);
        assert_eq!(b.scroll_px, ROW_H * 2.0);
        b.on_do(
            0,
            Do::Edge {
                last: true,
                shift: false,
            },
            &mut fx,
        );
        assert_eq!(b.picked(), [r"C:\a\t19"]);
        assert_eq!(b.scroll_px, ROW_H * 16.0);
    }

    #[test]
    fn typing_filters_and_enter_searches_deeper_or_goes_to_a_path() {
        let (mut b, mut fx) = opened(vec![file("mot", 1), file("hai", 1)]);
        b.on_do(0, Do::Query("Há".into()), &mut fx);
        assert_eq!(names(&b), ["hai"]);
        b.on_do(0, Do::Search("ha".into()), &mut fx);
        assert!(matches!(fx.last(), Some(Effect::Browse(Ask::Find { .. }))));
        b.on_do(0, Do::Search("d:/phim".into()), &mut fx);
        assert_eq!((b.path.as_str(), b.query.as_str(), b.deep), (r"D:\phim", "", false));
    }
    #[test]
    fn tabs_keep_their_place_and_history() {
        let (mut b, mut fx) = opened(vec![folder("d"), file("a", 1)]);
        b.on_do(0, Do::Go(r"C:\a\d".into()), &mut fx);
        b.on_do(0, Do::TabNew(Some(r"D:\phim".into())), &mut fx);
        assert_eq!((b.tab, b.tab_names()), (1, vec!["d".to_string(), "phim".into()]));
        assert!(!b.can_back(), "thẻ mới chưa đi đâu");
        b.on_do(0, Do::TabNext { back: false }, &mut fx);
        assert_eq!((b.tab, b.path.as_str(), b.can_back()), (0, r"C:\a\d", true));
        b.on_do(0, Do::Back, &mut fx);
        assert_eq!(b.tab_names(), ["a", "phim"]);
        // Mở thẻ ở phía sau thì vẫn đứng yên ở thẻ đang xem.
        let list = Ok(vec![folder("d"), folder("e")]);
        b.on_data(Data::Listed { seq: b.seq, list }, &mut fx);
        b.on_do(0, Do::SelectAll, &mut fx);
        b.on_do(0, Do::OpenTabs, &mut fx);
        assert_eq!((b.tab, b.tabs.len()), (0, 4));
        b.on_do(0, Do::TabClose(Some(1)), &mut fx);
        assert_eq!(b.tab_names(), ["a", "d", "e"]);
        b.on_do(0, Do::TabClose(None), &mut fx);
        assert_eq!((b.tab, b.path.as_str()), (0, r"C:\a\d"));
    }

    #[test]
    fn a_grid_walks_by_rows_and_scrolls_in_whole_rows() {
        let (mut b, mut fx) = opened((0..30).map(|i| file(&format!("t{i}.png"), 1)).collect());
        b.set_width(600.0);
        b.set_viewport(300.0);
        fx.clear();
        b.on_do(0, Do::Look(Look::Icons), &mut fx);
        assert_eq!(b.cols(), 5);
        let asked = |fx: &[Effect]| {
            fx.iter()
                .filter_map(|e| match e {
                    Effect::Browse(Ask::Pics { paths, turn, .. }) => Some((paths.len(), *turn)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let first = asked(&fx);
        assert_eq!(first.len(), 1, "xin hình một lần cho các mục đang thấy");
        fx.clear();
        b.on_do(0, Do::Dropping(false), &mut fx);
        assert!(asked(&fx).is_empty(), "không xin lại");
        b.on_do(0, Do::MoveSide { delta: 1, shift: false }, &mut fx);
        b.on_do(0, Do::MoveSide { delta: 1, shift: false }, &mut fx);
        b.on_do(0, Do::MoveCursor { delta: 1, shift: false }, &mut fx);
        assert_eq!(b.picked(), [r"C:\a\t6.png"]);
        b.on_do(
            0,
            Do::Edge {
                last: true,
                shift: false,
            },
            &mut fx,
        );
        let w = b.window();
        assert!(w.end == 30 && (w.scroll_px - w.max_scroll).abs() < 0.5);
        for i in w.start..w.end {
            let [x, y, cw, ch] = b.cell_rect(i);
            assert_eq!(
                b.item_at(x + cw * 0.5, (y + ch * 0.5).min(299.0)).map(|e| &e.path),
                b.row(i).map(|e| &e.path)
            );
        }
    }

    #[test]
    fn a_dragged_box_picks_what_it_touches() {
        let (mut b, mut fx) = opened((0..4).map(|i| file(&format!("t{i}"), 1)).collect());
        b.set_width(400.0);
        click(&mut b, 0, "t3", false, false, &mut fx);
        let drag = |to: f32, add| Do::Marquee {
            from: (10.0, 5.0),
            to: (60.0, to),
            add,
        };
        b.on_do(0, drag(ROW_H * 1.5, true), &mut fx);
        assert_eq!(b.picked().len(), 3);
        b.on_do(0, drag(ROW_H * 0.5, true), &mut fx);
        assert_eq!(b.picked(), [r"C:\a\t0", r"C:\a\t3"], "kéo lùi thì bỏ bớt");
        b.on_do(0, Do::MarqueeEnd, &mut fx);
        b.on_do(0, drag(ROW_H * 0.5, false), &mut fx);
        assert_eq!(b.picked(), [r"C:\a\t0"]);
    }

    #[test]
    fn dropping_moves_on_the_same_drive_and_copies_across() {
        let (mut b, mut fx) = opened(vec![folder("d")]);
        let mut drop = |paths: &[&str], to: Option<&str>, cut| {
            fx.clear();
            let paths = paths.iter().map(|p| p.to_string()).collect();
            let to = to.map(String::from);
            b.on_do(0, Do::Dropped { paths, to, cut }, &mut fx);
            match fx.pop() {
                Some(Effect::Browse(Ask::Run(Op::Bring { dir, cut, .. }))) => Some((dir, cut)),
                Some(Effect::Browse(Ask::Run(Op::Trash(_)))) => Some((BIN.into(), true)),
                _ => None,
            }
        };
        assert_eq!(drop(&[r"C:\x"], None, None), Some((r"C:\a".into(), true)));
        assert_eq!(drop(&[r"D:\x"], None, None), Some((r"C:\a".into(), false)));
        assert_eq!(
            drop(&[r"C:\x"], Some(r"C:\a\d"), Some(false)),
            Some((r"C:\a\d".into(), false))
        );
        assert_eq!(
            drop(&[r"C:\a\d"], Some(r"C:\a\d"), None),
            None,
            "không thả vào chính nó"
        );
        assert_eq!(drop(&[r"C:\x"], Some(BIN), None), Some((BIN.into(), true)));
        assert_eq!(drop(&[r"C:\x"], Some(PC), None), None);
    }

    #[test]
    fn undo_and_redo_hand_the_step_back_and_forth() {
        let (mut b, mut fx) = opened(vec![file("a", 1)]);
        let step = Step::Trashed(vec![r"C:\a\a".into()]);
        let done = |turn, error: Option<&str>| Data::Done {
            made: vec![],
            rename: false,
            step: error.is_none().then(|| (step.clone(), turn)),
            error: error.map(String::from),
        };
        b.on_data(done(Turn::New, None), &mut fx);
        assert!(b.can_undo() && !b.can_redo());
        b.on_do(0, Do::Undo, &mut fx);
        assert_eq!(fx.last(), Some(&Effect::Browse(Ask::Run(Op::Undo(step.clone())))));
        b.on_data(done(Turn::Undone, None), &mut fx);
        assert!(!b.can_undo() && b.can_redo());
        b.on_do(0, Do::Redo, &mut fx);
        assert_eq!(fx.last(), Some(&Effect::Browse(Ask::Run(Op::Redo(step.clone())))));
        b.on_data(done(Turn::Redone, None), &mut fx);
        assert!(b.can_undo() && !b.can_redo());
        // Làm việc khác thì không làm lại được nữa.
        b.on_data(done(Turn::Undone, None), &mut fx);
        b.on_data(done(Turn::New, None), &mut fx);
        assert!(!b.can_redo());
    }

    #[test]
    fn letters_jump_to_names_and_many_files_rename_together() {
        let (mut b, mut fx) = opened(vec![file("Ảnh.png", 1), file("an.txt", 1), file("bia", 1)]);
        b.on_do(0, Do::TypeAhead('b'), &mut fx);
        assert_eq!(b.picked(), [r"C:\a\bia"]);
        b.on_do(5_000, Do::TypeAhead('a'), &mut fx);
        b.on_do(5_200, Do::TypeAhead('n'), &mut fx);
        b.on_do(5_400, Do::TypeAhead('h'), &mut fx);
        assert_eq!(b.picked(), [r"C:\a\Ảnh.png"]);
        b.on_do(9_000, Do::SelectAll, &mut fx);
        b.on_do(9_000, Do::RenameStart, &mut fx);
        b.on_do(9_000, Do::RenameSave(Some("chuyến đi.png".into())), &mut fx);
        let Some(Effect::Browse(Ask::Run(Op::RenameMany(list)))) = fx.last() else {
            panic!("{fx:?}")
        };
        let new: Vec<&str> = list.iter().map(|x| x.1.as_str()).collect();
        assert_eq!(new[0], "chuyến đi (1).png");
        assert!(new.contains(&"chuyến đi (2).txt") && new.contains(&"chuyến đi (3)"));
    }

    #[test]
    fn shell_places_refuse_new_files_and_delete_for_good() {
        let (mut b, mut fx) = opened(vec![]);
        assert_eq!(up(r"C:\").as_deref(), Some(PC));
        assert_eq!(up(PC), None);
        b.on_do(0, Do::Go(BIN.into()), &mut fx);
        let rac = Entry {
            path: r"C:\$Recycle.Bin\S-1\$R1.txt".into(),
            from: r"C:\a".into(),
            ..file("a.txt", 1)
        };
        b.on_data(
            Data::Listed {
                seq: b.seq,
                list: Ok(vec![rac.clone()]),
            },
            &mut fx,
        );
        fx.clear();
        for what in [Do::NewFolder, Do::NewFile, Do::Paste] {
            b.on_do(0, what, &mut fx);
        }
        assert!(fx.is_empty(), "{fx:?}");
        b.on_do(0, Do::SelectAll, &mut fx);
        b.on_do(0, Do::Restore, &mut fx);
        assert_eq!(
            fx.pop(),
            Some(Effect::Browse(Ask::Run(Op::Restore(vec![rac.path.clone()]))))
        );
        b.on_do(0, Do::Trash, &mut fx);
        assert_eq!(fx.pop(), Some(Effect::Browse(Ask::Run(Op::Purge(vec![rac.path])))));
    }

    #[test]
    fn typed_paths_understand_environment_names() {
        // SAFETY: Tên biến chỉ test này dùng.
        unsafe { std::env::set_var("KHOALUME_TEP_THU", r"C:\thu") };
        assert_eq!(expand(r"%KHOALUME_TEP_THU%\a"), r"C:\thu\a");
        assert_eq!(expand(r"%khong co bien nay%\a"), r"%khong co bien nay%\a");
        assert_eq!(expand("100%"), "100%");
    }
}
