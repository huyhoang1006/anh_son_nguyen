//! Dò mã thiết bị trong bảng giá từ câu mô tả của khách.
//!
//! Mỗi mã trong bảng giá được tách thành thuộc tính (số cực, dòng điện, khả năng cắt...).
//! Câu mô tả của khách cũng được tách như vậy, rồi hai bên được so với nhau.

use regex::Regex;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Loai {
    Acb, Mccb, Mcb, Rcbo, Rccb, Elcb, Contactor, RoLeNhiet, BienDong, RuotCauChi, DeCauChi, CauChi,
    DenBao, DongHoDaNang, DongHoDong, DongHoAp, HenGio, RoLeDienAp, ChongSet, Ats, TuBu,
    /// Vỏ tủ, thanh cái, cáp, nhân công: không có trong bảng giá thiết bị.
    TuLam,
    #[default]
    Khac,
}

#[derive(Clone, Debug, Default)]
pub struct ThuocTinh {
    pub loai: Loai,
    pub cuc: String,
    pub dong: f64,
    pub icu: Option<f64>,
    /// Khả năng cắt lấy từ chính dòng thông số của mã này, không phải suy ra từ họ sản phẩm.
    pub icu_chac: bool,
    pub ics: Option<f64>,
    pub khung: f64,
    pub cong: String,
    pub ro: Option<f64>,
    pub dai: Option<(f64, f64)>,
    pub volt: Option<f64>,
    pub keo_ra: bool,
    pub uu_tien: u8,
    pub mau: String,
}

#[derive(Clone, Debug)]
pub struct SanPham {
    pub id: i64,
    pub nhom: String,
    pub sku: String,
    pub ma: String,
    pub hang: String,
    pub don_vi: String,
    /// Giá vốn; 0 nghĩa là hãng chưa cho giá, không được dùng để báo giá.
    pub gia: i64,
    pub quy_cach: String,
    /// Thông số đã tách thành từng cột, theo đúng thứ tự hiển thị.
    pub ts: crate::thong_so::Bo,
    /// Dòng sản phẩm đọc từ tên mã, ví dụ NXM, NXMLE, NVF5.
    pub dong_sp: String,
    /// Tên trang theo tệp của Chint, ví dụ "NXA ACB"; hàng hãng khác thì là tên nhóm.
    pub trang: String,
    pub tim: String,
    pub t: ThuocTinh,
}

#[derive(Clone, Debug)]
pub struct GhiNho {
    pub ma: String,
    pub hang: String,
    pub gia: Option<i64>,
}

