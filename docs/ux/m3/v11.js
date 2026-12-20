// Сравнение с Anixart v11: «у нас | у них | макет» по каждому предложению.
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

// ═══ макеты ═══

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

// ═══ макеты второй версии ═══
// Правило второй версии: всё, что не относится к предложению строки, совпадает
// с нынешним экраном. Добавленное обведено пунктиром (класс `nw`).

// 1. Франшиза шкалой — третья версия: «Все 27 частей» строкой группы, линия затухает к ней
const frChv = (on) => `<span class="chv${on ? ' on' : ''}">${M('chevron_end', 18)}</span>`;
const frRow = (img, t, s, pos, cur) => `<div class="li tall fr-row${cur ? ' here' : ''}"><span class="node ${pos}${cur ? ' cur' : ''}"></span>${th(img, 40)}<div class="g"><b>${t}</b><small>${s}</small></div>${cur ? '' : frChv()}</div>`;
const frAll = `<div class="li fr-row fr-all"><span class="node fade"></span><div class="g"><b>Все 27 частей</b></div>${frChv(1)}</div>`;
const here = '<span class="bdg">Вы здесь</span> ';
const relHead1 = `${bar('Наруто', ib('info_outline') + ib('more'))}
  <div class="sech" style="height:64px"><h4>Связанные релизы<small style="display:block;font-size:14px;line-height:18px;color:var(--tx2)">Наруто</small></h4></div>`;
// У нас сейчас: текущая часть — на акцентной поверхности (`.related-card--here`), линии нет.
const o1 = scr(`${relHead1}
  ${list(li(th(N(1), 40), 'Наруто', `Вы здесь · Сериал · 2002`, '', 'tall cur')
    + li(th(N(2), 40), 'Наруто: Найти тёмно-красный четырёхлистный клевер!', 'Спешл · 2003', chev, 'tall')
    + li(th(N(3), 40), 'Наруто: Спортивный фестиваль Конохи', 'Спешл · 2004', chev, 'tall'))}
  <div class="p" style="padding-top:4px"><span class="txt" style="padding-left:4px">Показать все</span></div>`);
const m1 = scr(`${relHead1}
  ${list(frRow(N(1), 'Наруто', `${here}Сериал · 2002`, 'first', 1)
    + frRow(N(2), 'Наруто: Найти тёмно-красный четырёхлистный клевер!', 'Спешл · 2003', '')
    + frRow(N(3), 'Наруто: Спортивный фестиваль Конохи', 'Спешл · 2004', '') + frAll)}`);
const m1b = frag(`<div style="padding:12px 0 12px">${list(frRow(N(2), 'Наруто: Найти тёмно-красный четырёхлистный клевер!', 'Спешл · 2003', 'up')
    + frRow(N(3), 'Наруто: Спортивный фестиваль Конохи', `${here}Спешл · 2004`, '', 1)
    + frRow('p5', 'Наруто 1: Книга искусств ниндзя Снежной принцессы', 'Фильм · 2004', '') + frAll)}</div>`, '', 372);

// 3. Оценки и списки одной группой — данные те же, что на нашем снимке
const L3 = [['#73c978', 'Смотрю', '6 095', 18], ['#c373c9', 'В планах', '20 329', 60], ['#6979ce', 'Просмотрено', '4 571', 14], ['#ffd468', 'Отложено', '1 672', 5], ['#ff605b', 'Брошено', '1 156', 3]];
const thinBars = `<div class="bars thin">${[['5', '58%'], ['4', '21%'], ['3', '8%'], ['2', '1%'], ['1', '4%']].map(([n, w]) => `<div>${n}<i style="--w:${w}"></i></div>`).join('')}</div>`;
// g1 — число ↔ гистограмма, g2 — цифра ↔ полоса, cap — предел длины полос; mk — выноски промежутков.
const rcTop = ({ g1 = 16, g2 = 10, cap = 0, mk = false, id = '' } = {}) => `<div class="li rc${mk ? ' mk' : ''}"${id ? ` id="${id}"` : ''}><div class="x" style="gap:0;flex:1;min-width:0"><div style="flex:none"><div class="big">4,3</div><div class="t2" style="font-size:13px;line-height:16px">2 104 голоса</div></div><i class="gp" style="width:${g1}px"></i><div class="bars thin g2" style="--g2:${g2}px;${cap ? `flex:0 1 ${cap + 10 + g2}px` : ''}">${[['5', '58%'], ['4', '21%'], ['3', '8%'], ['2', '1%'], ['1', '4%']].map(([n, w]) => `<div>${n}<i style="--w:${w}"></i></div>`).join('')}</div></div></div>`;
const rcRest = `<div class="li" style="min-height:52px;padding-right:12px"><div class="g"><b>Ваша оценка</b></div><span class="x t2" style="gap:4px">${Array(5).fill(M('star_border', 26)).join('')}</span></div>
  <div class="li rc"><div class="x" style="padding-bottom:10px"><b class="g" style="font-weight:500">В списках у людей</b><span class="t2" style="font-size:13px">33 823</span></div>
    <div class="lbar sg">${L3.map(([c, , , f]) => `<i style="flex:${f};background:${c}"></i>`).join('')}</div>
    <div class="leg3">${L3.map(([c, t, n]) => `<span><i class="dot" style="background:${c};width:8px;height:8px"></i>${t} <b>${n}</b></span>`).join('')}<span>${M('heart', 13)}В избранном <b>14 115</b></span></div></div>`;
// Пятая версия: по горизонтали — ровно вторая версия; vc — сжатая вертикаль. Звёзды — цели 44×48.
const stars5 = `<span class="x t2 st5">${Array(5).fill(`<i>${M('star_border', 26)}</i>`).join('')}</span>`;
const yourRow = (vc) => (vc ? `<div class="li yr"><div class="g"><b>Ваша оценка</b></div>${stars5}</div>` : `<div class="li" style="min-height:52px;padding-right:12px"><div class="g"><b>Ваша оценка</b></div><span class="x t2" style="gap:4px">${Array(5).fill(M('star_border', 26)).join('')}</span></div>`);
const listsCard = rcRest.slice(rcRest.indexOf('<div class="li rc">'));
const grp3 = (vc, id = '', mkv = false) => `<div class="list g3${vc ? ' vc' : ''}${mkv ? ' mkv' : ''}"${id ? ` id="${id}"` : ''}>${rcTop({})}${yourRow(vc)}${listsCard}</div>`;
const rcFrag = (vc, id) => frag(`<div style="padding:14px 0">${grp3(vc, id, true)}</div>`, '', 384);
const m3cmp = [['Вторая версия', rcFrag(false, 'g3a')], ['Стало: сжато по вертикали', rcFrag(true, 'g3b')]];
const G3 = ['фантастика', 'экшен', 'организованная преступность', 'супер сила'];
const m3 = scr(`${bar('Герой-мерзавец')}
  <div class="p x" style="gap:8px;flex-wrap:wrap;padding-top:4px">${G3.map((g) => `<span class="chip">${g}</span>`).join('')}</div>
  ${sech('Оценки и списки')}${grp3(true, 'g3f')}`);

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

// 6–8. Серии
const ring = (p, glyph, cls = '') => `<span class="ib ${cls}" style="width:40px;color:var(--tx)"><svg width="24" height="24" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" fill="none" stroke="var(--s3)" stroke-width="2.5"/><circle cx="12" cy="12" r="10" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-dasharray="${(p * 62.83 / 100).toFixed(1)} 62.83" transform="rotate(-90 12 12)"/>${glyph}</svg></span>`;
const pauseG = `<rect x="9" y="8.5" width="2.2" height="7" rx=".6" fill="currentColor"/><rect x="12.8" y="8.5" width="2.2" height="7" rx=".6" fill="currentColor"/>`;
const playG = `<path d="M10 8.2v7.6l6-3.8z" fill="currentColor"/>`;
const sIb = (i, cls = '') => `<span class="ib ${cls}" style="width:40px">${M(i)}</span>`;
const dl = sIb('download');
const more = `<span class="ib" style="width:40px;margin-left:-8px">${M('more')}</span>`;
const loc = (i, t, cls = '') => `<span class="loc ${cls}">${M(i, 18)}${t}</span>`;
const epsHead = `${bar('Серии', ib('more'), 'AniLiberty, Kodik')}${list(li(ic('voice'), 'Озвучка', 'AniLiberty, 10 эп.', chev))}`;
// Строка сейчас (телефон): слово справа, состояние на диске — значком и словом.
const epO = (n, { note = '', state = dl, cls = '', prog = '' } = {}) => `<div class="li ep2 ${cls}"><div class="g"><b>${n} серия</b></div>${note ? `<small>${note}</small>` : ''}${state}${prog}</div>`;
const epRowsO = list([
  epO(1, { note: 'просмотрена', prog: `<i class="epp done"></i>` }), epO(2, { note: 'просмотрена', prog: `<i class="epp done"></i>` }),
  epO(3, { note: 'осталось 12 мин', cls: 'cur', prog: `<i class="epp" style="--w:48%"></i>` }),
  ...[4, 5, 6, 7, 8, 9, 10].map((n) => epO(n))].join(''), 'margin-top:12px');
const epUnder = `<div class="scr">${epsHead}${epRowsO}</div>`;
// Строка по предложению 8 (третья версия): справа одна кнопка-значок загрузки, меню нет;
// подпись прогресса — второй строкой, приглушённо.
const epN = (n, { sub = '', state = dl, cls = '', prog = '' } = {}) => `<div class="li ep2 ${cls}"><div class="g"><b>${n} серия</b>${sub ? `<small class="eps">${sub}</small>` : ''}</div>${state}${prog}</div>`;
const epRowsN = list([
  epN(1, { sub: 'просмотрена', state: `<span class="nw rnd">${sIb('check_circle')}</span>`, prog: `<i class="epp done"></i>` }),
  epN(2, { sub: 'просмотрена', state: `<span class="nw rnd">${ring(37, pauseG)}</span>`, prog: `<i class="epp done"></i>` }),
  epN(3, { sub: 'осталось 12 мин', cls: 'cur', prog: `<i class="epp" style="--w:48%"></i>` }),
  ...[4, 5, 6, 7, 8, 9, 10].map((n) => epN(n))].join(''), 'margin-top:12px');
