// ZIP files with nothing but Node, because the bundle has to say which files are programs, and be the same bytes every time from the same files.
import zlib from 'node:zlib';
const u16 = (n) => { const b = Buffer.alloc(2); b.writeUInt16LE(n); return b; }, u32 = (n) => { const b = Buffer.alloc(4); b.writeUInt32LE(n >>> 0); return b; };
/** `files`: [{ name, data, run }]. `run`: it's a program. */
export function pack(files) {
  const body = [], list = []; let at = 0;
  for (const { name, data, run } of files) {
    const n = Buffer.from(name), z = zlib.deflateRawSync(data, { level: 9 }), /* 1 January 1980: a ZIP can't say "no date" */ head = Buffer.concat([u16(20), u16(0x800), u16(8), u16(0), u16(33), u32(zlib.crc32(data)), u32(z.length), u32(data.length), u16(n.length), u16(0)]);
    body.push(u32(0x04034b50), head, n, z); list.push(u32(0x02014b50), u16(0x314), head, u16(0), u16(0), u16(0), u32((0o100000 | (run ? 0o755 : 0o644)) * 0x10000), u32(at), n); at += 30 + n.length + z.length;
  }
  const l = Buffer.concat(list); return Buffer.concat([...body, l, u32(0x06054b50), u16(0), u16(0), u16(files.length), u16(files.length), u32(l.length), u32(at), u16(0)]);
}
/** What's inside, read from the list at the end like every program that opens one. Throws at anything that isn't whole. */
export function unpack(b) {
  const end = b.lastIndexOf(u32(0x06054b50)), out = []; let p = b.readUInt32LE(end + 16);
  for (let i = b.readUInt16LE(end + 10); i--;) {
    if (b.readUInt32LE(p) !== 0x02014b50) throw Error('not a ZIP'); const n = b.readUInt16LE(p + 28), name = b.toString('utf8', p + 46, p + 46 + n), at = b.readUInt32LE(p + 42), z = at + 30 + b.readUInt16LE(at + 26) + b.readUInt16LE(at + 28), raw = b.subarray(z, z + b.readUInt32LE(p + 20)), data = b.readUInt16LE(p + 10) ? zlib.inflateRawSync(raw) : raw;
    if (data.length !== b.readUInt32LE(p + 24) || zlib.crc32(data) !== b.readUInt32LE(p + 16)) throw Error('broken: ' + name); out.push({ name, data, run: !!((b.readUInt32LE(p + 38) >>> 16) & 0o111) }); p += 46 + n + b.readUInt16LE(p + 30) + b.readUInt16LE(p + 32);
  }
  return out;
}
