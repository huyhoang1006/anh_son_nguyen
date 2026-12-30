//! Kiểm tra trên dữ liệu thật trong du_lieu_goc (bỏ qua nếu thư mục này không có).

use crate::{csdl, doc_excel, khop::Kho};
use std::path::Path;

fn kho_that() -> Option<(rusqlite::Connection, Kho)> {
    let goc = Path::new("du_lieu_goc");
    if !goc.join("bang_gia.xlsx").is_file() {
        return None;
    }
    let mut c = csdl::mo(Path::new(":memory:")).unwrap();
    csdl::nap_lan_dau(&mut c, goc).unwrap();
    csdl::hoc_gia_tay_lan_dau(&mut c, goc).unwrap();
    let k = csdl::tai_kho(&c).unwrap();
    Some((c, k))
}

/// Các mã anh Sơn đã tự chọn trong báo giá MSB cũ phải được phần mềm chọn lại y hệt.
#[test]
fn chon_dung_nhu_bao_gia_cu() {
    let Some((_, k)) = kho_that() else { return };
    let b = doc_excel::doc_bieu(std::fs::read("du_lieu_goc/bao_gia_mau.xlsx").unwrap(), Some("BOM-MSB")).unwrap();
    let mut n = 0;
    for d in b.tu[0].dong.iter().filter(|d| d.mo_ta.contains("MCCB") || d.mo_ta.starts_with("ACB")) {
        let r = k.tu_dien(&d.mo_ta, "", None);
        assert_eq!(r.ma, d.ma, "{}", d.mo_ta);
        assert!((r.don_gia.unwrap() - d.don_gia.unwrap()).abs() < 1000, "{} {:?} {:?}", d.mo_ta, r.don_gia, d.don_gia);
        n += 1;
    }
    assert_eq!(n, 11);
}

#[test]
fn doc_bieu_yeu_cau() {
    let Some((_, k)) = kho_that() else { return };
    let b = doc_excel::doc_bieu(std::fs::read("du_lieu_goc/bao_gia_mau.xlsx").unwrap(), None).unwrap();
    assert_eq!(b.trang, "BAISHENG-PT");
    assert_eq!(b.tu.len(), 25);
    let mut da = std::collections::BTreeSet::new();
    for d in b.tu.iter().flat_map(|t| &t.dong).filter(|d| !d.la_nhom) {
        let r = k.tu_dien(&d.mo_ta, &d.ma, d.don_gia);
        if da.insert(crate::khop::khoa(&d.mo_ta)) {
            println!("{:<9} {:<48.48} | {:<60.60} | {:>12} | {}", r.trang_thai, d.mo_ta.replace('\n', " "), r.ma, r.don_gia.map(|x| x.to_string()).unwrap_or_default(), r.ly_do);
        }
    }
}

