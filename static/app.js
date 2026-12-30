'use strict';
const $ = (s, g = document) => g.querySelector(s);
const chinh = $('#chinh'), hop = $('#hop');
/** Mỗi tab có khung riêng, chuyển tab chỉ ẩn hiện khung nên việc đang làm dở ở tab kia còn nguyên. */
const KHUNG = {};
const khung = t => KHUNG[t] ||= Object.assign(chinh.appendChild(document.createElement('section')), { hidden: true, id: 'tab-' + t });
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const tien = n => n == null ? '' : Math.round(n).toLocaleString('vi-VN');
const ngay = s => (s || '').split('-').reverse().join('/');
const soGon = n => Number(n).toLocaleString('vi-VN', { maximumFractionDigits: 3 });
/** Đọc số tiền người dùng gõ: 1.250.000 hay 1250000 đều được. Ô trống là chưa có giá. */
function docTien(s) {
  s = String(s).trim();
  if (!s) return null;
  const n = Number(s.replace(/[.\s,đ₫]/g, ''));
  if (!Number.isFinite(n)) throw Error('Đơn giá phải là số, ví dụ 1.250.000');
  return n;
}
/** Đọc số lượng, hệ số: chấp nhận cả 1,6 và 1.6. */
function docSo(s, ten) {
  const n = Number(String(s).trim().replace(',', '.'));
  if (String(s).trim() === '' || !Number.isFinite(n)) throw Error(`${ten} phải là số`);
  return n;
}

async function goi(url, tc = {}) {
  let r;
  try {
    const { json, ...k } = tc;
    if (json !== undefined) { k.body = JSON.stringify(json); k.headers = { 'Content-Type': 'application/json' }; }
    r = await fetch('/api/' + url, k);
  } catch { throw Error('Phần mềm đã dừng. Hãy đóng cửa sổ này và mở lại phần mềm.'); }
  const d = await r.json().catch(() => ({}));
  if (!r.ok) throw Error(d.loi || 'Dữ liệu gửi đi chưa đúng, hãy kiểm tra lại các ô vừa nhập');
  return d;
}
const them = (u, json = {}) => goi(u, { method: 'POST', json });
const sua = (u, json) => goi(u, { method: 'PUT', json });
const xoa = u => goi(u, { method: 'DELETE' });

function bao(s, sai) {
  const d = document.createElement('div');
  d.textContent = s; if (sai) d.className = 'sai';
  $('#bao').append(d);
  setTimeout(() => d.remove(), sai ? 7000 : 3000);
}

/* ---------- Hộp thoại ---------- */
let xuLyHop = null;
/** Mở hộp thoại. `luu(form)` chạy khi bấm nút chính; báo lỗi thì hộp vẫn mở. */
function moHop({ tieu_de, phu = '', than, nut = 'Lưu', luu, rong, nguy, trai = '', huy = 'Hủy' }) {
  hop.className = rong ? 'rong' : '';
  hop.innerHTML = `<form method="dialog" novalidate><div class="hd"><h2>${esc(tieu_de)}</h2>${phu ? `<p>${esc(phu)}</p>` : ''}</div>
    <div class="bd">${than}<div class="loi" hidden role="alert"></div></div>
    <div class="ft">${trai ? `<div class="trai">${trai}</div>` : ''}<button type="button" data-dong>${esc(huy)}</button>${nut ? `<button class="${nguy ? 'nguy' : 'ch'}" type="submit">${esc(nut)}</button>` : ''}</div></form>`;
  xuLyHop = luu;
  if (!hop.open) hop.showModal();
  const o = $('[autofocus]', hop); if (o) { o.focus(); o.select?.(); }
}
hop.addEventListener('click', e => { if (e.target.closest('[data-dong]')) hop.close(); });
hop.addEventListener('submit', async e => {
  e.preventDefault();
  const n = $('button[type=submit]', hop), l = $('.loi', hop);
  if (!n || n.disabled) return;
  n.disabled = true; l.hidden = true;
  try { if (await xuLyHop?.(e.target) !== false) hop.close(); }
  catch (x) { l.textContent = x.message; l.hidden = false; l.scrollIntoView({ block: 'nearest' }); }
  n.disabled = false;
});
const hoi = (tieu_de, noi_dung, nut, lam) => moHop({ tieu_de, than: `<p>${esc(noi_dung)}</p>`, nut, nguy: true, luu: lam });
const o = (nhan, ten, gt = '', them = '') => `<label class="o">${esc(nhan)}<input name="${ten}" value="${esc(gt)}" ${them}></label>`;
const lay = f => Object.fromEntries(new FormData(f));

// Các lần ghi vào báo giá chạy nối tiếp để không ghi đè nhau.
let hangDoi = Promise.resolve();

/* ---------- Danh sách báo giá ---------- */
const TT = { nhap: ['Nháp', 'n-xam'], da_gui: ['Đã gửi', 'n-xanh'], chot: ['Đã chốt', 'n-luc'], truot: ['Không trúng', 'n-do'] };
const nhanTT = t => `<span class="nhan ${(TT[t] || TT.nhap)[1]}">${(TT[t] || TT.nhap)[0]}</span>`;
let dsBG = [], timBG = '';
async function trangBaoGia(con = () => true) {
  dsBG = await goi('bao-gia');
  if (!con()) return;
  khung('bao-gia').innerHTML = `<div class="dau"><h1>Báo giá</h1><button data-act="bg-moi">Tạo báo giá trống</button><button data-act="bg-so-do">Đọc sơ đồ một sợi (PDF)</button><button class="ch" data-act="bg-nhap">Nhập biểu của khách (Excel)</button></div>
  <div class="the">${dsBG.length ? `<div class="loc"><input type="search" id="tim-bg" value="${esc(timBG)}" placeholder="Tìm theo số báo giá, khách hàng, tên biểu" aria-label="Tìm báo giá"></div><div class="cuon"><table><thead><tr><th>Số báo giá</th><th>Khách hàng</th><th>Tên biểu</th><th>Ngày</th><th class="so">Số tủ</th><th class="so">Tổng cộng (gồm VAT)</th><th>Trạng thái</th><th></th></tr></thead><tbody id="ds-bg"></tbody></table></div>`
    : `<div class="trong"><h2>Chưa có báo giá nào</h2><p>Nhập tệp Excel yêu cầu báo giá của khách, phần mềm sẽ tự điền mã và giá theo bảng giá.</p><button class="ch" data-act="bg-nhap">Nhập biểu của khách</button></div>`}</div>`;
  if (dsBG.length) { veDsBG(timBG); $('#tim-bg').oninput = e => { timBG = e.target.value; veDsBG(timBG); }; }
}
function veDsBG(q) {
  q = q.toLowerCase();
  const d = dsBG.filter(b => `${b.so} ${b.khach || ''} ${b.tieu_de}`.toLowerCase().includes(q));
  $('#ds-bg').innerHTML = d.map(b => `<tr><td><a href="#/bao-gia/${b.id}"><b>${esc(b.so)}</b></a></td><td>${esc(b.khach) || '<span class="mo">Chưa chọn</span>'}</td><td>${esc(b.tieu_de)}</td><td>${ngay(b.ngay)}</td><td class="so">${b.so_tu}</td>
    <td class="so"><b>${tien(b.tong_cong)}</b>${b.thieu ? `<br><span class="nhan n-do">${b.thieu} dòng chưa có giá</span>` : ''}</td><td>${nhanTT(b.trang_thai)}</td>
    <td><div class="tac an"><button data-act="bg-chep" data-id="${b.id}">Nhân bản</button><button class="xoa" data-act="bg-xoa" data-id="${b.id}">Xóa</button></div></td></tr>`).join('') || '<tr><td colspan="8" class="trong">Không có báo giá nào khớp</td></tr>';
}
function hopNhapBieu() {
  moHop({
    tieu_de: 'Nhập biểu yêu cầu báo giá', nut: 'Nhập và dò mã',
    than: `<label class="o">Tệp Excel của khách<input type="file" name="tep" accept=".xlsx,.xls,.xlsm" required></label><div id="chon-trang"></div>
      <p class="mo nh">Biểu cần có dòng tiêu đề với cột tên thiết bị và cột số lượng. Cột mã, hãng, đơn vị có thì phần mềm đọc luôn.</p>`,
    async luu(f) {
      const d = new FormData(f);
      if (!d.get('tep')?.size) throw Error('Chưa chọn tệp');
      const r = await goi('bao-gia/nhap', { method: 'POST', body: d });
      if (r.chon_trang) {
        $('#chon-trang').innerHTML = `<label class="o">Tệp có nhiều trang tính, chọn trang cần báo giá<select name="trang">${r.chon_trang.map(t => `<option value="${esc(t.ten)}">${esc(t.ten)}${t.an ? ' (đang ẩn)' : ''}</option>`).join('')}</select></label>`;
        return false;
      }
      location.hash = '#/bao-gia/' + r.id;
    }
  });
  $('[name=tep]', hop).onchange = () => { $('#chon-trang').innerHTML = ''; };
}

