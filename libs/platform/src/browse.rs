//! Phần chạm đĩa của cửa sổ Tệp: đọc thư mục, tìm, và nhờ Windows chép, dời, đổi tên, bỏ vào Thùng rác.
//! Chép và dời đi qua `IFileOperation`, nên trùng tên, thiếu quyền hay hết chỗ đều có hộp thoại quen thuộc của Windows.

use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use khoalume_core::browse::{Data, Drive, Entry, FileKind, Known, Op, Places, Shot, Step, Turn, extension, is_virtual};
use khoalume_core::msg::{Emit, Event};
use khoalume_core::t;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SYSTEM, GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives,
    GetVolumeInformationW,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile};
use windows::Win32::System::Threading::{CREATE_NEW_CONSOLE, CREATE_NO_WINDOW};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::Win32::UI::Shell::{
    FILEOPERATION_FLAGS, FOF_ALLOWUNDO, FOF_NOCONFIRMMKDIR, FOF_RENAMEONCOLLISION, FOF_WANTNUKEWARNING,
    FOFX_ADDUNDORECORD, FOFX_RECYCLEONDELETE, FOFX_SHOWELEVATIONPROMPT, FOLDERID_Desktop, FOLDERID_Documents,
    FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Profile, FOLDERID_Videos, FileOperation,
    IFileOperation, IShellItem, IShellLinkW, KF_FLAG_DEFAULT, SHCreateItemFromParsingName, SHGetKnownFolderPath,
    ShellLink,
};
use windows::core::{HRESULT, HSTRING, Interface, PCWSTR};

mod log;
mod native;

use crate::sort::scan::to_wide_shell;
use crate::worker::aside;

const FOUND_MAX: usize = 2_000;
/// Đang tìm thì đưa kết quả lên dần theo nhịp này.
const FOUND_EVERY: Duration = Duration::from_millis(700);
/// Giữ phím mũi tên lướt qua cả loạt ảnh thì chỉ ảnh dừng lại mới được đọc.
const PREVIEW_REST: Duration = Duration::from_millis(60);
/// Chờ hình thu nhỏ của ảnh còn trên mây.
const CLOUD_WAIT: Duration = Duration::from_secs(8);
const CLOUD_ASK_AGAIN: Duration = Duration::from_millis(250);
const LOOK_EVERY: Duration = Duration::from_millis(1_500);
const PIN_WAIT: Duration = Duration::from_millis(900);
/// Biểu tượng lớn nhất cho tệp không có hình thu nhỏ.
const ICON_SIDE: u32 = 128;
const TEXT_BYTES: u64 = 16 * 1024;
const TEXT_LINES: usize = 60;
const TEXT_WIDE: usize = 160;
/// Người dùng bấm Huỷ trong hộp thoại của Windows: `COPYENGINE_E_USER_CANCELLED` và `ERROR_CANCELLED`.
const CANCELLED: [HRESULT; 2] = [HRESULT(0x8027_0000_u32 as i32), HRESULT(0x8007_04c7_u32 as i32)];

pub struct Browse {
    emit: Emit,
    /// Số của lần đọc mới nhất. Việc cũ thấy số đổi là tự dừng.
    seq: Arc<AtomicU64>,
    /// Số của ảnh đang được xem trước, và khoá để mỗi lúc chỉ giải mã một ảnh.
    preview: Arc<(AtomicU64, Mutex<()>)>,
    /// Như trên, cho hình trong lưới biểu tượng.
    pics: Arc<(AtomicU64, Mutex<()>)>,
}

/// Một thao tác đã xong: mục nên được chọn, có đổi tên luôn không, và cách hoàn tác.
#[derive(Default)]
struct Outcome {
    made: Vec<String>,
    rename: bool,
    step: Option<(Step, Turn)>,
}

impl Outcome {
    fn new(made: Vec<String>, step: Step) -> Self {
        let nothing = match &step {
            Step::Renamed(l) | Step::Moved(l) => l.is_empty(),
            Step::Made(l) | Step::Trashed(l) => l.is_empty(),
        };
        Self {
            made,
            rename: false,
            step: (!nothing).then_some((step, Turn::New)),
        }
    }

    fn made(made: Vec<String>) -> Self {
        Self::new(made.clone(), Step::Made(made))
    }
}

impl Browse {
    pub fn new(emit: Emit) -> Self {
        Self {
            emit,
            seq: Arc::default(),
            preview: Arc::default(),
            pics: Arc::default(),
        }
    }

    pub fn stop(&self, seq: u64) {
        self.seq.store(seq, Ordering::Release);
    }

    /// Đọc thư mục rồi để ý nó, tới khi có lần đọc khác.
    pub fn list(&self, seq: u64, path: String) {
        self.stop(seq);
        let (emit, now) = (self.emit.clone(), self.seq.clone());
        aside(move || {
            let current = || now.load(Ordering::Acquire) == seq;
            // Lấy mốc trước khi đọc: tệp tới giữa chừng thì lần nhìn sau sẽ thấy khác.
            let before = stamp(&path);
            let list = read(&path).map_err(|e| explain(&e));
            if !current() {
                return;
            }
            let failed = list.is_err();
            emit(Event::Browse(Data::Listed { seq, list }));
            if failed {
                return;
            }
            loop {
                std::thread::sleep(LOOK_EVERY);
                if !current() {
                    return;
                }
                if stamp(&path) != before {
                    return emit(Event::Browse(Data::Changed(path)));
                }
            }
        });
    }

    pub fn find(&self, seq: u64, root: String, query: String) {
        self.stop(seq);
        let (emit, now) = (self.emit.clone(), self.seq.clone());
        aside(move || {
            let current = || now.load(Ordering::Acquire) == seq;
            let tell = |list: Vec<Entry>, cut_short, done| {
                if current() {
                    emit(Event::Browse(Data::Found {
                        seq,
                        list,
                        cut_short,
                        done,
                    }));
                }
            };
            let (list, cut_short) = search(&root, &query, FOUND_MAX, current, |list| {
                tell(list.to_vec(), false, false);
            });
            tell(list, cut_short, true);
        });
    }

