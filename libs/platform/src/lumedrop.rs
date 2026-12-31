//! LumeDrop: máy chủ nhỏ trong mạng nhà, nhận tệp từ trình duyệt của điện thoại.
//!
//! Chỉ mở khi người dùng bấm bật, chỉ nghe ở địa chỉ mạng trong nhà, và tự tắt sau 10 phút không dùng. Địa chỉ có một
//! mã ngẫu nhiên đổi sau mỗi lần bật: không có mã thì mọi yêu cầu đều nhận 404. Nội dung đi qua HTTP nên không mã hoá.

use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use khoalume_core::lumedrop::{Item, Step, Update};
use khoalume_core::msg::{Emit, Event};
use khoalume_core::{lang, t, tf};
use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
use windows::Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW};
use windows::core::HSTRING;

const IDLE: Duration = Duration::from_secs(600);
/// Nhịp xem có ai kết nối. Chỉ chạy trong lúc đang bật.
const LOOK: Duration = Duration::from_millis(150);
/// Điện thoại im quá lâu giữa chừng thì coi như đứt.
const SILENCE: Duration = Duration::from_secs(30);
const HEAD_MAX: usize = 16 * 1024;
const GUESTS: usize = 12;
const REPORT: Duration = Duration::from_millis(120);

struct Session {
    stop: AtomicBool,
    busy: AtomicUsize,
    /// Số mili giây từ `born` tới lần dùng gần nhất.
    used: AtomicU64,
    born: Instant,
    token: String,
    dir: PathBuf,
    emit: Emit,
}

pub struct LumeDrop {
    emit: Emit,
    live: Mutex<Option<Arc<Session>>>,
}

impl LumeDrop {
    pub fn new(emit: Emit) -> Self {
        Self {
            emit,
            live: Mutex::new(None),
        }
    }

    pub fn start(&self) {
        self.stop();
        let say = |why: &str| (self.emit)(Event::LumeDrop(Update::Off(Some(why.into()))));
        let (Some(token), Some(dir)) = (token(), folder()) else {
            return say(t!(
                "Không mở được thư mục nhận tệp",
                "Could not open the receiving folder"
            ));
        };
        let session = Arc::new(Session {
            stop: AtomicBool::new(false),
            busy: AtomicUsize::new(0),
            used: AtomicU64::new(0),
            born: Instant::now(),
            token,
            dir,
            emit: self.emit.clone(),
        });
        *self.live.lock().unwrap_or_else(|e| e.into_inner()) = Some(session.clone());
        crate::worker::aside(move || {
            let why = match crate::taskmgr::home_address() {
                Some(ip) => serve(&session, ip).err().map(|e| e.to_string()),
                None => Some(t!("Máy tính chưa nối mạng trong nhà", "This PC is not on a local network").into()),
            };
            // Người dùng tự tắt thì giao diện đã biết, và có thể đã bật lượt mới.
            if !session.stop.swap(true, SeqCst) {
                (session.emit)(Event::LumeDrop(Update::Off(why)));
            }
        });
    }

    pub fn stop(&self) {
        if let Some(old) = self.live.lock().unwrap_or_else(|e| e.into_inner()).take() {
            old.stop.store(true, SeqCst);
        }
    }
}

