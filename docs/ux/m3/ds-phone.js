// Телефонные кадры Google и Apple: общий источник для ds.html и cmp.html.
import { M, SF, LISTS, GENRES, DESC, R, TABS, QUICK, BANNERS, NAV, bars, lbar } from './ds-common.js';
const frame = (cls, inner) => `<div class="wrap"><div class="fr ${cls}"><div class="sb"><span>9:41</span><i></i></div>${inner}<span class="gest"></span></div></div>`;
const po = ([p, t, e, g]) => `<div class="po"><img src="img/${p}.jpg" alt=""><b>${t}</b><small>${e}${g ? ` · ${g} ★` : ''}</small></div>`;

// ── Material 3 Expressive ──
export function m3e() {
  const nav = (on) => `<div class="nav">${['home', 'discover', 'bookmarks', 'profile'].map((i, k) => `<div class="${k === on ? 'on' : ''}"><i>${M(k === on ? i + '_filled' : i)}</i>${NAV[k]}</div>`).join('')}</div>`;
  const search = `<div class="srow"><div class="search">${M('search')}<span>Поиск аниме</span></div><span class="ib">${M('download')}</span><span class="ib" style="margin-left:-8px">${M('settings')}</span></div>`;
  const stats = `<div class="stats"><div><b>4.8 ★</b><small>1 173 голоса</small></div><div><b>9 из 13</b><small>серий по 23 мин</small></div><div><b>Четверг</b><small>новые серии</small></div></div>`;
  const acts = `<div class="p" style="padding-top:20px"><div class="b filled">${M('play', 22)}Продолжить 3 серию</div>
    <div class="tiles"><span>${M('bookmarks', 22)}В список</span><span>${M('heart_outline', 22)}6 837</span><span>${M('comment_outline', 22)}606</span></div></div>`;
  const rows = `<div class="list" style="margin-top:16px"><div class="li"><span class="t2">${M('episodes')}</span><div class="g"><b>Серии</b><small>Вышла 9-я, 2 часа назад</small></div><span class="t2">${M('chevron_end')}</span></div><div class="li"><span class="t2">${M('voice')}</span><div class="g"><b>Озвучка</b><small>AniLiberty · осталось 12 мин</small></div><span class="t2">${M('chevron_end')}</span></div></div>`;
  const ov = `<div class="scr">${search}
    <div class="p x" style="gap:8px;padding-top:12px;overflow:hidden">${QUICK.map(([i, , t]) => `<span class="chip ic">${M(i, 18)}${t}</span>`).join('')}</div>
    <div class="sech"><h4>Продолжить просмотр</h4></div>
    <div class="list"><div class="li" style="min-height:88px"><img src="img/poster2c.jpg" style="width:48px;height:72px;object-fit:cover;border-radius:8px"><div class="g"><b>Ледяная стена 2</b><small>3 серия · осталось 12 мин</small><div class="prog" style="--w:48%;margin-top:8px"></div></div><span class="ibt" style="background:var(--sc);color:var(--on-sc)">${M('play', 20)}</span></div></div>
    <div class="sech"><h4>Интересное</h4></div>
    <div class="car"><div style="width:272px"><img src="img/banner.jpg"><div class="cap"><div style="font-size:16px;line-height:24px;font-weight:500">${BANNERS[0][1]}</div><div>${BANNERS[0][2]}</div></div></div><div style="width:57px"><img src="img/p3.jpg"></div></div>
    <div class="sech"><h4>Популярное</h4><span class="ib">${M('chevron_end')}</span></div>
    <div class="rail p">${R.slice(0, 4).map(po).join('')}</div></div>${nav(0)}`;
  const cat = `<div class="scr">${search}
    <div class="tabs"><i>${M('tune')}</i>${TABS.map((t, k) => `<span class="${k === 0 ? 'on' : ''}">${t}</span>`).join('')}</div>
    <div class="grid p" style="padding-top:14px">${[...R, ...R.slice(0, 3)].map(po).join('')}</div></div>${nav(1)}`;
  const a = `<div class="scr"><div class="bar"><span class="ib" style="color:var(--tx)">${M('arrow_back_black_24')}</span><span class="g"></span><span class="ib">${M('info_outline')}</span><span class="ib">${M('more')}</span></div>
    <div class="head"><img src="img/poster2c.jpg"><div style="align-self:center"><h3>Ледяная стена 2</h3><div class="t2" style="padding-top:6px">Koori no Jouheki 2nd Season</div><div class="x t2" style="gap:8px;padding-top:10px"><span class="badge">16+</span>Сериал · 2026</div></div></div>
    ${stats}${acts}${rows}
    <div class="sech"><h4>Об аниме</h4><span class="ib">${M('chevron_end')}</span></div><div class="p">${DESC}</div></div>${nav(1)}`;
  const a2 = `<div class="scr"><div class="hero"><div class="top"><span class="ibt">${M('arrow_back_black_24')}</span><span class="g"></span><span class="ibt">${M('info_outline')}</span><span class="ibt">${M('more')}</span></div>
    <div class="ttl"><h3 style="font-size:28px;line-height:36px">Ледяная стена 2</h3><div class="t2" style="padding-top:2px">Koori no Jouheki 2nd Season</div><div class="x t2" style="gap:8px;padding-top:8px"><span class="badge">16+</span>Сериал · 2026</div></div></div>
    ${stats}${acts}${rows}</div>${nav(1)}`;
  const b = `<div class="scr"><div class="bar" style="background:#212121"><span class="ib" style="color:var(--tx)">${M('arrow_back_black_24')}</span><b>Ледяная стена 2</b><span class="ib">${M('info_outline')}</span><span class="ib">${M('more')}</span></div>
    <div class="sech"><h4>Об аниме</h4><span class="ib">${M('chevron_end')}</span></div><div class="p">${DESC}</div>
    <div class="p x" style="gap:8px;padding-top:14px;overflow:hidden">${GENRES.map((g) => `<span class="chip">${g}</span>`).join('')}</div>
    <div class="sech"><h4>Оценки</h4><span class="ib">${M('chevron_end')}</span></div>
    <div class="p x" style="gap:24px"><div style="text-align:center"><div style="font-size:57px;line-height:64px">4.8</div><div class="t2" style="font-size:12px">1 173 голоса</div></div>${bars}</div>
    <div class="p" style="padding-top:20px"><div style="font-size:16px;line-height:24px">Оцените</div><div class="t2">Ваша оценка видна в профиле</div><div class="x t2" style="justify-content:space-between;padding:10px 20px 0">${Array(5).fill(M('star_border', 40)).join('')}</div></div>
    <div class="sech"><h4>В списках у людей</h4></div>
    <div class="p">${lbar}<div style="display:grid;grid-template-columns:1fr 1fr;gap:8px;padding-top:14px">${LISTS.map(([c, t, n]) => `<div class="x" style="gap:10px"><span class="dot" style="background:${c}"></span><span class="t2">${t}</span><b style="font-weight:500">${n}</b></div>`).join('')}</div></div></div>${nav(1)}`;
  const c = `${a2}<div class="scrim"></div><div class="sheet"><div class="handle"></div><div class="x sht"><b class="g">В список</b><span class="ib">${M('close')}</span></div>
    <div class="sgrp"><div class="sr on"><span class="dot" style="box-shadow:inset 0 0 0 2px var(--tx2)"></span><span class="g">Не смотрю</span>${M('check')}</div>${LISTS.map(([c2, t, n]) => `<div class="sr"><span class="dot" style="background:${c2}"></span><span class="g">${t}</span><small>${n}</small></div>`).join('')}</div></div>`;
  return [['Обзор', ov], ['Каталог', cat], ['Релиз — большая обложка', a2], ['Релиз — обложка слева', a], ['Релиз, ниже по странице', b], ['Выбор статуса', c]].map(([t, h]) => [t, frame('m3e', h)]);
}