    /// Hình thu nhỏ của một ảnh, cạnh dài không quá `side` pixel.
    pub fn preview(&self, id: u64, path: String, side: u32) {
        self.preview.0.store(id, Ordering::Release);
        let (emit, now) = (self.emit.clone(), self.preview.clone());
        aside(move || {
            let current = || now.0.load(Ordering::Acquire) == id;
            std::thread::sleep(PREVIEW_REST);
            if !current() {
                return;
            }
            let _one = now.1.lock().unwrap_or_else(|e| e.into_inner());
            if !current() {
                return;
            }
            let shot = look_inside(&path, side, current);
            emit(Event::Browse(Data::Preview { id, path, shot }));
        });
    }

    /// Hình cho các ô của lưới, đưa lên từng cái một. Đổi thư mục hay kiểu xem thì thôi.
    pub fn pics(&self, turn: u64, paths: Vec<String>, side: u32) {
        self.pics.0.store(turn, Ordering::Release);
        let (emit, now) = (self.emit.clone(), self.pics.clone());
        aside(move || {
            let _one = now.1.lock().unwrap_or_else(|e| e.into_inner());
            for path in paths {
                if now.0.load(Ordering::Acquire) != turn {
                    return;
                }
                let app = matches!(kind_of(&path), FileKind::App);
                let pic = if app {
                    crate::icons::shell_item_icon(&path, side)
                } else {
                    crate::icons::thumbnail(&path, side)
                };
                if let Some(pic) = pic {
                    let pic = pic.0.shrunk(side);
                    emit(Event::Browse(Data::Pic { turn, path, pic }));
                }
            }
        });
    }

    pub fn open_with(&self, path: String) {
        self.tell_errors(move || native::open_with(&path));
    }

    pub fn properties(&self, paths: Vec<String>) {
        self.tell_errors(move || native::properties(&paths));
    }

    pub fn menu(&self, paths: Vec<String>, inside: bool) {
        self.tell_errors(move || native::menu(&paths, inside));
    }

    pub fn terminal(&self, dir: String) {
        self.tell_errors(move || open_terminal(&dir));
    }

    /// Việc không đổi gì trong danh sách, chỉ báo khi hỏng.
    fn tell_errors(&self, job: impl FnOnce() -> io::Result<()> + Send + 'static) {
        let emit = self.emit.clone();
        aside(move || {
            if let Err(e) = job() {
                emit(Event::Browse(Data::Done {
                    made: Vec::new(),
                    rename: false,
                    error: Some(explain(&e)),
                    step: None,
                }));
            }
        });
    }

    pub fn places(&self) {
        let emit = self.emit.clone();
        aside(move || {
            let known = known_folders();
            let drives = drives();
            // Ổ mạng đang mất kết nối có thể bắt chờ hàng chục giây, nên đưa phần còn lại lên trước.
            if drives.iter().any(|d| d.remote) {
                let quick = drives.iter().map(|d| if d.remote { d.bare() } else { d.full() });
                emit(Event::Browse(Data::Places(Places {
                    known: known.clone(),
                    pins: Vec::new(),
                    recent: Vec::new(),
                    drives: quick.collect(),
                })));
            }
            // Thư mục có sẵn ở trên thì không lặp lại trong phần đã ghim.
            let (mut pins, mut recent) = native::quick();
            for list in [&mut pins, &mut recent] {
                list.retain(|p| !known.iter().any(|(_, k)| k.eq_ignore_ascii_case(p)));
            }
            emit(Event::Browse(Data::Places(Places {
                known,
                pins,
                recent,
                drives: drives.iter().map(Volume::full).collect(),
            })));
        });
    }

    pub fn run(&self, op: Op) {
        let places = matches!(op, Op::Pin { .. });
        self.finish(move || perform_op(op));
        if places {
            // Windows ghi danh sách ghim chậm hơn một nhịp.
            let again = Self {
                emit: self.emit.clone(),
                seq: self.seq.clone(),
                preview: self.preview.clone(),
                pics: self.pics.clone(),
            };
            aside(move || {
                std::thread::sleep(PIN_WAIT);
                again.places();
            });
        }
    }

    pub fn paste(&self, paths: Vec<String>, cut: bool, dir: String) {
        self.finish(move || bring(&paths, &dir, cut));
    }

    fn finish(&self, job: impl FnOnce() -> io::Result<Outcome> + Send + 'static) {
        let emit = self.emit.clone();
        aside(move || {
            let (out, error) = match job() {
                Ok(out) => (out, None),
                Err(e) => (Outcome::default(), Some(explain(&e))),
            };
            emit(Event::Browse(Data::Done {
                made: out.made,
                rename: out.rename,
                step: out.step,
                error,
            }));
        });
    }
}

/// Loại tệp khi chỉ biết đường dẫn.
fn kind_of(path: &str) -> FileKind {
    FileKind::of(&Entry {
        name: path.rsplit('\\').next().unwrap_or(path).into(),
        ..Entry::default()
    })
}

/// Nội dung cho khung xem trước: vài dòng đầu của tệp chữ, hình thu nhỏ, hoặc biểu tượng của loại tệp.
fn look_inside(path: &str, side: u32, go_on: impl Fn() -> bool) -> Shot {
    let kind = kind_of(path);
    let name = path.rsplit('\\').next().unwrap_or(path);
    let plain = kind == FileKind::Code || matches!(extension(name).as_str(), "txt" | "md" | "log" | "csv" | "ini");
    if plain && let Some(lines) = head_lines(path) {
        return Shot::Text(lines);
    }
    if kind == FileKind::Image {
        return picture(path, side, go_on);
    }
    let pic = crate::icons::thumbnail(path, side).or_else(|| crate::icons::shell_item_icon(path, side.min(ICON_SIDE)));
    pic.map_or(Shot::Failed, |p| Shot::Ready(p.0.shrunk(side), None))
}