impl Drop for LumeDrop {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Thư mục LumeDrop trong Tải về, tạo nếu chưa có.
pub fn folder() -> Option<PathBuf> {
    let dir = crate::downloads::downloads_folder()?.join("LumeDrop");
    fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// 80 bit ngẫu nhiên viết bằng 16 chữ dễ gõ.
fn token() -> Option<String> {
    let mut bytes = [0u8; 16];
    // SAFETY: Windows ghi đúng độ dài vùng đệm, dùng bộ sinh số của hệ thống.
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }
        .ok()
        .ok()?;
    let letters = b"abcdefghijkmnpqrstuvwxyz23456789";
    Some(bytes.iter().map(|b| letters[usize::from(b % 32)] as char).collect())
}

fn serve(s: &Arc<Session>, ip: Ipv4Addr) -> io::Result<()> {
    let listener = TcpListener::bind((ip, 0))?;
    listener.set_nonblocking(true)?;
    let url = format!("http://{}/{}", listener.local_addr()?, s.token);
    if s.stop.load(SeqCst) {
        return Ok(());
    }
    (s.emit)(Event::LumeDrop(Update::On(url)));
    while !s.stop.load(SeqCst) {
        match listener.accept() {
            Ok((stream, _)) if s.busy.load(SeqCst) < GUESTS => {
                s.busy.fetch_add(1, SeqCst);
                let guest = Guest(s.clone());
                let spawned = thread::Builder::new().name("lumedrop".into()).spawn(move || {
                    let _ = answer(&guest.0, stream);
                });
                drop(spawned);
            }
            Ok(_) => {}
            Err(_) => {
                let quiet = s
                    .born
                    .elapsed()
                    .saturating_sub(Duration::from_millis(s.used.load(SeqCst)));
                if s.busy.load(SeqCst) == 0 && quiet > IDLE {
                    return Ok(());
                }
                thread::sleep(LOOK);
            }
        }
    }
    Ok(())
}

/// Một kết nối đang mở, tự trừ khi xong dù kết thúc kiểu gì.
struct Guest(Arc<Session>);

impl Drop for Guest {
    fn drop(&mut self) {
        self.0.busy.fetch_sub(1, SeqCst);
    }
}

impl Session {
    fn touch(&self) {
        self.used.store(self.born.elapsed().as_millis() as u64, SeqCst);
    }
}

struct Head {
    method: String,
    path: String,
    query: String,
    length: Option<u64>,
}

/// Đọc phần đầu của yêu cầu. `None` khi sai dạng hoặc quá dài.
fn read_head(from: &mut impl Read) -> Option<Head> {
    let mut raw = Vec::with_capacity(1024);
    let mut one = [0u8; 1];
    while !raw.ends_with(b"\r\n\r\n") {
        if raw.len() >= HEAD_MAX || from.read(&mut one).ok()? == 0 {
            return None;
        }
        raw.push(one[0]);
    }
    let text = String::from_utf8(raw).ok()?;
    let mut lines = text.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, target) = (first.next()?, first.next()?);
    let mut length = None;
    for line in lines {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.eq_ignore_ascii_case("content-length") {
            // Hai độ dài khác nhau là yêu cầu bị giả mạo.
            let value = value.trim().parse().ok()?;
            if length.replace(value).is_some_and(|old| old != value) {
                return None;
            }
        }
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    Some(Head {
        method: method.into(),
        path: path.into(),
        query: query.into(),
        length,
    })
}

fn answer(s: &Session, stream: TcpStream) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(SILENCE))?;
    stream.set_write_timeout(Some(SILENCE))?;
    let mut out = stream.try_clone()?;
    let mut from = BufReader::with_capacity(256 * 1024, stream);
    let Some(head) = read_head(&mut from) else {
        return Ok(());
    };
    let rest = head
        .path
        .strip_prefix('/')
        .and_then(|p| p.strip_prefix(s.token.as_str()));
    let (status, kind, body) = match (head.method.as_str(), rest) {
        ("GET", Some("" | "/")) => {
            s.touch();
            ("200 OK", "text/html; charset=utf-8", page())
        }
        ("POST", Some("/send")) => {
            s.touch();
            let status = match receive(s, &head, &mut from) {
                Ok(()) => "200 OK",
                Err(e) if e.kind() == io::ErrorKind::StorageFull => "507 Insufficient Storage",
                Err(_) => "400 Bad Request",
            };
            s.touch();
            (status, "text/plain", String::new())
        }
        _ => ("404 Not Found", "text/plain", String::new()),
    };
    write!(
        out,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'\r\n\r\n{body}",
        body.len(),
    )?;
    out.shutdown(Shutdown::Write)?;
    // Đóng ngay khi bên kia còn đang gửi thì điện thoại chỉ thấy đứt mạng, không thấy câu trả lời.
    out.set_read_timeout(Some(Duration::from_millis(500)))?;
    let until = Instant::now() + Duration::from_secs(2);
    let mut bin = [0u8; 8192];
    while Instant::now() < until && from.read(&mut bin).is_ok_and(|n| n > 0) {}
    Ok(())
}

