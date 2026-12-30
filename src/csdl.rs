//! Cơ sở dữ liệu SQLite và nạp dữ liệu ban đầu.

use crate::doc_excel;
use crate::khop::{self, GhiNho, Kho, SanPham};
use rusqlite::{params, Connection, OptionalExtension, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

const BANG: &str = "
CREATE TABLE IF NOT EXISTS vat_tu(
  id INTEGER PRIMARY KEY, nhom TEXT NOT NULL DEFAULT '', sku TEXT NOT NULL DEFAULT '', ma TEXT NOT NULL,
  hang TEXT NOT NULL DEFAULT '', don_vi TEXT NOT NULL DEFAULT 'cái', gia INTEGER NOT NULL DEFAULT 0,
  quy_cach TEXT NOT NULL DEFAULT '', icu REAL, cap_nhat TEXT NOT NULL DEFAULT (datetime('now','localtime')),
  UNIQUE(hang, ma));
CREATE TABLE IF NOT EXISTS thong_so_ho(tien_to TEXT PRIMARY KEY, icu REAL NOT NULL);
CREATE TABLE IF NOT EXISTS ghi_nho(
  id INTEGER PRIMARY KEY, khoa TEXT NOT NULL UNIQUE, mo_ta TEXT NOT NULL, ma TEXT NOT NULL DEFAULT '',
  hang TEXT NOT NULL DEFAULT '', gia INTEGER);
CREATE TABLE IF NOT EXISTS khach_hang(
  id INTEGER PRIMARY KEY, ten TEXT NOT NULL, dai_dien TEXT NOT NULL DEFAULT '', dia_chi TEXT NOT NULL DEFAULT '',
  email TEXT NOT NULL DEFAULT '', sdt TEXT NOT NULL DEFAULT '', mst TEXT NOT NULL DEFAULT '', ghi_chu TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS bao_gia(
  id INTEGER PRIMARY KEY, so TEXT NOT NULL, tieu_de TEXT NOT NULL DEFAULT '', ngay TEXT NOT NULL,
  khach TEXT NOT NULL DEFAULT '{}', he_so REAL NOT NULL DEFAULT 1.6, vat REAL NOT NULL DEFAULT 8, lam_tron INTEGER NOT NULL DEFAULT 1000,
  trang_thai TEXT NOT NULL DEFAULT 'nhap', ghi_chu TEXT NOT NULL DEFAULT '',
  tao_luc TEXT NOT NULL DEFAULT (datetime('now','localtime')), sua_luc TEXT NOT NULL DEFAULT (datetime('now','localtime')));
CREATE TABLE IF NOT EXISTS tu_dien(
  id INTEGER PRIMARY KEY, bao_gia_id INTEGER NOT NULL REFERENCES bao_gia(id) ON DELETE CASCADE,
  thu_tu INTEGER NOT NULL, ten TEXT NOT NULL, ma TEXT NOT NULL DEFAULT '', hang TEXT NOT NULL DEFAULT '',
  don_vi TEXT NOT NULL DEFAULT 'Tủ', so_luong REAL NOT NULL DEFAULT 1, he_so REAL, ghi_chu TEXT NOT NULL DEFAULT '');
CREATE INDEX IF NOT EXISTS i_vt_ma ON vat_tu(ma);
CREATE INDEX IF NOT EXISTS i_vt_sku ON vat_tu(sku);
CREATE INDEX IF NOT EXISTS i_tu ON tu_dien(bao_gia_id, thu_tu);
CREATE TABLE IF NOT EXISTS dong(
  id INTEGER PRIMARY KEY, tu_id INTEGER NOT NULL REFERENCES tu_dien(id) ON DELETE CASCADE,
  thu_tu INTEGER NOT NULL, la_nhom INTEGER NOT NULL DEFAULT 0, mo_ta TEXT NOT NULL, khoa TEXT NOT NULL,
  ma TEXT NOT NULL DEFAULT '', hang TEXT NOT NULL DEFAULT '', don_vi TEXT NOT NULL DEFAULT '',
  so_luong REAL NOT NULL DEFAULT 0, don_gia INTEGER, trang_thai TEXT NOT NULL DEFAULT 'chua',
  ly_do TEXT NOT NULL DEFAULT '', ghi_chu TEXT NOT NULL DEFAULT '');
CREATE INDEX IF NOT EXISTS i_dong ON dong(tu_id, thu_tu);
CREATE TABLE IF NOT EXISTS tep(
  id INTEGER PRIMARY KEY, vat_tu_id INTEGER NOT NULL REFERENCES vat_tu(id) ON DELETE CASCADE,
  ten TEXT NOT NULL, kieu TEXT NOT NULL DEFAULT '', kich_thuoc INTEGER NOT NULL, bam TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS i_tep ON tep(vat_tu_id);
CREATE TABLE IF NOT EXISTS cai_dat(khoa TEXT PRIMARY KEY, gia_tri TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS hinh(ten TEXT PRIMARY KEY, du_lieu BLOB NOT NULL);
";

/// Cài đặt mặc định; thông tin riêng của công ty nằm trong du_lieu_goc/cai_dat.json, không nằm trong mã nguồn.
pub fn cai_dat_goc() -> Value {
    json!({
        "cong_ty": "", "mst": "", "dai_dien": "", "chuc_vu": "", "email": "", "sdt": "", "loi_chao": "",
        "tien_to_so": "BG-", "he_so": 1.6, "vat": 8, "lam_tron": 1000, "khung_mccb": 125, "chen_dau": false,
        "dieu_khoan": [], "luu_y": []
    })
}

pub fn mo(duong_dan: &Path) -> Result<Connection> {
    let c = Connection::open(duong_dan)?;
    c.execute_batch("PRAGMA journal_mode=TRUNCATE; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
    c.execute_batch(BANG)?;
    // Bản cũ để mức làm tròn chung cho mọi báo giá, đổi cài đặt là báo giá đã gửi khách cũng đổi tiền theo.
    if c.query_row("SELECT count(*) FROM pragma_table_info('bao_gia') WHERE name='lam_tron'", [], |r| r.get::<_, i64>(0))? == 0 {
        c.execute_batch("ALTER TABLE bao_gia ADD COLUMN lam_tron INTEGER NOT NULL DEFAULT 1000")?;
        c.execute("UPDATE bao_gia SET lam_tron=?", [doc_cai_dat(&c)?["lam_tron"].as_i64().unwrap_or(1000)])?;
    }
    Ok(c)
}

pub fn doc_cai_dat(c: &Connection) -> Result<Value> {
    let mut v = cai_dat_goc();
    let mut st = c.prepare("SELECT khoa, gia_tri FROM cai_dat")?;
    for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (k, g) = r?;
        if v.get(&k).is_some() {
            if let Ok(x) = serde_json::from_str(&g) {
                v[k] = x;
            }
        }
    }
    Ok(v)
}

pub fn ghi_cai_dat(c: &Connection, moi: &Value) -> Result<()> {
    let goc = cai_dat_goc();
    if let Some(m) = moi.as_object() {
        for (k, v) in m.iter().filter(|(k, _)| goc.get(k.as_str()).is_some()) {
            c.execute("INSERT INTO cai_dat VALUES(?,?) ON CONFLICT(khoa) DO UPDATE SET gia_tri=excluded.gia_tri", params![k, v.to_string()])?;
        }
    }
    Ok(())
}

pub fn tai_kho(c: &Connection) -> Result<Kho> {
    let mut icu_ho = HashMap::new();
    for r in c.prepare("SELECT tien_to, icu FROM thong_so_ho")?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)))? {
        let (k, v) = r?;
        icu_ho.insert(k, v);
    }
    let sp = c.prepare("SELECT id,nhom,sku,ma,hang,don_vi,gia,quy_cach,icu FROM vat_tu ORDER BY id")?
        .query_map([], |r| {
            let ma: String = r.get(3)?;
            let (nhom, sku, hang, qc): (String, String, String, String) = (r.get(1)?, r.get(2)?, r.get(4)?, r.get(7)?);
            Ok(SanPham {
                id: r.get(0)?, don_vi: r.get(5)?, gia: r.get(6)?,
                t: khop::phan_tich_ma(&ma, &qc, r.get(8)?, &icu_ho),
                tim: khop::bo_dau(&format!("{ma} {sku} {nhom} {hang} {qc}")),
                nhom, sku, ma, hang, quy_cach: qc, ts: vec![], dong_sp: String::new(), trang: String::new(),
            })
        })?.collect::<Result<Vec<_>>>()?;
    let mut nho = HashMap::new();
    for r in c.prepare("SELECT khoa,ma,hang,gia FROM ghi_nho")?.query_map([], |r| Ok((r.get::<_, String>(0)?, GhiNho { ma: r.get(1)?, hang: r.get(2)?, gia: r.get(3)? })))? {
        let (k, v) = r?;
        nho.insert(k, v);
    }
    let khung = doc_cai_dat(c)?["khung_mccb"].as_f64().unwrap_or(125.0);
    Ok(Kho::tao(sp, nho, khung))
}

#[derive(serde::Serialize, Default)]
pub struct ThongKeNhap {
    pub loai: String,
    pub tong: usize,
    pub them: usize,
    pub doi_gia: usize,
    pub khong_doi: usize,
    pub vang_mat: usize,
    pub da_xoa: usize,
    pub vi_du: Vec<Value>,
    /// Số ảnh gắn được vào mã hàng, và số ảnh không xác định được thuộc mã nào.
    pub anh: usize,
    pub anh_bo: usize,
}

/// Nhập bảng giá: thêm mã mới, cập nhật giá mã cũ. `ghi` = false thì chỉ tính thử, không lưu.
pub fn nhap_bang_gia(c: &mut Connection, ds: &[doc_excel::MaHang], hang: &str, he_so: f64, xoa_thieu: bool, ghi: bool) -> Result<ThongKeNhap> {
    let mut tk = ThongKeNhap { loai: "bang_gia".into(), ..Default::default() };
    let mut cu: HashMap<String, (i64, i64)> = HashMap::new();
    for r in c.prepare("SELECT ma,id,gia FROM vat_tu WHERE hang=?")?.query_map([hang], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?))))? {
        let (k, v) = r?;
        cu.insert(k, v);
    }
    let tx = c.transaction()?;
    let mut da_gap = std::collections::HashSet::new();
    for m in ds {
        if !da_gap.insert(m.ma.clone()) {
            continue;
        }
        tk.tong += 1;
        let gia = (m.gia * he_so).round() as i64;
        match cu.get(&m.ma) {
            Some(&(id, g)) => {
                if g == gia { tk.khong_doi += 1 } else {
                    tk.doi_gia += 1;
                    if tk.vi_du.len() < 200 {
                        tk.vi_du.push(json!({"ma": m.ma, "cu": g, "moi": gia}));
                    }
                }
                tx.execute("UPDATE vat_tu SET nhom=?, sku=?, gia=?, cap_nhat=datetime('now','localtime') WHERE id=?", params![m.nhom, m.sku, gia, id])?;
            }
            None => {
                tk.them += 1;
                tx.execute("INSERT INTO vat_tu(nhom,sku,ma,hang,gia) VALUES(?,?,?,?,?)", params![m.nhom, m.sku, m.ma, hang, gia])?;
            }
        }
    }
    // Mã chưa có giá vốn không nằm trong bảng giá nào nên không tính là vắng mặt.
    for (ma, (id, _)) in cu.iter().filter(|(k, v)| v.1 > 0 && !da_gap.contains(*k)) {
        let _ = ma;
        tk.vang_mat += 1;
        if xoa_thieu {
            tx.execute("DELETE FROM vat_tu WHERE id=?", [id])?;
            tk.da_xoa += 1;
        }
    }
    if ghi { tx.commit()? } else { tx.rollback()? }
    Ok(tk)
}