#[test]
fn hieu_nhieu_cach_viet() {
    let Some((_, k)) = kho_that() else { return };
    for (mt, ma) in [
        ("Aptomat khối 3 pha 100A 25kA", "NXM-125S/3300 100A"),
        ("Áp tô mát tép 1 cực 20A 6kA", "NXB-63 1P C20 6kA"),
        ("MCB 1P C16 10kA", "NXB-63H 1P C16 10kA"),
        ("MCB 3P D32A 6kA", "NXB-63 3P D32 6kA"),
        ("MCB 2P 100A 10kA", "NXB-125 2P C100"),
        ("MCCB 4P 630A 50kA", "NXM-630S/4300B 630A"),
        ("MCCB 3P 250AF/200AT 36kA", "NXM-250S/3300 200A"),
        ("Khởi động từ 3P 32A 220V", "NXC-32 220V 50/60Hz"),
        ("Rơ le nhiệt 7-10A", "NXR-25 7-10A"),
        ("RCBO 1P+N 20A 30mA 6kA", "NXBLE-32 1P+N C20 30mA 6kA"),
        ("ACB 3P 2500A 80kA kéo ra", "NXA32N25-MD3-AC220/230/240TP"),
    ] {
        assert_eq!(k.tu_dien(mt, "", None).ma, ma, "{mt}");
    }
    // Ghi nhớ khớp cả khi gõ khác thứ tự, thêm dấu phẩy, tách đơn vị; nhưng không khớp nhầm.
    {
        let nho = |ds: &[(&str, &str)]| Kho::tao(vec![], ds.iter().map(|(m, ma)| (crate::khop::khoa(m), crate::khop::GhiNho { ma: ma.to_string(), hang: String::new(), gia: Some(1000) })).collect(), 125.0);
        let n = nho(&[("MCCB 3P 400A 36kA", "RIENG"), ("Bộ chuyển vào 100A ra 50A", "BO"), ("MCB 1P 20A", "X"), ("20A MCB 1P", "Y")]);
        for mt in ["mccb 3p 400a 36ka", "36kA MCCB 400A 3P", "MCCB 3P, 400A, 36 kA"] {
            assert_eq!(n.tu_dien(mt, "", None).ma, "RIENG", "{mt}");
        }
        for mt in ["MCCB 3P 400A 50kA", "MCCB 4P 400A 36kA", "Bộ chuyển vào 50A ra 100A", "1P MCB 20A"] {
            assert_eq!(n.tu_dien(mt, "", None).ma, "", "{mt}");
        }
        assert_eq!(n.tu_dien("MCB 1P 20A", "", None).ma, "X");
    }
    // Giá nhập tay trong báo giá cũ mà bảng giá không có thì nằm trong Ghi nhớ.
    for (mt, ma, tt) in [("Cầu chì hạ thế", "NRT28+RT28 -2A", "nho"), ("Biến dòng điện 1200/5A", "", "nho"), ("MCCB 3P 400A 36kA Mitsubishi", "NF400-CW 3P 400A", "nho"), ("Mitsubishi MCCB 36kA 3P 400A", "NF400-CW 3P 400A", "nho"), ("MCCB 3P 400A 36kA", "NXM-400S/3300 400A", "dung")] {
        let r = k.tu_dien(mt, "", None);
        assert_eq!((r.ma.as_str(), r.trang_thai.as_str(), r.don_gia.is_some()), (ma, tt, true), "{mt}");
    }
    // Món chưa có giá cũng nằm trong Ghi nhớ, giá để trống.
    let vo = k.tu_dien("Vỏ tủ điện:\n- Kích thước: C1800xR800xS450mm\n- Tủ trong nhà, hai lớp cánh, form 1\n- Độ dày tôn 1.5/2 mm\n- Sơn tĩnh điện màu RAL7032", "", None);
    assert_eq!((vo.don_gia, vo.trang_thai.as_str(), vo.ly_do.contains("Ghi nhớ")), (None, "chua", true));
    assert_eq!(k.tu_dien("MCCB 3P 250A 36kA Mitsubishi", "", None).trang_thai, "can_kiem");
    // Gõ tay ngắn gọn, thứ tự tùy ý, có tên dòng hàng hoặc mã hàng.
    for (mt, ma) in [
        ("MCCB 3P 630A 50kA", "NXM-630S/3300 630A"),
        ("50ka 3p mccb 630 a", "NXM-630S/3300 630A"),
        ("MCB 3P 32A 10kA D", "NXB-63H 3P D32 10kA"),
        ("NXM 3P 630A 50kA", "NXM-630S/3300 630A"),
        ("MCB NB1 2P 20A 6kA", "NB1-63 2P C20 6kA DB"),
        ("MCCB NXMS 3P 250A", "NXMS-250F/3300 250A"),
        ("Aptomat NXM-630S/3300 630A", "NXM-630S/3300 630A"),
        ("NVF5 7.5kW 380V", "NVF5-7.5/TS4-B"),
        ("Tụ bù NWC5 25kVAr 440V", "NWC5 0.45-25-3"),
        ("Isolator 3P 100A", "NH40-100/3"),
        ("AFDD 2P 16A 30mA", "NB4LE-AFD 2P C16 Type A 30mA"),
    ] {
        assert_eq!(k.tu_dien(mt, "", None).ma, ma, "{mt}");
    }
    // Có giá nhưng phải nhắc người dùng kiểm lại.
    for mt in ["MCCB 3P 630A", "MCCB 3P 630A 50kA + shunt trip", "Biến tần 7.5kW 380V", "Đèn báo 220V", "Tụ bù 25kVAr 440V"] {
        assert_eq!(k.tu_dien(mt, "", None).trang_thai, "can_kiem", "{mt}");
    }
    // Không được đoán bừa khi không có thông tin.
    for mt in ["MCCB 3P 630 50", "MCCB NXMS 3P 630A 200kA", "Biến tần", "Timer 220V", "Nút nhấn đỏ", "Quạt hút 220V", "Cáp 4x16", "NA8-2500H-1000M/3 MO-WD 230VAC", "MCCB 3P", "Bộ điều khiển trung tâm XYZ", "MCCB 3P 100A 200kA", "Contactor 4P 25A"] {
        assert_eq!(k.tu_dien(mt, "", None).don_gia, None, "{mt}");
    }
}