/// `None` khi tệp không phải chữ, hoặc còn nằm trên mây.
fn head_lines(path: &str) -> Option<Vec<String>> {
    use std::io::Read;
    if is_away(path) {
        return None;
    }
    let mut raw = Vec::new();
    fs::File::open(path).ok()?.take(TEXT_BYTES).read_to_end(&mut raw).ok()?;
    let text = match raw.as_slice() {
        [0xff, 0xfe, rest @ ..] => {
            let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
            String::from_utf16_lossy(&units)
        }
        _ if raw.contains(&0) => return None,
        _ => String::from_utf8_lossy(&raw).trim_start_matches('\u{feff}').to_string(),
    };
    let line = |l: &str| {
        l.replace('\t', "    ")
            .chars()
            .filter(|c| !c.is_control())
            .take(TEXT_WIDE)
            .collect()
    };
    Some(text.lines().take(TEXT_LINES).map(line).collect())
}

/// Tệp OneDrive còn trên mây: đọc nội dung là Windows tải cả tệp về.
fn is_away(path: &str) -> bool {
    fs::metadata(path)
        .map(|m| m.file_attributes() & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 | FILE_ATTRIBUTE_OFFLINE.0) != 0)
        .unwrap_or(false)
}

fn picture(path: &str, side: u32, go_on: impl Fn() -> bool) -> Shot {
    // Ảnh còn trên mây thì chỉ xin hình thu nhỏ.
    let away = is_away(path);
    let mut thumb = crate::icons::thumbnail(path, side);
    // Lần hỏi đầu Windows báo lỗi ngay trong lúc OneDrive còn đi lấy hình, nên hỏi lại vài lần.
    let since = Instant::now();
    while away && thumb.is_none() && since.elapsed() < CLOUD_WAIT {
        std::thread::sleep(CLOUD_ASK_AGAIN);
        if !go_on() {
            return Shot::Failed;
        }
        thumb = crate::icons::thumbnail(path, side);
    }
    let pic = thumb.or_else(|| {
        (!away)
            .then(|| crate::icons::decode_wic_file(Path::new(path), side))
            .flatten()
    });
    let Some(pic) = pic else {
        return Shot::Failed;
    };
    let pic = pic.0.shrunk(side);
    let size = (!away).then(|| crate::icons::picture_size(path)).flatten();
    // Ảnh chụp dọc thường lưu nằm ngang kèm lệnh xoay. Hình thu nhỏ đã xoay sẵn, nên kích thước xoay theo nó.
    let size = size.map(|(w, h)| {
        let turned = (pic.0.w > pic.0.h && w < h) || (pic.0.w < pic.0.h && w > h);
        if turned { (h, w) } else { (w, h) }
    });
    Shot::Ready(pic, size)
}

fn explain(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => t!(
            "Không tìm thấy, có thể đã bị dời hoặc xoá",
            "Not found. It may have been moved or deleted"
        )
        .into(),
        io::ErrorKind::PermissionDenied => t!("Windows không cho phép truy cập", "Windows denied access").into(),
        _ => e.to_string(),
    }
}

fn stamp(path: &str) -> Option<u64> {
    fs::metadata(path).ok().map(|m| m.last_write_time())
}

fn child(dir: &str, name: &str) -> String {
    format!("{}\\{name}", dir.trim_end_matches('\\'))
}

fn local_time(ft: u64) -> [u16; 5] {
    let ft = FILETIME {
        dwLowDateTime: ft as u32,
        dwHighDateTime: (ft >> 32) as u32,
    };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: Ba vùng nhớ đều nằm trên stack và sống hết lời gọi.
    let ok = unsafe {
        FileTimeToSystemTime(&ft, &mut utc).is_ok() && SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_ok()
    };
    if ok {
        [local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute]
    } else {
        [0; 5]
    }
}

/// Mục trong thư mục và cờ thuộc tính. Số liệu lấy ngay từ lần liệt kê, không mở từng tệp.
fn entry(dir: &str, e: &fs::DirEntry) -> Option<(Entry, u32)> {
    let m = e.metadata().ok()?;
    let attr = m.file_attributes();
    // Tên có ký tự hỏng thì chép ra chữ là thành tên khác, thao tác sẽ trúng nhầm tệp.
    let name = e.file_name().into_string().ok()?;
    let is_dir = attr & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
    let entry = Entry {
        path: child(dir, &name),
        name,
        dir: is_dir,
        size: if is_dir { 0 } else { m.file_size() },
        modified: local_time(m.last_write_time()),
        hidden: attr & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0,
        from: String::new(),
    };
    Some((entry, attr))
}

fn read(path: &str) -> io::Result<Vec<Entry>> {
    // `\\\\máy` không có tên chia sẻ thì cũng chỉ Shell liệt kê được.
    let server = path
        .strip_prefix(r"\\")
        .is_some_and(|rest| !rest.is_empty() && !rest.contains('\\'));
    if is_virtual(path) || server {
        return native::list(path);
    }
    Ok(fs::read_dir(path)?
        .flatten()
        .filter_map(|e| Some(entry(path, &e)?.0))
        .collect())
}

/// Tìm theo tên trong cả cây thư mục. Không đi vào thư mục ẩn và liên kết, để không lặp vòng.
fn search(
    root: &str,
    query: &str,
    max: usize,
    go_on: impl Fn() -> bool,
    mut progress: impl FnMut(&[Entry]),
) -> (Vec<Entry>, bool) {
    let query = khoalume_core::search::bare(query);
    let (mut out, mut told, mut last) = (Vec::new(), 0, Instant::now());
    let mut dirs = std::collections::VecDeque::from([root.to_string()]);
    while let Some(dir) = dirs.pop_front() {
        if !go_on() {
            break;
        }
        let Ok(list) = fs::read_dir(&dir) else { continue };
        for (e, attr) in list.flatten().filter_map(|e| entry(&dir, &e)) {
            if e.dir && !e.hidden && attr & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 {
                dirs.push_back(e.path.clone());
            }
            if khoalume_core::search::bare(&e.name).contains(&query) {
                if out.len() == max {
                    return (out, true);
                }
                out.push(e);
            }
        }
        if out.len() > told && last.elapsed() >= FOUND_EVERY {
            (told, last) = (out.len(), Instant::now());
            progress(&out);
        }
    }
    (out, false)
}

