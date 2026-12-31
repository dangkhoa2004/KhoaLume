// Verify an embedded Windows installer without launching it or changing Explorer.
// Usage: node tools/check-package.mjs [installer] [release directory]
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const installer = resolve(process.argv[2] ?? join(root, 'dist', 'KhoaLume-Setup.exe'));
const release = resolve(process.argv[3] ?? dirname(installer));
const manifest = readFileSync(join(root, 'Cargo.toml'), 'utf8');
const version = manifest.match(/^version = "([^"]+)"/m)[1];
const author = manifest.match(/^authors = \["([^"]+)"\]/m)[1];

function checkImage(path) {
  const data = readFileSync(path);
  assert.equal(data.toString('ascii', 0, 2), 'MZ', path);
  const pe = data.readUInt32LE(0x3c);
  assert.equal(data.readUInt32LE(pe), 0x4550, path);
  assert.equal(data.readUInt16LE(pe + 4), 0x8664, 'Expected AMD64 executable');
  assert.equal(data.readUInt16LE(pe + 24), 0x20b, 'Expected PE32+');
  assert.ok(data.includes(Buffer.from('KhoaLume', 'utf16le')), 'Missing product resource');
  assert.ok(data.includes(Buffer.from(version, 'utf16le')), 'Missing workspace version');
  assert.ok(data.includes(Buffer.from(author, 'utf16le')), 'Missing workspace author in ' + path);
  assert.ok(data.includes(Buffer.from('Copyright © 2026 ' + author, 'utf16le')), 'Missing copyright in ' + path);
  console.log(createHash('sha256').update(data).digest('hex'), path);
  return data;
}

const setup = checkImage(installer);
for (const name of ['khoalume.exe', 'khoalume-clean.exe']) {
  const payload = checkImage(join(release, name));
  assert.ok(setup.includes(payload), 'Installer is missing the current ' + name);
}
