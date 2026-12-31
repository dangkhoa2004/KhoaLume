//! Kiểu xem của cửa sổ Tệp: bảng, danh sách nhiều cột, và lưới biểu tượng. Chỗ của từng mục tính ở đây, để khung vẽ,
//! phím mũi tên và khung kéo chọn luôn khớp nhau.

use std::collections::HashSet;

use super::{BrowseState, Entry, FileKind, extension};
use crate::msg::Effect;
use crate::taskmgr::{ROW_H, VirtualWindow, virtual_window_for};

/// Giữ nhiều hình thu nhỏ hơn số này thì bỏ các hình đã cuộn qua.
const PICS_MAX: usize = 240;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Look {
    #[default]
    Details,
    List,
    Icons,
    Big,
}

impl Look {
    pub const ALL: [Self; 4] = [Self::Details, Self::List, Self::Icons, Self::Big];

    pub fn name(self) -> &'static str {
        match self {
            Self::Details => crate::t!("Chi tiết", "Details"),
            Self::List => crate::t!("Danh sách", "List"),
            Self::Icons => crate::t!("Biểu tượng", "Icons"),
            Self::Big => crate::t!("Biểu tượng lớn", "Large icons"),
        }
    }

    /// Bề rộng nhỏ nhất và chiều cao của một ô.
    fn cell(self) -> (f32, f32) {
        match self {
            Self::Details => (f32::INFINITY, ROW_H),
            Self::List => (220.0, 32.0),
            Self::Icons => (108.0, 108.0),
            Self::Big => (176.0, 184.0),
        }
    }

    /// Cạnh của hình trong ô. `None` là kiểu xem chỉ dùng biểu tượng vẽ sẵn.
    pub fn picture(self) -> Option<f32> {
        match self {
            Self::Details | Self::List => None,
            Self::Icons => Some(56.0),
            Self::Big => Some(128.0),
        }
    }
}

/// Loại tệp mà Windows có hình riêng cho từng tệp.
fn has_picture(e: &Entry) -> bool {
    match FileKind::of(e) {
        FileKind::Image | FileKind::Video | FileKind::App => true,
        FileKind::Document => extension(&e.name) != "txt",
        _ => false,
    }
}

impl BrowseState {
    pub fn set_viewport(&mut self, h: f32) {
        self.viewport_h = h.max(ROW_H);
        self.scroll(self.scroll_px);
    }

    pub fn set_width(&mut self, w: f32) {
        self.viewport_w = w;
        self.scroll(self.scroll_px);
    }

    pub fn cols(&self) -> usize {
        ((self.viewport_w / self.look.cell().0).floor() as usize).max(1)
    }

    /// Cỡ thật của một ô: các cột chia đều bề rộng.
    pub fn cell_size(&self) -> (f32, f32) {
        ((self.viewport_w / self.cols() as f32).floor(), self.look.cell().1)
    }

    /// Phần danh sách đang thấy. `start` và `end` là số thứ tự của mục, kể cả khi mỗi hàng có nhiều mục.
    pub fn window(&self) -> VirtualWindow {
        self.window_at(self.scroll_px)
    }

    fn window_at(&self, scroll_px: f32) -> VirtualWindow {
        let (total, cols) = (self.visible.len(), self.cols());
        // Hàm dùng chung tính theo hàng cao `ROW_H`, nên đổi thước trước rồi đổi lại sau.
        let k = self.look.cell().1 / ROW_H;
        let mut w = virtual_window_for(total.div_ceil(cols), scroll_px / k, self.viewport_h / k);
        w.start = (w.start * cols).min(total);
        w.end = (w.end * cols).min(total);
        w.total = total;
        w.total_h *= k;
        w.viewport_h *= k;
        w.scroll_px *= k;
        w.max_scroll *= k;
        w.thumb_h = (w.thumb_h * k).max(24.0).min(w.viewport_h);
        w.thumb_y = if w.max_scroll > 0.0 {
            w.scroll_px / w.max_scroll * (w.viewport_h - w.thumb_h)
        } else {
            0.0
        };
        w
    }

    pub(super) fn scroll(&mut self, px: f32) {
        self.scroll_px = self.window_at(px).scroll_px;
    }

