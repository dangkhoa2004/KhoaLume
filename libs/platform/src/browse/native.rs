//! Những việc của cửa sổ Tệp phải nhờ Windows Shell: các chỗ ảo như Thùng rác, menu đầy đủ của Windows, Thuộc tính,
//! và Truy cập nhanh.

use std::cell::RefCell;
use std::io;
use std::time::{Duration, Instant};

use khoalume_core::browse::{BIN, Entry, RECENT};
use khoalume_core::t;
use windows::Win32::Foundation::{ERROR_CANCELLED, FILETIME, HWND, LPARAM, LRESULT, POINT, PROPERTYKEY, WPARAM};
use windows::Win32::System::Com::{CoTaskMemFree, IDataObject};
use windows::Win32::System::SystemServices::{SFGAO_FILESYSTEM, SFGAO_FLAGS, SFGAO_FOLDER, SFGAO_STREAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_DataObject, BHID_EnumItems, BHID_SFObject, BHID_SFUIObject, CMF_EXTENDEDVERBS, CMF_NORMAL, CMIC_MASK_PTINVOKE,
    CMINVOKECOMMANDINFO, CMINVOKECOMMANDINFOEX, DefSubclassProc, IContextMenu, IContextMenu2, IContextMenu3,
    IEnumShellItems, ILFree, IShellFolder, IShellItem, IShellItem2, IShellItemArray, OAIF_ALLOW_REGISTRATION,
    OAIF_EXEC, OPENASINFO, SHCreateShellItemArrayFromIDLists, SHERB_NOSOUND, SHEmptyRecycleBinW, SHGetIDListFromObject,
    SHMultiFileProperties, SHOpenWithDialog, SIGDN, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY,
    SetWindowSubclass,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, CreateWindowExW, DestroyMenu, DestroyWindow, DispatchMessageW, EnumThreadWindows, GetCursorPos,
    IsWindowVisible, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, SW_SHOWNORMAL,
    SetForegroundWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenuEx, TranslateMessage, WINDOW_EX_STYLE,
    WM_DRAWITEM, WM_INITMENUPOPUP, WM_MEASUREITEM, WM_MENUCHAR, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{BOOL, GUID, HSTRING, Interface, PCSTR, PCWSTR, w};

use super::{CANCELLED, item, local_time};

const RECYCLE: GUID = GUID::from_u128(0x9b174b33_40ff_11d2_a27e_00c04fc30871);
const DELETED_FROM: PROPERTYKEY = PROPERTYKEY { fmtid: RECYCLE, pid: 2 };
const DELETED_AT: PROPERTYKEY = PROPERTYKEY { fmtid: RECYCLE, pid: 3 };
const STORAGE: GUID = GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac);
const SIZE: PROPERTYKEY = PROPERTYKEY {
    fmtid: STORAGE,
    pid: 12,
};
const MODIFIED: PROPERTYKEY = PROPERTYKEY {
    fmtid: STORAGE,
    pid: 14,
};
/// `System.Home.IsPinned`.
const PINNED: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x30c8eef4_a832_41e2_ab32_e3c3ca28fd29),
    pid: 4,
};

/// `CMIC_MASK_UNICODE` và `CMIC_MASK_ASYNCOK`.
const MASK_UNICODE: u32 = 0x4000;
const MASK_ASYNC_OK: u32 = 0x0010_0000;

fn name_of(it: &IShellItem, how: SIGDN) -> Option<String> {
    // SAFETY: Chuỗi do Windows cấp, chép ra rồi trả lại ngay.
    unsafe {
        let raw = it.GetDisplayName(how).ok()?;
        let s = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        s
    }
}

fn text(it: &IShellItem2, key: &PROPERTYKEY) -> Option<String> {
    // SAFETY: Như `name_of`.
    unsafe {
        let raw = it.GetString(key).ok()?;
        let s = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        s
    }
}

fn ticks(ft: FILETIME) -> u64 {
    u64::from(ft.dwHighDateTime) << 32 | u64::from(ft.dwLowDateTime)
}

