//! Các đường dẫn mà giao diện gọi tới.

use crate::cap_nhat;
use crate::csdl;
use crate::doc_excel::{self, TepGia};
use crate::khop::{self, Kho};
use crate::tep;
use crate::thong_so;
use crate::tinh;
use crate::xuat_excel;
use axum::extract::{DefaultBodyLimit, Multipart, Path, Query, Request, State};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

pub struct App {
    pub db: Mutex<Connection>,
    pub kho: RwLock<Arc<Kho>>,
    pub tat: tokio::sync::Notify,
    pub lan_cuoi: AtomicI64,
    pub dl: std::path::PathBuf,
}
type S = State<Arc<App>>;

pub struct Loi(StatusCode, String);
type Kq<T = Json<Value>> = Result<T, Loi>;

impl IntoResponse for Loi {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "loi": self.1 }))).into_response()
    }
}
impl From<rusqlite::Error> for Loi {
    fn from(e: rusqlite::Error) -> Self {
        match e {
            rusqlite::Error::QueryReturnedNoRows => Loi(StatusCode::NOT_FOUND, "Không tìm thấy, có thể mục này đã bị xóa".into()),
            e if e.to_string().contains("UNIQUE") => Loi(StatusCode::CONFLICT, "Mục này đã có rồi".into()),
            e => Loi(StatusCode::INTERNAL_SERVER_ERROR, format!("Lỗi cơ sở dữ liệu: {e}")),
        }
    }
}
fn sai(s: impl Into<String>) -> Loi {
    Loi(StatusCode::BAD_REQUEST, s.into())
}

