// Builds the landing page from web/. Output: dist/web.
//   node web/build.mjs [public URL]
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, posix, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import TEXT from './text.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..'), out = join(root, 'dist/web'), base = (process.argv[2] || '').replace(/\/?$/, '/');
const REPO = 'https://github.com/dangkhoa2004/KhoaLume';
const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;');

const webpSize = f => { const b = readFileSync(join(root, 'web/media', f)), k = b.toString('latin1', 12, 16); return k === 'VP8X' ? [b.readUIntLE(24, 3) + 1, b.readUIntLE(27, 3) + 1] : [b.readUInt16LE(26) & 0x3fff, b.readUInt16LE(28) & 0x3fff]; };
const STILLS = new Set(readdirSync(join(root, 'web/stills')));
const picture = (tag, up) => {
  const f = tag.match(/media\/([\w-]+\.webp)/)[1], alt = tag.match(/alt="([^"]*)"/)[1], [w, h] = webpSize(f);
  return `<picture>${STILLS.has(f) ? `<source media="(prefers-reduced-motion: reduce)" srcset="${up}stills/${f}">` : ''}<img src="${up}media/${f}" width="${w}" height="${h}" alt="${alt}" loading="lazy" decoding="async"></picture>`;
};

const DOWNLOAD = REPO, logo = (up, n) => `<img src="${up}khoalume.svg" width="${n}" height="${n}" alt="">`;
const shell = ({ lang, title, description, up, path, other, body, page, t }) => `<!doctype html>
<html lang="${lang}">
<head>
<meta name="author" content="Cao Đăng Khoa">
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<title>${esc(title)}</title><meta name="description" content="${esc(description)}">
<meta name="theme-color" content="#0f2128"><meta name="color-scheme" content="dark">
<meta property="og:title" content="${esc(title)}"><meta property="og:description" content="${esc(description)}"><meta property="og:type" content="website">
${base === '/' ? '' : `<link rel="canonical" href="${base}${path}"><meta property="og:url" content="${base}${path}"><meta property="og:image" content="${base}card.png"><meta name="twitter:card" content="summary_large_image">${other ? `<link rel="alternate" hreflang="en" href="${base}${path.replace('vi/', '')}"><link rel="alternate" hreflang="vi" href="${base}vi/${path.replace('vi/', '')}">` : ''}`}
<link rel="icon" href="${up}khoalume.svg" type="image/svg+xml">
${page === 'landing' ? `<link rel="preload" href="${up}cole.webp" as="image" fetchpriority="high"><link rel="preload" href="${up}demo/scenes.json" as="fetch" crossorigin>` : ''}
<link rel="preload" href="${up}hanken-grotesk-latin.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="${up}style.css"><script type="module" src="${up}site.js"></script>
</head>
<body class="${page}" data-up="${up}">
<a class="skip" href="#main">${t.skip}</a>
${body}
</body>
</html>
`;
// The site's own bar sits at the bottom, because KhoaLume's bar is at the top.
const dock = (t, up, home, other) => `<nav class="dock" aria-label="KhoaLume"><a class="brand" href="${home}" aria-label="KhoaLume">${logo(up, 26)}<span>KhoaLume</span></a><a href="${REPO}">${t.github}</a>${other}<a class="button" href="${DOWNLOAD}">${t.download}</a></nav>`;
const footer = (t, up, other = '') => `<footer>${logo(up, 28)}<p>KhoaLume &copy; 2026 Cao Đăng Khoa · GPL-3.0-or-later</p><nav aria-label="Footer"><a href="${REPO}">GitHub</a>${other}</nav></footer>`;
const still = (f, alt, up) => picture(`<img src="web/media/${f}.webp" alt="${esc(alt)}">`, up);