/// Thêm các dòng sản phẩm mà bảng giá hoàn toàn không có (ví dụ ACB đời NA8) với giá 0, tức là chưa có giá.
/// Dòng đã có trong bảng giá thì không thêm mã lẻ, vì phần lớn chỉ là cách viết khác của mã đã có.
pub fn them_dong_chua_gia(c: &Connection, ds: &[doc_excel::ThongSo], hang: &str) -> Result<usize> {
    let co: std::collections::HashSet<String> = c.prepare("SELECT ma,nhom FROM vat_tu WHERE gia>0")?
        .query_map([], |r| Ok(crate::thong_so::dong_san_pham(&r.get::<_, String>(0)?, &r.get::<_, String>(1)?)))?.collect::<Result<_>>()?;
    let mut n = 0;
    // Bảng giá còn trống thì chưa biết dòng nào thiếu.
    if co.is_empty() { return Ok(0) }
    let sku: std::collections::HashSet<String> = c.prepare("SELECT DISTINCT sku FROM vat_tu WHERE sku<>'' AND gia>0")?.query_map([], |r| r.get(0))?.collect::<Result<_>>()?;
    for t in ds.iter().filter(|t| !t.nhom.is_empty() && !sku.contains(&t.sku) && !co.contains(&crate::thong_so::dong_san_pham(&t.ma, &t.nhom))) {
        n += c.execute("INSERT OR IGNORE INTO vat_tu(nhom,sku,ma,hang,gia,quy_cach,icu) VALUES(?,?,?,?,0,?,?)", params![t.nhom, t.sku, t.ma, hang, t.quy_cach, t.icu])?;
    }
    Ok(n)
}

