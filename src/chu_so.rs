//! Đọc số tiền thành chữ tiếng Việt.

const SO: [&str; 10] = [
    "không", "một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín",
];

fn doc_ba_so(n: u64, day_du: bool) -> String {
    let (tram, chuc, dv) = ((n / 100) as usize, (n / 10 % 10) as usize, (n % 10) as usize);
    let mut p: Vec<&str> = vec![];
    if tram > 0 || day_du {
        p.push(SO[tram]);
        p.push("trăm");
    }
    match chuc {
        0 if dv > 0 && !p.is_empty() => p.push("linh"),
        0 => {}
        1 => p.push("mười"),
        _ => {
            p.push(SO[chuc]);
            p.push("mươi");
        }
    }
    match (chuc, dv) {
        (_, 0) => {}
        (2.., 1) => p.push("mốt"),
        (2.., 4) => p.push("tư"),
        (1.., 5) => p.push("lăm"),
        _ => p.push(SO[dv]),
    }
    p.join(" ")
}

pub fn doc_tien(n: i64) -> String {
    if n <= 0 {
        return "Không đồng".into();
    }
    let mut n = n as u64;
    let mut nhom = vec![];
    while n > 0 {
        nhom.push(n % 1000);
        n /= 1000;
    }
    let ten = ["", "nghìn", "triệu", "tỷ", "nghìn tỷ", "triệu tỷ", "tỷ tỷ"];
    let cao = nhom.len() - 1;
    let mut p: Vec<String> = vec![];
    for i in (0..nhom.len()).rev() {
        if nhom[i] == 0 {
            continue;
        }
        let s = doc_ba_so(nhom[i], i != cao);
        p.push(if ten[i].is_empty() { s } else { format!("{s} {}", ten[i]) });
    }
    let s = p.join(" ") + " đồng";
    let mut c = s.chars();
    c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

#[cfg(test)]
mod kiem_tra {
    use super::doc_tien;
    #[test]
    fn doc_dung() {
        assert_eq!(doc_tien(725_374_440), "Bảy trăm hai mươi lăm triệu ba trăm bảy mươi tư nghìn bốn trăm bốn mươi đồng");
        assert_eq!(doc_tien(1_000_000), "Một triệu đồng");
        assert_eq!(doc_tien(1_005_021), "Một triệu không trăm linh năm nghìn không trăm hai mươi mốt đồng");
        assert_eq!(doc_tien(2_015_000_000), "Hai tỷ không trăm mười lăm triệu đồng");
        assert_eq!(doc_tien(15), "Mười lăm đồng");
        assert_eq!(doc_tien(0), "Không đồng");
    }
}