fn known_folders() -> Vec<(Known, String)> {
    [
        (Known::Home, FOLDERID_Profile),
        (Known::Desktop, FOLDERID_Desktop),
        (Known::Downloads, FOLDERID_Downloads),
        (Known::Documents, FOLDERID_Documents),
        (Known::Pictures, FOLDERID_Pictures),
        (Known::Music, FOLDERID_Music),
        (Known::Videos, FOLDERID_Videos),
    ]
    .into_iter()
    .filter_map(|(known, id)| {
        // SAFETY: Chuỗi do Windows cấp, chép ra rồi trả lại ngay.
        let path = unsafe {
            let raw = SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None).ok()?;
            let path = raw.to_string().ok();
            CoTaskMemFree(Some(raw.0.cast()));
            path?
        };
        Some((known, path))
    })
    .collect()
}

struct Volume {
    path: String,
    remote: bool,
    removable: bool,
}

/// Giá trị của `GetDriveTypeW`.
const REMOVABLE: u32 = 2;
const REMOTE: u32 = 4;
const CDROM: u32 = 5;

fn drives() -> Vec<Volume> {
    // SAFETY: Chỉ đọc danh sách ổ đang có.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| {
            let path = format!("{}:\\", (b'A' + i) as char);
            // SAFETY: Chuỗi kết thúc bằng NUL và sống hết lời gọi.
            let kind = unsafe { GetDriveTypeW(&HSTRING::from(&path)) };
            (kind >= REMOVABLE).then_some(Volume {
                path,
                remote: kind == REMOTE,
                removable: matches!(kind, REMOVABLE | CDROM),
            })
        })
        .collect()
}

impl Volume {
    fn bare(&self) -> Drive {
        Drive {
            path: self.path.clone(),
            label: String::new(),
            removable: self.removable,
            room: None,
        }
    }

    fn full(&self) -> Drive {
        let root = HSTRING::from(&self.path);
        let (mut free, mut total, mut name) = (0, 0, [0u16; 261]);
        // SAFETY: Mọi vùng ghi nằm trên stack và sống hết hai lời gọi.
        let (room, named) = unsafe {
            (
                GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).is_ok(),
                GetVolumeInformationW(&root, Some(&mut name), None, None, None, None).is_ok(),
            )
        };
        let end = name.iter().position(|&c| c == 0).unwrap_or(0);
        Drive {
            label: if named {
                String::from_utf16_lossy(&name[..end])
            } else {
                String::new()
            },
            room: (room && total > 0).then_some((free, total)),
            ..self.bare()
        }
    }
}

/// Mục mà Windows sẽ thao tác. Windows tự bỏ dấu chấm và dấu cách cuối tên, tức là trúng nhầm tệp khác, nên từ chối luôn.
fn item(path: &str) -> io::Result<IShellItem> {
    if path.ends_with(['.', ' ']) {
        return Err(io::Error::other(t!(
            "Tên kết thúc bằng dấu chấm hoặc dấu cách, Windows không xử lý được",
            "Windows can’t handle names that end with a dot or a space"
        )));
    }
    let wide = to_wide_shell(Path::new(path));
    // SAFETY: `wide` kết thúc bằng NUL và sống hết lời gọi, COM đã khởi tạo trên luồng này.
    unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) }.map_err(io::Error::from)
}

/// Việc hoàn tác được. Trả về từng mục đã xong: chỗ cũ và chỗ mới.
fn perform(
    flags: FILEOPERATION_FLAGS,
    fill: impl FnOnce(&IFileOperation) -> io::Result<()>,
) -> io::Result<Vec<(String, String)>> {
    perform_raw(flags | FOF_ALLOWUNDO | FOFX_ADDUNDORECORD, fill)
}

/// Người dùng bấm Huỷ thì coi như xong, không báo lỗi.
fn perform_raw(
    flags: FILEOPERATION_FLAGS,
    fill: impl FnOnce(&IFileOperation) -> io::Result<()>,
) -> io::Result<Vec<(String, String)>> {
    let _com = crate::icons::ComGuard::init();
    // SAFETY: COM STA đã khởi tạo, đối tượng chỉ dùng trên luồng này.
    let op: IFileOperation = unsafe { CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER) }?;
    // SAFETY: Như trên.
    unsafe { op.SetOperationFlags(flags | FOFX_SHOWELEVATIONPROMPT) }?;
    let (sink, seen) = log::sink();
    // SAFETY: Như trên, đối tượng ghi nhật ký sống tới khi `op` xong.
    unsafe { op.Advise(&sink) }?;
    fill(&op)?;
    // SAFETY: Như trên. Lời gọi tự bơm tin nhắn cho hộp thoại của nó.
    match unsafe { op.PerformOperations() } {
        Err(e) if !CANCELLED.contains(&e.code()) => Err(e.into()),
        _ => Ok(std::mem::take(&mut *seen.lock().unwrap())),
    }
}

fn exists(path: &str) -> bool {
    fs::symlink_metadata(to_path(path)).is_ok()
}

/// Đường dẫn dài hơn 248 ký tự cần dạng `\\\\?\\` thì các hàm đọc tệp mới nhận.
fn to_path(path: &str) -> std::path::PathBuf {
    let wide = to_wide_shell(Path::new(path));
    String::from_utf16_lossy(&wide[..wide.len() - 1]).into()
}

fn file_name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

fn dir_of(path: &str) -> String {
    khoalume_core::browse::parent(path).unwrap_or_default()
}

