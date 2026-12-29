//! Xuất báo giá ra Excel theo mẫu của công ty: trang bìa và trang chi tiết vật tư.

use crate::chu_so::doc_tien;
use crate::tinh::BaoGiaDu;
use rust_xlsxwriter::*;
use serde_json::Value;

type Kq<T> = std::result::Result<T, XlsxError>;

fn chu(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

pub fn ngay_viet(iso: &str) -> String {
    let p: Vec<&str> = iso.split('-').collect();
    if p.len() == 3 { format!("{}/{}/{}", p[2], p[1], p[0]) } else { iso.into() }
}

fn so_gon(x: f64) -> String {
    if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") }
}

pub struct TuyChon<'a> {
    /// Bản đầy đủ có giá vốn; bản review (gửi khách) chỉ có giá bán theo tủ.
    pub noi_bo: bool,
    pub qr: Option<&'a [u8]>,
    pub dau_ky: Option<&'a [u8]>,
    pub dau_trang: Option<&'a [u8]>,
}

pub fn xuat(bg: &BaoGiaDu, cd: &Value, tc: &TuyChon) -> Kq<Vec<u8>> {
    let mut wb = Workbook::new();
    wb.set_properties(&DocProperties::new().set_title(&format!("Báo giá {}", bg.so)).set_company(chu(cd, "cong_ty")));
    let ten_ct = "Chi tiết";
    {
        let mut bia = Worksheet::new();
        bia.set_name("Báo giá")?;
        let mut ct = Worksheet::new();
        ct.set_name(ten_ct)?;
        let vt = trang_chi_tiet(&mut ct, bg, cd, tc)?;
        trang_bia(&mut bia, bg, cd, tc, ten_ct, vt)?;
        wb.push_worksheet(bia);
        wb.push_worksheet(ct);
    }
    wb.save_to_buffer()
}