fn page() -> String {
    let pc = std::env::var("COMPUTERNAME").unwrap_or_default();
    let safe: String = pc
        .chars()
        .filter(|c| c.is_alphanumeric() || "-_ ".contains(*c))
        .collect();
    [
        (
            "{lang}",
            ["vi", "en", "tr"]
                .get(usize::from(lang::active()))
                .copied()
                .unwrap_or("en")
                .into(),
        ),
        ("{to}", tf!("Gửi tới máy tính {safe}", "Send to {safe}")),
        ("{pick}", t!("Chọn ảnh hoặc tệp", "Choose photos or files").into()),
        (
            "{hint}",
            t!("Chọn được nhiều tệp một lúc", "You can pick several at once").into(),
        ),
        ("{wait}", t!("Đang chờ", "Waiting").into()),
        ("{done}", t!("Đã gửi", "Sent").into()),
        ("{full}", t!("Máy tính hết chỗ", "The PC is full").into()),
        ("{fail}", t!("Không gửi được", "Could not send").into()),
    ]
    .into_iter()
    .fold(include_str!("lumedrop.html").to_string(), |page, (key, text)| {
        // Chữ nằm cả trong chuỗi JavaScript, nên không để dấu nháy đơn lọt vào.
        page.replace(key, &text.replace('\'', "’"))
    })
}

/// Tệp đang nhận dở, tự xoá nếu chưa nhận trọn.
struct Partial(PathBuf);

impl Drop for Partial {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn receive(s: &Session, head: &Head, from: &mut impl Read) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let size = head.length.ok_or(io::ErrorKind::InvalidInput)?;
    let raw = head
        .query
        .split('&')
        .find_map(|p| p.strip_prefix("name="))
        .and_then(unescape)
        .unwrap_or_default();
    let mut item = Item {
        id: NEXT.fetch_add(1, SeqCst),
        name: clean_name(&raw),
        path: String::new(),
        size,
        got: 0,
        step: Step::Coming,
    };
    let tell = |item: &Item| (s.emit)(Event::LumeDrop(Update::Item(item.clone())));
    tell(&item);
    let saved = store(s, &mut item, from, &tell);
    match &saved {
        Ok(path) => {
            item.path = path.to_string_lossy().into();
            // Trùng tên thì tệp đã được đổi tên lúc lưu.
            if let Some(name) = path.file_name() {
                item.name = name.to_string_lossy().into();
            }
            item.step = Step::Done;
        }
        Err(_) => item.step = Step::Failed,
    }
    tell(&item);
    saved.map(drop)
}

fn store(s: &Session, item: &mut Item, from: &mut impl Read, tell: &impl Fn(&Item)) -> io::Result<PathBuf> {
    let part = Partial(s.dir.join(format!(".{}-{}.lumedrop", std::process::id(), item.id)));
    let mut file = File::create(&part.0)?;
    let mut buf = vec![0u8; 256 * 1024];
    let mut told = Instant::now();
    while item.got < item.size {
        if s.stop.load(SeqCst) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let want = buf
            .len()
            .min(usize::try_from(item.size - item.got).unwrap_or(usize::MAX));
        let n = from.read(&mut buf[..want])?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        file.write_all(&buf[..n])?;
        item.got += n as u64;
        if told.elapsed() >= REPORT {
            told = Instant::now();
            tell(item);
        }
    }
    drop(file);
    // Đánh dấu tệp từ nơi khác tới như trình duyệt vẫn làm, để Windows hỏi trước khi chạy. Ổ không phải NTFS thì bỏ qua.
    let mut mark = part.0.clone().into_os_string();
    mark.push(":Zone.Identifier");
    let _ = fs::write(mark, "[ZoneTransfer]\r\nZoneId=3\r\n");
    settle(&part.0, &s.dir, &item.name)
}

