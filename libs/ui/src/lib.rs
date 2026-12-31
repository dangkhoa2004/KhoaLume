//! Bộ vẽ nhỏ của KhoaLume. Chỉ có những gì mockup cần.
//!
//! Màn hình được tả bằng cây [`node::Node`]. Tầng dưới tính bố cục, vẽ từng lớp một lần bằng Direct2D,
//! rồi giao chuyển động cho Windows.UI.Composition.

pub mod hit;
pub mod icons;
pub mod layer;
pub mod layout;
#[cfg(feature = "measure")]
pub mod measure;
pub mod node;
pub mod paint;
pub mod painter;
#[cfg(any(test, feature = "sample"))]
pub mod sample;
pub mod spring;
pub mod surface;
pub mod svg;
pub mod text;
mod thumbs;
pub mod tokens;
pub mod win;

pub use layout::{Laid, RectF, layout};
pub use paint::{Ink, backdrop, load, load_cover, paint, paint_layer};
#[cfg(any(test, feature = "sample"))]
pub use sample::{Diff, changes, compare_with, covered, sample_pic, save_png};
pub use surface::Surface;
pub use win::{Frame, Input, Shadow, Ui, Win, run};
pub mod grid;