/// Tên có đủ đuôi. Windows bỏ đuôi khi người dùng chọn ẩn nó, nên lấy lại từ đường dẫn.
fn full_name(it: &IShellItem, path: &str, dir: bool) -> Option<String> {
    // Mục trong Thùng rác có lúc trả về cả đường dẫn cũ thay cho tên.
    let name = name_of(it, SIGDN_NORMALDISPLAY)?;
    let name = name.rsplit('\\').next()?.to_string();
    let ext = path.rsplit('\\').next()?.rsplit_once('.').map_or("", |n| n.1);
    let whole = dir || ext.is_empty() || name.to_lowercase().ends_with(&format!(".{}", ext.to_lowercase()));
    Some(if whole { name } else { format!("{name}.{ext}") })
}

fn children(place: &str) -> io::Result<Vec<IShellItem>> {
    let folder = item(place)?;
    let mut out = Vec::new();
    // SAFETY: Mọi đối tượng COM chỉ dùng trên luồng này, ô nhận nằm trên stack.
    unsafe {
        let list: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut one = [None];
            if list.Next(&mut one, None).is_err() {
                break;
            }
            let [Some(it)] = one else { break };
            out.push(it);
        }
    }
    Ok(out)
}

/// Đọc một chỗ không phải thư mục trên đĩa.
pub(super) fn list(place: &str) -> io::Result<Vec<Entry>> {
    let bin = place == BIN;
    let list = children(place)?.into_iter().filter_map(|it| {
        let path = name_of(&it, SIGDN_DESKTOPABSOLUTEPARSING)?;
        let more: Option<IShellItem2> = it.cast().ok();
        // SAFETY: Chỉ đọc thuộc tính của đối tượng đang sống.
        let flags = unsafe { it.GetAttributes(SFGAO_FLAGS(SFGAO_FOLDER.0 | SFGAO_STREAM.0 | SFGAO_FILESYSTEM.0)) };
        // Trả về S_FALSE khi thiếu một cờ, nhưng giá trị vẫn đúng.
        let flags = flags.map_or(0, |f| f.0);
        // Tệp nén vừa là thư mục vừa là tệp, ở đây coi là tệp.
        let dir = flags & SFGAO_FOLDER.0 != 0 && flags & SFGAO_STREAM.0 == 0;
        if place == RECENT && (!dir || flags & SFGAO_FILESYSTEM.0 == 0) {
            return None;
        }
        let name = full_name(&it, &path, dir)?;
        let when = more.as_ref().and_then(|m| {
            let key = if bin { DELETED_AT } else { MODIFIED };
            // SAFETY: Khoá sống hết lời gọi.
            unsafe { m.GetFileTime(&key) }.ok()
        });
        Some(Entry {
            name,
            dir,
            // SAFETY: Khoá sống hết lời gọi.
            size: more
                .as_ref()
                .and_then(|m| unsafe { m.GetUInt64(&SIZE) }.ok())
                .unwrap_or(0),
            modified: when.map_or([0; 5], |ft| local_time(ticks(ft))),
            hidden: false,
            from: more
                .as_ref()
                .filter(|_| bin)
                .and_then(|m| text(m, &DELETED_FROM))
                .unwrap_or_default(),
            path,
        })
    });
    Ok(list.collect())
}

/// Các mục của Thùng rác mang những đường dẫn này. Mở thẳng theo đường dẫn thì chỉ được tệp `$R…`, không khôi phục được.
fn in_bin(paths: &[String]) -> io::Result<Vec<IShellItem>> {
    let mut all = children(BIN)?;
    all.retain(|it| {
        name_of(it, SIGDN_DESKTOPABSOLUTEPARSING).is_some_and(|p| paths.iter().any(|w| w.eq_ignore_ascii_case(&p)))
    });
    if all.is_empty() {
        return Err(io::ErrorKind::NotFound.into());
    }
    Ok(all)
}

/// Khối `ITEMIDLIST` của Windows, tự trả lại khi xong.
struct Pidl(*mut ITEMIDLIST);

impl Drop for Pidl {
    fn drop(&mut self) {
        // SAFETY: Con trỏ lấy từ `SHGetIDListFromObject` và chỉ trả một lần.
        unsafe { ILFree(Some(self.0)) };
    }
}

