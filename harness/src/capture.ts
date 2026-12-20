/**
 * Снимки экранов для разбора интерфейса (`docs/ux/`) — только по явному
 * `--only=capture`. Вердиктов нет: это глаза для разбора, а не проверка.
 *
 * Снимает сам вебвью (`smoke_snapshot`, `src-tauri/src/snapshot.rs`) — тихий
 * прогон держит окно прозрачным и за чужими окнами, скриншот экрана там
 * пуст. Файлы — `target/snapshots/<экран>-<ширина>.png`.
 */
import { bridge, getCurrentWindow, holdCalls, invoke, releaseHeld, uiLog } from './bridge';
import { mountListRowsMock, resizeTo } from './diagnose';

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const screen = (): HTMLElement =>
  document.querySelector<HTMLElement>('.screen[data-active="true"]') ?? document.documentElement;

/** Ширины: широкий десктоп, две колонки, планшет, телефон. */
const WIDTHS = [1440, 1100, 720, 390];
const HEIGHT = 900;

/** Темы, кроме тёмной, и ширины, на которых они снимаются. */
const THEMES = ['light', 'amoled'];
const THEME_WIDTHS = [1440, 390];

/** Разделы каркаса, которые снимаются на каждой ширине. */
const VIEWS = ['overview', 'catalog', 'search', 'lists', 'schedule', 'collections', 'profile', 'settings'];

/** Довести анимации входа до конца: первый кадр выезда стоит на `opacity: 0`. */
function settle(): void {
  for (const animation of document.getAnimations()) {
    try {
      animation.finish();
    } catch {
      // бесконечная анимация — кольцо загрузки
    }
  }
}

async function waitFor(check: () => boolean, ms: number): Promise<boolean> {
  const until = performance.now() + ms;
  while (performance.now() < until) {
    if (check()) return true;
    await sleep(150);
  }
  return check();
}

/** Приписка к имени снимка: тема прохода (`-light`, `-amoled`), у тёмной — пусто. */
let suffix = '';

async function snap(base: string): Promise<void> {
  const name = `${base}${suffix}`;
  settle();
  // Картинки и шрифты дорисовываются не сразу.
  await sleep(1_200);
  settle();
  try {
    const path = await invoke<string>('smoke_snapshot', { name });
    uiLog('info', `снимок: ${path}`);
  } catch (error) {
    uiLog('error', `FAIL снимок ${name}: ${String(error)}`);
  }
}

async function back(): Promise<void> {
  document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
  await sleep(800);
}

/**
 * Обойти экраны на всех ширинах и снять каждый. `open` — открыть релиз
 * (плотная карточка самопроверки), он снимается сверху, у списка серий и с
 * открытым выбором озвучки.
 */