const m8 = frame(`<div class="scr">${epsHead}${epRowsN}</div>`);
const dEp = (n, { sub = '', right = '', state = '', cls = '', prog = '' } = {}) => `<div class="ep ${cls}"><span class="g"><span>${n} серия</span>${sub ? `<small class="eps">${sub}</small>` : ''}</span>${right ? `<small>${right}</small>` : ''}${state}${prog}</div>`;
const dPanel = (rows) => `<div class="dwrap" style="width:320px;height:600px"><div class="fr m3e dk" style="display:block;box-sizing:border-box;width:400px;height:750px;transform:scale(.8);background:var(--bg);padding:24px">
  <div class="sech" style="margin-top:-8px"><h4>Серии</h4>${ib('more', 'margin-right:-12px')}</div>
  <div class="ep" style="height:56px;border-radius:16px;margin-bottom:12px">${M('voice')}<span class="g">Озвучка</span><small>AniLiberty, 10 эп.</small>${M('chevron_end', 20)}</div>
  <div class="eps">${rows}</div><div style="text-align:center;padding-top:16px;font-weight:500">Показать все серии (24)</div></div></div>`;
const hov = `<span class="ib hv" style="width:40px">${M('download')}</span>`;
const m8dOld = dPanel([
  dEp(1, { right: 'просмотрена', state: loc('check', 'Скачана', 'ok'), prog: `<i class="epp done"></i>` }),
  dEp(2, { right: 'просмотрена', state: loc('download', '37 %'), prog: `<i class="epp done"></i>` }),
  dEp(3, { right: 'осталось 12 мин', cls: 'on', prog: `<i class="epp" style="--w:48%"></i>` }),
  dEp(4), dEp(5, { state: hov, cls: 'hover' }),
  ...[6, 7, 8, 9, 10, 11, 12].map((n) => dEp(n))].join(''));
const m8dNew = dPanel([
  dEp(1, { sub: 'просмотрена', state: sIb('check_circle'), prog: `<i class="epp done"></i>` }),
  dEp(2, { sub: 'просмотрена', state: ring(37, pauseG), prog: `<i class="epp done"></i>` }),
  dEp(3, { sub: 'осталось 12 мин', cls: 'on', prog: `<i class="epp" style="--w:48%"></i>` }),
  dEp(4), dEp(5, { state: hov, cls: 'hover' }),
  ...[6, 7, 8, 9, 10, 11, 12].map((n) => dEp(n))].join(''));

// 6. Диалог «Скачать серии»
const QS = ['720p', '480p', '360p'];
const skel = `<span class="chip sk" style="width:44px"></span><span class="chip sk" style="width:44px"></span><span class="chip sk" style="width:44px"></span>`;
const dlBody = (s, desk) => {
  const head = `<div class="sht" style="padding-bottom:4px"><b>Скачать серии</b><span class="t2">${REL} · AniLiberty, Kodik</span></div>`;
  const foot = (btn, off, tonal) => (desk
    ? `<div class="x" style="justify-content:flex-end;gap:8px;margin-top:20px"><span class="txt">Отмена</span><span class="b ${tonal ? '' : 'filled'} ${off ? 'off' : ''}" style="height:40px;padding:0 24px;${tonal ? 'background:var(--sc);color:var(--on-sc)' : ''}">${btn}</span></div>`
    : `<div class="b ${tonal ? '' : 'filled'} ${off ? 'off' : ''}" style="margin-top:16px;${tonal ? 'background:var(--sc);color:var(--on-sc)' : ''}">${btn}</div>`);
  if (s.done) return `${head}<div class="est"><span class="ok">${M('check_circle')}</span><div class="g"><div style="font-size:16px;line-height:22px">Все серии уже скачаны или стоят в очереди</div><div class="t2" style="font-size:13px">10 из 10</div></div></div>${foot('Открыть загрузки', false, true)}`;
  return `${head}
  <div class="lbl" style="padding-left:4px">Серии</div><div class="x" style="gap:8px">${chip('Непросмотренные · 8', !s.all)}${chip('Все · 10', !!s.all)}</div>
  <div class="lbl" style="padding-left:4px">Качество</div><div class="x" style="gap:8px">${s.wait ? skel : QS.map((q, k) => chip(q, k === s.q)).join('')}</div>
  <div class="t2" style="font-size:12px;line-height:16px;padding:10px 4px 0">${s.note}</div>
  <div class="est"><span class="${s.bad ? 'er' : 't2'}">${M(s.bad ? 'alert' : 'download')}</span><div class="g"><div style="font-size:16px;line-height:22px">${s.est}</div><div class="${s.bad ? 'er' : 't2'}" style="font-size:13px">${s.bad || s.free || 'свободно 8,4 ГБ'}</div></div>${s.tip ? `<span class="chip" style="color:var(--tx)">${s.tip}</span>` : ''}</div>
  ${foot(s.btn, s.off)}`;
};
const DL = {
  a: { q: 0, note: 'В настройках плеера выбрано 1080p — у этого источника лучшее 720p.', est: '≈ 2,1 ГБ', btn: 'Скачать 8 серий' },
  b: { q: 1, note: 'Если у какой-то серии нет 480p, возьмём ближайшее ниже.', est: '≈ 1,1 ГБ', btn: 'Скачать 8 серий' },
  c: { all: 1, q: 0, note: 'В настройках плеера выбрано 1080p — у этого источника лучшее 720p.', est: '≈ 2,6 ГБ', bad: 'не хватит места: свободно 2,3 ГБ', tip: 'В 480p — ≈ 1,4 ГБ', btn: 'Скачать 10 серий', off: 1 },
  d: { done: 1 },
  e: { wait: 1, note: 'Узнаём у источника, какие качества есть…', est: 'Размер посчитаем по качеству', btn: 'Скачать 8 серий', off: 1 },
};
const dlSheet = (s) => sheet(epUnder, dlBody(s));
const m6 = mk6();
function mk6() {
  return [['1. Открыли: непросмотренные, лучшее качество источника', dlSheet(DL.a)], ['2. Выбрали качество ниже — оценка пересчиталась', dlSheet(DL.b)], ['3. «Все» — места не хватает, кнопка выключена, подсказка', dlSheet(DL.c)], ['4. Качать нечего', dlSheet(DL.d)], ['5. Пока источник не ответил', dlSheet(DL.e)]];
}
const m6d = dRelease({ over: `<div class="d-scrim"></div><div class="d-dialog">${dlBody(DL.a, true)}</div>` });
const m6dc = `<div class="dwrap" style="width:422px;height:auto"><div class="m3e dk" style="box-sizing:border-box;width:528px;zoom:.8;padding:24px;background:var(--s1);color:var(--tx);font-size:14px">${dlBody(DL.c, true)}</div></div>`;

// 7. Загрузки — наш экран один в один, добавлены полоса места и пауза
const dGroup = (img, t, meta, rows = '', barw = null) => `<div class="dgrp"><div class="x" style="gap:12px">${th(img, 40)}<div class="g"><b>${t}</b><small>${meta}</small>${barw !== null ? `<div class="prog" style="--w:${barw}%;margin-top:8px;max-width:420px"></div>` : ''}</div>${ib('expand_more')}${ib('more', 'margin-left:-12px')}</div>${rows ? `<div class="drows">${rows}</div>` : ''}</div>`;
const dEpi = (icon, cls, n, note, acts, bar = null) => `<div class="depi ${cls}"><span class="lead">${M(icon)}</span><div class="g"><b>${n} серия</b><small>${note}</small></div>${acts}${bar !== null ? `<div class="prog" style="--w:${bar}%"></div>` : ''}</div>`;
const dMore = ib('more', 'margin-left:-12px');
const grpRun = (paused) => dGroup('poster2c', REL, paused ? 'AniLiberty · 2 серии · 0,5 ГБ · на паузе 1 · в очереди 1' : 'AniLiberty · 2 серии · 0,5 ГБ · загружается 1 · в очереди 1',
  (paused ? dEpi('exo_icon_pause', '', 3, 'На паузе · 37 %', `<span class="nw rnd">${ring(37, playG)}</span>${dMore}`, 37) : dEpi('download', '', 3, 'Загружается · 2,1 МБ/с · осталось 3 мин', `<span class="nw rnd">${ring(37, pauseG)}</span>${dMore}`, 37))
  + dEpi('clock', '', 4, 'В очереди', ib('close'))
  + dEpi('play', '', 1, 'Готово', ib('trash_outline')) + dEpi('play', '', 2, 'Готово', ib('trash_outline')), 62);
const grpDone = dGroup('p3', 'О моём перерождении в меч 2', 'AniDUB · 10 серий · 3,4 ГБ', dEpi('play', '', 1, 'Готово', ib('trash_outline')));
// Состояния шапки: idle — ничего не качается, run — идёт загрузка, pause — на паузе, low — мало места.
const ST7 = [['idle', 'Ничего не качается'], ['run', 'Идёт загрузка'], ['pause', 'На паузе'], ['low', 'Мало места']];
const ACT7 = { idle: '', run: 'Загружается 1, в очереди 1 · ≈ 3 мин', pause: 'На паузе 2 серии', low: 'Загружается 1, в очереди 1 · ≈ 3 мин' };
const FREE7 = (st) => (st === 'low' ? '0,6 ГБ' : '8,4 ГБ');
const LOW7 = 'очереди нужно ещё ≈ 1,2 ГБ';
// А. Две строки: что происходит — заметно и только при очереди; что на устройстве — тихо и всегда.
const headA = (st) => `<div class="h7">${ACT7[st] ? `<div class="a">${ACT7[st]}</div>` : ''}<div class="q">14 серий · 4,1 ГБ${st === 'low' ? '' : ' · свободно 8,4 ГБ'}</div>${st === 'low' ? `<div class="q er">${M('alert', 16)}Свободно 0,6 ГБ — ${LOW7}</div>` : ''}</div>`;
// Б. Ячейки показателей, как у релиза; строка «что происходит» — под ними, только при очереди.
const headB = (st) => `<div class="h7 cells"><div class="stats"><div><b>14</b><small>серий</small></div><div><b>4,1 ГБ</b><small>занято</small></div><div class="${st === 'low' ? 'er' : ''}"><b>${FREE7(st)}</b><small>${st === 'low' ? 'мало места' : 'свободно'}</small></div></div>${ACT7[st] ? `<div class="act">${M(st === 'pause' ? 'exo_icon_pause' : 'download', 18)}${ACT7[st]}</div>` : ''}</div>`;
// В. В шапке только то, что происходит; итоги — тихой строкой под списком; мало места — плашкой.
const warn7 = `<div class="warn7">${M('alert', 20)}<div><b>Мало места: свободно 0,6 ГБ</b><small>${LOW7[0].toUpperCase() + LOW7.slice(1)}</small></div></div>`;
const headC = (st) => `<div class="h7">${st === 'low' ? warn7 : ''}${ACT7[st] ? `<div class="a">${ACT7[st]}</div>` : ''}</div>`;
const foot7 = `<div class="foot7">14 серий · 4,1 ГБ на устройстве · свободно 8,4 ГБ</div>`;
const HEADS7 = [['А. Две строки: сейчас — крупно, на устройстве — тихо', headA], ['Б. Ячейки показателей, как у релиза', headB], ['В. В шапке только «сейчас», итоги — под списком', headC]];
const chipsRow7 = (st) => `<div class="x p" style="gap:8px;padding-top:8px"><span class="chip dd">Недавние${M('arrow_drop_down', 18)}</span>${st === 'idle' ? '' : `<span class="chip ic">${M(st === 'pause' ? 'play' : 'exo_icon_pause', 18)}${st === 'pause' ? 'Продолжить все' : 'Приостановить все'}</span>`}</div>`;
const grp7 = (st) => (st === 'idle' ? grpDone : grpRun(st === 'pause'));
const top7 = (head, st, h) => frag(`${bar('Загрузки')}
  <div class="field2" style="margin:4px 16px 0">${M('search')}<span>Найти в загрузках</span></div>${head(st)}${chipsRow7(st)}${grp7(st)}`, '', h);
