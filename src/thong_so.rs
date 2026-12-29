//! Tách thông số kỹ thuật thành từng cột (Pole, Current, Icu...) để hiện như bảng Excel của hãng.
//!
//! Thông số lấy theo thứ tự: dòng của chính mã đó trong tệp thông số, rồi đọc từ tên mã,
//! rồi lấy theo họ sản phẩm nếu mọi mã cùng họ đều ghi một giá trị.

use crate::khop::{tien_to, Loai, SanPham};
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

pub const CUC: &str = "Pole";
pub const DONG: &str = "Current (A)";
pub const ICU: &str = "Icu (kA)";
pub const ICS: &str = "Ics (kA)";
pub const MO_TA: &str = "Mô tả";
/// Các cột dùng chung khi xem mọi nhóm cùng lúc.
pub const COT_CHUNG: [&str; 4] = [CUC, DONG, ICU, ICS];

const THU_TU: [&str; 40] = [
    CUC, DONG, ICU, ICS, "Type", "Operation", "Release", "Curve", "I∆n (mA)", "Ue", "Class", "Uc (V)", "Imax (8/20us) (kA)",
    "Iimp (10/350us) (kA)", "Short circuit current Isc (8/20us)(KA)", "Setting Current (A)", "Contactor Apply", "Control Voltage",
    "Main Contact", "Auxiliary Contact", "Conventional thermal current (Ith)", "Controlled Capacitor capacity(kvar)", "Type Measurement",
    "Measurement Range", "Accuracy Class", "Feature", "Phase", "Voltage", "Input Voltage (VAC)", "Power", "Power (KW)", "Power light load (KW)",
    "Load Type", "Bypass Contactor (A)", "Shape", "Install Type", "Way", "Row", "Material", "Size (mm)",
];

pub fn thu_tu(c: &str) -> usize {
    THU_TU.iter().position(|x| *x == c).unwrap_or(match c { MO_TA => 99, "Remark" | "Optional" => 90, _ => 50 })
}

pub type Bo = Vec<(String, String)>;

fn dat(b: &mut Bo, k: &str, v: impl Into<String>, de: bool) {
    let v = v.into();
    match b.iter_mut().find(|x| x.0 == k) {
        Some(x) if de => x.1 = v,
        Some(_) => {}
        None => b.push((k.into(), v)),
    }
}
pub fn lay<'a>(b: &'a Bo, k: &str) -> Option<&'a str> {
    b.iter().find(|x| x.0 == k).map(|x| x.1.as_str())
}

/// Đọc chuỗi "Pole: 3P; Current (A): 630; ..." đã lưu trong cơ sở dữ liệu.
pub fn tach(quy_cach: &str) -> Bo {
    static LA_CUC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([1-4])[pP]?(\s*\+\s*N)?$").unwrap());
    let mut b = Bo::new();
    for x in quy_cach.split("; ").map(str::trim).filter(|x| !x.is_empty()) {
        let (k, v) = x.split_once(": ").unwrap_or((MO_TA, x));
        let v = v.trim();
        let k = match k.trim() {
            "Motor power kW" | "Motor Power (KW)heavy load" => "Power (KW)",
            "Motor Power (KW)light load" => "Power light load (KW)",
            k => k,
        };
        if k == CUC {
            match LA_CUC.captures(v) {
                Some(c) => dat(&mut b, CUC, format!("{}P{}", &c[1], if c.get(2).is_some() { "+N" } else { "" }), true),
                // Ở các dòng phụ kiện, tệp của hãng ghi lời mô tả vào cột Pole.
                None => dat(&mut b, MO_TA, v, true),
            }
        } else if [DONG, "Setting Current (A)"].contains(&k) && !v.starts_with(|c: char| c.is_ascii_digit()) || k == "Ue" && v.len() > 12 {
            // Lời mô tả bị ghi nhầm vào cột dòng điện hoặc điện áp.
            dat(&mut b, MO_TA, v, true);
        } else {
            dat(&mut b, k, if v == "FIXED" { "Fixed" } else { v }, true);
        }
    }
    b
}

pub fn ghep(b: &Bo) -> String {
    let sach = |s: &str| s.replace(';', ",").split_whitespace().collect::<Vec<_>>().join(" ");
    b.iter().filter(|x| !x.1.trim().is_empty()).map(|(k, v)| if k == MO_TA { sach(v) } else { format!("{}: {}", sach(k), sach(v)) }).collect::<Vec<_>>().join("; ")
}

fn so(x: f64) -> String {
    format!("{x}")
}

