//! Logic thuần của KhoaLume. Không gọi Windows, nên kiểm thử được ở mọi nơi.
//!
//! Luồng dữ liệu: nguồn gửi [`msg::Event`], người dùng tạo [`msg::Action`], [`app::App::on`] đổi trạng thái
//! rồi trả về các [`msg::Effect`] để `platform` thực hiện. Giao diện chỉ đọc [`app::App`].

pub mod agents;
pub mod app;
pub mod artwork;
pub mod ask;
pub mod bluetooth;
pub mod browse;
pub mod clip_fix;
pub mod clip_kind;
pub mod code;
pub mod coding;
pub mod color;
pub mod config;
pub mod control;
pub mod data;
pub mod dock;
pub mod fmt;
pub mod focus;
pub mod lang;
pub mod layout;
pub mod look;
pub mod lumedrop;
pub mod lyrics;
pub mod math;
pub mod mcp;
pub mod msg;
mod pill;
pub mod plugin;
pub mod procs;
pub mod qr;
pub mod quota;
pub mod sample;
pub mod search;
pub mod settings;
pub mod shelf;
pub mod snap;
pub mod start;
pub mod switch;
pub mod taskmgr;
pub mod term;
pub mod tiles;
pub mod update;
pub mod when;
pub mod widget;
pub mod wifi;
pub mod windows_pages;

pub mod sort;
pub mod sweep;

pub mod taskbar;
