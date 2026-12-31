// Temporary K monogram. The resource writer is covered by apps/desktop/licenses.txt, GPL-3.0-or-later.
import {readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
const root=join(import.meta.dirname,'..');
function glyph(size) {
  const data=Buffer.alloc(4*size*size);
  for(let y=0;y<size;y++) for(let x=0;x<size;x++) {
    const u=(x+.5)/size*32, v=(y+.5)/size*32;
    if(Math.hypot(Math.max(0,Math.abs(u-16)-9),Math.max(0,Math.abs(v-16)-9))>7)continue;
    const stem=u>=8 && u<12 && v>=7 && v<25;
    const arm=v>=7 && v<25 && u>=11 && Math.abs(u-13-Math.abs(v-16))<2.8;
    data.set(stem||arm ? [211,236,100,255] : [53,32,21,255],4*(y*size+x));
  }
  return data;
}
function dib(n){
  const stride=n*4, raw=glyph(n), data=Buffer.alloc(40+raw.length+Math.ceil(n/32)*4*n);
  data.writeUInt32LE(40);data.writeUInt32LE(n,4);data.writeUInt32LE(n*2,8);
  data.writeUInt16LE(1,12);data.writeUInt16LE(32,14);data.writeUInt32LE(raw.length,20);
  for(let i=0;i<n;i++) raw.copy(data,40+(n-i-1)*stride,i*stride,(i+1)*stride);
  return data;
}
writeFileSync(join(root,'resources/icons/setup.bgra'),glyph(144));
const images=[16,20,24,32,40,48,64,128,256].map(n=>[n,dib(n).toString('base64')]);
  const pad = b => Buffer.concat([b, Buffer.alloc(-b.length & 3)]), so16 = (...a) => { const b = Buffer.alloc(a.length * 2); a.forEach((v, i) => b.writeUInt16LE(v, i * 2)); return b; }, so32 = (...a) => { const b = Buffer.alloc(a.length * 4); a.forEach((v, i) => b.writeUInt32LE(v >>> 0, i * 4)); return b; };
  const resource = (type, name, d) => Buffer.concat([so32(d.length, 32), so16(0xffff, type, 0xffff, name), so32(0), so16(0x1010, type == 16 ? 0x42a : 0), so32(0, 0), pad(d)]);
  const payload = images.map(([, b]) => Buffer.from(b, 'base64')), group = Buffer.concat([so16(0, 1, images.length), ...images.map(([c], i) => Buffer.concat([Buffer.from([c & 255, c & 255, 0, 0]), so16(1, 32), so32(payload[i].length), so16(i + 1)]))]);
  // Khối thông tin phiên bản: độ dài, độ dài giá trị, kiểu, tên UTF-16, rồi giá trị và các khối con.
  const utf16 = s => Buffer.from(s + '\0', 'utf16le'), chunk = (name, isText, value, children = []) => { const head = pad(Buffer.concat([Buffer.alloc(6), utf16(name)])); let b = children.reduce((a, x) => Buffer.concat([pad(a), x]), Buffer.concat([head, value])); b = Buffer.from(b); b.writeUInt16LE(b.length, 0); b.writeUInt16LE(isText ? value.length / 2 : value.length, 2); b.writeUInt16LE(isText, 4); return b; };
  // `pad` tính theo đầu khối nên phần đầu 6 byte cũng nằm trong phép chẵn 4.
  const v = readFileSync(join(root, 'Cargo.toml'), 'utf8').match(/version = "(\d+)\.(\d+)\.(\d+)"/).slice(1).map(Number), version = v.join('.');
  for (const [file, name, description] of [['apps/desktop/khoalume.res', 'khoalume.exe', 'KhoaLume'], ['apps/installer/khoalume-setup.res', 'KhoaLume-Setup.exe', 'KhoaLume Setup'], ['apps/cleaner/khoalume-clean.res', 'khoalume-clean.exe', 'KhoaLume dọn RAM']]) {
    const fixed = so32(0xfeef04bd, 0x10000, v[0] << 16 | v[1], v[2] << 16, v[0] << 16 | v[1], v[2] << 16, 0x3f, 0, 0x40004, 1, 0, 0, 0);
    const strings = Object.entries({ CompanyName: 'Cao Đăng Khoa', LegalCopyright: 'Copyright © 2026 Cao Đăng Khoa', FileDescription: description, FileVersion: version, InternalName: name, OriginalFilename: name, ProductName: 'KhoaLume', ProductVersion: version }).map(([a, b]) => chunk(a, 1, utf16(b)));
    const info = chunk('VS_VERSION_INFO', 0, fixed, [chunk('StringFileInfo', 1, Buffer.alloc(0), [chunk('042a04b0', 1, Buffer.alloc(0), strings)]), chunk('VarFileInfo', 1, Buffer.alloc(0), [chunk('Translation', 0, so16(0x42a, 0x4b0))])]);
    writeFileSync(join(root, file), Buffer.concat([so32(0, 32), so16(0xffff, 0, 0xffff, 0), so32(0, 0, 0, 0), ...payload.map((d, i) => resource(3, i + 1, d)), resource(14, 1, group), resource(16, 1, info)]));
  }
  console.log(`Icon ${images.map(a => a[0]).join(', ')} px, bản ${version}`);