fn perform_op(op: Op) -> io::Result<Outcome> {
    match op {
        Op::Trash(paths) => {
            trash(&paths)?;
            let gone = paths.into_iter().filter(|p| !exists(p)).collect();
            Ok(Outcome::new(Vec::new(), Step::Trashed(gone)))
        }
        Op::Rename { path, name } => rename_many(&[(path, name)]),
        Op::RenameMany(list) => rename_many(&list),
        Op::NewFolder { dir, name } => Ok(Outcome {
            rename: true,
            ..Outcome::made(vec![fresh(&dir, &name, |p| fs::create_dir(p))?])
        }),
        Op::NewFile { dir, name } => Ok(Outcome {
            rename: true,
            ..Outcome::made(vec![fresh(&dir, &name, |p| fs::File::create_new(p).map(drop))?])
        }),
        Op::Delete(paths) => delete(&paths).map(|()| Outcome::default()),
        Op::Bring { paths, dir, cut } => bring(&paths, &dir, cut),
        Op::Link(paths) => {
            let made = paths.iter().map(|p| shortcut(p)).collect::<io::Result<_>>()?;
            Ok(Outcome::made(made))
        }
        Op::Zip { paths, dir } => Ok(Outcome::made(vec![zip(&paths, &dir)?])),
        Op::Unzip(paths) => {
            let made = paths.iter().map(|p| unzip(p)).collect::<io::Result<_>>()?;
            Ok(Outcome::made(made))
        }
        Op::Restore(paths) => native::restore(&paths).map(|()| Outcome::default()),
        Op::Purge(paths) => native::purge(&paths).map(|()| Outcome::default()),
        Op::EmptyBin => native::empty_bin().map(|()| Outcome::default()),
        Op::Pin { path, on } => native::pin(&path, on).map(|()| Outcome::default()),
        Op::Undo(step) => {
            let made = turn_back(&step)?;
            Ok(Outcome {
                made,
                rename: false,
                step: Some((step, Turn::Undone)),
            })
        }
        Op::Redo(step) => {
            let made = turn_again(&step)?;
            Ok(Outcome {
                made,
                rename: false,
                step: Some((step, Turn::Redone)),
            })
        }
    }
}

fn turn_back(step: &Step) -> io::Result<Vec<String>> {
    match step {
        Step::Renamed(list) => {
            let list: Vec<_> = list
                .iter()
                .map(|(old, new)| (new.clone(), file_name(old).into()))
                .collect();
            rename_many(&list).map(|o| o.made)
        }
        Step::Moved(list) => move_exact(list.iter().map(|(old, new)| (new, old))),
        Step::Made(list) => trash(list).map(|()| Vec::new()),
        Step::Trashed(list) => native::bring_back(list).map(|()| list.clone()),
    }
}

fn turn_again(step: &Step) -> io::Result<Vec<String>> {
    match step {
        Step::Renamed(list) => {
            let list: Vec<_> = list
                .iter()
                .map(|(old, new)| (old.clone(), file_name(new).into()))
                .collect();
            rename_many(&list).map(|o| o.made)
        }
        Step::Moved(list) => move_exact(list.iter().map(|(old, new)| (old, new))),
        Step::Made(list) => native::bring_back(list).map(|()| list.clone()),
        Step::Trashed(list) => trash(list).map(|()| Vec::new()),
    }
}

/// Dời từng mục về đúng chỗ và đúng tên đã ghi.
fn move_exact<'a>(list: impl Iterator<Item = (&'a String, &'a String)>) -> io::Result<Vec<String>> {
    let done = perform(FOF_NOCONFIRMMKDIR, |op| {
        for (from, to) in list {
            let (it, dir) = (item(from)?, item(&dir_of(to))?);
            // SAFETY: Các đối tượng và chuỗi sống hết lời gọi.
            unsafe { op.MoveItem(&it, &dir, &HSTRING::from(file_name(to)), None) }?;
        }
        Ok(())
    })?;
    Ok(done.into_iter().map(|d| d.1).collect())
}

fn delete(paths: &[String]) -> io::Result<()> {
    // Không có `FOF_ALLOWUNDO` là xoá hẳn, và Windows hiện hộp thoại hỏi lại.
    perform_raw(FOF_WANTNUKEWARNING, |op| {
        for p in paths {
            let it = item(p)?;
            // SAFETY: Hai đối tượng cùng thuộc luồng này.
            unsafe { op.DeleteItem(&it, None) }?;
        }
        Ok(())
    })
    .map(drop)
}

fn bring(paths: &[String], dir: &str, cut: bool) -> io::Result<Outcome> {
    // Thứ có sẵn mà bị ghi đè thì không tính là mới, để hoàn tác không xoá nhầm nó.
    let old: std::collections::HashSet<String> = fs::read_dir(to_path(dir))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_lowercase())
        .collect();
    let done = transfer(paths, dir, cut)?;
    let new = |p: &String| exists(p) && !old.contains(&file_name(p).to_lowercase());
    let made: Vec<String> = done.iter().map(|d| d.1.clone()).filter(|p| exists(p)).collect();
    let step = if cut {
        Step::Moved(done.into_iter().filter(|(from, to)| new(to) && !exists(from)).collect())
    } else {
        Step::Made(made.iter().filter(|p| new(p)).cloned().collect())
    };
    Ok(Outcome::new(made, step))
}

fn shortcut(path: &str) -> io::Result<String> {
    let stem = file_name(path.trim_end_matches('\\'));
    let name = khoalume_core::tf!("{stem} - Lối tắt.lnk", "{stem} - Shortcut.lnk").replace(':', "");
    fresh(&dir_of(path), &name, |to| {
        // Giữ chỗ trước, để không ghi đè lối tắt có sẵn.
        fs::File::create_new(to)?;
        // SAFETY: COM đã khởi tạo trên luồng này, các chuỗi sống hết lời gọi.
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(path))?;
            link.SetWorkingDirectory(&HSTRING::from(dir_of(path)))?;
            link.cast::<IPersistFile>()?.Save(&HSTRING::from(to), true)?;
        }
        Ok(())
    })
}

/// `tar.exe` có sẵn trong Windows, đọc và ghi được cả zip.
fn tar(args: &[&str]) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let out = std::process::Command::new(child(&root, r"System32\tar.exe"))
        .args(args)
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()?;
    if out.status.success() {
        return Ok(());
    }
    let why = String::from_utf8_lossy(&out.stderr);
    Err(io::Error::other(why.lines().next().unwrap_or("tar").trim().to_string()))
}

