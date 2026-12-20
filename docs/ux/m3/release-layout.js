// Страница релиза: перекомпоновка — стенд. Одна разметка релиза в окнах
// настоящей ширины; раскладку выбирают запросы к контейнеру (release-layout.css).
import { M, LISTS, GENRES, DESC_LONG, EPS, bars, lbar } from './ds-common.js';

const TITLES = [
  { t: 'Ледяная стена 2', o: 'Koori no Jouheki 2nd Season', p: 'img/poster2c.jpg', n: 'Короткое название' },
  { t: 'О моём перерождении в меч 2', o: 'Tensei shitara Ken deshita 2', p: 'img/p3.jpg', n: 'Длинное название' },
];
const VARS = [
  { k: 'L0', n: 'Сейчас', d: 'Так страница собрана сейчас. Подпись под кнопкой, плитки и строки «Серии / Озвучка» живут каждая по своим правилам: плитки уходят то вбок от кнопки, то под неё, строки — своей ширины, а подпись на 1280 пропадает и превращается в строку озвучки. От 1280 основной панели достаётся меньше места, чем при 1100 в одну панель (744 против 980), и шапка перестраивается назад. Под постером на 720–1279 пустая колонка.' },
  { k: 'LA', n: 'Карточка действий', d: 'Всё, что делают с релизом, — один блок постоянного устройства шириной 344: главная кнопка с подписью внутри, четыре плитки в ряд, под ними строки «Серии» и «Озвучка» (их нет, когда справа панель «Серии»). Меняется только место блока: третья колонка шапки, когда панель шире 940, иначе — под показателями. Ничего внутри блока не переносится.' },
  { k: 'LB', n: 'Ряд действий во всю ширину', d: 'Рядом с постером — сведения и начало описания: колонка у постера занята по его высоте, пустоты под ним нет. Под шапкой — одна строка действий во всю ширину панели: главная кнопка с подписью внутри, плитки, справа «Серии» и «Озвучка». На узкой панели строка переносится целыми группами, края у всех рядов общие.' },
  { k: 'LC', n: 'Боковая колонка', d: 'Постер и всё, что с ним делают, — одна колонка слева: постер, главная кнопка во всю ширину колонки, подпись, плитки 2×2, «Серии» и «Озвучка». Справа — о чём релиз: название, показатели, описание, оценки. Устройство колонки одно на всех ширинах, меняется только её ширина (200–240).' },
  { k: 'LD', n: 'Серии кнопкой', d: 'Строк «Серии / Озвучка» нет: рядом с «Продолжить» — тональная «Серии», она открывает страницу серий с выбором озвучки. Без пустот и без разнобоя: показатели, кнопки и плитки — во всю ширину колонки у обложки, с одним правым краем; описание ниже — до края панели. Три состояния шапки по ширине панели: узко — показатели и плитки под обложкой; средне — обложка 240, плитки 2×2; широко — обложка 200, всё рядом с ней. Обложка тянется по высоте колонки. Панель «Серии» — справа, с 1360.' },
];
const WIDTHS = [720, 900, 1100, 1280, 1360, 1920];

const ib = (i, st = '') => `<span class="ib" style="${st}">${M(i)}</span>`;
const rail = () => {
  const items = [['Обзор', 'ic_home'], ['Каталог', 'ic_discover_filled', 1], ['Расписание', 'ic_calendar'], ['Коллекции', 'ic_collection'], ['Списки', 'ic_bookmarks'], ['Загрузки', 'ic_download'], ['Профиль', 'ic_profile']];
  return `<div class="rail">${items.map(([t, i, on]) => `<div class="${on ? 'on' : ''}"><i>${M(i)}</i>${t}</div>`).join('')}<span class="g"></span><div><i>${M('ic_settings')}</i>Настройки</div></div>`;
};
const top = `<div class="top">${ib('ic_arrow_back_black_24', 'color:var(--tx)')}<div class="srch">${M('ic_search')}Поиск аниме</div><span class="g"></span><span class="in">Войти</span></div>`;
const title = (T) => `<div class="ttl"><h3>${T.t}</h3>${ib('ic_info_outline')}${ib('ic_more', 'margin-right:-12px')}</div>
  <div class="meta"><span class="badge">16+</span>${T.o} · Сериал · 2026</div>`;