const m7grid = mkA(ST7.map(([st, t]) => [t, top7(headA, st, 372)]));
const dTools7 = (st) => `<div class="field2" style="flex:none;width:388px">${M('search')}<span>Найти в загрузках</span></div><span class="chip dd" style="height:40px">Недавние${M('arrow_drop_down', 18)}</span>${st === 'idle' ? '' : `<span class="chip ic" style="height:40px">${M(st === 'pause' ? 'play' : 'exo_icon_pause', 18)}${st === 'pause' ? 'Продолжить все' : 'Приостановить все'}</span>`}<span class="txt" style="gap:8px;color:var(--tx)">${M('open_in_new', 18)}Открыть папку</span>`;
const dHead7 = (head, st) => `<div class="x dh7" style="gap:8px"><div class="g">${head(st)}</div>${dTools7(st)}</div>`;
const dStrip7 = (head, st, h = 96) => `<div class="dwrap" style="width:1037px;height:${Math.round(h * 0.8)}px"><div class="fr m3e dk" style="display:block;box-sizing:border-box;width:1296px;height:${h}px;transform:scale(.8);background:var(--bg);padding:20px 24px 0">${dHead7(head, st)}</div></div>`;
const m7dgrid = `<div class="dst7">${ST7.map(([st, t]) => `<div><span>${t}</span>${dStrip7(headA, st, 96)}</div>`).join('')}</div>`;
const m7 = frame(`<div class="scr">${bar('Загрузки')}
  <div class="field2" style="margin:4px 16px 0">${M('search')}<span>Найти в загрузках</span></div>${headA('run')}
  ${chipsRow7('run')}${grpRun(false)}${grpDone}</div>`);
const m7d = dframe(dshell('Загрузки', false, `<div class="d-pane">${dHead7(headA, 'run')}
  ${grpRun(false)}${grpDone}</div>`), { h: 640 });

// 9–11. Коллекции
const COLS = [['v11/c2.jpg', 'Забытое — не значит плохое', 'Ziean', 94, '9 902', '98'], ['v11/c1.jpg', '100 лучших аниме: для тех, кто не знает, что посмотреть', 'WetFlame', 100, '11 617', '159'], ['img/p2.jpg', 'Спорт, от которого хочется встать с дивана', 'Arisu Koyama', 26, '18 456', '351'], ['img/banner.jpg', 'Тёмные герои и секретные лаборатории', 'shedbu', 42, '19 940', '351'], ['v11/c3.jpg', 'Как знакомиться со вселенной Fate', 'Ролопечико', 18, '13 310', '298'], ['img/p6.jpg', 'Меха и магия: лучшее за десять лет', 'Adamasto', 57, '17 658', '229']];
const plural = (n) => (n % 10 === 1 && n % 100 !== 11 ? 'релиз' : n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 12 || n % 100 > 14) ? 'релиза' : 'релизов');
const pills = (fav, com) => `<span class="cpills"><span>${M('comment_outline', 14)}${com}</span><span>${M('ic_star_rate', 14)}${fav}</span></span>`;
// Сейчас: название поверх кадра, счётчики справа сверху, под кадром автор.
const ccOld = ([img, t, a, , fav, com], w) => `<div class="cc" style="width:${w}"><div class="cv o"><img src="${img}">${pills(fav, com)}<b>${t}</b></div><div class="t2 by0">${a}</div></div>`;
// Вариант А: название под кадром, автор с числом релизов.
const cc = ([img, t, a, n, fav, com], w, match) => `<div class="cc" style="width:${w}"><div class="cv"><img src="${img}">${pills(fav, com)}</div><b>${t}</b><div class="x t2 by">${av(a[0], 20)}<span>${a}</span>·${match ? `<span class="ok" style="font-weight:500">совпадение ${match} %</span>` : `<span>${n} ${plural(n)}</span>`}</div></div>`;
// Вариант Б: карточка как сейчас, плотнее подложка под названием и число релизов у автора.
const ccFix = ([img, t, a, n, fav, com], w) => `<div class="cc" style="width:${w}"><div class="cv o fx"><img src="${img}">${pills(fav, com)}<b>${t}</b></div><div class="t2 by0">${a} · ${n} ${plural(n)}</div></div>`;
const cmp9 = (f, h) => frag(`<div class="p" style="display:grid;gap:14px;padding-top:14px">${COLS.slice(0, 4).map((c) => f(c, '100%')).join('')}</div>`, '', h);
const m9 = [['Сейчас', cmp9(ccOld, 870)], ['Вариант А: название под кадром', cmp9(cc, 1010)], ['Вариант Б: как сейчас, плотнее подложка и число релизов', cmp9(ccFix, 870)]];
const colHead = `${srow('Поиск коллекций')}`;
const m10a = scr(`${colHead}${sech('Популярные за неделю', 1)}<div class="shelf">${ccOld(COLS[4], '272px')}${ccOld(COLS[0], '272px')}</div>
  ${sech('Под ваш вкус', 1)}<div class="shelf">${ccOld(COLS[5], '272px')}${ccOld(COLS[2], '272px')}</div>
  <div class="x p" style="padding-top:20px"><span class="chip dd">Лидеры рейтинга${M('arrow_drop_down', 18)}</span><span class="g"></span><span class="t2">150 469 всего</span></div>
  <div class="p" style="display:grid;gap:14px;padding-top:12px">${ccOld(COLS[3], '100%')}</div>`, 2);
const arrows = `<span class="ib" style="opacity:.4">${M('exo_ic_chevron_left')}</span><span class="ib" style="margin-right:-12px">${M('chevron_end')}</span>`;
const m10d = dframe(dshell('Коллекции', false, `<div class="d-pane">
  <div class="sech"><h4>Популярные за неделю</h4>${arrows}</div><div class="shelf">${[4, 0, 1, 3].map((k) => ccOld(COLS[k], '340px')).join('')}</div>
  <div class="sech" style="margin-top:20px"><h4>Под ваш вкус</h4>${arrows}</div><div class="shelf">${[5, 2, 3, 0].map((k) => ccOld(COLS[k], '340px')).join('')}</div>
  <div class="x" style="margin-top:28px;gap:16px"><span class="chip dd">Лидеры рейтинга${M('arrow_drop_down', 18)}</span><span class="g"></span><span class="t2">150 469 всего</span></div>
  <div style="display:grid;grid-template-columns:repeat(3,1fr);gap:20px 16px;padding-top:12px">${[3, 1, 4].map((k) => ccOld(COLS[k], '100%')).join('')}</div>
  </div>`, 'Поиск коллекций'), { h: 1010 });
const scen10 = `<table class="scn"><tr><th>Вопрос человека</th><th>Сейчас</th><th>С полками</th></tr>
  <tr><td>Что нового на этой неделе?</td><td>Открыть меню порядка и выбрать «Популярные за неделю» — два нажатия, и надо знать, что такой порядок есть. По умолчанию — «Лидеры рейтинга», верх которого не меняется годами.</td><td>Видно сразу: первая полка. <b>Плюс есть.</b></td></tr>
  <tr><td>Что подходит мне?</td><td>Никак: такого отбора у нас нет.</td><td>Вторая полка «Под ваш вкус» (только со входом). <b>Плюс есть</b>, но это новый запрос к серверу <code>collection/hub</code>, формат которого ещё не снят.</td></tr>
  <tr><td>Где мои коллекции?</td><td>«Списки → Коллекции»: свои и избранные вместе (решение F10 от 2026-11-20: всё личное — там).</td><td>У оригинала — полка «Созданные вами». Нам она дала бы дубль того, что уже есть в «Списках», и спорила бы с F10. <b>Плюса нет — в макет не включена.</b></td></tr></table>`;

// 11. Страница коллекции — частями шапки релиза
const LM = [['#73c978', 'Смотрю', 4], ['#c373c9', 'В планах', 9], ['#6979ce', 'Просмотрено', 34], ['#ffd468', 'Отложено', 2], ['#ff605b', 'Брошено', 1]];
const cStats = `<div class="stats"><div><b>100</b><small>релизов</small></div><div><b>11 617 ★</b><small>в избранном</small></div><div><b>23 марта</b><small>обновлена</small></div></div>`;
const cTiles = `<div class="tiles"><span>${M('heart_outline', 22)}В избранное</span><span>${M('comment_outline', 22)}Отзывы · 159</span><span>${M('export_variant', 22)}Поделиться</span></div>`;
const inLists = `${LM.map(([c, , f]) => `<i style="flex:${f};background:${c}"></i>`).join('')}`;
const legM = LM.map(([c, t, n]) => `<div><span class="dot" style="background:${c}"></span><span class="t2">${t}</span><b style="font-weight:500">${n}</b></div>`).join('');
const cDesc = 'Сто тайтлов, с которых стоит начать: от классики девяностых до сериалов последних лет. Порядок — не рейтинг, а маршрут: от простого к сложному.';
const CT = '#c4513c'; // тон обложки коллекции; сила — «средняя», пока не решено в № 4
const m11 = frame(`<div class="scr">${heroP('v11/c1.jpg', '100 лучших аниме', 'Коллекция · WetFlame', 'создана 28 октября 2020', tbOf(CT, 1), 'height:300px;background-position:center').replace(`<span class="ibt">${M('info_outline')}</span>`, '')}
  <div class="tnz" style="--tb:${tbOf(CT, 1)}">${cStats}<div class="p" style="padding-top:20px"><div class="b filled">${M('shuffle', 22)}Случайный релиз</div>${cTiles}</div></div>
  <div class="p" style="padding-top:16px;line-height:20px">${cDesc}</div>
  ${list(li(av('W'), 'WetFlame', '', chev), 'margin-top:14px')}
  ${sech('В ваших списках')}<div class="p"><div class="lbar">${inLists}</div><div class="leg2">${legM}</div></div></div>${nav(2)}`);
