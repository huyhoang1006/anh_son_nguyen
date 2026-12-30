// Chạy: node kiem_tra/so_do.js. Các kiểu ghi thiết bị khác nhau hay gặp trên sơ đồ một sợi.
const S=require('../static/so_do.js').SoDo;let loi=0;
const c=(s,x,y,h=6,xoay=0)=>{const a=xoay*Math.PI/180;return{s,m:[h*Math.cos(a),h*Math.sin(a),h*Math.sin(a),-h*Math.cos(a),x,y],w:s.length*h*0.5,h}};
const thu=(ten,chu,mong)=>{const t=S.doc([{trang:1,w:1000,h:700,chu}]);const ra=t.map(x=>x.ten+': '+x.muc.map(m=>(m.phia==='vao'?'v ':'r ')+m.mo_ta+' x'+m.sl).join(', ')).join(' || ');const ok=ra===mong;if(!ok)loi++;console.log(ok?'OK ':'SAI',ten,ok?'':'\n   ra  : '+ra+'\n   mong: '+mong)};
const cot=(ds,x,y,h=6,b=8)=>ds.map((s,i)=>c(s,x,y+i*b,h));
thu('mot dong',[c('TỦ ĐIỆN MSB-01',50,30,12),c('ACB 3P 2000A 65kA',300,100),c('CU BUSBAR 2000A',200,200),c('MCCB 3P 250A 36kA',100,260),c('MCCB 3P 250A 36kA',300,260),c('MCB-1P-20A-6kA',500,260)],'MSB-01: v ACB 3P 2000A 65kA x1, r MCCB 3P 250A 36kA x2, r MCB 1P 20A 6kA x1');
thu('AF/AT',[c('LP-1F',50,30,12),...cot(['MCCB','3P','100AF/75AT','25kA'],300,100),c('BUSBAR',200,200),...cot(['MCB','1P','C16','6kA'],100,250),...cot(['RCBO 2P','20A','30mA'],200,250)],'LP-1F: v MCCB 3P 100AF/75AT 25kA x1, r RCBO 2P 20A 30mA x1, r MCB 1P 16A 6kA C x1');
thu('ten loai o duoi',[c('DB-01',50,30,12),c('BUSBAR',200,120),...cot(['3P 63A','10kA','MCB'],100,200),...cot(['3P 32A','10kA','MCB'],200,200)],'DB-01: r MCB 3P 63A 10kA x1, r MCB 3P 32A 10kA x1');
thu('khong ghi loai',[c('DB-02',50,30,12),c('BUSBAR',200,120),...cot(['3P','100A','36kA'],100,200),...cot(['1P','16A','6kA'],200,200)],'DB-02: r CB 3P 100A 36kA x1, r CB 1P 16A 6kA x1');
thu('nhan voi so luong',[c('DB-03',50,30,12),c('BUSBAR',200,120),c('3xMCB 1P 20A 6kA',100,200),c('2 x MCB 3P 32A 6kA',300,200)],'DB-03: r MCB 3P 32A 6kA x2, r MCB 1P 20A 6kA x3');
thu('chu xoay dung',[c('DB-04',50,30,12),c('BUSBAR',200,120),c('MCB 1P 20A 6kA',100,300,6,-90),c('MCB 1P 20A 6kA',130,300,6,-90),c('MCB 3P 40A 10kA',160,300,6,-90)],'DB-04: r MCB 3P 40A 10kA x1, r MCB 1P 20A 6kA x2');
thu('viet thuong, dau phay',[c('db-05',50,30,12),c('Busbar',200,120),c('Mccb 3p, 100a, 25ka',100,200),c('mcb 1p, 10a, 4,5ka',300,200)],'DB-05: r MCCB 3P 100A 25kA x1, r MCB 1P 10A 4.5kA x1');
thu('hai tu mot trang',[c('DB-A',50,30,12),c('DB-B',550,30,12),c('BUSBAR',100,120),c('BUSBAR',600,120),c('MCB 1P 20A 6kA',100,200),c('MCB 1P 16A 6kA',600,200),c('MCCB 3P 50A 18kA',150,80),c('MCCB 3P 40A 18kA',650,80)],'DB-A: v MCCB 3P 50A 18kA x1, r MCB 1P 20A 6kA x1 || DB-B: v MCCB 3P 40A 18kA x1, r MCB 1P 16A 6kA x1');
thu('ghi chu khong tinh',[c('DB-06',50,30,12),c('BUSBAR',200,120),c('MCB 1P 20A 6kA',100,200),c('CÁC MCB PHẢI DÙNG LOẠI C, DÒNG CẮT 6KA',100,600),c('MCB',400,600),c('phải là loại có đường cong C',420,600)],'DB-06: r MCB 1P 20A 6kA x1');
thu('dong co',[c('MCC-1',50,30,12),c('BUSBAR',200,120),c('MCCB 3P 32A 25kA',100,200),c('KM1',100,230),c('3P 32A',116,230),c('23-32A',100,250),c('VFD 15kW',300,230),c('SPD 4P 40kA',400,80),c('200/5A',300,90)],'MCC-1: v SPD 4P 40kA x1, v Biến dòng điện 200/5A x3, r MCCB 3P 32A 25kA x1, r Contactor 3P 32A x1, r Rơ le nhiệt 23-32A x1, r Biến tần 15kW x1');
thu('khong co chu',[c('GHI CHU',50,30)],'');
if (loi) { console.log(loi + ' kiểu đọc sai'); process.exit(1); }
