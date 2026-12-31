# Chính sách quyền riêng tư của KhoaLume

Áp dụng cho ứng dụng Windows phiên bản 0.1.6 do Cao Đăng Khoa duy trì. KhoaLume không yêu cầu tài khoản KhoaLume. Một số tiện ích kết nối với tài khoản hoặc máy chủ do bạn lựa chọn.

## Dữ liệu trên máy

| Tính năng | Mục đích và dữ liệu | Thời gian lưu |
| --- | --- | --- |
| Kho tạm | Tìm và dán lại văn bản hoặc ảnh đã sao chép | Tối đa 30 mục gần nhất trong RAM. Tối đa 50 mục văn bản ghim được lưu trên đĩa bằng Windows DPAPI cho tài khoản hiện tại cho đến khi xóa |
| Thời gian sử dụng | Thống kê tên ứng dụng và số giây sử dụng | 8 ngày |
| Hiệu năng | Ghi số liệu CPU, RAM, ổ đĩa và GPU mỗi phút để vẽ biểu đồ | Tối đa 30 ngày |
| Thời gian lập trình | Tính thời gian hoạt động trong các ứng dụng lập trình | Tách riêng với thống kê sử dụng. Nên xóa dữ liệu ứng dụng nếu cần loại bỏ toàn bộ lịch sử |
| Cấu hình | Giao diện, ứng dụng ghim, thư mục và tùy chọn cá nhân | Qua các lần khởi động cho đến khi sửa hoặc xóa |

Để hiển thị cửa sổ, thông báo và nội dung đang phát, KhoaLume có thể đọc tiêu đề, nội dung tin nhắn và thông tin bài hát. Tệp `state.json` không lưu nội dung thông báo hoặc tiêu đề cửa sổ. Ảnh chụp, văn bản nhận dạng và nội dung bạn sao chép có thể tồn tại ở nơi bạn lưu hoặc dán chúng.

DPAPI bảo vệ dữ liệu ghim theo tài khoản Windows. Phần mềm chạy dưới cùng tài khoản vẫn có thể truy cập dữ liệu. Không ghim mật khẩu, mã xác thực hoặc khóa API.

## Khi nào dữ liệu rời máy?

| Thao tác | Bên nhận và dữ liệu có thể được gửi |
| --- | --- |
| Tìm địa điểm và xem thời tiết | Open-Meteo nhận tên địa điểm tìm kiếm hoặc tọa độ dự báo và chất lượng không khí |
| Tra IP công cộng | ipwho.is thấy địa chỉ IP để trả về thông tin mạng và vị trí gần đúng |
| Tra lời bài hát | LRCLIB nhận thông tin như tên bài và nghệ sĩ |
| Bật cập nhật tự động | GitHub nhận yêu cầu kiểm tra hằng ngày và tải bản mới nếu có. Bản tải về có thể được cài lần khởi động tiếp theo |
| Dùng AI, thư, Git hoặc plugin | Dịch vụ được cấu hình có thể nhận câu hỏi, ngữ cảnh, nội dung thư, thông tin kho mã hoặc thông tin xác thực cần cho yêu cầu |
| Trả lời thông báo | Ứng dụng nhắn tin liên quan xử lý và chuyển nội dung trả lời tới người nhận |

Máy chủ nhận kết nối có thể thấy IP và thời điểm truy cập. Nhà cung cấp có thể xử lý dữ liệu ngoài Việt Nam và áp dụng thời hạn lưu riêng. Kiểm tra chính sách của dịch vụ trước khi kết nối. Không gửi tài liệu của người khác nếu bạn chưa có quyền chia sẻ.

## Giảm dữ liệu được ghi

Trong [tệp cấu hình](USAGE.md), đổi các giá trị sau thành `false`. Bốn mục đầu bật mặc định. Kiểm tra cập nhật tự động và hiển thị lời trên thanh mặc định tắt.

| Mục | Khóa |
| --- | --- |
| `[clipboard]` | `enabled` |
| `[screen_time]` | `enabled` |
| `[coding_time]` | `enabled` |
| `[task_manager]` | `history` |
| `[updates]` | `auto` |

Tắt ghi mới có thể vẫn để lại dữ liệu cũ. Xóa riêng mục đã ghim, kiểm tra lịch sử clipboard của Windows và thu hồi quyền thông báo trong cài đặt quyền riêng tư của Windows nếu cần. Ngắt kết nối tài khoản và thu hồi token tại nhà cung cấp để ngừng quyền truy cập.

<a id="go-cai-dat"></a>
## Gỡ cài đặt và xóa dữ liệu

1. Sao lưu cấu hình cần giữ trong `%APPDATA%\KhoaLume`. Dữ liệu cục bộ nằm ở `%LOCALAPPDATA%\KhoaLume`.
2. Mở **Cài đặt Windows → Ứng dụng → Ứng dụng đã cài đặt → KhoaLume → Gỡ cài đặt**.
3. Chọn ô xóa dữ liệu trong hộp thoại gỡ. Tùy chọn này xóa hai thư mục trên và thông tin đăng nhập mang tiền tố của ứng dụng trong Windows Credential Manager. Mặc định trình gỡ giữ lại dữ liệu.
4. Kiểm tra lại nếu trình gỡ báo lỗi. Xóa riêng bản sao lưu, ảnh đã xuất và dữ liệu trên dịch vụ ngoài nếu cần.

## Quyền và yêu cầu hỗ trợ

Bạn có thể xem, sao lưu, chỉnh sửa hoặc xóa dữ liệu trên máy theo hướng dẫn trên. Với dữ liệu đã gửi cho dự án, liên hệ [Cao Đăng Khoa](https://github.com/dangkhoa2004) để yêu cầu truy cập, sửa, xóa, hạn chế xử lý hoặc rút lại sự đồng ý khi áp dụng. Nếu chưa thấy kênh riêng, chỉ yêu cầu cách liên hệ qua [Issues](https://github.com/dangkhoa2004/KhoaLume/issues). Không đăng thông tin nhận dạng hay bằng chứng nhạy cảm công khai.

Với dữ liệu do dịch vụ ngoài quản lý, gửi yêu cầu trực tiếp tới dịch vụ đó. Bạn có thể khiếu nại đến cơ quan có thẩm quyền theo pháp luật áp dụng. Xem [Luật Bảo vệ dữ liệu cá nhân số 91/2025/QH15](https://vanban.chinhphu.vn/?docid=214590&pageid=27160).