fn array(items: &[IShellItem]) -> io::Result<IShellItemArray> {
    // SAFETY: Các đối tượng còn sống, danh sách con trỏ sống hết lời gọi.
    unsafe {
        let ids = items
            .iter()
            .map(|it| SHGetIDListFromObject(it).map(Pidl))
            .collect::<windows::core::Result<Vec<_>>>()?;
        let raw: Vec<*const ITEMIDLIST> = ids.iter().map(|p| p.0.cast_const()).collect();
        Ok(SHCreateShellItemArrayFromIDLists(&raw)?)
    }
}

fn is_bin(path: &str) -> bool {
    path.to_ascii_lowercase().contains(r":\$recycle.bin\")
}

fn items(paths: &[String]) -> io::Result<Vec<IShellItem>> {
    if paths.iter().any(|p| is_bin(p)) {
        return in_bin(paths);
    }
    paths.iter().map(|p| item(p)).collect()
}

fn context(items: &[IShellItem]) -> io::Result<IContextMenu> {
    // SAFETY: Đối tượng chỉ dùng trên luồng này.
    Ok(unsafe { array(items)?.BindToHandler(None, &BHID_SFUIObject) }?)
}

/// Gọi một lệnh có tên của Shell, như bấm vào mục đó trong menu.
fn verb(items: &[IShellItem], name: &str) -> io::Result<()> {
    let menu = context(items)?;
    let name = std::ffi::CString::new(name)?;
    // SAFETY: Menu và chuỗi sống hết các lời gọi.
    unsafe {
        let bar = CreatePopupMenu()?;
        // Nhiều lệnh chỉ nhận sau khi menu đã được dựng.
        let built = menu.QueryContextMenu(bar, 0, 1, 0x7fff, CMF_NORMAL).ok();
        let info = CMINVOKECOMMANDINFO {
            cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
            lpVerb: PCSTR(name.as_ptr().cast()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        let done = built.and_then(|()| menu.InvokeCommand(&info));
        let _ = DestroyMenu(bar);
        done.map_err(io::Error::from)
    }
}

pub(super) fn restore(paths: &[String]) -> io::Result<()> {
    verb(&in_bin(paths)?, "undelete")
}

pub(super) fn purge(paths: &[String]) -> io::Result<()> {
    verb(&in_bin(paths)?, "delete")
}

/// Đưa về các mục vừa bỏ vào Thùng rác, tìm theo chỗ cũ của chúng. Trùng chỗ thì lấy lần xoá mới nhất.
pub(super) fn bring_back(originals: &[String]) -> io::Result<()> {
    let mut found: Vec<(usize, u64, IShellItem)> = Vec::new();
    for it in children(BIN)? {
        let Ok(more) = it.cast::<IShellItem2>() else { continue };
        let Some(from) = text(&more, &DELETED_FROM) else {
            continue;
        };
        let Some(now) = name_of(&it, SIGDN_DESKTOPABSOLUTEPARSING) else {
            continue;
        };
        // Tên thư mục có dấu chấm cũng khớp, vì thử cả tên nguyên lẫn tên thêm đuôi.
        let names = [true, false].map(|dir| full_name(&it, &now, dir).map(|n| super::child(&from, &n)));
        let same = |p: &String| names.iter().flatten().any(|n| n.eq_ignore_ascii_case(p));
        let Some(i) = originals.iter().position(same) else {
            continue;
        };
        // SAFETY: Khoá sống hết lời gọi.
        let at = unsafe { more.GetFileTime(&DELETED_AT) }.map_or(0, ticks);
        match found.iter_mut().find(|f| f.0 == i) {
            Some(f) if f.1 >= at => {}
            Some(f) => *f = (i, at, it),
            None => found.push((i, at, it)),
        }
    }
    if found.len() < originals.len() {
        return Err(io::Error::other(t!(
            "Không còn thấy mục này trong Thùng rác",
            "This item is no longer in the Recycle Bin"
        )));
    }
    let list: Vec<IShellItem> = found.into_iter().map(|f| f.2).collect();
    verb(&list, "undelete")
}

pub(super) fn empty_bin() -> io::Result<()> {
    // SAFETY: Không có cửa sổ chủ, Windows tự hỏi lại trước khi xoá.
    match unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), SHERB_NOSOUND) } {
        // Thùng đang rỗng thì Windows báo E_UNEXPECTED.
        Err(e) if !CANCELLED.contains(&e.code()) && e.code() != windows::Win32::Foundation::E_UNEXPECTED => {
            Err(e.into())
        }
        _ => Ok(()),
    }
}

