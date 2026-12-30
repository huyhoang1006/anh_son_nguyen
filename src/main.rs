// Bản phát hành trên Windows không hiện cửa sổ dòng lệnh.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod anh_excel;
mod api;
mod cap_nhat;
mod chu_so;
mod csdl;
mod cua_so;
mod doc_excel;
mod khop;
#[cfg(test)]
mod kiem_tra;
mod tep;
mod thong_so;
mod tinh;
mod xuat_excel;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

const CONG: u16 = 47615;

fn thu_muc_du_lieu() -> PathBuf {
    if let Some(p) = std::env::var_os("BAOGIA_DU_LIEU") {
        return p.into();
    }
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir)
        .join("BaoGiaTuDien")
}

fn thu_muc_goc() -> PathBuf {
    let canh_exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("du_lieu_goc")));
    canh_exe.filter(|p| p.is_dir()).unwrap_or_else(|| "du_lieu_goc".into())
}

async fn chay() -> Result<(), String> {
    let dl = thu_muc_du_lieu();
    std::fs::create_dir_all(&dl).map_err(|e| format!("Không tạo được thư mục dữ liệu {}: {e}", dl.display()))?;

    // Đã có một bản đang chạy thì chỉ mở thêm cửa sổ của bản đó.
    let mut nghe = None;
    for cong in CONG..CONG + 20 {
        match tokio::net::TcpListener::bind(("127.0.0.1", cong)).await {
            Ok(l) => { nghe = Some((l, cong)); break }
            Err(_) if cua_so::la_ban_dang_chay(cong) => { cua_so::mo(cong, &dl); return Ok(()) }
            Err(_) => {}
        }
    }
    let (nghe, cong) = nghe.ok_or("Không mở được cổng nội bộ")?;

    let mut c = csdl::mo(&dl.join("du_lieu.db")).map_err(|e| format!("Không mở được cơ sở dữ liệu: {e}"))?;
    if let Err(e) = csdl::nap_lan_dau(&mut c, &thu_muc_goc()).and_then(|_| csdl::nap_dong_chua_gia_lan_dau(&mut c, &thu_muc_goc())).and_then(|_| csdl::hoc_gia_tay_lan_dau(&mut c, &thu_muc_goc())).and_then(|_| csdl::nap_anh_lan_dau(&mut c, &thu_muc_goc(), &dl)) {
        eprintln!("Nạp dữ liệu ban đầu lỗi: {e}");
        let _ = std::fs::write(dl.join("loi.txt"), &e);
    }
    let _ = tep::don(&c, &dl);
    let kho = csdl::tai_kho(&c).map_err(|e| e.to_string())?;
    let app = Arc::new(api::App { db: Mutex::new(c), kho: RwLock::new(Arc::new(kho)), tat: Default::default(), lan_cuoi: Default::default(), dl: dl.clone() });

    if std::env::var_os("BAOGIA_KHONG_MO_CUA_SO").is_none() {
        let (a, dl) = (app.clone(), dl.clone());
        // Bộ cài thêm tham số này khi mở lại phần mềm sau lúc tự cập nhật.
        let sau_cap_nhat = std::env::args().any(|x| x == "--sau-cap-nhat");
        std::thread::spawn(move || cua_so::mo_va_cho(cong, &dl, &a, sau_cap_nhat));
    }
    println!("Đang chạy tại http://127.0.0.1:{cong}");
    let a = app.clone();
    axum::serve(nghe, api::duong_dan(app)).with_graceful_shutdown(async move {
        a.tat.notified().await;
        // Cửa sổ còn giữ kết nối thì cũng không chờ quá lâu.
        tokio::spawn(async { tokio::time::sleep(std::time::Duration::from_secs(2)).await; std::process::exit(0) });
    }).await.map_err(|e| e.to_string())
}

#[tokio::main]
async fn main() {
    if let Err(e) = chay().await {
        eprintln!("{e}");
        let _ = std::fs::write(thu_muc_du_lieu().join("loi.txt"), &e);
        std::process::exit(1);
    }
}