/// Thông số phải tách đúng cột, và mã mà tệp thông số bỏ sót vẫn có giá trị đọc từ tên mã.
#[test]
fn tach_cot_thong_so() {
    let Some((_, k)) = kho_that() else { return };
    let lay = |ma: &str, c: &str| crate::thong_so::lay(&k.sp.iter().find(|p| p.ma == ma).unwrap_or_else(|| panic!("{ma}")).ts, c).unwrap_or("").to_string();
    let hang = |ma: &str| ["Pole", "Current (A)", "Icu (kA)", "Ics (kA)", "Type", "Operation"].map(|c| lay(ma, c)).join("|");
    assert_eq!(hang("NXA16N06-MD3-AC220/230/240TP"), "3P|630|50|42|Drawout|Motor");
    assert_eq!(hang("NXA20N20-MD4-AC220/230/240TP"), "4P|2000|80|50|Drawout|Motor");
    assert_eq!(hang("NXA16N10-PF4-AC220/230/240TP"), "4P|1000|50|42|Fixed|Motor"); // không có trong tệp thông số
    assert_eq!(hang("NXM-125S/3300 100A"), "3P|100|25|15||");
    assert_eq!(lay("NXB-63H 1P B10 10kA", "Curve"), "B");
    assert_eq!(lay("NXC-32 380V 50/60Hz", "Control Voltage"), "380V");
    let mut dem: std::collections::BTreeMap<&str, (usize, usize, usize)> = Default::default();
    for p in &k.sp {
        let d = dem.entry(&p.nhom).or_default();
        d.0 += 1; d.1 += usize::from(!p.ts.is_empty()); d.2 += usize::from(!p.quy_cach.is_empty());
    }
    for (n, d) in dem { println!("{n}: {} mã, trước có thông số {}, nay {}", d.0, d.2, d.1) }
}

/// Ảnh trong tệp thông số phải về đúng mã; gắn lại lần nữa không bị nhân đôi; xóa hết thì tệp trên ổ đĩa cũng mất.
#[test]
fn anh_thiet_bi() {
    let Some((mut c, _)) = kho_that() else { return };
    let dl = std::env::temp_dir().join(format!("bgtd_{}", std::process::id()));
    let b = std::fs::read("du_lieu_goc/thong_so.xlsx").unwrap();
    let (ds, bo) = crate::anh_excel::doc(&b);
    assert_eq!((ds.len(), bo), (41, 5)); // 41 ảnh có dòng (một ảnh bị chép hai lần), 5 ảnh ghép nhóm
    crate::tep::gan_anh(&mut c, &dl, &ds, true).unwrap();
    crate::tep::gan_anh(&mut c, &dl, &ds, true).unwrap();
    let n = |q: &str| c.query_row(q, [], |r| r.get::<_, i64>(0)).unwrap();
    println!("ảnh đã gắn: {}", n("SELECT count(*) FROM tep"));
    assert_eq!(n("SELECT count(*) FROM tep t JOIN vat_tu v ON v.id=t.vat_tu_id WHERE v.ma='YBLX-ME/8104'"), 1);
    assert_eq!(n("SELECT count(*) FROM (SELECT vat_tu_id FROM tep GROUP BY 1 HAVING count(*)>1)"), 0);
    c.execute("DELETE FROM tep", []).unwrap();
    crate::tep::don(&c, &dl).unwrap();
    assert_eq!(std::fs::read_dir(crate::tep::thu_muc(&dl)).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(dl);
}

/// Tên trang phải giống tệp của Chint; NA8 có mặt nhưng chưa có giá và không bao giờ được tự chọn.
#[test]
fn chia_trang_nhu_chint() {
    let Some((_, k)) = kho_that() else { return };
    let mut dem: std::collections::BTreeMap<(usize, &str), usize> = Default::default();
    for p in &k.sp { *dem.entry((crate::thong_so::thu_tu_trang(&p.trang), &p.trang)).or_default() += 1 }
    println!("la: {:?}", k.sp.iter().filter(|p| p.gia == 0 && p.dong_sp != "NA8").map(|p| &p.ma).collect::<Vec<_>>());
    println!("trang: {:?}", dem.iter().map(|(k, v)| format!("{} {v}", k.1)).collect::<Vec<_>>());
    let so = |t: &str| k.sp.iter().filter(|p| p.trang == t).count();
    assert_eq!((so("NXA ACB"), so("NA8 ACB")), (938, 248));
    for t in ["NXM MCCB", "NXMLE ELCB", "NM8N MCCB", "MCB", "RCCB", "RCBO", "AFDD", "SPD", "NCH8 CONTACTOR", "NXC CONTACTOR", "NXCC CAPACITOR CONTACTOR", "NVF5 VFD", "NDK Transformer", "Current Transformer", "Limit switch"] {
        assert!(so(t) > 0, "{t}");
    }
    let na8 = "NA8-2500H-1000M/3 MO-WD 230VAC";
    assert_eq!(k.sp.iter().find(|p| p.ma == na8).unwrap().gia, 0);
    assert_eq!(k.gia_theo_ma(na8), None);
    assert_eq!(k.tu_dien("ACB 3P 1000A 85kA", na8, None).don_gia, None);
}
