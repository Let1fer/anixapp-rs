// Тон обложки на экране релиза: стенд сравнения. Собирается вместе с v11.js из одних помощников.
// Кадры собраны теми же частями, что all.html и alld.html.
import { M, LISTS, GENRES, DESC_LONG, R, NAV, EPS, bars, lbar } from './ds-common.js';

// ── телефон: те же помощники, что в all.html ──
const K = 0.813;
const frame = (inner, cls = '', h = 812) => `<div class="wrap" style="height:${Math.round(h * K)}px"><div class="fr m3e ${cls}" style="height:${h}px"><div class="sb"><span>9:41</span><i></i></div>${inner}<span class="gest"></span></div></div>`;
const frag = (inner, cls = '', h = 420) => `<div class="wrap" style="height:${Math.round(h * K)}px;border-radius:20px"><div class="fr m3e ${cls}" style="height:${h}px">${inner}</div></div>`;
const nav = (on) => `<div class="nav">${['home', 'discover', 'bookmarks', 'profile'].map((i, k) => `<div class="${k === on ? 'on' : ''}"><i>${M(k === on ? i + '_filled' : i)}</i>${NAV[k]}</div>`).join('')}</div>`;
const scr = (inner, on = 1, cls = '') => frame(`<div class="scr">${inner}</div>${on === null ? '' : nav(on)}`, cls);
const ib = (i, st = '') => `<span class="ib" style="${st}">${M(i)}</span>`;
const bar = (t, tail = '', sub = '') => `<div class="bar">${ib('arrow_back_black_24', 'color:var(--tx)')}<b>${t}${sub ? `<small>${sub}</small>` : ''}</b>${tail}</div>`;
const sech = (t, tail = '') => `<div class="sech"><h4>${t}</h4>${tail === 1 ? ib('chevron_end') : tail}</div>`;
const srow = (ph = 'Поиск аниме') => `<div class="srow"><div class="search">${M('search')}<span>${ph}</span></div>${ib('download')}${ib('settings', 'margin-left:-8px')}</div>`;
const po = ([p, t, e, g], extra = '', cls = '') => `<div class="po ${cls}"><img src="${p.includes('/') ? p : `img/${p}.jpg`}" alt="">${extra}<b>${t}</b><small>${e}${g ? ` · ${g} ★` : ''}</small></div>`;
const li = (lead, main, sup = '', trail = '', cls = '') => `<div class="li ${cls}">${lead}<div class="g"><b>${main}</b>${sup ? `<small>${sup}</small>` : ''}</div>${trail}</div>`;
const list = (rows, st = '') => `<div class="list" style="${st}">${rows}</div>`;
const chev = `<span class="t2">${M('chevron_end')}</span>`;
const ic = (i) => `<span class="t2">${M(i)}</span>`;
const av = (t, s = 40) => `<div class="av" style="width:${s}px;height:${s}px;font-size:${Math.round(s * .4)}px">${t}</div>`;
const th = (p, w = 48) => `<img class="th" style="width:${w}px;height:${w * 1.5}px" src="${p.includes('/') ? p : `img/${p}.jpg`}">`;
const chip = (t, sel, lead = '') => `<span class="chip${sel ? ' sel' : lead ? ' ic' : ''}">${sel ? M('check', 18) : lead}${t}</span>`;
const sheet = (under, inner, cls = '') => frame(`${under}<div class="scrim"></div><div class="sheet"><div class="handle"></div>${inner}</div>`, cls);
const N = (k) => `v11/n${k}.jpg`;
const REL = 'Ледяная стена 2';

// ── десктоп: окно как в alld.html, под своей обёрткой ──
const DNAV = [['Обзор', 'home'], ['Каталог', 'discover'], ['Расписание', 'calendar'], ['Коллекции', 'collection'], ['Списки', 'bookmarks'], ['Загрузки', 'download'], ['Профиль', 'profile']];
const dframe = (inner, { w = 1440, h = 900, s = 0.8, st = '' } = {}) => `<div class="dwrap" style="width:${Math.round(w * s)}px;height:${Math.round(h * s)}px"><div class="fr m3e dk" style="width:${w}px;height:${h}px;transform:scale(${s});${st}">${inner}</div></div>`;
const dshell = (on, back, body, ph = 'Поиск аниме') => `<div class="d-rail">${DNAV.map(([t, i]) => `<div class="${t === on ? 'on' : ''}"><i>${M(t === on && i !== 'calendar' && i !== 'collection' && i !== 'download' ? i + '_filled' : i)}</i>${t}</div>`).join('')}<span class="g"></span><div class="${on === 'Настройки' ? 'on' : ''}"><i>${M('settings')}</i>Настройки</div></div>
  <div class="d-main"><div class="d-top">${back ? ib('arrow_back_black_24', 'color:var(--tx)') : ''}<div class="search" style="${back ? '' : 'margin-left:4px'}">${M('search')}<span>${ph}</span></div><span class="g"></span><span class="b tonal">Войти</span></div>${body}</div>`;