/* ---------- Chi tiết báo giá ---------- */
let bg = null, tuChon = null, cheDo = 'tu';
const tatCaDong = () => bg.tu.flatMap(t => t.dong.filter(d => !d.la_nhom).map(d => ({ ...d, tu: t })));
const timDong = id => { for (const t of bg.tu) { const d = t.dong.find(x => x.id === id); if (d) return { ...d, tu: t }; } };
/** Tủ và chế độ đang xem của từng báo giá, để mở lại là về đúng chỗ. */
const nhoBG = {};
async function trangChiTiet(id, con = () => true) {
  const r = await goi('bao-gia/' + id);
  if (!con()) return;
  bg = r;
  const n = nhoBG[id];
  tuChon = bg.tu.some(t => t.id === n?.tu) ? n.tu : bg.tu[0]?.id; cheDo = n?.cheDo || 'tu';
  veChiTiet();
}
function nhanDong(t) { if (bg?.id !== t.id) return; bg = t; if (!bg.tu.some(x => x.id === tuChon)) tuChon = bg.tu[0]?.id; veChiTiet(); }
/** Dòng vừa nhập nhanh, chưa bấm Cập nhật giá. */
const dangCho = d => d.don_gia == null && d.trang_thai === 'cho';
function nhomXuLy() {
  const m = new Map();
  for (const d of tatCaDong()) if (!dangCho(d) && (d.don_gia == null || d.trang_thai === 'can_kiem')) {
    const k = d.khoa + (d.don_gia == null ? '|0' : '|1' + d.ma);
    m.has(k) ? m.get(k).push(d) : m.set(k, [d]);
  }
  return [...m.values()].sort((a, b) => (a[0].don_gia != null) - (b[0].don_gia != null));
}
function veChiTiet() {
  const cuon = $('.ds-tu .cuon-doc')?.scrollTop || 0;
  const dg = document.activeElement?.id?.startsWith('nhanh-') ? { id: document.activeElement.id, a: document.activeElement.selectionStart, b: document.activeElement.selectionEnd } : null;
  const xl = nhomXuLy(), cho = tatCaDong().filter(dangCho).length, thieu = bg.thieu - cho;
  if (cheDo === 'xu_ly' && !xl.length) cheDo = 'tu';
  nhoBG[bg.id] = { tu: tuChon, cheDo };
  const phu = [bg.khach?.ten || 'Chưa chọn khách hàng', ngay(bg.ngay), bg.tieu_de].filter(Boolean).map(esc).join(' · ');
  khung('bao-gia').innerHTML = `<div class="dau"><a class="nut ve" href="#/bao-gia"><span aria-hidden="true">←</span> Danh sách</a><div class="td"><h1>${esc(bg.so)} ${nhanTT(bg.trang_thai)}</h1><p>${phu}</p></div>
    <button data-act="bg-tt">Sửa thông tin</button><button data-act="bg-gia">Cập nhật giá</button><button class="ch" data-act="bg-xuat">Xuất Excel</button></div>
  <div class="the tt"><dl><div><dt>Tổng giá vốn</dt><dd>${tien(bg.tong_von)}</dd></div><div><dt>Hệ số giá bán</dt><dd>${soGon(bg.he_so)}</dd></div><div><dt>Tổng giá bán</dt><dd>${tien(bg.tong)}</dd></div><div><dt>Thuế VAT ${soGon(bg.vat)}%</dt><dd>${tien(bg.tien_vat)}</dd></div><div><dt>Tổng cộng gồm VAT</dt><dd>${tien(bg.tong_cong)} đ</dd></div></dl>
  ${cho ? `<div class="canh cho"><span><b>${cho} thiết bị chưa điền mã và giá.</b> Nhập xong danh sách thì bấm Cập nhật giá.</span><button class="nho ch" data-act="bg-gia">Cập nhật giá</button></div>` : ''}
  ${xl.length ? `<div class="canh"><span>${thieu ? `<b>${thieu} dòng chưa có giá</b>, tổng tiền chưa đủ. ` : ''}${bg.can_kiem ? `${bg.can_kiem} dòng cần kiểm lại mã.` : ''}</span><button class="nho" data-act="xu-ly">${cheDo === 'xu_ly' ? 'Quay lại từng tủ' : 'Xử lý lần lượt'}</button></div>` : ''}</div>
  ${cheDo === 'xu_ly' ? veXuLy(xl) : `<div class="bg"><aside class="the ds-tu"><header><h2>${bg.tu.length} tủ</h2><button class="nho" data-act="tu-moi">Thêm tủ</button></header><div class="cuon-doc">${bg.tu.map((t, i) => `<button class="muc ${t.id === tuChon ? 'chon' : ''}" data-act="tu-chon" data-id="${t.id}" ${t.id === tuChon ? 'aria-current="true"' : ''}><span class="mo">${i + 1}</span><span class="t">${esc(t.ten)}</span>${t.thieu ? `<span class="nhan n-do" title="Số dòng chưa có giá">${t.thieu}</span>` : '<span></span>'}<span class="g">${soGon(t.so_luong)} × ${tien(t.don_gia_ban)}</span></button>`).join('')}</div></aside>${veTu()}</div>`}`;
  const c = $('.ds-tu .cuon-doc'); if (c) c.scrollTop = cuon;
  if (dg) { const x = $('#' + dg.id); x?.focus({ preventScroll: true }); x?.setSelectionRange(dg.a, dg.b); }
}
const DD = { dung: '', nho: ['Đã ghi nhớ', 'n-luc'], tay: ['Tự nhập', 'n-xam'], can_kiem: ['Cần kiểm', 'n-vang'], chua: ['Chưa có giá', 'n-do'], cho: ['Chờ cập nhật giá', 'n-xam'] };
const nhanD = d => { const x = dangCho(d) ? DD.cho : d.don_gia == null ? DD.chua : DD[d.trang_thai]; return x ? `<span class="nhan ${x[1]}">${x[0]}</span>` : ''; };
const veMa = m => esc(m).replace(/ \| /g, '<br>').replace(/ \+ /g, ' +<br>');
function veTu() {
  const t = bg.tu.find(x => x.id === tuChon);
  if (!t) return `<div class="the trong"><h2>Báo giá chưa có tủ nào</h2><button class="ch" data-act="tu-moi">Thêm tủ</button></div>`;
  return `<section class="the"><div class="tu-dau"><div class="k"><h2>${esc(t.ten)}</h2><p>Giá vốn ${tien(t.gia_von)} × hệ số ${soGon(t.he_so_dung)}${t.he_so != null ? ' (riêng tủ này)' : ''} = ${tien(t.don_gia_ban)} đ/${esc(t.don_vi).toLowerCase() || 'tủ'}</p></div>
    <button class="nho" data-act="tu-sua">Sửa tủ</button><button class="nho" data-act="tu-chep">Nhân bản</button><button class="nho" data-act="tu-len" aria-label="Chuyển tủ lên">↑</button><button class="nho" data-act="tu-xuong" aria-label="Chuyển tủ xuống">↓</button><button class="nho xoa" data-act="tu-xoa">Xóa tủ</button></div>
  <div class="cuon"><table><thead><tr><th>Thiết bị</th><th>Mã hàng</th><th>Hãng</th><th>ĐVT</th><th class="so">Số lượng</th><th class="so">Giá vốn</th><th class="so">Thành tiền</th><th></th></tr></thead><tbody>
  ${t.dong.map(d => {
    const tac = `<td><div class="tac an"><button data-act="d-sua" data-id="${d.id}">Sửa</button><button data-act="d-len" data-id="${d.id}" aria-label="Chuyển dòng lên">↑</button><button data-act="d-xuong" data-id="${d.id}" aria-label="Chuyển dòng xuống">↓</button><button class="xoa" data-act="d-xoa" data-id="${d.id}">Xóa</button></div></td>`;
    if (d.la_nhom) return `<tr class="nhom"><td colspan="7">${esc(d.mo_ta)}</td>${tac}</tr>`;
    return `<tr class="${d.don_gia == null && !dangCho(d) ? 'thieu' : ''}"><td class="mt">${esc(d.mo_ta)}${d.ghi_chu ? `<br><span class="mo nh">Ghi chú: ${esc(d.ghi_chu)}</span>` : ''}</td><td><span class="ma" title="${esc(d.ly_do)}">${veMa(d.ma)}</span> ${nhanD(d)}${d.trang_thai === 'can_kiem' || d.don_gia == null ? `<div class="mo nh">${esc(d.ly_do)}</div>` : ''}</td><td>${esc(d.hang)}</td><td>${esc(d.don_vi)}</td>
    <td class="so"><input class="o-so" inputmode="decimal" data-o="so_luong" data-id="${d.id}" value="${soGon(d.so_luong).replace(/\./g, '')}" aria-label="Số lượng"></td><td class="so"><input class="o-gia" inputmode="numeric" data-o="don_gia" data-id="${d.id}" value="${tien(d.don_gia)}" aria-label="Giá vốn"></td>
    <td class="so">${d.don_gia == null ? '' : tien(d.don_gia * d.so_luong)}</td>${tac}</tr>`;
  }).join('') || ''}
  <tr class="nhanh"><td colspan="4"><input id="nhanh-mt" value="${esc(nhanh[t.id]?.mt)}" placeholder="Gõ thiết bị rồi nhấn Enter, ví dụ: MCCB 3P 630A 50kA" aria-label="Nhập nhanh thiết bị" autocomplete="off"></td><td class="so"><input id="nhanh-sl" class="o-so" inputmode="decimal" value="${esc(nhanh[t.id]?.sl ?? '1')}" aria-label="Số lượng của thiết bị nhập nhanh"></td><td colspan="3"><button class="nho" data-act="nhanh-them">Thêm</button></td></tr>
  <tr class="nhanh-gy"><td colspan="8">Các thông số cách nhau bằng dấu cách. Dán được cả danh sách từ Excel vào ô này.</td></tr>
  <tr class="tong"><td colspan="6">Tổng giá vốn một tủ</td><td class="so">${tien(t.gia_von)}</td><td></td></tr></tbody></table></div>
  <div class="trang" style="justify-content:flex-start"><button data-act="d-moi">Chọn từ bảng giá</button><button data-act="d-nhom">Thêm dòng tiêu đề nhóm</button></div></section>`;
}

/* Nhập nhanh: gõ hoặc dán cả danh sách thiết bị trước, bấm Cập nhật giá một lần sau. */
const nhanh = {};
chinh.addEventListener('input', e => { if (e.target.id?.startsWith('nhanh-')) nhanh[tuChon] = { mt: $('#nhanh-mt').value, sl: $('#nhanh-sl').value }; });
chinh.addEventListener('keydown', e => { if (e.key === 'Enter' && !e.isComposing && e.target.id?.startsWith('nhanh-')) { e.preventDefault(); themNhanh().catch(x => bao(x.message, true)); } });
chinh.addEventListener('paste', e => {
  if (e.target.id !== 'nhanh-mt') return;
  const chu = e.clipboardData.getData('text/plain');
  if (!/[\n\t]/.test(chu.trim())) return;
  e.preventDefault();
  const ds = docDanhSach(chu);
  if (!ds.length) { bao('Không đọc được thiết bị nào trong phần vừa dán', true); return; }
  guiNhanh(tuChon, ds).then(() => bao(`Đã thêm ${ds.length} thiết bị`)).catch(x => bao(x.message, true));
});
const guiNhanh = (tu, dong) => {
  const p = hangDoi.then(async () => nhanDong(await them(`tu/${tu}/nhieu-dong`, { dong })));
  hangDoi = p.catch(() => {});
  return p;
};
async function themNhanh() {
  const a = $('#nhanh-mt'), b = $('#nhanh-sl'), mt = a.value.trim();
  if (!mt) { a.focus(); return; }
  const cu = { mt: a.value, sl: b.value }, tu = tuChon, so_luong = docSo(b.value, 'Số lượng');
  // Xóa ô ngay để gõ tiếp được dòng sau trong lúc đang lưu.
  delete nhanh[tu]; a.value = ''; b.value = '1'; a.focus();
  try { await guiNhanh(tu, [{ mo_ta: mt, so_luong }]); }
  catch (x) { if (!nhanh[tu]?.mt) { nhanh[tu] = cu; veChiTiet(); } throw x; }
  $('#nhanh-mt')?.scrollIntoView({ block: 'nearest' });
}
/** Đọc phần dán từ Excel hoặc văn bản: mỗi dòng một thiết bị, cột chữ đầu tiên là mô tả, cột số đứng sau là số lượng. */
function docDanhSach(chu) {
  const hang = [['']];
  let nhay = false;
  for (let i = 0; i < chu.length; i++) {
    const c = chu[i], h = hang.at(-1);
    if (nhay) { if (c === '"') { if (chu[i + 1] === '"') { h[h.length - 1] += '"'; i++; } else nhay = false; } else h[h.length - 1] += c; }
    else if (c === '"' && h.at(-1) === '') nhay = true;
    else if (c === '\t') h.push('');
    else if (c === '\n') hang.push(['']);
    else if (c !== '\r') h[h.length - 1] += c;
  }
  const laSo = x => /^\d+(?:[.,]\d+)?$/.test(x), ra = [];
  for (const h of hang) {
    const o = h.map(x => x.trim());
    const i = o.length === 1 ? 0 : o.findIndex(x => x.length > 3 && /\p{L}/u.test(x));
    if (i < 0 || !o[i]) continue;
    const sau = o.slice(i + 1), sl = sau.find(laSo);
    if (!sl && /^(stt|tên|mô tả|thiết bị|nội dung|description|item)/i.test(o[i])) continue;
    ra.push({ mo_ta: o[i].replace(/^(?:\d+[.)]|[-•*])\s+/, ''), so_luong: sl ? Number(sl.replace(',', '.')) : 1, don_vi: sau.find(x => /^(cái|chiếc|bộ|lô|tủ|m|mét|hộp|con|thanh|cuộn|kg|pcs?|sets?|ea|lot|units?)$/i.test(x)) || '' });
  }
  return ra;
}
async function capNhatGia() {
  if ($('#nhanh-mt')?.value.trim()) await themNhanh();
  await hangDoi;
  const r = await them(`bao-gia/${bg.id}/cap-nhat-gia`, {}), k = r.ket_qua;
  nhanDong(r);
  const loi = [k.dien ? `Đã điền mã và giá cho ${k.dien} dòng.` : '', k.chua ? `${k.chua} dòng chưa tìm được, lý do ghi ở cột Mã hàng.` : ''].filter(Boolean).join(' ');
  if (!k.khac.length) { bao(loi || 'Tất cả các dòng đã có giá mới nhất'); return; }
  moHop({
    tieu_de: `${k.khac.length} dòng có giá khác bảng giá hiện tại`, phu: loi, huy: 'Giữ nguyên', nut: `Lấy giá mới cho ${k.khac.length} dòng`,
    than: `<div class="cuon khac-gia"><table><thead><tr><th>Thiết bị</th><th class="so">Trong báo giá</th><th class="so">Bảng giá</th></tr></thead><tbody>${k.khac.map(d => `<tr><td>${esc(d.mo_ta)}<br><span class="ma">${esc(d.ma)}</span></td><td class="so">${tien(d.cu)}${d.tay ? '<br><span class="mo nh">bạn tự nhập</span>' : ''}</td><td class="so"><b>${tien(d.moi)}</b></td></tr>`).join('')}</tbody></table></div>`,
    async luu() { const r = await them(`bao-gia/${bg.id}/cap-nhat-gia`, { doi_gia: true }); nhanDong(r); bao(`Đã lấy giá mới cho ${r.ket_qua.doi} dòng`); }
  });
}
function veXuLy(xl) {
  return `<section class="the"><div class="tu-dau"><div class="k"><h2>Các mục cần xử lý</h2><p>Những dòng cùng mô tả ở nhiều tủ được gộp lại, sửa một lần là xong cho tất cả.</p></div></div><div class="cuon"><table><thead><tr><th>Thiết bị</th><th>Có ở</th><th>Mã đang chọn</th><th class="so">Giá vốn</th><th>Lý do</th><th></th></tr></thead><tbody>
  ${xl.map(n => { const d = n[0]; return `<tr class="${d.don_gia == null ? 'thieu' : ''}"><td class="mt">${esc(d.mo_ta)}</td><td title="${esc(n.map(x => x.tu.ten).join(', '))}">${n.length > 1 ? n.length + ' dòng' : esc(d.tu.ten)}</td><td><span class="ma">${veMa(d.ma)}</span></td><td class="so">${tien(d.don_gia)}</td><td>${nhanD(d)}<div class="mo nh">${esc(d.ly_do)}</div></td>
    <td><div class="tac">${d.don_gia != null ? `<button data-act="d-dung" data-id="${d.id}">Đúng rồi</button>` : ''}<button data-act="d-sua" data-id="${d.id}">${d.don_gia == null ? 'Nhập giá' : 'Đổi mã'}</button></div></td></tr>`; }).join('')}</tbody></table></div></section>`;
}
const goc = d => ({ la_nhom: d.la_nhom, mo_ta: d.mo_ta, ma: d.ma, hang: d.hang, don_vi: d.don_vi, so_luong: d.so_luong, don_gia: d.don_gia, ghi_chu: d.ghi_chu });

