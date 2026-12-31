//! Vài việc lẻ với desktop: chép mã vào clipboard, mở file, đọc tên hiển thị của tài khoản.

use std::io;
use std::path::Path;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::NetworkManagement::NetManagement::{NERR_Success, NetApiBufferFree, NetUserGetInfo, USER_INFO_10};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{CF_HDROP, CF_UNICODETEXT};
use windows::Win32::System::WindowsProgramming::GetUserNameW;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

/// Chép mã đăng nhập. Báo Windows không lưu vào lịch sử clipboard và không đồng bộ sang máy khác.
/// `owner` là cửa sổ của luồng đang gọi: không có chủ thì Windows có thể không nhận dữ liệu.
pub fn copy_secret(owner: HWND, text: &str) -> io::Result<()> {
    copy_text(owner, text, true)
}

fn copy_text(owner: HWND, text: &str, private: bool) -> io::Result<()> {
    let wide: Vec<u8> = text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    // SAFETY: Clipboard mở và đóng trên cùng luồng. Vùng nhớ đặt thành công thì thuộc về Windows.
    unsafe {
        // App khác thường chỉ giữ clipboard vài mili giây.
        let mut tries = 0;
        while let Err(e) = OpenClipboard(Some(owner)) {
            tries += 1;
            if tries == 5 {
                return Err(e.into());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let result = (|| {
            EmptyClipboard()?;
            // Đặt cờ trước: cờ nào không đặt được thì mã cũng không được chép.
            if private {
                for name in [
                    w!("ExcludeClipboardContentFromMonitorProcessing"),
                    w!("CanIncludeInClipboardHistory"),
                    w!("CanUploadToCloudClipboard"),
                ] {
                    put(RegisterClipboardFormatW(name), &0u32.to_le_bytes())?;
                }
            }
            put(u32::from(CF_UNICODETEXT.0), &wide)
        })();
        let _ = CloseClipboard();
        result
    }
}

/// Chép như bình thường.
pub fn copy(owner: HWND, text: &str) -> io::Result<()> {
    copy_text(owner, text, false)
}

/// Chép hoặc cắt tệp theo đúng cách File Explorer làm, nên dán qua lại được giữa hai bên.
pub fn copy_files(owner: HWND, paths: &[String], cut: bool) -> io::Result<()> {
    // `DROPFILES`: chỗ bắt đầu danh sách, một điểm, `fNC`, rồi `fWide` bật.
    let mut list: Vec<u8> = [20u32, 0, 0, 0, 1].into_iter().flat_map(u32::to_le_bytes).collect();
    for p in paths {
        list.extend(p.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    }
    list.extend([0, 0]);
    // `DROPEFFECT_MOVE` là 2, `DROPEFFECT_COPY | DROPEFFECT_LINK` là 5.
    let effect: u32 = if cut { 2 } else { 5 };
    let _open = Opened::new(owner)?;
    // SAFETY: Clipboard đang mở trên luồng này.
    unsafe {
        EmptyClipboard()?;
        put(
            RegisterClipboardFormatW(w!("Preferred DropEffect")),
            &effect.to_le_bytes(),
        )?;
    }
    put(u32::from(CF_HDROP.0), &list)
}

/// Các tệp đang nằm trong clipboard, và có phải vừa cắt không.
pub fn clipboard_files(owner: HWND) -> io::Result<Option<(Vec<String>, bool)>> {
    let _open = Opened::new(owner)?;
    // SAFETY: Clipboard đang mở. Các khối nhớ thuộc về Windows, chỉ đọc trong lúc khoá.
    unsafe {
        let Ok(block) = GetClipboardData(u32::from(CF_HDROP.0)) else {
            return Ok(None);
        };
        let drop = HDROP(block.0);
        let mut paths = Vec::new();
        for i in 0..DragQueryFileW(drop, u32::MAX, None) {
            let mut buf = vec![0; DragQueryFileW(drop, i, None) as usize + 1];
            let got = DragQueryFileW(drop, i, Some(&mut buf)) as usize;
            // Tên hỏng mà chép gần đúng thì sẽ trúng nhầm tệp khác.
            paths.extend(String::from_utf16(&buf[..got]));
        }
        let mut cut = false;
        if let Ok(block) = GetClipboardData(RegisterClipboardFormatW(w!("Preferred DropEffect"))) {
            let block = HGLOBAL(block.0);
            let at = GlobalLock(block).cast::<u32>();
            if !at.is_null() {
                cut = GlobalSize(block) >= 4 && at.read_unaligned() & 2 != 0;
                let _ = GlobalUnlock(block);
            }
        }
        Ok((!paths.is_empty()).then_some((paths, cut)))
    }
}

struct Opened;

impl Opened {
    fn new(owner: HWND) -> io::Result<Self> {
        let mut tries = 0;
        // SAFETY: Mở và đóng trên cùng luồng. App khác thường chỉ giữ clipboard vài mili giây.
        while let Err(e) = unsafe { OpenClipboard(Some(owner)) } {
            tries += 1;
            if tries == 5 {
                return Err(e.into());
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Ok(Self)
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: Khớp với lần mở thành công trên cùng luồng.
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

fn put(format: u32, bytes: &[u8]) -> io::Result<()> {
    // SAFETY: Khối vừa cấp đủ `bytes.len()` byte. Chỉ giải phóng khi Windows không nhận.
    unsafe {
        let block: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let to = GlobalLock(block).cast::<u8>();
        if to.is_null() {
            let e = io::Error::last_os_error();
            let _ = GlobalFree(Some(block));
            return Err(e);
        }
        to.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
        let _ = GlobalUnlock(block);
        if let Err(e) = SetClipboardData(format, Some(HANDLE(block.0))) {
            let _ = GlobalFree(Some(block));
            return Err(e.into());
        }
    }
    Ok(())
}

/// Mở file bằng app mặc định. Loại file chưa có app mặc định thì mở bằng Notepad.
pub fn open_file(path: &Path) {
    if crate::apps::is_shortcut(path) {
        let _ = crate::apps::launch_shortcut(path);
        return;
    }
    let file = HSTRING::from(path);
    // SAFETY: Các chuỗi sống hết lời gọi. Trả về trên 32 là đã mở.
    unsafe {
        let opened = ShellExecuteW(None, w!("open"), &file, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
        if opened.0 as usize <= 32 {
            let quoted = HSTRING::from(format!("\"{}\"", path.display()));
            ShellExecuteW(
                None,
                w!("open"),
                w!("notepad.exe"),
                &quoted,
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }
}

/// Tên hiển thị của tài khoản đang đăng nhập. Tài khoản không đặt tên, tài khoản miền
/// hoặc của công ty thì dùng tên đăng nhập, không hỏi máy chủ miền vì có thể phải chờ lâu.
pub fn display_name() -> String {
    let mut user = [0u16; 257];
    let mut len = user.len() as u32;
    let mut info: *mut u8 = std::ptr::null_mut();
    // SAFETY: Bộ đệm đủ cho UNLEN + 1. Kết quả do Windows cấp được chép ra rồi trả lại.
    unsafe {
        if GetUserNameW(Some(PWSTR(user.as_mut_ptr())), &mut len).is_err() {
            return String::new();
        }
        let login = PCWSTR(user.as_ptr()).to_string().unwrap_or_default();
        if NetUserGetInfo(PCWSTR::null(), PCWSTR(user.as_ptr()), 10, &mut info) != NERR_Success {
            return shown_name("", &login);
        }
        let full = (*info.cast::<USER_INFO_10>())
            .usri10_full_name
            .to_string()
            .unwrap_or_default();
        NetApiBufferFree(Some(info.cast()));
        shown_name(&full, &login)
    }
}

fn shown_name(full: &str, login: &str) -> String {
    let full = full.trim();
    if full.is_empty() { login.trim() } else { full }.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_name_is_a_single_trimmed_line() {
        let name = display_name();
        assert_eq!(name.trim(), name);
        assert!(!name.is_empty() && !name.contains(['\n', '\0']));
    }

    #[test]
    fn accounts_without_a_full_name_show_the_login_name() {
        assert_eq!(shown_name("  ", "minh"), "minh");
        assert_eq!(shown_name(" Minh Anh ", "minh"), "Minh Anh");
    }
}

#[test]
#[ignore = "Đo riêng, không in tên"]
fn perf_startup_name() {
    let start = std::time::Instant::now();
    std::hint::black_box(display_name());
    eprintln!("Tên lần đầu {:?}", start.elapsed());
    crate::worker::measure_poll("Tên", 1, 100, display_name);
}