/// Đọc thêm thông số từ chính tên mã.
fn tu_ma(p: &SanPham, b: &mut Bo) {
    macro_rules! bt { ($s:expr) => {{ static R: LazyLock<Regex> = LazyLock::new(|| Regex::new($s).unwrap()); &*R }}; }
    let (t, ma) = (&p.t, p.ma.as_str());
    if matches!(t.loai, Loai::Acb | Loai::Mccb | Loai::Elcb | Loai::Mcb | Loai::Rcbo | Loai::Rccb | Loai::Ats) {
        // Tên mã là chuẩn; tệp thông số có vài dòng ghi nhầm số cực.
        dat(b, CUC, t.cuc.clone(), true);
        dat(b, DONG, so(t.dong), true);
        if !t.cong.is_empty() { dat(b, "Curve", t.cong.clone(), false) }
        if let Some(r) = t.ro { dat(b, "I∆n (mA)", so(r), false) }
    }
    match t.loai {
        Loai::Acb => {
            dat(b, "Type", if t.keo_ra { "Drawout" } else { "Fixed" }, false);
            if ma.ends_with("-AC220/230/240TP") { dat(b, "Operation", "Motor", false) }
        }
        Loai::ChongSet => {
            dat(b, CUC, t.cuc.clone(), false);
            if let (Some(v), Some(i)) = (t.volt, t.icu) { dat(b, "Uc (V)", so(v), false); dat(b, "Imax (8/20us) (kA)", so(i), false) }
        }
        Loai::RoLeNhiet => if let Some((x, y)) = t.dai { dat(b, "Setting Current (A)", format!("{x}~{y}"), false) },
        Loai::BienDong => dat(b, "Measurement Range", format!("{}/5A", t.dong), false),
        _ => {}
    }
    let nhom = p.nhom.to_lowercase();
    match nhom.as_str() {
        "mccb" => {
            if let Some(c) = bt!(r"^NM8N(?:DC)?-\d+[A-Z]+ [A-Z]+ (\d+) (\d)[PBC]?\b").captures(ma) {
                dat(b, DONG, &c[1], false); dat(b, CUC, format!("{}P", &c[2]), true);
            } else if let Some(c) = bt!(r"^NX\w+-\d+[A-Z]+/([234])[34]00\w* (\d+)A").captures(ma) {
                dat(b, CUC, format!("{}P", &c[1]), true); dat(b, DONG, &c[2], false);
            }
        }
        "mcb" | "rcbo" | "rccb" | "afdd" => {
            if let Some(c) = bt!(r" ([1-4]P(?:\+N)?)\b").captures(ma) { dat(b, CUC, &c[1], false) }
            if let Some(c) = bt!(r"P(?:\+N)? ([BCD])(\d+)A?\b").captures(ma) { dat(b, "Curve", &c[1], false); dat(b, DONG, &c[2], false) }
            else if let Some(c) = bt!(r"P(?:\+N)? (\d+)A\b").captures(ma) { dat(b, DONG, &c[1], false) }
            if let Some(c) = bt!(r"\b([\d.]+)kA\b").captures(ma) { dat(b, ICU, &c[1], false) }
            if let Some(c) = bt!(r" ([\d.]+)mA\b").captures(ma) { dat(b, "I∆n (mA)", &c[1], false) }
            else if let Some(c) = bt!(r" (0\.\d+)A\b").captures(ma) { dat(b, "I∆n (mA)", so((c[1].parse::<f64>().unwrap_or(0.0) * 1000.0).round()), false) }
            if let Some(c) = bt!(r"\b(DC\d+V)\b").captures(ma) { dat(b, "Ue", &c[1], true) }
            if let Some(c) = bt!(r"\b(\d+In)\b").captures(ma) { dat(b, "Remark", &c[1], false) }
        }
        "contactor" => {
            if let Some(c) = bt!(r"^(?:NXC|NC8|NCX1|NC2|NCH8|NC1)-(\d+)").captures(ma) { dat(b, DONG, so(c[1].parse().unwrap_or(0.0)), false) }
            if let Some(c) = bt!(r"^NCH8-\d+[A-Z]*/(\d)(\d)\b").captures(ma) {
                let v: Vec<String> = [(&c[1], "NO"), (&c[2], "NC")].iter().filter(|x| x.0 != "0").map(|x| format!("{}{}", x.0, x.1)).collect();
                dat(b, "Main Contact", v.join("+"), false);
            }
            if let Some(c) = bt!(r" ((?:AC/DC ?|AC ?|DC ?)?\d+V?(?:[-/]\d+)?V?(?: AC/DC)?)(?:®| |$)").captures(ma) {
                if c[1].contains('V') { dat(b, "Control Voltage", c[1].trim(), false) }
            }
        }
        "thermal control relay" => if let Some(c) = bt!(r" ([\d.]+)A?-([\d.]+)A").captures(ma) { dat(b, "Setting Current (A)", format!("{}~{}", &c[1], &c[2]), false) },
        "starter" => {
            if let Some(c) = bt!(r" ([\d.]+)-([\d.]+)A").captures(ma) { dat(b, "Setting Current (A)", format!("{}~{}", &c[1], &c[2]), false) }
            if let Some(c) = bt!(r" (\d+V)\b").captures(ma) { dat(b, "Control Voltage", &c[1], false) }
        }
        "disconnector" => if let Some(c) = bt!(r"^NH40-(\d+)/([34])").captures(ma) { dat(b, CUC, format!("{}P", &c[2]), false); dat(b, DONG, &c[1], false) },
        "industry socket" => if let Some(c) = bt!(r"^NXTC-[345](16|32|63|125)[A-Z]+\d+h/(\d+V)").captures(ma) { dat(b, DONG, &c[1], false); dat(b, "Voltage", &c[2], false) },
        "transformer" => if let Some(c) = bt!(r"class ([\d.]+(?:-[\d.]+)?)").captures(ma) { dat(b, "Accuracy Class", &c[1], false) },
        "fuse" => {
            if let Some(c) = bt!(r" ([\d.]+)A\b").captures(ma) { dat(b, DONG, &c[1], false) }
            if let Some(c) = bt!(r" ([1-3]P)\b").captures(ma) { dat(b, CUC, &c[1], false) }
        }
        "meter" => if let Some(c) = bt!(r"^NP\d+-(?:A|V|Hz) ([^(（]+)").captures(ma) { dat(b, "Measurement Range", c[1].trim(), false) },
        _ => {}
    }
}