/// Thư mục trong Truy cập nhanh, tách phần người dùng đã ghim và phần Windows thêm vì hay mở.
pub(super) fn quick() -> (Vec<String>, Vec<String>) {
    let (pins, recent): (Vec<_>, Vec<_>) = folders().into_iter().partition(|p| p.2);
    let paths = |list: Vec<(String, IShellItem, bool)>| list.into_iter().map(|p| p.0).collect();
    (paths(pins), paths(recent))
}

fn folders() -> Vec<(String, IShellItem, bool)> {
    let list = children(RECENT).unwrap_or_default().into_iter().filter_map(|it| {
        let more: IShellItem2 = it.cast().ok()?;
        // SAFETY: Khoá sống hết lời gọi.
        let on = unsafe { more.GetBool(&PINNED) }.is_ok_and(|b| b.as_bool());
        let path = name_of(&it, SIGDN_DESKTOPABSOLUTEPARSING)?;
        // SAFETY: Chỉ đọc thuộc tính của đối tượng đang sống.
        let flags = unsafe { it.GetAttributes(SFGAO_FLAGS(SFGAO_FOLDER.0 | SFGAO_STREAM.0)) }.map_or(0, |f| f.0);
        let dir = flags & SFGAO_FOLDER.0 != 0 && flags & SFGAO_STREAM.0 == 0;
        (dir && !path.starts_with("::")).then_some((path, it, on))
    });
    list.collect()
}

pub(super) fn pin(path: &str, on: bool) -> io::Result<()> {
    if on {
        return verb(&[item(path)?], "pintohome");
    }
    match folders().into_iter().find(|p| p.2 && p.0.eq_ignore_ascii_case(path)) {
        Some((_, it, _)) => verb(&[it], "unpinfromhome"),
        None => Ok(()),
    }
}

pub(super) fn open_with(path: &str) -> io::Result<()> {
    let file = HSTRING::from(path);
    let info = OPENASINFO {
        pcszFile: PCWSTR(file.as_ptr()),
        pcszClass: PCWSTR::null(),
        oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_EXEC,
    };
    // SAFETY: Chuỗi sống hết lời gọi.
    match unsafe { SHOpenWithDialog(None, &info) } {
        Err(e) if e.code() != ERROR_CANCELLED.to_hresult() => Err(e.into()),
        _ => Ok(()),
    }
}

pub(super) fn properties(paths: &[String]) -> io::Result<()> {
    let items = items(paths)?;
    if let [_] = &items[..] {
        verb(&items, "properties")?;
    } else {
        // SAFETY: Đối tượng dữ liệu chỉ dùng trên luồng này.
        unsafe {
            let data: IDataObject = array(&items)?.BindToHandler(None, &BHID_DataObject)?;
            SHMultiFileProperties(&data, 0)?;
        }
    }
    linger();
    Ok(())
}

