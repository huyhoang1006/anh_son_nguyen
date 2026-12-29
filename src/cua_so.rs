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

/// Đóng cửa sổ do phần mềm mở (dùng khi cập nhật, vì bản mới sẽ tự mở cửa sổ của nó).
pub fn dong(a: &App) {
    let id = a.cua_so.load(Ordering::Relaxed);
    if cfg!(windows) && id != 0 {
        let _ = Command::new("taskkill").args(["/PID", &id.to_string(), "/T"]).spawn();
    }
}

/// Mở cửa sổ rồi tắt phần mềm khi người dùng đóng cửa sổ.
pub fn mo_va_cho(cong: u16, dl: &Path, a: &App) {
    let luc = Instant::now();
    let Some(mut c) = mo(cong, dl) else { return };
    a.cua_so.store(c.id(), Ordering::Relaxed);
    let _ = c.wait();
    a.cua_so.store(0, Ordering::Relaxed);
    // Trình duyệt thoát ngay nghĩa là nó đã giao cửa sổ cho một tiến trình khác: để phần mềm chạy tiếp.
    if luc.elapsed() < Duration::from_secs(5) {
        return;
    }
    std::thread::sleep(Duration::from_secs(2));
    if chrono::Utc::now().timestamp() - a.lan_cuoi.load(Ordering::Relaxed) >= 2 {
        a.tat.notify_one();
    }
}