/// Toàn bộ dữ liệu cần để dò mã, giữ trong bộ nhớ cho nhanh.
#[derive(Default)]
pub struct Kho {
    pub sp: Vec<SanPham>,
    pub theo_ma: HashMap<String, usize>,
    pub ghi_nho: HashMap<String, GhiNho>,
    /// Khóa lỏng dẫn tới khóa đúng trong `ghi_nho`; None là có hai ghi nhớ khác nhau cùng khóa lỏng, không dùng được.
    nho_long: HashMap<String, Option<String>>,
    pub khung_mccb: f64,
    /// Tên các dòng hàng có trong bảng giá, chữ thường.
    pub dong_hang: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct KetQua {
    pub ma: String,
    pub hang: String,
    pub don_gia: Option<i64>,
    /// dung | can_kiem | nho | chua
    pub trang_thai: String,
    pub ly_do: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct GoiY {
    pub ma: String,
    pub hang: String,
    pub gia: i64,
    pub nhom: String,
    pub quy_cach: String,
}

fn re(s: &str) -> Regex {
    Regex::new(s).unwrap()
}
macro_rules! bieu_thuc { ($($ten:ident = $s:expr;)*) => { $(static $ten: LazyLock<Regex> = LazyLock::new(|| re($s));)* } }

bieu_thuc! {
    // --- mã trong bảng giá ---
    M_NXM = r"^NXM-(\d+)([A-Z])/([234])300[A-Z0-9]* (\d+)A";
    M_NXMLE = r"^NXMLE-(\d+)([A-Z])/([234])300[A-Z0-9]* (\d+)A";
    M_NM8N = r"^NM8N-(\d+)([A-Z]) (TM|EN) (\d+) (\d)[PBC]$";
    M_MCB = r"^(NXB|NB1)-(\d+)[A-Z]* (1P\+N|[1-4]P) ([BCD])(\d+)A?\b(?:.*?([\d.]+)kA)?";
    M_NXA = r"^NXA(\d+)([NSH])(\d\d)-([MAPH])([FD])([34])-";
    M_RCBO = r"^NXBLE-(\d+)(H?) (1P\+N|3P\+N|[1-4]P) ([BCD])(\d+) ([\d.]+)mA(?: ([\d.]+)kA)?";
    M_RCCB = r"^NL1-(\d+) ([24]P) (\d+)A (\d+)mA AC (\d+)kA";
    M_NXC = r"^NXC-(\d+) (\d+)V";
    M_NXR = r"^NXR-(\d+) ([\d.]+)A?-([\d.]+)A";
    M_CT = r"^BH-0\.66 \S+ (\d+)/5A";
    M_RUOT = r"^RT28-(\d+) (\d+)A";
    M_DE = r"(?i)^BASE RT28N?-(\d+) ([123])P";
    M_DEN = r"^ND16-22DS/4 (\d+)V (RED|YEL|GRN|BLU|WHT|ORG)";
    M_AMPE = r"^NP96-A (\d+)/5A.NO-OL";
    M_VOL = r"^NP96-V (\d+)V";
    M_SPD = r"^(NXU|NU6)-IIG (\d+)[kK]A/(\d+)V (\dP(?:\+N)?)";
    M_ATS = r"^NXZ[MB]?-(\d+)[SH]?/([34])[A-Z]* (\d+)A";
    M_TU = r"^(NWC\d|BZMJ)[ -]0\.(\d+)-([\d.]+)-([13])$";
    // --- câu mô tả của khách (đã bỏ dấu, chữ thường) ---
    Y_CUC = r"\b([1-4])\s*(?:p|pha|cuc|pole|poles)(\s*\+\s*n)?\b";
    Y_KA = r"(\d+(?:\.\d+)?)\s*ka\b";
    Y_AT = r"(\d+(?:\.\d+)?)\s*at\b";
    Y_A = r"(\d+(?:\.\d+)?)\s*a(?:mp|mpe)?\b";
    Y_MA = r"(\d+(?:\.\d+)?)\s*ma\b";
    Y_DAI = r"(\d+(?:\.\d+)?)\s*a?\s*(?:-|~|den|to)\s*(\d+(?:\.\d+)?)\s*a\b";
    Y_TYSO = r"(\d+)\s*/\s*[15]\s*a?\b";
    Y_VOLT = r"(\d+)\s*v(?:ac|dc)?\b";
    Y_CONG = r"\b(?:curve|type|loai|duong cong|dac tinh)\s*([bcd])\b|\b([bcd])\d+a?\b";
    Y_NGOAC = r"\((\d+)\s*a\)";
    Y_CDONG = r"\b[bcd](\d+)\b";
    Y_ICS = r"Ics \(kA\): ([\d.]+)";
    Y_KVAR = r"(\d+(?:\.\d+)?)\s*kvar\b";
    Y_KW = r"(\d+(?:\.\d+)?)\s*kw\b";
    Y_SO_TRAN = r"(?:^|\s)\d{2,}(?:\s|$)";
    SO_LE = r"\d+(?:\.\d+)?";
}

/// Bỏ dấu tiếng Việt, về chữ thường, gộp khoảng trắng.
pub fn bo_dau(s: &str) -> String {
    let s: String = s
        .nfd()
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .map(|c| match c { 'đ' | 'Đ' => 'd', '×' => 'x', '–' | '—' => '-', _ => c })
        .collect();
    s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Khóa để nhận ra hai câu mô tả giống nhau.
pub fn khoa(s: &str) -> String {
    bo_dau(s).trim_end_matches(['.', ',', ';', ':']).to_string()
}

/// Khóa lỏng để so Ghi nhớ: bỏ dấu phẩy, nối số với đơn vị ("36 kA" thành "36ka") và không kể thứ tự.
/// Có hai số cùng đơn vị ("vào 100A ra 50A") thì thứ tự mang nghĩa nên giữ nguyên thứ tự.
fn khoa_long(s: &str) -> String {
    let s = khoa(s);
    let mut tu: Vec<String> = vec![];
    for w in s.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|w| !w.is_empty()) {
        match tu.last_mut() {
            Some(t) if t.chars().all(|c| c.is_ascii_digit() || c == '.') && ["a", "ka", "ma", "v", "kv", "kw", "kvar", "p"].contains(&w) => t.push_str(w),
            _ => tu.push(w.to_string()),
        }
    }
    let mut dv: Vec<&str> = tu.iter().filter(|t| t.starts_with(|c: char| c.is_ascii_digit())).map(|t| t.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.')).collect();
    let n = dv.len();
    dv.sort();
    dv.dedup();
    if dv.len() == n {
        tu.sort();
    }
    tu.join(" ")
}

pub fn chuan_ma(s: &str) -> String {
    s.nfkc().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase()
}

fn so(s: &str) -> f64 {
    s.parse().unwrap_or(0.0)
}

/// Phần đầu của mã, dùng để tra khả năng cắt theo họ sản phẩm.
pub fn tien_to(ma: &str) -> String {
    if let Some(c) = M_NXA.captures(ma) {
        return format!("NXA{}{}", &c[1], &c[2]);
    }
    let dau = ma.split_whitespace().next().unwrap_or("");
    dau.split('/').next().unwrap_or(dau).to_string()
}

pub fn phan_tich_ma(ma: &str, quy_cach: &str, icu_rieng: Option<f64>, icu_ho: &HashMap<String, f64>) -> ThuocTinh {
    let icu = icu_rieng.or_else(|| icu_ho.get(&tien_to(ma)).copied());
    let mut t = ThuocTinh { icu, icu_chac: icu_rieng.is_some(), ics: Y_ICS.captures(quy_cach).map(|c| so(&c[1])), ..Default::default() };
    if let Some(c) = M_NXM.captures(ma) {
        t.loai = Loai::Mccb; t.khung = so(&c[1]); t.cuc = format!("{}P", &c[3]); t.dong = so(&c[4]);
    } else if let Some(c) = M_NM8N.captures(ma) {
        t.loai = Loai::Mccb; t.khung = so(&c[1]); t.cuc = format!("{}P", &c[5]); t.dong = so(&c[4]); t.uu_tien = 1;
    } else if let Some(c) = M_NXMLE.captures(ma) {
        t.loai = Loai::Elcb; t.khung = so(&c[1]); t.cuc = format!("{}P", &c[3]); t.dong = so(&c[4]);
    } else if ma.contains("DC") && (ma.starts_with("NXB") || ma.starts_with("NB1")) {
        // MCB dùng cho điện một chiều: không tự chọn.
    } else if let Some(c) = M_MCB.captures(ma) {
        t.loai = Loai::Mcb; t.khung = so(&c[2]); t.cuc = c[3].into(); t.cong = c[4].into(); t.dong = so(&c[5]);
        if let Some(k) = c.get(6) { t.icu = Some(so(k.as_str())); }
        t.uu_tien = u8::from(&c[1] != "NXB");
    } else if let Some(c) = M_NXA.captures(ma) {
        t.loai = Loai::Acb; t.khung = so(&c[1]) * 100.0; t.cuc = format!("{}P", &c[6]);
        t.dong = match &c[3] { "06" => 630.0, "12" => 1250.0, "63" => 6300.0, x => so(x) * 100.0 };
        t.uu_tien = match &c[4] { "M" => 0, "A" => 1, "P" => 2, _ => 3 };
        t.keo_ra = &c[5] == "D";
    } else if let Some(c) = M_RCBO.captures(ma) {
        t.loai = Loai::Rcbo; t.khung = so(&c[1]); t.cuc = c[3].into(); t.cong = c[4].into();
        t.dong = so(&c[5]); t.ro = Some(so(&c[6]));
        if let Some(k) = c.get(7) { t.icu = Some(so(k.as_str())); }
    } else if let Some(c) = M_RCCB.captures(ma) {
        t.loai = Loai::Rccb; t.cuc = c[2].into(); t.dong = so(&c[3]); t.ro = Some(so(&c[4])); t.icu = Some(so(&c[5]));
    } else if let Some(c) = M_NXC.captures(ma) {
        t.loai = Loai::Contactor; t.cuc = "3P".into(); t.dong = so(&c[1]); t.volt = Some(so(&c[2]));
    } else if let Some(c) = M_NXR.captures(ma) {
        t.loai = Loai::RoLeNhiet; t.khung = so(&c[1]); t.dai = Some((so(&c[2]), so(&c[3])));
    } else if let Some(c) = M_CT.captures(ma) {
        t.loai = Loai::BienDong; t.dong = so(&c[1]);
    } else if let Some(c) = M_RUOT.captures(ma) {
        t.loai = Loai::RuotCauChi; t.khung = so(&c[1]); t.dong = so(&c[2]);
    } else if let Some(c) = M_DE.captures(ma) {
        t.loai = Loai::DeCauChi; t.khung = so(&c[1]); t.cuc = format!("{}P", &c[2]);
    } else if let Some(c) = M_DEN.captures(ma) {
        t.loai = Loai::DenBao; t.volt = Some(so(&c[1])); t.mau = c[2].into();
    } else if ma.starts_with("PD666") {
        t.loai = Loai::DongHoDaNang; t.uu_tien = u8::from(!ma.starts_with("PD666-3S3 "));
    } else if let Some(c) = M_AMPE.captures(ma) {
        t.loai = Loai::DongHoDong; t.dong = so(&c[1]);
    } else if let Some(c) = M_VOL.captures(ma) {
        t.loai = Loai::DongHoAp; t.volt = Some(so(&c[1]));
    } else if ma.starts_with("KG316T") || ma.starts_with("NKG") {
        t.loai = Loai::HenGio; t.uu_tien = u8::from(!ma.starts_with("KG316T"));
    } else if ma.starts_with("NJYB3") {
        t.loai = Loai::RoLeDienAp; t.uu_tien = u8::from(ma != "NJYB3-12 AC220V");
    } else if let Some(c) = M_SPD.captures(ma) {
        t.loai = Loai::ChongSet; t.icu = Some(so(&c[2])); t.volt = Some(so(&c[3])); t.cuc = c[4].into();
        t.uu_tien = u8::from(&c[1] != "NXU");
    } else if let Some(c) = M_ATS.captures(ma) {
        t.loai = Loai::Ats; t.khung = so(&c[1]); t.cuc = format!("{}P", &c[2]); t.dong = so(&c[3]);
    } else if let Some(c) = M_TU.captures(ma) {
        t.loai = Loai::TuBu; t.volt = Some(so(&format!("0.{}", &c[2])) * 1000.0); t.dong = so(&c[3]); t.cuc = format!("{}P", &c[4]);
    }
    t
}

#[derive(Debug, Default)]
pub struct YeuCau {
    pub loai: Loai,
    pub cuc: Option<String>,
    pub dong: Option<f64>,
    pub ka: Option<f64>,
    pub ma: Option<f64>,
    pub dai: Option<(f64, f64)>,
    pub ty_so: Option<f64>,
    pub volt: Option<f64>,
    pub cong: Option<String>,
    pub kvar: Option<f64>,
    pub kw: Option<f64>,
    pub keo_ra: bool,
    pub mau: Vec<&'static str>,
    /// Loại hàng chưa có luật chọn riêng (biến tần, cầu dao...): dò theo cột thông số của các trang này.
    pub trang: Vec<String>,
    /// Tên dòng hàng khách ghi thẳng trong mô tả, ví dụ "nxms" hoặc "nxb-63h": chỉ được chọn trong dòng đó.
    pub dong_hang: Vec<String>,
    pub chuoi: String,
}

pub fn phan_tich_mo_ta(mo_ta: &str) -> YeuCau {
    // "2,5A" -> "2.5A" để đọc được số lẻ kiểu Việt Nam.
    static PHAY: LazyLock<Regex> = LazyLock::new(|| re(r"(\d),(\d)"));
    let s = PHAY.replace_all(&bo_dau(mo_ta), "$1.$2").to_string();
    let co = |ds: &[&str]| ds.iter().any(|x| s.contains(x));
    let lay = |r: &Regex| r.captures(&s).map(|c| so(&c[1]));
    let mut y = YeuCau {
        cuc: Y_CUC.captures(&s).map(|c| format!("{}P{}", &c[1], if c.get(2).is_some() { "+N" } else { "" })),
        ka: lay(&Y_KA),
        ma: lay(&Y_MA),
        // "150A (160A)": số trong ngoặc là mức thực dùng.
        dong: lay(&Y_NGOAC).or_else(|| lay(&Y_AT)).or_else(|| lay(&Y_A)).or_else(|| lay(&Y_CDONG)),
        dai: Y_DAI.captures(&s).map(|c| (so(&c[1]), so(&c[2]))),
        ty_so: lay(&Y_TYSO),
        volt: lay(&Y_VOLT),
        kvar: lay(&Y_KVAR),
        kw: lay(&Y_KW),
        cong: Y_CONG.captures(&s).and_then(|c| c.get(1).or(c.get(2)).map(|x| x.as_str().to_uppercase()))
            // Đường cong ghi rời: "MCB 3P 32A 10kA D".
            .or_else(|| s.split_whitespace().find(|w| ["b", "c", "d"].contains(w)).map(str::to_uppercase)),
        keo_ra: co(&["drawout", "draw out", "keo ra", "withdraw", "di dong"]),
        ..Default::default()
    };
    for (tu, m) in [("do", "RED"), ("vang", "YEL"), ("xanh la", "GRN"), ("xanh duong", "BLU"), ("trang", "WHT")] {
        if s.split(|c: char| !c.is_alphanumeric()).any(|w| w == tu) || (tu.contains(' ') && s.contains(tu)) {
            y.mau.push(m);
        }
    }
    if s.contains("xanh") && !s.contains("xanh la") && !s.contains("xanh duong") {
        y.mau.push("GRN");
    }
    let chong_ro = co(&["chong giat", "chong ro", "chong dong ro", "dong ro"]);
    let khoi = co(&["mccb", "khoi"]);
    let tu = |t: &str| s.split(|c: char| !c.is_alphanumeric()).any(|w| w == t);
    for (dau_hieu, trang) in [
        (&["afdd", "ho quang"][..], &["AFDD"][..]),
        (&["bien tan", "vfd", "inverter"], &["NVF2L VFD", "NVF5 VFD", "NVF2G-S VFD", "NVF7 VFD"]),
        (&["khoi dong mem", "soft start"], &["Soft Starter"]),
        (&["khoi dong dong co", "motor starter", "mpcb", "cb bao ve dong co"], &["Motor Starter"]),
        (&["dao cach ly", "disconnector", "isolator", "cau dao cach ly", "load break"], &["Disconnector"]),
        (&["changeover", "chuyen mach", "cam switch"], &["Changeover Switch"]),
        (&["cong tac hanh trinh", "limit switch", "travel switch"], &["Limit switch"]),
        (&["nut nhan", "nut an", "push button", "nut dung khan"], &["Push Button"]),
        (&["o cam cong nghiep", "phich cam cong nghiep", "industrial socket", "industry socket"], &["Industry socket"]),
        (&["ro le", "role", "relay", "timer"], &["Relay & Timer"]),
        (&["tu bu", "tu dien bu", "capacitor"], &["Capacitor Bank"]),
    ] {
        if co(dau_hieu) {
            y.trang = trang.iter().map(|x| x.to_string()).collect();
            break;
        }
    }
    y.loai = if co(&["vo tu", "thanh cai", "busbar", "cap va phu kien", "nhan cong", "phu kien lap dat", "van chuyen"]) {
        Loai::TuLam
    } else if co(&["bien dong", "current transformer"]) || (s.starts_with("ct ") || s.starts_with("ti ")) && y.ty_so.is_some() {
        Loai::BienDong
    } else if co(&["afdd", "bien tan", "vfd", "inverter", "khoi dong mem", "soft start", "motor starter", "khoi dong dong co", "mpcb"]) {
        Loai::Khac
    } else if co(&["overload", "ro le nhiet", "relay nhiet", "role nhiet", "thermal"]) {
        Loai::RoLeNhiet
    } else if co(&["contactor", "khoi dong tu", "cong tac to"]) {
        Loai::Contactor
    } else if s.contains("rcbo") {
        Loai::Rcbo
    } else if s.contains("rccb") {
        Loai::Rccb
    } else if s.contains("elcb") || (chong_ro && khoi) {
        Loai::Elcb
    } else if chong_ro {
        Loai::Rcbo
    } else if s.contains("mccb") {
        Loai::Mccb
    } else if s.contains("mcb") {
        Loai::Mcb
    } else if s.contains("ats") && y.dong.is_some() && !co(&["dieu khien", "controller"]) {
        Loai::Ats
    } else if (s.contains("acb") || s.contains("may cat khong khi")) && y.dong.is_some() {
        Loai::Acb
    } else if co(&["aptomat", "ap to mat", "attomat", "at to mat", "atomat"]) || tu("cb") {
        if khoi || y.dong.unwrap_or(0.0) > 63.0 || y.ka.unwrap_or(0.0) >= 15.0 { Loai::Mccb } else { Loai::Mcb }
    } else if co(&["cau chi", "fuse"]) {
        if co(&["ruot", "link"]) { Loai::RuotCauChi } else if co(&["de cau", "base"]) { Loai::DeCauChi } else { Loai::CauChi }
    } else if co(&["den bao", "pilot l", "indicator", "den pha"]) {
        Loai::DenBao
    } else if co(&["multimeter", "multi meter", "da nang", "dong ho kts", "power meter", "do da chuc nang"]) {
        Loai::DongHoDaNang
    } else if co(&["dong ho am", "ammeter", "ampe ke", "ampemet", "ampe met", "amp met", "ampere met"]) {
        Loai::DongHoDong
    } else if co(&["dong ho vol", "dong ho von", "voltmeter", "volt met", "von ke", "volmet"]) {
        Loai::DongHoAp
    } else if co(&["bao ve dien ap", "ov/uv", "uv/ov", "bao ve pha", "mat pha", "phase failure"]) {
        Loai::RoLeDienAp
    } else if co(&["timer 24", "hen gio", "24h"]) {
        Loai::HenGio
    } else if co(&["chong set", "spd", "surge"]) {
        Loai::ChongSet
    } else if y.kvar.is_some() && co(&["tu bu", "tu dien bu", "capacitor"]) {
        Loai::TuBu
    } else {
        Loai::Khac
    };
    y.chuoi = s;
    y
}

/// Danh sách mã phù hợp (tốt nhất đứng đầu) và lý do cần kiểm lại (nếu có).
struct Chon<'a> {
    ds: Vec<&'a SanPham>,
    canh_bao: Vec<String>,
    mo_ta: String,
}

fn so_dep(x: f64) -> String {
    if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") }
}

fn xep(mut ds: Vec<&SanPham>) -> Vec<&SanPham> {
    ds.sort_by_key(|p| (p.t.uu_tien, p.gia));
    ds
}

impl YeuCau {
    fn dung_dong_hang(&self, p: &SanPham) -> bool {
        self.dong_hang.is_empty() || {
            let m = p.ma.to_lowercase();
            self.dong_hang.iter().all(|d| m.strip_prefix(d.as_str()).is_some_and(|r| {
                // "nxm" không được khớp "nxmle", "nxm-63" không được khớp "nxm-630".
                let chu = d.ends_with(|c: char| c.is_ascii_alphabetic());
                !r.starts_with(|c: char| if chu { c.is_ascii_alphabetic() } else { c.is_ascii_digit() })
            }) || p.dong_sp.eq_ignore_ascii_case(d))
        }
    }
}

impl Kho {
    pub fn tao(mut sp: Vec<SanPham>, ghi_nho: HashMap<String, GhiNho>, khung_mccb: f64) -> Self {
        crate::thong_so::dien(&mut sp);
        let mut theo_ma = HashMap::with_capacity(sp.len());
        for (i, p) in sp.iter().enumerate() {
            theo_ma.entry(chuan_ma(&p.ma)).or_insert(i);
        }
        let mut dong_hang: Vec<String> = sp.iter().map(|p| p.dong_sp.to_lowercase()).filter(|d| d.len() >= 3).collect();
        dong_hang.sort();
        dong_hang.dedup();
        let mut nho_long: HashMap<String, Option<String>> = HashMap::new();
        for (k, n) in &ghi_nho {
            nho_long.entry(khoa_long(k)).and_modify(|c| {
                if c.as_ref().is_some_and(|c| ghi_nho[c].ma != n.ma || ghi_nho[c].gia != n.gia) { *c = None }
            }).or_insert_with(|| Some(k.clone()));
        }
        Kho { sp, theo_ma, ghi_nho, nho_long, khung_mccb, dong_hang }
    }

    /// Giá của một mã. " + " là bộ gồm nhiều món (cộng giá), " | " là chọn một trong các mã (lấy trung bình).
    pub fn gia_theo_ma(&self, ma: &str) -> Option<(i64, String)> {
        let mot = |m: &str| self.theo_ma.get(&chuan_ma(m)).filter(|&&i| self.sp[i].gia > 0).map(|&i| (self.sp[i].gia, self.sp[i].hang.clone()));
        if ma.trim().is_empty() {
            return None;
        }
        if let Some(x) = mot(ma) {
            return Some(x);
        }
        if ma.contains(" + ") {
            let ds: Option<Vec<_>> = ma.split(" + ").map(mot).collect();
            return ds.map(|d| (d.iter().map(|x| x.0).sum(), d[0].1.clone()));
        }
        if ma.contains(" | ") {
            let ds: Option<Vec<_>> = ma.split(" | ").map(mot).collect();
            return ds.map(|d| ((d.iter().map(|x| x.0).sum::<i64>() as f64 / d.len() as f64).round() as i64, d[0].1.clone()));
        }
        None
    }

    fn loc(&self, y: &YeuCau, f: impl Fn(&ThuocTinh) -> bool) -> Vec<&SanPham> {
        self.sp.iter().filter(|p| p.gia > 0 && f(&p.t) && y.dung_dong_hang(p)).collect()
    }

    /// Đọc câu mô tả, kèm nhận ra tên dòng hàng của hãng (NXM, NXB-63H, NVF5...) nếu khách ghi thẳng.
    fn hieu(&self, mo_ta: &str) -> YeuCau {
        let mut y = phan_tich_mo_ta(mo_ta);
        y.dong_hang = y.chuoi.split_whitespace().map(|w| w.trim_matches([',', ';', '(', ')'])).filter(|w| {
            w.len() >= 3 && w.starts_with(|c: char| c.is_ascii_lowercase())
                && (w.starts_with('n') || w.contains(|c: char| c.is_ascii_digit()))
                && self.dong_hang.iter().any(|d| w.strip_prefix(d.as_str()).is_some_and(|r| r.is_empty() || r.starts_with(|c: char| c == '-' || c == '/' || c.is_ascii_digit())))
        }).map(String::from).collect();
        if !y.dong_hang.is_empty() {
            let ho: Vec<&SanPham> = self.sp.iter().filter(|p| y.dung_dong_hang(p)).collect();
            // Chỉ ghi tên dòng, không ghi loại: suy loại từ chính dòng đó.
            if y.loai == Loai::Khac {
                y.loai = ho.iter().map(|p| p.t.loai).find(|l| *l != Loai::Khac).unwrap_or_default();
            }
            if y.trang.is_empty() || !ho.iter().any(|p| y.trang.contains(&p.trang)) {
                y.trang = ho.iter().map(|p| p.trang.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
            }
        }
        y
    }

    /// Mã hàng nằm nguyên vẹn trong câu mô tả, ví dụ "MCCB NXM-630S/3300 630A".
    fn ma_trong_mo_ta(&self, mo_ta: &str) -> Option<&SanPham> {
        let tu: Vec<&str> = mo_ta.split_whitespace().collect();
        let n = tu.len().min(20);
        (1..=n).rev().flat_map(|dai| (0..=n - dai).map(move |i| (i, dai))).find_map(|(i, dai)| {
            let m = chuan_ma(&tu[i..i + dai].join(""));
            if m.len() < 6 || !m.contains(|c: char| c.is_ascii_digit()) || !m.starts_with(|c: char| c.is_ascii_alphabetic()) { return None }
            self.theo_ma.get(&m).map(|&i| &self.sp[i])
        })
    }

    /// Các loại hàng chưa có luật riêng: mọi điều kiện ghi trong mô tả đều phải khớp cột thông số của mã.
    fn chon_theo_cot(&self, y: &YeuCau) -> Option<Chon<'_>> {
        use crate::thong_so::{lay, CUC, DONG, ICU};
        let so_dau = |x: &str| SO_LE.find(x).map(|m| so(m.as_str()));
        // "380~480V" là một dải; "220/230V" là các mức rời.
        let co_volt = |x: &str, v: f64| {
            let n: Vec<f64> = SO_LE.find_iter(x).map(|m| so(m.as_str())).collect();
            if n.len() == 2 && x.contains(['~', '-']) { v >= n[0] * 0.95 && v <= n[1] * 1.05 } else { n.iter().any(|a| (a - v).abs() <= v * 0.05) }
        };
        let dai = |x: &str| { let n: Vec<f64> = SO_LE.find_iter(x).map(|m| so(m.as_str())).collect(); (n.len() == 2).then(|| (n[0], n[1])) };
        let mut ds: Vec<&SanPham> = self.sp.iter().filter(|p| p.gia > 0 && y.trang.contains(&p.trang) && y.dung_dong_hang(p)).collect();
        let (mut mt, mut cb): (Vec<String>, Vec<String>) = (vec![], vec![]);
        if let Some(k) = y.kw {
            ds.retain(|p| lay(&p.ts, "Power (KW)").and_then(so_dau) == Some(k));
            mt.push(format!("{}kW", so_dep(k)));
        }
        if let Some(c) = &y.cuc {
            // Biến tần không có cột số cực, "3 pha" là số pha nguồn vào.
            ds.retain(|p| match lay(&p.ts, CUC) {
                Some(x) => x == c,
                None => [lay(&p.ts, "Phase"), lay(&p.ts, "Input Voltage (VAC)")].into_iter().flatten().any(|x| {
                    let x = x.to_lowercase();
                    match c.as_str() { "3P" => x.contains("three") || x == "380", "1P" => x.contains("single"), _ => false }
                }),
            });
            mt.push(c.clone());
        }
        if let Some((a, b)) = y.dai {
            ds.retain(|p| lay(&p.ts, "Setting Current (A)").and_then(dai).is_some_and(|(x, z)| (x - a).abs() < 0.001 && (z - b).abs() < 0.001));
            mt.push(format!("{}-{}A", so_dep(a), so_dep(b)));
        } else if let Some(d) = y.dong {
            let muc = |p: &SanPham| lay(&p.ts, DONG).and_then(so_dau);
            ds.retain(|p| muc(p).is_some_and(|x| x >= d && x <= d * 1.6) || lay(&p.ts, "Setting Current (A)").and_then(dai).is_some_and(|(x, z)| d >= x && d <= z));
            if let Some(it) = ds.iter().filter_map(|p| muc(p)).min_by(f64::total_cmp) {
                ds.retain(|p| muc(p) == Some(it));
                if it > d { cb.push(format!("Không có mã {}A, lấy mức kế trên {}A", so_dep(d), so_dep(it))) }
            }
            mt.push(format!("{}A", so_dep(d)));
        }
        if let Some(k) = y.ka {
            ds.retain(|p| lay(&p.ts, ICU).and_then(so_dau).is_some_and(|x| x >= k));
            mt.push(format!("{}kA", so_dep(k)));
        }
        if let Some(m) = y.ma {
            ds.retain(|p| lay(&p.ts, "I∆n (mA)").and_then(so_dau) == Some(m));
            mt.push(format!("{}mA", so_dep(m)));
        }
        if let Some(v) = y.volt {
            ds.retain(|p| ["Input Voltage (VAC)", "Control Voltage", "Voltage"].iter().any(|c| lay(&p.ts, c).is_some_and(|x| co_volt(x, v))));
            mt.push(format!("{}V", so_dep(v)));
        }
        if ds.iter().any(|p| lay(&p.ts, "Curve").is_some()) {
            let c = y.cong.as_deref().unwrap_or("C");
            ds.retain(|p| lay(&p.ts, "Curve") == Some(c));
        }
        if mt.is_empty() || ds.is_empty() {
            return None;
        }
        ds.sort_by_key(|p| p.gia);
        if ds.len() > 1 {
            cb.push(format!("Có {} mã cùng khớp {}, tạm lấy mã rẻ nhất", ds.len(), mt.join(", ")));
        }
        Some(Chon { ds, canh_bao: cb, mo_ta: mt.join(", ") })
    }

    /// Nói rõ vì sao chưa điền được, để người dùng biết phải ghi thêm gì.
    fn vi_sao(&self, y: &YeuCau) -> String {
        if y.loai == Loai::TuLam {
            return "Không có trong bảng giá thiết bị, cần nhập giá".into();
        }
        let ten = match y.loai {
            Loai::Acb => "ACB", Loai::Mccb => "MCCB", Loai::Mcb => "MCB", Loai::Rcbo => "RCBO", Loai::Rccb => "RCCB", Loai::Elcb => "ELCB",
            Loai::Contactor => "contactor", Loai::RoLeNhiet => "rơ le nhiệt", Loai::BienDong => "biến dòng", Loai::Ats => "ATS",
            Loai::ChongSet => "chống sét", Loai::TuBu => "tụ bù", Loai::DenBao => "đèn báo", Loai::DongHoDong => "đồng hồ ampe", Loai::DongHoAp => "đồng hồ vôn",
            _ => "",
        };
        let dong_cat = matches!(y.loai, Loai::Acb | Loai::Mccb | Loai::Mcb | Loai::Rcbo | Loai::Rccb | Loai::Elcb | Loai::Contactor | Loai::Ats);
        if dong_cat && y.dong.is_none() {
            return if Y_SO_TRAN.is_match(&y.chuoi) { "Có số chưa ghi đơn vị nên không rõ là dòng điện hay gì khác, hãy ghi như 630A 50kA" } else { "Mô tả chưa ghi dòng điện, ví dụ 630A" }.into();
        }
        match y.loai {
            Loai::RoLeNhiet if y.dai.is_none() => return "Mô tả chưa ghi dải chỉnh, ví dụ 23-32A".into(),
            Loai::BienDong | Loai::DongHoDong if y.ty_so.is_none() => return "Mô tả chưa ghi tỷ số, ví dụ 200/5A".into(),
            Loai::ChongSet if y.cuc.is_none() => return "Mô tả chưa ghi số cực, ví dụ 4P".into(),
            _ => {}
        }
        let mut dk: Vec<String> = y.dong_hang.iter().map(|x| x.to_uppercase()).collect();
        dk.extend(y.cuc.clone());
        if let Some((a, b)) = y.dai { dk.push(format!("{}-{}A", so_dep(a), so_dep(b))) }
        else if let Some(t) = y.ty_so.filter(|_| matches!(y.loai, Loai::BienDong | Loai::DongHoDong)) { dk.push(format!("{}/5A", so_dep(t))) }
        else if let Some(x) = y.dong { dk.push(format!("{}A", so_dep(x))) }
        for (x, dv) in [(y.ka, "kA"), (y.ma, "mA"), (y.kw, "kW"), (y.kvar, "kVAr"), (y.volt, "V")] {
            if let Some(x) = x { dk.push(format!("{}{dv}", so_dep(x))) }
        }
        if ten.is_empty() && y.trang.is_empty() {
            return "Chưa nhận ra loại thiết bị, hãy ghi thêm tên loại (MCCB, MCB, ACB...) hoặc tự nhập giá".into();
        }
        let ten = if ten.is_empty() { y.trang[0].as_str() } else { ten };
        if dk.is_empty() {
            return format!("Loại {ten} có nhiều mã, mô tả chưa đủ để chọn. Bấm Sửa để chọn mã");
        }
        format!("Không tìm thấy {ten} nào khớp {}", dk.join(", "))
    }

    /// Thiết bị đóng cắt: cùng số cực, dòng định mức từ mức yêu cầu trở lên, khả năng cắt đủ, rẻ nhất trước.
    fn chon_dong_cat(&self, y: &YeuCau) -> Option<Chon<'_>> {
        let dong = y.dong?;
        let mut cb = vec![];
        let cuc = y.cuc.clone().unwrap_or_else(|| {
            let m = if matches!(y.loai, Loai::Mcb) { "1P" } else if matches!(y.loai, Loai::Rcbo | Loai::Rccb) { "2P" } else { "3P" };
            cb.push(format!("Mô tả không ghi số cực, tạm lấy {m}"));
            m.to_string()
        });
        let co_ka = matches!(y.loai, Loai::Acb | Loai::Mccb | Loai::Mcb | Loai::Elcb);
        if co_ka && y.ka.is_none() {
            cb.push("Mô tả không ghi khả năng cắt (kA)".into());
        }
        let mut ds = self.loc(y, |t| {
            t.loai == y.loai && t.cuc == cuc && t.dong >= dong && t.dong <= dong * 1.6
                && y.ka.is_none_or(|k| t.icu.is_some_and(|i| i >= k))
                && (y.loai != Loai::Acb || t.keo_ra == y.keo_ra)
                && (!matches!(y.loai, Loai::Mcb | Loai::Rcbo) || t.cong == y.cong.as_deref().unwrap_or("C"))
        });
        if matches!(y.loai, Loai::Rcbo | Loai::Rccb) {
            let ro = y.ma.unwrap_or(30.0);
            if y.ma.is_none() {
                cb.push("Mô tả không ghi dòng rò, tạm lấy 30mA".into());
            }
            ds.retain(|p| p.t.ro == Some(ro));
        }
        if y.loai == Loai::Mccb && ds.iter().any(|p| p.t.khung >= self.khung_mccb) {
            ds.retain(|p| p.t.khung >= self.khung_mccb);
        }
        // ACB: mã nào có thông số riêng trong bảng thông số thì được ưu tiên hơn mã chỉ suy ra từ họ.
        let mo_ho = |p: &SanPham| y.loai == Loai::Acb && !p.t.icu_chac;
        ds.sort_by(|a, b| (a.t.dong, a.t.uu_tien, mo_ho(a), a.gia).partial_cmp(&(b.t.dong, b.t.uu_tien, mo_ho(b), b.gia)).unwrap());
        let nhat = ds.first()?;
        if let (Loai::Acb, Some(k), Some(ics)) = (y.loai, y.ka, nhat.t.ics) {
            if ics < k {
                cb.push(format!("Icu đạt {}kA nhưng Ics chỉ {}kA, kiểm tra yêu cầu của hồ sơ", so_dep(nhat.t.icu.unwrap_or(0.0)), so_dep(ics)));
            }
        }
        if nhat.t.dong > dong {
            cb.push(format!("Không có mã {}A, lấy mức kế trên {}A", so_dep(dong), so_dep(nhat.t.dong)));
        }
        // Giá trong bảng là giá thân máy; phụ kiện kèm theo phải tính riêng.
        if y.loai != Loai::Acb {
            let pk = ["shunt", "cuon cat", "cuon dong", "tiep diem phu", "auxiliary", "motor", "dong co", "tay xoay", "rotary handle", "khoa lien dong", "interlock"];
            if pk.iter().any(|x| y.chuoi.contains(x)) {
                cb.push("Mô tả có kèm phụ kiện, giá này mới là thân máy".into());
            }
        }
        let mut mt = format!("{cuc}, {}A", so_dep(nhat.t.dong));
        if let Some(i) = nhat.t.icu {
            mt += &format!(", Icu {}kA", so_dep(i));
        }
        Some(Chon { ds, canh_bao: cb, mo_ta: mt })
    }

    fn chon(&self, y: &YeuCau) -> Option<Chon<'_>> {
        // Loại có luật riêng mà không ra mã, nhưng khách ghi rõ dòng hàng (ví dụ NXMS): thử dò theo cột thông số.
        self.chon_theo_loai(y).or_else(|| if y.loai == Loai::Khac || !y.dong_hang.is_empty() { self.chon_theo_cot(y) } else { None })
    }