const m11d = dframe(dshell('Коллекции', true, `<div class="d-panes"><div class="d-pane" style="${tintBg(CT, 226, 1)}">
    <div class="d-hero" style="grid-template-columns:272px minmax(0,1fr)"><img src="v11/c1.jpg" style="width:272px;height:153px"><div>
      <div class="x"><h3 class="g">100 лучших аниме</h3>${ib('more', 'margin-right:-12px')}</div>
      <div style="padding-top:16px">${cStats}</div>
      <div class="x" style="gap:12px;padding-top:24px"><span class="b filled">${M('shuffle', 22)}Случайный релиз</span>${cTiles}</div></div></div>
    <div class="sech" style="margin-top:20px"><h4>100 релизов</h4></div>
    <div class="grid" style="grid-template-columns:repeat(5,1fr);gap:16px 12px">${[...R, ...R].slice(0, 10).map((r) => po(r)).join('')}</div>
  </div>
  <div class="d-pane"><div class="sech" style="margin-top:-8px"><h4>О коллекции</h4></div>
    <div style="font-size:15px;line-height:22px">${cDesc}</div>
    <div class="ep" style="height:64px;border-radius:20px;margin-top:16px;background:var(--s1)">${av('W')}<span class="g" style="font-size:16px">WetFlame</span>${M('chevron_end', 20)}</div>
    <div class="t2" style="padding-top:12px;font-size:13px">создана 28 октября 2020</div>
    <div class="sech" style="margin-top:12px"><h4>В ваших списках</h4></div><div class="lbar">${inLists}</div><div class="leg">${legM}</div>
  </div></div>`, 'Поиск коллекций'));

// 15. Комментарии — один комментарий с ответами, до и после
const votes = (v) => `<div class="vt" style="gap:10px;padding-top:8px">${M('media3_icon_thumb_up_unfilled', 22)}<span class="ok">${v}</span>${M('media3_icon_thumb_down_unfilled', 22)}<span style="color:var(--tx);padding-left:14px">Ответить</span></div>`;
const cmt = ({ a, n, d, at, t, v, tail = '', s = 40, cls = '' }) => `<div class="cm ${cls}">${av(a, s)}<div class="g"><div><b style="font-weight:500">${n}</b> <span class="t2" style="font-size:13px">· ${d}</span></div>${at ? `<div class="at">${at}</div>` : ''}<div style="padding-top:2px;font-size:15px;line-height:21px">${t}</div>${votes(v)}${tail}</div></div>`;
const showR = (n) => `<div class="shr">Показать ${n}</div>`;
const C1 = { a: 'В', n: 'Всезнающий гуру', d: '2 мая', t: 'Герой-мерзавец — это одноклассник, который помогает списать контрольную, а затем требует купить пиццу в качестве платы', v: '207' };
const RP = [{ a: 'N', n: 'Nurtilek', d: '2 мая', t: 'И ещё делает вид, что это он тебе должен', v: '41' }, { a: 'J', n: 'Jester', d: '3 мая', t: 'Пицца — честная цена', v: '12' }];
// Ответы на телефоне у нас сейчас: отступ 44, аватар 32, линии нет (`app.css`, `pointer: coarse`).
const m15 = {
  foldOld: frag(`<div style="padding:6px 0 18px">${cmt({ ...C1, at: 'на 16 серии', tail: showR('2 ответа') })}</div>`, '', 240),
  foldNew: frag(`<div style="padding:6px 0 18px">${cmt({ ...C1, at: '<span class="nw">На момент выхода 16 серии</span>', tail: `<div class="shr">Показать 2 ответа${M('chevron_end', 18)}</div>`, cls: 'fold' })}</div>`, '', 240),
  openOld: frag(`<div style="padding:6px 0 18px">${cmt({ ...C1, at: 'на 16 серии' })}<div class="reps1">${RP.map((r) => cmt({ ...r, s: 32 })).join('')}</div></div>`, '', 430),
  openNew: frag(`<div style="padding:6px 0 18px">${cmt({ ...C1, at: 'На момент выхода 16 серии', cls: 'open' })}${RP.map((r, k) => cmt({ ...r, s: 32, cls: `rep ${k === RP.length - 1 ? 'end' : ''}` })).join('')}</div>`, '', 430),
};

// 8. Справка по значку — под макетом, не в кадре.
const leg8 = `<div class="m3e leg8"><span>${M('download', 20)}нет на устройстве — скачать</span><span>${M('clock', 20)}в очереди</span><span>${ring(37, pauseG)}качается — пауза</span><span>${ring(37, playG)}на паузе — продолжить</span><span>${M('check_circle', 20)}скачана</span><span class="er">${M('alert', 20)}сбой — повторить</span></div>`;

// 12. Системное: парами «до / после»
const posters = (brd) => `<div class="grid" style="grid-template-columns:1fr 1fr;gap:12px;padding:0 28px">${[['p3', 'О моём перерождении в меч 2', '9 из 12 эп.', '4.5'], ['p2', 'Новый принц тенниса', '9 из 13 эп.', '3.6']].map((r) => po(r, '', brd ? 'brd' : '')).join('')}</div>`;
const m12a = (brd) => frag(`<div class="band"><div class="cap2">Тёмная тема</div>${posters(brd)}</div><div class="m3e light band" style="height:100%"><div class="cap2">Светлая тема</div>${posters(brd)}</div>`, '', 620);
const OLD = { w: ['#73c978', '#111'], p: ['#c373c9', '#fff'], c: ['#6979ce', '#fff'], h: ['#ffd468', '#111'], d: ['#ff605b', '#fff'] };
const NEW = { w: ['#2e7d32', '#fff'], p: ['#8e3b9a', '#fff'], c: ['#4255c0', '#fff'], h: ['#9a6f00', '#fff'], d: ['#c62828', '#fff'] };
const m12b = (S, fix) => frag(`<div class="band" style="height:100%"><div class="cap2">Статус в строке и на плитке</div>
  <div class="sgrp">${[['w', 'Смотрю', '6 095'], ['p', 'В планах', '20 329'], ['c', 'Просмотрено', '4 571'], ['h', 'Отложено', '1 672'], ['d', 'Брошено', '1 156']].map(([k, t, n]) => `<div class="sr" style="height:44px"><span class="dot" style="background:${S[k][0]};width:12px;height:12px"></span><span class="g">${t}</span><small>${n}</small></div>`).join('')}</div>
  <div class="tiles" style="margin-top:12px"><span style="${fix ? 'background:color-mix(in srgb,#ffd468 34%,transparent);color:#765500' : 'background:var(--sc);color:var(--on-sc)'}">${M('bookmarks_filled', 22)}<span class="x" style="gap:5px"><i class="dot" style="width:8px;height:8px;background:${S.h[0]}"></i>Отложено</span></span><span>${M('heart_outline', 22)}В избранное</span><span>${M('comment_outline', 22)}Отзывы · 5</span></div>
  <div class="cap2" style="padding-top:14px">Легенда: цветное число на белом</div>
  <div class="x" style="gap:16px;font-weight:500">${[['w', '6 095'], ['h', '1 672'], ['p', '20 329'], ['d', '1 156']].map(([k, n]) => `<span style="color:${S[k][0]}">${n}</span>`).join('')}</div></div>`, 'light', 500);
const m12c = (fix) => frag(`<div class="srow" style="margin-top:12px"><div class="search">${M('search')}<span>Поиск аниме</span></div>${ib('download')}${ib('settings', 'margin-left:-8px')}</div>
  <div class="p x" style="gap:8px;padding-top:12px">${chip('Популярное', 0, M('popular', 18))}${chip('Расписание', 0, M('calendar', 18))}</div>
  ${list(li(ic('preference_playback'), 'Воспроизведение', 'Качество, следующая серия', chev) + li(ic('preference_data'), 'Данные', 'Скачанное и кэш', chev), 'margin-top:14px')}
  <div class="p"><div class="tiles"><span>${M('bookmarks', 22)}В список</span><span>${M('heart_outline', 22)}В избранное</span><span>${M('comment_outline', 22)}Отзывы · 5</span></div>
  <div class="x" style="gap:16px;padding-top:14px"><span class="g">Полоса прогресса</span><div class="prog" style="--w:48%;width:150px"></div></div></div>${nav(0)}`, `black ${fix ? 'fix' : ''}`, 500);

// 14. Блок франшизы в выдаче поиска
const sfield = (v) => `<div class="x" style="margin:0 4px 0 16px"><div class="field2">${M('search')}<span class="val">${v}<i></i></span>${M('close')}</div>${ib('tune', 'color:var(--dim)')}</div>`;
const m14 = scr(`${bar('Поиск')}${sfield('наруто')}
  <div class="list" style="margin-top:14px"><div class="li" style="min-height:112px;gap:12px;padding:12px 8px 12px 12px"><div class="fan"><img src="${N(2)}"><img src="${N(3)}"><img src="${N(1)}"></div><div class="g"><small>Франшиза</small><b style="font-weight:500">Наруто</b><small>27 релизов · 2002–2017</small></div>${chev}</div></div>
  <div class="p t2" style="padding-top:16px">Более 25 релизов</div>
  <div class="grid p" style="padding-top:10px">${[[N(1), 'Наруто', '220 эп.', '4.7'], [N(2), 'Наруто: Найти тёмно-красный клевер', '1 эп.', '4.3'], [N(3), 'Наруто: Спортивный фестиваль', '1 эп.', '4.3'], ['p5', 'Наруто: Ураганные хроники', '500 эп.', '4.8'], ['p6', 'Наруто x Нинку', '4 эп.', ''], ['p1', 'Боруто', '293 эп.', '3.9']].map((r) => po(r)).join('')}</div>`);