// 2. Подпись под главной кнопкой
const relHero = `<div class="hero"><div class="top"><span class="ibt">${M('arrow_back_black_24')}</span><span class="g"></span><span class="ibt">${M('info_outline')}</span><span class="ibt">${M('more')}</span></div>
  <div class="ttl"><h3 style="font-size:28px;line-height:36px">${REL}</h3><div class="t2" style="padding-top:2px">Koori no Jouheki 2nd Season</div><div class="x t2" style="gap:8px;padding-top:8px"><span class="badge">16+</span>Сериал · 2026</div></div></div>`;
const relStats = `<div class="stats"><div><b>4.8 ★</b><small>1 173 голоса</small></div><div><b>10 из 13</b><small>серий по 23 мин</small></div><div><b>Четверг</b><small>новые серии</small></div></div>`;
const tiles3 = `<div class="tiles"><span>${M('bookmarks', 22)}В список</span><span>${M('heart_outline', 22)}В избранное</span><span>${M('comment_outline', 22)}Отзывы · 606</span></div>`;
const capNew = `<div class="cta-cap"><span class="bdg t">Новая</span>10 серия · AniLiberty</div>`;
const relRows = (voice = 'AniLiberty · 1080p') => `<div class="list" style="margin-top:16px">${li(ic('episodes'), 'Серии', '10 серий', chev)}${li(ic('voice'), 'Озвучка', voice, chev)}</div>`;
const m2a = scr(`${relHero}${relStats}<div class="p" style="padding-top:20px"><div class="b filled">${M('play', 22)}Смотреть 10 серию</div>${capNew}${tiles3}</div>${relRows()}`);
const capCase = (t, btn, cap) => `<div class="lbl" style="padding:14px 4px 8px">${t}</div><div class="b filled">${M('play', 22)}${btn}</div>${cap}`;
const m2b = frag(`<div class="p" style="padding-top:6px;padding-bottom:16px">
  ${capCase('Вышла серия, которую ещё не смотрел', 'Смотреть 10 серию', capNew)}
  ${capCase('Серия начата', 'Продолжить 3 серию', `<div class="cta-cap"><span class="mp" style="--w:48%"></span>осталось 12 мин · AniLiberty</div>`)}
  ${capCase('Ещё не начинал', 'Смотреть', `<div class="cta-cap">1 серия · AniLiberty</div>`)}
  ${capCase('Серия скачана', 'Продолжить 3 серию', `<div class="cta-cap"><span class="mp" style="--w:48%"></span>осталось 12 мин · ${M('check_circle', 16)} без сети</div>`)}</div>`, '', 520);