    fn chon_theo_loai(&self, y: &YeuCau) -> Option<Chon<'_>> {
        let mut cb: Vec<String> = vec![];
        let (ds, mo_ta) = match y.loai {
            Loai::Acb | Loai::Mccb | Loai::Mcb | Loai::Rcbo | Loai::Rccb | Loai::Elcb => return self.chon_dong_cat(y),
            Loai::Contactor => {
                let dong = y.dong?;
                let volt = y.volt.filter(|v| [24.0, 110.0, 220.0, 380.0].contains(v)).unwrap_or(220.0);
                if y.cuc.as_deref().is_some_and(|c| c != "3P") {
                    return None;
                }
                let mut ds = self.loc(y, |t| t.loai == Loai::Contactor && t.volt == Some(volt) && t.dong >= dong && t.dong <= dong * 1.6);
                ds.sort_by(|a, b| (a.t.dong, a.gia).partial_cmp(&(b.t.dong, b.gia)).unwrap());
                let d = ds.first()?.t.dong;
                if d > dong {
                    cb.push(format!("Không có mã {}A, lấy mức kế trên {}A", so_dep(dong), so_dep(d)));
                }
                (ds, format!("3P, {}A, cuộn hút {}V", so_dep(d), so_dep(volt)))
            }
            Loai::RoLeNhiet => {
                let (a, b) = y.dai?;
                let lech = |p: &SanPham| p.t.dai.map_or(9.0, |(x, z)| (x - a).abs() / a.max(0.01) + (z - b).abs() / b.max(0.01));
                let mut ds = self.loc(y, |t| t.loai == Loai::RoLeNhiet);
                ds.retain(|p| lech(p) < 0.6);
                ds.sort_by(|p, q| (lech(p), p.gia).partial_cmp(&(lech(q), q.gia)).unwrap());
                let n = ds.first()?;
                let (x, z) = n.t.dai?;
                if lech(n) > 0.001 {
                    cb.push(format!("Không có dải {}-{}A, lấy dải gần nhất {}-{}A", so_dep(a), so_dep(b), so_dep(x), so_dep(z)));
                }
                (ds, format!("dải chỉnh {}-{}A", so_dep(x), so_dep(z)))
            }
            Loai::BienDong => {
                let ts = y.ty_so?;
                // Không có đúng tỷ số thì lấy mức kế trên, vì biến dòng phải chịu được dòng của tủ.
                let mut ds = self.loc(y, |t| t.loai == Loai::BienDong && t.dong >= ts && t.dong <= ts * 1.3);
                let gan = ds.iter().map(|p| p.t.dong).min_by(f64::total_cmp)?;
                ds.retain(|p| p.t.dong == gan);
                if gan > ts { cb.push(format!("Không có biến dòng {}/5A, lấy mức kế trên {}/5A", so_dep(ts), so_dep(gan))) }
                (xep(ds), format!("tỷ số {}/5A", so_dep(gan)))
            }
            Loai::DenBao => {
                let v = y.volt.unwrap_or(220.0);
                if y.mau.is_empty() {
                    cb.push("Mô tả không ghi màu đèn".into());
                }
                (xep(self.loc(y, |t| t.loai == Loai::DenBao && t.volt == Some(v) && (y.mau.is_empty() || y.mau.contains(&t.mau.as_str())))), format!("đèn báo {}V", so_dep(v)))
            }
            Loai::RuotCauChi | Loai::DeCauChi => (xep(self.loc(y, |t| t.loai == y.loai && y.dong.is_none_or(|d| t.dong == d || t.dong == 0.0))), "cầu chì RT28".into()),
            Loai::DongHoDaNang => (xep(self.loc(y, |t| t.loai == Loai::DongHoDaNang)), "đồng hồ đa năng".into()),
            Loai::DongHoDong => {
                let ts = y.ty_so?;
                (xep(self.loc(y, |t| t.loai == Loai::DongHoDong && t.dong == ts)), format!("{}/5A", so_dep(ts)))
            }
            Loai::DongHoAp => {
                let v = y.volt.unwrap_or(500.0);
                (xep(self.loc(y, |t| t.loai == Loai::DongHoAp && t.volt == Some(v))), format!("{}V", so_dep(v)))
            }
            Loai::HenGio => {
                cb.push("Kiểm tra kiểu hẹn giờ và tiếp điểm".into());
                (xep(self.loc(y, |t| t.loai == Loai::HenGio)), "hẹn giờ 24h".into())
            }
            Loai::RoLeDienAp => (xep(self.loc(y, |t| t.loai == Loai::RoLeDienAp)), "bảo vệ quá áp, thấp áp, mất pha".into()),
            Loai::ChongSet => {
                let cuc = y.cuc.clone()?;
                let k = y.ka.unwrap_or(40.0);
                cb.push("Kiểm tra điện áp làm việc của chống sét".into());
                (xep(self.loc(y, |t| t.loai == Loai::ChongSet && t.cuc == cuc && t.icu.is_some_and(|i| i >= k))), format!("{cuc}, {}kA", so_dep(k)))
            }
            Loai::Ats => {
                let dong = y.dong?;
                let cuc = y.cuc.clone().unwrap_or("4P".into());
                cb.push("Kiểm tra kiểu ATS và khả năng cắt".into());
                (xep(self.loc(y, |t| t.loai == Loai::Ats && t.cuc == cuc && t.dong == dong)), format!("{cuc}, {}A", so_dep(dong)))
            }
            Loai::TuBu => {
                let q = y.kvar?;
                cb.push("Kiểm tra điện áp và kiểu tụ".into());
                let mut ds = xep(self.loc(y, |t| t.loai == Loai::TuBu && t.dong == q && t.cuc == "3P" && y.volt.is_none_or(|v| t.volt.is_some_and(|x| x > v - 1.0 && x <= v * 1.15))));
                // Tụ phải chịu được điện áp từ mức yêu cầu trở lên; ưu tiên mức gần nhất.
                if let (Some(v), Some(gan)) = (y.volt, ds.iter().filter_map(|p| p.t.volt).min_by(f64::total_cmp)) {
                    ds.retain(|p| p.t.volt == Some(gan));
                    if gan > v + 1.0 { cb.push(format!("Không có tụ {}V, lấy mức kế trên {}V", so_dep(v), so_dep(gan))) }
                }
                (ds, format!("{} kVAr", so_dep(q)))
            }
            Loai::CauChi | Loai::TuLam | Loai::Khac => return None,
        };
        if ds.is_empty() { None } else { Some(Chon { ds, canh_bao: cb, mo_ta }) }
    }

    /// Cầu chì đủ bộ gồm ruột và đế.
    fn bo_cau_chi(&self, y: &YeuCau) -> Option<(String, i64, String)> {
        let d = y.dong.unwrap_or(2.0);
        let ruot = self.loc(y, |t| t.loai == Loai::RuotCauChi && t.dong == d).into_iter().min_by(|a, b| a.t.khung.total_cmp(&b.t.khung))?;
        let cuc = y.cuc.clone().unwrap_or("1P".into());
        let de = self.loc(y, |t| t.loai == Loai::DeCauChi && t.khung == ruot.t.khung && t.cuc == cuc).into_iter().min_by_key(|p| p.gia)?;
        let n = so(&cuc[..1]) as i64;
        let ma = std::iter::repeat_n(ruot.ma.clone(), n as usize).chain([de.ma.clone()]).collect::<Vec<_>>().join(" + ");
        Some((ma, ruot.gia * n + de.gia, ruot.hang.clone()))
    }

    /// Tự điền mã và giá cho một dòng.
    pub fn tu_dien(&self, mo_ta: &str, ma_co_san: &str, gia_co_san: Option<i64>) -> KetQua {
        let mut k = self.tu_dien_theo_mo_ta(mo_ta, ma_co_san, gia_co_san);
        // Mô tả đòi hãng khác mà chỉ tìm được hàng trong bảng giá thì phải nhắc.
        if ma_co_san.trim().is_empty() && k.don_gia.is_some() && matches!(k.trang_thai.as_str(), "dung" | "can_kiem") {
            let s = bo_dau(mo_ta);
            const HANG: [&str; 16] = ["mitsubishi", "schneider", "abb", "siemens", "ls", "hyundai", "fuji", "hitachi", "panasonic", "eaton", "legrand", "omron", "gelex", "sino", "terasaki", "himel"];
            if let Some(h) = HANG.iter().find(|h| s.split(|c: char| !c.is_alphanumeric()).any(|w| w == **h) && !bo_dau(&k.hang).contains(**h)) {
                let nhac = format!("Mô tả ghi hãng {}, mã này là của {}", h.to_uppercase(), k.hang);
                k.ly_do = if k.trang_thai == "can_kiem" { format!("{nhac}. {}", k.ly_do) } else { nhac };
                k.trang_thai = "can_kiem".into();
            }
        }
        k
    }

    fn tu_dien_theo_mo_ta(&self, mo_ta: &str, ma_co_san: &str, gia_co_san: Option<i64>) -> KetQua {
        let ma_co_san = ma_co_san.trim();
        if !ma_co_san.is_empty() {
            if let Some((g, h)) = self.gia_theo_ma(ma_co_san) {
                return KetQua { ma: ma_co_san.into(), hang: h, don_gia: Some(g), trang_thai: "dung".into(), ly_do: "Theo mã ghi sẵn trong biểu".into() };
            }
        }
        if let Some(n) = self.ghi_nho.get(&khoa(mo_ta)).or_else(|| self.ghi_nho.get(self.nho_long.get(&khoa_long(mo_ta))?.as_ref()?)) {
            let gia = self.gia_theo_ma(&n.ma).map(|x| x.0).or(n.gia);
            if gia.is_none() {
                // Ghi nhớ còn để trống cả mã lẫn giá thì chưa quyết định được gì, vẫn dò bảng giá như thường.
                let k = if n.ma.is_empty() { self.do_bang_gia(mo_ta) } else { KetQua::default() };
                if k.don_gia.is_some() { return k }
                return KetQua { ma: n.ma.clone(), hang: n.hang.clone(), don_gia: None, trang_thai: "chua".into(), ly_do: "Có trong Ghi nhớ nhưng chưa điền giá".into() };
            }
            return KetQua { ma: n.ma.clone(), hang: n.hang.clone(), don_gia: gia, trang_thai: "nho".into(), ly_do: "Theo lựa chọn đã ghi nhớ".into() };
        }
        if !ma_co_san.is_empty() || gia_co_san.is_some() {
            return KetQua {
                ma: ma_co_san.into(), hang: String::new(), don_gia: gia_co_san,
                trang_thai: if gia_co_san.is_some() { "can_kiem" } else { "chua" }.into(),
                ly_do: if self.theo_ma.contains_key(&chuan_ma(ma_co_san)) { "Mã này có trong bảng giá nhưng chưa có giá" } else if ma_co_san.is_empty() { "Giá lấy từ tệp, không đối chiếu được với bảng giá" } else { "Mã này không có trong bảng giá" }.into(),
            };
        }
        self.do_bang_gia(mo_ta)
    }

    fn do_bang_gia(&self, mo_ta: &str) -> KetQua {
        if let Some(p) = self.ma_trong_mo_ta(mo_ta) {
            let co = p.gia > 0;
            return KetQua {
                ma: p.ma.clone(), hang: p.hang.clone(), don_gia: co.then_some(p.gia), trang_thai: if co { "dung" } else { "chua" }.into(),
                ly_do: if co { "Mô tả có ghi sẵn mã hàng" } else { "Mã này có trong bảng giá nhưng chưa có giá" }.into(),
            };
        }
        let y = self.hieu(mo_ta);
        let xong = |ma: String, hang: String, gia: i64, cb: &[String], ly: String| KetQua {
            ma, hang, don_gia: Some(gia),
            trang_thai: if cb.is_empty() { "dung" } else { "can_kiem" }.into(),
            ly_do: if cb.is_empty() { ly } else { cb.join(". ") },
        };
        if y.loai == Loai::CauChi {
            if let Some((ma, g, h)) = self.bo_cau_chi(&y) {
                let cb = if y.dong.is_none() { vec!["Mô tả không ghi dòng cầu chì, tạm lấy ruột 2A và đế 1P".to_string()] } else { vec![] };
                return xong(ma, h, g, &cb, "Bộ gồm ruột và đế".into());
            }
        }
        if y.loai == Loai::DenBao {
            if let Some(c) = self.chon(&y) {
                // Mỗi màu một mã; giá là trung bình các màu.
                let ds: Vec<_> = y.mau.iter().filter_map(|m| c.ds.iter().find(|p| p.t.mau == *m)).collect();
                if ds.len() == y.mau.len() && ds.len() > 1 {
                    let ma = ds.iter().map(|p| p.ma.as_str()).collect::<Vec<_>>().join(" | ");
                    if let Some((g, h)) = self.gia_theo_ma(&ma) {
                        return xong(ma, h, g, &[], "Đèn báo 220V, mỗi màu một mã".into());
                    }
                }
            }
        }
        match self.chon(&y) {
            Some(c) => {
                let p = c.ds[0];
                let ly = if c.ds.len() > 1 { format!("Khớp {}; ưu tiên trong {} mã phù hợp", c.mo_ta, c.ds.len()) } else { format!("Khớp {}", c.mo_ta) };
                xong(p.ma.clone(), p.hang.clone(), p.gia, &c.canh_bao, ly)
            }
            None => KetQua {
                trang_thai: "chua".into(),
                ly_do: self.vi_sao(&y),
                ..Default::default()
            },
        }
    }

    fn goi_y_tu(p: &SanPham) -> GoiY {
        GoiY { ma: p.ma.clone(), hang: p.hang.clone(), gia: p.gia, nhom: p.nhom.clone(), quy_cach: crate::thong_so::ghep(&p.ts) }
    }

    /// Các mã để người dùng chọn thay thế.
    pub fn goi_y(&self, mo_ta: &str) -> Vec<GoiY> {
        let y = self.hieu(mo_ta);
        let mut ra: Vec<GoiY> = vec![];
        if y.loai == Loai::CauChi {
            if let Some((ma, gia, hang)) = self.bo_cau_chi(&y) {
                ra.push(GoiY { ma, hang, gia, nhom: "Fuse".into(), quy_cach: "Bộ gồm ruột và đế".into() });
            }
        }
        if let Some(c) = self.chon(&y) {
            ra.extend(c.ds.into_iter().take(40).map(Self::goi_y_tu));
        }
        if y.loai == Loai::Mccb {
            // Gợi ý thêm cả khung nhỏ vì thường rẻ hơn.
            if let (Some(d), Some(cuc)) = (y.dong, y.cuc.as_ref()) {
                let mut nho = self.loc(&y, |t| t.loai == Loai::Mccb && &t.cuc == cuc && t.dong == d && t.khung < self.khung_mccb && y.ka.is_none_or(|k| t.icu.is_some_and(|i| i >= k)));
                nho.sort_by_key(|p| p.gia);
                ra.extend(nho.into_iter().map(Self::goi_y_tu));
            }
        }
        if ra.is_empty() && y.loai != Loai::TuLam {
            let tu: Vec<&str> = y.chuoi.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).collect();
            let mut diem: Vec<(usize, &SanPham)> = self.sp.iter().filter(|p| p.gia > 0)
                .map(|p| (tu.iter().filter(|w| p.tim.contains(**w)).count(), p))
                .filter(|x| x.0 >= 2).collect();
            diem.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1.gia));
            ra.extend(diem.into_iter().take(25).map(|x| Self::goi_y_tu(x.1)));
        }
        ra
    }

    pub fn tim(&self, q: &str, nhom: &str) -> Vec<&SanPham> {
        let q = bo_dau(q);
        let tu: Vec<&str> = q.split_whitespace().collect();
        self.sp.iter().filter(|p| (nhom.is_empty() || p.nhom == nhom) && tu.iter().all(|w| p.tim.contains(w))).collect()
    }
}
