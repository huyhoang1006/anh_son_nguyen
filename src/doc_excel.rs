//! Đọc tệp Excel: bảng giá, bảng thông số và biểu yêu cầu báo giá.

use crate::khop::bo_dau;
use calamine::{Data, Range, Reader, SheetVisible};
use std::io::Cursor;

pub struct MaHang { pub nhom: String, pub sku: String, pub ma: String, pub gia: f64 }
pub struct ThongSo { pub nhom: String, pub sku: String, pub ma: String, pub icu: Option<f64>, pub quy_cach: String }
pub enum TepGia { BangGia(Vec<MaHang>), ThongSo(Vec<ThongSo>) }

#[derive(Debug, Default, Clone)]
pub struct DongDoc {
    pub la_nhom: bool, pub mo_ta: String, pub ma: String, pub hang: String,
    pub don_vi: String, pub so_luong: f64, pub don_gia: Option<i64>, pub ghi_chu: String,
}
#[derive(Debug, Default)]
pub struct TuDoc { pub ten: String, pub ma: String, pub hang: String, pub don_vi: String, pub so_luong: f64, pub dong: Vec<DongDoc> }
#[derive(Debug, Default)]
pub struct BieuDoc { pub tieu_de: String, pub trang: String, pub tu: Vec<TuDoc> }

fn mo(b: Vec<u8>) -> Result<calamine::Sheets<Cursor<Vec<u8>>>, String> {
    calamine::open_workbook_auto_from_rs(Cursor::new(b)).map_err(|_| "Không đọc được tệp. Hãy chọn tệp Excel (.xlsx hoặc .xls).".to_string())
}

fn chu(d: Option<&Data>) -> String {
    match d {
        Some(Data::Float(f)) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
        Some(Data::Error(_)) | None => String::new(),
        Some(x) => x.to_string().replace("\r\n", "\n").trim().to_string(),
    }
}
fn so(d: Option<&Data>) -> Option<f64> {
    match d? {
        Data::Float(f) => Some(*f),
        Data::Int(i) => Some(*i as f64),
        Data::String(s) => doc_so(s),
        _ => None,
    }
}

/// Đọc số viết dạng chữ, gồm cả kiểu Việt Nam (1.250.000 hoặc 2,5) lẫn kiểu Anh (1,250,000).
pub fn doc_so(s: &str) -> Option<f64> {
    let s: String = s.chars().filter(|c| !c.is_whitespace() && *c != '₫' && *c != 'đ').collect();
    let nghin = |p: char| {
        let ds: Vec<&str> = s.split(p).collect();
        ds.len() > 1 && !ds[0].is_empty() && ds[0] != "0" && ds[0].len() <= 3 && ds[1..].iter().all(|x| x.len() == 3 && x.chars().all(|c| c.is_ascii_digit()))
    };
    if s.contains(',') && s.contains('.') {
        let (n, t) = if s.rfind(',') > s.rfind('.') { ('.', ',') } else { (',', '.') };
        return s.replace(n, "").replace(t, ".").parse().ok();
    }
    for p in ['.', ','] {
        if nghin(p) {
            return s.replace(p, "").parse().ok();
        }
    }
    s.replace(',', ".").parse().ok()
}

fn trang_hien(wb: &calamine::Sheets<Cursor<Vec<u8>>>) -> Vec<(String, bool)> {
    wb.sheets_metadata().iter().map(|s| (s.name.clone(), s.visible == SheetVisible::Visible)).collect()
}

/// Dòng tiêu đề của bảng mã hàng: (vị trí dòng, tên các cột đã bỏ dấu).
fn dong_tieu_de(r: &Range<Data>) -> Option<(usize, Vec<String>)> {
    r.rows().take(20).enumerate().find_map(|(i, d)| {
        let t: Vec<String> = d.iter().map(|x| bo_dau(&chu(Some(x)))).collect();
        (t.iter().any(|x| la_cot_ma(x)) && t.iter().filter(|x| !x.is_empty()).count() >= 2).then_some((i, t))
    })
}
fn cot_sku(t: &[String]) -> Option<usize> {
    t.iter().position(|x| ["sku", "ordering code", "ma dat hang", "order code"].iter().any(|k| x.contains(k)))
}

/// Mã hàng và SKU ở từng dòng của các trang cần xem. Số dòng đếm từ 0 như trong tệp Excel.
pub fn ma_theo_dong(b: Vec<u8>, trang: &[&str]) -> std::collections::HashMap<(String, u32), (String, String)> {
    let mut ra = std::collections::HashMap::new();
    let Ok(mut wb) = mo(b) else { return ra };
    for (ten, _) in trang_hien(&wb).into_iter().filter(|x| trang.contains(&x.0.as_str())) {
        let Ok(r) = wb.worksheet_range(&ten) else { continue };
        let (Some((hd, t)), Some(dau)) = (dong_tieu_de(&r), r.start()) else { continue };
        let (c_ma, c_sku) = (t.iter().position(|x| la_cot_ma(x)).unwrap(), cot_sku(&t));
        for (i, d) in r.rows().enumerate().skip(hd + 1) {
            let ma = chu(d.get(c_ma)).split_whitespace().collect::<Vec<_>>().join(" ");
            if !ma.is_empty() {
                ra.insert((ten.clone(), dau.0 + i as u32), (ma, c_sku.map(|c| chu(d.get(c))).unwrap_or_default()));
            }
        }
    }
    ra
}

