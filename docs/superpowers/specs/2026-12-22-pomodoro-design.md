# Pomodoro cho chó taskbar: thiết kế

Ngày: 2026-12-22. Trạng thái: đã làm. Người dùng bảo làm tiếp trước khi duyệt riêng tài liệu này.

Mục đánh dấu **(đề xuất)** là lựa chọn của Claude, chưa được người dùng xác nhận riêng. Thiết kế gốc của app nằm ở `2026-12-20-taskbar-pet-battery-design.md`.

## Mục đích

Người dùng muốn dùng Pomodoro cho các khoảng focus time. Chó trên taskbar giữ nhịp: tập trung một quãng, nghỉ, rồi lặp lại. Hết mỗi quãng, chó hỏi người dùng muốn làm gì tiếp. App không tự chuyển pha và không bắt nghỉ.

Đây là bước đầu của hướng mở rộng app. Bước sau là đổi pet, chưa làm ở đây.

## Phạm vi

**Làm:**
- Hẹn giờ tập trung, nghỉ ngắn, nghỉ dài sau mỗi N phiên.
- Biển hỏi có nút bấm mỗi khi hết một quãng.
- Cửa sổ cài đặt để đổi thời gian, lưu lại qua các lần khởi động.
- Xem thời gian còn lại khi hover và trong tooltip tray.

**Không làm:** thống kê hay lịch sử phiên, chặn màn hình hay bắt nghỉ, gắn tên công việc cho phiên, âm thanh riêng, đồng bộ với `pet-break`, đổi pet.

**Coi là hỏng nếu:**
- Cắt ngang lúc đang tập trung: không popup, không cướp focus bàn phím, không thông báo không cần thiết giữa phiên.
- Tự chuyển pha khi người dùng chưa bấm.
- Mất hoặc lệch đồng hồ mà không ai biết, ví dụ sau khi máy ngủ.
- Biển hay cửa sổ cài đặt làm app tốn RAM như app webview. Mục tiêu private memory dưới 10 MB vẫn giữ.

## Các cách đã cân nhắc

| Cách đổi thời gian | Đánh đổi | Kết quả |
|---|---|---|
| Menu có sẵn vài mức (25/5, 50/10, 90/20) | Ít code nhất, nhưng chỉ chọn được trong mấy mức có sẵn | Loại |
| Cửa sổ cài đặt có ô nhập số | Nhập số nào cũng được, thêm vài trăm dòng Win32; là cửa sổ cài đặt đầu tiên của app | **Người dùng chọn** |
| Menu có sẵn và mục "Tùy chỉnh…" mở file bằng Notepad | Ít code, nhập số nào cũng được, nhưng thô và dễ gõ sai | Loại |

| Khi hết một quãng | Đánh đổi | Kết quả |
|---|---|---|
| Chỉ nhắc nhẹ | Không làm đứt mạch, nhưng dễ bỏ qua giờ nghỉ | Loại |
| Bắt nghỉ như `pet-break` | Chắc chắn được nghỉ, nhưng cắt ngang lúc đang tập trung sâu | Loại |
| Mỗi lần hỏi người dùng | Người dùng tự quyết, nhưng phải bấm mỗi lần hết quãng | **Người dùng chọn** |

Thiết kế gốc ghi "không làm cửa sổ cài đặt". Người dùng đã đổi quyết định này cho Pomodoro.

## Hành vi

### Các pha

```text
Chưa chạy ──Bắt đầu──▶ Tập trung ──hết giờ──▶ Hỏi "Nghỉ chưa?"
                         ▲                    │ Nghỉ        │ +5 phút
                         │                    ▼             └──▶ Tập trung thêm 5 phút
                     Bắt đầu            Nghỉ (ngắn/dài) ──hết giờ──▶ Hỏi "Làm tiếp chưa?"
                         └──────────────────────────────────────────┘
                                         Nghỉ thêm 5 phút ──▶ Nghỉ thêm 5 phút
```