const stats = `<div class="stats"><div><b>4,8 ★</b><small>1 173 голоса</small></div><div><b>9 из 13</b><small>по 23 мин</small></div><div><b>Четверг</b><small>новые серии</small></div><div><b>Studio KAI</b><small>студия</small></div></div>`;
const tile = (i, t, cls = '') => `<span class="tile ${cls}">${M(i, 22)}${t}</span>`;
const tiles = (cls = '') => `<div class="tiles">${tile('ic_bookmarks', 'В список', cls)}${tile('ic_heart_outline', 'Избранное', cls)}${tile('ic_comment_outline', '606', cls)}${tile('ic_collection_add', 'В коллекцию', cls)}</div>`;
const VOICE = 'AniLiberty';
const play1 = `<div class="play">${M('ic_player_play', 22)}Продолжить 3 серию</div>`;
const play2 = `<div class="play dbl">${M('ic_player_play', 26)}<span class="lb">Продолжить 3 серию<small><span class="mp" style="--w:48%"></span>осталось 12 мин · ${VOICE}</small></span></div>`;
const cap = `<div class="cap"><span class="mp" style="--w:48%"></span>осталось 12 мин · ${VOICE}</div>`;
const rows = (cls = '') => `<div class="rows ${cls}"><div class="row">${M('ic_episodes')}<span class="g1"><b>Серии</b><small>9 из 13</small></span>${M('ic_chevron_end')}</div><div class="row">${M('ic_voice')}<span class="g1"><b>Озвучка</b><small>${VOICE} · 1080p</small></span>${M('ic_chevron_end')}</div></div>`;
const voiceline = `<div class="voiceline pane-only">${M('ic_voice', 18)}<span class="mp" style="--w:48%"></span>${VOICE} · осталось 12 мин${M('ic_chevron_end', 16)}</div>`;
const about = (h = true) => `${h ? `<div class="sech"><h4>Об аниме</h4>${ib('ic_chevron_end', 'margin-right:-12px')}</div><div class="desc">${DESC_LONG}</div><div class="more">Подробнее</div>` : ''}
  <div class="chips">${GENRES.map((g) => `<span class="chip">${g}</span>`).join('')}</div>
  <div class="two"><div><div class="sech"><h4>Оценки</h4></div><div class="x" style="gap:24px"><div style="text-align:center"><div style="font-size:57px;line-height:64px">4,8</div><div style="font-size:12px;color:var(--t2)">1 173 голоса</div></div>${bars}</div></div>
  <div><div class="sech"><h4>В списках у людей</h4></div>${lbar}<div class="leg">${LISTS.map(([c, t, n]) => `<div><span style="background:${c}"></span>${t} <b style="font-weight:500">${n}</b></div>`).join('')}</div></div></div>`;
const epsPane = `<div class="eps"><div class="ep-h"><h4>Серии</h4>${ib('ic_more', 'margin-right:-12px')}</div>
  <div class="ep-v">${M('ic_voice')}<span class="g1">Озвучка</span><small>${VOICE}, 9 эп.</small>${M('ic_chevron_end', 20)}</div>
  ${EPS.map(([n, st]) => `<div class="ep ${n === 3 ? 'on' : ''}">${n} серия${st ? `<small>${st}</small>` : ''}</div>`).join('')}</div>`;

const BODY = {
  L0: (T) => `<div class="L0"><div class="hero"><div class="poster"></div><div class="info">${title(T)}${stats}
    <div class="act"><div class="pw">${play1}<div class="no-pane-only">${cap}</div></div>${tiles()}</div>${voiceline}<div class="no-pane-only">${rows()}</div></div></div>${about()}</div>`,
  LD: (T) => `<div class="LD"><div class="hero"><div class="poster"></div><div class="head">${title(T)}</div>${stats}
    <div class="act"><div class="pr">${play1}<div class="epb no-pane-only">${M('ic_episodes', 22)}<span>Серии</span></div></div>${cap}</div>${tiles()}</div>${about()}</div>`,
  LA: (T) => `<div class="LA"><div class="hero"><div class="poster"></div><div class="info">${title(T)}${stats}</div>
    <div class="card">${play2}${tiles()}<div class="no-pane-only">${rows()}</div></div></div>${about()}</div>`,
  LB: (T) => `<div class="LB"><div class="hero"><div class="poster"></div><div class="info">${title(T)}${stats}<div class="desc">${DESC_LONG}</div><div class="more">Подробнее</div></div></div>
    <div class="bar">${play2}${tiles('h64')}<div class="nav no-pane-only"><div class="navc">${M('ic_episodes')}<span class="g1"><b>Серии</b><small>9 из 13</small></span>${M('ic_chevron_end', 20)}</div><div class="navc">${M('ic_voice')}<span class="g1"><b>Озвучка</b><small>${VOICE} · 1080p</small></span>${M('ic_chevron_end', 20)}</div></div></div>${about(false)}</div>`,
  LC: (T) => `<div class="LC"><div class="side"><div class="poster"></div><div class="play">${M('ic_player_play', 22)}Продолжить</div><div class="cap"><span class="mp" style="--w:48%"></span>3 серия · осталось 12 мин</div>${tiles()}<div class="no-pane-only">${rows()}</div></div>
    <div class="main">${title(T)}${stats}${about()}</div></div>`,
};
const win = (k, T, w) => `<div class="win" style="width:${w}px;--cover:url(${T.p})">${rail()}${top}<div class="panes${k === 'LD' ? ' late' : ''}"><div class="pane"><span class="bd"><i></i></span>${BODY[k](T)}</div>${epsPane}</div></div>`;
const scaled = (html, w, s) => `<div class="scale" style="width:${Math.round(w * s)}px;height:${Math.round(900 * s)}px"><div style="transform:scale(${s});transform-origin:0 0">${html}</div></div>`;

