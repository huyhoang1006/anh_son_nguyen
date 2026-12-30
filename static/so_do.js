/** Lấy từng mẩu chữ kèm vị trí thật từ lệnh vẽ của trang PDF (hàm có sẵn của pdf.js hay dính các chữ ở xa nhau). */
async function chuTrangPdf(page, OPS, nhan) {
  const op = await page.getOperatorList(), vp = page.getViewport({ scale: 1 }), ra = [], phong = {};
  const layPhong = t => phong[t] ??= (() => { try { return page.commonObjs.get(t); } catch { return null; } })();
  let ctm = vp.transform.slice(), cum = [], tt = { f: null, sz: 0, cs: 0, ws: 0, hs: 1, rise: 0, ld: 0, fm: 0.001 }, tm = [1, 0, 0, 1, 0, 0], ln = tm;
  const doi = (x, y) => { ln = nhan(ln, [1, 0, 0, 1, x, y]); tm = ln; };
  const ve = ds => {
    let s = '', dx = 0; const d = tt.sz * tt.hs;
    const dau = nhan(ctm, nhan(tm, [1, 0, 0, 1, 0, tt.rise]));
    const day = () => {
      if (s.trim()) { const m = nhan(ctm, nhan(tm, [1, 0, 0, 1, batDau, tt.rise])), tl = Math.hypot(m[0], m[1]), tc = Math.hypot(m[2], m[3]); ra.push({ s, m, w: (cuoi - batDau) * tl, h: tt.sz * tc }); }
      s = '';
    };
    let batDau = 0, cuoi = 0;
    for (const g of ds) {
      if (typeof g === 'number') { const n = -g * 0.001 * d; dx += n; if (Math.abs(n) > 0.8 * tt.sz) day(); continue; }
      if (!g) continue;
      if (!s) batDau = dx;
      s += g.unicode ?? ''; dx += (g.width * tt.fm * tt.sz + tt.cs + (g.isSpace ? tt.ws : 0)) * tt.hs; cuoi = dx;
    }
    day(); tm = nhan(tm, [1, 0, 0, 1, dx, 0]); void dau;
  };
  for (let i = 0; i < op.fnArray.length; i++) {
    const a = op.argsArray[i];
    switch (op.fnArray[i]) {
      case OPS.save: cum.push([ctm, { ...tt }]); break;
      case OPS.restore: if (cum.length) [ctm, tt] = cum.pop(); break;
      case OPS.transform: ctm = nhan(ctm, a); break;
      case OPS.paintFormXObjectBegin: cum.push([ctm, { ...tt }]); if (a[0]) ctm = nhan(ctm, a[0]); break;
      case OPS.paintFormXObjectEnd: if (cum.length) [ctm, tt] = cum.pop(); break;
      case OPS.beginText: tm = ln = [1, 0, 0, 1, 0, 0]; break;
      case OPS.setFont: { tt.f = a[0]; tt.sz = a[1]; tt.fm = layPhong(a[0])?.fontMatrix?.[0] ?? 0.001; break; }
      case OPS.setCharSpacing: tt.cs = a[0]; break;
      case OPS.setWordSpacing: tt.ws = a[0]; break;
      case OPS.setHScale: tt.hs = a[0] / 100; break;
      case OPS.setTextRise: tt.rise = a[0]; break;
      case OPS.setLeading: tt.ld = -a[0]; break;
      case OPS.setTextMatrix: tm = ln = Array.isArray(a[0]) ? a[0] : a.slice(0, 6); break;
      case OPS.moveText: doi(a[0], a[1]); break;
      case OPS.setLeadingMoveText: tt.ld = a[1]; doi(a[0], a[1]); break;
      case OPS.nextLine: doi(0, tt.ld); break;
      case OPS.showText: case OPS.showSpacedText: ve(a[0]); break;
      case OPS.nextLineShowText: doi(0, tt.ld); ve(a[0]); break;
      case OPS.nextLineSetSpacingShowText: tt.ws = a[0]; tt.cs = a[1]; doi(0, tt.ld); ve(a[2]); break;
    }
  }
  return { chu: ra, w: vp.width, h: vp.height };
}
/* Đọc sơ đồ một sợi: từ các mẩu chữ kèm tọa độ trên bản vẽ, ghép lại thành thiết bị rồi gom theo tủ.
 * Không phụ thuộc mẫu khung tên hay cách bố trí của từng đơn vị thiết kế: chỉ dựa vào việc các chữ
 * mô tả cùng một thiết bị (MCCB, 3P, 100A, 36kA) luôn nằm sát nhau và cùng hướng chữ. */