/// Nhập bảng thông số kỹ thuật (không có giá): bổ sung quy cách và khả năng cắt cho mã đã có.
pub fn nhap_thong_so(c: &mut Connection, ds: &[doc_excel::ThongSo], hang: &str, ghi: bool) -> Result<ThongKeNhap> {
    let mut tk = ThongKeNhap { loai: "thong_so".into(), tong: ds.len(), ..Default::default() };
    let mut ho: HashMap<String, f64> = HashMap::new();
    let tx = c.transaction()?;
    tk.them = them_dong_chua_gia(&tx, ds, hang)?;
    {
        // Khớp theo mã trước; chỉ dùng SKU khi không có mã, vì bảng thông số có chỗ ghi trùng SKU.
        let mut st = tx.prepare("UPDATE vat_tu SET quy_cach=?1, icu=COALESCE(?2,icu) WHERE ma=?3")?;
        let mut st2 = tx.prepare("UPDATE vat_tu SET quy_cach=?1, icu=COALESCE(?2,icu) WHERE sku<>'' AND sku=?3 AND quy_cach=''")?;
        for t in ds {
            if st.execute(params![t.quy_cach, t.icu, t.ma])? > 0 || st2.execute(params![t.quy_cach, t.icu, t.sku])? > 0 { tk.doi_gia += 1 } else { tk.vang_mat += 1 }
            if let Some(i) = t.icu {
                // Cùng một họ mà ghi nhiều mức thì lấy mức thấp nhất cho an toàn.
                ho.entry(khop::tien_to(&t.ma)).and_modify(|x| *x = x.min(i)).or_insert(i);
            }
        }
        for (k, v) in ho {
            tx.execute("INSERT INTO thong_so_ho VALUES(?,?) ON CONFLICT(tien_to) DO UPDATE SET icu=excluded.icu", params![k, v])?;
        }
    }
    if ghi { tx.commit()? } else { tx.rollback()? }
    Ok(tk)
}

