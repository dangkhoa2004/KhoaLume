//! Mã QR cho một địa chỉ ngắn: chế độ byte, mức sửa lỗi L, phiên bản 1 tới 5 (một khối dữ liệu).

use crate::data::{Bitmap, Pic};
use std::sync::Arc;

/// Số byte dữ liệu và số byte sửa lỗi của từng phiên bản.
const SIZES: [(usize, usize); 5] = [(19, 7), (34, 10), (55, 15), (80, 20), (108, 26)];
/// Viền trắng quanh mã theo chuẩn, tính bằng ô.
const QUIET: usize = 4;
/// Số điểm ảnh mỗi cạnh ô.
const CELL: usize = 8;

/// Ma trận vuông, `true` là ô đen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Qr {
    pub side: usize,
    pub cells: Vec<bool>,
}

struct Grid {
    qr: Qr,
    /// Ô cố định: không chứa dữ liệu, không bị lật màu theo mặt nạ.
    fixed: Vec<bool>,
}

impl Grid {
    fn set(&mut self, x: usize, y: usize, dark: bool) {
        let at = y * self.qr.side + x;
        self.qr.cells[at] = dark;
        self.fixed[at] = true;
    }
}

/// Nhân trong trường GF(256) với đa thức 0x11d.
fn mul(a: u8, b: u8) -> u8 {
    (0..8).rev().fold(0u8, |z, i| {
        let twice = (z << 1) ^ (if z & 0x80 != 0 { 0x1d } else { 0 });
        twice ^ (if b >> i & 1 != 0 { a } else { 0 })
    })
}

/// Phần sửa lỗi Reed–Solomon của `data`.
fn check_bytes(data: &[u8], count: usize) -> Vec<u8> {
    // Đa thức sinh, bỏ hệ số cao nhất vì luôn bằng 1.
    let mut poly = vec![0u8; count];
    poly[count - 1] = 1;
    let mut root = 1u8;
    for _ in 0..count {
        for i in 0..count {
            poly[i] = mul(poly[i], root) ^ poly.get(i + 1).copied().unwrap_or(0);
        }
        root = mul(root, 2);
    }
    let mut rest = vec![0u8; count];
    for byte in data {
        let lead = byte ^ rest[0];
        rest.rotate_left(1);
        rest[count - 1] = 0;
        for (r, p) in rest.iter_mut().zip(&poly) {
            *r ^= mul(*p, lead);
        }
    }
    rest
}

fn codewords(text: &[u8], data: usize, check: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(data + check);
    // 4 bit chế độ byte, 8 bit độ dài, rồi nội dung lệch nửa byte và 4 bit kết thúc.
    let mut half = 0x4u8;
    for b in std::iter::once(text.len() as u8).chain(text.iter().copied()) {
        out.push(half << 4 | b >> 4);
        half = b & 0xf;
    }
    out.push(half << 4);
    for pad in [0xec, 0x11].into_iter().cycle() {
        if out.len() >= data {
            break;
        }
        out.push(pad);
    }
    let tail = check_bytes(&out, check);
    out.extend(tail);
    out
}

fn mask(kind: u8, x: usize, y: usize) -> bool {
    match kind {
        0 => (x + y).is_multiple_of(2),
        1 => y.is_multiple_of(2),
        2 => x.is_multiple_of(3),
        3 => (x + y).is_multiple_of(3),
        4 => (x / 3 + y / 2).is_multiple_of(2),
        5 => x * y % 2 + x * y % 3 == 0,
        6 => (x * y % 2 + x * y % 3).is_multiple_of(2),
        _ => ((x + y) % 2 + x * y % 3).is_multiple_of(2),
    }
}

/// 15 bit cho biết mức sửa lỗi và mặt nạ.
fn format_bits(kind: u8) -> u32 {
    // Mức L là 01.
    let data = 0b01 << 3 | u32::from(kind);
    let rest = (0..10).fold(data, |r, _| (r << 1) ^ ((r >> 9) * 0x537));
    (data << 10 | rest) ^ 0x5412
}

fn put_format(g: &mut Grid, kind: u8) {
    let bits = format_bits(kind);
    let side = g.qr.side;
    for i in 0..15 {
        let dark = bits >> i & 1 != 0;
        let (x, y) = match i {
            0..=5 => (8, i),
            6 | 7 => (8, i + 1),
            8 => (7, 8),
            _ => (14 - i, 8),
        };
        g.set(x, y, dark);
        if i < 8 {
            g.set(side - 1 - i, 8, dark);
        } else {
            g.set(8, side - 15 + i, dark);
        }
    }
    g.set(8, side - 8, true);
}

fn frame(version: usize) -> Grid {
    let side = 17 + version * 4;
    let mut g = Grid {
        qr: Qr {
            side,
            cells: vec![false; side * side],
        },
        fixed: vec![false; side * side],
    };
    for i in 0..side {
        g.set(6, i, i % 2 == 0);
        g.set(i, 6, i % 2 == 0);
    }
    for (cx, cy) in [(3, 3), (side - 4, 3), (3, side - 4)] {
        for y in (cy as i32 - 4)..=(cy as i32 + 4) {
            for x in (cx as i32 - 4)..=(cx as i32 + 4) {
                if (0..side as i32).contains(&x) && (0..side as i32).contains(&y) {
                    let far = (x - cx as i32).abs().max((y - cy as i32).abs());
                    g.set(x as usize, y as usize, far != 2 && far != 4);
                }
            }
        }
    }
    if version > 1 {
        let c = side - 7;
        for y in c - 2..=c + 2 {
            for x in c - 2..=c + 2 {
                g.set(x, y, x.abs_diff(c).max(y.abs_diff(c)) != 1);
            }
        }
    }
    // Giữ chỗ trước, bit thật ghi sau khi chọn mặt nạ.
    put_format(&mut g, 0);
    g
}