// 16. Вход по QR (десктоп)
function qr() {
  const n = 29; let seed = 20261219; const rnd = () => ((seed = (seed * 1103515245 + 12345) & 0x7fffffff) >> 16) & 1;
  const inF = (x, y) => (x < 8 && y < 8) || (x > n - 9 && y < 8) || (x < 8 && y > n - 9);
  let d = '';
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (!inF(x, y) && rnd()) d += `M${x} ${y}h1v1h-1z`;
  const f = (x, y) => `<path d="M${x} ${y}h7v7h-7z M${x + 1} ${y + 1}v5h5v-5z M${x + 2} ${y + 2}h3v3h-3z" fill-rule="evenodd"/>`;
  return `<svg width="256" height="256" viewBox="0 0 ${n} ${n}" fill="#111" shape-rendering="crispEdges"><path d="${d}"/>${f(0, 0)}${f(n - 7, 0)}${f(0, n - 7)}</svg>`;
}
const setNav = [['profile', 'Аккаунт', 'Вход в Anixart и пароль', 1], ['preference_playback', 'Воспроизведение', 'Качество, следующая серия и заставки'], ['preference_appearance', 'Интерфейс', 'Тема и то, с чего начинаются разделы'], ['keyboard_black_24dp', 'Клавиши', 'Что делает клавиатура в плеере'], ['preference_data', 'Данные', 'Скачанное и кэш на этом устройстве']];
const m16 = dframe(dshell('Настройки', false, `<div style="flex:1;min-height:0;display:grid;grid-template-columns:340px minmax(0,1fr);gap:16px">
  <div class="d-pane"><div style="font-size:22px;line-height:28px;padding:0 4px 16px">Настройки</div>
    ${list(setNav.slice(0, 1).map(([i, t, s2, on]) => li(M(i), t, s2, '', on ? 'cur' : '')).join(''))}
    ${list(setNav.slice(1).map(([i, t, s2]) => li(ic(i), t, s2)).join(''), 'margin-top:12px')}
    ${list(li(ic('info_outline'), 'О приложении', 'Версия и сервер'), 'margin-top:12px')}</div>
  <div class="d-pane" style="padding:24px 32px"><div style="font-size:22px;line-height:28px">Аккаунт</div><div class="t2" style="padding-top:2px">Списки, избранное и профиль — после входа.</div>
    <div class="x" style="gap:56px;align-items:flex-start;padding-top:28px">
      <div class="qr">${qr()}</div>
      <div style="width:440px"><div style="font-size:28px;line-height:36px;font-weight:500;padding-bottom:16px">Вход с телефона</div>
        <div class="step"><i>1</i>Наведите камеру телефона на QR-код</div>
        <div class="step"><i>2</i>Откройте ссылку — запустится Anixart</div>
        <div class="step"><i>3</i>Введите на телефоне этот код:</div>
        <div class="digits"><span>4</span><span>8</span><span>0</span><span>7</span></div>
        <div class="x t2" style="gap:10px;padding:20px 0 0 42px"><span class="spin"></span>Ждём телефон · код действует ещё 4:32</div>
        <div style="padding:8px 0 0 30px"><span class="txt">Новый QR-код</span></div></div>
    </div>
    <div style="height:1px;background:var(--line);margin:32px 0 20px"></div>
    <div class="x" style="gap:12px"><div class="g"><div style="font-size:16px;line-height:24px">Войти по паролю</div><div class="t2">Логин или почта и пароль от Anixart</div></div><span class="bn">Открыть форму</span></div>
  </div></div>`), { h: 760 });

// 17. «В коллекцию» с релиза
const tiles4 = `<div class="tiles" style="grid-template-columns:repeat(4,1fr);gap:6px"><span>${M('bookmarks', 22)}В список</span><span>${M('heart_outline', 22)}Избранное</span><span>${M('comment_outline', 22)}606</span><span>${M('collection_add', 22)}В коллекцию</span></div>`;
const relUnder17 = `<div class="scr">${relHero}${relStats}<div class="p" style="padding-top:20px"><div class="b filled">${M('play', 22)}Продолжить 3 серию</div>${tiles4}</div>${relRows('AniLiberty · осталось 12 мин')}</div>${nav(1)}`;
const pickRow = (img, t, s, on, off) => `<div class="li" style="min-height:60px;gap:12px;background:var(--s2);${off ? 'opacity:.5' : ''}"><img src="${img}" style="width:72px;height:40px;object-fit:cover;border-radius:8px"><div class="g"><b style="font-size:15px;line-height:20px;font-weight:500">${t}</b><small style="font-size:13px">${s}</small></div><span class="cb ${on ? 'on' : ''}">${on ? M('check', 16) : ''}</span></div>`;
const m17a = frame(relUnder17);
const m17b = sheet(relUnder17, `<div class="sht" style="padding-bottom:12px"><div class="x"><b class="g">В коллекцию</b>${ib('close', 'margin-right:-8px')}</div><span class="t2">${REL}</span></div>
  <div class="field2" style="height:44px;margin-bottom:12px">${M('search')}<span>Найти среди своих</span></div>
  <div class="list" style="margin:0">
    <div class="li" style="min-height:60px;gap:12px;background:var(--s2)"><span style="display:grid;place-items:center;width:72px;height:40px;border-radius:8px;border:1.5px dashed var(--line);color:var(--tx2)">${M('plus', 20)}</span><div class="g"><b style="font-size:15px;line-height:20px;font-weight:500">Новая коллекция</b><small style="font-size:13px">с этим релизом</small></div></div>
    ${pickRow('img/p1.jpg', 'Посмотреть зимой', '14 релизов', 1)}${pickRow('img/p2.jpg', 'Школа и романтика', '21 релиз', 0)}${pickRow('img/p4.jpg', 'С роботами', '8 релизов', 0)}${pickRow('v11/c1.jpg', 'Лучшее за всё время', 'Заполнена: 100 из 100', 0, 1)}</div>`);
const m17c = frag(`${list(li(ic('episodes'), 'Серии', '10 серий', chev) + li(ic('voice'), 'Озвучка', 'AniLiberty · осталось 12 мин', chev), 'margin-top:16px')}
  <div class="toast" style="bottom:104px"><span class="g">Добавлено в «Посмотреть зимой»</span><span>Отменить</span></div>${nav(1)}`, '', 300);

// ═══ страница ═══
const shot = (src, kind, cap = '') => `<div><img class="shot ${kind}" src="v11/${src}" alt="" loading="lazy">${cap ? `<div class="cap" style="max-width:${kind === 'desk' ? 720 : kind === 'ours' ? 317 : 334}px">${cap}</div>` : ''}</div>`;
const stub = (t, text) => `<div class="stub"><b>${t}</b>${text}<small>По разметке APK, без снимка.</small></div>`;
const drawn = (html, cap) => `<div>${html}<div class="cap" style="max-width:300px">${cap}</div></div>`;
const mk = (items) => `<div class="mocks">${items.map(([tag, html]) => `<div>${tag ? `<div class="ptag">${tag}</div>` : ''}${html}</div>`).join('')}</div>`;
const notes = (items, vol) => `<div class="notes"><ul>${items.map((t) => `<li>${t}</li>`).join('')}</ul>${vol ? `<div class="vol">Объём: <b>${vol}</b></div>` : ''}</div>`;
const have = (yes, no) => `<div class="have"><div><h5>В ядре уже есть</h5><ul>${yes.map((t) => `<li>${t}</li>`).join('')}</ul></div><div><h5>Чего нет — надо дописать</h5><ul>${no.map((t) => `<li>${t}</li>`).join('')}</ul></div></div>`;
const sub = (t) => `<div class="ptag" style="margin-top:28px;height:auto"><b>${t}</b></div>`;
const NW = 'Пунктиром обведено добавленное; всё остальное — нынешний экран.';