/** Hộp sửa hoặc thêm vật tư, bên phải là các mã gợi ý lấy từ bảng giá. */
function hopDong(d, tuId) {
  const moi = !d;
  d = d || { mo_ta: '', ma: '', hang: '', don_vi: 'cái', so_luong: 1, don_gia: null, ghi_chu: '' };
  const giong = moi ? [] : tatCaDong().filter(x => x.khoa === d.khoa);
  const lo = d.don_vi.toLowerCase().trim() === 'lô';
  let theoMoTa = '';
  moHop({
    tieu_de: moi ? 'Thêm vật tư' : 'Sửa vật tư', phu: d.tu ? (/^tủ/i.test(d.tu.ten) ? '' : 'Tủ ') + d.tu.ten : '', rong: true,
    than: `<div class="hai"><div><label class="o">Mô tả thiết bị<textarea name="mo_ta" ${moi ? 'autofocus' : ''} rows="3">${esc(d.mo_ta)}</textarea></label>
      <div class="tu-dien"><button type="button" id="tu-dien">Cập nhật giá theo mô tả</button><span id="tu-dien-kq" class="nh" role="status"></span></div>
      ${o('Mã hàng', 'ma', d.ma)}<div class="luoi">${o('Hãng sản xuất', 'hang', d.hang)}${o('Đơn vị tính', 'don_vi', d.don_vi)}</div>
      <div class="luoi">${o('Số lượng', 'so_luong', soGon(d.so_luong).replace(/\./g, ''), 'inputmode="decimal"')}${o('Giá vốn một đơn vị (đồng)', 'don_gia', tien(d.don_gia), `inputmode="numeric" ${moi ? '' : 'autofocus'}`)}</div>
      ${o('Ghi chú (có in ra Excel)', 'ghi_chu', d.ghi_chu)}
      ${giong.length > 1 ? `<label class="tick"><input type="checkbox" name="ap_dung" ${lo ? '' : 'checked'}>Áp dụng mã và giá cho cả ${giong.length} dòng cùng mô tả trong báo giá này</label>` : ''}
      <label class="tick"><input type="checkbox" name="nho">Ghi nhớ mã và giá cho các báo giá sau</label></div>
      <div id="chon-ma"></div></div>`,
    nut: moi ? 'Thêm' : 'Lưu',
    async luu(f) {
      const v = lay(f);
      const b = { mo_ta: v.mo_ta, ma: v.ma, hang: v.hang, don_vi: v.don_vi, ghi_chu: v.ghi_chu, so_luong: docSo(v.so_luong, 'Số lượng'), don_gia: docTien(v.don_gia), ap_dung: !!v.ap_dung, nho: !!v.nho, theo_mo_ta: theoMoTa === [v.mo_ta.trim(), v.ma, v.don_gia].join('|') };
      nhanDong(moi ? await them(`tu/${tuId}/dong`, { ...b, tu_do: true }) : await sua('dong/' + d.id, b));
      bao(moi ? 'Đã thêm vật tư' : 'Đã lưu');
    }
  });
  const f = $('form', hop);
  const cm = chonMa($('#chon-ma'), {
    mo_ta: () => f.mo_ta.value.trim(), ma: () => f.ma.value.trim(),
    chon(g) { f.ma.value = g.ma; f.hang.value = g.hang; f.don_gia.value = g.gia ? tien(g.gia) : ''; if (moi && g.don_vi && !f.don_vi.value.trim()) f.don_vi.value = g.don_vi; },
  });
  // Điền mã, hãng, đơn vị, giá cho riêng dòng này. Chỉ điền vào ô, bấm Lưu mới ghi.
  $('#tu-dien').onclick = async e => {
    const n = e.currentTarget, l = $('#tu-dien-kq'), mt = f.mo_ta.value.trim();
    const noi = (s, k) => { l.textContent = s; l.className = 'nh ' + k; };
    if (!mt) { noi('Hãy ghi mô tả thiết bị trước', 'sai'); f.mo_ta.focus(); return; }
    n.disabled = true;
    try {
      const { kq, don_vi } = await goi('goi-y?' + new URLSearchParams({ mo_ta: mt }));
      if (!n.isConnected || f.mo_ta.value.trim() !== mt) return;
      if (kq.don_gia == null) { noi(kq.ly_do + '. Mã và giá bên dưới giữ nguyên.', 'sai'); return; }
      f.ma.value = kq.ma; f.hang.value = kq.hang || f.hang.value; f.don_gia.value = tien(kq.don_gia);
      if (!f.don_vi.value.trim()) f.don_vi.value = don_vi;
      theoMoTa = [mt, kq.ma, tien(kq.don_gia)].join('|');
      noi(kq.trang_thai === 'can_kiem' ? 'Đã điền, cần kiểm: ' + kq.ly_do : 'Đã điền. ' + kq.ly_do, kq.trang_thai === 'can_kiem' ? 'canh-chu' : 'dung');
      cm.moTaDoi();
    } catch (x) { noi(x.message, 'sai'); }
    finally { n.disabled = false; }
  };
  let cho; f.mo_ta.oninput = () => { $('#tu-dien-kq').textContent = ''; clearTimeout(cho); cho = setTimeout(cm.moTaDoi, 300); };
}
/**
 * Bộ chọn mã: các danh sách sổ xuống nối nhau (nhóm, dòng, số cực, dòng điện...) cộng ô gõ tự do.
 * Chọn ô nào thì các ô còn lại chỉ còn giá trị có hàng, nên không bao giờ phải dò cả nghìn mã.
 */