export async function captureScreens(
  setView: (view: string) => void,
  open?: () => unknown,
  /** Слово-фильтр: снимать только экраны, в имени которых оно есть. */
  filter = '',
): Promise<void> {
  // Фильтр — слова через «_»: числа выбирают ширины, `light` и `amoled` —
  // тему, остальные — экраны (`capture-search_catalog_390`,
  // `capture-light_settings`).
  const words = filter.split('_').filter(Boolean);
  const themes = words.filter((word) => THEMES.includes(word));
  const names = words.filter((word) => !/^\d+$/.test(word) && !THEMES.includes(word));
  const only = words.filter((word) => /^\d+$/.test(word)).map(Number);
  const wanted = (name: string) => names.length === 0 || names.some((word) => name.includes(word));
  const window_ = getCurrentWindow();
  const before = { width: window.innerWidth, height: window.innerHeight };
  const root = document.documentElement;
  const themeBefore = root.dataset.theme;
  // Без слова темы — тёмная на всех ширинах и светлая на широком окне и
  // телефоне; со словом — только названные темы.
  const passes: [string, number[]][] = themes.length > 0
    ? themes.map((theme) => [theme, only.length > 0 ? only : THEME_WIDTHS])
    : [
      ['', WIDTHS.filter((width) => only.length === 0 || only.includes(width))],
      ['light', THEME_WIDTHS.filter((width) => only.length === 0 || only.includes(width))],
    ];
  try {
    for (const [theme, widths] of passes) {
    // Тему ставим меткой на `<html>`: каскад читает её, а настройку
    // приложения съёмка не трогает.
    suffix = theme ? `-${theme}` : '';
    if (theme) root.dataset.theme = theme;
    else if (themeBefore) root.dataset.theme = themeBefore;
    await sleep(300);
    for (const width of widths) {
      await resizeTo(window_, width, HEIGHT);
      for (const view of VIEWS.filter(wanted)) {
        setView(view);
        await sleep(1_500);
        await waitFor(() => !screen().querySelector('.spinner, [aria-busy="true"]'), 8_000);
        // Панель фильтра каталога помнится открытой между запусками: снимок
        // «каталог» — без неё, с ней — «catalog-filter» ниже.
        let reopen = false;
        if (view === 'catalog') {
          const docked = screen().querySelector<HTMLElement>('.catalog-body--filters > .filters');
          if (docked && docked.getBoundingClientRect().height > 0) {
            screen().querySelector<HTMLElement>('[data-filter="catalog"]')?.click();
            await waitFor(() => !screen().querySelector('.catalog-body--filters'), 2_000);
            await sleep(400);
            reopen = true;
          }
        }
        await snap(`${view}-${width}`);
        // «Обзор» ниже первого экрана: «Обсуждают», коллекции и комментарии
        // недели — по снимку на блок.
        if (view === 'overview') {
          const blocks: [string, string][] = [['discuss', '.card-discussed'], ['week', '.week-collection']];
          for (const [name, selector] of blocks) {
            const block = screen().querySelector<HTMLElement>(selector);
            if (!block) continue;
            block.scrollIntoView({ block: 'center' });
            await sleep(600);
            await snap(`overview-${name}-${width}`);
          }
          screen().scrollTop = 0;
        }
        // Прокручено: полоса вкладок уезжает вместе с содержимым, а не
        // висит поверх карточек (этап 6).
        if (view === 'catalog' || view === 'collections') {
          screen().scrollTop = 400;
          await sleep(400);
          await snap(`${view}-scrolled-${width}`);
          screen().scrollTop = 0;
          await sleep(200);
        }
        // «Списки», вид «строки»: без входа выдачи нет — снимается каскад на
        // подставной разметке (`mountListRowsMock`), сверху и с прокруткой.
        if (view === 'lists') {
          const unmount = await mountListRowsMock(14);
          if (unmount) {
            await sleep(600);
            await snap(`lists-rows-mock-${width}`);
            screen().scrollTop = 400;
            await sleep(400);
            await snap(`lists-rows-mock-scrolled-${width}`);
            screen().scrollTop = 0;
            unmount();
            await sleep(200);
          } else {
            uiLog('info', `снимки: строки «Списков» на ${width} не подставлены — выдача каталога не пришла`);
          }
        }
        // Каталог с открытым фильтром: шторка ниже 1200, панель — от 1200.
        if (view === 'catalog') {
          const toggle = screen().querySelector<HTMLElement>('[data-filter="catalog"]');
          // Панель могла остаться открытой с прошлого раза (признак помнится).
          const shown = () => {
            const panel = document.querySelector<HTMLElement>('.catalog-body .filters, dialog[open] .filters');
            return !!panel && panel.getBoundingClientRect().height > 0;
          };
          const wasOpen = shown();
          if (!wasOpen) toggle?.click();
          if (await waitFor(shown, 3_000)) {
            await sleep(600);
            const panel = document.querySelector<HTMLElement>('.catalog-body .filters, dialog[open] .filters');
            const box = panel?.getBoundingClientRect();
            uiLog('info', `снимки: фильтр на ${width} — ${panel?.closest('dialog') ? 'шторка' : 'панель'}`
              + ` ${Math.round(box?.left ?? 0)},${Math.round(box?.top ?? 0)} ${Math.round(box?.width ?? 0)}×${Math.round(box?.height ?? 0)},`
              + ` окно ${window.innerWidth}, был открыт ${wasOpen}`);
            await snap(`catalog-filter-${width}`);
            const row = document.querySelector<HTMLElement>('.filters .filter-row[data-page="sort"]');
            row?.click();
            await sleep(500);
            await snap(`catalog-filter-sort-${width}`);
            document.querySelector<HTMLElement>('.filters [data-back-step]')?.click();
            await sleep(300);
            const sheet = document.querySelector<HTMLDialogElement>('dialog.filters-dialog[open]');
            if (sheet) sheet.close();
            // Панель остаётся такой, какой была до съёмки.
            else if (!wasOpen && !reopen) toggle?.click();
            await sleep(400);
          }
        }
        // Поиск с выдачей: на десктопе запрос набирают в пилюле шапки.
        if (view === 'search') {
          const field = [...document.querySelectorAll<HTMLInputElement>('.search-field')].find(
            (node) => node.getBoundingClientRect().width > 0,
          );
          if (field) {
            field.value = 'наруто';
            field.dispatchEvent(new Event('input', { bubbles: true }));
            await waitFor(() => screen().querySelectorAll('.search .grid .card').length > 0, 15_000);
            await sleep(1_500);
            await snap(`search-results-${width}`);
            field.value = '';
            field.dispatchEvent(new Event('input', { bubbles: true }));
            await sleep(600);
          }
        }
        // Страница коллекции — первая из выдачи.
        if (view === 'collections') {
          const card = screen().querySelector<HTMLElement>('.collection-card');
          card?.click();
          if (await waitFor(() => !!screen().querySelector('.collection-hero'), 10_000)) {
            await waitFor(() => screen().querySelectorAll('.collection .card').length > 0, 10_000);
            await snap(`collection-${width}`);
            await back();
          }
        }
      }
      await captureDeep(setView, width, wanted);
      if (!open || !wanted('release')) continue;
      setView('catalog');
      await sleep(600);
      open();
      const opened = await waitFor(() => !!screen().querySelector('.release'), 15_000);
      if (!opened) {
        uiLog('error', `FAIL снимки: релиз не открылся на ${width}`);
        continue;
      }
      await sleep(1_500);
      await snap(`release-${width}`);
      // Ниже по странице: «Об аниме», «Оценки», «В списках у людей».
      const scroller = screen();
      const about = scroller.querySelector<HTMLElement>('.release-info');
      if (about) {
        about.scrollIntoView({ block: 'start' });
        await sleep(400);
        await snap(`release-about-${width}`);
        scroller.scrollTop = 0;
      }
      // Хвост страницы: «В коллекциях» и комментарии; затем экран комментариев.
      const tail = scroller.querySelector<HTMLElement>('.in-collections');
      if (tail) {
        await waitFor(() => !!scroller.querySelector('.comments-block .comment'), 10_000);
        tail.scrollIntoView({ block: 'start' });
        await sleep(400);
        await snap(`release-comments-${width}`);
        const all = scroller.querySelector<HTMLElement>('.comments-block .section-action');
        all?.click();
        if (await waitFor(() => !!screen().querySelector('.comments .comment'), 10_000)) {
          await snap(`comments-${width}`);
          await back();
        }
        screen().scrollTop = 0;
      }
      // Выбор статуса: меню под плиткой на десктопе, шторка на телефоне.
      const tile = scroller.querySelector<HTMLElement>('.release-tile--list');
      const target = tile?.getAttribute('popovertarget');
      const menu = target ? document.getElementById(target) : null;
      if (tile && menu) {
        tile.click();
        await waitFor(() => menu.matches(':popover-open'), 2_000);
        await sleep(600);
        await snap(`release-status-${width}`);
        menu.hidePopover();
        // Перекрытое окно кадров не крутит — уход меню доводим сами.
        for (const animation of menu.getAnimations()) animation.finish();
        await sleep(200);
      }
      // Список серий: при одной колонке — своя страница (вход — плашка
      // «Серии» на телефоне, кнопка «Серии» от 720 или «Смотреть»), на
      // широком — панель справа.
      const entry = scroller.querySelector<HTMLElement>(
        '.release-rows > .release-all-episodes, .release-series-button, .release-action .release-episodes-entry',
      );
      const paged = !!entry && entry.getBoundingClientRect().height > 0;
      if (paged) {
        entry!.click();
        await waitFor(() => !!screen().querySelector('.release-episodes--page:not([hidden])'), 3_000);
        await sleep(600);
        await snap(`release-episodes-${width}`);
      } else {
        const episodes = scroller.querySelector<HTMLElement>('.release-episodes');
        if (episodes) {
          episodes.scrollIntoView({ block: 'start' });
          await snap(`release-episodes-${width}`);
          scroller.scrollTop = 0;
        }
      }
      const voice = screen().querySelector<HTMLElement>('.pick-row[data-pick="Озвучка"]');
      if (voice) {
        voice.click();
        await sleep(1_000);
        await snap(`release-voiceover-${width}`);
        await back();
      }
      // Со страницы серий — обратно к релизу.
      if (paged) {
        screen().querySelector<HTMLElement>('.release-episodes--page .episodes-back')?.click();
        await sleep(400);
      }
      await back();
      // Состояние «Релиз ещё не вышел»: первый анонс из каталога.
      if (width === 1440 || width === 390) {
        const announced = await bridge
          .filterReleases({ sort: 'last_update', status: 'announced', category: null })
          .catch(() => null);
        const id = (announced?.content?.[0] as { id?: number } | undefined)?.id;
        const hooks = window as unknown as { __anixOpenLink?: (link: unknown) => void };
        if (id && hooks.__anixOpenLink) {
          setView('catalog');
          await sleep(600);
          hooks.__anixOpenLink({ kind: 'release', id });
          if (await waitFor(() => !!screen().querySelector(`.release[data-release="${id}"]`), 15_000)) {
            await waitFor(() => !!screen().querySelector('.release-unavailable, .release-action .btn--primary:not(:disabled)'), 15_000);
            await sleep(1_000);
            await snap(`release-announce-${width}`);
            await back();
          }
        }
      }
    }
    }
  } finally {
    suffix = '';
    if (themeBefore) root.dataset.theme = themeBefore;
    else delete root.dataset.theme;
    await resizeTo(window_, before.width, before.height);
  }
}