fn trang_chi_tiet(s: &mut Worksheet, bg: &BaoGiaDu, cd: &Value, tc: &TuyChon) -> Kq<(u32, u16)> {
    let co = |b: bool| {
        let f = Format::new().set_font_name("Times New Roman").set_font_size(10).set_border(FormatBorder::Thin)
            .set_align(FormatAlign::VerticalCenter).set_text_wrap();
        if b { f.set_bold() } else { f }
    };
    let xanh = Color::RGB(0x8EA9DB);
    let vang = Color::Yellow;
    let tien = "#,##0;-#,##0;0";
    let giua = |f: Format| f.set_align(FormatAlign::Center);

    // Bản gửi khách không có hai cột giá vốn.
    let mut cot: Vec<(&str, f64)> = vec![("STT", 6.0), ("Thiết bị, tính năng kỹ thuật", 42.0), ("Mã hàng", 34.0), ("Hãng sản xuất", 15.0), ("Đơn vị", 8.0), ("Số lượng", 9.0)];
    if tc.noi_bo {
        cot.push(("Giá vốn", 14.0));
        cot.push(("Thành tiền vốn", 15.0));
    }
    cot.extend([("Đơn giá", 15.0), ("Thành tiền", 16.0), ("Ghi chú", 24.0)]);
    let cuoi = cot.len() as u16 - 1;
    let (c_ban, c_tt) = (cuoi - 2, cuoi - 1);
    for (i, (_, w)) in cot.iter().enumerate() {
        s.set_column_width(i as u16, *w)?;
    }
    let td = Format::new().set_font_name("Times New Roman").set_font_size(14).set_bold().set_align(FormatAlign::Center).set_align(FormatAlign::VerticalCenter).set_text_wrap();
    s.merge_range(0, 0, 0, cuoi, &bg.tieu_de, &td)?;
    s.set_row_height(0, 24)?;
    for (i, (t, _)) in cot.iter().enumerate() {
        s.write_with_format(2, i as u16, *t, &giua(co(true)).set_background_color(xanh))?;
    }
    s.set_row_height(2, 28)?;
    s.set_freeze_panes(3, 0)?;
    s.set_repeat_rows(0, 2)?;

    let lam_tron = cd["lam_tron"].as_i64().unwrap_or(1000).max(1);
    let so_0 = (lam_tron as f64).log10().round() as i32;
    let mut r = 3u32;
    let mut dong_tu = vec![];
    for (i, t) in bg.tu.iter().enumerate() {
        let dau = r;
        dong_tu.push(dau + 1);
        let f = |b: bool| co(b).set_background_color(vang);
        s.write_with_format(r, 0, i as u32 + 1, &giua(f(true)))?;
        s.write_with_format(r, 1, &t.ten, &f(true))?;
        s.write_with_format(r, 2, &t.ma, &f(false))?;
        s.write_with_format(r, 3, &t.hang, &giua(f(true)))?;
        s.write_with_format(r, 4, &t.don_vi, &giua(f(true)))?;
        s.write_with_format(r, 5, t.so_luong, &giua(f(true)))?;
        let ft = f(true).set_num_format(tien).set_align(FormatAlign::Right);
        let het = dau + t.dong.len() as u32;
        if tc.noi_bo {
            let ct = if t.dong.is_empty() { "=0".to_string() } else { format!("=SUM(H{}:H{})", dau + 2, het + 1) };
            s.write_formula_with_format(r, 6, Formula::new(ct).set_result(t.gia_von.to_string()), &ft)?;
            s.write_formula_with_format(r, 7, Formula::new(format!("=G{0}*F{0}", r + 1)).set_result((t.gia_von as f64 * t.so_luong).to_string()), &ft)?;
            s.write_formula_with_format(r, c_ban, Formula::new(format!("=ROUND(G{}*{},{})", r + 1, t.he_so_dung, -so_0)).set_result(t.don_gia_ban.to_string()), &ft)?;
        } else {
            s.write_with_format(r, c_ban, t.don_gia_ban, &ft)?;
        }
        let cb = column_number_to_name(c_ban);
        s.write_formula_with_format(r, c_tt, Formula::new(format!("={cb}{0}*F{0}", r + 1)).set_result(t.thanh_tien.to_string()), &ft)?;
        s.write_with_format(r, cuoi, &t.ghi_chu, &f(false))?;
        r += 1;
        for d in &t.dong {
            s.write_blank(r, 0, &co(false))?;
            s.write_with_format(r, 1, &d.mo_ta, &co(d.la_nhom))?;
            if d.la_nhom {
                for c in 2..=cuoi {
                    s.write_blank(r, c, &co(false))?;
                }
            } else {
                s.write_with_format(r, 2, &d.ma, &co(false))?;
                s.write_with_format(r, 3, &d.hang, &giua(co(false)))?;
                s.write_with_format(r, 4, &d.don_vi, &giua(co(false)))?;
                s.write_with_format(r, 5, d.so_luong, &giua(co(false)))?;
                if tc.noi_bo {
                    let f = co(false).set_num_format(tien).set_align(FormatAlign::Right);
                    match d.don_gia {
                        Some(g) => s.write_with_format(r, 6, g, &f)?,
                        None => s.write_with_format(r, 6, "Chưa có giá", &f.clone().set_font_color(Color::Red))?,
                    };
                    // N() để dòng chưa có giá không làm hỏng phép cộng.
                    s.write_formula_with_format(r, 7, Formula::new(format!("=N(G{0})*F{0}", r + 1)).set_result((d.don_gia.unwrap_or(0) as f64 * d.so_luong).to_string()), &f)?;
                }
                s.write_blank(r, c_ban, &co(false))?;
                s.write_blank(r, c_tt, &co(false))?;
                s.write_with_format(r, cuoi, &d.ghi_chu, &co(false))?;
            }
            // Ước lượng chiều cao dòng để không bị khuất chữ.
            let hang = |x: &str, rong: usize| x.lines().map(|l| l.chars().count().div_ceil(rong).max(1)).sum::<usize>().max(1);
            let n = hang(&d.mo_ta, 44).max(hang(&d.ma, 34)).max(hang(&d.ghi_chu, 25));
            s.set_row_height(r, 13.5 * n as f64 + 1.5)?;
            r += 1;
        }
    }
    // Ba dòng tổng.
    let ct = column_number_to_name(c_tt);
    let tong_ct = if dong_tu.is_empty() { "=0".into() } else { format!("=SUMIF(A4:A{r},\">0\",{ct}4:{ct}{r})") };
    let dt = r;
    let ds = [
        ("Tổng giá trị hàng hóa".to_string(), tong_ct, bg.tong),
        (format!("Thuế VAT {}%", so_gon(bg.vat)), format!("=ROUND({ct}{}*{}%,0)", dt + 1, bg.vat), bg.tien_vat),
        ("Tổng cộng (Đã bao gồm thuế)".to_string(), format!("={ct}{}+{ct}{}", dt + 1, dt + 2), bg.tong_cong),
    ];
    for (i, (t, f, kq)) in ds.iter().enumerate() {
        let r = dt + i as u32;
        s.merge_range(r, 0, r, c_ban, t, &co(true).set_align(FormatAlign::Right))?;
        s.write_formula_with_format(r, c_tt, Formula::new(f).set_result(kq.to_string()), &co(true).set_num_format(tien).set_align(FormatAlign::Right))?;
        s.write_blank(r, cuoi, &co(false))?;
        s.set_row_height(r, 18)?;
    }
    s.set_landscape().set_paper_size(9).set_print_fit_to_pages(1, 0).set_margins(0.4, 0.4, 0.5, 0.5, 0.3, 0.3);
    s.set_footer("&CTrang &P/&N");
    Ok((dt, c_tt))
}