/// Dòng sản phẩm, chia giống các trang trong tệp thông số của Chint.
pub fn dong_san_pham(ma: &str, nhom: &str) -> String {
    static BO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:base|lock|auxiliary|accessory bag)\s+").unwrap());
    static DONG_SP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:BH-0\.66|NXA|NVF2G-S|[A-Za-z]+\d*[A-Za-z]*)").unwrap());
    let ma = BO.replace(ma, "");
    let Some(x) = DONG_SP.find(&ma) else { return "Khác".into() };
    let x = x.as_str().to_uppercase();
    // Phụ kiện có quá nhiều số hiệu, chỉ lấy phần chữ: SHT21, SHT22 -> SHT.
    if nhom.to_lowercase().contains("accessory") && !x.starts_with("NX") && !x.starts_with("NA8") {
        let chu: String = x.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
        if !chu.is_empty() { return chu }
    }
    x
}

/// Thứ tự các trang như trong tệp của Chint. Các nhóm khác xếp sau, theo bảng chữ cái.
const CAC_TRANG: [&str; 30] = [
    "NXA ACB", "NA8 ACB", "NXM MCCB", "NXMS MCCB", "NXMLE ELCB", "NM8N MCCB", "MCB", "RCCB", "RCBO", "AFDD", "SPD", "NCH8 CONTACTOR", "NXC CONTACTOR",
    "NXCC CAPACITOR CONTACTOR", "NC8 CONTACTOR", "THERMAL OVERLOAD", "ATS", "Capacitor Bank", "Motor Starter", "Soft Starter", "Consumer Unit",
    "NVF2L VFD", "NVF5 VFD", "NVF2G-S VFD", "NVF7 VFD", "NDK Transformer", "Current Transformer", "Relay & Timer", "Meter", "Limit switch",
];
pub fn thu_tu_trang(t: &str) -> usize {
    CAC_TRANG.iter().position(|x| *x == t).unwrap_or(CAC_TRANG.len())
}
pub fn la_trang_chint(t: &str) -> bool {
    CAC_TRANG.contains(&t)
}

/// Mã hàng thuộc trang nào. Tệp giá chỉ ghi nhóm rộng (MCCB, Contactor...), nên phải xét thêm dòng sản phẩm.
pub fn trang(nhom: &str, dong: &str) -> String {
    match (nhom.to_lowercase().as_str(), dong) {
        ("acb" | "acb accessory", "NXA") => "NXA ACB", ("acb" | "acb accessory", "NA8") => "NA8 ACB", ("mcb accessory", _) => "MCB",
        ("mccb", "NXM") => "NXM MCCB", ("mccb", "NXMS") => "NXMS MCCB", ("mccb", "NXMLE") => "NXMLE ELCB", ("mccb", "NM8N" | "NM8NDC") => "NM8N MCCB",
        ("contactor", "NCH8") => "NCH8 CONTACTOR", ("contactor", "NXCC") => "NXCC CAPACITOR CONTACTOR", ("contactor", "NC8") => "NC8 CONTACTOR",
        // Phụ kiện AX, MI, F5... nằm chung trang với contactor NXC.
        ("contactor", "NXC" | "AX" | "MI" | "F4" | "F5" | "NCL7" | "NCL8") => "NXC CONTACTOR",
        ("contactor", _) => "Contactor khác",
        ("thermal control relay", _) => "THERMAL OVERLOAD",
        ("capacitor", _) => "Capacitor Bank", ("starter", _) => "Motor Starter", ("soft starter", _) => "Soft Starter",
        ("vfd" | "inverter", "NVF2L") => "NVF2L VFD", ("vfd" | "inverter", "NVF5") => "NVF5 VFD", ("vfd" | "inverter", "NVF2G-S") => "NVF2G-S VFD",
        ("vfd" | "inverter", "NVF7" | "VA7KEY") => "NVF7 VFD",
        ("transformer", "NDK") => "NDK Transformer", ("transformer", "BH-0.66") => "Current Transformer", ("transformer", "NKY2") => "NKY2 Transformer",
        ("other relay", _) => "Relay & Timer", ("meter" | "metter" | "portable meter", _) => "Meter", ("travel switch", _) => "Limit switch",
        ("", _) => "Chưa phân nhóm",
        _ => nhom,
    }.to_string()
}

