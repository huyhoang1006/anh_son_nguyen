//! Mở giao diện trong cửa sổ riêng của Microsoft Edge hoặc Chrome (không có thanh địa chỉ).

use crate::api::App;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

pub fn la_ban_dang_chay(cong: u16) -> bool {
    let hoi = || -> std::io::Result<String> {
        let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], cong).into(), Duration::from_millis(800))?;
        s.set_read_timeout(Some(Duration::from_millis(1500)))?;
        write!(s, "GET /api/suc-khoe HTTP/1.1\r\nHost: 127.0.0.1:{cong}\r\nConnection: close\r\n\r\n")?;
        let mut b = String::new();
        s.read_to_string(&mut b)?;
        Ok(b)
    };
    hoi().is_ok_and(|b| b.contains("bao_gia_tu_dien"))
}

fn tim_trinh_duyet() -> Option<PathBuf> {
    ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"].iter().filter_map(std::env::var_os)
        .flat_map(|g| ["Microsoft/Edge/Application/msedge.exe", "Google/Chrome/Application/chrome.exe"].map(|t| PathBuf::from(&g).join(t)))
        .find(|p| p.is_file())
}

/// Mở cửa sổ. Trả về tiến trình trình duyệt nếu mở được dạng cửa sổ riêng.
pub fn mo(cong: u16, dl: &Path) -> Option<Child> {
    let url = format!("http://127.0.0.1:{cong}/");
    if let Some(tb) = tim_trinh_duyet() {
        let c = Command::new(tb).arg(format!("--app={url}")).arg(format!("--user-data-dir={}", dl.join("cua_so").display()))
            .args(["--window-size=1400,880", "--no-first-run", "--no-default-browser-check", "--disable-background-mode"]).spawn();
        if let Ok(c) = c {
            return Some(c);
        }
    }
    let _ = if cfg!(windows) { Command::new("rundll32").args(["url.dll,FileProtocolHandler", &url]).spawn() } else { Command::new("xdg-open").arg(&url).spawn() };
    None
}

/// Trình duyệt còn chạy với thư mục riêng của phần mềm hay không.
/// Edge và Chrome giữ một tệp khóa trong thư mục đó suốt lúc chạy và xóa đi khi thoát, nên cách này
/// đúng cả khi trình duyệt chuyển cửa sổ sang tiến trình khác.
fn con_cua_so(dl: &Path) -> bool {
    let khoa = if cfg!(windows) { "lockfile" } else { "SingletonLock" };
    !matches!(dl.join("cua_so").join(khoa).symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
}

/// Ngay sau khi cập nhật: cửa sổ cũ còn mở thì cứ 2 giây nó hỏi bản mới một lần rồi tự tải lại.
/// Cửa sổ đang thu nhỏ có thể hỏi thưa hơn, nên khi trình duyệt còn chạy thì chờ lâu hơn.
fn cua_so_cu_con(dl: &Path, a: &App) -> bool {
    for i in 0..130 {
        if a.lan_cuoi.load(Ordering::Relaxed) != 0 {
            return true;
        }
        if i >= 6 && !con_cua_so(dl) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    false
}

/// Mở cửa sổ (trừ khi cửa sổ cũ còn đó sau khi cập nhật) rồi tắt phần mềm khi người dùng đóng cửa sổ.
pub fn mo_va_cho(cong: u16, dl: &Path, a: &App, sau_cap_nhat: bool) {
    let mut theo_doi_duoc = false;
    if !(sau_cap_nhat && cua_so_cu_con(dl, a)) {
        let luc = Instant::now();
        let Some(mut c) = mo(cong, dl) else { return };
        let _ = c.wait();
        // Thoát ngay nghĩa là trình duyệt đã giao cửa sổ cho một tiến trình khác, phải xem thêm tệp khóa.
        theo_doi_duoc = luc.elapsed() >= Duration::from_secs(5);
    }
    for _ in 0..30 {
        if theo_doi_duoc { break }
        theo_doi_duoc = con_cua_so(dl);
        std::thread::sleep(Duration::from_secs(1));
    }
    // Không biết cửa sổ còn hay không (mở bằng trình duyệt thường) thì để phần mềm chạy tiếp.
    if !theo_doi_duoc {
        return;
    }
    loop {
        std::thread::sleep(Duration::from_secs(2));
        if !con_cua_so(dl) && chrono::Utc::now().timestamp() - a.lan_cuoi.load(Ordering::Relaxed) >= 2 {
            break;
        }
    }
    a.tat.notify_one();
}