fn trang_bia(s: &mut Worksheet, bg: &BaoGiaDu, cd: &Value, tc: &TuyChon, ten_ct: &str, vt: (u32, u16)) -> Kq<()> {
    let co = || Format::new().set_font_name("Times New Roman").set_font_size(11).set_align(FormatAlign::VerticalCenter);
    for (i, w) in [5.3, 20.4, 22.4, 12.8, 9.2, 6.7, 6.5, 12.0, 15.5, 6.3, 20.0].iter().enumerate() {
        s.set_column_width(i as u16, *w)?;
    }
    let dam = co().set_bold();
    let ndam = co().set_bold().set_italic();
    let k = &bg.khach;
    s.merge_range(0, 0, 0, 10, "BẢNG BÁO GIÁ", &co().set_bold().set_font_size(18).set_align(FormatAlign::Center))?;
    s.set_row_height(0, 28)?;
    let trai = [
        ("Kính gửi:", chu(k, "ten")), ("Đại diện:", chu(k, "dai_dien")), ("Địa chỉ:", chu(k, "dia_chi")), ("Email:", chu(k, "email")),
        ("", String::new()),
        ("Chúng tôi:", chu(cd, "cong_ty")), ("Đại diện báo giá:", chu(cd, "dai_dien")), ("Email:", chu(cd, "email")),
    ];
    let phai = [
        format!("MST: {}", chu(k, "mst")), format!("No.: {}", bg.so), format!("Ngày: {}", ngay_viet(&bg.ngay)), format!("SĐT: {}", chu(k, "sdt")),
        String::new(),
        format!("MST: {}", chu(cd, "mst")), format!("Chức vụ: {}", chu(cd, "chuc_vu")), format!("SĐT: {}", chu(cd, "sdt")),
    ];
    for i in 0..8 {
        let r = i as u32 + 1;
        if trai[i].0.is_empty() { continue }
        s.merge_range(r, 0, r, 1, trai[i].0, &ndam)?;
        s.merge_range(r, 2, r, 7, &trai[i].1, &dam.clone().set_text_wrap())?;
        s.merge_range(r, 8, r, 10, &phai[i], &ndam)?;
        let n = trai[i].1.chars().count().div_ceil(62).max(1);
        s.set_row_height(r, 16.0 * n as f64)?;
    }
    let mut r = 10u32;
    let loi = chu(cd, "loi_chao");
    if !loi.is_empty() {
        s.merge_range(r, 0, r, 10, &loi, &co().set_italic().set_text_wrap())?;
        let n: usize = loi.lines().map(|l| l.chars().count().div_ceil(118).max(1)).sum();
        s.set_row_height(r, 15.5 * n as f64 + 4.0)?;
        r += 2;
    }
    let gach = co().set_bold().set_italic().set_underline(FormatUnderline::Single);
    s.write_with_format(r, 0, "CÁC ĐIỀU KHOẢN THƯƠNG MẠI:", &gach)?;
    r += 1;
    for (i, d) in cd["dieu_khoan"].as_array().into_iter().flatten().enumerate() {
        let nd = chu(d, "noi_dung");
        s.merge_range(r, 0, r, 1, &format!("{}. {}:", i + 1, chu(d, "ten").trim_end_matches(':')), &ndam)?;
        s.merge_range(r, 2, r, 10, &nd, &co().set_text_wrap())?;
        let n: usize = nd.lines().map(|l| l.chars().count().div_ceil(95).max(1)).sum::<usize>().max(1);
        s.set_row_height(r, 15.5 * n as f64)?;
        r += 1;
    }
    r += 1;
    s.write_with_format(r, 0, "GIÁ TRỊ BÁO GIÁ:", &gach)?;
    r += 2;
    let khung = |f: Format| f.set_border(FormatBorder::Thin);
    let c = column_number_to_name(vt.1);
    let ds = [
        ("Tổng giá trị hàng hóa".to_string(), bg.tong), (format!("Thuế VAT {}%", so_gon(bg.vat)), bg.tien_vat), ("Tổng cộng (Đã bao gồm thuế)".to_string(), bg.tong_cong),
    ];
    for (i, (t, kq)) in ds.iter().enumerate() {
        s.merge_range(r, 1, r, 6, t, &khung(dam.clone()).set_align(FormatAlign::Center))?;
        s.write_with_format(r, 7, "VNĐ", &khung(co()).set_align(FormatAlign::Center))?;
        s.merge_range(r, 8, r, 9, "", &khung(dam.clone()).set_num_format("#,##0").set_align(FormatAlign::Right))?;
        s.write_formula_with_format(r, 8, Formula::new(format!("='{ten_ct}'!{c}{}", vt.0 + 1 + i as u32)).set_result(kq.to_string()), &khung(dam.clone()).set_num_format("#,##0").set_align(FormatAlign::Right))?;
        s.set_row_height(r, 20)?;
        r += 1;
    }
    let bc = format!("(Bằng chữ: {})", doc_tien(bg.tong_cong));
    s.merge_range(r, 1, r, 10, &bc, &ndam.clone().set_text_wrap())?;
    s.set_row_height(r, if bc.chars().count() > 105 { 32 } else { 18 })?;
    r += 2;
    if let Some(b) = tc.qr {
        s.merge_range(r, 0, r, 10, "Tài liệu về thiết bị vui lòng quét mã QR bên dưới để xem!", &ndam)?;
        r += 1;
        s.insert_image(r, 0, &Image::new_from_buffer(b)?.set_scale_to_size(74, 78, true).set_alt_text("Mã QR tài liệu thiết bị"))?;
    }
    let luu_y: Vec<String> = cd["luu_y"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).filter(|x| !x.is_empty()).map(String::from).collect();
    for (i, x) in luu_y.iter().enumerate() {
        if i == 0 {
            s.write_with_format(r, 1, "Lưu ý:", &ndam.clone().set_align(FormatAlign::Right))?;
        }
        s.merge_range(r, 2, r, 10, &format!("- {x}"), &co().set_text_wrap())?;
        s.set_row_height(r, 15.5 * x.chars().count().div_ceil(93).max(1) as f64)?;
        r += 1;
    }
    r += 4u32.saturating_sub(luu_y.len() as u32) + 1;
    s.merge_range(r, 0, r, 10, "Mong sớm nhận được thông tin từ quý Khách hàng! Trân trọng!", &dam.clone().set_align(FormatAlign::Center))?;
    r += 2;
    s.merge_range(r, 1, r, 3, "XÁC NHẬN ĐẶT HÀNG", &dam.clone().set_align(FormatAlign::Center))?;
    s.merge_range(r, 5, r, 10, &chu(cd, "cong_ty").to_uppercase(), &dam.clone().set_align(FormatAlign::Center).set_text_wrap())?;
    s.set_row_height(r, 30)?;
    r += 1;
    if let Some(b) = tc.dau_ky {
        s.insert_image_with_offset(r, 5, &Image::new_from_buffer(b)?.set_scale_to_size(370, 190, true).set_alt_text("Dấu và chữ ký"), 10, 2)?;
    }
    r += 11;
    s.set_print_area(0, 0, r, 10)?;
    s.set_portrait().set_paper_size(9).set_print_fit_to_pages(1, 1);
    if let Some(b) = tc.dau_trang {
        s.set_header("&C&[Picture]");
        s.set_header_image(&Image::new_from_buffer(b)?.set_scale_to_size(700, 97, true), HeaderImagePosition::Center)?;
        s.set_margins(0.45, 0.25, 1.4, 0.3, 0.3, 0.2);
    } else {
        s.set_margins(0.4, 0.4, 0.4, 0.4, 0.2, 0.2);
    }
    Ok(())
}