fn zip(paths: &[String], dir: &str) -> io::Result<String> {
    let first = paths.first().map(|p| file_name(p)).unwrap_or_default();
    let whole = paths.len() == 1 && Path::new(&paths[0]).is_dir();
    let stem = if whole {
        first
    } else {
        first
            .rsplit_once('.')
            .map_or(first, |(s, _)| if s.is_empty() { first } else { s })
    };
    let to = free_name(dir, &format!("{stem}.zip"));
    let mut args = vec!["-a", "-c", "--options", "zip:hdrcharset=UTF-8", "-f", &to];
    let dirs: Vec<String> = paths.iter().map(|p| dir_of(p)).collect();
    // Tên bắt đầu bằng `-` hoặc `@` thì tar hiểu thành lệnh.
    let names: Vec<String> = paths
        .iter()
        .map(|p| file_name(p))
        .map(|n| {
            if n.starts_with(['-', '@']) {
                format!("./{n}")
            } else {
                n.into()
            }
        })
        .collect();
    for (dir, name) in dirs.iter().zip(&names) {
        args.extend(["-C", dir, name]);
    }
    tar(&args).inspect_err(|_| {
        // Nén dở thì bỏ tệp hỏng vừa tạo ra.
        let _ = fs::remove_file(&to);
    })?;
    Ok(to)
}

/// Giải nén vào một thư mục mới cùng tên, nằm cạnh tệp nén.
fn unzip(path: &str) -> io::Result<String> {
    let name = file_name(path);
    let stem = name.rsplit_once('.').map_or(name, |n| n.0);
    let stem = stem.strip_suffix(".tar").unwrap_or(stem);
    let to = fresh(&dir_of(path), stem, |p| fs::create_dir(p))?;
    tar(&["-x", "-f", path, "-C", &to]).inspect_err(|_| {
        // Chỉ dọn được khi thư mục còn trống, đã giải nén được gì thì giữ lại.
        let _ = fs::remove_dir(&to);
    })?;
    Ok(to)
}

fn open_terminal(dir: &str) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    let wt = std::env::var("LOCALAPPDATA").map(|d| child(&d, r"Microsoft\WindowsApps\wt.exe"));
    if let Ok(wt) = wt
        && std::process::Command::new(wt).args(["-d", dir]).spawn().is_ok()
    {
        return Ok(());
    }
    std::process::Command::new("powershell.exe")
        .current_dir(dir)
        .creation_flags(CREATE_NEW_CONSOLE.0)
        .spawn()
        .map(drop)
}

fn trash(paths: &[String]) -> io::Result<()> {
    // `FOF_WANTNUKEWARNING`: thứ gì không vào được Thùng rác thì Windows hỏi trước khi xoá hẳn.
    perform(FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING, |op| {
        for p in paths {
            let it = item(p)?;
            // SAFETY: Hai đối tượng cùng thuộc luồng này.
            unsafe { op.DeleteItem(&it, None) }?;
        }
        Ok(())
    })
    .map(drop)
}

fn rename_many(list: &[(String, String)]) -> io::Result<Outcome> {
    let done = perform(FILEOPERATION_FLAGS(0), |op| {
        for (path, name) in list {
            let it = item(path)?;
            // SAFETY: Đối tượng và chuỗi sống hết lời gọi.
            unsafe { op.RenameItem(&it, &HSTRING::from(name), None) }?;
        }
        Ok(())
    })?;
    let made = done.iter().map(|d| d.1.clone()).collect();
    Ok(Outcome::new(made, Step::Renamed(done)))
}

/// Tên thứ `n` khi trùng: `Ảnh.png`, `Ảnh (2).png`.
fn numbered(name: &str, n: u32) -> String {
    if n == 1 {
        return name.into();
    }
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.contains(' ') => format!("{stem} ({n}).{ext}"),
        _ => format!("{name} ({n})"),
    }
}

fn free_name(dir: &str, name: &str) -> String {
    let all = (1..1_000).map(|n| child(dir, &numbered(name, n)));
    all.into_iter().find(|p| !exists(p)).unwrap_or_else(|| child(dir, name))
}