rmSync(out, { recursive: true, force: true }); mkdirSync(join(out, 'vi'), { recursive: true });
for (const lang of ['en', 'vi']) {
  const t = TEXT[lang], up = lang === 'en' ? '' : '../', dir = lang === 'en' ? '' : 'vi/', link2 = page => `<a class="wide" href="${lang === 'en' ? 'vi/' : '../'}${page}" lang="${lang === 'en' ? 'vi' : 'en'}">${t.other}</a>`;
  const landing = `<main id="main">
<section class="story" style="--n:${t.beats.length}"><div class="screen"><div class="walls" aria-hidden="true"><i class="wall on" style="background-image:url(${up}cole.webp)"></i></div><div class="desk" aria-hidden="true"></div><div class="hits" data-labels="${esc(JSON.stringify(t.hits))}"></div><div class="shade" aria-hidden="true"></div>
<div class="say hero on"><h1>${t.h1}</h1><p>${t.lead}</p><div class="act"><a class="button" href="${DOWNLOAD}">${t.get}</a></div><p class="hint">${t.hint}</p></div>
${t.beats.map(([h, p], i) => `<div class="say"><h2>${h}</h2><p>${p}</p>${i === t.beats.length - 1 ? `<div class="looks" role="group" aria-label="${t.looks}"></div>` : ''}</div>`).join('\n')}
</div></section>
<section class="music"><div><h2>${t.musicHead}</h2><p>${t.music}</p><small>${t.musicNote}</small></div>${still('lyrics', t.music, up)}</section>
<section class="more"><h2>${t.stripHead}</h2><div class="strip" tabindex="0">${t.strip.map(([f, h, p]) => `<figure>${still(f, h, up)}<figcaption><b>${h}</b> ${p}</figcaption></figure>`).join('')}</div></section>
<section class="widgets"><div class="top"><h2>${t.widgetsHead}</h2><div><p>${t.widgets}</p></div></div><div class="roll" tabindex="0"><div>${['widgets-time', 'widgets-work', 'widgets-pc', 'widgets-code', 'planning'].map(f => still(f, t.widgetsHead, up)).join('')}</div></div></section>
<section class="light"><h2>${t.lightHead}</h2><div class="row"><div><span>${t.light[0]}</span><b>${logo(up, 44)}khoalume.exe</b></div><div><span>${t.light[1]}</span><b>Direct2D</b><span>${t.after}</span></div><div><span>${t.light[2]}</span><b>${t.cpu}</b></div></div><p>${t.light2}</p></section>
<section class="get" id="get"><div class="sheet"><div><h2>${t.getHead}</h2><p class="facts">${t.facts.join('<br>')}</p><div class="act"><a class="button" href="${DOWNLOAD}">${t.get}</a></div><small>${t.signed}</small></div>
<div><h3>${t.backHead}</h3><p>${t.back}</p><div class="code"><pre tabindex="0"><code>&amp; "$env:LOCALAPPDATA\\Programs\\KhoaLume\\khoalume.exe" --restore</code></pre><button data-done="${t.copied}">${t.copy}</button></div></div></div></section>
<section class="help"><h2>${t.helpHead}</h2><ul>${t.help.map(([a, b]) => `<li><a href="${b}">${a}</a></li>`).join('')}</ul><small>${t.credit}</small></section>
</main>
${dock(t, up, './', link2(''))}${footer(t, up, link2(''))}`;
  writeFileSync(join(out, dir, 'index.html'), shell({ lang, title: t.title, description: t.description, up, path: dir, other: true, body: landing, page: 'landing', t }));

}
const used = f => f.endsWith('.webp');
mkdirSync(join(out, 'media')); for (const f of readdirSync(join(root, 'web/media')).filter(used)) cpSync(join(root, 'web/media', f), join(out, 'media', f));
for (const d of ['demo', 'stills']) cpSync(join(root, 'web', d), join(out, d), { recursive: true });
cpSync(join(root,'resources/icons/khoalume.svg'),join(out,'khoalume.svg'));
for (const f of ['hanken-grotesk-latin.woff2', 'hanken-grotesk-vietnamese.woff2', 'cole.webp', 'agapanthus.webp', 'bierstadt.webp', 'pourville.webp']) cpSync(join(root, 'tests/fixtures/mockup/assets', f), join(out, f));
for (const f of ['style.css', 'site.js', 'card.png']) try { cpSync(join(root, 'web', f), join(out, f)); } catch (e) { if (f !== 'card.png') throw e; }
writeFileSync(join(out, '.nojekyll'), '');
console.log(`Built ${out}`);