function chonMa(goc, { mo_ta, ma, chon }) {
  goc.innerHTML = `<h2>Chọn từ bảng giá</h2><input type="search" id="tim-gy" placeholder="Gõ mã, SKU hoặc thông số" aria-label="Gõ để tìm trong bảng giá"><div class="cac-loc" id="cac-loc"></div><div class="dem"><span id="dem-gy" class="mo nh"></span><button type="button" class="lk nh" id="ve-goi-y" hidden>Về gợi ý theo mô tả</button></div><div class="gy" id="gy"></div>`;
  const st = { q: '', nhom: '', dong: '', loc: {}, trang: 0 }, gy = $('#gy', goc), tim = $('#tim-gy', goc);
  let lan = 0, cho, goiY = [], tuDong = true, hien = [], thuTu = [], dem = {};
  const muc = g => `<button type="button" data-i="${hien.push(g) - 1}" ${g.ma === ma() ? 'aria-current="true"' : ''}>${g.tep?.find(t => t.anh) ? `<img src="${urlTep(g.tep.find(t => t.anh))}" alt="" loading="lazy">` : ''}<span class="ma">${esc(g.ma)}</span>${g.gia ? `<b class="so">${tien(g.gia)}</b>` : '<span class="mo nh so">Chưa có giá</span>'}<span class="q">${esc(g.quy_cach?.replaceAll('; ', ' · ') ?? thuTu.concat(Object.keys(g.ts).filter(k => !thuTu.includes(k))).filter(k => g.ts[k]).map(k => k === 'Mô tả' ? g.ts[k] : `${k}: ${g.ts[k]}`).join(' · '))}</span></button>`;
  async function tai(themTrang) {
    const n = ++lan;
    if (!themTrang) st.trang = 0;
    const co = st.q || st.nhom;
    const r = await goi('vat-tu?' + new URLSearchParams({ q: st.q, nhom: st.nhom, dong: st.dong, loc: JSON.stringify(st.loc), trang: st.trang, sl: co ? 40 : 0 }));
    if (n !== lan || !goc.isConnected) return;
    thuTu = r.cot.map(c => c.ten); dem = Object.fromEntries(r.nhom);
    const sp = Object.entries(r.dong_sp).sort((a, b) => b[1] - a[1]), dangChon = k => k === '@nhom' ? st.nhom : k === '@dong' ? st.dong : st.loc[k];
    // Ô lọc: loại hàng luôn có, thêm tối đa 6 thông số còn phân biệt được các mã.
    const cot = r.cot.filter(c => c.ten !== 'Remark' && (st.loc[c.ten] || c.loc.length > 1)).slice(0, 6);
    const oLoc = (nhan, k, ds, tat) => `<label class="o">${esc(nhan)}<select data-k="${esc(k)}" class="${dangChon(k) ? 'dang-loc' : ''}">${luaChon(ds, dangChon(k), tat)}</select></label>`;
    $('#cac-loc', goc).innerHTML = oLoc('Loại hàng', '@nhom', r.nhom, 'Chọn loại hàng') + (sp.length > 1 || st.dong ? oLoc('Dòng sản phẩm', '@dong', sp, 'Tất cả') : '') + (co ? cot.map(c => oLoc(c.ten, c.ten, c.loc, 'Tất cả')).join('') : '');
    $('#ve-goi-y', goc).hidden = tuDong || !goiY.length;
    const tren = tuDong ? goiY.slice(0, 5) : [], trung = new Set(tren.map(g => g.ma));
    if (!themTrang) { hien = []; gy.innerHTML = tren.length ? `<h3>Phù hợp với mô tả</h3>${tren.map(muc).join('')}` : ''; }
    gy.querySelector('.them-ma')?.remove();
    const ds = r.dong.filter(g => !trung.has(g.ma));
    $('#dem-gy', goc).textContent = co ? `${tien(r.tong)} mã khớp bộ lọc` : '';
    if (!co) gy.insertAdjacentHTML('beforeend', `<p>${tren.length ? '' : mo_ta() ? 'Chưa tìm được mã theo mô tả. ' : ''}Chọn loại hàng ở trên hoặc gõ vài ký tự của mã.</p>`);
    else if (!r.tong) gy.insertAdjacentHTML('beforeend', '<p>Không có mã nào khớp. Bỏ bớt một ô lọc, hoặc tự nhập mã và giá ở bên trái.</p>');
    else {
      if (tren.length && ds.length && !themTrang) gy.insertAdjacentHTML('beforeend', '<h3>Các mã khác cùng bộ lọc</h3>');
      gy.insertAdjacentHTML('beforeend', ds.map(muc).join(''));
      const con = r.tong - (st.trang + 1) * 40;
      if (con > 0) gy.insertAdjacentHTML('beforeend', `<button type="button" class="them-ma">Xem thêm, còn ${tien(con)} mã</button>`);
    }
    if (!themTrang) gy.scrollTop = 0;
  }
  const chay = p => tai(p).catch(x => { gy.innerHTML = `<p>${esc(x.message)}</p>`; });
  async function theoMoTa() {
    tuDong = true; Object.assign(st, { q: '', nhom: '', dong: '', loc: {} }); tim.value = '';
    const n = ++lan; goiY = [];
    if (mo_ta() || ma()) try {
      const r = await goi('goi-y?' + new URLSearchParams({ mo_ta: mo_ta(), ma: ma() }));
      if (n !== lan) return;
      goiY = r.ds; if (r.bo) Object.assign(st, { nhom: r.bo.nhom, loc: r.bo.loc });
    } catch { /* vẫn chọn tay được */ }
    chay();
  }
  tim.oninput = () => {
    clearTimeout(cho);
    cho = setTimeout(() => {
      // Bắt đầu gõ là tìm trên toàn bảng giá, bỏ các ô lọc do máy chọn sẵn; ô lọc người dùng tự chọn thì giữ.
      if (tuDong) Object.assign(st, { nhom: '', dong: '', loc: {} });
      tuDong = false; st.q = tim.value.trim(); chay();
    }, 200);
  };
  tim.onkeydown = e => {
    if (e.key === 'Enter') e.preventDefault();
    if (e.key === 'ArrowDown') { e.preventDefault(); $('[data-i]', gy)?.focus(); }
  };
  $('#cac-loc', goc).onchange = async e => {
    const k = e.target.dataset.k, v = e.target.value;
    tuDong = false;
    if (k === '@nhom') { Object.assign(st, { nhom: v, dong: '', loc: {} }); if (v && !dem[v]) tim.value = st.q = ''; }
    else if (k === '@dong') { st.dong = v; st.loc = {}; }
    else if (v) st.loc[k] = v; else delete st.loc[k];
    await chay();
    [...goc.querySelectorAll('select')].find(x => x.dataset.k === k)?.focus();
  };
  gy.onclick = e => {
    if (e.target.closest('.them-ma')) { st.trang++; chay(true); return; }
    const b = e.target.closest('[data-i]'); if (!b) return;
    chon(hien[b.dataset.i]);
    for (const x of gy.querySelectorAll('[aria-current]')) x.removeAttribute('aria-current');
    b.setAttribute('aria-current', 'true');
  };
  gy.onkeydown = e => {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const ds = [...gy.querySelectorAll('button')], i = ds.indexOf(document.activeElement) + (e.key === 'ArrowDown' ? 1 : -1);
    i < 0 ? tim.focus() : ds[i]?.focus();
  };
  $('#ve-goi-y', goc).onclick = theoMoTa;
  theoMoTa();
  return { moTaDoi() { if (tuDong) theoMoTa(); } };
}
function hopTu(t) {
  const x = t || { ten: '', ma: '', hang: '', don_vi: 'Tủ', so_luong: 1, he_so: null, ghi_chu: '' };
  moHop({
    tieu_de: t ? 'Sửa tủ' : 'Thêm tủ', nut: t ? 'Lưu' : 'Thêm',
    than: `${o('Tên tủ', 'ten', x.ten, 'autofocus')}<div class="luoi">${o('Mã tủ', 'ma', x.ma)}${o('Hãng sản xuất', 'hang', x.hang)}</div><div class="luoi">${o('Đơn vị tính', 'don_vi', x.don_vi)}${o('Số lượng', 'so_luong', soGon(x.so_luong).replace(/\./g, ''), 'inputmode="decimal"')}${o(`Hệ số giá bán riêng`, 'he_so', x.he_so == null ? '' : String(x.he_so).replace('.', ','), `inputmode="decimal" placeholder="Chung: ${soGon(bg.he_so)}"`)}</div>${o('Ghi chú (có in ra Excel)', 'ghi_chu', x.ghi_chu)}`,
    async luu(f) {
      const v = lay(f);
      const b = { ...v, so_luong: docSo(v.so_luong, 'Số lượng'), he_so: v.he_so.trim() ? docSo(v.he_so, 'Hệ số') : null };
      const r = t ? await sua('tu/' + t.id, b) : await them(`bao-gia/${bg.id}/tu`, b);
      if (!t) tuChon = r.tu.at(-1).id;
      nhanDong(r);
    }
  });
}
const chonLamTron = v => `<label class="o">Làm tròn giá bán mỗi tủ<select name="lam_tron">${[...new Set([1, 100, 1000, 10000, 100000, v])].sort((a, b) => a - b).map(x => `<option value="${x}" ${x === v ? 'selected' : ''}>${tien(x)} đồng</option>`).join('')}</select></label>`;
async function hopThongTin() {
  const kh = await goi('khach-hang'), k = bg.khach || {};
  moHop({
    tieu_de: 'Thông tin báo giá', rong: true,
    than: `<div class="hai"><div>${o('Số báo giá', 'so', bg.so)}${o('Tên biểu (in ở đầu trang chi tiết)', 'tieu_de', bg.tieu_de)}<div class="luoi">${o('Ngày', 'ngay', bg.ngay, 'type="date"')}<label class="o">Trạng thái<select name="trang_thai">${Object.entries(TT).map(([a, b]) => `<option value="${a}" ${a === bg.trang_thai ? 'selected' : ''}>${b[0]}</option>`).join('')}</select></label></div>
      <div class="luoi">${o('Hệ số giá bán', 'he_so', String(bg.he_so).replace('.', ','), 'inputmode="decimal"')}${o('Thuế VAT (%)', 'vat', String(bg.vat).replace('.', ','), 'inputmode="decimal"')}</div>${chonLamTron(bg.lam_tron)}<label class="o">Ghi chú nội bộ (không in ra)<textarea name="ghi_chu">${esc(bg.ghi_chu)}</textarea></label></div>
      <div><label class="o">Chọn khách hàng đã lưu<select id="chon-kh"><option value="">-- Nhập tay bên dưới --</option>${kh.map((x, i) => `<option value="${i}">${esc(x.ten)}</option>`).join('')}</select></label>
      ${o('Tên khách hàng', 'k_ten', k.ten)}${o('Người đại diện', 'k_dai_dien', k.dai_dien)}${o('Địa chỉ', 'k_dia_chi', k.dia_chi)}<div class="luoi">${o('Email', 'k_email', k.email)}${o('Số điện thoại', 'k_sdt', k.sdt)}${o('Mã số thuế', 'k_mst', k.mst)}</div>
      <label class="tick"><input type="checkbox" name="luu_kh">Lưu khách hàng này vào danh sách</label></div></div>`,
    async luu(f) {
      const v = lay(f), khach = {};
      for (const t of ['ten', 'dai_dien', 'dia_chi', 'email', 'sdt', 'mst']) khach[t] = v['k_' + t].trim();
      const b = { so: v.so, tieu_de: v.tieu_de, ngay: v.ngay, trang_thai: v.trang_thai, ghi_chu: v.ghi_chu, khach, he_so: docSo(v.he_so, 'Hệ số giá bán'), vat: docSo(v.vat, 'Thuế VAT'), lam_tron: +v.lam_tron };
      const r = await sua('bao-gia/' + bg.id, b);
      if (v.luu_kh) {
        const cu = kh.find(x => x.ten.trim().toLowerCase() === khach.ten.toLowerCase());
        cu ? await sua('khach-hang/' + cu.id, { ...khach, ghi_chu: cu.ghi_chu }) : await them('khach-hang', khach);
      }
      nhanDong(r); bao('Đã lưu');
    }
  });
  $('#chon-kh').onchange = e => { const x = kh[e.target.value]; if (x) for (const t of ['ten', 'dai_dien', 'dia_chi', 'email', 'sdt', 'mst']) $('form', hop)['k_' + t].value = x[t]; };
}
/* ---------- Đọc sơ đồ một sợi (PDF) ---------- */
let pdfjs = null;
async function moPdf(tep) {
  pdfjs ??= await import('/pdfjs/pdf.min.mjs');
  pdfjs.GlobalWorkerOptions.workerSrc = '/pdfjs/pdf.worker.min.mjs';
  try { return await pdfjs.getDocument({ data: new Uint8Array(await tep.arrayBuffer()), verbosity: 0, isEvalSupported: false }).promise; }
  catch (x) { throw Error(x?.name === 'PasswordException' ? 'Tệp PDF này có mật khẩu, hãy bỏ mật khẩu rồi chọn lại' : 'Không mở được tệp PDF này'); }
}
function hopSoDo() {
  moHop({
    tieu_de: 'Đọc sơ đồ một sợi', nut: 'Đọc bản vẽ',
    than: `<label class="o">Tệp PDF xuất từ phần mềm vẽ (AutoCAD, Revit...)<input type="file" name="tep" accept=".pdf,application/pdf" required></label>
      <p class="mo nh">Bản vẽ được đọc ngay trên máy này, không gửi đi đâu. Tệp DWG thì in ra PDF trước. Ảnh chụp và bản quét không đọc được.</p>`,
    async luu(f) {
      const tep = f.tep.files[0]; if (!tep) throw Error('Hãy chọn tệp PDF');
      const nut = $('button[type=submit]', hop), pdf = await moPdf(tep), trang = [];
      for (let i = 1; i <= pdf.numPages; i++) {
        if (!hop.open || !nut.isConnected) { pdf.destroy(); return false; }
        nut.textContent = `Đang đọc trang ${i}/${pdf.numPages}`;
        const p = await pdf.getPage(i);
        trang.push({ trang: i, ...await chuTrangPdf(p, pdfjs.OPS, pdfjs.Util.transform) }); p.cleanup();
      }
      nut.textContent = 'Đọc bản vẽ';
      const tu = SoDo.doc(trang);
      if (!tu.length) { pdf.destroy(); throw Error(trang.some(t => t.chu.length > 20) ? 'Đọc được chữ nhưng không thấy thiết bị nào ghi kiểu MCCB, 3P, 100A. Tệp này có đúng là sơ đồ một sợi không?' : 'Tệp này không có chữ đọc được: có thể là ảnh quét, hoặc chữ đã bị đổi thành nét vẽ. Hãy xin bản PDF in thẳng từ phần mềm vẽ.'); }
      xemSoDo(tep.name, pdf, tu, trang.filter(t => !tu.some(x => x.trang === t.trang)).map(t => t.trang));
      return false;
    }
  });
}
/** Đối chiếu trước khi tạo báo giá: danh sách tủ bên trái, bản vẽ có khoanh các thiết bị đã đọc bên phải. */
function xemSoDo(ten, pdf, tu, trangTrong) {
  tu.forEach(t => { t.lay = !t.hienCo; });
  const cat = t => t.muc.reduce((a, m) => a + m.sl, 0), canh = t => t.muc.filter(m => m.nhac).length + (t.tuongTu ? 0 : t.sot.length);
  moHop({
    tieu_de: 'Đối chiếu với bản vẽ', phu: ten, nut: 'Tạo báo giá', rong: true,
    than: `<div class="sd"><div class="sd-tu" id="sd-tu">${tu.map((t, i) => `<div class="sd-1" data-i="${i}"><div class="sd-dau"><input type="checkbox" data-lay ${t.lay ? 'checked' : ''} aria-label="Lấy tủ ${esc(t.ten)}"><input data-ten value="${esc(t.ten)}" aria-label="Tên tủ"><span class="mo nh">Trang ${t.trang}</span></div>
      ${t.hienCo ? '<p class="nhac">Bản vẽ ghi là tủ hiện có, nên mặc định không lấy.</p>' : ''}${t.khongTen ? '<p class="nhac">Không thấy tên tủ trên bản vẽ, hãy sửa lại tên.</p>' : ''}${t.tuongTu ? `<p class="nhac">Bản vẽ ghi tương tự ${esc(t.tuongTu)}, nên chép theo tủ đó.</p>` : ''}
      <ul>${t.muc.map((m, j) => `<li data-j="${j}" class="${m.nhac ? 'co-nhac' : ''}"><span>${esc(m.mo_ta)}${m.nhac ? `<br><small>${esc(m.nhac)}</small>` : ''}</span><b>${m.sl}</b></li>`).join('')}</ul>
      ${t.sot.length && !t.tuongTu ? `<p class="nhac">Chữ chưa biết thuộc thiết bị nào: ${t.sot.map(c => esc(c.chu)).join(', ')}</p>` : ''}</div>`).join('')}
      ${trangTrong.length ? `<p class="mo nh" style="padding:10px 12px">Không thấy thiết bị ở trang ${trangTrong.join(', ')}.</p>` : ''}</div>
      <div class="sd-ve"><div class="sd-thanh"><b id="sd-ten"></b><span class="mo nh">Khung xanh là thiết bị đã đọc. Ký hiệu vẽ bằng nét, không có chữ, thì máy không thấy.</span><button type="button" data-zoom="-1" aria-label="Thu nhỏ">−</button><button type="button" data-zoom="1" aria-label="Phóng to">+</button></div><div class="sd-khung" id="sd-khung"><canvas id="sd-hinh"></canvas></div></div></div>`,
    trai: `<label class="tick"><input type="checkbox" id="sd-them" checked>Thêm sẵn các mục vỏ tủ, thanh cái, phụ kiện, nhân công</label>`,
    async luu() {
      const lay = tu.filter(t => t.lay);
      if (!lay.length) throw Error('Hãy chọn ít nhất một tủ');
      const them1 = $('#sd-them').checked, dv = m => ['ct'].includes(m.kieu) ? 'quả' : 'cái';
      const dong = t => {
        const d = (mo_ta, so_luong, don_vi, nhac = '') => ({ mo_ta, so_luong, don_vi, nhac }), n = mo_ta => ({ la_nhom: true, mo_ta }), ra = [];
        if (them1) ra.push(n('Vỏ tủ'), d('Vỏ tủ điện', 1, 'cái', 'Bản vẽ không ghi kích thước vỏ'));
        for (const [p, ten] of [['vao', 'Đầu vào'], ['ra', 'Đầu ra']]) { const m = t.muc.filter(x => x.phia === p); if (m.length) ra.push(n(ten), ...m.map(x => d(x.mo_ta, x.sl, dv(x), x.nhac))); }
        if (them1) ra.push(n('Thanh cái, nhân công và phụ kiện'), d(t.busbar ? `Thanh cái đồng ${t.busbar}A` : 'Thanh cái', 1, 'lô'), d('Cáp và phụ kiện lắp đặt', 1, 'lô'), d('Nhân công lắp ráp tại xưởng', 1, 'lô'));
        return ra;
      };
      const r = await them('bao-gia/tu-so-do', { tep: ten, tu: lay.map(t => ({ ten: t.ten, dong: dong(t) })) });
      pdf.destroy(); location.hash = '#/bao-gia/' + r.id;
      bao(`Đã tạo báo giá ${lay.length} tủ từ bản vẽ`);
    }
  });
  hop.classList.add('so-do');
  const goc = $('#sd-tu'), khungVe = $('#sd-khung');
  let dang = -1, muc = -1, to = 1, lan = 0, viec = null;
  const tong = () => { const l = tu.filter(t => t.lay); $('button[type=submit]', hop).textContent = `Tạo báo giá ${l.length} tủ`; $('.hd p', hop).textContent = `${ten} · chọn ${l.length}/${tu.length} tủ, ${l.reduce((a, t) => a + cat(t), 0)} thiết bị${l.some(canh) ? `, ${l.reduce((a, t) => a + canh(t), 0)} chỗ cần xem` : ''}`; };
  async function ve(cuonToi) {
    const t = tu[dang], n = ++lan; if (!t) return;
    $('#sd-ten').textContent = `Trang ${t.trang}`;
    const p = await pdf.getPage(t.trang); if (n !== lan || !khungVe.isConnected) return;
    // Bản vẽ xoay ngang thì xoay lại cho chữ đứng thẳng.
    const goc0 = p.getViewport({ scale: 1 }), xoay = (p.rotate - Math.round((t.goc || 0) / 90) * 90 + 720) % 360, v1 = p.getViewport({ scale: 1, rotation: xoay });
    const tl = khungVe.clientWidth / v1.width * to, dpr = Math.min(devicePixelRatio || 1, 2), v = p.getViewport({ scale: tl * dpr, rotation: xoay });
    const nhap = document.createElement('canvas'); nhap.width = v.width; nhap.height = v.height;
    viec?.cancel(); viec = p.render({ canvasContext: nhap.getContext('2d'), viewport: v });
    try { await viec.promise; } catch { return; }
    if (n !== lan || !khungVe.isConnected) return;
    const c = $('#sd-hinh'), x = c.getContext('2d'); c.width = v.width; c.height = v.height; c.style.width = v.width / dpr + 'px'; c.style.height = v.height / dpr + 'px';
    x.drawImage(nhap, 0, 0);
    const doi = q => v.convertToViewportPoint(...goc0.convertToPdfPoint(...q)), dau = [];
    const khung = (o, mau, nen, day) => { x.strokeStyle = mau; x.fillStyle = nen; x.lineWidth = day * dpr; for (const g of o) { const d = g.map(doi), a = Math.min(...d.map(z => z[0])) - 2 * dpr, b = Math.min(...d.map(z => z[1])) - dpr, w = Math.max(...d.map(z => z[0])) - a + 2 * dpr, h = Math.max(...d.map(z => z[1])) - b + dpr; x.fillRect(a, b, w, h); x.strokeRect(a, b, w, h); dau.push([a, b, w, h]); } };
    t.muc.forEach((m, j) => { if (j !== muc) khung(m.o, m.nhac ? '#b7791f' : '#2f4fd0', m.nhac ? '#f6c34455' : '#3b5bdb22', 1); });
    khung(t.sot.map(s => s.o), '#c0272d', '#e0393933', 2);
    if (t.muc[muc]) { dau.length = 0; khung(t.muc[muc].o, '#c2410c', '#fb923c66', 2); }
    if (cuonToi && dau.length) { const a = Math.min(...dau.map(z => z[0])) / dpr, b = Math.min(...dau.map(z => z[1])) / dpr; khungVe.scrollTo({ left: Math.max(0, a - 60), top: Math.max(0, b - 80) }); }
  }
  const chon = (i, j) => {
    dang = i; muc = j;
    for (const d of goc.querySelectorAll('.sd-1')) { const la = Number(d.dataset.i) === i; d.classList.toggle('chon', la); for (const l of d.querySelectorAll('li')) l.classList.toggle('chon', la && Number(l.dataset.j) === j); }
    ve(true);
  };
  goc.onclick = e => {
    const d = e.target.closest('.sd-1'); if (!d || e.target.matches('[data-lay]')) return;
    const l = e.target.closest('li'), i = Number(d.dataset.i), j = l ? Number(l.dataset.j) : -1;
    if (i !== dang || j !== muc) chon(i, j);
  };
  goc.onchange = e => { const t = tu[e.target.closest('.sd-1')?.dataset.i]; if (!t) return; if (e.target.matches('[data-lay]')) t.lay = e.target.checked; else if (e.target.matches('[data-ten]')) { if (e.target.value.trim()) t.ten = e.target.value.trim(); else e.target.value = t.ten; } tong(); };
  goc.onkeydown = e => { if (e.key === 'Enter' && e.target.matches('[data-ten]')) { e.preventDefault(); e.target.blur(); } };
  $('.sd-thanh').onclick = e => { const z = e.target.dataset.zoom; if (!z) return; to = Math.min(5, Math.max(1, to * (z > 0 ? 1.35 : 1 / 1.35))); ve(); };
  hop.addEventListener('close', () => { lan++; hop.classList.remove('so-do'); pdf.destroy(); }, { once: true });
  tong(); chon(Math.max(0, tu.findIndex(t => t.lay)), -1);
}