/** Снять экран целиком: кадр на каждую высоту окна, пока есть прокрутка. */
async function snapScrolled(name: string, frames = 3): Promise<void> {
  const scroller = screen();
  scroller.scrollTop = 0;
  await snap(name);
  for (let index = 1; index < frames; index += 1) {
    const before = scroller.scrollTop;
    scroller.scrollTop = before + scroller.clientHeight - 80;
    await sleep(300);
    if (scroller.scrollTop <= before) break;
    await snap(`${name}-${index + 1}`);
  }
  scroller.scrollTop = 0;
}

/**
 * Экраны глубже раздела: каждый раздел настроек, загрузки, чужой профиль
 * (свой без входа не показать) — по вкладкам и с прокруткой.
 */
async function captureDeep(
  setView: (view: string) => void,
  width: number,
  wanted: (name: string) => boolean,
): Promise<void> {
  if (wanted('deep settings-')) {
    for (const part of ['account', 'playback', 'interface', 'keys', 'data', 'about']) {
      setView('settings');
      await sleep(600);
      const entry = (): HTMLElement | null => screen().querySelector<HTMLElement>(`[data-part="${part}"]`);
      if (!entry()) {
        screen().querySelector<HTMLElement>('.settings-back')?.click();
        await waitFor(() => !!entry(), 3_000);
      }
      entry()?.click();
      await sleep(800);
      await snapScrolled(`settings-${part}-${width}`);
      // Поля входа с текстом: подпись уезжает наверх, «глаз» не перекрыт.
      if (part === 'account') {
        const fields = [...screen().querySelectorAll<HTMLInputElement>('.field input')].filter(
          (node) => node.getBoundingClientRect().width > 0,
        );
        if (fields.length > 0) {
          for (const field of fields) {
            field.value = 'smoke';
            field.dispatchEvent(new Event('input', { bubbles: true }));
          }
          await sleep(300);
          await snap(`settings-account-typed-${width}`);
          for (const field of fields) {
            field.value = '';
            field.dispatchEvent(new Event('input', { bubbles: true }));
          }
          await sleep(200);
        }
      }
    }
  }
  if (wanted('deep downloads')) {
    // Запись с заведомо недоступным адресом: строка очереди со сбоем —
    // показать раскладку строки; снимается после снимков.
    let probe: number | null = null;
    try {
      probe = await bridge.enqueueDownload(
        1, 1, 1, 1, 'Проверка строки загрузки', 'https://kodik.invalid/seria/1/smoke/720p',
      );
    } catch {
      probe = null;
    }
    setView('downloads');
    await sleep(1_500);
    await snapScrolled(`downloads-${width}`, 2);
    if (probe !== null) await bridge.removeDownload(probe).catch(() => undefined);
    // Пустое состояние — когда в загрузках прогона ничего нет.
    await sleep(800);
    if (screen().querySelector('.downloads > .state')) await snap(`downloads-empty-${width}`);
  }
  if (wanted('deep profile-other')) {
    const hooks = window as unknown as { __anixOpenLink?: (link: unknown) => void };
    for (const id of [887339, 79114]) {
      setView('catalog');
      await sleep(600);
      hooks.__anixOpenLink?.({ kind: 'profile', id });
      // Ждём экран профиля, а не любую `.state-title`: она бывает и в каталоге.
      await waitFor(
        () => !!screen().querySelector('.profile .profile-login, .profile > .state .state-title'),
        20_000,
      );
      if (!screen().querySelector('.profile-login')) {
        uiLog('info', `снимки: профиль ${id} не открылся — ${screen().className} «${screen().textContent?.trim().slice(0, 80)}»`);
        await back();
        continue;
      }
      await sleep(1_500);
      const tabs = [...screen().querySelectorAll<HTMLElement>('.profile [role="tab"]')];
      uiLog('info', `снимки: профиль ${id}, вкладок ${tabs.length}`);
      if (tabs.length === 0) await snapScrolled(`profile-other-${id}-0-${width}`);
      const ids = tabs.map((tab) => tab.textContent?.trim() ?? '');
      for (const [index, label] of ids.entries()) {
        const tab = [...screen().querySelectorAll<HTMLElement>('.profile [role="tab"]')].find(
          (node) => node.textContent?.trim() === label,
        );
        tab?.click();
        await sleep(1_500);
        await waitFor(() => !screen().querySelector('.spinner, [aria-busy="true"]'), 8_000);
        await snapScrolled(`profile-other-${id}-${index}-${width}`);
      }
      await back();
    }
  }
}

