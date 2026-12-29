//! Tự cập nhật: hỏi GitHub xem có bản mới không, tải bộ cài, đối chiếu mã kiểm tra rồi chạy.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Nơi đăng bản phát hành. Đổi được lúc biên dịch bằng biến môi trường BAOGIA_NOI_PHAT_HANH.
const NOI: &str = match option_env!("BAOGIA_NOI_PHAT_HANH") {
    Some(x) => x,
    None => "https://github.com/huyhoang1006/anh_son_nguyen/releases",
};
pub const BAN_NAY: &str = env!("CARGO_PKG_VERSION");
const TOI_DA: u64 = 200 * 1024 * 1024;

/// Nội dung tệp phien_ban.json do GitHub Actions tạo ra ở mỗi lần phát hành.
#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct BanMoi {
    pub phien_ban: String,
    pub tep: String,
    pub sha256: String,
    #[serde(default)]
    pub ghi_chu: String,
}

fn so_phien_ban(s: &str) -> Option<[u32; 3]> {
    let p: Vec<u32> = s.split('.').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    p.try_into().ok()
}

pub fn moi_hon(a: &str, b: &str) -> bool {
    matches!((so_phien_ban(a), so_phien_ban(b)), (Some(a), Some(b)) if a > b)
}

impl BanMoi {
    /// Chỉ nhận thông tin đúng dạng, để tên tệp và số phiên bản không chen được đường dẫn lạ.
    fn hop_le(&self) -> bool {
        so_phien_ban(&self.phien_ban).is_some()
            && self.tep.ends_with(".exe")
            && self.tep.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
            && self.sha256.len() == 64
            && self.sha256.chars().all(|c| c.is_ascii_hexdigit())
    }
}

fn tai(url: &str, toi_da: u64, cho: u64) -> Result<Vec<u8>, String> {
    let may: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(cho)))
        // Dùng kho chứng chỉ của Windows, để chạy được cả trong mạng công ty có proxy riêng.
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .build()
        .into();
    let mut r = may.get(url).header("User-Agent", "bao_gia_tu_dien").call().map_err(|e| match e {
        ureq::Error::StatusCode(404) => "Chưa có bản phát hành nào trên GitHub".to_string(),
        ureq::Error::StatusCode(m) => format!("Máy chủ GitHub trả về lỗi {m}"),
        _ => "Không kết nối được tới GitHub. Hãy kiểm tra mạng rồi thử lại.".to_string(),
    })?;
    r.body_mut().with_config().limit(toi_da).read_to_vec().map_err(|_| "Tải bị ngắt giữa chừng. Hãy thử lại.".to_string())
}

/// Bản mới nhất nếu mới hơn bản đang chạy.
pub fn kiem_tra() -> Result<Option<BanMoi>, String> {
    let b = tai(&format!("{NOI}/latest/download/phien_ban.json"), 64 * 1024, 15)?;
    let m: BanMoi = serde_json::from_slice(&b).ok().filter(BanMoi::hop_le).ok_or("Thông tin bản phát hành không đúng dạng")?;
    Ok(moi_hon(&m.phien_ban, BAN_NAY).then_some(m))
}

/// Tải bộ cài và đối chiếu mã kiểm tra. Sai mã thì không lưu tệp.
pub fn tai_bo_cai(m: &BanMoi, dl: &Path) -> Result<PathBuf, String> {
    let b = tai(&format!("{NOI}/download/v{}/{}", m.phien_ban, m.tep), TOI_DA, 900)?;
    let ma: String = Sha256::digest(&b).iter().map(|x| format!("{x:02x}")).collect();
    if !ma.eq_ignore_ascii_case(&m.sha256) {
        return Err("Tệp tải về không khớp mã kiểm tra nên đã bị bỏ. Hãy thử lại.".into());
    }
    let tm = dl.join("cap_nhat");
    let _ = std::fs::remove_dir_all(&tm);
    std::fs::create_dir_all(&tm).map_err(|e| format!("Không tạo được thư mục tạm: {e}"))?;
    let p = tm.join(&m.tep);
    std::fs::write(&p, b).map_err(|e| format!("Không lưu được bộ cài: {e}"))?;
    Ok(p)
}

/// Chạy bộ cài ở chế độ im lặng. Bộ cài tự tắt phần mềm, ghi đè rồi mở lại.
pub fn chay_bo_cai(p: &Path) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Chỉ tự cập nhật được trên Windows".into());
    }
    std::process::Command::new(p).args(["/S", "/CAPNHAT"]).spawn().map(|_| ()).map_err(|e| format!("Không chạy được bộ cài: {e}"))
}

#[cfg(test)]
mod kiem_tra_nho {
    use super::*;
    #[test]
    fn so_sanh_phien_ban() {
        assert!(moi_hon("1.10.0", "1.9.9"));
        assert!(moi_hon("2.0.0", "1.99.99"));
        assert!(!moi_hon("1.1.0", "1.1.0"));
        assert!(!moi_hon("1.0.9", "1.1.0"));
        assert!(!moi_hon("abc", "1.0.0"));
    }
    #[test]
    fn chan_ten_tep_la() {
        let m = |tep: &str| BanMoi { phien_ban: "1.2.3".into(), tep: tep.into(), sha256: "a".repeat(64), ghi_chu: String::new() };
        assert!(m("Cai_dat_1.2.3.exe").hop_le());
        assert!(!m("../../x.exe").hop_le());
        assert!(!m("a\\b.exe").hop_le());
        assert!(!m("a.bat").hop_le());
    }
}