/// Điền cột thông số cho toàn bộ bảng giá.
pub fn dien(sp: &mut [SanPham]) {
    // Tệp giá ghi một nhóm theo hai kiểu chữ ("Other Relay", "Other relay"): gộp về kiểu gặp nhiều hơn.
    let mut dem: HashMap<String, HashMap<String, usize>> = HashMap::new();
    for p in sp.iter() { *dem.entry(p.nhom.to_lowercase()).or_default().entry(p.nhom.clone()).or_default() += 1 }
    for p in sp.iter_mut() {
        if let Some((t, _)) = dem[&p.nhom.to_lowercase()].iter().max_by_key(|x| (*x.1, x.0.as_str())) { p.nhom = t.clone() }
        p.dong_sp = dong_san_pham(&p.ma, &p.nhom);
        p.trang = trang(&p.nhom, &p.dong_sp);
    }
    // Khả năng cắt theo họ; None là trong họ có nhiều giá trị khác nhau nên không suy ra.
    let mut ho: HashMap<(String, &str), Option<String>> = HashMap::new();
    let can = |p: &SanPham| matches!(p.t.loai, Loai::Acb | Loai::Mccb | Loai::Elcb);
    for p in sp.iter_mut() {
        let mut b = tach(&p.quy_cach);
        tu_ma(p, &mut b);
        if can(p) {
            for k in [ICU, ICS] {
                if let Some(v) = lay(&b, k) {
                    ho.entry((tien_to(&p.ma), k)).and_modify(|x| if x.as_deref() != Some(v) { *x = None }).or_insert_with(|| Some(v.into()));
                }
            }
        }
        p.ts = b;
    }
    for p in sp.iter_mut() {
        if can(p) {
            for k in [ICU, ICS] {
                if let Some(Some(v)) = ho.get(&(tien_to(&p.ma), k)) {
                    dat(&mut p.ts, k, v.clone(), false);
                }
            }
        }
        p.ts.sort_by_key(|x| thu_tu(&x.0));
        let them = p.ts.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(" ");
        p.tim += " ";
        p.tim += &crate::khop::bo_dau(&format!("{them} {}", p.trang));
    }
}

#[cfg(test)]
mod kiem_tra {
    use super::*;
    #[test]
    fn chia_dong() {
        for (m, n, d) in [("NXM-125S/3300 100A", "MCCB", "NXM"), ("NXMLE-125S/3300 70A C", "MCCB", "NXMLE"), ("NXA16N06-MD3-AC220/230/240TP", "ACB", "NXA"),
            ("NVF2G-S-1.5/PS4", "VFD", "NVF2G-S"), ("NVF5-0.4/TD2", "VFD", "NVF5"), ("BH-0.66 30Ⅰ 150/5A", "Transformer", "BH-0.66"), ("BASE RT28N-32 1P", "Fuse", "RT28N"),
            ("SHT21-M8 AC220-240V", "MCCB accessory", "SHT"), ("123", "", "Khác")] {
            assert_eq!(dong_san_pham(m, n), d, "{m}");
        }
    }
    #[test]
    fn tach_va_ghep() {
        let b = tach("Pole: 3; Current (A): 630; Type: FIXED");
        assert_eq!(ghep(&b), "Pole: 3P; Current (A): 630; Type: Fixed");
        assert_eq!(tach("Pole: KEY LOCK FOR ACB"), vec![(MO_TA.to_string(), "KEY LOCK FOR ACB".to_string())]);
        assert_eq!(tach(&ghep(&tach("DIGITAL TIMER 24H"))), tach("DIGITAL TIMER 24H"));
        assert_eq!(ghep(&vec![("Remark".into(), "a; b: c".into())]), "Remark: a, b: c");
    }
}
