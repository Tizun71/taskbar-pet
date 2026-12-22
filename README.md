# Taskbar Pet

Chú chó pixel chạy trên mép taskbar Windows. Đưa chuột vào chó để xem pin của các thiết bị Bluetooth đang kết nối.

Viết bằng Rust và Win32 thuần, không dùng webview, để tốn ít RAM.

## Tính năng

- Chó tự chạy và nghỉ trên mép taskbar. Giữ chuột trái để kéo chó đi, thả ra thì chó rơi xuống.
- Hover hiện bảng thiết bị Bluetooth đang kết nối và pin của từng thiết bị. Thiết bị không báo pin thì hiện "không rõ".
- Tâm trạng của chó theo pin: buồn khi có thiết bị còn ≤ 20%, nằm lăn ra khi còn ≤ 5%, vui khi có thiết bị vừa kết nối.
- Thông báo Windows khi pin xuống ≤ 20%.
- Tự ẩn khi có app fullscreen.
- Pomodoro: trong giờ tập trung chó đứng yên và thông báo pin yếu được hoãn, trừ khi pin còn ≤ 5%. Hết giờ chó giơ biển hỏi bạn muốn nghỉ hay làm thêm 5 phút, không tự chuyển.
- Đổi được thời gian tập trung, nghỉ ngắn, nghỉ dài và số phiên trước khi nghỉ dài.
- Menu ở icon tray (hoặc chuột phải vào chó): Pomodoro, chạy cùng Windows, thoát.

## Dự định

- Đổi pet

## Chạy

Cần Windows 10/11 và Rust stable (edition 2024, từ 1.85).

```sh
cargo run              # chạy thử
cargo test             # unit test
cargo build --release  # ra target/release/device-pet.exe
```

Thử nhanh Pomodoro ở bản debug, mỗi phút rút còn 1 giây (PowerShell):

```powershell
$env:DEVICE_PET_MINUTE_MS = 1000; cargo run
```

Tài liệu thiết kế nằm trong `docs/`.

## Hình ảnh

Sprite `assets/pet1.png` lấy từ bản miễn phí của [Kawaii Pixel Pet Pack](https://assets2d.itch.io/kawaii-pixel-pet-pack), tác giả **assets2D**. Sprite thuộc về tác giả và theo điều khoản ghi trên trang đó: được dùng và chỉnh sửa trong sản phẩm, không được bán lại hoặc phân phối lại sprite như một bộ asset riêng.
