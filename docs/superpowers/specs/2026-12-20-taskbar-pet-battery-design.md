# Chó taskbar báo pin Bluetooth: thiết kế

Ngày: 2026-12-20. Trạng thái: chờ duyệt.

Mục đánh dấu **(đề xuất)** là lựa chọn của Claude, chưa được người dùng xác nhận riêng.

## Mục đích

Người dùng có nhiều thiết bị Bluetooth và thấy phiền mỗi lần phải mở Settings để xem pin. App đặt một chú chó pixel chạy trên mép taskbar. Hover vào chó thì thấy ngay thông số các thiết bị đang kết nối. App viết bằng Rust để ít tốn RAM.

## Phạm vi

**Làm:**
- Chó di chuyển trên mép taskbar, dùng sprite `pet1.png`.
- Hover hiện bảng thiết bị đang kết nối và pin.
- Cử chỉ của chó phản ánh tình trạng pin.
- Cảnh báo khi pin yếu.

**Không làm:** kết nối/ngắt thiết bị, đổi loa mặc định, lịch sử pin, cửa sổ cài đặt, đọc pin qua giao thức riêng của từng hãng.

**Coi là hỏng nếu:** chó cản thao tác chuột, che video hoặc game fullscreen, hiện số pin cũ như số thật, hoặc tốn RAM như một app webview.

## Các cách đã cân nhắc

| Cách | Đánh đổi | Kết quả |
|---|---|---|
| Win32 thuần, cửa sổ layered | Tự viết phần vẽ và hover, RAM thấp | **Chọn** |
| Tauri như `pet-break` | Làm giao diện nhanh hơn, nhưng chó hiện suốt ngày nên WebView2 chạy suốt ngày | Loại |
| Menu tray, không có chó | Nhẹ và đơn giản nhất | Người dùng chuyển sang ý tưởng chó |

Vị trí: người dùng chọn chạy **trên mép taskbar**, không chạy bên trong taskbar.

## Hành vi

### Chó

Sheet 512×1408, lưới 4 cột × 11 hàng, ô 128×128, 37 khung có hình, nền trong suốt. Hàng đếm từ 1.

| Trạng thái | Hàng | Số khung | Điều kiện |
|---|---|---|---|
| Nghỉ | 1-2 | 6 | Giữa các lần chạy, hoặc đang được hover |
| Vui | 3-4 | 7 | Một thiết bị vừa kết nối; phát một lần |
| Chạy | 5-6 | 6 | Đang di chuyển; chạy sang trái thì lật ngang |
| Buồn | 7-9 | 10 | Có thiết bị đang kết nối, pin ≤ 20% |
| Nằm | 10-11 | 8 | Có thiết bị đang kết nối, pin ≤ 5%; phát hàng 10 một lần, rồi lặp hàng 11 |

- Ưu tiên: Nằm > Buồn > Vui > Chạy/Nghỉ.
- **(đề xuất)** Khi Buồn hoặc Nằm, chó đứng yên tại chỗ, vì sheet không có bộ khung di chuyển riêng cho hai trạng thái này.
- Thiết bị không rõ pin không ảnh hưởng tới trạng thái của chó.
- **(đề xuất)** Chó chạy tới điểm ngẫu nhiên trên mép taskbar, nghỉ vài giây, rồi chạy tiếp.
- Kích thước: ô 64×64 ở DPI 100%, chó cao khoảng 41px. Nhân theo DPI của màn hình.
- Thu nhỏ bằng bộ lọc mượt. Đã thử cả hai kiểu; nearest-neighbor làm mất nét mắt của khung buồn.
- Căn theo chân: đường chân ở y=110 trong ô gốc với tư thế đứng, y=117 với tư thế nằm. Khung chạy nhấc chân khỏi mặt đất là chủ ý, không căn lại.

### Kéo và thả

Người dùng yêu cầu thêm ngày 2026-12-20.

- Giữ chuột trái vào chó để kéo đi trong màn hình chính. Thả ra thì chó rơi xuống mép taskbar tại chỗ đó, rồi hoạt động tiếp.
- Khi bị nhấc lên, chó quẫy chân (dùng khung chạy). Nếu đang Buồn hoặc Nằm thì giữ nguyên tư thế.
- Bảng thông số ẩn trong lúc kéo và rơi.
- Chuột phải vào chó mở cùng menu với icon tray.

### Bảng thông số khi hover

```text
┌──────────────────────┐
│ ⌨ AULA-F75      100% │
│ 🖱 EM6102WL  không rõ │
└──────────┬───────────┘
          chó
━━━━━━━━━━━━━━━━━━━━━━━━ taskbar
```