function hopXuat() {
  moHop({
    tieu_de: 'Xuất báo giá ra Excel', nut: '',
    than: `<div class="chon-xuat"><button type="button" data-xuat="day_du"><b>Bản đầy đủ</b><span>Có giá vốn</span></button><button type="button" data-xuat="review"><b>Bản review</b><span>Không có giá vốn</span></button></div>`
  });
  $('.chon-xuat', hop).onclick = async e => {
    const n = e.target.closest('[data-xuat]'); if (!n) return;
    const cac = hop.querySelectorAll('[data-xuat]'), l = $('.loi', hop);
    cac.forEach(x => { x.disabled = true; }); l.hidden = true;
    try {
      const r = await fetch(`/api/bao-gia/${bg.id}/xuat?kieu=${n.dataset.xuat}`);
      if (!r.ok) throw Error((await r.json()).loi);
      const a = document.createElement('a');
      a.href = URL.createObjectURL(await r.blob());
      a.download = /filename="(.+?)"/.exec(r.headers.get('content-disposition'))[1];
      a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 60000);
      hop.close(); bao('Đã tải ' + a.download + ' vào thư mục tải xuống');
    } catch (x) { l.textContent = x.message; l.hidden = false; cac.forEach(x => { x.disabled = false; }); }
  };
}