// st: ok — принято, fix — третья версия после замечания, no — отклонено.
const ROWS = [
  { st: 'ok', t: 'Франшиза шкалой с узлами', gain: 'Видно, где ты в истории: что было до, что дальше и сколько частей всего — без похода в отдельный список.',
    okNote: '<b>Принято в третьей версии.</b>',
    ours: drawn(o1, '<b>Нарисовано по коду</b> (<code>release_blocks.rs</code>, <code>Related</code>): у релиза из прогона франшизы нет, снимка блока нет. Текущая часть — на акцентной поверхности с меткой «Вы здесь», полный список — текстовой кнопкой под блоком.'),
    theirs: shot('01-theirs.png', 'theirs', 'Шкала слева, текущая часть — кольцо и «Вы здесь · 2002», три части и «Все 27 части».'),
    mock: mk([['Текущая часть — первая', m1], ['Текущая часть — в середине', m1b]]),
    notes: notes(['Цвета по ролям <code>DESIGN.md</code>: строки — <code>surface-container</code> (как у всех связанных плашек), линия 2 px — <code>outline-variant</code>, узел — точка 8 px цветом <code>outline</code>, текущий — точка <code>on-surface-variant</code> в приглушённом кольце, 16 px. Акцентной заливки и чисто белого нет.', 'Текущая строка: название весом 500, наша метка «Вы здесь», стрелки нет — как сейчас.', '<b>«Все 27 частей»</b> — строка группы высотой 52: текст весом 500 от левого края миниатюр, стрелка <code>on-surface</code>. Узла у неё нет: линия входит в строку и за половину её высоты сходит в ноль. Частей три и меньше — строки нет, линия кончается на последнем узле.', 'Приглушение: стрелки строк и вторичные подписи — <code>outline</code> (#8f8a94); подпись текущей части — <code>on-surface-variant</code>. У них так же: «Вы здесь · 2002» светлее, чем «Спешл · 2003», стрелки серые, и только у «Все 27 части» — белая.', 'Сверено с их кадром: линия тоньше узла и разорвана вокруг узлов (у нас 2 px и зазор 3), текущий узел — кольцо с точкой, вдвое крупнее обычного (16 против 8), от оси линии до миниатюры — 23 px (у них 20 dp).', 'Где: <code>ui/src/release_blocks.rs</code> (<code>Related</code>, строки <code>.related-list</code>), <code>app.css</code>. Данные те же, что сейчас.'], 'мало') },
  { st: 'ok', t: 'Подпись под главной кнопкой', gain: 'До нажатия понятно, что именно запустится: какая серия, в какой озвучке, новая ли она и сколько осталось.',
    ours: shot('02-ours.png', 'ours', 'Кнопка называет серию; озвучка и остаток — ниже, в плашке «Озвучка».'),
    theirs: shot('02-theirs.png', 'theirs', 'Под кнопкой: метка «Новая», «10 серия · G-Dub (Kodik)».'),
    mock: mk([['Вышла новая серия', m2a], ['Четыре случая подписи', m2b]]),
    notes: notes(['Строка <code>label-large</code> вторичным цветом по центру под кнопкой: метка «Новая» либо мини-полоса 40×4, серия, озвучка.', 'Плашка «Озвучка» больше не дублирует остаток — в ней озвучка и качество.', 'На десктопе это та же строка озвучки под кнопкой (<code>.release-voice</code>), к ней добавляются метка и мини-полоса.', 'Где: <code>ui/src/release.rs</code> (<code>.release-action</code>, <code>.release-voice</code>); признак «новая» считает ядро.'], 'мало') },
  { st: 'ok', wide: 1, t: 'Оценки и списки одной группой', gain: 'Оценка читается с одного взгляда, а три разрозненных блока («Оценки», «Оцените», «В списках у людей») становятся одной связанной группой.',
    okNote: '<b>Принято с правкой:</b> оценка с одним знаком после запятой, без уменьшенной сотой доли. Остальное — как в пятой версии: горизонталь второй версии, сжатая вертикаль.',
    ours: shot('03-ours.png', 'ours', '«4.29» одним кеглем, полосы 8 px; «Оцените» и «В списках у людей» — отдельными разделами.'),
    theirs: shot('03-theirs.png', 'theirs', '«4,6<small>6</small>» с уменьшенной сотой долей, полосы 6 dp, списки — второй плашкой той же группы.'),
    mock: mk([['', m3]]),
    mockCap: 'Без сотой доли число стало уже, и полосы гистограммы удлинились: 175 → <b data-m3="#g3f .bars i"></b> px. Высота не изменилась: плашка оценки <b data-m3h="#g3f > .li:nth-child(1)"></b> px, вся группа <b data-m3h="#g3f"></b> px — её задают число 56/60 с подписью и пять строк гистограммы.',
    notes: notes(['Три связанные плашки (20 / 4 / зазор 2): оценка с гистограммой, «Ваша оценка» со звёздами, «В списках у людей».', 'Число — 56 px, один знак после запятой (4.29 → «4,3»), запятая вместо точки. Полосы 6 px; цифры ряда и подписи — 12 и 13 px, меньше шкалы <code>DESIGN.md</code> ничего нет.', 'Звёзды «Ваша оценка» — пять целей 44×48, значок 26.', 'Итог справа от заголовка («33 823»); легенда — «точка, название, число» подряд, перенос по словам; «В избранном» — последним пунктом той же легенды.', 'Подсказка «Ваша оценка видна в профиле» из-под заголовка уходит — её место в подсказке после первой оценки (решить владельцу).', 'Где: <code>ui/src/release.rs</code> (блоки оценок и <code>.in-lists</code>), <code>app.css</code>; формат числа — правило в <code>ui</code> с тестом.'], 'мало–средне') },
  { st: 'fix', wide: 1, t: 'Тон обложки за шапкой релиза', gain: 'У каждого релиза свой фон за шапкой — страница перестаёт быть одинаковой у всех релизов и при этом не перекрашивается.',
    said: '4 вариант на ПК и размытая обложка на мобилке, но поработать над силой и формой градиента и там и там', v2: 'Приём зафиксирован — размытая обложка; на новой странице со стендом подбирается затемнение поверх неё для десктопа и показан blur на телефоне.',
    ours: shot('04-ours.png', 'desk', 'Панель нейтральная <code>#121212</code> у любого релиза.'),
    theirs: `<div class="pair">${shot('04-theirs.png', 'theirs', '«Наруто»: за шапкой — увеличенный размытый постер под затемнением (по бокам угадываются фигуры), к главной кнопке сходит на нет.')}${shot('04-theirs-blue.png', 'theirs', '«Твоё имя»: то же с синей обложкой. Плитки и кнопки остаются нейтральными.')}</div>`,
    mock: `<a class="tonelink" href="v11-tone2.html">Размытая обложка — стенд →</a><div class="cap" style="max-width:720px">Размытая обложка: на телефоне обложка как есть, низ размыт под надписями и затемнён к низу; на десктопе — в шапке, с затемнением вправо и вниз.</div>`,
    notes: notes(['Суть: размытая обложка в шапках обеих панелей на десктопе и blur на обложке вверху экрана на телефоне; плашки, строки серий, кнопки и текст остаются нейтральными.', 'Где: <code>crates/anix-proxy</code> (размытая миниатюра или цвет обложки), <code>ui/src/release.rs</code>, <code>app.css</code> (фон экрана с <code>data-width=\"panes\"</code>, поверхность панелей); запись в <code>DESIGN.md</code> («Релиз»: сейчас там «подложки нет»).'], 'средне') },
  { st: 'no', t: 'Широкий экран: постер растёт, описание в шапке' },
  { st: 'ok', wide: 1, t: 'Диалог «Скачать серии»', gain: 'Перед загрузкой видно, что скачается, в каком качестве и хватит ли места — случайное «Скачать все» больше не забивает диск.',
    okNote: '<b>Принято во второй версии.</b> При реализации — анимации появления и смены состояний и заготовки (скелетоны) на время размотки качеств и оценки размера.',
    ours: shot('06-ours.png', 'ours', '<b>Диалога нет</b>: «⋮ → Скачать все» сразу ставит все серии озвучки в очередь, в качестве из настроек плеера. На снимке — страница серий, откуда он будет открываться.'),
    theirs: shot('06-theirs.png', 'theirs', '«Серии: Все · 220», качество чипами, «≈ 23 GB · свободно 8.4 GB», кнопка «Скачать 220 видео».'),
    mock: `${sub('Телефон — шторка поверх страницы серий')}${mk(m6)}${sub('Десктоп — диалог 480 по центру окна, открывается из «⋮ → Скачать все» панели «Серии»')}${m6d}<div class="cap" style="max-width:1152px">Состояния те же, что на телефоне; кнопки — справа внизу, «Отмена» слева от главной. Ниже — тот же диалог, когда не хватает места.</div><div style="margin-top:12px">${m6dc}</div>`,
    notes: `${have(['Очередь загрузок: <code>anix-download::Queue::enqueue</code>, состояния «в очереди / качается / готово / ошибка», недокачанное продолжается с места обрыва (<code>Remuxer::resume</code>).', 'Ссылка разматывается в момент загрузки каждой серии (<code>src-tauri/src/downloads.rs</code>), поэтому <b>любое качество источника доступно и для пакета</b>. Ограничение оригинала «720p — только по одной серии» — свойство их загрузчика, у нас его нет, и строки про него в диалоге нет.', 'Правило «ближайшее ниже»: <code>Playable::at_most</code> — если у серии нет выбранного качества, берётся следующее вниз.', 'Отметки просмотра серий (для «Непросмотренные») и знание, что серия уже скачана или в очереди (для «качать нечего»).'], ['<b>Качество в запросе.</b> Сейчас его нет: <code>Request</code> без поля качества, берётся общая настройка плеера <code>preferred_quality</code> (по умолчанию 1080).', '<b>Список качеств до загрузки.</b> Какие качества есть, знает только размотка: kodik отдаёт 360 / 480 / 720, AniLibria — до 1080. Диалогу нужна размотка одной серии при открытии (кадр 5 — пока она идёт); не ответил источник — качаем по настройке плеера, без оценки.', '<b>Оценка размера.</b> Размер заранее неизвестен: у HLS известны длительность и число сегментов, но не вес. Честный путь — длительность × средний поток на качество (таблица), уточнять по уже скачанным сериям этого релиза. Поэтому везде «≈».', '<b>Свободное место.</b> В ядре нет вовсе — нужен платформенный вызов в <code>src-tauri</code> (на Android — <code>StatFs</code> для каталога загрузок).', '<b>Пакетная команда моста.</b> Сейчас фронт сам шлёт <code>enqueue_download</code> по одной серии в цикле.'])}${notes(['<b>При реализации</b> — анимации появления диалога и смены его состояний (качества появились, оценка пересчиталась, места не хватило) и заготовки-скелетоны на время размотки качеств и оценки размера: чипы качества и строка «≈ … ГБ» не должны выскакивать и двигать кнопку. Движение — по правилам <code>docs/archive/DESIGN-v1.md</code> («Движение», «Заготовки»).', 'Чипы «Непросмотренные · N» (по умолчанию) и «Все · N»: уже скачанные и стоящие в очереди в счёт не идут.', 'Качество по умолчанию — настройка плеера, но не выше лучшего у источника; строка под чипами говорит об этом прямо. Выбор запоминается для релиза.', 'Места не хватает — строка цветом ошибки, кнопка выключена, рядом подсказка-чип с качеством, которое поместится.', 'Где: <code>ui/src/release.rs</code> (<code>download_all</code>, меню серий), <code>ui/src/action_sheet.rs</code> и <code>Dialog</code>; ядро — см. правый столбец.'], 'средне: фронт — мало, ядро — четыре пункта справа')}` },
  { st: 'ok', wide: 1, t: 'Раздел «Загрузки»: место на диске и пауза', gain: 'Видно, сколько места осталось, а загрузку можно приостановить и продолжить — сейчас её можно только отменить.',
    okNote: '<b>Принят вариант А с правкой:</b> на телефоне блок шапки («сейчас», итоги, «мало места») стоит под полем поиска, а не над ним. Десктоп — как был в варианте А. Варианты Б и В убраны.',
    ours: shot('07-ours.png', 'ours', 'Сводка, поиск, «Недавние», «Повторить упавшие»; у серии — «Повторить» и «⋮». Паузы и свободного места нет.'),
    theirs: shot('07-theirs.png', 'theirs', '<b>Сам экран «Загрузки» не снят</b> (без скачанного он пуст). На снимке — их настройки загрузок с той же полосой занятого места.'),
    mock: `<table class="scn" style="margin-bottom:8px"><tr><th>Сведение</th><th>Кому и когда нужно</th><th>Место и вес</th></tr>
      <tr><td>Что качается, сколько в очереди, сколько осталось</td><td>Тому, кто только что поставил загрузку и ждёт — главный вопрос экрана</td><td>Первая строка, крупно. <b>Только при очереди</b>; без неё строки нет</td></tr>
      <tr><td>На паузе, не скачалось</td><td>Когда что-то требует действия</td><td>Та же первая строка; «не скачалось» — цветом ошибки</td></tr>
      <tr><td>Скорость</td><td>Любопытство, а не решение</td><td><b>Убрана из шапки</b> — она в строке качающейся серии</td></tr>
      <tr><td>Сколько серий и сколько занято</td><td>Когда чистят место — редко</td><td>Вторично и тихо, всегда</td></tr>
      <tr><td>Свободно</td><td>Важно только когда места мало</td><td>Тихо, в конце вторичной строки. <b>Акцентом — когда не хватает очереди</b>, вместе с тем, сколько нужно</td></tr></table>
      ${sub('Телефон: блок под полем поиска, четыре состояния')}${m7grid}
      ${sub('Десктоп, окно 1440: строка управления основной панели')}${m7dgrid}
      ${sub('Экран целиком')}${mk([['Телефон: идёт загрузка', m7]])}<div class="ptag" style="margin-top:20px;height:auto">Десктоп, окно 1440</div>${m7d}`,
    notes: notes(['<b>Порядок на телефоне:</b> заголовок экрана, поле поиска, блок шапки, ряд чипов, список. Без очереди блок — одна тихая строка под поиском. На десктопе блок стоит слева в строке управления, поиск и чипы — справа от него, как сейчас.', '<b>Правила блока.</b> Первая строка (16 px, вес 500): «Загружается N, в очереди N · ≈ T»; на паузе — «На паузе N серий»; есть сбои — в конце «· не скачалось N» цветом ошибки. Вторая строка (13 px, <code>outline</code>): «N серий · X ГБ · свободно Y ГБ». Мало места (свободного меньше, чем нужно очереди) — «свободно» уходит из второй строки в свою, третью, цветом ошибки со значком: «Свободно 0,6 ГБ — очереди нужно ещё ≈ 1,2 ГБ».', 'Чип «Приостановить все» / «Продолжить все» показывается только при очереди — как и первая строка.', '<b>Пауза серии</b> — кольцо с долей на месте нынешней кнопки «Отменить»: нажатие ставит на паузу, второе — продолжает. Отмена остаётся в «⋮ → Убрать», как сейчас.', '<b>«Приостановить все» / «Продолжить все»</b> — чип в том же ряду, что «Недавние» и «Повторить упавшие»; на десктопе — в той же строке управления перед «Открыть папку».', 'В подписи группы появляется «на паузе N» — тем же правилом, что «в очереди N».', 'Ядро: состояния «на паузе» у очереди нет (<code>Status</code>: Queued, Running, Done, Failed) — добавить; докачка с места уже есть. Свободного места в ядре нет — тот же вызов, что нужен диалогу из п. 6.', 'Где: <code>ui/src/downloads.rs</code> (<code>.downloads-head</code>, строка очереди), <code>crates/anix-download/src/queue.rs</code>, <code>src-tauri/src/downloads.rs</code>.'], 'средне (пауза в ядре) + мало (место)') },
  { st: 'ok', wide: 1, t: 'Строка серии: кольцо загрузки и подпись прогресса', gain: 'Состояние загрузки читается одним значком на месте кнопки «Скачать», а «осталось 12 мин» не спорит с ним за правый край.',
    okNote: '<b>Принято в третьей версии с правкой:</b> значок «скачана» — не зелёный, а белый (<code>on-surface</code>), как остальные значки строки. Зелёного в строке серии нет.',
    ours: shot('06-ours.png', 'ours', 'Подпись («осталось 1 мин», «просмотрена») — справа в строке; состояние загрузки — значком со словом («Скачана», «37 %»).'),
    theirs: shot('08-theirs.png', 'theirs', '«Просмотрено до 00:56» — второй строкой под названием, мелко и серым; справа значок загрузки и «⋮».'),
    mock: `${mk([['Телефон: страница серий', m8], ['Десктоп, панель «Серии» 400 — сейчас (по коду)', m8dOld], ['Десктоп, панель «Серии» 400 — станет', m8dNew]])}<div class="cap" style="max-width:900px">${NW} В строке 5 десктопа — мышь: «Скачать» видна только под ней, как сейчас.</div><div class="ptag" style="margin-top:18px;height:auto">Справка: что показывает кнопка-значок</div>${leg8}`,
    notes: notes(['<b>Подпись прогресса</b> — вторая строка под «N серия»: 12 px, цвет <code>outline</code> (приглушённее вторичного текста). Слова наши: «осталось 12 мин», «просмотрена». Высота строки не меняется (52 на телефоне, 48 в панели).', '<b>Телефон</b> — одна кнопка 44 справа, меню нет. Касание: скачать → кольцо с долей (касание — пауза) → кольцо «продолжить» → галочка «скачана»; сбой — значок ошибки, касание повторяет. Сейчас там тоже одна кнопка «Скачать» (меню у строки с кнопкой уже скрыто), но состояние рядом — значком со словом.', '<b>Десктоп</b> — как сейчас: в покое кнопки нет, под мышью — «Скачать»; у серии с загрузкой в покое виден один значок состояния вместо значка со словом («Скачана», «37 %» уходят в подсказку и для чтения с экрана).', 'Сверено с их кадром: подпись у них на размер меньше названия и заметно темнее его, прижата к названию без зазора; значок загрузки — на одной линии с серединой пары строк. Их «⋮» мы не берём.', 'Значок «скачана» — галочка в круге цветом <code>on-surface</code>; цвет успеха в строке серии не используется (сейчас «Скачана» у нас зелёная).', 'Полоса по низу строки (<code>.episode-progress</code>) остаётся как есть.', 'Где: <code>ui/src/release.rs</code> (строка серии: <code>.episode-local</code>, <code>.episode-download</code>), <code>app.css</code>, <code>DESIGN.md</code> («Серии»). Пауза из кольца — вместе с п. 7.'], 'мало') },
  { st: 'no', t: 'Карточка коллекции' },
  { st: 'no', t: 'Раздел коллекций полками' },
  { st: 'ok', wide: 1, t: 'Страница коллекции', gain: 'Страница коллекции устроена как страница релиза: те же части шапки в том же порядке, «Случайный релиз» — главное действие, точное число релизов.',
    okNote: '<b>Принято в третьей версии.</b> Тон за шапкой придёт из № 4: там приём ещё не выбран, на макете пока «средний» градиент третьей версии.',
    ours: `<div class="pair">${shot('11-ours.png', 'ours', 'Телефон: даты строкой под названием, три плитки «★ 19 940 / 351 / Случайный», «Более 25 релизов».')}${shot('11-ours-desk.png', 'desk', 'Десктоп: обложка 420 слева, справа название, даты, три плитки, описание, автор; ниже сетка в 7 колонок, одна панель.')}</div>`,
    theirs: shot('11-theirs.png', 'theirs', 'Строка фактов «100 релизов / обновлена / создана», «Случайный релиз» широкой кнопкой, три плитки.'),
    mock: `${mk([['Телефон', m11], ['Для сравнения — шапка релиза (макет из п. 2)', m2a]])}${sub('Десктоп, окно 1440: основная панель и «О коллекции» 400 — как «Серии» у релиза')}${m11d}<div class="cap" style="max-width:1152px">Тон за шапкой — временный («средний» градиент третьей версии): приём придёт из № 4, когда его выберут.</div>`,
    notes: notes(['<b>Обложка — как у релиза.</b> Телефон: <code>.release-hero</code> — картинка во всю ширину от верхнего края, затемнение сверху под кнопки и снизу под название, название 28/36 и строка «Коллекция · автор» поверх. Высота 300 вместо 344: обложка коллекции лежачая (16:9), и выше её пришлось бы резать по бокам. Десктоп: картинка в шапке панели, скругление 24, без рамки и тени — как постер релиза.', '<b>Тон из № 4</b> — та же переменная и то же правило, что у релиза; на макете «средняя» сила, итог — как решат в № 4.', '<b>Что переиспользуется из релиза:</b> заголовок <code>.release-title</code>; строка показателей <code>.release-stats</code> / <code>.release-stat</code> (ячейки «100 релизов · 11 617 ★ в избранном · обновлена»); главная кнопка <code>.release-action</code>; плитки <code>.release-tile</code> (они на странице коллекции уже есть — меняется состав); блок списков <code>.in-lists-bar</code> + <code>.legend</code> (и он уже общий); раскладка панелями <code>Width::Panes</code>; сетка <code>ReleaseGrid</code>.', '<b>Что уже есть у нас и не надо делать:</b> полоса «чем релизы заняты у вас» с легендой на странице коллекции уже рисуется (<code>.collection-stats</code>), но без заголовка и только по загруженным релизам — ей нужен заголовок «В ваших списках» и место, как у блока релиза.', 'Плитки: «В избранное», «Отзывы · N», «Поделиться». Третья — новая: «Случайный» ушёл в главную кнопку, а ряд из двух плиток разваливается; если не нужна — ряд из двух на всю ширину.', 'Десктоп: обложка в шапке 272×153 вместо 420 (иначе кнопка и три плитки не помещаются рядом); правая панель 400 «О коллекции» — описание, автор, дата создания, «В ваших списках»; сетка релизов в основной панели становится 5 колонок вместо 7. Уже 1280 — одна панель, как у релиза.', 'Точное число релизов — <code>release_count</code> уже приходит; «Более 25 релизов» остаётся запасным.', 'Где: <code>ui/src/collections.rs</code> (<code>.collection-head</code>, <code>.collection-stats</code>), <code>app.css</code>.'], 'средне') },
  { st: 'ok', t: 'Системное: рамка постеров, статусы в светлой теме, чёрная тема', wide: 1, gain: 'Три мелкие правки на весь интерфейс: постеры не сливаются с фоном, статусы читаются на белом, плашки на чёрном не выглядят серыми заплатками.',
    ours: `<div class="pair">${shot('12-ours-light.png', 'ours', 'Светлая тема: точки статусов тех же ярких цветов, что в тёмной.')}${shot('12-ours-black.png', 'ours', 'Чёрная тема: плашки тёмной темы на фоне <code>#000</code>.')}</div>`,
    theirs: `<div class="pair">${shot('12-theirs-light.png', 'theirs', 'Светлая: свои оттенки статусов, рамка у постеров.')}${shot('12-theirs-black.png', 'theirs', '«Глубокий чёрный»: плашка <code>#1c1c1c</code> вместо <code>#252525</code>.')}</div>`,
    mock: `<div class="mocks" style="gap:40px 32px">
      <div><div class="ptag" style="height:auto;margin-bottom:8px"><b>Рамка 1 px поверх постера</b> — до и после</div><div class="pair">${m12a(false)}${m12a(true)}</div></div>
      <div><div class="ptag" style="height:auto;margin-bottom:8px"><b>Статусы в светлой теме</b> — до и после</div><div class="pair">${m12b(OLD, false)}${m12b(NEW, true)}</div></div>
      <div><div class="ptag" style="height:auto;margin-bottom:8px"><b>Плашки в чёрной теме</b> — до и после</div><div class="pair">${m12c(false)}${m12c(true)}</div></div></div>`,
    notes: notes(['<b>Рамка</b>: <code>box-shadow: inset 0 0 0 1px</code> цветом <code>on-surface</code> с альфой 7–9 % у медиа карточки, баннера, обложки коллекции; раскладку не двигает. Где: <code>app.css</code>. Объём — мало.', '<b>Статусы</b>: на каждый статус три токена на тему — цвет точки и значка, заливка плитки «в списке» (цвет статуса 20–34 %), подпись на ней. В светлой теме — тёмные оттенки (ориентир оригинала: <code>#2e7d32</code>, <code>#8e3b9a</code>, <code>#4255c0</code>, <code>#9a6f00</code>, <code>#c62828</code>), проверить по APCA. Где: <code>DESIGN.md</code> («Colors»), <code>app.css</code>, <code>ui/src/css_tokens.rs</code>. Объём — средне.', '<b>Чёрная тема</b>: ступени <code>surface-container</code>…<code>-highest</code> на ступень темнее (на макете <code>#121212</code>, <code>#1b1b1b</code>, <code>#262626</code>), перемерить разделитель и <code>dim</code>. Где: <code>app.css</code> (<code>:root[data-theme="amoled"]</code>). Объём — мало.'], 'мало + средне + мало') },
  { st: 'no', t: 'Корень настроек: сводка под разделом' },
  { st: 'ok', t: 'Поиск: блок франшизы в выдаче', gain: 'Франшиза занимает одну строку вместо целой полки: выдача по запросу начинается на том же экране.',
    ours: shot('14-ours.png', 'ours', 'Франшиза — полка постеров на треть экрана, выдача начинается ниже середины.'),
    theirs: shot('14-theirs.png', 'theirs', 'Веер из трёх постеров, «Наруто», «27 релизов во франшизе», кнопка «Перейти».'),
    mock: mk([['', m14]]),
    notes: notes(['Одна плашка-строка: веер из трёх постеров (средний крупнее), «Франшиза», название, число релизов и годы; нажатие открывает список частей по порядку выхода.', 'На десктопе — та же плашка первой в выдаче, не шире 560.', 'Где: <code>ui/src/search.rs</code> (блок франшизы над выдачей), <code>app.css</code>.'], 'мало') },
  { st: 'ok', wide: 1, t: 'Комментарии: момент выхода и линия ветки', gain: 'Понятно, что автор успел посмотреть, когда писал, и какие ответы к какому комментарию относятся.',
    okNote: '<b>Принято в третьей версии с правкой:</b> линия ветки приглушена до их уровня — <code>surface-container-highest</code> (#363636), 1,5 px.',
    ours: shot('15-ours.png', 'ours', 'Под именем — «на 16 серии»; ответы — текстовой кнопкой «Показать N ответов» без связи с комментарием.'),
    theirs: `<div class="pair">${shot('15-theirs-branch.png', 'theirs', 'Под текстом серым «На момент выхода 9 серии» и «На момент анонса»; от аватара вниз идёт тонкая линия и загибается к «Показать 2 ответов ›».')}${shot('15-theirs-replies.png', 'theirs', 'Ответы у них — отдельный экран: ответ с отступом и аватаром поменьше, линии на нём уже нет.')}</div>`,
    mock: `${sub('Свёрнутая ветка')}${mk([['Сейчас', m15.foldOld], ['Станет', m15.foldNew]])}${sub('Раскрытая ветка')}${mk([['Сейчас (по коду: <code>.comment-replies</code>, снимка нет)', m15.openOld], ['Станет', m15.openNew]])}`,
    notes: notes(['<b>Добавляется два изменения.</b> Первое — слова: «на 16 серии» читается двояко (комментарий к 16-й серии или написан, когда вышло 16), «На момент выхода 16 серии» — однозначно. Место строки прежнее, под именем.', 'Второе — линия ветки 1,5 px цветом <code>surface-container-highest</code> (#363636). Снято пипеткой с их кадра: линия #353535 на фоне #121212, толщина 3 px при 2,625 px на dp, то есть чуть больше 1 dp. <code>outline-variant</code> (#49454e) из третьей версии был заметно светлее: от аватара вниз и загибом к «Показать 2 ответа»; у раскрытой ветки — к аватару каждого ответа. В отличие от них, ответы у нас раскрываются на месте, поэтому линия продолжается до последнего ответа.', 'Размеры ответов не меняются: на телефоне у нас уже отступ 44 и аватар 32 (<code>app.css</code>, <code>pointer: coarse</code>), от 720 — аватар 40. Вертикальной черты слева от ответов в приложении сейчас нет (снята в <code>.comments-block</code>), поэтому ветка ничем не связана с комментарием.', 'Сверено с их кадром: линия начинается под аватаром с зазором, по его оси; тоньше и темнее текста; загиб скруглён, горизонтальный хвост не доходит до текста; «Показать N ответов» — жирно, со стрелкой сразу за словом. Это перенесено. Их место подписи (под текстом) не берём — у нас она под именем.', 'Где: <code>ui/src/release_blocks.rs</code> (<code>.comment-at</code>, <code>.comment-replies</code>), <code>ui/src/comments.rs</code>, <code>app.css</code>.'], 'мало') },
  { st: 'ok', t: 'Вход по QR с телефона', wide: 1, gain: 'Войти на десктопе без пароля: навёл камеру телефона, где уже выполнен вход, и ввёл четыре цифры.', okNote: '<b>Принято с уточнением:</b> только на немобильных платформах. Вход по QR — способ входа для macOS и Windows; на Android его нет: там остаётся вход по паролю, а телефон в этой схеме — устройство, которым подтверждают вход.',
    ours: shot('16-ours.png', 'desk', '«Настройки → Аккаунт»: только вход по логину и паролю.'),
    theirs: stub('Экран «Вход с телефона»', 'Белая карточка с QR 256×256 (скругление 20); три шага с номером в круге 28; четыре цифры в ячейках 56×68; строка состояния; «Новый QR-код». От 720 dp — QR слева, шаги справа, зазор 56. На телефоне оригинала кнопки входа по QR нет — экран не достижим без второго устройства.'),
    mock: m16,
    mockCap: 'Окно 1440, только десктоп. QR — первым способом входа, пароль — ниже, второй строкой. В узком окне десктопа (уже 720) — столбиком; в сборке под Android этого блока нет.',
    notes: notes(['Состояния строки под кодом: загрузка, «Ссылка открыта на телефоне — введите на нём код», код устарел, вход отклонён, много попыток.', 'Цифры — <code>tnum</code>, ячейки на <code>surface-container-high</code>; карточка QR всегда белая, в любой теме.', 'Показывать ли блок, решает ядро по платформе, а не фронт: на Android блок не рисуется.', 'Где: <code>ui/src/account.rs</code>, <code>ui/src/settings.rs</code>, ядро (запрос кода и опрос состояния), <code>crates/anix-api</code>.'], 'много (в основном протокол)') },
  { st: 'ok', t: '«В коллекцию» с релиза', wide: 1, gain: 'Положить релиз в свою коллекцию — или сразу в несколько — в два нажатия, не уходя со страницы; ошибку снимает «Отменить».',
    ours: shot('17-ours.png', 'ours', 'Строка «В коллекциях · 125» с кнопкой «Добавить» — внизу страницы, под кадрами; выбор — обычным меню.'),
    theirs: shot('17-theirs.png', 'theirs', '<b>Сама шторка выбора не снята</b> (нужен вход). На снимке — «Коллекции с релизом» с пилюлей «＋ В свою»; плитка «В коллекцию» стоит в ряду действий релиза.'),
    mock: mk([['Четвёртая плитка в ряду действий', m17a], ['Шторка выбора', m17b], ['После — тост с отменой', m17c]]),
    notes: notes(['Плитка «В коллекцию» — четвёртой; чтобы четыре плитки помещались на 360, подписи короче: «Избранное», у отзывов одно число. Это отступление от нынешнего правила трёх плиток — решить владельцу.', 'Шторка (на десктопе — меню у плитки, 360×до 480): поле «Найти среди своих» (когда своих больше, чем помещается), строка «Новая коллекция — с этим релизом», строки с миниатюрой 72×40 и флажком; заполненная коллекция приглушена.', 'Тост «Добавлено в «…»» с «Отменить» — наш готовый.', 'Где: <code>ui/src/release.rs</code> (ряд плиток), <code>ui/src/release_blocks.rs</code> («В коллекциях»), <code>ui/src/action_sheet.rs</code>.'], 'средне') },
];

