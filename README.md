# KhoaLume

KhoaLume là thanh tác vụ dành cho Windows 11 x64. Từ một bảng điều khiển, bạn có thể tìm ứng dụng, đọc và trả lời thông báo, điều chỉnh âm thanh, xem lịch sử sao chép và theo dõi hiệu năng máy.

**Tác giả và người duy trì** · Cao Đăng Khoa

> Tôi xây dựng KhoaLume từ đầu để có một thanh tác vụ phù hợp với cách mình sử dụng Windows mỗi ngày.
>
> — Cao Đăng Khoa

## Cài đặt Windows trong KhoaLume

Vào **Cài đặt KhoaLume → Start, cửa sổ và phím → Phím tắt** để xem thử hoặc bật giao diện riêng cho **Win+I**. Trang chủ có điều khiển nhanh và ô tìm kiếm cho 12 nhóm cài đặt. Các tùy chọn chuyên sâu mở trong Windows. Xem [cách bật và khôi phục giao diện gốc](docs/USAGE.md#cài-đặt-windows-theo-chủ-đề-khoalume).

![Trang chủ Cài đặt Windows với dữ liệu mẫu](docs/images/windows-settings.png)

## Trước khi chạy

KhoaLume có thể thay thế thanh tác vụ Windows trong phiên làm việc. Cấu hình mặc định bật lịch sử sao chép, thời gian sử dụng ứng dụng và thống kê hiệu năng. Xem [dữ liệu được lưu và cách tắt](docs/PRIVACY.md) trước khi dùng trên máy dùng chung.

## Dựng từ mã nguồn

Cài Rust qua rustup, Visual Studio Build Tools với bộ công cụ C++ cho desktop và Windows SDK. Mở PowerShell tại thư mục dự án. Rustup dùng phiên bản trong [rust-toolchain.toml](rust-toolchain.toml).

```powershell
cargo build --locked -p khoalume -p khoalume-clean
.\target\debug\khoalume.exe
```

Chạy `powershell -File .\tools\package.ps1` để tạo bộ cài có chữ ký trên máy của tác giả. Nếu tự dựng và không có khóa ký, dùng `powershell -File .\tools\package.ps1 -Unsigned`. Cả hai cách đều ghi `dist\KhoaLume-Setup.exe` và `dist\SHA256.txt`. Xem [điều kiện ký và cách xác minh](docs/DEVELOPMENT.md#ký-bộ-cài).

## Khôi phục thanh tác vụ Windows

Với bản cài đặt theo đường dẫn mặc định, nhấn **Win + R**, mở `powershell` và chạy

```powershell
& "$env:LOCALAPPDATA\Programs\KhoaLume\khoalume.exe" --restore
```

Nếu chạy bản debug, dùng `.\target\debug\khoalume.exe --restore` từ thư mục dự án. Để gỡ ứng dụng và xóa dữ liệu, làm theo [hướng dẫn gỡ](docs/PRIVACY.md#go-cai-dat).

## Tài liệu

- [Cấu hình và xử lý sự cố](docs/USAGE.md)
- [Chính sách quyền riêng tư](docs/PRIVACY.md)
- [Báo cáo bảo mật](docs/SECURITY.md)
- [Quyền tác giả và điều kiện phân phối](docs/LEGAL.md)
- [Kiến trúc và kiểm thử](docs/DEVELOPMENT.md)

© 2026 Cao Đăng Khoa · [GPL-3.0-or-later](LICENSE)