/// Nhận dạng tệp giá: có cột giá là bảng giá, không có thì là bảng thông số.
pub fn doc_tep_gia(b: Vec<u8>) -> Result<TepGia, String> {
    let mut wb = mo(b)?;
    let (mut gia, mut ts) = (vec![], vec![]);
    for (ten, hien) in trang_hien(&wb) {
        if !hien { continue }
        let Ok(r) = wb.worksheet_range(&ten) else { continue };
        let Some((hd, tieu)) = dong_tieu_de(&r) else { continue };
        let c_ma = tieu.iter().position(|x| la_cot_ma(x)).unwrap();
        let c_sku = cot_sku(&tieu);
        let c_nhom = tieu.iter().position(|x| ["product line", "nhom", "chung loai", "category"].iter().any(|k| x.contains(k)));
        let c_gia = tieu.iter().rposition(|x| x.contains("pnb") || x.contains("gia") || x.contains("price"));
        let c_icu = tieu.iter().position(|x| x.starts_with("icu"));
        for d in r.rows().skip(hd + 1) {
            let ma = chu(d.get(c_ma)).split_whitespace().collect::<Vec<_>>().join(" ");
            if ma.is_empty() { continue }
            let sku = c_sku.map(|c| chu(d.get(c))).unwrap_or_default();
            if let Some(cg) = c_gia {
                if let Some(g) = so(d.get(cg)).filter(|g| *g > 0.0) {
                    gia.push(MaHang { nhom: c_nhom.map(|c| chu(d.get(c))).unwrap_or_default(), sku, ma, gia: g });
                }
            } else {
                let qc = tieu.iter().enumerate()
                    .filter(|(i, t)| *i != c_ma && Some(*i) != c_sku && Some(*i) != c_nhom && !t.is_empty())
                    .filter_map(|(i, t)| {
                        let v = chu(d.get(i));
                        if v.is_empty() || v == "N/A" { return None }
                        Some(if t == "description" { v } else { format!("{}: {v}", chu(r.rows().nth(hd).unwrap().get(i)).split_whitespace().collect::<Vec<_>>().join(" ")) })
                    }).collect::<Vec<_>>().join("; ");
                ts.push(ThongSo { nhom: c_nhom.map(|c| chu(d.get(c))).unwrap_or_default(), sku, ma, icu: c_icu.and_then(|c| so(d.get(c))), quy_cach: qc });
            }
        }
    }
    if !gia.is_empty() { Ok(TepGia::BangGia(gia)) }
    else if !ts.is_empty() { Ok(TepGia::ThongSo(ts)) }
    else { Err("Không nhận ra bảng giá. Tệp cần có dòng tiêu đề với cột mã hàng (Model Description hoặc Mã hàng) và cột giá (PnB, Giá hoặc Price).".into()) }
}

fn la_cot_ma(x: &str) -> bool {
    ["model description", "english description", "ma hang", "ma san pham", "ma thiet bi", "model"].iter().any(|k| x.starts_with(k))
}

struct Cot { hd: usize, stt: Option<usize>, mo_ta: usize, ma: Option<usize>, hang: Option<usize>, dv: Option<usize>, sl: usize, gia: Option<usize>, ghi_chu: Option<usize> }

fn tim_cot(r: &Range<Data>) -> Option<Cot> {
    r.rows().take(30).enumerate().find_map(|(i, d)| {
        let t: Vec<String> = d.iter().map(|x| bo_dau(&chu(Some(x)))).collect();
        let co = |ds: &[&str]| t.iter().position(|x| ds.iter().any(|k| x.contains(k)));
        let sl = co(&["so luong", "quantity", "qty"]).or_else(|| t.iter().position(|x| ["sl", "s.l", "kl"].contains(&x.as_str())))?;
        let ma = t.iter().position(|x| x.starts_with("ma ") || x == "ma" || x == "model" || x.starts_with("ky hieu"));
        let mo_ta = t.iter().enumerate().position(|(j, x)| Some(j) != ma && ["thiet bi", "mo ta", "dien giai", "noi dung", "ten ", "hang hoa", "description", "quy cach"].iter().any(|k| x.contains(k)))?;
        Some(Cot {
            hd: i, mo_ta, sl, ma,
            stt: t.iter().position(|x| ["stt", "tt", "no", "no."].contains(&x.as_str())),
            hang: co(&["hang san xuat", "nha san xuat", "xuat xu", "hang sx", "brand", "maker"]),
            dv: co(&["don vi", "dvt", "unit"]),
            gia: co(&["don gia", "unit price"]),
            ghi_chu: co(&["ghi chu", "remark"]),
        })
    })
}