- Mặc định: tập trung 25 phút, nghỉ ngắn 5 phút, nghỉ dài 15 phút, nghỉ dài sau mỗi 4 phiên.
- Một phiên được tính khi người dùng bấm **Nghỉ** ở cuối quãng tập trung. Phiên thứ N, 2N, … dẫn tới nghỉ dài; nút ghi đúng số phút, ví dụ "Nghỉ 15 phút".
- **+5 phút** và **Nghỉ thêm 5 phút** luôn là 5 phút, không cài đặt được, bấm được nhiều lần.
- Sau khi bấm **Bắt đầu** lúc hết giờ nghỉ, phiên tập trung mới bắt đầu ngay.
- **Dừng** (menu) đưa về "Chưa chạy" từ bất kỳ pha nào và đặt lại bộ đếm phiên về 0.
- **(đề xuất)** Không có tạm dừng ở bản này. Muốn ngưng thì Dừng, rồi Bắt đầu lại từ đầu phiên.
- **(đề xuất)** Khi biển đang hiện, đồng hồ đứng chờ. Không có pha nào chạy cho tới khi người dùng bấm. Người dùng rời máy thì về vẫn thấy biển.

### Bắt đầu và dừng

Menu tray, cũng là menu chuột phải vào chó, thêm các mục sau trên cùng:

```text
Bắt đầu tập trung        (khi chưa chạy)
Dừng Pomodoro            (khi đang chạy hoặc đang hỏi)
Cài đặt Pomodoro…
──────────────
Chạy cùng Windows
──────────────
Thoát
```

**(đề xuất)** Bấm chuột trái vào chó vẫn là kéo, không dùng để bắt đầu.

### Chó trong từng pha

- **Tập trung:** chó đứng yên tại chỗ ở tư thế Nghỉ, không chạy qua lại, để không làm rối mắt. Kéo thả vẫn được. Tâm trạng theo pin (Buồn, Nằm) vẫn thắng như cũ.
- **Nghỉ và Chưa chạy:** chó chạy chơi như hiện nay.
- **Lúc hết quãng:** chó diễn Vui một lần rồi đứng yên dưới biển. Tâm trạng theo pin vẫn thắng.

### Biển hỏi

```text
        ┌──────────────────────────────┐
        │   Xong 25 phút! Nghỉ chưa?   │
        │  [ Nghỉ 5 phút ] [ +5 phút ] │
        └──────────────┬───────────────┘
                      chó
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ taskbar
```

Hết giờ nghỉ: "Hết giờ nghỉ! Làm tiếp chưa?" với **[ Bắt đầu ]** và **[ Nghỉ thêm 5 phút ]**.

- Biển nằm trên đầu chó, đi theo chó, và luôn nằm trọn trong màn hình chính, giống bảng thông số.
- Chỉ hai nút nhận chuột. Phần còn lại của biển bấm xuyên qua được. Bấm nút không lấy focus của app đang dùng (giống cửa sổ chó: `WS_EX_NOACTIVATE`, `MA_NOACTIVATE`).
- Nút đổi màu khi hover. Màu theo chế độ sáng/tối của Windows như bảng thông số.
- Khi biển hiện, thông báo Windows hiện đúng một lần với cùng nội dung, phòng khi người dùng đang nhìn chỗ khác.
- **(đề xuất)** Biển ẩn trong lúc kéo chó và hiện lại khi chó đã đáp. Khi biển đang hiện, hover vào chó không mở bảng thông số, để bảng không che mất nút.
- **(đề xuất)** Khi có app fullscreen thì chó và biển ẩn như hiện nay. Thông báo Windows vẫn gửi; Windows tự giữ lại nếu đang bật chế độ tập trung của nó.

### Xem thời gian còn lại

- Bảng hover thêm một dòng đầu, ví dụ "Tập trung · còn 12:34" hoặc "Nghỉ · còn 03:10". Khi chưa chạy thì không có dòng này.
- Tooltip icon tray: "Tập trung · còn 12 phút", hoặc câu hỏi trên biển khi đang chờ. Khi chưa chạy: "Pin thiết bị Bluetooth" như cũ.
- **(đề xuất)** Bảng hover đang mở thì số giây cập nhật mỗi giây. Tooltip cập nhật mỗi phút.

### Báo pin yếu trong lúc tập trung

