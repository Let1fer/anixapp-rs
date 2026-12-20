// Страница релиза с нуля — стенд. Одна разметка; раскладку целиком считает
// CSS (release-layout2.css): окно настоящей ширины, ползунок перестраивает
// её так же, как приложение при смене размера окна.
import { M, LISTS, GENRES, DESC_LONG, EPS, bars, lbar } from './ds-common.js';

const TITLES = [
  { t: 'Ледяная стена 2', o: 'Koori no Jouheki 2nd Season', p: 'img/poster2c.jpg', n: 'Короткое название' },
  { t: 'О моём перерождении в меч 2', o: 'Tensei shitara Ken deshita 2', p: 'img/p3.jpg', n: 'Длинное название' },
];
const WIDTHS = [720, 900, 1100, 1280, 1440, 1920];
const VOICE = 'AniLiberty';

const ib = (i) => `<span class="ib">${M(i)}</span>`;
const rail = () => {
  const items = [['Обзор', 'ic_home'], ['Каталог', 'ic_discover_filled', 1], ['Расписание', 'ic_calendar'], ['Коллекции', 'ic_collection'], ['Списки', 'ic_bookmarks'], ['Загрузки', 'ic_download'], ['Профиль', 'ic_profile']];
  return `<div class="rail">${items.map(([t, i, on]) => `<div class="${on ? 'on' : ''}"><i>${M(i)}</i>${t}</div>`).join('')}<span class="g"></span><div><i>${M('ic_settings')}</i>Настройки</div></div>`;
};
const top = `<div class="top"><span class="ib" style="color:var(--tx)">${M('ic_arrow_back_black_24')}</span><div class="srch">${M('ic_search')}Поиск аниме</div><span class="g"></span><span class="in">Войти</span></div>`;
const tile = (i, t) => `<span class="tile">${M(i, 22)}${t}</span>`;

const DESC = `${DESC_LONG} Школьный фестиваль, первая поездка вчетвером и разговор, который Коюки откладывала с первого сезона, — сезон не торопится и даёт каждому из героев свою арку. Студия сохранила режиссёра и композитора первой части.`;
const main = (T) => `<div class="main"><span class="bd"><i></i></span><div class="rel">
  <div class="poster"></div>
  <div class="head"><div class="ttl"><h3 title="${T.t}">${T.t}</h3>${ib('ic_info_outline')}${ib('ic_more')}</div>
    <div class="meta"><span class="badge">16+</span>${T.o} · Сериал · 2026</div></div>
  <div class="facts"><div class="stats"><div><b>4,8 ★</b><small>1 173 голоса</small></div><div><b>9 из 13</b><small>серий по 23 мин</small></div><div><b>Четверг</b><small>новые серии</small></div><div><b>Studio KAI</b><small>студия</small></div></div></div>
  <div class="act"><div class="act-row">
    <div class="go"><div class="go-btns"><div class="play">${M('ic_player_play', 22)}Продолжить 3 серию</div></div>
      <div class="cap"><span class="mp" style="--w:48%"></span>осталось 12 мин · ${VOICE}</div></div>
    <div class="tiles"><div class="tiles-g">${tile('ic_bookmarks', 'В список')}${tile('ic_heart_outline', 'Избранное')}${tile('ic_comment_outline', '606')}${tile('ic_collection_add', 'В коллекцию')}</div></div>
  </div></div>
  <div class="eps-sec"><div class="sech"><h4>Серии</h4>${ib('ic_more')}</div>
    <div class="ep-v">${M('ic_voice')}<span class="g1">Озвучка</span><small>${VOICE}, 9 эп.</small>${M('ic_chevron_end', 20)}</div>
    <div class="ep-grid">${EPS.map(([n, st]) => `<div class="ep ${n === 3 ? 'on' : ''}">${n} серия${st ? `<small>${st}</small>` : ''}</div>`).join('')}</div>
    <span class="ep-all">Показать все серии (13)</span></div>
  <div class="about"><div class="sech"><h4>Об аниме</h4>${ib('ic_chevron_end')}</div><p class="desc">${DESC}</p><button type="button" class="more" data-more>Подробнее</button>
    <div class="chips">${GENRES.map((g) => `<span class="chip">${g}</span>`).join('')}</div></div>
  <div class="rate"><div class="sech"><h4>Оценки</h4></div><div class="rate-in"><div class="big"><div>4,8</div><div>1 173 голоса</div></div>${bars}</div></div>
  <div class="lists"><div class="sech"><h4>В списках у людей</h4></div>${lbar}<div class="leg">${LISTS.map(([c, t, n]) => `<div><span style="background:${c}"></span>${t} <b style="font-weight:500">${n}</b></div>`).join('')}</div></div>
</div></div>`;
const eps = `<div class="eps"><div class="ep-h"><h4>Серии</h4>${ib('ic_more')}</div>
  <div class="ep-v">${M('ic_voice')}<span class="g1">Озвучка</span><small>${VOICE}, 9 эп.</small>${M('ic_chevron_end', 20)}</div>
  ${EPS.map(([n, st]) => `<div class="ep ${n === 3 ? 'on' : ''}">${n} серия${st ? `<small>${st}</small>` : ''}</div>`).join('')}</div>`;