const mkA = (items) => `<div class="mocks">${items.map(([tag, html]) => `<div>${tag ? `<div class="ptag">${tag}</div>` : ''}${html}</div>`).join('')}</div>`;
// 4. Тон обложки — только градиент фона за шапкой, три силы на выбор
const toLin = (c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const toSrgb = (c) => (c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055);
function mute(hex, CMAX = 0.07, L = 0.62) {
  const [r, g, b] = [1, 3, 5].map((i) => toLin(parseInt(hex.slice(i, i + 2), 16) / 255));
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  let a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
  let bb = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
  const C = Math.hypot(a, bb);
  if (C < 0.035) return null;
  const k = Math.min(C, CMAX) / C; a *= k; bb *= k;
  const lc = (L + 0.3963377774 * a + 0.2158037573 * bb) ** 3, mc = (L - 0.1055613458 * a - 0.0638541728 * bb) ** 3, sc = (L - 0.0894841775 * a - 1.2914855480 * bb) ** 3;
  const rgb = [4.0767416621 * lc - 3.3077115913 * mc + 0.2309699292 * sc, -1.2684380046 * lc + 2.6097574011 * mc - 0.3413193965 * sc, -0.0041960863 * lc - 0.7034186147 * mc + 1.7076147010 * sc];
  return '#' + rgb.map((v) => Math.round(Math.min(1, Math.max(0, toSrgb(v))) * 255).toString(16).padStart(2, '0')).join('');
}
// Сила: [название, предел насыщенности, доля в углу (десктоп), размах эллипса, доля под шапкой (телефон)]
const FORCE = [['Слабая', 0.07, 24, '85% 100%', 14], ['Средняя', 0.11, 44, '100% 100%', 26], ['Сильная', 0.15, 64, '115% 100%', 40]];
const hx = (p) => Math.round(p * 2.55).toString(16).padStart(2, '0');
const tintBg = (raw, h, f = 1) => { const t = raw && mute(raw, FORCE[f][1]); return t ? `background:radial-gradient(ellipse ${FORCE[f][3]} at 10% 0%, ${t}${hx(FORCE[f][2])}, transparent) 0 0/100% ${h}px no-repeat, var(--bg)` : 'background:var(--bg)'; };
const tbOf = (raw, f) => { const t = raw && mute(raw, FORCE[f][1]); return t ? `color-mix(in srgb, ${t} ${FORCE[f][4]}%, #121212)` : ''; };
// Четвёртая версия: четыре приёма разной природы.
//   blur  — размытая обложка под затемнением; grad — вертикальный градиент тона;
//   amb   — свечение вокруг постера; tonal — поверхности сдвинуты в оттенок обложки.
const BLUR = (p) => `v11/b-${p}.jpg`;
// Тональная поверхность: светлота нейтральной роли, оттенок обложки, малая насыщенность.
const tonal = (raw) => (raw && mute(raw) ? `--bg:${mute(raw, 0.022, 0.19)};--s1:${mute(raw, 0.024, 0.23)};--s2:${mute(raw, 0.026, 0.295)};--s3:${mute(raw, 0.028, 0.34)};--tb:${mute(raw, 0.022, 0.19)};--nv:${mute(raw, 0.024, 0.25)};` : '');
const paneBg = (v, poster, raw, h = 372) => {
  const t = raw && mute(raw, 0.11);
  if (v === 'blur') return `background:linear-gradient(to bottom, rgb(18 18 18 / 46%) 0, rgb(18 18 18 / 72%) 55%, #121212 100%) 0 0/100% ${h}px no-repeat, url(${BLUR(poster)}) 0 0/100% ${h}px no-repeat, var(--bg)`;
  if (v === 'grad') return t ? `background:linear-gradient(to bottom, ${t}70, ${t}26 60%, transparent) 0 0/100% ${h}px no-repeat, var(--bg)` : 'background:var(--bg)';
  if (v === 'tonal') return `${tonal(raw)}background:var(--bg)`;
  return 'background:var(--bg)';
};
const leg = `<div class="leg">${LISTS.map(([c, t, n]) => `<div><span class="dot" style="background:${c}"></span><span class="t2">${t}</span><b style="font-weight:500">${n}</b></div>`).join('')}</div>`;
const dHero = (poster, title, orig, glow = false) => `<div class="d-hero"><div class="pw">${glow ? `<i class="amb" style="background-image:url(${BLUR(poster)})"></i>` : ''}<img src="img/${poster}.jpg"></div><div>
    <div class="x"><h3 class="g">${title}</h3>${ib('info_outline')}${ib('more', 'margin-right:-12px')}</div>
    <div class="x t2" style="gap:8px;font-size:16px;padding-top:2px"><span class="badge">16+</span>${orig} · Сериал · 2026</div>
    <div style="padding-top:20px"><div class="stats"><div><b>4.8 ★</b><small>1 173 голоса</small></div><div><b>9 из 13</b><small>серий по 23 мин</small></div><div><b>Четверг</b><small>новые серии</small></div><div><b>Studio KAI</b><small>студия</small></div></div></div>
    <div class="x" style="gap:12px;padding-top:24px"><span class="b filled">${M('play', 22)}Продолжить 3 серию</span><span class="tiles"><span>${M('bookmarks', 22)}В список</span><span>${M('heart_outline', 22)}В избранное</span><span>${M('comment_outline', 22)}Отзывы · 606</span></span></div>
    <div class="x t2" style="gap:8px;padding-top:16px">${M('voice', 18)}AniLiberty · осталось 12 мин${M('chevron_end', 16)}</div>
  </div></div>`;
const dEpsPane = `<div class="d-pane"><div class="sech" style="margin-top:-8px"><h4>Серии</h4>${ib('more', 'margin-right:-12px')}</div>
    <div class="ep" style="height:56px;border-radius:16px;margin-bottom:12px">${M('voice')}<span class="g">Озвучка</span><small>AniLiberty, 9 эп.</small>${M('chevron_end', 20)}</div>
    <div class="eps">${EPS.map(([n, st]) => `<div class="ep ${n === 3 ? 'on' : ''}"><span class="g">${n} серия</span><small>${st}</small></div>`).join('')}</div></div>`;
function dRelease({ tint = null, force = 1, v = '', poster = 'poster2c', title = REL, orig = 'Koori no Jouheki 2nd Season', over = '' } = {}) {
  return dframe(dshell('Каталог', true, `<div class="d-panes"><div class="d-pane" style="${v ? paneBg(v, poster, tint) : tintBg(tint, 372, force)}">
    ${dHero(poster, title, orig, v === 'amb')}
    <div class="sech" style="margin-top:20px"><h4>Об аниме</h4>${ib('chevron_end', 'margin-right:-12px')}</div><div style="font-size:16px;line-height:24px;max-width:760px">${DESC_LONG}</div><div style="padding-top:8px;font-weight:500">Подробнее</div>
    <div class="x" style="gap:8px;padding-top:14px">${GENRES.map((g) => `<span class="chip">${g}</span>`).join('')}</div>
    <div class="two" style="padding-top:20px"><div><div class="sech"><h4>Оценки</h4></div><div class="x" style="gap:24px"><div style="text-align:center"><div style="font-size:57px;line-height:64px">4.8</div><div class="t2" style="font-size:12px">1 173 голоса</div></div>${bars}</div></div>
      <div><div class="sech"><h4>В списках у людей</h4></div>${lbar}${leg}</div></div>
  </div>${dEpsPane}</div>`) + over);
}
const HS = 0.38;
const heroOnly = (poster, title, orig, raw, v) => `<div class="dwrap" style="width:${Math.round(940 * HS)}px;height:${Math.round(415 * HS)}px"><div class="fr m3e dk" style="display:block;box-sizing:border-box;width:940px;height:415px;transform:scale(${HS});padding:24px;overflow:hidden;${paneBg(v, poster, raw)}">
  ${dHero(poster, title, orig, v === 'amb')}<div class="sech" style="margin-top:20px"><h4>Об аниме</h4></div></div></div>`;
const heroP = (img, title, sub, line, tb, st = '', cls = '') => `<div class="hero sm ${cls}" style="background-image:url(${img});${tb ? `--tb:${tb};` : ''}${st}"><div class="top"><span class="ibt">${M('arrow_back_black_24')}</span><span class="g"></span><span class="ibt">${M('info_outline')}</span><span class="ibt">${M('more')}</span></div>
  <div class="ttl"><h3 style="font-size:28px;line-height:36px">${title}</h3><div class="t2" style="padding-top:2px">${sub}</div><div class="x t2" style="gap:8px;padding-top:8px">${line}</div></div></div>`;
// Телефон: за шапкой лежит сама обложка, поэтому приём живёт в её затухании и под ней, до ряда плиток.
const relP = (poster, title, orig, raw, v) => {
  const line = '<span class="badge">16+</span>Сериал · 2026';
  const body = (hero, zone) => `<div class="hz ${zone[0]}" style="${zone[1]}">${hero}<div class="tnz ${zone[0]}" style="${zone[1]}">${relStats}<div class="p" style="padding-top:20px"><div class="b filled">${M('play', 22)}Продолжить 3 серию</div>${tiles3}</div></div></div>${relRows('AniLiberty · осталось 12 мин')}`;
  let inner;
  if (v === 'blur') inner = `<div class="scr">${body(heroP(`img/${poster}.jpg`, title, orig, line, '', `--bi:url(${BLUR(poster)})`, 'bl'), ['bl', `--bi:url(${BLUR(poster)})`])}</div>${nav(1)}`;
  else if (v === 'grad') { const tb = tbOf(raw, 1); inner = `<div class="scr">${body(heroP(`img/${poster}.jpg`, title, orig, line, tb), ['', `--tb:${tb || '#121212'}`])}</div>${nav(1)}`; }
  else if (v === 'tonal' && tonal(raw)) inner = `<div class="tnl" style="${tonal(raw)}"><div class="scr">${body(heroP(`img/${poster}.jpg`, title, orig, line, 'var(--bg)'), ['', '--tb:var(--bg)'])}</div>${nav(1)}</div>`;
  else inner = `<div class="scr">${body(heroP(`img/${poster}.jpg`, title, orig, line, ''), ['', '--tb:#121212'])}</div>${nav(1)}`;
  return frame(inner, '', 640);
};
const sw = (c) => `<i class="sw" style="background:${c}"></i>`;
const T4 = [['p6', 'Рыцари магии', 'Mahou Kishi Rayearth', '#f2a71b', 'Жёлтая'], ['p1', 'Странники духовного мира', 'Ling Jing Xing Zhe', '#c8367c', 'Малиновая'], ['p4', 'Король зверей', 'Juuou Bujin Dandivine', '#2e6fd8', 'Синяя'], ['p3', 'О моём перерождении в меч 2', 'Tensei shitara Ken deshita 2', '#8b8f9a', 'Бесцветная']];
const V4 = [['', 'Без тона — как сейчас'], ['blur', 'А. Размытая обложка под затемнением'], ['grad', 'Б. Вертикальный градиент тона'], ['amb', 'В. Свечение вокруг постера'], ['tonal', 'Г. Тональная поверхность']];
const m4grid = `<div class="v4">${V4.map(([v, name]) => `<div class="ptag" style="height:auto;margin:14px 0 6px"><b>${name}</b></div><div class="tp" style="gap:16px">${T4.map(([p, t, o, raw]) => heroOnly(p, t, o, raw, v)).join('')}</div>`).join('')}</div>`;
const m4full = (v) => dRelease({ v, tint: T4[0][3], poster: T4[0][0], title: T4[0][1], orig: T4[0][2] });
const m4phone = V4.filter(([v]) => v === '' || v === 'blur' || v === 'grad').map(([v, name]) => `<div class="ptag" style="height:auto;margin:18px 0 6px"><b>${name}</b></div>${mkA(T4.map(([p, t, o, raw, what]) => [what, relP(p, t, o, raw, v)]))}`).join('');

// Пятая версия: тот же тон на трёх уровнях. place: win — фон окна под обеими панелями,
// glass — то же и панели просвечивают, head — в шапках обеих панелей без кромки.
const EASE5 = [[0, 0.40], [0.18, 0.50], [0.36, 0.64], [0.54, 0.78], [0.72, 0.90], [0.88, 0.97], [1, 1]];
const scrim5 = (rgb) => `linear-gradient(to bottom, ${EASE5.map(([p, a]) => `rgb(${rgb} / ${Math.round(a * 100)}%) ${p * 100}%`).join(', ')})`;
const glow5 = (t, a0) => `linear-gradient(to bottom, ${[[0, 1], [0.18, 0.82], [0.36, 0.58], [0.54, 0.34], [0.72, 0.15], [0.88, 0.04], [1, 0]].map(([p, k]) => `${t}${hx(a0 * k)} ${p * 100}%`).join(', ')})`;
const relBody5 = (p, t, o) => `${dHero(p, t, o)}
    <div class="sech" style="margin-top:20px"><h4>Об аниме</h4>${ib('chevron_end', 'margin-right:-12px')}</div><div style="font-size:16px;line-height:24px;max-width:760px">${DESC_LONG}</div><div style="padding-top:8px;font-weight:500">Подробнее</div>
    <div class="x" style="gap:8px;padding-top:14px">${GENRES.map((g) => `<span class="chip">${g}</span>`).join('')}</div>
    <div class="two" style="padding-top:20px"><div><div class="sech"><h4>Оценки</h4></div><div class="x" style="gap:24px"><div style="text-align:center"><div style="font-size:57px;line-height:64px">4.8</div><div class="t2" style="font-size:12px">1 173 голоса</div></div>${bars}</div></div>
      <div><div class="sech"><h4>В списках у людей</h4></div>${lbar}${leg}</div></div>`;
const H5 = 470;
function dRel5(place, tech, [p, t, o, raw], s = 0.53) {
  const tone = raw && mute(raw, 0.12);
  const img = `url(${BLUR(p)})`;
  const on = tech === 'blur' || (tech === 'grad' && tone);
  let fr = ''; let main = 'background:var(--bg)'; let eps = 'background:var(--bg)';
  if (on && (place === 'win' || place === 'glass')) {
    fr = tech === 'blur' ? `background:var(--grain), ${scrim5('27 27 27')}, ${img} center/cover no-repeat` : `background:var(--grain), ${glow5(tone, place === 'glass' ? 46 : 60)}, #1b1b1b`;
    if (place === 'glass') { main = 'background:linear-gradient(to bottom, rgb(18 18 18 / 50%) 0, rgb(18 18 18 / 66%) 18%, rgb(18 18 18 / 84%) 40%, rgb(18 18 18 / 95%) 62%, rgb(18 18 18) 82%)'; eps = main; }
  } else if (on && place === 'head') {
    if (tech === 'blur') {
      main = `background:var(--grain), ${scrim5('18 18 18')} 0 0/100% ${H5 + 2}px no-repeat, ${img} 15% 0/330% ${H5}px no-repeat, var(--bg)`;
      eps = `background:var(--grain), ${scrim5('18 18 18')} 0 0/100% ${H5 + 2}px no-repeat, ${img} 88% 0/746% ${H5}px no-repeat, var(--bg)`;
    } else { main = `background:var(--grain), ${glow5(tone, 46)} 0 0/100% ${H5}px no-repeat, var(--bg)`; eps = main; }
  }
  return dframe(dshell('Каталог', true, `<div class="d-panes"><div class="d-pane" style="${main}">${relBody5(p, t, o)}</div>${dEpsPane.replace('<div class="d-pane">', `<div class="d-pane" style="${eps}">`)}</div>`), { s, st: fr });
}
const pair5 = (a, b, ta, tb) => `<div class="p5"><div><div class="ptag">${ta}</div>${a}</div><div><div class="ptag">${tb}</div>${b}</div></div>`;
const m5none = `${pair5(dRel5('', '', T4[0]), dRel5('', '', T4[1]), T4[0][4], T4[1][4])}${pair5(dRel5('', '', T4[2]), dRel5('', '', T4[3]), T4[2][4], T4[3][4])}`;
const m5place = (place) => T4.map((c) => pair5(dRel5(place, 'blur', c), dRel5(place, 'grad', c), `${c[4]} · А, размытая обложка`, `${c[4]} · Б, градиент тона${mute(c[3]) ? '' : ' — цвета нет, тон не включается'}`)).join('');
const m5big = (place, tech, k) => dRel5(place, tech, T4[k], 0.8);

const RES4 = `<div class="notes res4"><h5>Что делают другие — выжимка</h5><ul>${['<b>Material 3 не берёт цвет «сырым».</b> Исходный цвет картинки раскладывается в HCT на оттенок, насыщенность и тон, из него строятся тональные палитры, а роли интерфейса получают фиксированные тона. От обложки берут оттенок, светлоту и насыщенность задаёт система. (<a href="https://developer.android.com/design/ui/mobile/guides/styles/color">Android: цвет</a>, <a href="https://github.com/material-foundation/material-color-utilities/">Material Color Utilities</a>)', '<b>Palette (Android)</b> даёт шесть профилей — яркий и приглушённый, каждый в светлом, среднем и тёмном виде, — и отдельно «преобладающий» по числу пикселей. Любого профиля может не оказаться, нужен запасной путь; контраст текста поверх образца библиотека не гарантирует — проверять самим. (<a href="https://developer.android.com/training/material/palette-colors">Palette API</a>)', '<b>Spotify</b> (по стороннему разбору, официального описания нет): преобладающий цвет обложки → фильтр яркости → вертикальный градиент шапки в фон #121212; слишком тёмный цвет поднимают. Приём работает, потому что обложка там маленькая, а шапка — большая плоскость. (<a href="https://blakecrosley.com/guides/design/spotify">разбор Spotify</a>)', '<b>YouTube ambient mode</b>: кадр уменьшают до 10×6 пикселей, размывают и кладут под видео с непрозрачностью 0,4, края гасят; только в тёмной теме, слой декоративный и отключается при «меньше движения». Свечение дёшево, когда источник крошечный. (<a href="https://www.smashingmagazine.com/2023/07/recreating-youtube-ambient-mode-glow-effect/">Smashing: ambient mode</a>, <a href="https://support.google.com/youtube/answer/12827017">справка YouTube</a>)', '<b>Plex</b>: размытый или затемнённый арт фоном — настройка; когда размытый фон стали брать не из постера, а из другого арта, пользователи жаловались, что цвета фона спорят с постером. Фон должен быть из той же картинки, что стоит на странице. (<a href="https://forums.plex.tv/t/why-was-the-blurred-background-image-changed-to-fan-art/224673">форум Plex</a>)', '<b>Полосы на тёмных градиентах.</b> Сглаживание градиентов шумом стандарт разрешает, но не требует: Firefox и WebKit давали полосы там, где Chrome сглаживает, и заметнее всего это на переходах в 15–25 уровней яркости — ровно наш случай «тон → #121212». Лекарство — зерно или фактура картинки поверх перехода. (<a href="https://bugzilla.mozilla.org/show_bug.cgi?id=627771">Mozilla 627771</a>, <a href="https://bugs.webkit.org/show_bug.cgi?id=90339">WebKit 90339</a>)', '<b>Размытие на лету дорого.</b> Фильтры размытия — тяжёлая операция, на Android с ними известны рывки прокрутки, а <code>backdrop-filter</code> в Android WebView появился только в 129. Вывод: размытие готовить заранее, а не считать в вебвью. (<a href="https://bugzilla.mozilla.org/show_bug.cgi?id=1732817">Mozilla 1732817</a>, <a href="https://groups.google.com/a/chromium.org/g/blink-dev/c/GRl1_Qy97jM">Chromium: backdrop-filter</a>)', '<b>Сам оригинал</b> (наши снимки «Наруто» и «Твоё имя»): за шапкой лежит увеличенный размытый постер под затемнением, а не градиент одного цвета — видны пятна разных оттенков, оттого фон «живой».'].map((t) => `<li>${t}</li>`).join('')}</ul></div>`;

// ═══ страница тона обложки ═══
const NAMES = T4.map((c) => c[4]);
// place: glass — один слой под всем окном, панели просвечивают; head — тон в шапках обеих панелей.
// a — доля тона у верха, %.
const VARS = [
  { n: 'Стекло, градиент', place: 'glass', tech: 'grad', a: 46, d: 'Один приглушённый цвет обложки под всем окном, панели просвечивают у верха. Самый чистый и предсказуемый; у бесцветной обложки не включается.' },
  { n: 'Стекло, размытая обложка', place: 'glass', tech: 'blur', a: 0, d: 'То же размещение, что у 1, но вместо одного цвета — сама обложка, сильно размытая. Живее и ближе к оригиналу; у пёстрой обложки левый край окна другого цвета, чем правый.' },
  { n: 'Свет в шапках, градиент', place: 'head', tech: 'grad', a: 46, d: 'Тон только в верхней части каждой панели, рамка окна серая. Тише, чем 1: навигация и верхняя строка не красятся, но панели светятся каждая сама по себе.' },
  { n: 'Свет в шапках, размытая обложка', place: 'head', tech: 'blur', a: 0, d: 'Как 3, но в шапках — увеличенная размытая обложка. У панелей разные куски картинки и поэтому разный цвет.' },
  { n: 'Стекло, градиент — сильнее', place: 'glass', tech: 'grad', a: 64, d: 'Вариант 1 с тоном 64 % у верха вместо 46 %. Цвет виден сразу, рамка окна заметно цветная.' },
  { n: 'Стекло, градиент — слабее', place: 'glass', tech: 'grad', a: 30, d: 'Вариант 1 с тоном 30 % у верха. Оттенок скорее чувствуется, чем виден.' },
];
const GLASS = 'background:linear-gradient(to bottom, rgb(18 18 18 / 50%) 0, rgb(18 18 18 / 66%) 18%, rgb(18 18 18 / 84%) 40%, rgb(18 18 18 / 95%) 62%, rgb(18 18 18) 82%)';
function toneOf(v, [p, , , raw]) {
  const flat = 'background:var(--bg)';
  const o = { fr: '', main: flat, eps: flat };
  if (!v) return o;
  const t = raw && mute(raw, 0.12);
  const img = `url(${BLUR(p)})`;
  if (v.tech === 'grad' && !t) return o;
  if (v.place === 'glass') {
    o.fr = v.tech === 'blur' ? `background:var(--grain), ${scrim5('27 27 27')}, ${img} center/cover no-repeat` : `background:var(--grain), ${glow5(t, v.a)}, #1b1b1b`;
    o.main = GLASS; o.eps = GLASS;
  } else if (v.tech === 'blur') {
    o.main = `background:var(--grain), ${scrim5('18 18 18')} 0 0/100% ${H5 + 2}px no-repeat, ${img} 15% 0/330% ${H5}px no-repeat, var(--bg)`;
    o.eps = `background:var(--grain), ${scrim5('18 18 18')} 0 0/100% ${H5 + 2}px no-repeat, ${img} 88% 0/746% ${H5}px no-repeat, var(--bg)`;
  } else {
    o.main = `background:var(--grain), ${glow5(t, v.a)} 0 0/100% ${H5}px no-repeat, var(--bg)`; o.eps = o.main;
  }
  return o;
}
const win = (v, c, s) => {
  const o = toneOf(v, c);
  return dframe(dshell('Каталог', true, `<div class="d-panes"><div class="d-pane" style="${o.main}">${relBody5(c[0], c[1], c[2])}</div>${dEpsPane.replace('<div class="d-pane">', `<div class="d-pane" style="${o.eps}">`)}</div>`), { s, st: o.fr });
};

// ── стенд ──
const q = new URLSearchParams(location.search);
const clamp = (x, n) => Math.min(n, Math.max(1, Number(x) || 1)) - 1;
let vi = clamp(q.get('v'), VARS.length);
let ci = clamp(q.get('c'), T4.length);
let off = q.get('off') === '1';
const $ = (id) => document.getElementById(id);
const seg = (items, on, kind) => items.map((t, k) => `<button type="button" class="${k === on ? 'on' : ''}" data-${kind}="${k}">${t}</button>`).join('');
function draw() {
  const box = $('stand');
  const s = Math.min(1, (box.clientWidth - 2) / 1440);
  box.style.height = `${Math.round(900 * s) + 2}px`;
  box.innerHTML = win(off ? null : VARS[vi], T4[ci], s);
  $('sw-c').innerHTML = seg(NAMES, ci, 'c');
  $('sw-v').innerHTML = seg(VARS.map((v, k) => `<b>${k + 1}</b>${v.n}`), vi, 'v');
  $('off').classList.toggle('on', off);
  $('what').innerHTML = off ? '<b>Без тона</b> — так экран релиза выглядит сейчас.' : `<b>${vi + 1}. ${VARS[vi].n}.</b> ${VARS[vi].d}${VARS[vi].tech === 'grad' && !mute(T4[ci][3]) ? ' <i>У этой обложки цвета нет — тон не включён.</i>' : ''}`;
  history.replaceState(null, '', `?v=${vi + 1}&c=${ci + 1}${location.hash}`);
}
const setOff = (x) => { if (off !== x) { off = x; draw(); } };
document.addEventListener('click', (e) => {
  const b = e.target.closest('[data-v],[data-c]');
  if (!b) return;
  if (b.dataset.v !== undefined) vi = Number(b.dataset.v); else ci = Number(b.dataset.c);
  off = false; draw();
});
$('off').addEventListener('pointerdown', () => setOff(true));
['pointerup', 'pointerleave', 'pointercancel'].forEach((ev) => $('off').addEventListener(ev, () => setOff(false)));
document.addEventListener('keydown', (e) => {
  const n = VARS.length; const m = T4.length;
  if (e.code === 'ArrowRight') vi = (vi + 1) % n;
  else if (e.code === 'ArrowLeft') vi = (vi + n - 1) % n;
  else if (e.code === 'ArrowDown') ci = (ci + 1) % m;
  else if (e.code === 'ArrowUp') ci = (ci + m - 1) % m;
  else if (e.code === 'Space') { e.preventDefault(); setOff(true); return; } else return;
  e.preventDefault(); draw();
});
document.addEventListener('keyup', (e) => { if (e.code === 'Space') setOff(false); });
addEventListener('resize', draw);

// ── всё сразу ──
const GS = 0.228;
const cell = (v, c) => `<a href="?v=${v ? VARS.indexOf(v) + 1 : 1}&c=${T4.indexOf(c) + 1}${v ? '' : '&off=1'}#stand-top">${win(v, c, GS)}</a>`;
$('grid').innerHTML = `<div class="tg"><span></span>${NAMES.map((t) => `<span class="th">${t}</span>`).join('')}
  <span class="tn">Без тона<small>как сейчас</small></span>${T4.map((c) => cell(null, c)).join('')}
  ${VARS.map((v, k) => `<span class="tn"><b>${k + 1}</b>${v.n}</span>${T4.map((c) => cell(v, c)).join('')}`).join('')}</div>`;

// ── телефон ──
const ph = (k, v) => relP(T4[k][0], T4[k][1], T4[k][2], T4[k][3], v);
$('phone').innerHTML = [0, 2].map((k) => mkA([[`${NAMES[k]} · как сейчас`, ph(k, '')], [`${NAMES[k]} · градиент под обложкой`, ph(k, 'grad')], [`${NAMES[k]} · размытая обложка под обложкой`, ph(k, 'blur')]])).join('<div style="height:20px"></div>');

$('research').innerHTML = RES4;
draw();