- Thông báo pin ≤ 20% được giữ lại tới khi hết quãng tập trung, rồi gửi một lần ở lần đọc pin kế tiếp (tối đa 10 giây).
- Pin ≤ 5% vẫn báo ngay.
- Chó vẫn đổi tâm trạng theo pin ngay lập tức. Đó là tín hiệu không làm phiền.

### Cửa sổ cài đặt

```text
┌ Cài đặt Pomodoro ───────────────── ✕ ┐
│ Tập trung                [ 25 ] phút │
│ Nghỉ ngắn                [  5 ] phút │
│ Nghỉ dài                 [ 15 ] phút │
│ Nghỉ dài sau mỗi         [  4 ] phiên│
│                                      │
│ [Mặc định]            [Lưu]  [Hủy]   │
└──────────────────────────────────────┘
```

- Mở từ "Cài đặt Pomodoro…". Đã mở rồi thì bấm lại chỉ đưa cửa sổ lên trước.
- Đây là cửa sổ bình thường, nhận focus, đóng được bằng ✕, Esc hay Hủy. Enter là Lưu.
- Giới hạn: tập trung 1–180 phút, nghỉ ngắn 1–60, nghỉ dài 1–120, số phiên 1–10. Ô chỉ nhận chữ số.
- Số ngoài giới hạn hoặc ô trống: không lưu, viền ô đó đỏ, kèm một dòng chữ nói giới hạn.
- **Mặc định** điền lại 25/5/15/4 vào ô, chưa lưu cho tới khi bấm Lưu.
- Lưu xong thì áp dụng từ quãng sau. Quãng đang chạy giữ thời gian cũ.
- **(đề xuất)** Dùng control Win32 chuẩn (EDIT, BUTTON) với font Segoe UI theo DPI. Không cần theo chế độ tối.

### Lưu cài đặt

- **(đề xuất)** File `%APPDATA%\DevicePet\settings.txt`, mỗi dòng `khóa=giá trị` (`focus_min`, `short_break_min`, `long_break_min`, `sessions_before_long`). Thư mục mang tên `DevicePet` cho khớp tên exe và khóa registry hiện có.
- Thiếu file, thiếu khóa, giá trị hỏng hoặc ngoài giới hạn: dùng mặc định cho khóa đó, không báo lỗi.
- Chỉ lưu cài đặt. Trạng thái Pomodoro đang chạy không được lưu: thoát app hay khởi động lại máy thì về "Chưa chạy".

### Máy ngủ, khóa màn hình

- **(đề xuất)** Mỗi quãng lưu mốc kết thúc theo giờ hệ thống (`SystemTime`), không theo bộ đếm. Máy ngủ hay khóa màn hình trong lúc tập trung thì thời gian vẫn tính. Lúc máy thức dậy, nếu đã quá mốc thì biển hiện ngay.
- Người dùng chỉnh giờ hệ thống lùi lại: mốc kết thúc không đổi, quãng có thể dài ra. Chấp nhận.

## Kiểm tra

- Unit test cho logic thuần trong module mới: chuyển pha, đếm phiên và nghỉ dài, +5 phút, Dừng, cài đặt mới chỉ áp dụng từ quãng sau, đọc file cài đặt (thiếu, hỏng, ngoài giới hạn), giữ và gửi lại thông báo pin.
- Có chế độ rút ngắn thời gian ở bản debug (biến môi trường, ví dụ phút thành giây) để thử cả vòng mà không phải chờ.
- Thử tay: biển không lấy focus khi bấm, phần ngoài nút bấm xuyên qua, biển nằm trong màn hình khi chó ở sát mép, DPI 100% và 150%, chế độ sáng/tối, app fullscreen, máy ngủ giữa phiên, cửa sổ cài đặt từ chối số sai.
- Đo RAM lại theo mục tiêu cũ sau 10 phút chạy với Pomodoro bật.

## Để người viết code tự quyết

Cách chia module, cách vẽ biển (GDI như `panel.rs` là hợp), kích thước và khoảng cách trong biển và cửa sổ cài đặt, nhịp timer, cách phát hiện máy thức dậy, tên biến môi trường debug.