/* ---------- Bảng giá ---------- */
let bang = { q: '', nhom: '', sp: '', trang: 0, loc: {}, cot: [], dong: [] };
async function trangBangGia() {
  khung('bang-gia').innerHTML = `<div class="dau"><h1>Bảng giá</h1><button data-act="vt-moi">Thêm mã hàng</button><button class="ch" data-act="vt-nhap">Nhập bảng giá mới (Excel)</button></div>
    <div class="the"><div class="loc"><select id="loc-nhom" aria-label="Lọc theo loại hàng"></select><select id="loc-dong" aria-label="Lọc theo dòng sản phẩm"></select><input type="search" id="tim-vt" placeholder="Tìm mã, SKU hoặc thông số, ví dụ: NXM 100A" value="${esc(bang.q)}" aria-label="Tìm mã hàng"><button data-act="vt-bo-loc" id="bo-loc" hidden>Bỏ lọc cột</button><span class="mo" id="dem-vt"></span></div><div class="cuon"><table class="bang-gia"><thead id="dau-vt"></thead><tbody id="ds-vt"></tbody></table></div><div class="trang" id="trang-vt"></div></div>`;
  let cho;
  $('#tim-vt').oninput = e => { clearTimeout(cho); cho = setTimeout(() => { bang.q = e.target.value; bang.trang = 0; taiBang(); }, 200); };
  $('#loc-nhom').onchange = e => {
    // Loại hàng vừa chọn không có mã nào khớp chữ đang tìm thì bỏ chữ tìm, để không hiện bảng trống.
    bang.nhom = e.target.value; if (bang.nhom && !bang.dem[bang.nhom]) $('#tim-vt').value = bang.q = '';
    bang.sp = ''; bang.trang = 0; bang.loc = {}; taiBang();
  };
  $('#loc-dong').onchange = e => { bang.sp = e.target.value; bang.trang = 0; bang.loc = {}; taiBang(); };
  $('#dau-vt').onchange = e => {
    const c = e.target.dataset.cot; if (!c) return;
    if (e.target.value) bang.loc[c] = e.target.value; else delete bang.loc[c];
    bang.trang = 0; taiBang().then(() => [...document.querySelectorAll('#dau-vt select')].find(x => x.dataset.cot === c)?.focus());
  };
  await taiBang();
}
let lanBang = 0;
/** Các mục của một danh sách sổ xuống, kèm số mã còn lại nếu chọn mục đó. */
const luaChon = (ds, chon, tat) => `<option value="">${esc(tat)}</option>` + ds.map(([v, n]) => `<option value="${esc(v)}" ${v === chon ? 'selected' : ''}>${esc(v || '(không nhóm)')} (${tien(n)})</option>`).join('');
const urlTep = (t, tai) => `/api/tep/${t.id}?v=${t.v}${tai ? '&tai=1' : ''}`;
const duoi = ten => (/\.([^.]{1,5})$/.exec(ten)?.[1] || 'tệp').toUpperCase();
/** Ô đính kèm trong bảng: ảnh hiện luôn, tệp khác hiện loại tệp. Bấm vào để xem đủ, thêm hoặc xóa. */
function veTep(d) {
  const ds = [...d.tep].sort((a, b) => b.anh - a.anh), hien = ds.slice(0, 3);
  return `<button data-act="tep" data-id="${d.id}" class="${ds.length ? '' : 'trong-tep'}" title="${esc(ds.map(t => t.ten).join('\n') || 'Gắn hình ảnh, tài liệu')}" aria-label="${ds.length ? `Xem ${ds.length} tệp đính kèm của ${esc(d.ma)}` : `Gắn tệp cho ${esc(d.ma)}`}">${hien.map(t => t.anh ? `<img src="${urlTep(t)}" alt="" loading="lazy">` : `<span class="loai">${esc(duoi(t.ten))}</span>`).join('')}${ds.length > 3 ? `<span class="loai">+${ds.length - 3}</span>` : ''}${ds.length ? '' : '+ Thêm'}</button>`;
}
const co = n => n >= 1048576 ? (n / 1048576).toLocaleString('vi-VN', { maximumFractionDigits: 1 }) + ' MB' : Math.max(1, Math.round(n / 1024)) + ' KB';
function hopTep(d) {
  moHop({
    tieu_de: 'Hình ảnh và tệp đính kèm', phu: d.ma, rong: true, nut: '', huy: 'Đóng',
    than: `<label class="tha" id="tha"><input type="file" multiple id="chon-tep"><span><b>Chọn tệp</b> hoặc kéo thả vào đây</span><span class="mo nh">Được nhiều tệp cùng lúc, mỗi tệp tối đa 50 MB. Dán ảnh chụp màn hình bằng Ctrl+V cũng được.</span></label><div class="ds-tep" id="ds-tep"></div>`,
  });
  const loi = $('.loi', hop), tha = $('#tha');
  const ve = () => {
    $('#ds-tep').innerHTML = d.tep.map(t => `<div class="the-tep"><a href="${urlTep(t, !t.anh && !t.pdf)}" ${t.anh || t.pdf ? 'target="_blank"' : 'download'} title="${t.anh || t.pdf ? 'Mở' : 'Tải về'} ${esc(t.ten)}">${t.anh ? `<img src="${urlTep(t)}" alt="${esc(t.ten)}">` : `<span class="loai to">${esc(duoi(t.ten))}</span>`}</a><div class="t" title="${esc(t.ten)}">${esc(t.ten)}</div><div class="hang"><span class="mo nh">${co(t.kich_thuoc)}</span><a class="nh" href="${urlTep(t, true)}" download>Tải về</a><button type="button" class="lk xoa nh" data-xoa="${t.id}">Xóa</button></div></div>`).join('') || '<p class="mo">Mã này chưa có tệp nào.</p>';
    const o = $(`#ds-vt [data-act=tep][data-id="${d.id}"]`); if (o) o.parentElement.innerHTML = veTep(d);
  };
  const lam = async f => { loi.hidden = true; try { d.tep = await f(); if (hop.open && $('#ds-tep')) ve(); } catch (x) { loi.textContent = x.message; loi.hidden = false; } };
  const gui = async fs => {
    if (!fs.length || tha.classList.contains('ban')) return;
    const to = [...fs].find(f => f.size > 50 * 1048576);
    if (to) { loi.textContent = `Tệp ${to.name} lớn hơn 50 MB`; loi.hidden = false; return; }
    const b = new FormData(); for (const f of fs) b.append('tep', f, f.name);
    tha.classList.add('ban');
    await lam(() => goi(`vat-tu/${d.id}/tep`, { method: 'POST', body: b }));
    tha.classList.remove('ban');
  };
  $('#chon-tep').onchange = async e => { await gui(e.target.files); e.target.value = ''; };
  tha.ondragover = e => { e.preventDefault(); tha.classList.add('keo'); };
  tha.ondragleave = () => tha.classList.remove('keo');
  tha.ondrop = e => { e.preventDefault(); tha.classList.remove('keo'); gui(e.dataTransfer.files); };
  $('form', hop).onpaste = e => { if (e.clipboardData.files.length) { e.preventDefault(); gui(e.clipboardData.files); } };
  // Bấm Xóa lần đầu để hỏi lại, lần hai mới xóa.
  $('#ds-tep').onclick = e => {
    const n = e.target.closest('[data-xoa]'); if (!n) return;
    if (!n.dataset.hoi) { n.dataset.hoi = 1; n.textContent = 'Bấm lần nữa để xóa'; setTimeout(() => { delete n.dataset.hoi; n.textContent = 'Xóa'; }, 3500); return; }
    lam(() => xoa('tep/' + n.dataset.xoa));
  };
  ve();
}
async function taiBang() {
  const n = ++lanBang, r = await goi('vat-tu?' + new URLSearchParams({ q: bang.q, nhom: bang.nhom, dong: bang.sp, trang: bang.trang, loc: JSON.stringify(bang.loc) }));
  if (n !== lanBang || !$('#ds-vt')) return;
  // Cột mô tả rất rộng, trang nào không có dòng nào ghi mô tả thì ẩn đi.
  if (!r.dong.some(d => d.ts['Mô tả'])) r.cot = r.cot.filter(c => c.ten !== 'Mô tả');
  bang.dem = Object.fromEntries(r.nhom); bang.dong = r.dong; bang.cot = r.cot.map(c => c.ten);
  const tatCa = !bang.nhom, khac = d => Object.entries(d.ts).filter(([k]) => !bang.cot.includes(k)).map(([k, v]) => k === 'Mô tả' ? v : `${k}: ${v}`).join(' · ');
  $('#loc-nhom').innerHTML = luaChon(r.nhom, bang.nhom, 'Tất cả loại hàng');
  $('#loc-nhom').classList.toggle('dang-loc', !!bang.nhom);
  // Loại hàng chỉ có một dòng sản phẩm thì không cần ô chọn dòng.
  const sp = Object.entries(r.dong_sp).sort((a, b) => b[1] - a[1]);
  $('#loc-dong').innerHTML = luaChon(sp, bang.sp, 'Tất cả dòng sản phẩm');
  $('#loc-dong').hidden = sp.length < 2 && !bang.sp;
  $('#dem-vt').textContent = tien(r.tong) + ' mã';
  $('#bo-loc').hidden = !Object.keys(bang.loc).length;
  $('#dau-vt').innerHTML = `<tr>${tatCa ? '<th class="trai">Loại hàng</th>' : ''}<th class="trai">SKU</th><th class="trai">Mã hàng</th>${r.cot.map(c => `<th class="${c.ten === 'Mô tả' ? 'trai' : ''}">${esc(c.ten)}${c.loc.length ? `<select data-cot="${esc(c.ten)}" class="${bang.loc[c.ten] ? 'dang-loc' : ''}" aria-label="Lọc cột ${esc(c.ten)}"><option value="">Tất cả</option>${c.loc.map(([v]) => `<option ${v === bang.loc[c.ten] ? 'selected' : ''}>${esc(v)}</option>`).join('')}</select>` : ''}</th>`).join('')}${tatCa ? '<th class="trai">Thông số khác</th>' : ''}<th>Hình, tệp</th><th>Hãng</th><th>ĐVT</th><th class="so">Giá vốn</th><th></th></tr>`;
  $('#ds-vt').innerHTML = r.dong.map(d => `<tr>${tatCa ? `<td class="trai">${esc(d.trang)}</td>` : ''}<td class="trai">${esc(d.sku)}</td><td class="ma">${esc(d.ma)}</td>${bang.cot.map(c => `<td class="${c === 'Mô tả' ? 'dai' : ''}">${esc(d.ts[c])}</td>`).join('')}${tatCa ? `<td class="mo nh dai">${esc(khac(d))}</td>` : ''}<td class="o-tep">${veTep(d)}</td><td>${esc(d.hang)}</td><td>${esc(d.don_vi)}</td><td class="so">${d.gia ? `<b>${tien(d.gia)}</b>` : '<span class="mo nh">Chưa có giá</span>'}</td><td><div class="tac an"><button data-act="vt-sua" data-id="${d.id}">Sửa</button><button class="xoa" data-act="vt-xoa" data-id="${d.id}">Xóa</button></div></td></tr>`).join('') || `<tr><td colspan="${bang.cot.length + 9}" class="trong">${r.nhom.length ? 'Không có mã nào khớp' : 'Chưa có bảng giá. Hãy nhập tệp Excel bảng giá của hãng.'}</td></tr>`;
  const cuoi = Math.max(0, Math.ceil(r.tong / 100) - 1);
  $('#trang-vt').innerHTML = cuoi ? `<button data-act="vt-truoc" ${bang.trang ? '' : 'disabled'}>Trang trước</button><span>Trang ${bang.trang + 1}/${cuoi + 1}</span><button data-act="vt-sau" ${bang.trang < cuoi ? '' : 'disabled'}>Trang sau</button>` : '';
}
async function hopVatTu(d) {
  const x = d || { ma: '', sku: '', nhom: bang.nhom && bang.dong[0]?.nhom || '', trang: bang.nhom, hang: '', don_vi: 'cái', gia: null, ts: {} };
  // Các ô thông số theo đúng cột của nhóm hàng, kể cả khi đang xem tất cả nhóm.
  const cot = x.trang ? (await goi('vat-tu?' + new URLSearchParams({ nhom: x.trang, trang: 9999 }))).cot.map(c => c.ten) : [...bang.cot, 'Mô tả'];
  if (!cot.length) cot.push('Pole', 'Current (A)', 'Icu (kA)', 'Ics (kA)', 'Mô tả');
  moHop({
    tieu_de: d ? 'Sửa mã hàng' : 'Thêm mã hàng', nut: d ? 'Lưu' : 'Thêm', rong: true,
    than: `<div class="luoi" style="grid-template-columns:2fr 1fr 1fr">${o('Mã hàng', 'ma', x.ma, 'autofocus')}${o('SKU', 'sku', x.sku)}${o('Nhóm', 'nhom', x.nhom)}</div><div class="luoi">${o('Hãng sản xuất', 'hang', x.hang)}${o('Đơn vị tính', 'don_vi', x.don_vi)}${o('Giá vốn (đồng), để trống nếu chưa có', 'gia', x.gia ? tien(x.gia) : '', 'inputmode="numeric"')}</div>
      <h2>Thông số</h2><div class="luoi">${cot.map(c => `<label class="o">${esc(c)}<input data-ts="${esc(c)}" value="${esc(x.ts[c])}"></label>`).join('')}</div>`,
    async luu(f) {
      const b = lay(f); b.gia = docTien(b.gia) ?? 0;
      b.ts = {}; for (const i of f.querySelectorAll('[data-ts]')) if (i.value.trim()) b.ts[i.dataset.ts] = i.value.trim();
      d ? await sua('vat-tu/' + d.id, b) : await them('vat-tu', b);
      await taiBang(); bao(d ? 'Đã lưu' : 'Đã thêm mã hàng');
    }
  });
}
function hopNhapGia() {
  let xem = null;
  moHop({
    tieu_de: 'Nhập bảng giá', nut: 'Xem trước thay đổi', rong: true,
    than: `<label class="o">Tệp Excel<input type="file" name="tep" accept=".xlsx,.xls,.xlsm"></label><div class="luoi">${o('Hãng sản xuất', 'hang', 'Chint/China')}${o('Hệ số nhân giá', 'he_so', '1', 'inputmode="decimal"')}</div>
      <p class="mo nh">Tệp đã là giá mua vào thì để hệ số 1. Tệp là giá niêm yết và được chiết khấu 40% thì nhập 0,6. Tệp không có cột giá sẽ được dùng để bổ sung thông số kỹ thuật cho mã đã có.</p>
      <label class="tick"><input type="checkbox" name="xoa_thieu" value="1">Xóa các mã cũ của hãng này không còn trong tệp mới</label><div id="kq-nhap"></div>`,
    async luu(f) {
      const d = new FormData(f), nut = $('button[type=submit]', hop);
      if (!d.get('tep')?.size) throw Error('Chưa chọn tệp');
      d.set('ghi', xem ? '1' : '');
      const r = await goi('vat-tu/nhap', { method: 'POST', body: d });
      if (xem) { await taiBang(); bao(r.loai === 'thong_so' ? 'Đã bổ sung thông số' : 'Đã cập nhật bảng giá'); return; }
      xem = r;
      $('#kq-nhap').innerHTML = r.loai === 'thong_so'
        ? `<div class="tk"><div><b>${tien(r.doi_gia)}</b>mã được bổ sung thông số</div>${r.them ? `<div><b>${tien(r.them)}</b>mã thêm mới, chưa có giá</div>` : ''}<div><b>${tien(r.vang_mat)}</b>mã không có trong bảng giá, bỏ qua</div>${r.anh ? `<div><b>${tien(r.anh)}</b>ảnh gắn được vào mã hàng</div>` : ''}${r.anh_bo ? `<div><b>${tien(r.anh_bo)}</b>ảnh không rõ của mã nào, cần gắn tay</div>` : ''}</div><p class="mo nh" style="margin-top:8px">Tệp này không có cột giá nên chỉ dùng làm bảng thông số.</p>`
        : `<div class="tk"><div><b>${tien(r.them)}</b>mã mới</div><div><b>${tien(r.doi_gia)}</b>mã đổi giá</div><div><b>${tien(r.khong_doi)}</b>mã giữ nguyên</div><div><b>${tien(r.vang_mat)}</b>mã cũ không có trong tệp${r.da_xoa ? ', sẽ bị xóa' : ', vẫn giữ'}</div>${r.anh ? `<div><b>${tien(r.anh)}</b>ảnh gắn được vào mã hàng</div>` : ''}</div>${r.vi_du.length ? `<div class="gy" style="margin-top:10px;max-height:220px"><table><thead><tr><th>Mã đổi giá</th><th class="so">Giá cũ</th><th class="so">Giá mới</th></tr></thead><tbody>${r.vi_du.map(v => `<tr><td class="ma">${esc(v.ma)}</td><td class="so">${tien(v.cu)}</td><td class="so">${tien(v.moi)}</td></tr>`).join('')}</tbody></table></div>` : ''}`;
      nut.textContent = 'Lưu vào phần mềm';
      return false;
    }
  });
  $('form', hop).addEventListener('input', () => { xem = null; $('#kq-nhap').innerHTML = ''; $('button[type=submit]', hop).textContent = 'Xem trước thay đổi'; });
}

/* ---------- Khách hàng ---------- */
let dsKH = [];
async function trangKhach() {
  dsKH = await goi('khach-hang');
  khung('khach-hang').innerHTML = `<div class="dau"><h1>Khách hàng</h1><button class="ch" data-act="kh-moi">Thêm khách hàng</button></div><div class="the cuon">${dsKH.length ? `<table><thead><tr><th>Tên khách hàng</th><th>Người đại diện</th><th>Địa chỉ</th><th>Điện thoại</th><th>Email</th><th>Mã số thuế</th><th></th></tr></thead><tbody>${dsKH.map(k => `<tr><td><b>${esc(k.ten)}</b>${k.ghi_chu ? `<br><span class="mo nh">${esc(k.ghi_chu)}</span>` : ''}</td><td>${esc(k.dai_dien)}</td><td>${esc(k.dia_chi)}</td><td>${esc(k.sdt)}</td><td>${esc(k.email)}</td><td>${esc(k.mst)}</td><td><div class="tac an"><button data-act="kh-sua" data-id="${k.id}">Sửa</button><button class="xoa" data-act="kh-xoa" data-id="${k.id}">Xóa</button></div></td></tr>`).join('')}</tbody></table>` : '<div class="trong"><h2>Chưa có khách hàng nào</h2><p>Lưu khách hàng để điền nhanh vào trang bìa báo giá.</p></div>'}</div>`;
}
function hopKhach(k) {
  const x = k || {};
  moHop({
    tieu_de: k ? 'Sửa khách hàng' : 'Thêm khách hàng', nut: k ? 'Lưu' : 'Thêm',
    than: `${o('Tên khách hàng', 'ten', x.ten, 'autofocus')}${o('Người đại diện', 'dai_dien', x.dai_dien)}${o('Địa chỉ', 'dia_chi', x.dia_chi)}<div class="luoi">${o('Số điện thoại', 'sdt', x.sdt)}${o('Email', 'email', x.email)}${o('Mã số thuế', 'mst', x.mst)}</div>${o('Ghi chú', 'ghi_chu', x.ghi_chu)}`,
    async luu(f) { k ? await sua('khach-hang/' + k.id, lay(f)) : await them('khach-hang', lay(f)); await trangKhach(); bao('Đã lưu'); }
  });
}