const ST = { ok: 'принято', fix: 'на доработке', no: 'отклонено' };
const badge = (r) => `<span class="st ${r.st}">${r.st === 'fix' ? 'на отдельной странице' : ST[r.st]}</span>`;
const head = (r, n) => `<h2><i>${n}</i><span>${r.t}</span>${badge(r)}</h2><p class="gain">${r.gain}</p>${r.v2 ? `<p class="chg"><b>Замечание:</b> <q>${r.said}</q><br><b>Что изменено:</b> ${r.v2}</p>` : ''}${r.okNote ? `<p class="chg okn">${r.okNote}</p>` : ''}`;
const colO = (r) => `<div class="col"><div class="lab">У нас сейчас</div>${r.ours}</div>`;
const colT = (r) => `<div class="col"><div class="lab">У них, v11</div>${r.theirs}</div>`;
const nums = (st) => ROWS.map((r, i) => (r.st === st ? i + 1 : 0)).filter(Boolean);
document.querySelector('#sum').innerHTML = [['ok', 'Принято', 'берём как нарисовано'], ['fix', 'На доработке', 'приём выбран, сила и форма — на отдельной странице'], ['no', 'Отклонено', 'строка свёрнута, номер сохранён']]
  .map(([st, t, d]) => `<div><span class="st ${st}">${t}</span><b>${nums(st).length}</b><span>№ ${nums(st).join(', ')} — ${d}</span></div>`).join('');
