//! LumeDrop: điện thoại quét mã QR rồi gửi tệp sang máy tính qua mạng trong nhà. Phần này chỉ giữ trạng thái.

use crate::app::App;
use crate::data::{DownloadDone, Ms, Pic};
use crate::msg::Effect;
use crate::pill::News;

/// Mã của trang LumeDrop trong `pill.pages`.
pub const PAGE: &str = "lumedrop";
/// Chỉ nhớ chừng này tệp gần nhất.
const KEPT: usize = 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    Start,
    Stop,
    /// Mở thư mục chứa các tệp đã nhận.
    Folder,
    /// Mở thư mục và chọn sẵn tệp có mã này.
    Show(u64),
    /// Bỏ các dòng đã xong khỏi danh sách, tệp vẫn còn trên máy.
    Clear,
}

/// Việc nhờ phía Windows làm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Start,
    Stop,
    Folder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Coming,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: u64,
    pub name: String,
    /// Chỗ lưu, trống khi chưa xong.
    pub path: String,
    pub size: u64,
    pub got: u64,
    pub step: Step,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    /// Đã mở, kèm địa chỉ cho điện thoại.
    On(String),
    /// Đã tắt, kèm lý do nếu không phải do người dùng.
    Off(Option<String>),
    Item(Item),
}

#[derive(Clone, Default)]
pub struct State {
    /// Địa chỉ đang mở và mã QR của nó.
    pub live: Option<(String, Pic)>,
    pub starting: bool,
    pub why: Option<String>,
    /// Mới nhất đứng trước.
    pub items: Vec<Item>,
}

impl App {
    pub fn lumedrop_page(&self) -> bool {
        self.extra_page().is_some_and(|p| p.id == PAGE)
    }

    pub(crate) fn lumedrop_do(&mut self, what: Do, fx: &mut Vec<Effect>) {
        let state = &mut self.lumedrop;
        match what {
            Do::Start if state.live.is_none() && !state.starting => {
                state.starting = true;
                state.why = None;
                fx.push(Effect::LumeDrop(Ask::Start));
            }
            Do::Start => {}
            Do::Stop => {
                state.live = None;
                state.starting = false;
                fx.push(Effect::LumeDrop(Ask::Stop));
            }
            Do::Folder => fx.push(Effect::LumeDrop(Ask::Folder)),
            Do::Show(id) => {
                if let Some(item) = state.items.iter().find(|i| i.id == id && i.step == Step::Done) {
                    fx.push(Effect::RevealFile(item.path.clone()));
                }
            }
            Do::Clear => state.items.retain(|i| i.step == Step::Coming),
        }
    }

    pub(crate) fn lumedrop_update(&mut self, now: Ms, update: Update) {
        let state = &mut self.lumedrop;
        match update {
            Update::On(url) => {
                // Đã bấm tắt trong lúc đang mở thì thôi.
                if std::mem::take(&mut state.starting) {
                    state.live = crate::qr::picture(&url).map(|pic| (url, pic));
                }
            }
            Update::Off(why) => {
                state.live = None;
                state.starting = false;
                state.why = why;
            }
            Update::Item(item) => {
                let done = (item.step == Step::Done).then(|| DownloadDone {
                    name: item.name.clone(),
                    path: item.path.clone(),
                });
                match state.items.iter_mut().find(|i| i.id == item.id) {
                    Some(old) => *old = item,
                    None => {
                        state.items.insert(0, item);
                        state.items.truncate(KEPT);
                    }
                }
                // Đang xem trang này thì đã thấy tệp tới, không cần báo trên pill.
                if let Some(done) = done
                    && !(self.panel_home() && self.lumedrop_page())
                {
                    let focus = self.is_focus();
                    self.state.pill.push(now, News::DownloadDone(done), focus);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::data::Saved;
    use crate::msg::{Action, Event, Msg, Page, Place};

    fn item(step: Step, got: u64) -> Event {
        Event::LumeDrop(Update::Item(Item {
            id: 7,
            name: "anh.jpg".into(),
            path: if step == Step::Done {
                r"C:\T\anh.jpg".into()
            } else {
                String::new()
            },
            size: 100,
            got,
            step,
        }))
    }

    #[test]
    fn opens_receives_and_closes() {
        let mut app = App::new(Config::default(), Saved::default());
        let fx = app.on(1, Msg::Do(0, Action::LumeDrop(Do::Start)));
        assert!(fx.contains(&Effect::LumeDrop(Ask::Start)));
        // Bấm hai lần không mở hai lần.
        let fx = app.on(2, Msg::Do(0, Action::LumeDrop(Do::Start)));
        assert!(!fx.contains(&Effect::LumeDrop(Ask::Start)));
        app.on(
            3,
            Msg::Event(Event::LumeDrop(Update::On("http://10.0.0.2:5/abc".into()))),
        );
        assert!(app.lumedrop.live.is_some() && !app.lumedrop.starting);
        app.on(4, Msg::Event(item(Step::Coming, 10)));
        app.on(5, Msg::Event(item(Step::Coming, 60)));
        assert_eq!((app.lumedrop.items.len(), app.lumedrop.items[0].got), (1, 60));
        // Chưa nhận xong thì chưa mở được.
        let fx = app.on(6, Msg::Do(0, Action::LumeDrop(Do::Show(7))));
        assert!(!fx.iter().any(|e| matches!(e, Effect::RevealFile(_))));
        app.on(7, Msg::Event(item(Step::Done, 100)));
        assert!(matches!(&app.pill, crate::app::Pill::DownloadDone(d) if d.name == "anh.jpg"));
        let fx = app.on(8, Msg::Do(0, Action::LumeDrop(Do::Show(7))));
        assert!(fx.contains(&Effect::RevealFile(r"C:\T\anh.jpg".into())));
        app.on(9, Msg::Do(0, Action::LumeDrop(Do::Clear)));
        assert!(app.lumedrop.items.is_empty());
        let fx = app.on(10, Msg::Do(0, Action::LumeDrop(Do::Stop)));
        assert!(fx.contains(&Effect::LumeDrop(Ask::Stop)) && app.lumedrop.live.is_none());
        // Địa chỉ tới trễ sau khi đã tắt thì bỏ.
        app.on(
            11,
            Msg::Event(Event::LumeDrop(Update::On("http://10.0.0.2:5/abc".into()))),
        );
        assert!(app.lumedrop.live.is_none());
    }

    #[test]
    fn page_in_view_needs_no_notice_and_deleting_it_stops_receiving() {
        let mut app = App::new(Config::default(), Saved::default());
        let at = app.config.pill.pages.iter().position(|p| p.id == PAGE).unwrap() + 1;
        app.on(1, Msg::Do(0, Action::Open(Place::Panel(Page::Home))));
        let settings = |d| Msg::Do(0, Action::Settings(d));
        app.on(2, settings(crate::settings::Do::PillPage(at)));
        app.on(3, Msg::Do(0, Action::LumeDrop(Do::Start)));
        app.on(4, Msg::Event(item(Step::Done, 100)));
        app.on(5, Msg::Do(0, Action::Dismiss));
        assert!(!matches!(app.pill, crate::app::Pill::DownloadDone(_)));
        let fx = app.on(6, settings(crate::settings::Do::DeletePage(false)));
        assert!(fx.contains(&Effect::LumeDrop(Ask::Stop)));
        assert!(!app.config.pill.pages.iter().any(|p| p.id == PAGE));
    }
}
