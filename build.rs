// Gắn biểu tượng và thông tin phiên bản vào tệp .exe khi biên dịch cho Windows.
fn main() {
    println!("cargo:rerun-if-changed=dong_goi/bieu_tuong.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("dong_goi/bieu_tuong.ico");
        r.set("ProductName", "Báo giá tủ điện");
        r.set("FileDescription", "Báo giá tủ điện");
        if let Err(e) = r.compile() {
            println!("cargo:warning=Khong gan duoc bieu tuong: {e}");
        }
    }
}
