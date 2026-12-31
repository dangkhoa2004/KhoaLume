# Kiến trúc và kiểm thử

KhoaLume dùng Rust 2024. Workspace khai báo các gói và phiên bản trong [Cargo.toml](../Cargo.toml).

| Thư mục | Trách nhiệm |
| --- | --- |
| [libs/core](../libs/core) | Trạng thái, cấu hình và chủ đề |
| [libs/platform](../libs/platform) | Tích hợp Windows, lưu trữ, mạng và thiết bị |
| [libs/ui](../libs/ui) | Thành phần hiển thị và tài nguyên giao diện |
| [apps/desktop](../apps/desktop) | Vòng đời ứng dụng, cửa sổ và tương tác |
| [apps/cleaner](../apps/cleaner) | Tiện ích dọn dẹp |
| [apps/installer](../apps/installer) | Bộ cài chứa các tệp thực thi đã dựng |
| [plugins](../plugins) | Tiện ích mở rộng |
| [web](../web) | Trang giới thiệu |

## Kiểm tra tại máy

Sau khi [chuẩn bị môi trường](../README.md#dựng-từ-mã-nguồn), chạy từ thư mục gốc.

```powershell
cargo fmt --all -- --check
cargo test --locked -p khoalume-core
cargo check --locked -p khoalume -p khoalume-clean
```

Dùng [package.ps1](../tools/package.ps1) khi cần dựng bộ cài. Script chuẩn bị hai tệp thực thi trước khi biên dịch trình cài đặt.

## Ký bộ cài

Chạy `powershell -File .\tools\package.ps1` từ thư mục gốc. Script dùng SignTool x64 của Windows SDK và chứng thư tự ký Cao Đăng Khoa trong `CurrentUser\My`. Máy dựng cần có khóa riêng, tin cậy chứng thư và kết nối được với dịch vụ đóng dấu thời gian DigiCert.

Script ký và xác minh bản sao của `khoalume.exe` và `khoalume-clean.exe` trước khi nhúng, sau đó ký và xác minh `KhoaLume-Setup.exe`. Cả ba tệp dùng Authenticode SHA-256 và dấu thời gian DigiCert RFC 3161 SHA-256. Node.js kiểm tra bộ cài chứa nguyên vẹn hai bản đã ký trước khi script đưa cả ba tệp vào `dist`. Các bản trong thư mục dựng của Cargo không được ký trực tiếp. Nếu ký hoặc xác minh thất bại, script dừng trước khi thay bộ cài đang có. Khi đổi chứng thư, kiểm tra danh tính và cập nhật biến `$thumb` trong script. Không đưa khóa riêng vào kho mã.

Kiểm tra kết quả trên máy dựng bằng PowerShell.

```powershell
$file = '.\dist\KhoaLume-Setup.exe'
Get-AuthenticodeSignature .\dist\khoalume*.exe | Format-List Path, Status, SignerCertificate, TimeStamperCertificate
node tools/check-package.mjs
(Get-FileHash $file -Algorithm SHA256).Hash -eq (Get-Content .\dist\SHA256.txt)
```

Kết quả mong đợi là `Valid`, người ký Cao Đăng Khoa, dấu thời gian DigiCert và phép so sánh trả về `True`. Máy khác có thể chưa tin cậy chứng thư tự ký. CI dùng `-Unsigned` vì không có khóa riêng. Tùy chọn này cũng thay bộ cài và mã băm trong `dist` nếu chạy cục bộ.

## Trước khi phát hành

- Đối chiếu phiên bản, tệp khóa và [quy trình CI](../.github/workflows/ci.yml). Thử cài, khôi phục thanh tác vụ và gỡ trên tài khoản thử nghiệm.
- Kiểm tra riêng hai lựa chọn giữ và xóa dữ liệu. Khi thêm kết nối mạng, cập nhật [chính sách quyền riêng tư](PRIVACY.md) với dữ liệu gửi đi, bên nhận, thời hạn lưu và cách tắt.
- Đính kèm giấy phép, thông báo áp dụng và mã nguồn tương ứng theo [hướng dẫn phân phối](LEGAL.md). Kiểm tra gói không chứa khóa API, tệp cấu hình cá nhân hoặc lịch sử sử dụng.