- Mỗi dòng có icon loại thiết bị: chuột, bàn phím, tai nghe, loa, điện thoại, tay cầm. Không rõ loại thì dùng logo Bluetooth. (Người dùng yêu cầu thêm ngày 2026-12-20.)

- Chỉ hiện thiết bị **đang kết nối**.
- Không có thiết bị nào: "Không có thiết bị nào đang kết nối".
- Hover thì chó dừng lại; nếu đang Buồn hoặc Nằm thì giữ nguyên tư thế. Rời chuột thì bảng ẩn.
- Bảng luôn nằm trọn trong màn hình, kể cả khi chó ở sát mép.
- **(đề xuất)** Màu bảng theo chế độ sáng/tối của Windows. Pin ≤ 20% hiện màu đỏ.

### Cảnh báo và tray

- Thông báo Windows khi pin thiết bị đang kết nối xuống ≤ 20%. Mỗi thiết bị báo một lần, và chỉ báo lại sau khi pin đã lên ≥ 25%.
- Menu tray: "Chạy cùng Windows" (tắt sẵn; đã bật trên máy người dùng theo yêu cầu) và "Thoát".

### Không gây cản trở

- Click xuyên qua bảng và phần trong suốt quanh chó. Pixel có hình của chó nhận chuột, vì cần cho kéo thả.
- Cửa sổ không nhận focus, không hiện trong Alt+Tab.
- Ẩn khi có app fullscreen trên màn hình chính.
- Chỉ chạy ở màn hình chính. Cập nhật vị trí khi độ phân giải, DPI hoặc taskbar thay đổi.
- Chỉ cho phép một bản app chạy cùng lúc.

## Đọc thiết bị

Đã kiểm tra trên máy người dùng (Windows 11, 2026-12-20):

- Pin: property `{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2`, kiểu Byte. Với thiết bị BLE, property nằm ở node thiết bị (`BTHLE\DEV_...`). Với tai nghe classic, nó nằm ở node con "Hands-Free AG" (`BTHENUM\...`).
- Kết nối: property `{83DA6326-97A6-4088-9453-A1923F573B29} 15`, kiểu Boolean, đọc ở node `DEV_`.
- Gộp các node của cùng một thiết bị theo `DEVPKEY_Device_ContainerId`. Một thiết bị có thể có cả node classic và BLE (ví dụ Tizundz); chỉ cần một node đang kết nối thì coi là đang kết nối.
- Loại thiết bị: `DEVPKEY_DeviceContainer_Category` ở node `DEV_`, ví dụ `Input.Mouse`, `Input.Keyboard`, `Communication.Headset.Bluetooth`.
- Thiết bị đã ngắt vẫn giữ số pin cũ, nên không dùng số đó.
- EM6102WL không có Battery Service chuẩn (0x180F), chỉ có service riêng của hãng. App hiện "không rõ".

**(đề xuất)** Đọc lại mỗi 10 giây bằng CfgMgr32, trên thread riêng để chó không bị khựng. Node Bluetooth vẫn tồn tại khi thiết bị ngắt, nên thông báo thêm/bớt thiết bị của Windows không đủ tin cậy để thay cho việc đọc định kỳ.

Nếu một lần đọc lỗi, giữ kết quả trước và thử lại ở chu kỳ sau. Không đọc được pin thì hiện "không rõ", không hiện 0%.

## Mục tiêu đo được

Đo trên bản release, sau 10 phút chạy:
- Private memory dưới 10 MB.
- CPU trung bình dưới 0,5% toàn máy.

Đây là mục tiêu, chưa phải số đã đo.

## Kiểm tra

- Unit test cho logic thuần: chọn trạng thái chó, ngưỡng cảnh báo và báo lại, gộp node theo container, giới hạn vị trí.
- Thử tay: hover, click xuyên qua chó, app fullscreen, đổi DPI, ngắt/kết nối WH-CH720N, so số pin với Settings.
- Có chế độ giả lập pin ở bản debug để xem trạng thái Buồn và Nằm mà không cần chờ pin cạn.

## Để người viết code tự quyết

Cách chia module, tốc độ chạy và nhịp khung hình, font và khoảng cách trong bảng, thư viện giải mã PNG.

## Lưu ý

- `pet1.png` được nhúng vào file exe. Nguồn: bản miễn phí của [Kawaii Pixel Pet Pack](https://assets2d.itch.io/kawaii-pixel-pet-pack) (assets2D). Điều khoản trên trang cho dùng và chỉnh sửa trong sản phẩm, cấm phân phối lại sprite như một bộ asset riêng.