impl App {
    fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn kho(&self) -> Arc<Kho> {
        self.kho.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn tai_lai(&self, c: &Connection) -> rusqlite::Result<()> {
        let k = csdl::tai_kho(c)?;
        *self.kho.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(k);
        Ok(())
    }
}

fn doc_bg(c: &Connection, id: i64) -> Kq {
    Ok(Json(serde_json::to_value(tinh::doc(c, id)?).map_err(|e| sai(e.to_string()))?))
}
/// Thao tác xong thì ghi giờ sửa và trả về trọn báo giá để giao diện vẽ lại.
fn xong_bg(c: &Connection, id: i64) -> Kq {
    c.execute("UPDATE bao_gia SET sua_luc=datetime('now','localtime') WHERE id=?", [id])?;
    doc_bg(c, id)
}
fn can(n: usize) -> Kq {
    if n == 0 { Err(rusqlite::Error::QueryReturnedNoRows.into()) } else { Ok(Json(json!({ "ok": true }))) }
}
fn bat_buoc(s: &str, ten: &str) -> Result<(), Loi> {
    if s.trim().is_empty() { Err(sai(format!("Chưa nhập {ten}"))) } else { Ok(()) }
}

// ---------- Vật tư (bảng giá) ----------
#[derive(Deserialize)]
struct Tim {
    #[serde(default)] q: String, #[serde(default)] nhom: String, #[serde(default)] dong: String, #[serde(default)] trang: usize,
    /// Bộ lọc theo cột, dạng JSON: {"Pole":"3P"}.
    #[serde(default)] loc: String,
    /// Số mã mỗi trang, mặc định 100.
    sl: Option<usize>,
}

/// So sánh để xếp giá trị trong bộ lọc: số xếp theo độ lớn, chữ xếp sau.
fn khoa_xep(v: &str) -> (bool, i64, String) {
    let n: String = v.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    n.parse::<f64>().map_or((true, 0, v.to_string()), |x| (false, (x * 1000.0) as i64, v.to_string()))
}

/// Tìm và lọc bảng giá. Mỗi danh sách lọc chỉ gồm giá trị còn cho ra kết quả theo các ô lọc khác, kèm số mã,
/// nên chọn kiểu gì cũng không rơi vào ngõ cụt.
async fn vt_ds(State(a): S, Query(t): Query<Tim>) -> Json<Value> {
    use std::collections::{BTreeMap, BTreeSet};
    let k = a.kho();
    let loc: HashMap<String, String> = serde_json::from_str(&t.loc).unwrap_or_default();
    let dat = |p: &khop::SanPham, tru: &str| loc.iter().all(|(c, v)| c == tru || thong_so::lay(&p.ts, c) == Some(v));
    let trong_nhom = |p: &khop::SanPham| t.nhom.is_empty() || p.trang == t.nhom;
    let trong_dong = |p: &khop::SanPham| t.dong.is_empty() || p.dong_sp == t.dong;

    let theo_chu = k.tim(&t.q, "");
    // Mọi trang luôn có mặt, trang không khớp chữ đang tìm mang số 0 để người dùng vẫn chuyển sang được.
    let mut nhom: BTreeMap<&str, usize> = k.sp.iter().map(|p| (p.trang.as_str(), 0)).collect();
    let mut dong: BTreeMap<&str, usize> = Default::default();
    for p in &theo_chu {
        *nhom.entry(&p.trang).or_default() += 1;
        if !t.nhom.is_empty() && trong_nhom(p) { *dong.entry(&p.dong_sp).or_default() += 1 }
    }
    if !t.dong.is_empty() { dong.entry(&t.dong).or_default(); }
    let mut nhom: Vec<(&str, usize)> = nhom.into_iter().collect();
    nhom.sort_by_key(|x| (thong_so::thu_tu_trang(x.0), x.0.to_lowercase()));
    let nhom: Vec<Value> = nhom.into_iter().map(|(n, so)| json!([n, so, thong_so::la_trang_chint(n)])).collect();

    // Cột phụ thuộc nhóm và dòng sản phẩm, không phụ thuộc chữ đang gõ, để bảng không nhảy cột khi gõ.
    let cot: BTreeSet<&str> = if t.nhom.is_empty() { thong_so::COT_CHUNG.into() } else {
        k.sp.iter().filter(|p| trong_nhom(p) && trong_dong(p)).flat_map(|p| p.ts.iter().map(|x| x.0.as_str())).collect()
    };
    let mut cot: Vec<&str> = cot.into_iter().collect();
    cot.sort_by_key(|c| (thong_so::thu_tu(c), *c));

    let mut ds = theo_chu;
    ds.retain(|p| trong_nhom(p) && trong_dong(p));
    let cot_loc: Vec<Value> = cot.iter().map(|c| {
        let mut dem: HashMap<&str, usize> = HashMap::new();
        if *c != thong_so::MO_TA {
            for p in ds.iter().filter(|p| dat(p, c)) {
                if let Some(v) = thong_so::lay(&p.ts, c) { *dem.entry(v).or_default() += 1 }
            }
            if let Some(v) = loc.get(*c) { dem.entry(v).or_default(); }
        }
        let mut v: Vec<(&str, usize)> = dem.into_iter().collect();
        v.sort_by_cached_key(|x| khoa_xep(x.0));
        if v.len() > 300 { v.clear() }
        json!({ "ten": c, "loc": v })
    }).collect();
    ds.retain(|p| dat(p, ""));

    let sl = t.sl.unwrap_or(100).min(200);
    let trang: Vec<_> = ds.iter().skip(t.trang.saturating_mul(sl)).take(sl).collect();
    let kem = tep::cua(&a.db(), &trang.iter().map(|p| p.id).collect::<Vec<_>>()).unwrap_or_default();
    let dong_ds: Vec<Value> = trang.into_iter().map(|p| hang_json(p, kem.get(&p.id))).collect();
    Json(json!({ "tong": ds.len(), "dong": dong_ds, "nhom": nhom, "dong_sp": dong, "cot": cot_loc }))
}
fn hang_json(p: &khop::SanPham, tep: Option<&Vec<Value>>) -> Value {
    let ts: serde_json::Map<String, Value> = p.ts.iter().map(|(c, v)| (c.clone(), json!(v))).collect();
    json!({"id":p.id,"nhom":p.nhom,"dong_sp":p.dong_sp,"trang":p.trang,"sku":p.sku,"ma":p.ma,"hang":p.hang,"don_vi":p.don_vi,"gia":p.gia,"ts":ts,"tep":tep.cloned().unwrap_or_default()})
}

#[derive(Deserialize)]
struct VatTu {
    ma: String, #[serde(default)] nhom: String, #[serde(default)] sku: String, #[serde(default)] hang: String, #[serde(default)] don_vi: String, gia: i64,
    /// Thông số theo từng cột. Không gửi lên thì giữ nguyên thông số cũ.
    ts: Option<std::collections::BTreeMap<String, String>>,
}
impl VatTu {
    fn kiem(&self) -> Result<(), Loi> {
        bat_buoc(&self.ma, "mã hàng")?;
        if self.gia < 0 { return Err(sai("Giá không được âm")) }
        Ok(())
    }
    /// Chuỗi thông số để lưu và khả năng cắt dùng khi dò mã.
    fn thong_so(&self) -> Option<(String, Option<f64>)> {
        let mut b: thong_so::Bo = self.ts.as_ref()?.iter().filter(|x| !x.1.trim().is_empty()).map(|(k, v)| (k.clone(), v.trim().to_string())).collect();
        b.sort_by_key(|x| thong_so::thu_tu(&x.0));
        let icu = thong_so::lay(&b, thong_so::ICU).and_then(doc_excel::doc_so);
        Some((thong_so::ghep(&b), icu))
    }
}
async fn vt_them(State(a): S, Json(v): Json<VatTu>) -> Kq {
    v.kiem()?;
    let (qc, icu) = v.thong_so().unwrap_or_default();
    let c = a.db();
    c.execute("INSERT INTO vat_tu(nhom,sku,ma,hang,don_vi,gia,quy_cach,icu) VALUES(?,?,?,?,?,?,?,?)", params![v.nhom.trim(), v.sku.trim(), v.ma.trim(), v.hang.trim(), v.don_vi.trim(), v.gia, qc, icu])?;
    let id = c.last_insert_rowid();
    a.tai_lai(&c)?;
    Ok(Json(json!({ "id": id })))
}
async fn vt_sua(State(a): S, Path(id): Path<i64>, Json(v): Json<VatTu>) -> Kq {
    v.kiem()?;
    // Thông số không đổi so với đang hiện thì không ghi, để giá trị phần mềm tự suy ra không bị lưu thành số liệu của hãng.
    let cu = a.kho().sp.iter().find(|p| p.id == id).map(|p| thong_so::ghep(&p.ts));
    let ts = v.thong_so().filter(|x| Some(&x.0) != cu.as_ref());
    let c = a.db();
    let n = c.execute("UPDATE vat_tu SET nhom=?,sku=?,ma=?,hang=?,don_vi=?,gia=?,cap_nhat=datetime('now','localtime') WHERE id=?",
        params![v.nhom.trim(), v.sku.trim(), v.ma.trim(), v.hang.trim(), v.don_vi.trim(), v.gia, id])?;
    if let Some((qc, icu)) = ts {
        c.execute("UPDATE vat_tu SET quy_cach=?,icu=? WHERE id=?", params![qc, icu, id])?;
    }
    a.tai_lai(&c)?;
    can(n)
}
async fn vt_xoa(State(a): S, Path(id): Path<i64>) -> Kq {
    let c = a.db();
    let n = c.execute("DELETE FROM vat_tu WHERE id=?", [id])?;
    tep::don(&c, &a.dl)?;
    a.tai_lai(&c)?;
    can(n)
}

/// Gom các phần của biểu mẫu gửi lên: tệp và các ô chữ.
async fn gom(mut m: Multipart) -> Result<(Vec<u8>, String, HashMap<String, String>), Loi> {
    let (mut tep, mut ten, mut o) = (vec![], String::new(), HashMap::new());
    while let Some(f) = m.next_field().await.map_err(|_| sai("Không nhận được tệp"))? {
        let k = f.name().unwrap_or("").to_string();
        if k == "tep" {
            ten = f.file_name().unwrap_or("").to_string();
            tep = f.bytes().await.map_err(|_| sai("Tệp quá lớn hoặc bị ngắt giữa chừng"))?.to_vec();
        } else {
            o.insert(k, f.text().await.unwrap_or_default());
        }
    }
    if tep.is_empty() { Err(sai("Chưa chọn tệp")) } else { Ok((tep, ten, o)) }
}

async fn vt_nhap(State(a): S, m: Multipart) -> Kq {
    let (tep, _, o) = gom(m).await?;
    let lay = |k: &str| o.get(k).map(|s| s.trim().to_string()).unwrap_or_default();
    let ghi = lay("ghi") == "1";
    let (anh, anh_bo) = crate::anh_excel::doc(&tep);
    let d = doc_excel::doc_tep_gia(tep).map_err(sai)?;
    let mut c = a.db();
    let mut tk = match d {
        TepGia::BangGia(ds) => {
            let hang = lay("hang");
            bat_buoc(&hang, "hãng sản xuất")?;
            let hs = doc_excel::doc_so(&lay("he_so")).filter(|x| *x > 0.0).ok_or_else(|| sai("Hệ số giá phải lớn hơn 0"))?;
            csdl::nhap_bang_gia(&mut c, &ds, &hang, hs, lay("xoa_thieu") == "1", ghi)?
        }
        TepGia::ThongSo(ds) => {
            let hang = lay("hang");
            bat_buoc(&hang, "hãng sản xuất")?;
            csdl::nhap_thong_so(&mut c, &ds, &hang, ghi)?
        },
    };
    tk.anh = tep::gan_anh(&mut c, &a.dl, &anh, ghi).map_err(sai)?;
    tk.anh_bo = anh_bo;
    if ghi {
        tep::don(&c, &a.dl)?;
        a.tai_lai(&c)?;
    }
    Ok(Json(serde_json::to_value(tk).unwrap()))
}

// ---------- Tệp đính kèm ----------
fn tep_cua(c: &Connection, id: i64) -> Kq {
    c.query_row("SELECT 1 FROM vat_tu WHERE id=?", [id], |_| Ok(()))?;
    Ok(Json(json!(tep::cua(c, &[id])?.remove(&id).unwrap_or_default())))
}
async fn tep_ds(State(a): S, Path(id): Path<i64>) -> Kq {
    tep_cua(&a.db(), id)
}
/// Nhận một hoặc nhiều tệp cùng lúc.
async fn tep_them(State(a): S, Path(id): Path<i64>, mut m: Multipart) -> Kq {
    let mut ds = vec![];
    while let Some(f) = m.next_field().await.map_err(|_| sai("Không nhận được tệp"))? {
        let ten = f.file_name().unwrap_or("tep").to_string();
        let b = f.bytes().await.map_err(|_| sai("Tổng dung lượng gửi một lần quá lớn. Hãy chia ra vài lần."))?;
        if b.is_empty() { return Err(sai(format!("Tệp {ten} rỗng"))) }
        if b.len() > tep::TOI_DA_MOT_TEP { return Err(sai(format!("Tệp {ten} lớn hơn 50 MB"))) }
        ds.push((ten, b));
    }
    if ds.is_empty() { return Err(sai("Chưa chọn tệp")) }
    let mut c = a.db();
    c.query_row("SELECT 1 FROM vat_tu WHERE id=?", [id], |_| Ok(()))?;
    let tx = c.transaction()?;
    for (ten, b) in &ds { tep::luu(&tx, &a.dl, id, ten, b).map_err(sai)?; }
    tx.commit()?;
    tep_cua(&c, id)
}
async fn tep_xoa(State(a): S, Path(id): Path<i64>) -> Kq {
    let c = a.db();
    let vt: i64 = c.query_row("SELECT vat_tu_id FROM tep WHERE id=?", [id], |r| r.get(0))?;
    c.execute("DELETE FROM tep WHERE id=?", [id])?;
    tep::don(&c, &a.dl)?;
    tep_cua(&c, vt)
}
#[derive(Deserialize)]
struct Mo { #[serde(default)] tai: String }
async fn tep_mo(State(a): S, Path(id): Path<i64>, Query(q): Query<Mo>) -> Kq<Response> {
    let (ten, kieu, bam): (String, String, String) = a.db().query_row("SELECT ten,kieu,bam FROM tep WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    let b = tokio::fs::read(tep::thu_muc(&a.dl).join(bam)).await.map_err(|_| Loi(StatusCode::NOT_FOUND, "Tệp không còn trên máy này".into()))?;
    // Chỉ ảnh và PDF được mở thẳng. Mọi kiểu khác buộc tải về, để trang web lạ không chạy trong phần mềm.
    let cach = if kieu.is_empty() || q.tai == "1" { "attachment" } else { "inline" };
    let ma: String = ten.bytes().map(|x| if x.is_ascii_alphanumeric() || b"-_.".contains(&x) { (x as char).to_string() } else { format!("%{x:02X}") }).collect();
    Ok(([
        (header::CONTENT_TYPE, if kieu.is_empty() { "application/octet-stream".into() } else { kieu }),
        (header::CONTENT_DISPOSITION, format!("{cach}; filename*=UTF-8''{ma}")),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
        (header::CACHE_CONTROL, "private, max-age=31536000, immutable".into()),
    ], b).into_response())
}

// ---------- Khách hàng ----------
#[derive(Deserialize)]
struct Khach { ten: String, #[serde(default)] dai_dien: String, #[serde(default)] dia_chi: String, #[serde(default)] email: String, #[serde(default)] sdt: String, #[serde(default)] mst: String, #[serde(default)] ghi_chu: String }
async fn kh_ds(State(a): S) -> Kq {
    let c = a.db();
    let ds: Vec<Value> = c.prepare("SELECT id,ten,dai_dien,dia_chi,email,sdt,mst,ghi_chu FROM khach_hang ORDER BY ten COLLATE NOCASE")?
        .query_map([], |r| Ok(json!({"id":r.get::<_,i64>(0)?,"ten":r.get::<_,String>(1)?,"dai_dien":r.get::<_,String>(2)?,"dia_chi":r.get::<_,String>(3)?,"email":r.get::<_,String>(4)?,"sdt":r.get::<_,String>(5)?,"mst":r.get::<_,String>(6)?,"ghi_chu":r.get::<_,String>(7)?})))?.collect::<Result<_, _>>()?;
    Ok(Json(json!(ds)))
}
async fn kh_them(State(a): S, Json(k): Json<Khach>) -> Kq {
    bat_buoc(&k.ten, "tên khách hàng")?;
    let c = a.db();
    c.execute("INSERT INTO khach_hang(ten,dai_dien,dia_chi,email,sdt,mst,ghi_chu) VALUES(?,?,?,?,?,?,?)", params![k.ten.trim(), k.dai_dien, k.dia_chi, k.email, k.sdt, k.mst, k.ghi_chu])?;
    Ok(Json(json!({ "id": c.last_insert_rowid() })))
}
async fn kh_sua(State(a): S, Path(id): Path<i64>, Json(k): Json<Khach>) -> Kq {
    bat_buoc(&k.ten, "tên khách hàng")?;
    can(a.db().execute("UPDATE khach_hang SET ten=?,dai_dien=?,dia_chi=?,email=?,sdt=?,mst=?,ghi_chu=? WHERE id=?", params![k.ten.trim(), k.dai_dien, k.dia_chi, k.email, k.sdt, k.mst, k.ghi_chu, id])?)
}
async fn kh_xoa(State(a): S, Path(id): Path<i64>) -> Kq {
    can(a.db().execute("DELETE FROM khach_hang WHERE id=?", [id])?)
}

// ---------- Ghi nhớ ----------
#[derive(Deserialize)]
struct Nho { mo_ta: String, #[serde(default)] ma: String, #[serde(default)] hang: String, gia: Option<i64> }
async fn gn_ds(State(a): S) -> Kq {
    let k = a.kho();
    let c = a.db();
    let ds: Vec<Value> = c.prepare("SELECT id,mo_ta,ma,hang,gia FROM ghi_nho ORDER BY khoa")?.query_map([], |r| {
        let ma: String = r.get(2)?;
        let bg = k.gia_theo_ma(&ma).map(|x| x.0);
        Ok(json!({"id":r.get::<_,i64>(0)?,"mo_ta":r.get::<_,String>(1)?,"ma":ma,"hang":r.get::<_,String>(3)?,"gia":r.get::<_,Option<i64>>(4)?,"gia_bang":bg}))
    })?.collect::<Result<_, _>>()?;
    Ok(Json(json!(ds)))
}
async fn gn_them(State(a): S, Json(n): Json<Nho>) -> Kq {
    bat_buoc(&n.mo_ta, "mô tả thiết bị")?;
    let c = a.db();
    csdl::luu_ghi_nho(&c, &n.mo_ta, &n.ma, &n.hang, n.gia)?;
    a.tai_lai(&c)?;
    Ok(Json(json!({ "ok": true })))
}
async fn gn_sua(State(a): S, Path(id): Path<i64>, Json(n): Json<Nho>) -> Kq {
    bat_buoc(&n.mo_ta, "mô tả thiết bị")?;
    let c = a.db();
    let k = c.execute("UPDATE ghi_nho SET khoa=?,mo_ta=?,ma=?,hang=?,gia=? WHERE id=?", params![khop::khoa(&n.mo_ta), n.mo_ta.trim(), n.ma.trim(), n.hang.trim(), n.gia, id])?;
    a.tai_lai(&c)?;
    can(k)
}
async fn gn_xoa(State(a): S, Path(id): Path<i64>) -> Kq {
    let c = a.db();
    let n = c.execute("DELETE FROM ghi_nho WHERE id=?", [id])?;
    a.tai_lai(&c)?;
    can(n)
}

// ---------- Báo giá ----------
#[derive(Deserialize)]
struct BaoGiaSua { so: String, tieu_de: String, ngay: String, khach: Value, he_so: f64, vat: f64, lam_tron: Option<i64>, trang_thai: String, #[serde(default)] ghi_chu: String }
impl BaoGiaSua {
    fn kiem(&self) -> Result<(), Loi> {
        bat_buoc(&self.so, "số báo giá")?;
        if chrono::NaiveDate::parse_from_str(&self.ngay, "%Y-%m-%d").is_err() { return Err(sai("Ngày không hợp lệ")) }
        if !(self.he_so > 0.0 && self.he_so < 100.0) { return Err(sai("Hệ số giá bán phải lớn hơn 0")) }
        if !(0.0..=100.0).contains(&self.vat) { return Err(sai("Thuế VAT phải từ 0 đến 100")) }
        if self.lam_tron.is_some_and(|x| !MUC_LAM_TRON.contains(&x)) { return Err(sai("Mức làm tròn không hợp lệ")) }
        if !["nhap", "da_gui", "chot", "truot"].contains(&self.trang_thai.as_str()) { return Err(sai("Trạng thái không hợp lệ")) }
        Ok(())
    }
}
async fn bg_ds(State(a): S) -> Kq {
    let c = a.db();
    let ids: Vec<(i64, String)> = c.prepare("SELECT id,sua_luc FROM bao_gia ORDER BY id DESC")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let mut ds = vec![];
    for (id, sua) in ids {
        let b = tinh::doc(&c, id)?;
        ds.push(json!({"id":id,"so":b.so,"tieu_de":b.tieu_de,"ngay":b.ngay,"khach":b.khach["ten"],"trang_thai":b.trang_thai,"so_tu":b.tu.len(),"tong_cong":b.tong_cong,"thieu":b.thieu,"can_kiem":b.can_kiem,"sua_luc":sua}));
    }
    Ok(Json(json!(ds)))
}
fn tao_bg(c: &Connection, tieu_de: &str) -> Result<i64, Loi> {
    let cd = csdl::doc_cai_dat(c)?;
    let n: i64 = c.query_row("SELECT COALESCE(MAX(id),0)+1 FROM bao_gia", [], |r| r.get(0))?;
    let so = format!("{}{n:03}", cd["tien_to_so"].as_str().unwrap_or("BG-"));
    c.execute("INSERT INTO bao_gia(so,tieu_de,ngay,he_so,vat,lam_tron) VALUES(?,?,date('now','localtime'),?,?,?)", params![so, tieu_de, cd["he_so"].as_f64().unwrap_or(1.6), cd["vat"].as_f64().unwrap_or(8.0), cd["lam_tron"].as_i64().unwrap_or(1000)])?;
    Ok(c.last_insert_rowid())
}
async fn bg_them(State(a): S) -> Kq {
    let c = a.db();
    let id = tao_bg(&c, "BIỂU CHI TIẾT VẬT TƯ THIẾT BỊ TỦ ĐIỆN")?;
    c.execute("INSERT INTO tu_dien(bao_gia_id,thu_tu,ten) VALUES(?,1,'Tủ điện 1')", [id])?;
    Ok(Json(json!({ "id": id })))
}
async fn bg_xem(State(a): S, Path(id): Path<i64>) -> Kq {
    doc_bg(&a.db(), id)
}
async fn bg_sua(State(a): S, Path(id): Path<i64>, Json(b): Json<BaoGiaSua>) -> Kq {
    b.kiem()?;
    let c = a.db();
    let _ = can(c.execute("UPDATE bao_gia SET so=?,tieu_de=?,ngay=?,khach=?,he_so=?,vat=?,lam_tron=COALESCE(?,lam_tron),trang_thai=?,ghi_chu=? WHERE id=?", params![b.so.trim(), b.tieu_de.trim(), b.ngay, b.khach.to_string(), b.he_so, b.vat, b.lam_tron, b.trang_thai, b.ghi_chu, id])?)?;
    xong_bg(&c, id)
}
async fn bg_xoa(State(a): S, Path(id): Path<i64>) -> Kq {
    can(a.db().execute("DELETE FROM bao_gia WHERE id=?", [id])?)
}
fn chep_tu(c: &Connection, tu: i64, bg: i64, thu_tu: i64, hau_to: &str) -> rusqlite::Result<()> {
    c.execute("INSERT INTO tu_dien(bao_gia_id,thu_tu,ten,ma,hang,don_vi,so_luong,he_so,ghi_chu) SELECT ?,?,ten||?,ma,hang,don_vi,so_luong,he_so,ghi_chu FROM tu_dien WHERE id=?", params![bg, thu_tu, hau_to, tu])?;
    let moi = c.last_insert_rowid();
    c.execute("INSERT INTO dong(tu_id,thu_tu,la_nhom,mo_ta,khoa,ma,hang,don_vi,so_luong,don_gia,trang_thai,ly_do,ghi_chu) SELECT ?,thu_tu,la_nhom,mo_ta,khoa,ma,hang,don_vi,so_luong,don_gia,trang_thai,ly_do,ghi_chu FROM dong WHERE tu_id=? ORDER BY thu_tu,id", params![moi, tu])?;
    Ok(())
}
async fn bg_chep(State(a): S, Path(id): Path<i64>) -> Kq {
    let mut c = a.db();
    let tx = c.transaction()?;
    let moi = tao_bg(&tx, "")?;
    let _ = can(tx.execute("UPDATE bao_gia SET (tieu_de,khach,he_so,vat,lam_tron,ghi_chu)=(SELECT tieu_de,khach,he_so,vat,lam_tron,ghi_chu FROM bao_gia WHERE id=?1) WHERE id=?2 AND EXISTS(SELECT 1 FROM bao_gia WHERE id=?1)", params![id, moi])?)?;
    let tu: Vec<(i64, i64)> = tx.prepare("SELECT id,thu_tu FROM tu_dien WHERE bao_gia_id=? ORDER BY thu_tu,id")?.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    for (t, tt) in tu { chep_tu(&tx, t, moi, tt, "")? }
    tx.commit()?;
    Ok(Json(json!({ "id": moi })))
}
/// Tạo báo giá từ biểu yêu cầu của khách và tự điền mã, giá.
async fn bg_nhap(State(a): S, m: Multipart) -> Kq {
    let (tep, _, o) = gom(m).await?;
    let mut trang = o.get("trang").filter(|s| !s.is_empty()).cloned();
    if trang.is_none() {
        let ds = doc_excel::cac_trang_bieu(tep.clone()).map_err(sai)?;
        let hien: Vec<_> = ds.iter().filter(|x| x.1).collect();
        trang = match (hien.len(), ds.len()) {
            (1, _) => Some(hien[0].0.clone()),
            (_, 0) => return Err(sai("Không tìm thấy bảng vật tư. Bảng cần có dòng tiêu đề với cột tên thiết bị và cột số lượng.")),
            (_, 1) => Some(ds[0].0.clone()),
            _ => return Ok(Json(json!({ "chon_trang": ds.iter().map(|x| json!({"ten": x.0, "an": !x.1})).collect::<Vec<_>>() }))),
        };
    }
    let b = doc_excel::doc_bieu(tep, trang.as_deref()).map_err(sai)?;
    let kho = a.kho();
    let mut c = a.db();
    let tx = c.transaction()?;
    let id = tao_bg(&tx, if b.tieu_de.is_empty() { "BIỂU CHI TIẾT VẬT TƯ THIẾT BỊ" } else { &b.tieu_de })?;
    for (i, t) in b.tu.iter().enumerate() {
        tx.execute("INSERT INTO tu_dien(bao_gia_id,thu_tu,ten,ma,hang,don_vi,so_luong) VALUES(?,?,?,?,?,?,?)", params![id, i as i64 + 1, t.ten, t.ma, t.hang, t.don_vi, t.so_luong])?;
        let tu = tx.last_insert_rowid();
        let mut st = tx.prepare_cached("INSERT INTO dong(tu_id,thu_tu,la_nhom,mo_ta,khoa,ma,hang,don_vi,so_luong,don_gia,trang_thai,ly_do,ghi_chu) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)")?;
        for (j, d) in t.dong.iter().enumerate() {
            let k = if d.la_nhom { Default::default() } else { kho.tu_dien(&d.mo_ta, &d.ma, d.don_gia) };
            let hang = if k.hang.is_empty() { &d.hang } else { &k.hang };
            st.execute(params![tu, j as i64 + 1, d.la_nhom, d.mo_ta, khop::khoa(&d.mo_ta), k.ma, hang, d.don_vi, d.so_luong, k.don_gia, k.trang_thai, k.ly_do, d.ghi_chu])?;
        }
    }
    tx.commit()?;
    Ok(Json(json!({ "id": id })))
}
#[derive(Deserialize)]
struct DongSoDo { #[serde(default)] la_nhom: bool, mo_ta: String, #[serde(default)] don_vi: String, #[serde(default)] so_luong: f64, #[serde(default)] nhac: String }
#[derive(Deserialize)]
struct TuSoDo { ten: String, dong: Vec<DongSoDo> }
#[derive(Deserialize)]
struct SoDo { #[serde(default)] tep: String, tu: Vec<TuSoDo> }
/// Lập báo giá từ danh sách thiết bị đọc được trên sơ đồ một sợi (đọc ở phía giao diện, static/so_do.js).
async fn bg_tu_so_do(State(a): S, Json(x): Json<SoDo>) -> Kq {
    if x.tu.is_empty() { return Err(sai("Chưa chọn tủ nào")) }
    for t in &x.tu {
        bat_buoc(&t.ten, "tên tủ")?;
        for d in &t.dong {
            bat_buoc(&d.mo_ta, "mô tả")?;
            if d.so_luong < 0.0 { return Err(sai("Số lượng không được âm")) }
        }
    }
    let kho = a.kho();
    let mut c = a.db();
    let tx = c.transaction()?;
    let id = tao_bg(&tx, "BIỂU CHI TIẾT VẬT TƯ THIẾT BỊ TỦ ĐIỆN")?;
    if !x.tep.trim().is_empty() { tx.execute("UPDATE bao_gia SET ghi_chu=? WHERE id=?", params![format!("Lập từ sơ đồ: {}", x.tep.trim()), id])?; }
    for (i, t) in x.tu.iter().enumerate() {
        tx.execute("INSERT INTO tu_dien(bao_gia_id,thu_tu,ten,ma,hang,don_vi,so_luong) VALUES(?,?,?,'','','Tủ',1)", params![id, i as i64 + 1, t.ten.trim()])?;
        let tu = tx.last_insert_rowid();
        for (j, d) in t.dong.iter().enumerate() {
            let mut k = if d.la_nhom { Default::default() } else { kho.tu_dien(&d.mo_ta, "", None) };
            // Chỗ bản vẽ ghi thiếu thì dù tìm được mã cũng phải nhắc kiểm lại.
            if !d.nhac.trim().is_empty() {
                if k.don_gia.is_some() && k.trang_thai == "dung" { k.ly_do.clear() }
                if k.don_gia.is_some() { k.trang_thai = "can_kiem".into() }
                k.ly_do = [d.nhac.trim(), k.ly_do.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(". ");
            }
            let dv = if d.don_vi.is_empty() && !d.la_nhom { don_vi_cua(&kho, &k.ma) } else { d.don_vi.clone() };
            tx.execute("INSERT INTO dong(tu_id,thu_tu,la_nhom,mo_ta,khoa,ma,hang,don_vi,so_luong,don_gia,trang_thai,ly_do,ghi_chu) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,'')",
                params![tu, j as i64 + 1, d.la_nhom, d.mo_ta.trim(), khop::khoa(&d.mo_ta), k.ma, k.hang, dv, d.so_luong, k.don_gia, k.trang_thai, k.ly_do])?;
        }
    }
    tx.commit()?;
    Ok(Json(json!({ "id": id })))
}
/// Đơn vị tính của một mã trong bảng giá (bộ nhiều món thì lấy theo món đầu).
fn don_vi_cua(kho: &khop::Kho, ma: &str) -> String {
    let dau = ma.split(" + ").next().unwrap_or("").split(" | ").next().unwrap_or("");
    [ma, dau].iter().find_map(|m| kho.theo_ma.get(&khop::chuan_ma(m))).map(|&i| kho.sp[i].don_vi.clone()).unwrap_or_default()
}
#[derive(Deserialize)]
struct CapNhatGia { #[serde(default)] doi_gia: bool }
/// Điền mã, hãng, đơn vị và giá cho mọi dòng chưa có giá. Dòng đã có giá mà khác bảng giá hiện tại
/// thì chỉ báo ra, đến khi người dùng đồng ý (doi_gia) mới đổi.
async fn bg_cap_nhat_gia(State(a): S, Path(id): Path<i64>, Json(x): Json<CapNhatGia>) -> Kq {
    let kho = a.kho();
    let mut c = a.db();
    let tx = c.transaction()?;
    type D = (i64, String, String, Option<i64>, String, String, String);
    let ds: Vec<D> = tx.prepare("SELECT d.id,d.mo_ta,d.ma,d.don_gia,d.hang,d.don_vi,d.trang_thai FROM dong d JOIN tu_dien t ON t.id=d.tu_id WHERE t.bao_gia_id=? AND d.la_nhom=0 ORDER BY t.thu_tu,d.thu_tu")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?.collect::<Result<_, _>>()?;
    let (mut dien, mut chua, mut doi, mut khac) = (0, 0, 0, vec![]);
    for (did, mo_ta, ma, gia, hang, dv, tt) in ds {
        if let Some(cu) = gia {
            let Some((moi, _)) = kho.gia_theo_ma(&ma).filter(|g| g.0 != cu) else { continue };
            if x.doi_gia {
                doi += 1;
                tx.execute("UPDATE dong SET don_gia=? WHERE id=?", params![moi, did])?;
            } else {
                khac.push(json!({ "mo_ta": mo_ta, "ma": ma, "cu": cu, "moi": moi, "tay": tt == "tay" }));
            }
            continue;
        }
        let k = kho.tu_dien(&mo_ta, &ma, None);
        if k.don_gia.is_some() { dien += 1 } else { chua += 1 }
        let hang = if k.hang.is_empty() { hang } else { k.hang };
        let dv = if dv.trim().is_empty() { don_vi_cua(&kho, &k.ma) } else { dv };
        tx.execute("UPDATE dong SET ma=?,hang=?,don_vi=?,don_gia=?,trang_thai=?,ly_do=? WHERE id=?", params![k.ma, hang, dv, k.don_gia, k.trang_thai, k.ly_do, did])?;
    }
    tx.commit()?;
    let mut v = xong_bg(&c, id)?;
    v.0["ket_qua"] = json!({ "dien": dien, "chua": chua, "doi": doi, "khac": khac });
    Ok(v)
}

#[derive(Deserialize)]
struct Xuat { #[serde(default)] kieu: String }
async fn bg_xuat(State(a): S, Path(id): Path<i64>, Query(x): Query<Xuat>) -> Kq<Response> {
    let c = a.db();
    let cd = csdl::doc_cai_dat(&c)?;
    let bg = tinh::doc(&c, id)?;
    let hinh = |t: &str| c.query_row("SELECT du_lieu FROM hinh WHERE ten=?", [t], |r| r.get::<_, Vec<u8>>(0)).ok();
    // Bản đầy đủ có giá vốn; bản review thì không. Chỉ đúng chữ "day_du" mới ra giá vốn.
    let noi_bo = x.kieu == "day_du";
    let (qr, dk, dt) = (hinh("qr"), if cd["chen_dau"] == true && !noi_bo { hinh("dau_ky") } else { None }, hinh("dau_trang"));
    let b = xuat_excel::xuat(&bg, &cd, &xuat_excel::TuyChon { noi_bo, qr: qr.as_deref(), dau_ky: dk.as_deref(), dau_trang: dt.as_deref() })
        .map_err(|e| Loi(StatusCode::INTERNAL_SERVER_ERROR, format!("Không tạo được tệp Excel: {e}")))?;
    let ten: String = khop::bo_dau(&format!("{} {}", bg.so, bg.khach["ten"].as_str().unwrap_or(""))).chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '.' { c } else { '_' }).collect();
    let ten = format!("Bao_gia_{}{}.xlsx", ten.trim_matches('_'), if noi_bo { "_DAY_DU_CO_GIA_VON" } else { "_REVIEW" });
    Ok(([(header::CONTENT_TYPE, "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{ten}\""))], b).into_response())
}

// ---------- Tủ ----------
#[derive(Deserialize)]
struct TuSua { ten: String, #[serde(default)] ma: String, #[serde(default)] hang: String, #[serde(default)] don_vi: String, so_luong: f64, he_so: Option<f64>, #[serde(default)] ghi_chu: String }
impl TuSua {
    fn kiem(&self) -> Result<(), Loi> {
        bat_buoc(&self.ten, "tên tủ")?;
        if self.so_luong < 0.0 { return Err(sai("Số lượng không được âm")) }
        if self.he_so.is_some_and(|h| !(h > 0.0 && h < 100.0)) { return Err(sai("Hệ số giá bán phải lớn hơn 0")) }
        Ok(())
    }
}
fn bg_cua_tu(c: &Connection, tu: i64) -> rusqlite::Result<i64> {
    c.query_row("SELECT bao_gia_id FROM tu_dien WHERE id=?", [tu], |r| r.get(0))
}
async fn tu_them(State(a): S, Path(bg): Path<i64>, Json(t): Json<TuSua>) -> Kq {
    t.kiem()?;
    let c = a.db();
    c.query_row("SELECT 1 FROM bao_gia WHERE id=?", [bg], |_| Ok(()))?;
    c.execute("INSERT INTO tu_dien(bao_gia_id,thu_tu,ten,ma,hang,don_vi,so_luong,he_so,ghi_chu) VALUES(?1,(SELECT COALESCE(MAX(thu_tu),0)+1 FROM tu_dien WHERE bao_gia_id=?1),?2,?3,?4,?5,?6,?7,?8)", params![bg, t.ten.trim(), t.ma, t.hang, t.don_vi, t.so_luong, t.he_so, t.ghi_chu])?;
    xong_bg(&c, bg)
}
async fn tu_sua(State(a): S, Path(id): Path<i64>, Json(t): Json<TuSua>) -> Kq {
    t.kiem()?;
    let c = a.db();
    let bg = bg_cua_tu(&c, id)?;
    c.execute("UPDATE tu_dien SET ten=?,ma=?,hang=?,don_vi=?,so_luong=?,he_so=?,ghi_chu=? WHERE id=?", params![t.ten.trim(), t.ma, t.hang, t.don_vi, t.so_luong, t.he_so, t.ghi_chu, id])?;
    xong_bg(&c, bg)
}
async fn tu_xoa(State(a): S, Path(id): Path<i64>) -> Kq {
    let c = a.db();
    let bg = bg_cua_tu(&c, id)?;
    c.execute("DELETE FROM tu_dien WHERE id=?", [id])?;
    xong_bg(&c, bg)
}
async fn tu_chep(State(a): S, Path(id): Path<i64>) -> Kq {
    let mut c = a.db();
    let bg = bg_cua_tu(&c, id)?;
    let tx = c.transaction()?;
    let tt: i64 = tx.query_row("SELECT thu_tu FROM tu_dien WHERE id=?", [id], |r| r.get(0))?;
    tx.execute("UPDATE tu_dien SET thu_tu=thu_tu+1 WHERE bao_gia_id=? AND thu_tu>?", params![bg, tt])?;
    chep_tu(&tx, id, bg, tt + 1, " (bản sao)")?;
    tx.commit()?;
    xong_bg(&c, bg)
}
#[derive(Deserialize)]
struct Chuyen { len: bool }
/// Đổi chỗ với mục liền trước hoặc liền sau. Tên bảng và cột cha là hằng số trong mã, không lấy từ bên ngoài.
fn doi_cho(c: &mut Connection, bang: &str, cha: &str, id: i64, len: bool) -> rusqlite::Result<()> {
    let tx = c.transaction()?;
    let p: i64 = tx.query_row(&format!("SELECT {cha} FROM {bang} WHERE id=?"), [id], |r| r.get(0))?;
    let mut ds: Vec<i64> = tx.prepare(&format!("SELECT id FROM {bang} WHERE {cha}=? ORDER BY thu_tu,id"))?.query_map([p], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let i = ds.iter().position(|x| *x == id).unwrap_or(0);
    let j = if len { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < ds.len()) };
    if let Some(j) = j {
        ds.swap(i, j);
        for (k, x) in ds.iter().enumerate() {
            tx.execute(&format!("UPDATE {bang} SET thu_tu=? WHERE id=?"), params![k as i64 + 1, x])?;
        }
    }
    tx.commit()
}
async fn tu_chuyen(State(a): S, Path(id): Path<i64>, Json(x): Json<Chuyen>) -> Kq {
    let mut c = a.db();
    let bg = bg_cua_tu(&c, id)?;
    doi_cho(&mut c, "tu_dien", "bao_gia_id", id, x.len)?;
    xong_bg(&c, bg)
}

// ---------- Dòng vật tư ----------
#[derive(Deserialize)]
struct DongSua {
    #[serde(default)] la_nhom: bool, mo_ta: String, #[serde(default)] ma: String, #[serde(default)] hang: String, #[serde(default)] don_vi: String,
    #[serde(default)] so_luong: f64, don_gia: Option<i64>, #[serde(default)] ghi_chu: String,
    /// Áp dụng mã và giá cho mọi dòng cùng mô tả trong báo giá.
    #[serde(default)] ap_dung: bool,
    /// Ghi nhớ mã và giá cho các báo giá sau.
    #[serde(default)] nho: bool,
    /// Thêm mới mà để máy tự dò mã.
    #[serde(default)] tu_do: bool,
    /// Mã và giá vừa được điền bằng nút "Cập nhật giá theo mô tả", nên giữ nhãn và cảnh báo của máy.
    #[serde(default)] theo_mo_ta: bool,
    #[serde(default)] sau: Option<i64>,
}
impl DongSua {
    fn kiem(&self) -> Result<(), Loi> {
        bat_buoc(&self.mo_ta, "mô tả")?;
        if self.so_luong < 0.0 { return Err(sai("Số lượng không được âm")) }
        if self.don_gia.is_some_and(|g| g < 0) { return Err(sai("Đơn giá không được âm")) }
        Ok(())
    }
}
fn tu_cua_dong(c: &Connection, id: i64) -> rusqlite::Result<(i64, i64)> {
    c.query_row("SELECT t.id,t.bao_gia_id FROM dong d JOIN tu_dien t ON t.id=d.tu_id WHERE d.id=?", [id], |r| Ok((r.get(0)?, r.get(1)?)))
}
async fn dong_them(State(a): S, Path(tu): Path<i64>, Json(d): Json<DongSua>) -> Kq {
    d.kiem()?;
    let kho = a.kho();
    let mut c = a.db();
    let bg = bg_cua_tu(&c, tu)?;
    let k = if d.la_nhom { Default::default() } else if d.theo_mo_ta || d.tu_do && d.ma.trim().is_empty() && d.don_gia.is_none() { kho.tu_dien(&d.mo_ta, "", None) } else {
        khop::KetQua { ma: d.ma.trim().into(), hang: d.hang.clone(), don_gia: d.don_gia, trang_thai: if d.don_gia.is_some() { "tay" } else { "chua" }.into(), ly_do: String::new() }
    };
    let tx = c.transaction()?;
    let tt: i64 = match d.sau {
        Some(s) => tx.query_row("SELECT thu_tu FROM dong WHERE id=? AND tu_id=?", [s, tu], |r| r.get(0))?,
        None => tx.query_row("SELECT COALESCE(MAX(thu_tu),0) FROM dong WHERE tu_id=?", [tu], |r| r.get(0))?,
    };
    tx.execute("UPDATE dong SET thu_tu=thu_tu+1 WHERE tu_id=? AND thu_tu>?", params![tu, tt])?;
    tx.execute("INSERT INTO dong(tu_id,thu_tu,la_nhom,mo_ta,khoa,ma,hang,don_vi,so_luong,don_gia,trang_thai,ly_do,ghi_chu) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)",
        params![tu, tt + 1, d.la_nhom, d.mo_ta.trim(), khop::khoa(&d.mo_ta), k.ma, if k.hang.is_empty() { d.hang.clone() } else { k.hang }, d.don_vi, d.so_luong, k.don_gia, k.trang_thai, k.ly_do, d.ghi_chu])?;
    if d.nho && !d.la_nhom { csdl::luu_ghi_nho(&tx, &d.mo_ta, &d.ma, &d.hang, d.don_gia)? }
    tx.commit()?;
    if d.nho { a.tai_lai(&c)? }
    xong_bg(&c, bg)
}
#[derive(Deserialize)]
struct DongNhanh { mo_ta: String, so_luong: f64, #[serde(default)] don_vi: String }
#[derive(Deserialize)]
struct NhieuDong { dong: Vec<DongNhanh> }
/// Nhập nhanh: chỉ ghi mô tả và số lượng, mã và giá để trống chờ bấm "Cập nhật giá".
async fn dong_them_nhieu(State(a): S, Path(tu): Path<i64>, Json(x): Json<NhieuDong>) -> Kq {
    if x.dong.is_empty() || x.dong.len() > 2000 { return Err(sai("Mỗi lần thêm từ 1 đến 2000 dòng")) }
    for d in &x.dong {
        bat_buoc(&d.mo_ta, "mô tả")?;
        if d.so_luong < 0.0 { return Err(sai("Số lượng không được âm")) }
    }
    let mut c = a.db();
    let bg = bg_cua_tu(&c, tu)?;
    let tx = c.transaction()?;
    let tt: i64 = tx.query_row("SELECT COALESCE(MAX(thu_tu),0) FROM dong WHERE tu_id=?", [tu], |r| r.get(0))?;
    for (i, d) in x.dong.iter().enumerate() {
        tx.execute("INSERT INTO dong(tu_id,thu_tu,la_nhom,mo_ta,khoa,ma,hang,don_vi,so_luong,don_gia,trang_thai,ly_do,ghi_chu) VALUES(?,?,0,?,?,'','',?,?,NULL,'cho','','')",
            params![tu, tt + 1 + i as i64, d.mo_ta.trim(), khop::khoa(&d.mo_ta), d.don_vi.trim(), d.so_luong])?;
    }
    tx.commit()?;
    xong_bg(&c, bg)
}
async fn dong_sua(State(a): S, Path(id): Path<i64>, Json(d): Json<DongSua>) -> Kq {
    d.kiem()?;
    let kho = a.kho();
    let mut c = a.db();
    let (_, bg) = tu_cua_dong(&c, id)?;
    let khoa = khop::khoa(&d.mo_ta);
    let tx = c.transaction()?;
    let (ma0, gia0, hang0, khoa0, tt0, ly0): (String, Option<i64>, String, String, String, String) = tx.query_row("SELECT ma,don_gia,hang,khoa,trang_thai,ly_do FROM dong WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?;
    tx.execute("UPDATE dong SET mo_ta=?,khoa=?,ma=?,hang=?,don_vi=?,so_luong=?,don_gia=?,ghi_chu=? WHERE id=?", params![d.mo_ta.trim(), khoa, d.ma.trim(), d.hang.trim(), d.don_vi.trim(), d.so_luong, d.don_gia, d.ghi_chu.trim(), id])?;
    let doi = ma0 != d.ma.trim() || gia0 != d.don_gia || hang0 != d.hang.trim();
    let may = kho.tu_dien(&d.mo_ta, "", None);
    let (tt, ly) = if d.theo_mo_ta && d.don_gia.is_some() && may.don_gia == d.don_gia && may.ma == d.ma.trim() { (may.trang_thai.as_str(), may.ly_do.as_str()) }
        else if d.don_gia.is_some() { ("tay", "") } else { ("chua", "") };
    // Đổi mô tả mà không đụng tới mã máy đã tự điền: mã cũ không còn căn cứ, để trống chờ dò lại.
    const DA_SUA: &str = "Mô tả đã sửa nhưng mã và giá vẫn như cũ";
    let chi_doi_mo_ta = khoa0 != khoa && !d.la_nhom && !doi && !d.nho && !d.theo_mo_ta;
    let do_lai = chi_doi_mo_ta && (d.don_gia.is_none() || (matches!(tt0.as_str(), "dung" | "can_kiem") && ly0 != DA_SUA));
    if do_lai {
        tx.execute("UPDATE dong SET ma=CASE WHEN don_gia IS NULL THEN ma ELSE '' END,hang='',don_gia=NULL,trang_thai='cho',ly_do='' WHERE id=?", [id])?;
    } else if chi_doi_mo_ta {
        // Mã do người dùng tự chọn thì giữ, chỉ nhắc kiểm lại.
        tx.execute("UPDATE dong SET trang_thai='can_kiem',ly_do=? WHERE id=?", params![DA_SUA, id])?;
    } else if doi || d.ap_dung || d.nho || d.theo_mo_ta {
        tx.execute("UPDATE dong SET trang_thai=?,ly_do=? WHERE id=?", params![tt, ly, id])?;
    }
    if d.ap_dung && !chi_doi_mo_ta {
        tx.execute("UPDATE dong SET ma=?,hang=?,don_vi=CASE WHEN don_vi='' THEN ? ELSE don_vi END,don_gia=?,trang_thai=?,ly_do=? WHERE khoa=? AND la_nhom=0 AND tu_id IN (SELECT id FROM tu_dien WHERE bao_gia_id=?)", params![d.ma.trim(), d.hang.trim(), d.don_vi.trim(), d.don_gia, tt, ly, khoa, bg])?;
    }
    if d.nho { csdl::luu_ghi_nho(&tx, &d.mo_ta, &d.ma, &d.hang, d.don_gia)? }
    tx.commit()?;
    if d.nho { a.tai_lai(&c)? }
    xong_bg(&c, bg)
}
async fn dong_xoa(State(a): S, Path(id): Path<i64>) -> Kq {
    let c = a.db();
    let (_, bg) = tu_cua_dong(&c, id)?;
    c.execute("DELETE FROM dong WHERE id=?", [id])?;
    xong_bg(&c, bg)
}
async fn dong_chuyen(State(a): S, Path(id): Path<i64>, Json(x): Json<Chuyen>) -> Kq {
    let mut c = a.db();
    let (_, bg) = tu_cua_dong(&c, id)?;
    doi_cho(&mut c, "dong", "tu_id", id, x.len)?;
    xong_bg(&c, bg)
}

#[derive(Deserialize)]
struct MoTa { #[serde(default)] mo_ta: String, #[serde(default)] ma: String }
/// Mã phù hợp với câu mô tả, kèm bộ lọc nên chọn sẵn để người dùng xem tiếp các mã tương đương.
async fn goi_y(State(a): S, Query(m): Query<MoTa>) -> Json<Value> {
    let k = a.kho();
    let ds = k.goi_y(&m.mo_ta);
    // Mã đang dùng được ưu tiên làm mốc, không có thì lấy mã gợi ý đầu tiên. Bộ nhiều món thì lấy món đầu.
    let moc = [Some(m.ma.as_str()), ds.first().map(|x| x.ma.as_str())].into_iter().flatten()
        .flat_map(|x| [Some(x), x.split(" + ").next(), x.split(" | ").next()]).flatten()
        .find_map(|x| k.theo_ma.get(&khop::chuan_ma(x)).map(|&i| &k.sp[i]));
    let bo = moc.map(|p| {
        let loc: serde_json::Map<String, Value> = [thong_so::CUC, thong_so::DONG, "Setting Current (A)", "Measurement Range"].iter()
            .filter_map(|c| Some((c.to_string(), json!(thong_so::lay(&p.ts, c)?)))).collect();
        json!({ "nhom": p.trang, "loc": loc })
    });
    // Kết quả tự điền theo mô tả, dùng cho nút "Cập nhật giá theo mô tả" trong hộp sửa vật tư.
    let kq = k.tu_dien(&m.mo_ta, "", None);
    let dv = don_vi_cua(&k, &kq.ma);
    Json(json!({ "ds": ds, "bo": bo, "kq": kq, "don_vi": dv }))
}

// ---------- Cài đặt ----------
async fn cd_xem(State(a): S) -> Kq {
    let c = a.db();
    let mut v = csdl::doc_cai_dat(&c)?;
    let h: Vec<String> = c.prepare("SELECT ten FROM hinh")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    v["hinh"] = json!(h);
    v["lech"] = json!(bg_lech(&c, &v)?);
    Ok(Json(v))
}
const MUC_LAM_TRON: [i64; 6] = [1, 10, 100, 1000, 10000, 100000];
/// Các báo giá còn nháp đang dùng cách tính khác với cài đặt. Báo giá đã gửi, đã chốt thì không đụng tới.
fn bg_lech(c: &Connection, cd: &Value) -> rusqlite::Result<Vec<Value>> {
    c.prepare("SELECT id,so,he_so,vat,lam_tron,(SELECT count(*) FROM tu_dien t WHERE t.bao_gia_id=b.id AND t.he_so IS NOT NULL) FROM bao_gia b WHERE trang_thai='nhap' AND (abs(he_so-?1)>1e-9 OR abs(vat-?2)>1e-9 OR lam_tron<>?3) ORDER BY id DESC")?
        .query_map(params![cd["he_so"].as_f64(), cd["vat"].as_f64(), cd["lam_tron"].as_i64()], |r| Ok(json!({ "id": r.get::<_, i64>(0)?, "so": r.get::<_, String>(1)?, "he_so": r.get::<_, f64>(2)?, "vat": r.get::<_, f64>(3)?, "lam_tron": r.get::<_, i64>(4)?, "tu_rieng": r.get::<_, i64>(5)? })))?.collect()
}
#[derive(Deserialize)]
struct ApDungCaiDat { id: Vec<i64> }
/// Đưa hệ số, thuế và mức làm tròn trong cài đặt vào các báo giá nháp được chọn.
async fn cd_ap_dung(State(a): S, Json(x): Json<ApDungCaiDat>) -> Kq {
    let mut c = a.db();
    let cd = csdl::doc_cai_dat(&c)?;
    let tx = c.transaction()?;
    let mut n = 0;
    for id in x.id {
        n += tx.execute("UPDATE bao_gia SET he_so=?,vat=?,lam_tron=?,sua_luc=datetime('now','localtime') WHERE id=? AND trang_thai='nhap'", params![cd["he_so"].as_f64(), cd["vat"].as_f64(), cd["lam_tron"].as_i64(), id])?;
    }
    tx.commit()?;
    Ok(Json(json!({ "so_luong": n })))
}
async fn cd_sua(State(a): S, Json(v): Json<Value>) -> Kq {
    let so = |k: &str| v.get(k).map(|x| x.as_f64().unwrap_or(-1.0));
    if so("he_so").is_some_and(|x| !(x > 0.0 && x < 100.0)) { return Err(sai("Hệ số giá bán phải lớn hơn 0")) }
    if so("vat").is_some_and(|x| !(0.0..=100.0).contains(&x)) { return Err(sai("Thuế VAT phải từ 0 đến 100")) }
    if so("lam_tron").is_some_and(|x| !MUC_LAM_TRON.contains(&(x as i64))) { return Err(sai("Mức làm tròn không hợp lệ")) }
    let c = a.db();
    csdl::ghi_cai_dat(&c, &v)?;
    a.tai_lai(&c)?;
    Ok(Json(json!({ "ok": true })))
}
fn ten_hinh(t: &str) -> Result<(), Loi> {
    if ["qr", "dau_ky", "dau_trang"].contains(&t) { Ok(()) } else { Err(sai("Tên hình không hợp lệ")) }
}
async fn hinh_xem(State(a): S, Path(t): Path<String>) -> Kq<Response> {
    let b: Vec<u8> = a.db().query_row("SELECT du_lieu FROM hinh WHERE ten=?", [t], |r| r.get(0))?;
    let kieu = if b.starts_with(&[0xff, 0xd8]) { "image/jpeg" } else { "image/png" };
    Ok(([(header::CONTENT_TYPE, kieu)], b).into_response())
}
async fn hinh_sua(State(a): S, Path(t): Path<String>, m: Multipart) -> Kq {
    ten_hinh(&t)?;
    let (b, _, _) = gom(m).await?;
    if !(b.starts_with(&[0x89, b'P', b'N', b'G']) || b.starts_with(&[0xff, 0xd8])) || rust_xlsxwriter::Image::new_from_buffer(&b).is_err() { return Err(sai("Hãy chọn ảnh PNG hoặc JPG")) }
    a.db().execute("INSERT OR REPLACE INTO hinh VALUES(?,?)", params![t, b])?;
    Ok(Json(json!({ "ok": true })))
}
async fn hinh_xoa(State(a): S, Path(t): Path<String>) -> Kq {
    can(a.db().execute("DELETE FROM hinh WHERE ten=?", [t])?)
}

// ---------- Cập nhật phần mềm ----------
async fn cho_xong<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, Loi> {
    tokio::task::spawn_blocking(f).await.map_err(|_| "Có lỗi bất ngờ khi cập nhật".to_string()).and_then(|x| x).map_err(|e| Loi(StatusCode::BAD_GATEWAY, e))
}
async fn cn_xem() -> Kq {
    let m = cho_xong(cap_nhat::kiem_tra).await?;
    Ok(Json(json!({ "ban_nay": cap_nhat::BAN_NAY, "ban_moi": m })))
}
async fn cn_cai(State(a): S) -> Kq {
    let m = cho_xong(move || {
        let m = cap_nhat::kiem_tra()?.ok_or("Phần mềm đang là bản mới nhất")?;
        let p = cap_nhat::tai_bo_cai(&m, &a.dl)?;
        // Chép dữ liệu ra một tệp riêng trước khi thay phần mềm.
        let sao = a.dl.join("du_lieu_truoc_cap_nhat.db");
        let _ = std::fs::remove_file(&sao);
        a.db().execute("VACUUM INTO ?", [sao.to_string_lossy()]).map_err(|e| format!("Không sao lưu được dữ liệu nên chưa cập nhật: {e}"))?;
        cap_nhat::chay_bo_cai(&p)?;
        Ok(m)
    }).await?;
    Ok(Json(json!({ "phien_ban": m.phien_ban })))
}

/// Chỉ nhận yêu cầu từ chính cửa sổ phần mềm, để trang web khác mở trong trình duyệt không gọi được vào đây.
async fn chan_ngoai(State(a): S, h: HeaderMap, r: Request, next: Next) -> Response {
    a.lan_cuoi.store(chrono::Utc::now().timestamp(), Ordering::Relaxed);
    let host = h.get(header::HOST).and_then(|x| x.to_str().ok()).unwrap_or("");
    let ten = host.rsplit_once(':').map_or(host, |x| x.0);
    let goc_dung = h.get(header::ORIGIN).is_none_or(|o| o.to_str().is_ok_and(|o| o == format!("http://{host}")));
    if !["127.0.0.1", "localhost"].contains(&ten) || (r.method() != Method::GET && !goc_dung) {
        return Loi(StatusCode::FORBIDDEN, "Yêu cầu bị từ chối".into()).into_response();
    }
    let mut p = next.run(r).await;
    p.headers_mut().entry(header::CACHE_CONTROL).or_insert(header::HeaderValue::from_static("no-store"));
    p
}

pub fn duong_dan(a: Arc<App>) -> Router {
    Router::new()
        .route("/", get(|| async { Html(include_str!("../static/index.html")) }))
        .route("/app.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../static/app.js")) }))
        .route("/so_do.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../static/so_do.js")) }))
        // pdf.js của Mozilla (giấy phép Apache 2.0), dùng để đọc và vẽ bản vẽ PDF ngay trong máy.
        .route("/pdfjs/pdf.min.mjs", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_bytes!("../static/pdfjs/pdf.min.mjs").as_slice()) }))
        .route("/pdfjs/pdf.worker.min.mjs", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_bytes!("../static/pdfjs/pdf.worker.min.mjs").as_slice()) }))
        .route("/style.css", get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], include_str!("../static/style.css")) }))
        .route("/bieu_tuong.png", get(|| async { ([(header::CONTENT_TYPE, "image/png")], include_bytes!("../static/bieu_tuong.png").as_slice()) }))
        .route("/logo.png", get(|| async { ([(header::CONTENT_TYPE, "image/png")], include_bytes!("../static/logo.png").as_slice()) }))
        .route("/api/suc-khoe", get(|| async { Json(json!({ "ung_dung": "bao_gia_tu_dien", "phien_ban": env!("CARGO_PKG_VERSION") })) }))
        .route("/api/vat-tu", get(vt_ds).post(vt_them))
        .route("/api/vat-tu/nhap", post(vt_nhap))
        .route("/api/vat-tu/{id}", put(vt_sua).delete(vt_xoa))
        .route("/api/vat-tu/{id}/tep", get(tep_ds).post(tep_them).layer(DefaultBodyLimit::max(300 * 1024 * 1024)))
        .route("/api/tep/{id}", get(tep_mo).delete(tep_xoa))
        .route("/api/khach-hang", get(kh_ds).post(kh_them))
        .route("/api/khach-hang/{id}", put(kh_sua).delete(kh_xoa))
        .route("/api/ghi-nho", get(gn_ds).post(gn_them))
        .route("/api/ghi-nho/{id}", put(gn_sua).delete(gn_xoa))
        .route("/api/bao-gia", get(bg_ds).post(bg_them))
        .route("/api/bao-gia/nhap", post(bg_nhap))
        .route("/api/bao-gia/tu-so-do", post(bg_tu_so_do))
        .route("/api/bao-gia/{id}", get(bg_xem).put(bg_sua).delete(bg_xoa))
        .route("/api/bao-gia/{id}/chep", post(bg_chep))
        .route("/api/bao-gia/{id}/cap-nhat-gia", post(bg_cap_nhat_gia))
        .route("/api/bao-gia/{id}/xuat", get(bg_xuat))
        .route("/api/bao-gia/{id}/tu", post(tu_them))
        .route("/api/tu/{id}", put(tu_sua).delete(tu_xoa))
        .route("/api/tu/{id}/chep", post(tu_chep))
        .route("/api/tu/{id}/chuyen", post(tu_chuyen))
        .route("/api/tu/{id}/dong", post(dong_them))
        .route("/api/tu/{id}/nhieu-dong", post(dong_them_nhieu))
        .route("/api/dong/{id}", put(dong_sua).delete(dong_xoa))
        .route("/api/dong/{id}/chuyen", post(dong_chuyen))
        .route("/api/goi-y", get(goi_y))
        .route("/api/cai-dat", get(cd_xem).put(cd_sua))
        .route("/api/cai-dat/ap-dung", post(cd_ap_dung))
        .route("/api/hinh/{ten}", get(hinh_xem).post(hinh_sua).delete(hinh_xoa))
        .route("/api/cap-nhat", get(cn_xem).post(cn_cai))
        .layer(DefaultBodyLimit::max(60 * 1024 * 1024))
        .layer(axum::middleware::from_fn_with_state(a.clone(), chan_ngoai))
        .with_state(a)
}