const win = (T, w) => `<div class="win" style="inline-size:${w}px;--cover:url(${T.p})">${rail()}${top}<div class="page">${main(T)}</div></div>`;
const scaled = (html, w, s) => `<div class="scale" style="inline-size:${Math.round(w * s)}px;block-size:${Math.round(900 * s)}px"><div style="transform:scale(${s});transform-origin:0 0">${html}</div></div>`;

const q = new URLSearchParams(location.search);
let ti = q.get('t') === '2' ? 1 : 0;
let w = Math.min(2000, Math.max(720, Number(q.get('w')) || 1100));
const $ = (id) => document.getElementById(id);
const seg = (items, on, kind) => items.map((t, k) => `<button type="button" class="${k === on ? 'on' : ''}" data-${kind}="${k}">${t}</button>`).join('');
// Ширина основной панели — чтобы на стенде было видно, что она не убывает.
const mainWidth = (x) => {
  return x - 120 - 48;
};
function draw() {
  const box = $('stand');
  const s = Math.min(1, (box.clientWidth - 2) / w);
  box.innerHTML = scaled(win(TITLES[ti], w), w, s);
  $('sw-t').innerHTML = seg(TITLES.map((t) => t.n), ti, 't');
  $('sw-w').innerHTML = `<input type="range" min="720" max="2000" step="10" value="${w}" id="rng"><output>${w} × 900 · панель ${mainWidth(w)}</output>${WIDTHS.map((x) => `<button type="button" data-w="${x}" class="${x === w ? 'on' : ''}">${x}</button>`).join('')}`;
  history.replaceState(null, '', `?${new URLSearchParams({ t: ti + 1, w })}${location.hash}`);
}
document.addEventListener('click', (e) => {
  const m = e.target.closest('[data-more]');
  if (m) { const a = m.closest('.about'); a.classList.toggle('open'); m.textContent = a.classList.contains('open') ? 'Свернуть' : 'Подробнее'; return; }
  const b = e.target.closest('[data-t],[data-w]');
  if (!b) return;
  if (b.dataset.t !== undefined) ti = Number(b.dataset.t); else w = Number(b.dataset.w);
  draw(); grid();
});
document.addEventListener('input', (e) => { if (e.target.id === 'rng') { w = Number(e.target.value); draw(); $('rng').focus(); } });
document.addEventListener('keydown', (e) => {
  if (e.target.id === 'rng') return;
  if (e.code === 'ArrowDown' || e.code === 'ArrowUp') { e.preventDefault(); ti = 1 - ti; draw(); grid(); }
});
addEventListener('resize', draw);
const GS = 0.3;
function grid() {
  $('grid').innerHTML = `<div class="grid">${WIDTHS.map((x) => `<div><span class="th">${x}<small>панель ${mainWidth(x)}</small></span><a href="?t=${ti + 1}&w=${x}#top">${scaled(win(TITLES[ti], x), x, GS)}</a></div>`).join('')}</div>`;
}
draw(); grid();