/// Các trang tính có dạng biểu vật tư. Mỗi phần tử: (tên trang, đang hiện hay ẩn).
pub fn cac_trang_bieu(b: Vec<u8>) -> Result<Vec<(String, bool)>, String> {
    let mut wb = mo(b)?;
    Ok(trang_hien(&wb).into_iter().filter(|(t, _)| wb.worksheet_range(t).ok().and_then(|r| tim_cot(&r)).is_some()).collect())
}

pub fn doc_bieu(b: Vec<u8>, trang: Option<&str>) -> Result<BieuDoc, String> {
    let mut wb = mo(b)?;
    let ten = match trang {
        Some(t) => t.to_string(),
        None => trang_hien(&wb).into_iter().filter(|x| x.1).map(|x| x.0)
            .find(|t| wb.worksheet_range(t).ok().and_then(|r| tim_cot(&r)).is_some())
            .ok_or("Không tìm thấy bảng vật tư. Bảng cần có dòng tiêu đề với cột tên thiết bị và cột số lượng.")?,
    };
    let r = wb.worksheet_range(&ten).map_err(|_| format!("Không có trang tính {ten}"))?;
    let c = tim_cot(&r).ok_or_else(|| format!("Trang {ten} không có dòng tiêu đề với cột tên thiết bị và cột số lượng"))?;
    let lay = |d: &[Data], i: Option<usize>| i.map(|i| chu(d.get(i))).unwrap_or_default();
    let tieu_de = r.rows().take(c.hd).flat_map(|d| d.iter()).map(|x| chu(Some(x))).find(|x| x.chars().count() > 8).unwrap_or_default();
    let ds: Vec<&[Data]> = r.rows().skip(c.hd + 1).filter(|d| !chu(d.get(c.mo_ta)).is_empty()).collect();

    // Biểu theo tủ: số thứ tự chỉ ghi ở dòng tên tủ. Biểu phẳng: dòng vật tư nào cũng có số thứ tự.
    let vat_tu = ds.iter().filter(|d| so(d.get(c.sl)).is_some()).count();
    let co_stt = ds.iter().filter(|d| so(d.get(c.sl)).is_some() && !lay(d, c.stt).is_empty()).count();
    let phang = co_stt * 2 > vat_tu;

    let mut ra = BieuDoc { tieu_de, trang: ten, tu: vec![] };
    for d in ds {
        let (stt, mo_ta) = (lay(d, c.stt), chu(d.get(c.mo_ta)));
        let don_vi = lay(d, c.dv);
        let sl = so(d.get(c.sl));
        let chuan = bo_dau(&mo_ta);
        if ["tong cong", "tong gia tri", "thue vat", "vat ", "cong truoc thue"].iter().any(|k| chuan.starts_with(k)) || chuan == "tong" { continue }
        let la_tu = if phang {
            bo_dau(&don_vi) == "tu" && !chuan.starts_with("tu bu") || (sl.is_none() && !stt.is_empty() && !stt.starts_with(|x: char| x.is_ascii_digit()))
        } else { !stt.is_empty() };
        if la_tu {
            ra.tu.push(TuDoc { ten: mo_ta, ma: lay(d, c.ma), hang: lay(d, c.hang), don_vi: if don_vi.is_empty() { "Tủ".into() } else { don_vi }, so_luong: sl.unwrap_or(1.0), dong: vec![] });
            continue;
        }
        if ra.tu.is_empty() {
            ra.tu.push(TuDoc { ten: "Danh mục thiết bị".into(), don_vi: "Bộ".into(), so_luong: 1.0, ..Default::default() });
        }
        let la_nhom = sl.is_none() && don_vi.is_empty();
        ra.tu.last_mut().unwrap().dong.push(DongDoc {
            la_nhom, mo_ta, ma: lay(d, c.ma), hang: lay(d, c.hang), don_vi, so_luong: sl.unwrap_or(if la_nhom { 0.0 } else { 1.0 }),
            don_gia: so(c.gia.and_then(|i| d.get(i))).filter(|g| *g > 0.0).map(|g| g.round() as i64),
            ghi_chu: lay(d, c.ghi_chu),
        });
    }
    if ra.tu.iter().all(|t| t.dong.is_empty()) {
        return Err(format!("Trang {} không có dòng vật tư nào", ra.trang));
    }
    Ok(ra)
}

#[cfg(test)]
mod kiem_tra {
    use super::doc_so;
    #[test]
    fn doc_so_kieu_viet_va_anh() {
        assert_eq!(doc_so("1.250.000"), Some(1_250_000.0));
        assert_eq!(doc_so("1,250,000"), Some(1_250_000.0));
        assert_eq!(doc_so("1.250.000,5"), Some(1_250_000.5));
        assert_eq!(doc_so("2,5"), Some(2.5));
        assert_eq!(doc_so("12"), Some(12.0));
        assert_eq!(doc_so("abc"), None);
    }
}