/// Điểm trừ: càng nhiều dải dài và mảng cùng màu thì máy quét càng khó đọc.
fn penalty(qr: &Qr) -> usize {
    let at = |x: usize, y: usize| qr.cells[y * qr.side + x];
    let mut sum = 0;
    for a in 0..qr.side {
        for turned in [false, true] {
            let get = |b| if turned { at(a, b) } else { at(b, a) };
            let mut run = 1;
            for b in 1..=qr.side {
                if b < qr.side && get(b) == get(b - 1) {
                    run += 1;
                } else {
                    sum += if run >= 5 { run - 2 } else { 0 };
                    run = 1;
                }
            }
        }
    }
    for y in 1..qr.side {
        for x in 1..qr.side {
            let c = at(x, y);
            sum += usize::from(c == at(x - 1, y) && c == at(x, y - 1) && c == at(x - 1, y - 1)) * 3;
        }
    }
    sum
}

/// Mã của `text`, `None` khi dài quá 106 byte.
pub fn encode(text: &str) -> Option<Qr> {
    let version = 1 + SIZES.iter().position(|s| text.len() + 2 <= s.0)?;
    let (data, check) = SIZES[version - 1];
    let words = codewords(text.as_bytes(), data, check);
    let mut g = frame(version);
    let side = g.qr.side;
    let mut bits = words.iter().flat_map(|b| (0..8).rev().map(move |i| b >> i & 1 != 0));
    // Đi từng cặp cột từ phải sang trái, lên rồi xuống, bỏ qua cột chỉ nhịp.
    let mut right = side as i32 - 1;
    let mut up = true;
    while right > 0 {
        if right == 6 {
            right -= 1;
        }
        for i in 0..side {
            let y = if up { side - 1 - i } else { i };
            for x in [right as usize, right as usize - 1] {
                let at = y * side + x;
                if !g.fixed[at] {
                    g.qr.cells[at] = bits.next().unwrap_or(false);
                }
            }
        }
        up = !up;
        right -= 2;
    }
    (0..8)
        .map(|kind| {
            let mut try_out = Grid {
                qr: g.qr.clone(),
                fixed: g.fixed.clone(),
            };
            for y in 0..side {
                for x in 0..side {
                    if !g.fixed[y * side + x] {
                        try_out.qr.cells[y * side + x] ^= mask(kind, x, y);
                    }
                }
            }
            put_format(&mut try_out, kind);
            try_out.qr
        })
        .min_by_key(penalty)
}

/// Ảnh đen trên nền trắng, có sẵn viền trắng để máy ảnh nhận ra trên mọi nền.
pub fn picture(text: &str) -> Option<Pic> {
    let qr = encode(text)?;
    let side = (qr.side + QUIET * 2) * CELL;
    let mut px = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            let cell = |v: usize| (v / CELL).checked_sub(QUIET).filter(|c| *c < qr.side);
            let dark = cell(x).zip(cell(y)).is_some_and(|(x, y)| qr.cells[y * qr.side + x]);
            let v = if dark { 0x14 } else { 0xff };
            px.extend([v, v, v, 0xff]);
        }
    }
    let side = side as u32;
    Some(Pic(Arc::new(Bitmap { w: side, h: side, px })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_bytes_match_the_standard_example() {
        // Ví dụ "HELLO WORLD" phiên bản 1-M trong tài liệu QR.
        let data = [32, 91, 11, 120, 209, 114, 220, 77, 67, 64, 236, 17, 236, 17, 236, 17];
        assert_eq!(check_bytes(&data, 10), [196, 35, 39, 119, 235, 215, 231, 226, 93, 23]);
        // Mức L mặt nạ 4 trong bảng của chuẩn.
        assert_eq!(format_bits(4), 0b110011000101111);
    }

    #[test]
    fn addresses_pick_the_smallest_code_that_fits() {
        assert_eq!(encode("abc").unwrap().side, 21);
        assert_eq!(encode(&"a".repeat(17)).unwrap().side, 21);
        assert_eq!(encode(&"a".repeat(18)).unwrap().side, 25);
        assert_eq!(encode(&"a".repeat(106)).unwrap().side, 37);
        assert_eq!(encode(&"a".repeat(107)), None);
        let pic = picture("http://192.168.1.20:51000/abcdefghijklmnop").unwrap();
        assert_eq!(pic.0.px.len(), (pic.0.w * pic.0.h * 4) as usize);
        assert_eq!(pic.0.px[0], 0xff);
    }

    /// Xuất vài mã ra PBM để đọc thử bằng một trình đọc khác.
    #[test]
    fn save_samples() {
        let Some(dir) = std::env::var_os("KHOALUME_OUT") else {
            return;
        };
        for (i, text) in [
            "abc",
            "http://10.0.0.2:5/abcdefghi",
            "http://192.168.100.100:65535/abcdefghijklmnop",
            "http://192.168.100.100:65535/abcdefghijklmnopabcdefghijklmnopabcdefghijkl",
            "http://192.168.100.100:65535/abcdefghijklmnopabcdefghijklmnopabcdefghijklabcdefghijklmnopabcdefghij",
        ]
        .into_iter()
        .enumerate()
        {
            let pic = picture(text).unwrap();
            let mut out = format!("P5 {} {} 255\n", pic.0.w, pic.0.h).into_bytes();
            out.extend(pic.0.px.iter().step_by(4));
            let dir = std::path::Path::new(&dir);
            std::fs::write(dir.join(format!("qr{i}.pgm")), out).unwrap();
            std::fs::write(dir.join(format!("qr{i}.txt")), text).unwrap();
        }
    }
}
