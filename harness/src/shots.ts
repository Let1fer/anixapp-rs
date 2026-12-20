/**
 * Снимки экранов для дизайна — только по явному `ONLY=Shots` на Android
 * (`scripts/android-player.sh`): проверка просит `adb: shot <имя>`, скрипт
 * снимает экран эмулятора в `target/shots/<имя>.png`. Вердиктов нет: это
 * глаза для переделки, а не проверка.
 */
import { uiLog } from './bridge';
import { isAndroid } from './player-android';

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const screen = (): HTMLElement =>
  document.querySelector<HTMLElement>('.screen:not([hidden])') ?? document.body;
const assisted = () => new URLSearchParams(location.search).get('adb') === '1';

async function shot(name: string): Promise<void> {
  // Кадр должен успеть дорисоваться; снимок делает скрипт по строке лога.
  await sleep(900);
  uiLog('info', `adb: shot ${name}`);
  await sleep(1_500);
}

async function waitFor(check: () => boolean, ms: number): Promise<boolean> {
  const until = Date.now() + ms;
  while (Date.now() < until) {
    if (check()) return true;
    await sleep(150);
  }
  return check();
}

async function back(): Promise<void> {
  document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
  await sleep(800);
}

export async function checkShotsMobile(setView: (view: string) => void, open: () => unknown): Promise<void> {
  if (!isAndroid() || !assisted()) {
    uiLog('info', 'снимки не сняты: нужен Android и scripts/android-player.sh');
    return;
  }
  setView('catalog');
  await waitFor(() => screen().querySelectorAll('.card').length > 0, 20_000);
  await shot('catalog');

  screen().querySelector<HTMLButtonElement>('[data-filter="catalog"]')?.click();
  // Фильтр на телефоне — шторка (ADR-018, правка 2026-11-09): прокручивается
  // её тело, а не экран.
  await waitFor(() => !!screen().querySelector('dialog.filters-dialog .filter-row'), 8_000);
  await sleep(400);
  const page = screen().querySelector<HTMLElement>('dialog.filters-dialog .filters-body') ?? screen();
  page.scrollTop = 0;
  await shot('filters-1');
  page.scrollBy(0, page.clientHeight * 0.8);
  await sleep(300);
  await shot('filters-2');
  // Страницы длинных полей — как их увидит тот, кто ищет жанр или студию.
  for (const id of ['genres', 'studio', 'years']) {
    page.scrollTop = 0;
    screen().querySelector<HTMLElement>(`.filter-row[data-page="${id}"]`)?.click();
    await waitFor(() => !!screen().querySelector('.filters--page'), 3_000);
    await shot(`filters-${id}`);
    await back();
  }
  await back();

  open();
  await waitFor(() => !!screen().querySelector('.release-hero, .release'), 20_000);
  await sleep(1_500);
  screen().scrollTop = 0;
  await shot('release-1');
  const entry = screen().querySelector<HTMLElement>('.release-episodes-entry');
  entry?.scrollIntoView({ block: 'center' });
  await shot('release-entry');
  entry?.click();
  await waitFor(() => !!screen().querySelector('.release-episodes--page .episode'), 5_000);
  await shot('episodes-page');
  screen().querySelector<HTMLElement>('.pick-row[data-pick="Озвучка"]')?.click();
  await waitFor(() => !!screen().querySelector('.pick-options .pick-option'), 3_000);
  await shot('episodes-voiceover');
  await back();

  // Плеер — настоящим касанием серии: только так он уходит в полный экран
  // (ADR-019). Метку самопроверки «плеер на странице» снимаем на время.
  document.documentElement.removeAttribute('data-smoke-inline');
  const row = screen().querySelector<HTMLElement>('.release-episodes--page .episode-open');
  row?.scrollIntoView({ block: 'center' });
  await sleep(600);
  const at = tapPoint(row);
  if (at) {
    uiLog('info', `adb: input tap ${at[0]} ${at[1]}`);
    await waitFor(() => !!document.querySelector('[data-player-veil]'), 6_000);
    await shot('player-loading');
    const player = () => document.querySelector<HTMLElement>('.player[data-player-fullscreen]');
    await waitFor(() => player()?.dataset.playerState === 'playing', 30_000);
    await sleep(1_500);
    const surface = player()?.querySelector<HTMLElement>('.player-surface');
    const middle = tapPoint(surface, 0.5);
    if (middle) uiLog('info', `adb: input tap ${middle[0]} ${middle[1]}`);
    await sleep(700);
    await shot('player-panel');
    player()?.querySelector<HTMLElement>('[data-player-control="settings"]')?.click();
    await sleep(500);
    await shot('player-settings');
    player()?.querySelector<HTMLElement>('[data-player-control="settings"]')?.click();
    await sleep(300);
    player()?.querySelector<HTMLElement>('[data-player-control="speed"]')?.click();
    await sleep(500);
    await shot('player-speed');
    player()?.querySelector<HTMLElement>('[data-player-control="speed"]')?.click();
    player()?.querySelector('video')?.pause();
    uiLog('info', 'adb: input keyevent KEYCODE_BACK');
    await sleep(2_500);
    await shot('player-closed');
  }
  document.documentElement.setAttribute('data-smoke-inline', '');
  await back();
  screen().scrollTop = 0;
  await sleep(400);
  // Низ страницы релиза: рейтинг, «в списках», кадры, комментарии.
  screen().scrollTop = screen().scrollHeight * 0.45;
  await shot('release-middle');
  screen().scrollTop = screen().scrollHeight;
  await shot('release-bottom');
  await back();

  // Остальные разделы — как их видит человек с телефона.
  for (const view of ['overview', 'lists', 'collections', 'profile', 'settings', 'schedule', 'downloads']) {
    setView(view);
    await sleep(3_500);
    screen().scrollTop = 0;
    await shot(`tab-${view}`);
  }
  setView('catalog');
  await sleep(1_000);
  document.querySelector<HTMLElement>('.search-box')?.click();
  await sleep(800);
  await shot('search-open');
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  await sleep(400);
}

/** Точка элемента в физических пикселях экрана — для `adb input tap`. */
function tapPoint(element: Element | null | undefined, share = 0.5): [number, number] | null {
  if (!element) return null;
  const rect = element.getBoundingClientRect();
  const ratio = window.devicePixelRatio || 1;
  return [
    Math.round((rect.left + rect.width * share) * ratio),
    Math.round((rect.top + rect.height / 2) * ratio),
  ];
}