/* ---------- Ghi nhớ ---------- */
let dsGN = [];
async function trangGhiNho() {
  dsGN = await goi('ghi-nho');
  const trong = k => (k.gia_bang ?? k.gia) == null, n = dsGN.filter(trong).length;
  dsGN.sort((a, b) => trong(b) - trong(a));
  khung('ghi-nho').innerHTML = `<div class="dau"><h1>Ghi nhớ</h1><button class="ch" data-act="gn-moi">Thêm ghi nhớ</button></div><p class="mo" style="margin:-8px 0 14px;max-width:80ch">Gặp đúng mô tả này trong biểu của khách, phần mềm dùng luôn mã và giá dưới đây thay vì tự dò. Mã có trong bảng giá thì lấy giá của bảng giá. Điền giá xong thì sang báo giá bấm Cập nhật giá.</p>
  ${n ? `<div class="canh" style="margin-bottom:14px;border-radius:8px"><span><b>${n} món chưa có giá vốn.</b> Gõ giá vào ô trống rồi nhấn Enter.</span></div>` : ''}
  <div class="the cuon">${dsGN.length ? `<table><thead><tr><th>Mô tả thiết bị</th><th>Mã hàng</th><th>Hãng</th><th class="so">Giá vốn sẽ dùng</th><th></th></tr></thead><tbody>${dsGN.map(k => `<tr><td class="mt">${esc(k.mo_ta)}</td><td class="ma">${veMa(k.ma)}</td><td>${esc(k.hang)}</td><td class="so">${k.gia_bang != null ? `<b>${tien(k.gia_bang)}</b><br><span class="mo nh">theo bảng giá</span>` : `<input class="o-gia" data-gn="${k.id}" inputmode="numeric" value="${tien(k.gia)}" aria-label="Giá vốn của ${esc(k.mo_ta.split('\n')[0])}">`}</td><td><div class="tac an"><button data-act="gn-sua" data-id="${k.id}">Sửa</button><button class="xoa" data-act="gn-xoa" data-id="${k.id}">Xóa</button></div></td></tr>`).join('')}</tbody></table>` : '<div class="trong"><h2>Chưa ghi nhớ gì</h2><p>Khi sửa một vật tư, chọn ô “Ghi nhớ mã và giá cho các báo giá sau”.</p></div>'}</div>`;
}
// Điền giá ngay trong bảng Ghi nhớ; giữ nguyên thứ tự dòng để điền lần lượt từ trên xuống.
chinh.addEventListener('change', async e => {
  const id = Number(e.target.dataset?.gn), k = id && dsGN.find(x => x.id === id); if (!k) return;
  try {
    const gia = docTien(e.target.value);
    await sua('ghi-nho/' + id, { mo_ta: k.mo_ta, ma: k.ma, hang: k.hang, gia });
    k.gia = gia; e.target.value = tien(gia); e.target.classList.toggle('sai', false);
    const n = dsGN.filter(x => (x.gia_bang ?? x.gia) == null).length, b = $('.canh b', khung('ghi-nho'));
    if (b) b.textContent = n ? `${n} món chưa có giá vốn.` : 'Đã điền đủ giá.';
    bao('Đã lưu giá');
  } catch (x) { bao(x.message, true); e.target.value = tien(k.gia); }
});
chinh.addEventListener('keydown', e => {
  if (e.key !== 'Enter' || !e.target.dataset?.gn) return;
  e.preventDefault();
  const o = [...khung('ghi-nho').querySelectorAll('[data-gn]')], s = o[o.indexOf(e.target) + 1];
  s ? s.focus() : e.target.blur();
});
function hopGhiNho(k) {
  const x = k || {};
  moHop({
    tieu_de: k ? 'Sửa ghi nhớ' : 'Thêm ghi nhớ', nut: k ? 'Lưu' : 'Thêm',
    than: `<label class="o">Mô tả thiết bị, ghi đúng như trong biểu của khách<textarea name="mo_ta" rows="5" autofocus>${esc(x.mo_ta)}</textarea></label>${o('Mã hàng', 'ma', x.ma)}<div class="luoi">${o('Hãng sản xuất', 'hang', x.hang)}${o('Giá vốn (đồng)', 'gia', tien(x.gia), 'inputmode="numeric"')}</div>`,
    async luu(f) { const b = lay(f); b.gia = docTien(b.gia); k ? await sua('ghi-nho/' + k.id, b) : await them('ghi-nho', b); await trangGhiNho(); bao('Đã lưu'); }
  });
}

/* ---------- Cài đặt ---------- */
const dkHang = d => `<div class="dk"><input data-dk="ten" value="${esc(d.ten)}" aria-label="Tên điều khoản" placeholder="Tên điều khoản"><textarea data-dk="noi_dung" rows="1" aria-label="Nội dung điều khoản">${esc(d.noi_dung)}</textarea><button type="button" class="xoa" data-act="dk-xoa" aria-label="Xóa điều khoản" title="Xóa điều khoản">×</button></div>`;
/** Các báo giá nháp đang tính theo hệ số, thuế hoặc mức làm tròn khác với cài đặt. */
let dsLech = [];
function veLech(ds) {
  dsLech = ds; const k = $('#cd-lech'); if (!k) return;
  k.innerHTML = ds.length ? `<div class="canh"><span><b>${ds.length} báo giá nháp</b> đang tính khác với cài đặt này.</span><button type="button" class="nho" data-act="cd-ap-dung">Xem và áp dụng</button></div>` : '';
}
async function hopApDung() {
  const so = x => String(x).replace('.', ','), c = await goi('cai-dat');
  veLech(c.lech); if (!c.lech.length) return;
  moHop({
    tieu_de: 'Áp dụng cho báo giá đang nháp?', phu: `Cài đặt đã lưu: hệ số ${so(c.he_so)}, VAT ${so(c.vat)}%, làm tròn ${tien(c.lam_tron)} đồng`, huy: 'Giữ nguyên', nut: 'Áp dụng',
    than: `<div class="cuon khac-gia"><table><thead><tr><th></th><th>Báo giá</th><th class="so">Hệ số đang dùng</th><th class="so">VAT</th><th class="so">Làm tròn</th></tr></thead><tbody>${dsLech.map(b => `<tr><td><input type="checkbox" data-ad="${b.id}" checked aria-label="Áp dụng cho ${esc(b.so)}"></td><td>${esc(b.so)}${b.tu_rieng ? `<br><span class="mo nh">${b.tu_rieng} tủ đặt hệ số riêng, giữ nguyên</span>` : ''}</td><td class="so">${so(b.he_so)}</td><td class="so">${so(b.vat)}%</td><td class="so">${tien(b.lam_tron)}</td></tr>`).join('')}</tbody></table></div>`,
    async luu() {
      const id = [...hop.querySelectorAll('[data-ad]:checked')].map(x => +x.dataset.ad);
      if (!id.length) throw Error('Hãy chọn ít nhất một báo giá, hoặc bấm Giữ nguyên');
      const r = await them('cai-dat/ap-dung', { id }); veLech((await goi('cai-dat')).lech); bao(`Đã áp dụng cho ${r.so_luong} báo giá`);
    }
  });
}
async function trangCaiDat() {
  const [c, sk] = await Promise.all([goi('cai-dat'), goi('suc-khoe')]);
  const h = (t, ten) => `<div><b>${ten}</b><div class="kh">${c.hinh.includes(t) ? `<img src="/api/hinh/${t}?${Date.now()}" alt="${ten}">` : 'Chưa có ảnh'}</div><div class="hang"><button type="button" data-act="hinh" data-t="${t}">${c.hinh.includes(t) ? 'Thay ảnh' : 'Chọn ảnh'}</button>${c.hinh.includes(t) ? `<button type="button" class="xoa" data-act="hinh-xoa" data-t="${t}">Xóa</button>` : ''}</div></div>`;
  khung('cai-dat').innerHTML = `<form id="cd"><div class="dau dinh"><h1>Cài đặt</h1><span id="cd-chua" class="nhan n-vang" hidden>Có thay đổi chưa lưu</span><button class="ch" type="submit">Lưu cài đặt</button></div><div class="cd"><div class="cot">
  <section class="the"><h2>Cách tính giá</h2><p class="mo nh">Dùng cho báo giá tạo mới. Báo giá đang nháp thì phần mềm hỏi trước khi đổi theo; báo giá đã gửi hoặc đã chốt giữ nguyên.</p>
    <div class="luoi">${o('Hệ số giá bán', 'he_so', String(c.he_so).replace('.', ','))}${o('Thuế VAT (%)', 'vat', String(c.vat).replace('.', ','))}${chonLamTron(c.lam_tron)}</div><div id="cd-lech"></div>
    <div class="luoi">${o('Phần đầu số báo giá', 'tien_to_so', c.tien_to_so)}<label class="o">Khung MCCB nhỏ nhất khi tự chọn<select name="khung_mccb">${[63, 125, 160, 250].map(x => `<option value="${x}" ${x === c.khung_mccb ? 'selected' : ''}>${x}A</option>`).join('')}</select></label></div></section>
  <section class="the"><h2>Thông tin công ty trên trang bìa</h2><div class="luoi" style="grid-template-columns:2fr 1fr">${o('Tên công ty', 'cong_ty', c.cong_ty)}${o('Mã số thuế', 'mst', c.mst)}</div><div class="luoi" style="grid-template-columns:1fr 1fr">${o('Người báo giá', 'dai_dien', c.dai_dien)}${o('Chức vụ', 'chuc_vu', c.chuc_vu)}${o('Email', 'email', c.email)}${o('Số điện thoại', 'sdt', c.sdt)}</div><label class="o">Lời chào<textarea name="loi_chao" rows="3">${esc(c.loi_chao)}</textarea></label></section></div>
  <div class="cot"><section class="the"><h2>Điều khoản thương mại</h2><div id="dk" style="display:grid;gap:8px">${c.dieu_khoan.map(dkHang).join('')}</div><div><button type="button" data-act="dk-moi">Thêm điều khoản</button></div><label class="o">Lưu ý cuối trang, mỗi dòng một ý<textarea name="luu_y" rows="2">${esc(c.luu_y.join('\n'))}</textarea></label></section></div>
  <section class="the ngang"><h2>Hình ảnh trên báo giá</h2><div class="hinh">${h('dau_trang', 'Tiêu đề thư')}${h('qr', 'Mã QR tài liệu')}${h('dau_ky', 'Dấu và chữ ký')}</div><label class="tick"><input type="checkbox" name="chen_dau" ${c.chen_dau ? 'checked' : ''}>Chèn dấu và chữ ký khi xuất Bản review</label></section>
  <section class="the ngang pb"><div><h2>Phiên bản ${esc(sk.phien_ban)}</h2><p class="mo nh">Phần mềm tự kiểm tra bản mới mỗi lần mở.</p></div><button type="button" data-act="cn-kiem">Kiểm tra bản mới</button></section></div></form>`;
  veLech(c.lech);
  $('#cd').oninput = () => { $('#cd-chua').hidden = false; };
  $('#cd').onsubmit = async e => {
    e.preventDefault();
    try {
      const v = lay(e.target);
      v.he_so = docSo(v.he_so, 'Hệ số giá bán'); v.vat = docSo(v.vat, 'Thuế VAT'); v.lam_tron = +v.lam_tron; v.khung_mccb = +v.khung_mccb; v.chen_dau = !!v.chen_dau;
      v.luu_y = v.luu_y.split('\n').map(x => x.trim()).filter(Boolean);
      v.dieu_khoan = [...document.querySelectorAll('#dk .dk')].map(d => ({ ten: $('[data-dk=ten]', d).value.trim(), noi_dung: $('[data-dk=noi_dung]', d).value.trim() })).filter(d => d.ten || d.noi_dung);
      await sua('cai-dat', v); $('#cd-chua').hidden = true; bao('Đã lưu cài đặt');
      const m = await goi('cai-dat'); veLech(m.lech);
      const doi = ['he_so', 'vat', 'lam_tron'].some(k => m[k] !== c[k]);
      Object.assign(c, m);
      if (doi) await hopApDung();
    } catch (x) { bao(x.message, true); }
  };
}