pub fn luu_ghi_nho(c: &Connection, mo_ta: &str, ma: &str, hang: &str, gia: Option<i64>) -> Result<()> {
    c.execute(
        "INSERT INTO ghi_nho(khoa,mo_ta,ma,hang,gia) VALUES(?,?,?,?,?) ON CONFLICT(khoa) DO UPDATE SET mo_ta=excluded.mo_ta, ma=excluded.ma, hang=excluded.hang, gia=excluded.gia",
        params![khop::khoa(mo_ta), mo_ta.trim(), ma.trim(), hang.trim(), gia],
    )?;
    Ok(())
}

/// Lấy ảnh thiết bị có sẵn trong bảng thông số. Chạy một lần, kể cả với máy đã dùng từ bản cũ.
pub fn nap_anh_lan_dau(c: &mut Connection, goc: &Path, dl: &Path) -> std::result::Result<(), String> {
    let da: Option<String> = c.query_row("SELECT gia_tri FROM cai_dat WHERE khoa='_da_nap_anh'", [], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
    let (None, Ok(b)) = (da, std::fs::read(goc.join("thong_so.xlsx"))) else { return Ok(()) };
    crate::tep::gan_anh(c, dl, &crate::anh_excel::doc(&b).0, true)?;
    c.execute("INSERT OR REPLACE INTO cai_dat VALUES('_da_nap_anh','1')", []).map_err(|e| e.to_string())?;
    Ok(())
}

/// Máy đã dùng từ bản cũ: bổ sung một lần các dòng sản phẩm chưa có giá.
pub fn nap_dong_chua_gia_lan_dau(c: &mut Connection, goc: &Path) -> std::result::Result<(), String> {
    let e = |e: rusqlite::Error| e.to_string();
    let da: Option<String> = c.query_row("SELECT gia_tri FROM cai_dat WHERE khoa='_da_nap_chua_gia'", [], |r| r.get(0)).optional().map_err(e)?;
    let (None, Ok(b)) = (da, std::fs::read(goc.join("thong_so.xlsx"))) else { return Ok(()) };
    if let doc_excel::TepGia::ThongSo(ds) = doc_excel::doc_tep_gia(b)? {
        // Dùng đúng tên hãng đang có, để khi nhập giá mới thì giá điền vào chính các mã này.
        let hang: Option<String> = c.query_row("SELECT hang FROM vat_tu GROUP BY hang ORDER BY count(*) DESC LIMIT 1", [], |r| r.get(0)).optional().map_err(e)?;
        let tx = c.transaction().map_err(e)?;
        them_dong_chua_gia(&tx, &ds, &hang.unwrap_or_default()).map_err(e)?;
        tx.commit().map_err(e)?;
    }
    c.execute("INSERT OR REPLACE INTO cai_dat VALUES('_da_nap_chua_gia','1')", []).map_err(e)?;
    Ok(())
}

/// Đưa vào Ghi nhớ các món có giá nhập tay trong báo giá cũ mà mã không có trong bảng giá (vỏ tủ, biến dòng Gelex...).
/// Trang chính ghi đúng mô tả; các trang phương án khác (ví dụ Mitsubishi) trùng mô tả với trang chính nên thêm
/// tên hãng vào sau, để "MCCB 3P 400A 36kA" vẫn ra hàng Chint. Không đè lên ghi nhớ người dùng đã có.
/// Món chưa có giá ở đâu cả (vỏ tủ các cỡ, thanh cái, nhân công...) cũng được liệt kê, để trống giá cho người dùng điền.
pub fn hoc_gia_tay_lan_dau(c: &mut Connection, goc: &Path) -> std::result::Result<(), String> {
    let e = |e: rusqlite::Error| e.to_string();
    let da: Option<String> = c.query_row("SELECT gia_tri FROM cai_dat WHERE khoa='_da_hoc_gia_tay'", [], |r| r.get(0)).optional().map_err(e)?;
    // "1": máy đã học các món có giá ở bản 1.7.2, chỉ còn thiếu các món chưa có giá.
    if da.as_deref() == Some("2") { return Ok(()) }
    let (Ok(b), Ok(cd)) = (std::fs::read(goc.join("bao_gia_mau.xlsx")), std::fs::read(goc.join("cai_dat.json"))) else { return Ok(()) };
    let cd: Value = serde_json::from_slice(&cd).unwrap_or(json!({}));
    let Some(chinh) = cd["hoc_tu_trang"].as_str() else { return Ok(()) };
    let kho = tai_kho(c).map_err(e)?;
    let mut trang = vec![chinh.to_string()];
    trang.extend(doc_excel::cac_trang_bieu(b.clone())?.into_iter().map(|t| t.0).filter(|t| t != chinh));
    let tx = c.transaction().map_err(e)?;
    let mut da_hoc: Vec<(String, String, Option<i64>)> = vec![];
    for t in trang.iter().filter(|_| da.is_none()) {
        let Ok(bieu) = doc_excel::doc_bieu(b.clone(), Some(t)) else { continue };
        for d in bieu.tu.iter().flat_map(|t| &t.dong).filter(|d| !d.la_nhom && d.don_gia.is_some_and(|g| g > 0)) {
            let mon = (khop::khoa(&d.mo_ta), khop::chuan_ma(&d.ma), d.don_gia);
            if kho.gia_theo_ma(&d.ma).is_some() || da_hoc.contains(&mon) { continue }
            let mo_ta = if t == chinh { d.mo_ta.clone() } else {
                format!("{} {}", d.mo_ta.split_whitespace().collect::<Vec<_>>().join(" "), d.hang.split('/').next().unwrap_or("").trim())
            };
            da_hoc.push(mon);
            tx.execute("INSERT OR IGNORE INTO ghi_nho(khoa,mo_ta,ma,hang,gia) VALUES(?,?,?,?,?)", params![khop::khoa(&mo_ta), mo_ta.trim(), d.ma.trim(), d.hang.trim(), d.don_gia]).map_err(e)?;
        }
    }
    for t in &trang {
        let Ok(bieu) = doc_excel::doc_bieu(b.clone(), Some(t)) else { continue };
        for d in bieu.tu.iter().flat_map(|t| &t.dong).filter(|d| !d.la_nhom && d.don_gia.is_none_or(|g| g <= 0)) {
            if kho.gia_theo_ma(&d.ma).is_some() || kho.tu_dien(&d.mo_ta, "", None).don_gia.is_some() { continue }
            tx.execute("INSERT OR IGNORE INTO ghi_nho(khoa,mo_ta,ma,hang,gia) VALUES(?,?,?,?,NULL)", params![khop::khoa(&d.mo_ta), d.mo_ta.trim(), d.ma.trim(), d.hang.trim()]).map_err(e)?;
        }
    }
    tx.execute("INSERT OR REPLACE INTO cai_dat VALUES('_da_hoc_gia_tay','2')", []).map_err(e)?;
    tx.commit().map_err(e)
}

/// Lần chạy đầu: nạp dữ liệu trong thư mục du_lieu_goc đặt cạnh tệp chạy.
pub fn nap_lan_dau(c: &mut Connection, goc: &Path) -> std::result::Result<(), String> {
    let da: Option<String> = c.query_row("SELECT gia_tri FROM cai_dat WHERE khoa='_da_nap'", [], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
    if da.is_some() || !goc.is_dir() {
        return Ok(());
    }
    let e = |e: rusqlite::Error| e.to_string();
    let doc = |t: &str| std::fs::read(goc.join(t)).ok();
    let cd: Value = doc("cai_dat.json").and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
    ghi_cai_dat(c, &cd).map_err(e)?;
    if let Some(b) = doc("bang_gia.xlsx") {
        if let doc_excel::TepGia::BangGia(ds) = doc_excel::doc_tep_gia(b)? {
            nhap_bang_gia(c, &ds, cd["hang_bang_gia"].as_str().unwrap_or("Chint"), 1.0, false, true).map_err(e)?;
        }
    }
    if let Some(b) = doc("thong_so.xlsx") {
        if let doc_excel::TepGia::ThongSo(ds) = doc_excel::doc_tep_gia(b)? {
            nhap_thong_so(c, &ds, cd["hang_bang_gia"].as_str().unwrap_or("Chint"), true).map_err(e)?;
        }
    }
    for t in ["qr", "dau_ky", "dau_trang"] {
        if let Some(b) = doc(&format!("{t}.png")) {
            c.execute("INSERT OR REPLACE INTO hinh VALUES(?,?)", params![t, b]).map_err(e)?;
        }
    }
    c.execute("INSERT OR REPLACE INTO cai_dat VALUES('_da_nap','1'),('_da_nap_chua_gia','1')", []).map_err(e)?;
    Ok(())
}