/** Служебные вызовы, которые съёмка заготовок не держит: лог, снимок, окно. */
const FREE = /^(ui_log|smoke_|plugin:|proxy_base|platform|settings|boot_theme|hint)/;

/**
 * Снять заготовки: ответы ядра придержаны, и каждый экран, впервые
 * спросивший данные, стоит на скелетоне — на всех ширинах, пока съёмка не
 * отпустит ответы. Экраны, загруженные до съёмки («Обзор», «Каталог»), так
 * не снять: они уже с данными. `--only=capture-skeleton`.
 */
export async function captureSkeletons(
  setView: (view: string) => void,
  open?: () => unknown,
): Promise<void> {
  if (!holdCalls((cmd) => !FREE.test(cmd))) {
    uiLog('error', 'FAIL заготовки: invoke не подменён, придержать ответы нечем');
    return;
  }
  const window_ = getCurrentWindow();
  const before = { width: window.innerWidth, height: window.innerHeight };
  const views = ['collections', 'schedule', 'search'];
  try {
    for (const width of WIDTHS) {
      await resizeTo(window_, width, HEIGHT);
      for (const view of views) {
        setView(view);
        await sleep(900);
        await snap(`skeleton-${view}-${width}`);
      }
      if (open) {
        // Повторный выбор той же вкладки снимает стек до корня — релиз
        // открывается один раз, дальше на него возвращает «Каталог».
        if (width === WIDTHS[0]) {
          setView('catalog');
          await sleep(400);
          open();
        } else {
          setView('catalog');
        }
        await waitFor(() => !!screen().querySelector('.release'), 5_000);
        await sleep(600);
        await snap(`skeleton-release-${width}`);
      }
      // Чужой профиль — поверх «Обзора»: открывается один раз, дальше на
      // него возвращает сама вкладка. Его заготовки в наборе не было, и
      // расхождение с раскладкой версии 2 оставалось незамеченным
      // (ревью 2026-12-05).
      const hooks = window as unknown as { __anixOpenLink?: (link: unknown) => void };
      if (hooks.__anixOpenLink) {
        setView('overview');
        await sleep(400);
        if (width === WIDTHS[0]) hooks.__anixOpenLink({ kind: 'profile', id: 887339 });
        await waitFor(() => !!screen().querySelector('.profile'), 5_000);
        await sleep(600);
        await snap(`skeleton-profile-${width}`);
      }
    }
  } finally {
    // Отпустили — блоки, сменившие заготовку, обязаны проявиться
    // (`use:arrive`, WAAPI): ловим анимации прозрачности на них.
    const seen = new Set<string>();
    let ghosts = 0;
    const watch = window.setInterval(() => {
      ghosts = Math.max(ghosts, document.querySelectorAll('.skeleton-ghost').length);
      for (const animation of document.getAnimations()) {
        const target = (animation.effect as KeyframeEffect | null)?.target as Element | null;
        if (target && !(animation instanceof CSSAnimation) && !(animation instanceof CSSTransition)) {
          seen.add(target.className.toString().split(' ')[0] || target.tagName);
        }
      }
    }, 20);
    releaseHeld();
    await sleep(3_000);
    window.clearInterval(watch);
    const left = document.querySelectorAll('.skeleton-ghost').length;
    const good = seen.size > 0 && ghosts > 0 && left === 0;
    uiLog(
      good ? 'info' : 'error',
      good
        ? `OK   заготовки сменились кроссфейдом: уходящих копий до ${ghosts}, проявились ${[...seen].join(', ')}`
        : `FAIL смена заготовок: проявились ${[...seen].join(', ') || 'никто'},`
          + ` уходящих копий ${ghosts}, не убрано ${left}`,
    );
    await resizeTo(window_, before.width, before.height);
  }
}