/* ---------- Cập nhật phần mềm ---------- */
let banMoi = null;
function veBanMoi() {
  $('#ban-moi').innerHTML = banMoi ? `<button class="nho cn" data-act="cn-cai">Có bản mới ${esc(banMoi.phien_ban)}, cập nhật</button>` : '';
}
async function kiemBanMoi() { banMoi = (await goi('cap-nhat')).ban_moi; veBanMoi(); return banMoi; }
function hopCapNhat() {
  moHop({
    tieu_de: `Cập nhật lên bản ${banMoi.phien_ban}`, nut: 'Tải và cài đặt',
    than: `${banMoi.ghi_chu ? `<p style="white-space:pre-line">${esc(banMoi.ghi_chu)}</p>` : ''}<p>Phần mềm sẽ tự tắt rồi mở lại sau khoảng nửa phút. Báo giá và cài đặt được giữ nguyên, một bản sao dữ liệu được lưu lại trước khi cập nhật.</p>`,
    async luu() {
      $('button[type=submit]', hop).textContent = 'Đang tải bản mới…';
      let r;
      try { r = await them('cap-nhat'); } catch (x) { $('button[type=submit]', hop).textContent = 'Thử lại'; throw x; }
      document.body.innerHTML = '<div class="dang"><h1>Đang cài bản mới</h1><p style="margin-top:8px">Phần mềm sẽ tự mở lại, bạn không cần làm gì.</p></div>';
      // Cửa sổ này được giữ nguyên: chờ bản mới chạy rồi tải lại trang. Bản mới thấy cửa sổ này thì không mở thêm.
      const cho = setInterval(async () => { try { if ((await (await fetch('/api/suc-khoe')).json()).phien_ban === r.phien_ban) { clearInterval(cho); location.reload(); } } catch { /* đang cài */ } }, 2000);
    }
  });
}

/* ---------- Các nút ---------- */
const chuyen = (loai, id, len) => them(`${loai}/${id}/chuyen`, { len }).then(nhanDong);
const HD = {
  'cn-cai': hopCapNhat,
  'cn-kiem': async (_, n) => { n.disabled = true; try { (await kiemBanMoi()) ? hopCapNhat() : bao('Phần mềm đang là bản mới nhất'); } finally { n.disabled = false; } },
  'bg-nhap': hopNhapBieu, 'bg-so-do': hopSoDo,
  'bg-moi': async () => { location.hash = '#/bao-gia/' + (await them('bao-gia')).id; },
  'bg-chep': async id => { location.hash = '#/bao-gia/' + (await them(`bao-gia/${id}/chep`)).id; bao('Đã nhân bản báo giá'); },
  'bg-xoa': id => { const b = dsBG.find(x => x.id === id); hoi('Xóa báo giá?', `Báo giá ${b.so} cùng ${b.so_tu} tủ sẽ bị xóa hẳn, không khôi phục được.`, 'Xóa báo giá', async () => { await xoa('bao-gia/' + id); await trangBaoGia(); bao('Đã xóa báo giá'); }); },
  'bg-tt': hopThongTin, 'bg-xuat': hopXuat,
  'cd-ap-dung': hopApDung, 'bg-gia': capNhatGia, 'nhanh-them': themNhanh,
  'xu-ly': () => { cheDo = cheDo === 'xu_ly' ? 'tu' : 'xu_ly'; veChiTiet(); },
  'tu-chon': id => { tuChon = id; veChiTiet(); },
  'tu-moi': () => hopTu(), 'tu-sua': () => hopTu(bg.tu.find(t => t.id === tuChon)),
  'tu-chep': async () => { const i = bg.tu.findIndex(t => t.id === tuChon), r = await them(`tu/${tuChon}/chep`); tuChon = r.tu[i + 1].id; nhanDong(r); },
  'tu-len': () => chuyen('tu', tuChon, true), 'tu-xuong': () => chuyen('tu', tuChon, false),
  'tu-xoa': () => { const t = bg.tu.find(x => x.id === tuChon); hoi('Xóa tủ?', `Tủ ${t.ten} cùng ${t.dong.length} dòng vật tư sẽ bị xóa khỏi báo giá.`, 'Xóa tủ', async () => nhanDong(await xoa('tu/' + t.id))); },
  'd-moi': () => hopDong(null, tuChon),
  'd-nhom': () => moHop({ tieu_de: 'Thêm dòng tiêu đề nhóm', nut: 'Thêm', than: o('Tên nhóm', 'mo_ta', '', 'autofocus placeholder="Ví dụ: Đầu ra"'), async luu(f) { nhanDong(await them(`tu/${tuChon}/dong`, { la_nhom: true, mo_ta: f.mo_ta.value })); } }),
  'd-sua': id => { const d = timDong(id); if (!d.la_nhom) return hopDong(d); moHop({ tieu_de: 'Sửa tiêu đề nhóm', than: o('Tên nhóm', 'mo_ta', d.mo_ta, 'autofocus'), async luu(f) { nhanDong(await sua('dong/' + id, { ...goc(d), mo_ta: f.mo_ta.value })); } }); },
  'd-dung': async id => nhanDong(await sua('dong/' + id, { ...goc(timDong(id)), ap_dung: true })),
  'd-len': id => chuyen('dong', id, true), 'd-xuong': id => chuyen('dong', id, false),
  'd-xoa': id => { const d = timDong(id); hoi('Xóa dòng?', `“${d.mo_ta.split('\n')[0]}” sẽ bị xóa khỏi tủ ${d.tu.ten}.`, 'Xóa dòng', async () => nhanDong(await xoa('dong/' + id))); },
  'vt-moi': () => hopVatTu(), 'vt-nhap': hopNhapGia, 'vt-sua': id => hopVatTu(bang.dong.find(d => d.id === id)),
  'vt-xoa': id => { const d = bang.dong.find(x => x.id === id); hoi('Xóa mã hàng?', `${d.ma} sẽ bị xóa khỏi bảng giá. Các báo giá đã lập không bị ảnh hưởng.`, 'Xóa mã hàng', async () => { await xoa('vat-tu/' + id); await taiBang(); }); },
  'tep': id => hopTep(bang.dong.find(d => d.id === id)),
  'vt-bo-loc': () => { bang.loc = {}; bang.trang = 0; return taiBang(); },
  'vt-truoc': () => { bang.trang--; return taiBang(); }, 'vt-sau': () => { bang.trang++; return taiBang(); },
  'kh-moi': () => hopKhach(), 'kh-sua': id => hopKhach(dsKH.find(k => k.id === id)),
  'kh-xoa': id => { const k = dsKH.find(x => x.id === id); hoi('Xóa khách hàng?', `${k.ten} sẽ bị xóa khỏi danh sách. Các báo giá đã lập không bị ảnh hưởng.`, 'Xóa khách hàng', async () => { await xoa('khach-hang/' + id); await trangKhach(); }); },
  'gn-moi': () => hopGhiNho(), 'gn-sua': id => hopGhiNho(dsGN.find(k => k.id === id)),
  'gn-xoa': id => hoi('Xóa ghi nhớ?', 'Lần sau gặp mô tả này phần mềm sẽ tự dò theo bảng giá.', 'Xóa ghi nhớ', async () => { await xoa('ghi-nho/' + id); await trangGhiNho(); }),
  'dk-moi': () => { $('#dk').insertAdjacentHTML('beforeend', dkHang({ ten: '', noi_dung: '' })); $('#dk .dk:last-child input').focus(); },
  'dk-xoa': (_, n) => { n.closest('.dk').remove(); $('#cd-chua').hidden = false; },
  'hinh': (_, n) => { const i = document.createElement('input'); i.type = 'file'; i.accept = 'image/png,image/jpeg'; i.onchange = async () => { try { const d = new FormData(); d.append('tep', i.files[0]); await goi('hinh/' + n.dataset.t, { method: 'POST', body: d }); veHinh(n, true); bao('Đã lưu ảnh'); } catch (x) { bao(x.message, true); } }; i.click(); },
  'hinh-xoa': (_, n) => hoi('Xóa ảnh?', 'Ảnh sẽ không còn trên các báo giá xuất ra sau này.', 'Xóa ảnh', async () => { await xoa('hinh/' + n.dataset.t); veHinh(n, false); }),
};
// Chỉ vẽ lại khung ảnh, để không mất phần cài đặt đang gõ dở.
function veHinh(n, co) {
  const t = n.dataset.t, k = n.closest('.hang');
  k.previousElementSibling.innerHTML = co ? `<img src="/api/hinh/${t}?${Date.now()}" alt="">` : 'Chưa có ảnh';
  k.innerHTML = `<button type="button" data-act="hinh" data-t="${t}">${co ? 'Thay ảnh' : 'Chọn ảnh'}</button>${co ? `<button type="button" class="xoa" data-act="hinh-xoa" data-t="${t}">Xóa</button>` : ''}`;
}
document.addEventListener('click', async e => {
  const n = e.target.closest('[data-act]');
  if (!n || n.disabled) return;
  try { await HD[n.dataset.act]?.(Number(n.dataset.id), n); } catch (x) { bao(x.message, true); }
});
// Sửa nhanh số lượng và giá ngay trong bảng.
chinh.addEventListener('change', e => {
  const n = e.target.closest('[data-o]');
  if (!n) return;
  const id = Number(n.dataset.id), ten = n.dataset.o, gt = n.value;
  hangDoi = hangDoi.then(async () => {
    const d = timDong(id);
    if (!d) return;
    const v = ten === 'don_gia' ? docTien(gt) : docSo(gt, 'Số lượng');
    const o2 = document.activeElement?.dataset?.o, i2 = document.activeElement?.dataset?.id;
    nhanDong(await sua('dong/' + id, { ...goc(d), [ten]: v }));
    if (o2) { const x = $(`[data-o="${o2}"][data-id="${i2}"]`); x?.focus(); x?.select(); }
  }).catch(x => { bao(x.message, true); veChiTiet(); });
});
chinh.addEventListener('keydown', e => { if (e.key === 'Enter' && e.target.dataset.o) e.target.blur(); });

/* ---------- Điều hướng ---------- */
const TRANG = { 'bao-gia': (con, id) => id ? trangChiTiet(id, con) : trangBaoGia(con), 'bang-gia': trangBangGia, 'khach-hang': trangKhach, 'ghi-nho': trangGhiNho, 'cai-dat': trangCaiDat };
const diaChi = {}, cuon = {}, lanVe = {};
let dangO = null;
async function di() {
  if (hop.open) hop.close();
  const h = location.hash || '#/bao-gia', [, t, so] = h.split('/'), tab = TRANG[t] ? t : 'bao-gia', id = Number(so) || 0;
  if (dangO) cuon[dangO] = scrollY;
  if (dangO === '#/cai-dat' && h !== dangO && $('#cd-chua')?.hidden === false) bao('Cài đặt vừa sửa chưa được lưu. Quay lại bấm Lưu cài đặt', true);
  dangO = h;
  const cu = diaChi[tab] === h;
  diaChi[tab] = h;
  for (const a of document.querySelectorAll('#nav a')) {
    const x = a.dataset.tab, c = x === tab;
    // Tab đang mở thì bấm lần nữa để về đầu tab; tab khác thì quay lại đúng chỗ đang làm.
    a.href = c ? '#/' + x : diaChi[x] || '#/' + x;
    a.classList.toggle('chon', c); c ? a.setAttribute('aria-current', 'page') : a.removeAttribute('aria-current');
  }
  const k = khung(tab), lan = lanVe[tab] = (lanVe[tab] || 0) + 1, con = () => lanVe[tab] === lan;
  for (const x of Object.values(KHUNG)) x.hidden = x !== k;
  const veCho = () => { if (dangO === h) scrollTo(0, cuon[h] || 0); };
  if (cu) veCho();
  // Bảng giá và Cài đặt giữ nguyên như lúc rời đi, kể cả phần đang gõ dở. Các tab khác lấy lại số liệu mới rồi vẽ đúng chỗ cũ.
  if (cu && ['bang-gia', 'cai-dat'].includes(tab) && k.dataset.xong) { if (tab === 'cai-dat') goi('cai-dat').then(c => veLech(c.lech)).catch(() => {}); return; }
  if (!cu) k.innerHTML = '<div class="dang">Đang tải…</div>';
  try {
    await TRANG[tab](con, id);
    if (con()) { k.dataset.xong = 1; veCho(); }
  } catch (x) {
    if (!con()) return;
    delete k.dataset.xong; diaChi[tab] = null;
    k.innerHTML = `<div class="trong"><h2>Không mở được trang này</h2><p>${esc(x.message)}</p><p style="margin-top:12px"><a href="#/bao-gia">Về danh sách báo giá</a></p></div>`;
  }
}
history.scrollRestoration = 'manual';
window.addEventListener('hashchange', di);
di();
// Hỏi bản mới lúc mở phần mềm. Không có mạng thì bỏ qua, không làm phiền người dùng.
kiemBanMoi().catch(() => {});