// ── Apple ──
export function hig() {
  const tab = (on) => `<div class="tabbar">${[['house', 'house.fill'], ['safari', 'safari.fill'], ['bookmark', 'bookmark'], ['person.crop.circle', 'person.crop.circle']].map((i, k) => `<div class="${k === on ? 'on' : ''}">${SF(i[k === on ? 1 : 0], 24)}${NAV[k]}</div>`).join('')}</div>`;
  const field = `<div class="field">${SF('magnifyingglass', 16)}Поиск аниме</div>`;
  const ov = `<div class="scr"><div class="large"><h3>Обзор</h3><div class="glass">${SF('arrow.down.to.line', 18)}</div><div class="glass">${SF('gearshape', 18)}</div></div>${field}
    <div class="p x" style="gap:8px;padding:14px 16px 0;overflow:hidden">${QUICK.map(([, i, t]) => `<span class="tag">${SF(i, 15)}${t}</span>`).join('')}</div>
    <h4>Продолжить просмотр</h4>
    <ul class="group" style="margin-top:0"><li style="min-height:92px;gap:14px"><img src="img/poster2c.jpg" style="width:48px;height:72px;object-fit:cover;border-radius:8px"><div class="g"><div style="font-size:17px;font-weight:600">Ледяная стена 2</div><div class="t2" style="font-size:14px">3 серия · осталось 12 мин</div><div class="prog" style="--w:48%;margin-top:8px"></div></div><span style="color:var(--ac)">${SF('play.circle.fill', 34)}</span></li></ul>
    <h4>Интересное</h4>
    <div class="feat"><img src="img/banner.jpg"><div class="cap"><div style="font-size:20px;line-height:25px;font-weight:700">${BANNERS[0][1]}</div><div class="t2" style="font-size:14px">${BANNERS[0][2]}</div></div></div>
    <h4>Популярное${SF('chevron.right', 14)}</h4>
    <div class="rail p">${R.slice(0, 4).map(po).join('')}</div></div>${tab(0)}`;
  const cat = `<div class="scr"><div class="large"><h3>Каталог</h3><div class="glass">${SF('slider.horizontal.3', 18)}</div></div>${field}
    <div class="x" style="gap:8px;padding:14px 16px 0;overflow:hidden">${TABS.map((t, k) => `<span class="tag${k === 0 ? ' on' : ''}">${t}</span>`).join('')}</div>
    <div class="p x" style="padding-top:16px;color:var(--ac);font-weight:500;gap:4px">Обновление${SF('chevron.down', 11)}</div>
    <div class="grid" style="padding:12px 16px 0">${[...R, ...R.slice(0, 3)].map(po).join('')}</div></div>${tab(1)}`;
  const a = `<div class="scr"><div class="hero"><div class="ttl"><h3>Ледяная стена 2</h3><div class="t2" style="font-size:13px;padding-top:4px">Сериал · 2026 · 16+ · по четвергам</div></div></div>
    <div class="top"><div class="glass">${SF('chevron.left', 20)}</div><div class="glass" style="padding:0 14px">${SF('info.circle', 20)}${SF('ellipsis', 20)}</div></div>
    <div class="p" style="padding-top:14px"><div class="cta">${SF('play.fill', 16)}Продолжить 3 серию</div><div class="t2" style="font-size:13px;text-align:center;padding-top:8px">AniLiberty · осталось 12 мин</div>
    <div class="acts" style="padding-top:14px"><div>${SF('bookmark', 20)}В список</div><div>${SF('heart', 20)}6 837</div><div>${SF('bubble.left', 20)}606</div></div></div>
    <ul class="group"><li>${SF('play.tv', 22)}<span class="g">Серии</span><span class="t2">9 из 13</span><span class="chev">${SF('chevron.right', 13)}</span></li><li>${SF('mic', 22)}<span class="g">Озвучка</span><span class="t2">AniLiberty</span><span class="chev">${SF('chevron.right', 13)}</span></li><li>${SF('clock', 22)}<span class="g">Новая серия</span><span class="t2">2 часа назад</span></li></ul></div>${tab(1)}`;
  const b = `<div class="scr"><div class="top"><div class="glass">${SF('chevron.left', 20)}</div><b>Ледяная стена 2</b><div class="glass">${SF('ellipsis', 20)}</div></div>
    <div class="p" style="padding-top:96px;font-size:16px;line-height:22px">${DESC} <span style="color:var(--ac)">ещё</span></div>
    <div class="p x" style="gap:8px;padding-top:14px;overflow:hidden">${GENRES.map((g) => `<span class="tag" style="font-weight:400">${g}</span>`).join('')}</div>
    <h4>Оценки</h4><div class="p x" style="gap:20px"><div style="text-align:center"><div style="font-size:56px;line-height:58px;font-weight:700;font-family:ui-rounded,-apple-system">4,8</div><div class="t2" style="font-size:13px;font-weight:600">из 5</div></div><div class="g">${bars}<div class="t2" style="font-size:13px;text-align:right;padding-top:6px">1 173 оценки</div></div></div>
    <ul class="group plain" style="margin-top:14px"><li style="min-height:52px"><span class="g">Ваша оценка</span><span class="x" style="gap:8px;color:var(--ac)">${Array(5).fill(SF('star', 24)).join('')}</span></li></ul>
    <h4>В списках у людей</h4><div class="p">${lbar}</div>
    <ul class="group plain" style="margin-top:14px">${LISTS.slice(0, 3).map(([c, t, n]) => `<li><span class="dot" style="background:${c}"></span><span class="g">${t}</span><span class="t2">${n}</span></li>`).join('')}</ul></div>${tab(1)}`;
  const c = `${a}<div class="scrim"></div><div class="sheet"><div class="grab"></div><div class="head"><b>В список</b><span class="cls">${SF('xmark', 13)}</span></div>
    <ul class="group plain" style="margin:0 16px"><li><span class="dot" style="box-shadow:inset 0 0 0 1.5px var(--tx2)"></span><span class="g">Не смотрю</span>${SF('checkmark', 18)}</li>${LISTS.map(([c2, t, n]) => `<li><span class="dot" style="background:${c2}"></span><span class="g">${t}</span><span class="t2" style="font-size:15px">${n}</span></li>`).join('')}</ul></div>`;
  return [['Обзор', ov], ['Каталог', cat], ['Релиз', a], ['Релиз, ниже по странице', b], ['Выбор статуса', c]].map(([t, h]) => [t, frame('hig', h)]);
}