document.querySelector('#toc').innerHTML = ROWS.map((r, i) => `<a href="#p${i + 1}" class="${r.st}"><b>${i + 1}</b><i></i>${r.t}</a>`).join('');
// `?only=7` оставляет одну строку — так страницу удобно снимать по частям.
const only = Number(new URLSearchParams(location.search).get('only'));
if (only) document.body.classList.add('solo');
document.querySelector('#out').innerHTML = ROWS.map((r, i) => {
  const n = i + 1;
  if (only && only !== n) return '';
  if (r.st === 'no') return `<section class="row rej" id="p${n}"><h2><i>${n}</i><span>${r.t}</span>${badge(r)}</h2><p class="gain">Отклонено владельцем 19 декабря 2026. Макет и снимки убраны, номер строки сохранён.</p></section>`;
  if (r.wide) return `<section class="row" id="p${n}">${head(r, n)}<div class="cmp">${colO(r)}${colT(r)}</div>
    <div class="wide"><div class="lab m">Макет</div>${r.mock}${r.mockCap ? `<div class="cap" style="max-width:1152px">${r.mockCap}</div>` : ''}${r.notes}</div></section>`;
  return `<section class="row" id="p${n}">${head(r, n)}<div class="cmp">${colO(r)}${colT(r)}<div class="col"><div class="lab m">Макет</div>${r.mock}</div>${r.notes}</div></section>`;
}).join('');
// Замеры для выносок строки 3: длины и высоты берутся из раскладки, а не пишутся руками.
document.querySelectorAll('[data-m3]').forEach((el) => { el.textContent = Math.round(document.querySelector(el.dataset.m3)?.getBoundingClientRect().width / K) || '—'; });
document.querySelectorAll('[data-m3h]').forEach((el) => { el.textContent = Math.round(document.querySelector(el.dataset.m3h)?.getBoundingClientRect().height / K) || '—'; });
document.documentElement.dataset.ready = '1';
// Страница собирается после загрузки, поэтому к якорю из адреса прокручиваем сами.
if (location.hash) document.querySelector(location.hash)?.scrollIntoView();