/// Tạo mục mới, trùng tên thì thêm số. `make` phải báo lỗi khi tên đã có.
fn fresh(dir: &str, name: &str, make: impl Fn(&str) -> io::Result<()>) -> io::Result<String> {
    for n in 1..1_000 {
        let path = child(dir, &numbered(name, n));
        match make(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

/// Chép hoặc dời vào `dir`, trả về chỗ cũ và chỗ mới của từng mục.
fn transfer(paths: &[String], dir: &str, cut: bool) -> io::Result<Vec<(String, String)>> {
    let here = |p: &String| {
        khoalume_core::browse::parent(p)
            .is_some_and(|d| d.eq_ignore_ascii_case(&khoalume_core::browse::clean_path(dir)))
    };
    // Dời vào đúng chỗ đang nằm thì không có gì để làm.
    let todo: Vec<&String> = paths.iter().filter(|p| !cut || !here(p)).collect();
    if todo.is_empty() {
        return Ok(Vec::new());
    }
    // Chép tại chỗ thì tự thêm đuôi "- Copy", còn lại trùng tên là Windows hỏi.
    let flags = if !cut && todo.iter().all(|p| here(p)) {
        FOF_RENAMEONCOLLISION
    } else {
        FOF_NOCONFIRMMKDIR
    };
    let mut done = perform(flags, |op| {
        let to = item(dir)?;
        for p in &todo {
            let it = item(p)?;
            // SAFETY: Các đối tượng cùng thuộc luồng này.
            unsafe {
                if cut {
                    op.MoveItem(&it, &to, None, None)
                } else {
                    op.CopyItem(&it, &to, None, None)
                }
            }?;
        }
        Ok(())
    })?;
    // Windows báo cả các tệp nằm trong thư mục được chép, ở đây chỉ cần mục trên cùng.
    done.retain(|(from, _)| todo.iter().any(|p| p.eq_ignore_ascii_case(from)));
    Ok(done)
}

/// Mở thư mục bằng File Explorer của Windows.
pub fn open_in_explorer(path: &str) {
    crate::desktop::open_file(Path::new(path));
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(String);

    impl Dir {
        fn new(name: &str) -> Self {
            let base = crate::shelf::long_path(std::env::temp_dir().to_str().unwrap());
            let dir = child(&base, &format!("khoalume-tep-{name}-{}", std::process::id()));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }

        fn file(&self, name: &str, text: &str) -> String {
            let p = child(&self.0, name);
            fs::write(&p, text).unwrap();
            p
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn pictures_come_back_small_with_their_real_size() {
        use khoalume_core::data::Bitmap;
        let _com = crate::icons::ComGuard::init();
        let d = Dir::new("anh");
        let bmp = Bitmap {
            w: 600,
            h: 300,
            px: [40, 90, 200, 255].repeat(600 * 300),
        };
        let path = child(&d.0, "ngang.png");
        fs::write(&path, crate::icons::encode_png_wic(&bmp).unwrap()).unwrap();
        let Shot::Ready(pic, size) = picture(&path, 200, || true) else {
            panic!("không có hình")
        };
        assert_eq!((pic.0.w, pic.0.h), (200, 100));
        assert_eq!(size, Some((600, 300)));
        let mid = &pic.0.px[(50 * 200 + 100) * 4..][..4];
        assert!(
            mid.iter().zip([40u8, 90, 200, 255]).all(|(a, b)| a.abs_diff(b) < 8),
            "{mid:?}"
        );
        assert_eq!(
            picture(&d.file("hong.png", "không phải ảnh"), 200, || true),
            Shot::Failed
        );
        assert_eq!(picture(&child(&d.0, "khong co.png"), 200, || false), Shot::Failed);
    }

    #[test]
    fn lists_names_sizes_and_local_time() {
        let d = Dir::new("doc");
        d.file("Báo cáo.txt", "12345");
        fs::create_dir(child(&d.0, "con")).unwrap();
        let mut list = read(&d.0).unwrap();
        list.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(
            (list[0].name.as_str(), list[0].size, list[0].dir),
            ("Báo cáo.txt", 5, false)
        );
        assert!(list[0].modified[0] >= 2024 && !list[0].hidden);
        assert!(list[1].dir && Path::new(&list[1].path).is_dir());
        assert!(read(&child(&d.0, "khong co")).is_err());
    }

    #[test]
    fn search_goes_deep_stops_at_the_limit_and_when_told() {
        let d = Dir::new("tim");
        let sub = child(&d.0, "con");
        fs::create_dir(&sub).unwrap();
        for i in 0..5 {
            fs::write(child(&sub, &format!("Hoá đơn {i}.pdf")), "").unwrap();
        }
        let (all, cut) = search(&d.0, "hoa don", 10, || true, |_| {});
        assert_eq!((all.len(), cut), (5, false));
        let (some, cut) = search(&d.0, "hoá", 3, || true, |_| {});
        assert_eq!((some.len(), cut), (3, true));
        assert!(search(&d.0, "hoá", 10, || false, |_| {}).0.is_empty());
    }

    #[test]
    fn makes_renames_copies_and_moves_real_files() {
        let d = Dir::new("lam");
        let new = |name: &str| fresh(&d.0, name, |p| fs::create_dir(p)).unwrap();
        let (one, two) = (new("Moi"), new("Moi"));
        assert!(one.ends_with(r"\Moi") && two.ends_with(r"\Moi (2)"));
        let a = d.file("a.txt", "nội dung");
        assert_eq!(
            transfer(std::slice::from_ref(&a), &one, false).unwrap(),
            [(a.clone(), child(&one, "a.txt"))]
        );
        assert!(Path::new(&a).exists());
        transfer(std::slice::from_ref(&a), &two, true).unwrap();
        assert!(!Path::new(&a).exists());
        let b = rename_many(&[(child(&two, "a.txt"), "Đổi tên.txt".into())])
            .unwrap()
            .made
            .remove(0);
        assert_eq!(fs::read_to_string(&b).unwrap(), "nội dung");
        // Dời vào chỗ đang nằm là đứng yên, chép tại chỗ là thêm một bản.
        assert!(transfer(std::slice::from_ref(&b), &two, true).unwrap().is_empty());
        transfer(std::slice::from_ref(&b), &two, false).unwrap();
        assert_eq!(read(&two).unwrap().len(), 2);
        assert!(item(&child(&d.0, "a.")).is_err());
    }

    #[test]
    fn places_have_a_home_and_the_system_drive() {
        assert!(
            known_folders()
                .iter()
                .any(|(k, p)| *k == Known::Home && Path::new(p).is_dir())
        );
        let all = drives();
        let c = all.iter().find(|d| d.path == r"C:\").unwrap().full();
        assert!(c.room.is_some_and(|(free, total)| free < total));
    }

    #[test]
    fn moves_renames_and_copies_can_be_undone_and_redone() {
        let d = Dir::new("hoan-tac");
        let (a, sub) = (d.file("a.txt", "x"), child(&d.0, "trong"));
        fs::create_dir(&sub).unwrap();
        let run = |op: Op| perform_op(op.clone()).unwrap_or_else(|e| panic!("{op:?}: {e}"));
        let there = |p: &str| Path::new(p).exists();

        let step = |o: Outcome| o.step.unwrap().0;
        let moved = step(run(Op::Bring {
            paths: vec![a.clone()],
            dir: sub.clone(),
            cut: true,
        }));
        let to = child(&sub, "a.txt");
        assert_eq!(moved, Step::Moved(vec![(a.clone(), to.clone())]));
        assert_eq!(run(Op::Undo(moved.clone())).made, std::slice::from_ref(&a));
        assert!(there(&a) && !there(&to));
        run(Op::Redo(moved.clone()));
        assert!(!there(&a) && there(&to));
        run(Op::Undo(moved));

        let named = step(run(Op::RenameMany(vec![(a.clone(), "Ảnh (1).txt".into())])));
        let new = child(&d.0, "Ảnh (1).txt");
        assert!(there(&new));
        run(Op::Undo(named));
        assert!(there(&a) && !there(&new));

        // Chép tại chỗ thì Windows tự đặt tên, và tên đó phải được ghi lại.
        let copied = run(Op::Bring {
            paths: vec![a.clone()],
            dir: d.0.clone(),
            cut: false,
        });
        let [copy] = &copied.made[..] else {
            panic!("{:?}", copied.made)
        };
        assert!(there(copy) && *copy != a);
        // Tệp có sẵn không bao giờ bị ghi thành mục mới.
        assert_eq!(copied.step.unwrap().0, Step::Made(vec![copy.clone()]));
    }

    #[test]
    fn zips_and_unzips_vietnamese_names() {
        let d = Dir::new("nen");
        let sub = child(&d.0, "Ảnh cưới");
        fs::create_dir(&sub).unwrap();
        fs::write(child(&sub, "chú thích.txt"), "nội dung").unwrap();
        let one = d.file("@ghi chú.txt", "một");
        let made = perform_op(Op::Zip {
            paths: vec![sub, one],
            dir: d.0.clone(),
        })
        .unwrap()
        .made;
        assert_eq!(made, [child(&d.0, "Ảnh cưới.zip")]);
        let out = perform_op(Op::Unzip(made)).unwrap().made.remove(0);
        assert_eq!(out, child(&d.0, "Ảnh cưới (2)"));
        assert_eq!(
            fs::read_to_string(child(&out, r"Ảnh cưới\chú thích.txt")).unwrap(),
            "nội dung"
        );
        assert_eq!(fs::read_to_string(child(&out, "@ghi chú.txt")).unwrap(), "một");
        assert!(perform_op(Op::Unzip(vec![d.file("hong.zip", "không phải zip")])).is_err());
        assert!(!Path::new(&child(&d.0, "hong")).exists());
    }

    #[test]
    fn makes_shortcuts_and_new_files_without_overwriting() {
        let _com = crate::icons::ComGuard::init();
        let d = Dir::new("tao");
        let a = d.file("a.txt", "x");
        let made = perform_op(Op::Link(vec![a.clone(), a])).unwrap().made;
        assert!(made.len() == 2 && made[0] != made[1]);
        assert!(made.iter().all(|p| fs::metadata(p).unwrap().len() > 0));
        let new = |_| {
            let op = Op::NewFile {
                dir: d.0.clone(),
                name: "Tệp mới.txt".into(),
            };
            perform_op(op).unwrap().made.remove(0)
        };
        assert_eq!(
            [1, 2].map(new),
            ["Tệp mới.txt", "Tệp mới (2).txt"].map(|n| child(&d.0, n))
        );
    }

    #[test]
    fn text_files_show_their_first_lines() {
        let _com = crate::icons::ComGuard::init();
        let d = Dir::new("chu");
        let Shot::Text(lines) = look_inside(&d.file("a.md", "# Tựa\n\tdòng\n"), 200, || true) else {
            panic!()
        };
        assert_eq!(lines, ["# Tựa", "    dòng"]);
        assert!(head_lines(&d.file("b.txt", "a\0b")).is_none());
        assert!(matches!(
            look_inside(&d.file("c.zip", "PK"), 200, || true),
            Shot::Ready(..)
        ));
    }

    #[test]
    fn shell_places_list_drives_and_open_the_bin() {
        let _com = crate::icons::ComGuard::init();
        let pc = read(khoalume_core::browse::PC).unwrap();
        assert!(pc.iter().any(|e| e.dir && e.path == r"C:\"), "{pc:?}");
        assert!(read(khoalume_core::browse::BIN).is_ok());
    }

    /// Bỏ một tệp tạm vào Thùng rác thật, đưa về, rồi xoá lại.
    #[test]
    #[ignore = "đụng Thùng rác thật"]
    fn trashes_and_restores_a_real_file() {
        let _com = crate::icons::ComGuard::init();
        let d = Dir::new("rac");
        let a = d.file("khoalume-thu-xoa.txt", "x");
        let step = perform_op(Op::Trash(vec![a.clone()])).unwrap().step.unwrap().0;
        assert!(!Path::new(&a).exists());
        let bin = read(khoalume_core::browse::BIN).unwrap();
        let e = bin
            .iter()
            .find(|e| e.name == "khoalume-thu-xoa.txt" && e.from == d.0)
            .unwrap_or_else(|| panic!("{bin:#?}"));
        assert_eq!(e.from, d.0);
        perform_op(Op::Undo(step)).unwrap();
        assert_eq!(fs::read_to_string(&a).unwrap(), "x");
        // Dọn những tệp chính test này từng để lại.
        let mine = |e: &&Entry| e.name == "khoalume-thu-xoa.txt" && e.from.contains(r"\khoalume-tep-rac-");
        for e in read(khoalume_core::browse::BIN).unwrap().iter().filter(mine) {
            fs::remove_file(&e.path).unwrap();
            let _ = fs::remove_file(e.path.replacen(r"\$R", r"\$I", 1));
        }
    }

    /// Truy cập nhanh của máy đang chạy: mọi mục đều là thư mục.
    #[test]
    fn quick_access_holds_only_folders() {
        let _com = crate::icons::ComGuard::init();
        let (pins, recent) = native::quick();
        for path in pins.iter().chain(&recent) {
            assert!(!Path::new(path).is_file(), "có tệp lẫn trong Truy cập nhanh");
        }
        assert!(read(khoalume_core::browse::RECENT).unwrap().iter().all(|e| e.dir));
    }

    /// Ghim một thư mục tạm vào Truy cập nhanh thật rồi bỏ ghim.
    #[test]
    #[ignore = "đụng Truy cập nhanh thật"]
    fn pins_and_unpins_a_real_folder() {
        let _com = crate::icons::ComGuard::init();
        let d = Dir::new("ghim");
        let before = native::quick().0;
        let wait = |want: bool| {
            (0..30).any(|_| {
                std::thread::sleep(Duration::from_millis(200));
                native::quick().0.contains(&d.0) == want
            })
        };
        native::pin(&d.0, true).unwrap();
        let on = wait(true);
        native::pin(&d.0, false).unwrap();
        let off = wait(false);
        assert!(on && off, "ghim {on}, bỏ ghim {off}");
        assert_eq!(native::quick().0, before);
    }
}
