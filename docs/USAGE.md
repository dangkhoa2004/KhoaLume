# Sử dụng KhoaLume

## Tùy chỉnh

Mở phần cài đặt của KhoaLume để chọn giao diện và tiện ích. Nếu cần sửa trực tiếp, thoát ứng dụng, sao lưu tệp cấu hình rồi mở bằng PowerShell.

```powershell
notepad "$env:APPDATA\KhoaLume\config.toml"
```

Chỉnh khóa đã có trong từng mục TOML. Khai báo trùng một mục có thể khiến tệp không đọc được. Lưu rồi mở lại KhoaLume. Nếu cấu hình lỗi, phục hồi bản sao khi ứng dụng đang đóng.

## Cài đặt Windows theo chủ đề KhoaLume

Mở **Cài đặt KhoaLume → Start, cửa sổ và phím → Phím tắt**. Chọn **Mở** bên cạnh **Cài đặt Windows** để xem thử, hoặc bật **Cài đặt Windows của KhoaLume** để dùng với **Win+I** và các nút mở Cài đặt Windows trong KhoaLume. Tính năng mặc định tắt.

Trang chủ dùng chủ đề đang chọn. Bạn có thể chỉnh âm lượng và bật tắt các chức năng thiết bị hỗ trợ. Chọn nhóm ở cột trái hoặc tìm bằng tên tiếng Việt, tiếng Anh hay từ khóa không dấu. Các dòng trong mục **Mở trong Windows** chuyển thẳng đến trang hệ thống tương ứng.

- **Mở Windows gốc** mở Settings một lần, giữ nguyên lựa chọn Win+I.
- **Khôi phục** trên trang chủ tắt giao diện riêng và mở Settings gốc. Bạn cũng có thể tắt công tắc ở trang Phím tắt hoặc đặt `win_i = false` trong mục `[keys]` của `config.toml`.
- Khi KhoaLume thoát, Windows tiếp tục xử lý Win+I. Các liên kết `ms-settings:` của ứng dụng khác vẫn mở Settings gốc.

## Khung cửa sổ

Trong **Giao diện → Kính mờ và khung**, bật **Phóng to có lề** để dùng góc tròn cho các cửa sổ ứng dụng có thanh tiêu đề. Ba nút màu vàng, xanh và đỏ ở góc trên bên phải có công tắc riêng.

Khi phóng to, KhoaLume chừa 10 px ở hai bên và dưới, 6 px phía trên vùng làm việc, với bán kính góc 18 px ở tỉ lệ hiển thị 100%. Các kích thước này thay đổi theo DPI của từng màn hình. Khi cửa sổ ở kích thước thường, Windows quyết định độ bo góc và bóng đổ.

KhoaLume nhận diện cả cửa sổ tự vẽ thanh tiêu đề như Claude. Các ứng dụng tự quản lý nút thu nhỏ, phóng to và đóng có thể giữ nút gốc. Một số ứng dụng tự đặt lại góc vuông sau khi thay đổi kích thước. KhoaLume tránh ép thay đổi liên tục để cửa sổ không nhấp nháy. Cửa sổ có quyền cao hơn, cửa sổ có hình dạng đặc biệt và chế độ toàn màn hình có thể giữ nguyên giao diện riêng.

Tắt **Phóng to có lề** để trả lại khung gốc. Nếu cần sửa tệp cấu hình, đặt `floating_maximize = false` trong mục `[appearance]`.

## Dùng trên máy chung

Tắt các mục lịch sử theo [hướng dẫn quyền riêng tư](PRIVACY.md). Trước khi chia sẻ màn hình, đóng bảng thông báo, kho tạm và cửa sổ trò chuyện. Khi chụp ảnh để báo lỗi, kiểm tra cả tên tài khoản, tên tệp và nội dung ở màn hình phụ.

## Khi gặp sự cố

Nếu thanh tác vụ biến mất, dùng [lệnh khôi phục](../README.md#khôi-phục-thanh-tác-vụ-windows). Nếu phím tắt bị trùng, thử tắt phím tương ứng trong cấu hình và mở lại ứng dụng.

Trước khi dọn bộ nhớ hoặc sắp xếp thư mục tải xuống, xem danh sách tệp bị tác động và sao lưu dữ liệu quan trọng. Gỡ ứng dụng không hoàn tác các thao tác này.

Với lỗi thông thường, gửi phiên bản Windows, phiên bản KhoaLume và các bước tái hiện qua [GitHub Issues](https://github.com/dangkhoa2004/KhoaLume/issues). Xem [hướng dẫn bảo mật](SECURITY.md) nếu lỗi liên quan đến dữ liệu riêng tư.