/// Giữ luồng sống và bơm tin nhắn tới khi các hộp thoại nó mở ra đã đóng.
fn linger() {
    unsafe extern "system" fn look(hwnd: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` trỏ tới biến trên stack của lời gọi `EnumThreadWindows` bên dưới.
        unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                *(found.0 as *mut bool) = true;
                return false.into();
            }
        }
        true.into()
    }
    let since = Instant::now();
    loop {
        let mut open = false;
        // SAFETY: Hàm nhận chỉ ghi vào `open`, và chỉ trong lúc gọi.
        unsafe {
            let id = windows::Win32::System::Threading::GetCurrentThreadId();
            let _ = EnumThreadWindows(id, Some(look), LPARAM(&raw mut open as isize));
        }
        if !open && since.elapsed() > Duration::from_secs(4) {
            return;
        }
        // SAFETY: Vòng tin nhắn của chính luồng này.
        unsafe {
            MsgWaitForMultipleObjects(None, false, 200, QS_ALLINPUT);
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

thread_local! {
    static OPEN: RefCell<Option<IContextMenu>> = const { RefCell::new(None) };
}

/// Menu con do ứng dụng khác tự vẽ cần nhận các tin này mới hiện đủ.
unsafe extern "system" fn feed(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    if matches!(msg, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR)
        && let Some(menu) = OPEN.with_borrow(Clone::clone)
    {
        // SAFETY: Chuyển đúng tin nhắn đang xử lý cho menu đang mở trên luồng này.
        unsafe {
            if let Ok(m) = menu.cast::<IContextMenu3>() {
                let mut out = LRESULT(0);
                if m.HandleMenuMsg2(msg, wp, lp, Some(&mut out)).is_ok() {
                    return out;
                }
            } else if let Ok(m) = menu.cast::<IContextMenu2>()
                && m.HandleMenuMsg(msg, wp, lp).is_ok()
            {
                return LRESULT(0);
            }
        }
    }
    // SAFETY: Tin không xử lý thì trả cho cửa sổ gốc.
    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}

/// Menu đầy đủ của Windows ngay chỗ con trỏ. `inside` là menu của khoảng trống trong thư mục.
pub(super) fn menu(paths: &[String], inside: bool) -> io::Result<()> {
    // SAFETY: Cửa sổ phụ, menu và mọi đối tượng COM đều thuộc luồng này và được dọn ở cuối.
    unsafe {
        let mut at = POINT::default();
        GetCursorPos(&mut at)?;
        let owner = CreateWindowExW(
            WINDOW_EX_STYLE(WS_EX_TOOLWINDOW.0),
            w!("STATIC"),
            PCWSTR::null(),
            WS_POPUP,
            at.x,
            at.y,
            0,
            0,
            None,
            None,
            None,
            None,
        )?;
        let _ = SetWindowSubclass(owner, Some(feed), 1, 0);
        let picked = (|| -> io::Result<()> {
            let items = items(paths)?;
            let menu: IContextMenu = match (&items[..], inside) {
                ([one], true) => {
                    let folder: IShellFolder = one.BindToHandler(None, &BHID_SFObject)?;
                    folder.CreateViewObject(owner)?
                }
                _ => context(&items)?,
            };
            let bar = CreatePopupMenu()?;
            let extended = GetAsyncKeyState(i32::from(VK_SHIFT.0)) < 0;
            let flags = if extended {
                CMF_NORMAL | CMF_EXTENDEDVERBS
            } else {
                CMF_NORMAL
            };
            let built = menu.QueryContextMenu(bar, 0, 1, 0x7fff, flags).ok();
            OPEN.set(Some(menu.clone()));
            let _ = SetForegroundWindow(owner);
            let id = if built.is_ok() {
                TrackPopupMenuEx(bar, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, at.x, at.y, owner, None).0
            } else {
                0
            };
            let mut done = built;
            if id > 0 {
                let dir = (paths.len() == 1 && inside).then(|| HSTRING::from(&paths[0]));
                let which = (id - 1) as usize;
                let info = CMINVOKECOMMANDINFOEX {
                    cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
                    fMask: MASK_UNICODE | CMIC_MASK_PTINVOKE | MASK_ASYNC_OK,
                    hwnd: owner,
                    lpVerb: PCSTR(which as *const u8),
                    lpVerbW: PCWSTR(which as *const u16),
                    lpDirectoryW: dir.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
                    nShow: SW_SHOWNORMAL.0,
                    ptInvoke: at,
                    ..Default::default()
                };
                done = menu.InvokeCommand((&raw const info).cast());
            }
            OPEN.set(None);
            let _ = DestroyMenu(bar);
            match done {
                Err(e) if !CANCELLED.contains(&e.code()) => Err(e.into()),
                _ => Ok(id > 0),
            }
            .map(|ran| {
                if ran {
                    linger();
                }
            })
        })();
        let _ = DestroyWindow(owner);
        picked
    }
}
