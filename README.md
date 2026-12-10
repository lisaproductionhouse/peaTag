# peaTag

Công cụ desktop gắn thẻ HTML cho web builder, kế thừa ID khi cập nhật và dịch đa ngôn ngữ
(EN / VI / ZH / JA). Giao diện viết bằng [GPUI](https://crates.io/crates/gpui); toàn bộ xử lý nằm
trong module `engine`, không phụ thuộc giao diện.

## Tính năng

- **Nạp tệp**: kéo thả tệp hoặc cả thư mục vào cửa sổ (tự quét `.html` / `.htm`, kể cả thư mục
  con), hoặc bấm **Chọn tệp**. Danh sách bên trái lọc được theo trạng thái.
- **Hai chế độ**: *Tạo mới* và *Cập nhật* (đối chiếu bản mới với bản đã xuất trước đó).
- **Gắn thẻ**: nội dung gốc là tiếng Anh. Mỗi phần tử nhận `data-builder-id`
  (`{khu vực}_{loại}_{số}`) và `data-editable`; chỉ **thêm thuộc tính**, không thêm/xoá/đổi
  chỗ thẻ nào. Ở chế độ Cập nhật, phần tử khớp với bản cũ kế thừa lại ID cũ, phần tử mới nhận
  ID nối tiếp và ID đã bỏ không bao giờ được dùng lại.
- **Dịch**: tra `local_dict.json` trước. **API dịch online mặc định TẮT**; khi bật, các đoạn chưa
  có trong từ điển được dịch ở luồng nền, bản dịch mới tự lưu vào từ điển. Số điện thoại, email,
  Lorem Ipsum không gửi đi dịch. Dịch cả `placeholder`, `alt`, `title`, `content`, `value`.
- **Xem trước & đối chiếu**: hai khung song song (cuộn đồng bộ, cuộn ngang được), chuyển giữa
  *Mã HTML* và *Xem trang*. Chế độ Cập nhật đánh dấu dòng thêm `+` / sửa `~` / xoá `−` và tô
  từng từ bị đổi; đoạn chưa dịch được tô nền hổ phách.
- **Xuất**: mặc định chọn cả 4 ngôn ngữ (EN cũng cần ra tệp đã gắn ID). Tệp xuất nằm **cạnh
  tệp gốc**, tên `{tên}_{ngôn ngữ}.html` (ví dụ `index_vi.html`); trùng tên thì tự thêm `_v2`,
  `_v3`… chứ không ghi đè. Nút xuất tự vô hiệu hoá khi API còn dịch dở.

## Chế độ Cập nhật hoạt động thế nào

Giao diện chỉ có một vùng thả, nên peaTag **tự tìm bản đã xuất** nằm cạnh tệp mới: các tệp cùng
thư mục, cùng tên gốc, có hậu tố ngôn ngữ (`index_en.html`, `index_vi_v2.html`…) và đã có
`data-builder-id`. Mỗi ngôn ngữ lấy phiên bản cao nhất. Tên khớp bất kể hậu tố ngôn ngữ hay
phiên bản (`index.html` ↔ `index_en.html`). Nếu bản đã xuất nằm ở nơi khác, kéo thả nó vào cửa
sổ ở chế độ Cập nhật: tệp có hậu tố ngôn ngữ và đã có thẻ của peaTag được nhận làm bản đối chiếu
thay vì thêm vào danh sách.

## Chạy

```
cargo run --release
```

Từ điển `local_dict.json` được đọc ở thư mục làm việc (bản debug) hoặc cạnh tệp `.exe` (bản
release); chưa có thì bắt đầu rỗng. Định dạng:

```json
{ "Liên hệ": { "en": "Contact", "zh-CN": "联系我们", "ja": "お問い合わせ" } }
```

Lưu ý: khoá ngôn ngữ Trung là `zh-CN` (không phải `zh`).

CI (`.github/workflows/rust.yml`) biên dịch bản Windows và đăng `peatag.exe` làm artifact.

## Cấu trúc

```
src/
├── main.rs            khởi tạo cửa sổ
├── app.rs             trạng thái giao diện, nối giao diện với engine (dịch nền, nạp, xuất)
├── app/               header · sidebar · workspace (2 khung) · footer
├── ui/                thành phần dùng chung: icon, nút, công tắc, nhãn…
├── theme.rs           bảng màu sáng/tối
├── lang.rs            Lang: EN / VI / ZH / JA
└── engine/            LÕI XỬ LÝ — không phụ thuộc giao diện
    ├── tagger/        đọc HTML, gắn data-builder-id / data-editable, kế thừa ID
    ├── translate/     từ điển, dịch online chạy nền, thống kê
    ├── files.rs       nạp tệp/thư mục, khớp tên, tìm bản đã xuất
    ├── pipeline.rs    nạp → khớp → gắn thẻ → dịch (có bộ nhớ đệm)
    ├── view.rs        gióng hàng đối chiếu, tô cú pháp, đánh dấu đoạn dịch
    ├── export.rs      xuất hàng loạt
    └── doc.rs         kiểu dữ liệu dùng chung
```

## Kiểm thử

`cargo test` chạy các bài kiểm tra của `engine` (gắn thẻ, kế thừa ID, từ điển, đặt tên tệp,
gióng hàng đối chiếu, quy trình xử lý…).
