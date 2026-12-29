//! Tệp đính kèm của từng mã hàng. Nội dung nằm trong thư mục tep_dinh_kem, đặt tên theo mã băm
//! nên một tệp gắn cho nhiều mã chỉ lưu một lần. Cơ sở dữ liệu chỉ giữ tên và liên kết.

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const TOI_DA_MOT_TEP: usize = 50 * 1024 * 1024;

pub fn thu_muc(dl: &Path) -> PathBuf {
    dl.join("tep_dinh_kem")
}

/// Kiểu nội dung nhận theo vài byte đầu, không tin vào đuôi tệp.
/// Chỉ những kiểu ở đây mới được mở thẳng trong cửa sổ; còn lại luôn tải về.
pub fn kieu(b: &[u8]) -> Option<&'static str> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'B', b'M', ..] if b.len() > 54 => Some("image/bmp"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        [b'%', b'P', b'D', b'F', ..] => Some("application/pdf"),
        _ => None,
    }
}

/// Bỏ đường dẫn và ký tự lạ, giữ dấu tiếng Việt.
pub fn ten_sach(t: &str) -> String {
    let t = t.rsplit(['/', '\\']).next().unwrap_or("");
    let t: String = t.chars().filter(|c| !c.is_control()).map(|c| if "<>:\"|?*".contains(c) { '-' } else { c }).collect();
    let t = t.trim().trim_matches('.').trim();
    if t.is_empty() { "tep".into() } else { t.chars().take(150).collect() }
}

/// Lưu một tệp cho một mã. Mã đã có đúng nội dung này thì bỏ qua và trả về false.
pub fn luu(c: &Connection, dl: &Path, vat_tu: i64, ten: &str, b: &[u8]) -> Result<bool, String> {
    let bam: String = Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect();
    let co: Option<i64> = c.query_row("SELECT id FROM tep WHERE vat_tu_id=? AND bam=?", params![vat_tu, bam], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
    if co.is_some() {
        return Ok(false);
    }
    let tm = thu_muc(dl);
    std::fs::create_dir_all(&tm).map_err(|e| format!("Không tạo được thư mục đính kèm: {e}"))?;
    let p = tm.join(&bam);
    if std::fs::metadata(&p).map(|m| m.len()).ok() != Some(b.len() as u64) {
        // Ghi ra tệp tạm rồi đổi tên, để mất điện giữa chừng không để lại tệp dở dang.
        let tam = tm.join(format!("{bam}.tam"));
        std::fs::write(&tam, b).and_then(|_| std::fs::rename(&tam, &p)).map_err(|e| format!("Không lưu được tệp: {e}"))?;
    }
    c.execute("INSERT INTO tep(vat_tu_id,ten,kieu,kich_thuoc,bam) VALUES(?,?,?,?,?)", params![vat_tu, ten_sach(ten), kieu(b).unwrap_or(""), b.len() as i64, bam]).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Danh sách tệp của các mã, theo thứ tự gắn vào.
pub fn cua(c: &Connection, ids: &[i64]) -> rusqlite::Result<HashMap<i64, Vec<Value>>> {
    let mut ra: HashMap<i64, Vec<Value>> = HashMap::new();
    let mut st = c.prepare_cached("SELECT id,ten,kieu,kich_thuoc,bam FROM tep WHERE vat_tu_id=? ORDER BY id")?;
    for &v in ids {
        let ds: Vec<Value> = st.query_map([v], |r| {
            let (k, bam): (String, String) = (r.get(2)?, r.get(4)?);
            // Mã băm trong địa chỉ để trình duyệt nhớ ảnh mà không bao giờ hiện nhầm ảnh cũ.
            Ok(json!({"id": r.get::<_, i64>(0)?, "ten": r.get::<_, String>(1)?, "anh": k.starts_with("image/"), "pdf": k == "application/pdf", "kich_thuoc": r.get::<_, i64>(3)?, "v": &bam[..12]}))
        })?.collect::<Result<_, _>>()?;
        if !ds.is_empty() { ra.insert(v, ds); }
    }
    Ok(ra)
}

/// Xóa khỏi ổ đĩa những tệp không còn mã nào dùng.
pub fn don(c: &Connection, dl: &Path) -> rusqlite::Result<()> {
    let dung: HashSet<String> = c.prepare("SELECT DISTINCT bam FROM tep")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for f in std::fs::read_dir(thu_muc(dl)).into_iter().flatten().flatten() {
        if !dung.contains(f.file_name().to_string_lossy().as_ref()) {
            let _ = std::fs::remove_file(f.path());
        }
    }
    Ok(())
}

/// Gắn ảnh lấy từ tệp Excel vào mã tương ứng. Trả về số ảnh gắn được.
pub fn gan_anh(c: &mut Connection, dl: &Path, ds: &[crate::anh_excel::AnhMa], ghi: bool) -> Result<usize, String> {
    let e = |e: rusqlite::Error| e.to_string();
    let tx = c.transaction().map_err(e)?;
    let mut n = 0;
    for a in ds {
        let mut ids: Vec<i64> = tx.prepare_cached("SELECT id FROM vat_tu WHERE ma=?").map_err(e)?.query_map([&a.ma], |r| r.get(0)).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;
        if ids.is_empty() && !a.sku.is_empty() {
            ids = tx.prepare_cached("SELECT id FROM vat_tu WHERE sku=?").map_err(e)?.query_map([&a.sku], |r| r.get(0)).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;
        }
        for id in ids {
            if ghi {
                let duoi = match kieu(&a.du_lieu) { Some("image/png") => "png", Some("image/gif") => "gif", _ => "jpg" };
                n += usize::from(luu(&tx, dl, id, &format!("{}.{duoi}", a.ma.replace(['/', '\\'], "-")), &a.du_lieu)?);
            } else {
                n += 1;
            }
        }
    }
    if ghi { tx.commit().map_err(e)? }
    Ok(n)
}

#[cfg(test)]
mod kiem_tra {
    use super::*;
    #[test]
    fn ten_va_kieu() {
        assert_eq!(ten_sach("..\\..\\Bản vẽ: tủ.pdf"), "Bản vẽ- tủ.pdf");
        assert_eq!(ten_sach("/etc/passwd"), "passwd");
        assert_eq!(ten_sach(".."), "tep");
        assert_eq!(kieu(b"<html><script>"), None);
        assert_eq!(kieu(b"%PDF-1.7"), Some("application/pdf"));
    }
}
