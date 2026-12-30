//! Đọc trọn một báo giá và tính tiền. Đây là nơi duy nhất tính tiền, giao diện và tệp Excel đều dùng kết quả này.

use rusqlite::{Connection, Result};
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Clone, Debug)]
pub struct Dong {
    pub id: i64, pub la_nhom: bool, pub mo_ta: String, pub khoa: String, pub ma: String, pub hang: String, pub don_vi: String,
    pub so_luong: f64, pub don_gia: Option<i64>, pub trang_thai: String, pub ly_do: String, pub ghi_chu: String,
}
#[derive(Serialize, Clone, Debug)]
pub struct Tu {
    pub id: i64, pub ten: String, pub ma: String, pub hang: String, pub don_vi: String, pub so_luong: f64, pub he_so: Option<f64>, pub ghi_chu: String,
    pub he_so_dung: f64, pub gia_von: i64, pub don_gia_ban: i64, pub thanh_tien: i64, pub thieu: usize, pub can_kiem: usize, pub dong: Vec<Dong>,
}
#[derive(Serialize, Clone, Debug)]
pub struct BaoGiaDu {
    pub id: i64, pub so: String, pub tieu_de: String, pub ngay: String, pub khach: Value, pub he_so: f64, pub vat: f64, pub lam_tron: i64, pub trang_thai: String, pub ghi_chu: String,
    pub tu: Vec<Tu>, pub tong_von: i64, pub tong: i64, pub tien_vat: i64, pub tong_cong: i64, pub bang_chu: String, pub thieu: usize, pub can_kiem: usize,
}

pub fn doc(c: &Connection, id: i64) -> Result<BaoGiaDu> {
    let mut bg = c.query_row("SELECT id,so,tieu_de,ngay,khach,he_so,vat,trang_thai,ghi_chu,lam_tron FROM bao_gia WHERE id=?", [id], |r| {
        Ok(BaoGiaDu {
            id: r.get(0)?, so: r.get(1)?, tieu_de: r.get(2)?, ngay: r.get(3)?, khach: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or(Value::Null),
            he_so: r.get(5)?, vat: r.get(6)?, trang_thai: r.get(7)?, ghi_chu: r.get(8)?, lam_tron: r.get(9)?,
            tu: vec![], tong_von: 0, tong: 0, tien_vat: 0, tong_cong: 0, bang_chu: String::new(), thieu: 0, can_kiem: 0,
        })
    })?;
    let mut st = c.prepare("SELECT id,ten,ma,hang,don_vi,so_luong,he_so,ghi_chu FROM tu_dien WHERE bao_gia_id=? ORDER BY thu_tu,id")?;
    bg.tu = st.query_map([id], |r| {
        Ok(Tu { id: r.get(0)?, ten: r.get(1)?, ma: r.get(2)?, hang: r.get(3)?, don_vi: r.get(4)?, so_luong: r.get(5)?, he_so: r.get(6)?, ghi_chu: r.get(7)?,
            he_so_dung: 0.0, gia_von: 0, don_gia_ban: 0, thanh_tien: 0, thieu: 0, can_kiem: 0, dong: vec![] })
    })?.collect::<Result<_>>()?;
    let mut st = c.prepare("SELECT id,la_nhom,mo_ta,khoa,ma,hang,don_vi,so_luong,don_gia,trang_thai,ly_do,ghi_chu FROM dong WHERE tu_id=? ORDER BY thu_tu,id")?;
    for t in &mut bg.tu {
        t.dong = st.query_map([t.id], |r| {
            Ok(Dong { id: r.get(0)?, la_nhom: r.get(1)?, mo_ta: r.get(2)?, khoa: r.get(3)?, ma: r.get(4)?, hang: r.get(5)?, don_vi: r.get(6)?, so_luong: r.get(7)?,
                don_gia: r.get(8)?, trang_thai: r.get(9)?, ly_do: r.get(10)?, ghi_chu: r.get(11)? })
        })?.collect::<Result<_>>()?;
        let vt = || t.dong.iter().filter(|d| !d.la_nhom);
        let von: f64 = vt().map(|d| d.don_gia.unwrap_or(0) as f64 * d.so_luong).sum();
        t.thieu = vt().filter(|d| d.don_gia.is_none()).count();
        t.can_kiem = vt().filter(|d| d.don_gia.is_some() && d.trang_thai == "can_kiem").count();
        t.he_so_dung = t.he_so.unwrap_or(bg.he_so);
        t.gia_von = von.round() as i64;
        let lt = bg.lam_tron.max(1) as f64;
        // Cộng một lượng rất nhỏ để tích số thực như 12.500*1,6 không bị làm tròn xuống sai.
        t.don_gia_ban = ((t.gia_von as f64 * t.he_so_dung / lt + 1e-9).round() * lt) as i64;
        t.thanh_tien = (t.don_gia_ban as f64 * t.so_luong).round() as i64;
        bg.tong_von += (t.gia_von as f64 * t.so_luong).round() as i64;
        bg.tong += t.thanh_tien;
        bg.thieu += t.thieu;
        bg.can_kiem += t.can_kiem;
    }
    bg.tien_vat = (bg.tong as f64 * bg.vat / 100.0 + 1e-9).round() as i64;
    bg.tong_cong = bg.tong + bg.tien_vat;
    bg.bang_chu = crate::chu_so::doc_tien(bg.tong_cong);
    Ok(bg)
}
