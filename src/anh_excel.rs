//! Lấy ảnh nhúng trong tệp Excel và xác định ảnh thuộc mã hàng nào theo dòng mà ảnh nằm trên đó.

use crate::doc_excel;
use roxmltree::{Document, Node};
use std::collections::HashMap;
use std::io::{Cursor, Read};

pub struct AnhMa { pub ma: String, pub sku: String, pub du_lieu: Vec<u8> }

type Goi = zip::ZipArchive<Cursor<Vec<u8>>>;

fn chu(z: &mut Goi, t: &str) -> Option<String> {
    let mut s = String::new();
    z.by_name(t).ok()?.take(64 << 20).read_to_string(&mut s).ok()?;
    Some(s)
}
/// Nối đường dẫn tương đối trong gói: xl/drawings + ../media/a.png -> xl/media/a.png.
fn noi(goc: &str, t: &str) -> String {
    if let Some(x) = t.strip_prefix('/') {
        return x.into();
    }
    let mut p: Vec<&str> = goc.split('/').collect();
    p.pop();
    for x in t.split('/') {
        if x == ".." { p.pop(); } else { p.push(x) }
    }
    p.join("/")
}
/// Bảng quan hệ của một phần: mã -> đường dẫn.
fn quan_he(z: &mut Goi, phan: &str) -> HashMap<String, String> {
    let (tm, ten) = phan.rsplit_once('/').unwrap_or(("", phan));
    let Some(s) = chu(z, &format!("{tm}/_rels/{ten}.rels")) else { return HashMap::new() };
    let Ok(d) = Document::parse(&s) else { return HashMap::new() };
    d.descendants().filter(|n| n.tag_name().name() == "Relationship")
        .filter_map(|n| Some((n.attribute("Id")?.to_string(), noi(phan, n.attribute("Target")?)))).collect()
}
fn con<'a>(n: Node<'a, 'a>, t: &str) -> Option<Node<'a, 'a>> {
    n.children().find(|x| x.tag_name().name() == t)
}
fn thuoc_tinh<'a>(n: Node<'a, 'a>, t: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == t && a.namespace().is_some()).map(|a| a.value())
}

/// Trả về ảnh đã biết thuộc mã nào, và số ảnh không xác định được (ảnh ghép nhóm, ảnh nằm trên nhiều dòng).
pub fn doc(b: &[u8]) -> (Vec<AnhMa>, usize) {
    let Ok(mut z) = Goi::new(Cursor::new(b.to_vec())) else { return (vec![], 0) };
    let wb = "xl/workbook.xml";
    let (Some(s), qh) = (chu(&mut z, wb), quan_he(&mut z, wb)) else { return (vec![], 0) };
    let Ok(d) = Document::parse(&s) else { return (vec![], 0) };
    // (tên trang, dòng, đường dẫn ảnh)
    let (mut vi_tri, mut bo): (Vec<(String, u32, String)>, usize) = (vec![], 0);
    for t in d.descendants().filter(|n| n.tag_name().name() == "sheet" && n.attribute("state").is_none_or(|x| x == "visible")) {
        let (Some(ten), Some(p)) = (t.attribute("name"), thuoc_tinh(t, "id").and_then(|i| qh.get(i))) else { continue };
        for ve in quan_he(&mut z, p).into_values().filter(|x| x.contains("/drawings/drawing")) {
            let (Some(s), anh) = (chu(&mut z, &ve), quan_he(&mut z, &ve)) else { continue };
            let Ok(d) = Document::parse(&s) else { continue };
            for neo in d.descendants().filter(|n| ["twoCellAnchor", "oneCellAnchor"].contains(&n.tag_name().name())) {
                let dong = |t: &str| con(neo, t).and_then(|x| con(x, "row")).and_then(|x| x.text()?.trim().parse::<u32>().ok());
                let ds: Vec<&String> = neo.descendants().filter(|n| n.tag_name().name() == "blip").filter_map(|n| anh.get(thuoc_tinh(n, "embed")?)).collect();
                match (ds.as_slice(), dong("from")) {
                    ([a], Some(tu)) if dong("to").is_none_or(|den| den <= tu + 1) => vi_tri.push((ten.into(), tu, a.to_string())),
                    _ => bo += ds.len(),
                }
            }
        }
    }
    if vi_tri.is_empty() {
        return (vec![], bo);
    }
    let trang: Vec<&str> = vi_tri.iter().map(|x| x.0.as_str()).collect();
    let ma = doc_excel::ma_theo_dong(b.to_vec(), &trang);
    let mut ra = vec![];
    for (t, r, p) in vi_tri {
        let mut du_lieu = vec![];
        let doc_duoc = z.by_name(&p).ok().and_then(|f| f.take(50 << 20).read_to_end(&mut du_lieu).ok()).is_some();
        match ma.get(&(t, r)) {
            Some((ma, sku)) if doc_duoc && crate::tep::kieu(&du_lieu).is_some_and(|k| k.starts_with("image/")) => ra.push(AnhMa { ma: ma.clone(), sku: sku.clone(), du_lieu }),
            _ => bo += 1,
        }
    }
    (ra, bo)
}