/// Đổi sang tên thật mà không bao giờ ghi đè tệp có sẵn.
fn settle(part: &Path, dir: &Path, name: &str) -> io::Result<PathBuf> {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    let from = HSTRING::from(part);
    for i in 1..1000 {
        let to = dir.join(if i == 1 {
            name.to_string()
        } else {
            format!("{stem} ({i}){ext}")
        });
        // SAFETY: Hai chuỗi sống hết lời gọi. Không có cờ thay thế nên Windows từ chối khi đích đã có.
        match unsafe { MoveFileExW(&from, &HSTRING::from(to.as_path()), MOVE_FILE_FLAGS(0)) } {
            Ok(()) => return Ok(to),
            Err(_) if to.exists() => {}
            Err(e) => return Err(e.into()),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

/// Tên an toàn trên Windows: bỏ đường dẫn, ký tự cấm, ký tự đảo chiều chữ và tên dành riêng.
fn clean_name(raw: &str) -> String {
    let name: String = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .chars()
        .filter(
            |c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'),
        )
        .map(|c| {
            if c.is_control() || r#"<>:"|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let name = name.trim().trim_end_matches(['.', ' ']);
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    let ext: String = ext.chars().take(20).collect();
    let stem: String = stem.chars().take(120).collect();
    let base = stem
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    let numbered = |p: &str| {
        base.strip_prefix(p)
            .is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c)))
    };
    let reserved = matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "DESKTOP"
    ) || numbered("COM")
        || numbered("LPT");
    match (stem.is_empty(), reserved) {
        (true, _) => t!("Tệp", "File").into(),
        (_, true) => format!("_{stem}{ext}"),
        _ => format!("{stem}{ext}"),
    }
}

fn unescape(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        out.push(if b == b'%' {
            let mut digit = || char::from(bytes.next()?).to_digit(16);
            (digit()? * 16 + digit()?) as u8
        } else {
            b
        });
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Room {
        s: Arc<Session>,
        url: String,
        seen: Arc<Mutex<Vec<Item>>>,
    }

    impl Drop for Room {
        fn drop(&mut self) {
            self.s.stop.store(true, SeqCst);
            let _ = fs::remove_dir_all(&self.s.dir);
        }
    }

    /// Mở máy chủ ở địa chỉ chỉ máy này gọi được, lưu vào một thư mục tạm.
    fn room(name: &str) -> Room {
        let dir = std::env::temp_dir().join(format!("khoalume-lumedrop-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (tx, rx) = std::sync::mpsc::channel();
        let (tx, log) = (Mutex::new(tx), seen.clone());
        let emit: Emit = Arc::new(move |e| match e {
            Event::LumeDrop(Update::On(url)) => drop(tx.lock().unwrap().send(url)),
            Event::LumeDrop(Update::Item(i)) => log.lock().unwrap().push(i),
            _ => {}
        });
        let s = Arc::new(Session {
            stop: AtomicBool::new(false),
            busy: AtomicUsize::new(0),
            used: AtomicU64::new(0),
            born: Instant::now(),
            token: token().unwrap(),
            dir,
            emit,
        });
        let host = s.clone();
        thread::spawn(move || serve(&host, Ipv4Addr::LOCALHOST));
        let url = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        Room { s, url, seen }
    }

    fn ask(room: &Room, head: &str, body: &[u8]) -> String {
        let host = room.url.strip_prefix("http://").unwrap().split('/').next().unwrap();
        let mut c = TcpStream::connect(host).unwrap();
        c.write_all(head.as_bytes()).unwrap();
        c.write_all(body).unwrap();
        let _ = c.shutdown(Shutdown::Write);
        let mut out = String::new();
        let _ = c.read_to_string(&mut out);
        out
    }

    fn send(room: &Room, name: &str, body: &[u8]) -> String {
        let head = format!(
            "POST /{}/send?name={name} HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
            room.s.token,
            body.len()
        );
        ask(room, &head, body)
    }

    fn files(room: &Room) -> Vec<String> {
        let mut all: Vec<_> = fs::read_dir(&room.s.dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        all.sort();
        all
    }

    #[test]
    fn phone_opens_the_page_and_sends_files() {
        let room = room("gui");
        let page = ask(&room, &format!("GET /{} HTTP/1.1\r\n\r\n", room.s.token), b"");
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("<input id=\"f\""));
        for key in [
            "{lang}", "{to}", "{pick}", "{hint}", "{wait}", "{done}", "{full}", "{fail}",
        ] {
            assert!(!page.contains(key), "{key}");
        }
        let body: Vec<u8> = (0..700_000u32).map(|i| (i * 31 % 251) as u8).collect();
        for _ in 0..2 {
            assert!(send(&room, "%E1%BA%A3nh%20bi%E1%BB%83n.jpg", &body).starts_with("HTTP/1.1 200"));
        }
        assert!(send(&room, "trong.txt", b"").starts_with("HTTP/1.1 200"));
        assert_eq!(files(&room), ["trong.txt", "ảnh biển (2).jpg", "ảnh biển.jpg"]);
        assert_eq!(fs::read(room.s.dir.join("ảnh biển (2).jpg")).unwrap(), body);
        let mark = fs::read_to_string(format!("{}:Zone.Identifier", room.s.dir.join("ảnh biển.jpg").display()));
        assert!(mark.unwrap().contains("ZoneId=3"));
        let seen = room.seen.lock().unwrap();
        let done: Vec<_> = seen.iter().filter(|i| i.step == Step::Done).collect();
        assert_eq!(done.len(), 3);
        assert!(done[1].path.ends_with("ảnh biển (2).jpg") && done[1].got == 700_000);
    }

    #[test]
    fn strangers_and_broken_uploads_leave_nothing() {
        let room = room("chan");
        for path in ["/", "/favicon.ico", "/sai/send?name=a", "/aaaaaaaaaaaaaaaa"] {
            for method in ["GET", "POST"] {
                let got = ask(
                    &room,
                    &format!("{method} {path} HTTP/1.1\r\nContent-Length: 0\r\n\r\n"),
                    b"",
                );
                assert!(got.starts_with("HTTP/1.1 404"), "{method} {path}");
            }
        }
        // Đứt giữa chừng, và không nói độ dài.
        let head = format!("POST /{}/send?name=a.bin HTTP/1.1\r\n", room.s.token);
        assert!(ask(&room, &format!("{head}Content-Length: 5000\r\n\r\n"), b"ngan").starts_with("HTTP/1.1 400"));
        assert!(ask(&room, &format!("{head}\r\n"), b"").starts_with("HTTP/1.1 400"));
        assert!(files(&room).is_empty());
        assert_eq!(room.seen.lock().unwrap().last().unwrap().step, Step::Failed);
        // Tắt rồi thì không ai vào được nữa.
        let host = room
            .url
            .strip_prefix("http://")
            .unwrap()
            .split('/')
            .next()
            .unwrap()
            .to_string();
        room.s.stop.store(true, SeqCst);
        thread::sleep(LOOK * 4);
        assert!(TcpStream::connect(host).is_err());
    }

    #[test]
    fn names_stay_inside_the_folder() {
        for (raw, want) in [
            (r"..\..\Windows\a.txt", "a.txt"),
            ("../../x/anh.jpg", "anh.jpg"),
            ("C:evil.exe", "C_evil.exe"),
            ("a.txt:ẩn", "a.txt_ẩn"),
            ("con.txt", "_con.txt"),
            ("COM1", "_COM1"),
            ("desktop.ini", "_desktop.ini"),
            ("anh\u{202e}gpj.exe", "anhgpj.exe"),
            ("  ten dai . . ", "ten dai"),
            (".gitignore", ".gitignore"),
        ] {
            assert_eq!(clean_name(raw), want, "{raw}");
        }
        assert!(!clean_name("").is_empty() && !clean_name("..").is_empty());
        let long = clean_name(&format!("{}.jpeg", "ệ".repeat(400)));
        assert!(long.ends_with(".jpeg") && long.chars().count() < 150);
        assert_eq!(unescape("a%20b%"), None);
        assert_eq!(unescape("%ff"), None);
    }

    /// Để mở trang bằng trình duyệt thật: địa chỉ ghi vào KHOALUME_OUT, chỉ máy này gọi được.
    #[test]
    #[ignore = "đứng chờ trình duyệt trong hai phút"]
    fn wait_for_a_browser() {
        let Some(out) = std::env::var_os("KHOALUME_OUT") else {
            return;
        };
        let room = room("web");
        fs::write(Path::new(&out).join("lumedrop-url.txt"), &room.url).unwrap();
        for _ in 0..120 {
            thread::sleep(Duration::from_secs(1));
            fs::write(Path::new(&out).join("lumedrop-files.txt"), files(&room).join("\n")).unwrap();
        }
    }

    #[test]
    #[ignore = "mở cổng thật trong mạng nhà"]
    fn real_address() {
        println!("có địa chỉ: {}", crate::taskmgr::home_address().is_some());
    }
}