    /// Cuộn vừa đủ để thấy mục này.
    pub(super) fn show(&mut self, i: usize) {
        let h = self.look.cell().1;
        let top = (i / self.cols()) as f32 * h;
        if top < self.scroll_px {
            self.scroll(top);
        } else if top + h > self.scroll_px + self.viewport_h {
            self.scroll(top + h - self.viewport_h);
        }
    }

    /// Số hàng vừa một trang, cho phím Page Up và Page Down.
    pub fn page_rows(&self) -> i32 {
        ((self.viewport_h / self.look.cell().1) as i32 - 1).max(1)
    }

    /// Chỗ của mục thứ `i`, tính từ góc trên bên trái của danh sách đang thấy: x, y, rộng, cao.
    pub fn cell_rect(&self, i: usize) -> [f32; 4] {
        let (cols, (w, h)) = (self.cols(), self.cell_size());
        let first = self.window().start / cols;
        let row = i / cols;
        [(i % cols) as f32 * w, (row as f32 - first as f32) * h, w, h]
    }

    /// Mục nằm dưới điểm này của danh sách.
    pub fn item_at(&self, x: f32, y: f32) -> Option<&Entry> {
        if y < 0.0 || y >= self.viewport_h {
            return None;
        }
        let win = self.window();
        (win.start..win.end)
            .find(|&i| {
                let [cx, cy, w, h] = self.cell_rect(i);
                x >= cx && x < cx + w && y >= cy && y < cy + h
            })
            .and_then(|i| self.row(i))
    }

    /// Khung kéo chọn từ điểm này tới điểm kia. `add` là giữ các mục đã chọn từ trước.
    pub(super) fn marquee(&mut self, from: (f32, f32), to: (f32, f32), add: bool) {
        let before = match &self.marquee {
            Some((_, before)) => before.clone(),
            None if add => self.selected.clone(),
            None => HashSet::new(),
        };
        let area = [from.0.min(to.0), from.1.min(to.1), from.0.max(to.0), from.1.max(to.1)];
        let win = self.window();
        let hit: Vec<String> = (win.start..win.end)
            .filter(|&i| {
                let [x, y, w, h] = self.cell_rect(i);
                x < area[2] && x + w > area[0] && y < area[3] && y + h > area[1]
            })
            .filter_map(|i| Some(self.row(i)?.path.clone()))
            .collect();
        self.cursor = hit.last().cloned().or(self.cursor.take());
        self.anchor = hit.first().cloned().or(self.anchor.take());
        self.selected = before.iter().cloned().chain(hit).collect();
        self.marquee = Some((area, before));
    }

    /// Xin hình cho các mục đang thấy mà chưa xin lần nào.
    pub(super) fn want_pics(&mut self, fx: &mut Vec<Effect>) {
        let Some(side) = self.look.picture() else { return };
        let win = self.window();
        let seen: Vec<Entry> = (win.start..win.end).filter_map(|i| self.row(i).cloned()).collect();
        if self.pics.len() > PICS_MAX {
            let keep: HashSet<String> = seen.iter().map(|e| e.path.clone()).collect();
            self.pics.retain(|p, _| keep.contains(p));
        }
        let paths: Vec<String> = seen
            .into_iter()
            .filter(|e| has_picture(e) && !self.pics.contains_key(&e.path))
            .map(|e| e.path)
            .collect();
        if paths.is_empty() {
            return;
        }
        // Ghi trước là chưa có hình, để không xin lại trong lúc chờ.
        self.pics.extend(paths.iter().map(|p| (p.clone(), None)));
        fx.push(Effect::Browse(super::Ask::Pics {
            turn: self.pics_turn,
            paths,
            side: side as u32,
        }));
    }

    pub(super) fn set_look(&mut self, look: Look) {
        if self.look == look {
            return;
        }
        self.look = look;
        self.forget_pics();
        let at = self.cursor.as_deref().and_then(|p| self.index_of(p));
        self.scroll(0.0);
        if let Some(i) = at {
            self.show(i);
        }
    }

    pub(super) fn forget_pics(&mut self) {
        self.pics.clear();
        self.pics_turn += 1;
    }
}
