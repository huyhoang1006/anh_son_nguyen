# Báo giá tủ điện

Phần mềm lập báo giá tủ điện chạy trên Windows, viết bằng Rust.

Nhập biểu yêu cầu báo giá của khách (Excel), phần mềm tự dò mã và giá trong bảng giá, tính giá bán theo tủ rồi xuất báo giá ra Excel theo mẫu công ty.

## Đọc sơ đồ một sợi

Ở trang Báo giá, bấm **Đọc sơ đồ một sợi (PDF)**. Phần mềm lấy từng chữ kèm tọa độ trong tệp PDF, ghép các chữ đứng sát nhau (`MCCB`, `3P`, `100A`, `36kA`) thành một thiết bị rồi gom theo tủ. Mã nguồn ở `static/so_do.js`, kiểm tra bằng `node kiem_tra/so_do.js`. Việc đọc diễn ra ngay trong máy, dùng pdf.js của Mozilla (`static/pdfjs`, giấy phép Apache 2.0).

Chỉ đọc được PDF còn chữ thật, xuất từ phần mềm vẽ. Ảnh quét và ký hiệu vẽ bằng nét thì không đọc được.

## Biên dịch

Cần Rust (https://rustup.rs) và Visual Studio Build Tools.

```powershell
cargo test
cargo build --release
```

Tệp chạy: `target\release\bao_gia_tu_dien.exe`.

## Dữ liệu ban đầu

Thư mục `du_lieu_goc` không có trên git vì chứa giá mua vào, dấu và chữ ký của công ty. Khi lấy mã nguồn về máy khác, chép tay thư mục này vào cạnh `Cargo.toml`. Phần mềm nạp nó một lần, ở lần chạy đầu tiên.

| Tệp | Nội dung |
| --- | --- |
| `bang_gia.xlsx` | Bảng giá của hãng, có cột giá |
| `thong_so.xlsx` | Bảng thông số kỹ thuật, không có giá |
| `bao_gia_mau.xlsx` | Báo giá cũ, để học giá các món ngoài bảng giá |
| `cai_dat.json` | Thông tin công ty, điều khoản, hệ số |
| `dau_trang.png`, `qr.png`, `dau_ky.png` | Hình trên trang bìa |

Không có thư mục này phần mềm vẫn chạy; nhập bảng giá và cài đặt từ giao diện.

## Phát hành bản mới

GitHub Actions làm tự động, cấu hình ở `.github/workflows/ci_cd.yml`:

1. Sửa mã nguồn, rồi tăng số `version` trong `Cargo.toml` (ví dụ `1.1.0` thành `1.1.1`).
2. Chạy `cargo build` một lần để `Cargo.lock` đổi theo.
3. `git add .`, `git commit -m "Nội dung thay đổi"`, `git push`.

Mỗi lần đẩy lên nhánh `main`, GitHub chạy kiểm tra. Nếu số phiên bản chưa từng phát hành, GitHub đóng gói bộ cập nhật và đăng ở mục Releases. Phần mềm trên máy người dùng thấy bản mới ở lần mở kế tiếp. Nội dung commit hiện cho người dùng đọc.

Phần mềm tải bản mới không cần đăng nhập, nên kho này phải để công khai (Public). Bộ cập nhật không kèm `du_lieu_goc`; máy mới vẫn phải cài lần đầu bằng bộ cài đầy đủ tạo ở mục dưới.

## Tạo bộ cài đầy đủ (dùng nội bộ)

Cài NSIS (https://nsis.sourceforge.io), rồi chạy trong thư mục `dong_goi`:

```powershell
makensis bo_cai.nsi
```

## Nơi lưu dữ liệu

Trong thư mục `%LOCALAPPDATA%\BaoGiaTuDien`: `du_lieu.db` là báo giá, bảng giá, cài đặt; `tep_dinh_kem` là các tệp gắn vào mã hàng. Cài đè bản mới hoặc gỡ phần mềm đều không mất hai mục này. Muốn sao lưu thì đóng cửa sổ phần mềm rồi chép cả hai đi.

## Mã nguồn

| Tệp | Việc |
| --- | --- |
| `src/khop.rs` | Dò mã từ câu mô tả |
| `src/doc_excel.rs` | Đọc bảng giá và biểu của khách |
| `src/xuat_excel.rs` | Xuất báo giá ra Excel |
| `src/tinh.rs` | Tính tiền |
| `src/thong_so.rs` | Tách thông số thành từng cột |
| `src/tep.rs` | Tệp đính kèm của mã hàng |
| `src/anh_excel.rs` | Lấy ảnh thiết bị nhúng trong tệp Excel |
| `src/cap_nhat.rs` | Tự cập nhật phần mềm |
| `src/csdl.rs` | Cơ sở dữ liệu SQLite |
| `src/api.rs` | Các đường dẫn thêm, xem, sửa, xóa |
| `src/cua_so.rs` | Mở cửa sổ phần mềm |
| `static/` | Giao diện |