// ── стенд ──
const q = new URLSearchParams(location.search);
let vi = Math.min(VARS.length - 1, Math.max(0, (Number(q.get('v')) || 1) - 1));
let ti = q.get('t') === '2' ? 1 : 0;
let w = Math.min(2000, Math.max(720, Number(q.get('w')) || 1100));
let held = false;
const $ = (id) => document.getElementById(id);
const seg = (items, on, kind) => items.map((t, k) => `<button type="button" class="${k === on ? 'on' : ''}" data-${kind}="${k}">${t}</button>`).join('');
function draw() {
  const V = held ? VARS[0] : VARS[vi];
  const box = $('stand');
  const s = Math.min(1, (box.clientWidth - 2) / w);
  box.innerHTML = scaled(win(V.k, TITLES[ti], w), w, s);
  $('sw-v').innerHTML = seg(VARS.map((v, k) => `<b>${k === 0 ? '0' : 'АБВГ'[k - 1]}</b>${v.n}`), vi, 'v');
  $('sw-t').innerHTML = seg(TITLES.map((t) => t.n), ti, 't');
  $('sw-w').innerHTML = `<input type="range" min="720" max="2000" step="10" value="${w}" id="rng"><output>${w} × 900${w >= (V.k === 'LD' ? 1360 : 1280) ? ' · две панели' : ' · одна панель'}</output>${WIDTHS.map((x) => `<button type="button" data-w="${x}" class="${x === w ? 'on' : ''}">${x}</button>`).join('')}`;
  $('what').innerHTML = `<b>${held ? 'Сейчас (удерживается пробел).' : `${V.n}.`}</b> ${V.d}`;
  history.replaceState(null, '', `?${new URLSearchParams({ v: vi + 1, t: ti + 1, w })}${location.hash}`);
}
document.addEventListener('click', (e) => {
  const b = e.target.closest('[data-v],[data-t],[data-w]');
  if (!b) return;
  if (b.dataset.v !== undefined) vi = Number(b.dataset.v);
  else if (b.dataset.t !== undefined) ti = Number(b.dataset.t);
  else w = Number(b.dataset.w);
  draw();
});
document.addEventListener('input', (e) => { if (e.target.id === 'rng') { w = Number(e.target.value); const keep = document.activeElement === e.target; draw(); if (keep) $('rng').focus(); } });
document.addEventListener('keydown', (e) => {
  if (e.target.id === 'rng' && (e.code === 'ArrowLeft' || e.code === 'ArrowRight')) return;
  if (e.code === 'ArrowRight') vi = (vi + 1) % VARS.length;
  else if (e.code === 'ArrowLeft') vi = (vi + VARS.length - 1) % VARS.length;
  else if (e.code === 'ArrowDown' || e.code === 'ArrowUp') ti = 1 - ti;
  else if (e.code === 'Space') { e.preventDefault(); if (!held) { held = true; draw(); } return; } else return;
  e.preventDefault(); draw();
});
document.addEventListener('keyup', (e) => { if (e.code === 'Space') { held = false; draw(); } });
addEventListener('resize', draw);

// ── все окна сразу ──
const GS = 0.165;
$('grid').innerHTML = `<div class="grid"><span></span>${WIDTHS.map((x) => `<span class="th">${x}<small>${x >= 1280 ? 'две панели' : 'одна панель'}</small></span>`).join('')}
  ${VARS.map((V, k) => `<span class="tn">${k === 0 ? '' : `${'АБВГ'[k - 1]}. `}${V.n}</span>${WIDTHS.map((x) => `<a href="?v=${k + 1}&t=${ti + 1}&w=${x}#top">${scaled(win(V.k, TITLES[ti], x), x, GS)}</a>`).join('')}`).join('')}</div>`;
draw();