const SoDo = (() => {
  'use strict';
  // Chữ theo bảng mã TCVN3 cũ (phông .VnArial) chỉ cần sửa vài chữ hay gặp trong tên tủ và nhãn.
  const LOAI = 'ACB|VCB|MCCB|MCB|RCCB|RCBO|ELCB|AFDD|MPCB|ATS|SPD|LBS';
  const RE_LOAI = new RegExp(`(?:^|[^A-Z])(${LOAI})(?![A-Z])`);
  const RE_TEN_TU = /^(?:TỦ\s*(?:ĐIỆN\s*)?)?((?:MSB|DMSB|EMSB|SMSB|MDB|SDB|EDB|LDB|PDB|ACDB|DB|LP|PP|LCP|MCC|ACP|TĐ|TD|TPP|TCS|TĐT|TDT|TỔNG|TT)(?:[-._ /]?[\p{Lu}\d]+)*(?:\s*\([\p{Lu}\d ]+\))?)$/u;
  const giua = ds => { const a = [...ds].sort((x, y) => x - y); return a.length ? a[a.length >> 1] : 0; };
  const chuan = s => s.normalize('NFC').toUpperCase().replace(/Ω/g, '').replace(/[，]/g, ',').replace(/[×]/g, 'X').replace(/\s+/g, ' ').trim();
  const tenChuan = s => chuan(s).replace(/[\s._-]+/g, '');

  /** Mỗi mẩu chữ về hệ tọa độ đọc của chính nó: u theo chiều chữ chạy, v xuống dòng. Bản vẽ xoay ngang vẫn đọc như thường. */
  function chuanBi(chu) {
    const ds = chu.map(c => {
      const [a, b, , , x, y] = c.m, d = Math.hypot(a, b) || 1, dx = a / d, dy = b / d, goc = Math.round(Math.atan2(dy, dx) * 36 / Math.PI) * 5;
      const g = goc * Math.PI / 180, cx = Math.cos(g), cy = Math.sin(g);
      return { s: c.s, goc, x, y, u: x * cx + y * cy, v: -x * cy + y * cx, w: c.w, h: c.h || 6 };
    });
    // Bản vẽ hay có chữ chép chồng khít lên nhau: chỉ tính một.
    const thay = new Set();
    for (let i = ds.length - 1; i >= 0; i--) { const c = ds[i], k = `${c.s}|${c.goc}|${Math.round(c.u / (0.5 * c.h))}|${Math.round(c.v / (0.5 * c.h))}`; thay.has(k) ? ds.splice(i, 1) : thay.add(k); }
    // Nối các mẩu bị cắt rời trên cùng một dòng: "3P-" + "18A", "DB-T.L" + "ỬNG".
    const ra = [];
    ds.sort((a, b) => a.goc - b.goc || a.v - b.v || a.u - b.u);
    const hang = new Map();
    let so = 0, truoc = null;
    for (const c of ds) { if (!truoc || truoc.goc !== c.goc || c.v - truoc.v > 0.25 * Math.min(c.h, truoc.h)) so++; hang.has(so) ? hang.get(so).push(c) : hang.set(so, [c]); truoc = c; }
    for (const h of hang.values()) {
      h.sort((a, b) => a.u - b.u);
      let t = null;
      for (const c of h) {
        const ho = t ? c.u - (t.u + t.w) : 9e9;
        const roi = t && (laThongSo(chuan(t.s)) && laThongSo(chuan(c.s)));
        if (t && ho > -0.4 * c.h && ho < 0.4 * c.h && !roi && Math.abs(t.h - c.h) < 0.3 * c.h) { t.s += (ho > 0.12 * c.h && !/[-–]$/.test(t.s) ? ' ' : '') + c.s; t.w = c.u + c.w - t.u; }
        else { t = { ...c }; ra.push(t); }
      }
    }
    for (const c of ra) c.t = chuan(c.s);
    return ra;
  }

  /** Vị trí của một chữ nhìn theo hướng `goc`, để so được các chữ viết khác hướng nhau. */
  const theo = (c, goc) => { const g = goc * Math.PI / 180, a = Math.cos(g), b = Math.sin(g); return { u: c.x * a + c.y * b, v: -c.x * b + c.y * a }; };
  /** Bốn góc khung bao một chữ trên trang. */
  const khung = c => { const g = c.goc * Math.PI / 180, a = Math.cos(g), b = Math.sin(g), d = 0.22 * c.h, t = 0.85 * c.h; return [[0, d], [c.w, d], [c.w, -t], [0, -t]].map(([u, v]) => [c.x + u * a - v * b, c.y + u * b + v * a]); };

  /** Tách các thông số trong một mẩu chữ; `du` là phần chữ còn lại không hiểu. */
  function tach(t) {
    const r = {}; let s = ' ' + t + ' ';
    const lay = (re, f) => { const m = re.exec(s); if (m) { f(m); s = s.slice(0, m.index) + ' ' + s.slice(m.index + m[0].length); } };
    lay(new RegExp(`(?:(\\d+) ?X ?)?(?<![A-WYZ])(${LOAI})(?![A-Z])`), m => { r.loai = m[2]; if (m[1]) r.sl = +m[1]; });
    lay(/(\d+(?:[.,]\d+)?) ?KA(?![A-Z])/, m => { r.ka = +m[1].replace(',', '.'); });
    lay(/(\d+(?:[.,]\d+)?) ?MA(?![A-Z])/, m => { r.ma = +m[1].replace(',', '.'); });
    lay(/(?<![\d.])([1-4]) ?P ?(\+ ?N|N)?(?![A-Z\d])/, m => { r.cuc = m[1] + 'P' + (m[2] ? '+N' : ''); });
    lay(/(\d+) ?AF(?![A-Z])/, m => { r.khung = +m[1]; });
    lay(/(\d+) ?AT(?![A-Z])/, m => { r.a = +m[1]; });
    lay(/(\d+(?:[.,]\d+)?) ?A?(?: ?[-~÷] ?)(\d+(?:[.,]\d+)?) ?A(?![A-Z])/, m => { r.dai = [m[1], m[2]].map(x => +x.replace(',', '.')); });
    if (r.a == null) lay(/(?<![\d./X])(\d+(?:[.,]\d+)?) ?A(?:MP)?(?![A-Z])/, m => { r.a = +m[1].replace(',', '.'); });
    if (r.a == null) lay(/(?<![A-Z])([BCD])(\d{1,3})(?![\dA-Z])/, m => { r.cong = m[1]; r.a = +m[2]; });
    r.du = s.replace(/[\s\-/,;:()|.]+/g, '');
    return r;
  }
  const laThongSo = t => { if (t.length > 40) return false; const r = tach(t); return !r.du && (r.cuc || r.a != null || r.ka != null || r.ma != null || r.loai || r.dai || r.khung) ? r : null; };

  function docTrang(chu) {
    const ds = chuanBi(chu);
    for (const c of ds) { c.ts = c.t.length <= 40 ? tach(c.t) : null; c.la = !!(c.ts && !c.ts.du && Object.keys(c.ts).length > 1); }
    const dung = new Set(), tb = [];
    const canh = (a, b) => ({ du: b.u - a.u, dv: b.v - a.v, dg: (b.u + b.w / 2) - (a.u + a.w / 2), h: Math.max(a.h, b.h) });
    const thang = (a, b) => { const k = canh(a, b); return Math.abs(k.du) < 0.9 * k.h || Math.abs(k.dg) < 0.9 * k.h; };
    const gop = (x, ts) => { for (const k of ['cuc', 'a', 'ka', 'ma', 'khung', 'cong', 'loai']) if (ts[k] != null) x[k] = ts[k]; };
    const trung = (x, ts) => ['cuc', 'a', 'ka', 'ma', 'khung', 'loai'].some(k => ts[k] != null && x[k] != null);

    /** Từ một chữ làm mốc, đi dần xuống (rồi lên) từng dòng để gom thông số đứng thẳng hàng. */
    function gom(moc, x, chieu) {
      let cuoi = moc;
      for (;;) {
        const n = ds.filter(c => c !== moc && !dung.has(c) && c.goc === moc.goc && c.la && !c.ts.loai && !c.ts.dai && thang(moc, c))
          .map(c => [chieu * (c.v - cuoi.v), c]).filter(([d, c]) => d > 0.4 * c.h && d < 2.1 * Math.max(c.h, moc.h)).sort((a, b) => a[0] - b[0])[0]?.[1];
        if (!n || trung(x, n.ts)) return;
        gop(x, n.ts); dung.add(n); x.chu.push(n); cuoi = n;
      }
    }
    // 1. Thiết bị đóng cắt có ghi tên loại. Tên loại nằm giữa một câu ghi chú thì bỏ qua.
    const trongCau = m => ds.some(c => c !== m && c.goc === m.goc && Math.abs(c.v - m.v) < 0.4 * m.h && !c.la && c.t.length > 2 && [c.u - (m.u + m.w), m.u - (c.u + c.w)].some(k => k > -0.5 * m.h && k < (c.t.length > 10 ? 2.5 : 0.8) * m.h));
    for (const m of ds.filter(c => c.ts?.loai && c.ts.du.length <= 4 && !trongCau(c))) {
      const x = { kieu: 'cat', sl: m.ts.sl || 1, moc: m, chu: [m] };
      gop(x, m.ts); dung.add(m); tb.push(x);
    }
    for (const x of tb) gom(x.moc, x, 1);
    for (const x of tb) if (x.a == null || x.cuc == null) gom(x.moc, x, -1);

    // Chữ gần nhất chưa dùng thỏa điều kiện, tính theo số lần chiều cao chữ.
    const gan = (m, xa, dk) => ds.filter(c => c !== m && !dung.has(c) && c.goc === m.goc && dk(c)).map(c => {
      const h = Math.max(c.h, m.h), du = Math.max(0, Math.max(m.u - (c.u + c.w), c.u - (m.u + m.w))) / h, dv = Math.abs(c.v - m.v) / h;
      return [Math.hypot(du, dv), c];
    }).filter(z => z[0] <= xa).sort((a, b) => a[0] - b[0]).map(z => z[1]);

    // 2. Khởi động từ: ô chữ K (KM, MC...) có dòng điện ghi bên cạnh.
    for (const m of ds.filter(c => /^(K|KM|MC|CTT|CONTACTOR)[ -]?\d*$/.test(c.t) && !dung.has(c))) {
      const x = { kieu: 'contactor', sl: 1, moc: m, chu: [m] };
      for (const c of gan(m, 3.2, c => c.la && !c.ts.loai && !c.ts.dai && c.ts.ka == null)) {
        if (trung(x, c.ts)) continue;
        gop(x, c.ts); x.chu.push(c);
        if (x.a != null && x.cuc) break;
      }
      if (x.a == null && !/CONTACTOR|KM|CTT/.test(m.t)) continue;
      x.chu.forEach(c => dung.add(c)); tb.push(x);
    }
    // 3. Rơ le nhiệt: dải chỉnh "5-8A".
    for (const m of ds.filter(c => c.la && c.ts.dai && !dung.has(c))) { dung.add(m); tb.push({ kieu: 'nhiet', sl: 1, dai: m.ts.dai, moc: m, chu: [m] }); }
    // 4. Biến dòng: "1600/5A", số lượng ghi "3CT".
    for (const m of ds.filter(c => !dung.has(c))) {
      const r = /^(?:(\d+) ?X? ?(?:CT|TI) ?:? ?)?(\d{2,4}) ?\/ ?([15]) ?A?$/.exec(m.t); if (!r) continue;
      const x = { kieu: 'ct', ty: `${r[2]}/${r[3]}A`, sl: r[1] ? +r[1] : null, moc: m, chu: [m] }; dung.add(m);
      const n = gan(m, 2.6, c => /^(\d+) ?X? ?(CT|TI)S?$/.test(c.t))[0];
      if (n) { x.sl ??= parseInt(n.t); dung.add(n); x.chu.push(n); }
      if (x.sl == null) { x.sl = 3; x.nhac = 'Bản vẽ không ghi số lượng biến dòng, tạm lấy 3'; }
      tb.push(x);
    }
    // 5. Cầu chì "3x2A", đèn báo pha đứng cùng hàng.
    for (const m of ds.filter(c => !dung.has(c))) {
      const r = /^(\d) ?X ?(\d+) ?A$/.exec(m.t); if (!r) continue;
      dung.add(m); tb.push({ kieu: 'chi', sl: +r[1], a: +r[2], moc: m, chu: [m] });
      const den = gan(m, 22, c => /^(A|B|C|R|S|T|Y|L1|L2|L3)$/.test(c.t) && Math.abs(c.v - m.v) < 3 * m.h);
      const bo = [['A', 'B', 'C'], ['R', 'Y', 'B'], ['R', 'S', 'T'], ['L1', 'L2', 'L3']].map(b => b.map(z => den.find(c => c.t === z))).find(b => b.every(Boolean));
      if (bo) { bo.forEach(c => dung.add(c)); tb.push({ kieu: 'den', sl: 3, moc: bo[0], chu: bo }); }
    }
    // 6. Đồng hồ, hẹn giờ, tụ bù.
    for (const m of ds.filter(c => !dung.has(c))) {
      let x = null;
      if (/^(PM|DPM|MFM|DMM|MULTIMETER|POWER METER)$/.test(m.t)) x = { kieu: 'pm' };
      else if (/^(TIMER|TIME SWITCH)( 24H?)?$/.test(m.t)) x = { kieu: 'timer' };
      else if (/^(KWH|WH|WHM|KWH METER)(-?\d)?$/.test(m.t)) x = { kieu: 'kwh' };
      else { const r = /(?:^|\s)(\d+(?:[.,]\d+)?) ?KVAR$/.exec(m.t); if (r && m.t.length < 24) x = { kieu: 'tu', kvar: r[1] }; }
      if (x) { dung.add(m); tb.push({ sl: 1, moc: m, chu: [m], ...x }); }
    }
    // Bộ khởi động, biến tần vẽ thành một ô chữ.
    const O_CHU = [[/^DOL$/, 'Khởi động trực tiếp DOL (contactor, rơ le nhiệt)'], [/^(Y ?[-/] ?[DΔ∆]|SAO TAM GIÁC|STAR[- ]DELTA)$/, 'Khởi động sao - tam giác'], [/^(VFD|VSD|INV|INVERTER|BIẾN TẦN)( ?\d.*KW)?$/, 'Biến tần'], [/^(SS|SOFT ?START(ER)?|KHỞI ĐỘNG MỀM)( ?\d.*KW)?$/, 'Khởi động mềm']];
    for (const m of ds.filter(c => !dung.has(c))) for (const [re, ten] of O_CHU) if (re.test(m.t)) {
      const kw = /(\d+(?:[.,]\d+)?) ?KW/.exec(m.t)?.[1];
      dung.add(m); tb.push({ kieu: 'bo', ten: ten + (kw ? ` ${kw}kW` : ''), sl: 1, moc: m, chu: [m], nhac: kw ? '' : 'Bản vẽ không ghi công suất hoặc dòng điện' }); break;
    }
    // 7. Cụm "3P 100A 36kA" đứng riêng, bản vẽ không ghi tên loại.
    for (const m of ds.filter(c => c.la && !dung.has(c) && c.ts.cuc && c.ts.du === '')) {
      const x = { kieu: 'cat', sl: 1, moc: m, chu: [m] }; gop(x, m.ts); dung.add(m); gom(m, x, 1); if (x.a == null) gom(m, x, -1);
      if (x.a == null) { x.chu.forEach(c => dung.delete(c)); continue; }
      x.nhac = 'Bản vẽ không ghi loại (MCCB hay MCB)'; tb.push(x);
    }
    const coH = giua(tb.map(x => x.moc.h));
    const sot = ds.filter(c => c.la && !dung.has(c) && !c.ts.cuc && c.h < 1.6 * coH && (c.ts.a != null || c.ts.ka != null));
    return { ds, tb, sot, coH };
  }

  const MO_TA = {
    cat: x => [x.loai || 'CB', x.cuc, x.khung && x.a ? `${x.khung}AF/${x.a}AT` : x.a != null ? x.a + 'A' : '', x.ma != null ? x.ma + 'mA' : '', x.ka != null ? x.ka + 'kA' : '', x.cong || ''].filter(Boolean).join(' '),
    contactor: x => ['Contactor', x.cuc || '3P', x.a != null ? x.a + 'A' : ''].filter(Boolean).join(' '),
    nhiet: x => `Rơ le nhiệt ${x.dai[0]}-${x.dai[1]}A`, ct: x => `Biến dòng điện ${x.ty}`, chi: x => x.a === 2 ? 'Cầu chì hạ thế' : `Cầu chì hạ thế ${x.a}A`, den: () => 'Đèn báo pha (Đỏ, Vàng, Xanh)',
    pm: () => 'Đồng hồ đa năng', timer: () => 'Timer 24h', kwh: () => 'Công tơ điện', tu: x => `Tụ bù ${x.kvar}kVAr`, bo: x => x.ten,
  };

  /** Tên tủ: nhãn chữ to đứng riêng, hoặc tên ghi trong tiêu đề "SƠ ĐỒ ... TỦ ...". */
  function timTu(ds, coH) {
    const tieu = [];
    for (const c of ds) { const m = /SƠ ĐỒ.*?TỦ(?: ĐIỆN)?(?: THANG MÁY)? ([^;,]*\d[^]*|[A-Z][^]*)$/.exec(c.t); if (m) tieu.push({ c, ten: m[1].split(/[;,&+]/).map(x => x.replace(/\((?!\w+\))[^)]*\)?/g, '').replace(/TƯƠNG TỰ.*$/, '').trim()).filter(x => RE_TEN_TU.test(x)), tuongTu: /TƯƠNG TỰ|SIMILAR/.test(c.t) }); }
    const trongTieu = new Set(tieu.flatMap(t => t.ten.map(tenChuan))), m = new Map();
    for (const c of ds) {
      const r = RE_TEN_TU.exec(c.t); if (!r || tieu.some(t => t.c === c)) continue;
      const k = tenChuan(r[1]); if (!(c.h >= 1.25 * coH || trongTieu.has(k) && c.h >= 1.1 * coH)) continue;
      if (!m.has(k) || m.get(k).h < c.h) m.set(k, Object.assign(c, { ten: r[1] }));
    }
    return { nhan: [...m.values()], tieu };
  }

  function doc(cacTrang) {
    const tu = [];
    for (const p of cacTrang) {
      const { ds, tb, sot, coH } = docTrang(p.chu), { nhan: moiNhan, tieu } = timTu(ds, coH);
      const nhan = moiNhan.filter(n => tb.some(x => x.kieu === 'cat' && theo(x.moc, n.goc).v > n.v - 2 * n.h));
      const hienCo = ds.some(c => /SƠ ĐỒ.*(HIỆN CÓ|HIỆN HỮU|HIỆN TRẠNG)|EXISTING.*DIAGRAM/.test(c.t));
      const cac = nhan.map(n => ({ ten: n.ten, trang: p.trang, n, tb: [], sot: [] }));
      if (!cac.length) { const t = tieu.flatMap(x => x.ten)[0]; cac.push({ ten: t || `Tủ ở trang ${p.trang}`, khongTen: !t, trang: p.trang, n: null, tb: [], sot: [] }); }
      // Nhãn tủ nằm ở góc trên bên trái khung tủ: thiết bị thuộc nhãn gần nhất phía trên - bên trái nó.
      const chon = m => cac.map(t => {
        if (!t.n) return [0, t];
        const z = theo(m, t.n.goc), du = z.u - t.n.u, dv = z.v - t.n.v;
        return [Math.max(du, -8 * du) + Math.max(dv, -8 * dv), t];
      }).sort((a, b) => a[0] - b[0])[0][1];
      // Nhãn nằm dưới mọi thiết bị là tên phụ tải ở cuối nhánh, không phải tên tủ đang vẽ.
      for (const x of tb) {
        // Chỉ thấy tên loại, không có thông số nào: thường là bảng chú thích ký hiệu.
        if (x.kieu === 'cat' && x.a == null && !x.cuc && x.ka == null) { sot.push(x.moc); continue; }
        chon(x.moc).tb.push(x);
      }
      for (const c of sot) chon(c).sot.push(c);
      const giu = cac.filter(t => t.tb.some(x => x.kieu === 'cat'));
      for (const t of giu) {
        const cat = t.tb.filter(x => x.kieu === 'cat'), bus = ds.filter(c => /BUS ?BAR|THANH CÁI/.test(c.t) && c.t.length < 40 && chon(c) === t);
        const goc = bus[0]?.goc ?? cat[0].moc.goc, v = x => theo(x.moc, goc).v, vb = bus.length ? Math.min(...bus.map(c => theo(c, goc).v)) : null;
        t.hienCo = hienCo;
        t.busbar = bus.map(c => /(?:BUS ?BAR|THANH CÁI)[^\d]*(\d+) ?A/.exec(c.t)?.[1]).find(Boolean) || null;
        // Đầu vào là thiết bị nằm trước thanh cái; không thấy chữ thanh cái thì lấy cái đứng riêng trên cùng.
        const dau = Math.min(...cat.map(v)), dinh = cat.filter(x => v(x) < dau + 2 * coH);
        // Đứng ngang hàng hết thì cái duy nhất vừa nhiều cực vừa lớn dòng nhất là đầu vào.
        const xep = cat.slice().sort((a, b) => (b.a || 0) - (a.a || 0)), lon = xep.length > 1 && xep[0].a > xep[1].a && parseInt(xep[0].cuc) >= 3 && parseInt(xep[1].cuc) < 3 ? xep[0] : null;
        for (const x of t.tb) x.phia = ['ct', 'chi', 'den', 'pm', 'kwh'].includes(x.kieu) || x.kieu === 'cat' && (vb != null ? v(x) < vb : cat.length > 1 && (dinh.length === 1 ? x === dinh[0] : x === lon)) ? 'vao' : 'ra';
        const m = new Map();
        for (const x of t.tb) {
          const mo_ta = MO_TA[x.kieu](x), k = x.phia + '|' + mo_ta;
          if (!m.has(k)) m.set(k, { phia: x.phia, kieu: x.kieu, mo_ta, sl: 0, nhac: new Set(), o: [], xep: [x.kieu === 'cat' ? 0 : 1, -(x.a || 0)] });
          const g = m.get(k); g.sl += x.sl; g.o.push(...x.chu.map(khung)); if (x.nhac) g.nhac.add(x.nhac);
          if (x.kieu === 'cat' && x.a == null) g.nhac.add('Không đọc được dòng điện'); if (x.kieu === 'cat' && !x.cuc) g.nhac.add('Không đọc được số cực');
        }
        const thu = { cat: 0, chi: 1, den: 2, pm: 3, kwh: 4, ct: 5, contactor: 6, nhiet: 7, bo: 8, timer: 9, tu: 10 };
        t.muc = [...m.values()].map(g => ({ ...g, nhac: [...g.nhac].join('. '), xep: undefined, thuTu: g.xep[1] })).sort((a, b) => (a.phia === 'ra') - (b.phia === 'ra') || thu[a.kieu] - thu[b.kieu] || a.thuTu - b.thuTu);
      }
      // "DB-TM2; DB-TM3 TƯƠNG TỰ": chép từ tủ có nhãn đứng gần dòng ghi chú nhất.
      for (const t of tieu.filter(t => t.tuongTu)) for (const ten of t.ten) {
        if (!giu.length || cac.some(x => tenChuan(x.ten) === tenChuan(ten))) continue;
        const nguon = giu.slice().sort((a, b) => Math.abs(a.n ? a.n.u - t.c.u : 0) - Math.abs(b.n ? b.n.u - t.c.u : 0))[0];
        giu.push({ ...nguon, ten, tuongTu: nguon.ten });
      }
      for (const t of giu) { t.sot = t.sot.map(c => ({ chu: c.s, o: khung(c) })); t.goc = t.n?.goc ?? t.tb[0].moc.goc; delete t.tb; delete t.n; }
      tu.push(...giu);
    }
    return tu;
  }
  return { doc, docTrang, tach };
})();
if (typeof module !== 'undefined') module.exports = { SoDo, chuTrangPdf };
