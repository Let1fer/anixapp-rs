/**
 * Проверки своей панели плеера, этап 2 (`docs/PLAYER.md` §7.3): панель,
 * автоскрытие, клавиши, полный экран и театр, два стека, пропуск,
 * следующая серия, гонка кликов, панели серий и озвучки, качество,
 * буферизация, «нет сети».
 *
 * Идут на фикстуре видео (`player.ts`): 60 с, метки опенинга 5–20 с и
 * эндинга 45–58 с — эндинг в конце серии.
 *
 * Полный экран **элемента** и PiP из синтетического щелчка не проверить:
 * нет активации пользователя. Отказ полного экрана здесь — штатный путь в
 * театр, и он проверяется; главный путь — ручной стенд (`--manual=player`).
 */
import { showEpisodes } from './episodes';
import { bridge, callCounts, callsSince, getCurrentWindow, invoke, uiLog } from './bridge';
import { fixture } from './player';
import { apca, over, resizeTo, rgba, type Rgba } from './diagnose';

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

async function waitFor(condition: () => boolean, timeoutMs: number): Promise<boolean> {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (condition()) return true;
    await sleep(100);
  }
  return condition();
}

const screen = () =>
  document.querySelector<HTMLElement>('.screen[data-active="true"]') ?? document.documentElement;
const player = () => screen().querySelector<HTMLElement>('.player[data-player]');
const video = () => player()?.querySelector<HTMLVideoElement>('video') ?? null;
const state = () => player()?.dataset.playerState ?? '';
const control = (name: string) =>
  player()?.querySelector<HTMLButtonElement>(`[data-player-control="${name}"]`) ?? null;
const liveEngines = () =>
  (window as unknown as { __anixPlayerEngines?: () => number }).__anixPlayerEngines?.() ?? -1;
const ok = (pass: boolean, good: string, bad: string) => uiLog(pass ? 'info' : 'error', pass ? `OK   ${good}` : `FAIL ${bad}`);

async function back(): Promise<void> {
  document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
  await sleep(600);
}

/** Серия по номеру строки (0 — первая) в списке экрана релиза. */
async function startAt(open: () => unknown, index = 0): Promise<boolean> {
  open();
  await showEpisodes();
  const ready = await waitFor(() => screen().querySelectorAll('.episode-open').length > index, 20_000);
  if (!ready) {
    uiLog('error', 'FAIL плеер: у релиза нет серий — проверять нечего');
    return false;
  }
  screen().querySelectorAll<HTMLElement>('.episode-open')[index]?.click();
  const playing = await waitFor(() => state() === 'playing' && (video()?.currentTime ?? 0) > 0.3, 25_000);
  if (!playing) uiLog('error', `FAIL плеер: серия не заиграла (состояние «${state()}»)`);
  return playing;
}

function key(code: string, keyText: string, init: KeyboardEventInit = {}): void {
  const target = document.activeElement ?? player() ?? document.body;
  target.dispatchEvent(new KeyboardEvent('keydown', { code, key: keyText, bubbles: true, cancelable: true, ...init }));
}

/**
 * Есть ли фикстура: в релизе её нет намеренно, и проверки, построенные на
 * её метках и поломках, там не проверяются, а не падают.
 */
async function hasFixture(name: string): Promise<boolean> {
  try {
    await fixture({ on: true });
    return true;
  } catch {
    uiLog('info', `плеер: ${name} не проверено — фикстуры видео нет (релизная сборка)`);
    return false;
  }
}

/** Выключить фикстурные поломки и вернуть обычную. */
async function plain(): Promise<void> {
  await fixture({ on: true }).catch(() => undefined);
}

/** Войти в полный экран клавишей F (в тихом прогоне — театр). */
async function enterFull(): Promise<boolean> {
  if (player()?.dataset.playerFullscreen) return true;
  player()?.focus();
  key('KeyF', 'а');
  return waitFor(() => !!player()?.dataset.playerFullscreen, 3_000);
}

/**
 * Выйти из полного экрана и дождаться прежней ширины окна: на Android театр
 * — иммерсивный режим с поворотом в альбомную, и обратный поворот
 * заканчивается позже выхода (`settle`).
 */
async function leaveFull(width = 0): Promise<void> {
  if (player()?.dataset.playerFullscreen) {
    control('fullscreen')?.click();
    await waitFor(() => !player()?.dataset.playerFullscreen, 3_000);
  }
  if (width > 0) await settle(width);
}

/** Плеер в странице рядом с колонкой «Серии» — окно от 1360 (2.5). */
const besideColumn = () => window.innerWidth >= 1360 && !player()?.dataset.playerFullscreen;

/** Своя панель на месте, родных контролов нет, цели не меньше 40 px. */
export async function checkPlayerPanel(open: () => unknown): Promise<void> {
  const width = window.innerWidth;
  if (!(await startAt(open))) return;
  const native = player()?.hasAttribute('data-player-native') ?? true;
  if (native) {
    uiLog('info', 'плеер: на этой платформе родные контролы — своя панель не проверяется');
    video()?.pause();
    await back();
    return;
  }
  const element = video();
  ok(!!element && !element.controls, 'плеер: родных контролов нет — своя панель', 'плеер: у видео включены родные контролы');
  const chrome = player()?.querySelector('.player-chrome');
  ok(!!chrome, 'плеер: панель внутри показанного экрана', 'плеер: панели нет');
  const small = [...(player()?.querySelectorAll<HTMLElement>('.player-button, .player-time') ?? [])]
    .filter((button) => button.getBoundingClientRect().height > 0)
    .filter((button) => button.getBoundingClientRect().height < 39.5)
    .map((button) => button.dataset.playerControl ?? button.className);
  ok(small.length === 0, 'плеер: цели панели не меньше 40 px', `плеер: мелкие цели — ${small.join(', ')}`);
  // Контекстное меню голого видео разворачивает его без надстроек (№42).
  const menu = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
  element?.dispatchEvent(menu);
  ok(menu.defaultPrevented, 'плеер: контекстное меню видео перехвачено', 'плеер: контекстное меню видео не перехвачено — путь в голый полный экран открыт');
  const slider = player()?.querySelector<HTMLElement>('[role="slider"][data-player-timeline]');
  const text = slider?.getAttribute('aria-valuetext') ?? '';
  ok(/ из /.test(text), `плеер: шкала — слайдер «${text}»`, `плеер: у шкалы нет доступного значения («${text}»)`);
  element?.pause();
  // Подпись серии в полном экране — `on-image` над градиентом
  // `image-scrim-soft` на фиксированную высоту (1.2): на белом кадре
  // Lc ≥ 60 при любой высоте окна. Тихий прогон уходит в театр — у него
  // те же правила, что у полного экрана.
  player()?.focus();
  key('KeyF', 'а');
  if (await waitFor(() => !!player()?.dataset.playerFullscreen, 3_000)) {
    player()?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
    await sleep(300);
    const episode = player()?.querySelector<HTMLElement>('.player-top-episode');
    const chrome = player()?.querySelector<HTMLElement>('.player-chrome');
    // Значок озвучки — микрофон, облачко в приложении означает
    // комментарии (2.3). В полном экране кнопка есть всегда.
    const voice = control('voiceover');
    if (voice) {
      const icon = voice.querySelector<SVGElement>('svg')?.dataset.icon ?? '';
      ok(icon === 'microphone', 'плеер: у «Озвучки» значок microphone', `плеер: у «Озвучки» значок «${icon}»`);
    }
    // Громкость — не красная: красная полоса в панели одна, шкала (2.6).
    const range = player()?.querySelector<HTMLInputElement>('.player-volume-range');
    if (range && getComputedStyle(range).display !== 'none') {
      const accent = rgba(getComputedStyle(range).accentColor);
      const want = rgba(getComputedStyle(player()!).getPropertyValue('--on-image'));
      const same = accent.every((value, index) => Math.abs(value - want[index]!) <= (index === 3 ? 0.02 : 1));
      ok(same, 'плеер: ползунок громкости — `on-image`, не красный', `плеер: ползунок громкости — accent-color ${getComputedStyle(range).accentColor}`);
    }
    if (episode && chrome && episode.textContent?.trim()) {
      const lc = lcOnWhite(episode, [chrome]);
      ok(lc >= 60, `плеер: подпись серии в полном экране на белом кадре — Lc ${lc.toFixed(0)} (порог 60)`,
        `плеер: подпись серии в полном экране на белом кадре — Lc ${lc.toFixed(0)} при пороге 60`);
    } else {
      uiLog('info', 'плеер: подписи серии в полном экране нет — контраст не мерился');
    }
  }
  await leaveFull(width);
  await back();
}

/** Автоскрытие: 3 с при игре; держится при наведении, меню и паузе. */
export async function checkPlayerAutohide(open: () => unknown): Promise<void> {
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await back();
    return;
  }
  const chrome = () => player()?.querySelector<HTMLElement>('.player-chrome');
  const shown = () => chrome()?.dataset.playerChrome === 'visible';
  player()?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
  (document.activeElement as HTMLElement | null)?.blur();
  player()?.focus();
  // 3 с автоскрытия, а пока идёт буферизация, панель держится и
  // спрашивает снова раз в секунду (`chrome.rs`, `hide_after`): под
  // нагрузкой полного прогона 5 с не хватало. Ждём 8 и говорим, сколько.
  const started = performance.now();
  const hid = await waitFor(() => !shown(), 8_000);
  const took = ((performance.now() - started) / 1000).toFixed(1);
  const cursor = player() ? getComputedStyle(player()!).cursor : '';
  const buffering = player()?.dataset.playerState ?? '?';
  ok(hid && cursor === 'none', `плеер: панель спряталась при игре за ${took} с, курсор тоже`, `плеер: панель не спряталась за ${took} с (видна ${shown()}, курсор ${cursor}, состояние ${buffering})`);
  player()?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
  ok(await waitFor(shown, 1_000), 'плеер: движение мыши вернуло панель', 'плеер: движение мыши не вернуло панель');
  // После мыши — прежние 3 с, а не пальцевые 5 (`docs/archive/PLAYER-UX.md`, 4.2).
  // Под нагрузкой буферизация держит панель дольше — одна попытка заново.
  // Засчитывается только попытка, в которой плеер всё время играл:
  // буферизация и восстановление держат панель по правилу (`pinned`).
  let mouseLife = 0;
  let clean = false;
  for (let attempt = 0; attempt < 3 && !clean; attempt += 1) {
    await waitFor(() => state() === 'playing', 10_000);
    player()?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true, pointerType: 'mouse' }));
    const from = performance.now();
    let steady = true;
    await waitFor(() => {
      if (state() !== 'playing') steady = false;
      return !shown();
    }, 8_000);
    mouseLife = (performance.now() - from) / 1000;
    clean = steady;
  }
  if (clean) {
    ok(mouseLife >= 2.5 && mouseLife < 4.8, `плеер: после мыши панель живёт ${mouseLife.toFixed(1)} с (3 с)`,
      `плеер: после мыши панель жила ${mouseLife.toFixed(1)} с (ждали около 3)`);
  } else {
    uiLog('info', `плеер: время жизни панели после мыши не мерилось — плеер трижды уходил в буферизацию (${mouseLife.toFixed(1)} с)`);
  }
  player()?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
  await waitFor(shown, 1_000);
  chrome()?.dispatchEvent(new PointerEvent('pointerenter'));
  await sleep(3_600);
  ok(shown(), 'плеер: над панелью она не прячется', 'плеер: панель спряталась под курсором');
  chrome()?.dispatchEvent(new PointerEvent('pointerleave'));
  control('settings')?.click();
  await sleep(3_600);
  ok(shown() && !!player()?.querySelector('[data-player-menu]'), 'плеер: с открытым меню панель видна', 'плеер: меню открыто, а панель спряталась');
  control('settings')?.click();
  video()?.pause();
  await sleep(3_600);
  ok(shown(), 'плеер: на паузе панель видна', 'плеер: на паузе панель спряталась');
  await back();
}

/** Клавиши по `e.code` и только у своего плеера. */
/**
 * Полный экран на Android поворачивает экран в альбомную, а обратный
 * поворот заканчивается позже выхода. Дождаться прежней ширины окна —
 * иначе следующая проверка начнётся посреди поворота.
 */
async function settle(width: number): Promise<void> {
  await waitFor(() => window.innerWidth === width, 8_000);
}

export async function checkPlayerKeys(open: () => unknown): Promise<void> {
  const width = window.innerWidth;
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await back();
    return;
  }
  const element = video()!;
  player()?.focus();
  key('Space', ' ');
  ok(await waitFor(() => element.paused, 2_000), 'плеер: пробел ставит паузу', 'плеер: пробел не поставил паузу');
  const before = element.currentTime;
  key('KeyL', 'д');
  ok(await waitFor(() => element.currentTime >= before + 9, 2_000), 'плеер: L (в русской раскладке «д») — +10 с', `плеер: L не перемотал (${before.toFixed(1)} → ${element.currentTime.toFixed(1)})`);
  // F в русской раскладке приходит как «а» (замер M2).
  key('KeyF', 'а');
  const entered = await waitFor(() => !!player()?.dataset.playerFullscreen, 3_000);
  ok(entered, `плеер: F («а») — полный экран (${player()?.dataset.playerFullscreen})`, 'плеер: F в русской раскладке не включил полный экран');
  if (player()?.dataset.playerFullscreen === 'theatre') {
    key('Escape', 'Escape');
    ok(await waitFor(() => !player()?.dataset.playerFullscreen, 2_000), 'плеер: Esc вывел из театра', 'плеер: Esc не вывел из театра');
  } else if (document.fullscreenElement) {
    await document.exitFullscreen().catch(() => undefined);
  }
  // Фокус вне плеера — клавиши не его.
  (document.activeElement as HTMLElement | null)?.blur();
  document.body.dispatchEvent(new KeyboardEvent('keydown', { code: 'Space', key: ' ', bubbles: true, cancelable: true }));
  await sleep(300);
  ok(element.paused, 'плеер: пробел вне плеера его не трогает', 'плеер: пробел вне плеера запустил видео');
  await back();
  await settle(width);
}

/** Театр: вход, меню видно, Esc по порядку, уход с экрана выводит. */
export async function checkPlayerFullscreen(setView: (view: string) => void, open: () => unknown): Promise<void> {
  const width = window.innerWidth;
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await back();
    return;
  }
  control('fullscreen')?.click();
  const entered = await waitFor(() => !!player()?.dataset.playerFullscreen, 3_000);
  const mode = player()?.dataset.playerFullscreen ?? '';
  ok(entered, `плеер: кнопка полного экрана — режим «${mode}»`, 'плеер: кнопка полного экрана ничего не сделала');
  if (!entered) {
    await back();
    return;
  }
  if (mode === 'theatre') {
    const box = player()!.getBoundingClientRect();
    const covers = box.width >= window.innerWidth - 1 && box.height >= window.innerHeight - 1;
    ok(covers && document.documentElement.hasAttribute('data-player-theatre'),
      `плеер: театр накрывает окно ${Math.round(box.width)}×${Math.round(box.height)}`,
      `плеер: театр ${Math.round(box.width)}×${Math.round(box.height)} при окне ${window.innerWidth}×${window.innerHeight}`);
    control('settings')?.click();
    await sleep(200);
    const menu = player()?.querySelector<HTMLElement>('[data-player-menu]');
    const rect = menu?.getBoundingClientRect();
    const hit = rect ? document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2) : null;
    ok(!!menu && !!hit && menu.contains(hit), 'плеер: меню в театре видно и сверху', 'плеер: меню в театре не видно или перекрыто');
    player()?.focus();
    key('Escape', 'Escape');
    await sleep(150);
    const menuClosed = !player()?.querySelector('[data-player-menu]');
    const stillTheatre = player()?.dataset.playerFullscreen === 'theatre';
    ok(menuClosed && stillTheatre, 'плеер: первый Esc закрыл меню, театр остался', `плеер: Esc — меню закрыто ${menuClosed}, театр ${stillTheatre}`);
  }
  // Уход с экрана выводит из полного экрана.
  const tab = document.querySelector<HTMLElement>('.nav-item[data-tab][aria-current="page"]')?.dataset.tab ?? 'catalog';
  const holder = player();
  setView(tab === 'overview' ? 'catalog' : 'overview');
  // Выход из полного экрана элемента на macOS анимируется около секунды.
  const gone = () => !holder?.dataset.playerFullscreen && !document.documentElement.hasAttribute('data-player-theatre') && !document.fullscreenElement;
  const left = await waitFor(gone, 3_000);
  ok(left, 'плеер: уход с экрана вывел из полного экрана', 'плеер: экран скрыт, а полный экран остался');
  setView(tab);
  await sleep(600);
  await back();
  await settle(width);
}

/** Один релиз в двух вкладках: живых hls.js не больше одного. */
export async function checkPlayerTwoStacks(setView: (view: string) => void, open: () => unknown): Promise<void> {
  const tab = document.querySelector<HTMLElement>('.nav-item[data-tab][aria-current="page"]')?.dataset.tab ?? 'catalog';
  if (!(await startAt(open))) return;
  const first = player();
  const other = tab === 'search' ? 'overview' : 'search';
  setView(other);
  await sleep(600);
  if (!(await startAt(open))) {
    setView(tab);
    return;
  }
  const hiddenVideo = first?.querySelector('video');
  // Без источника: ни `src`, ни `srcObject`, сеть элемента пуста.
  const emptied = !!hiddenVideo && !hiddenVideo.getAttribute('src') && !hiddenVideo.srcObject
    && hiddenVideo.networkState === HTMLMediaElement.NETWORK_EMPTY;
  ok(liveEngines() <= 1 && !!hiddenVideo?.paused && emptied,
    `плеер: два стека — живых hls.js ${liveEngines()}, скрытый на паузе и без источника`,
    `плеер: два стека — живых hls.js ${liveEngines()}, скрытый пауза ${hiddenVideo?.paused}, без источника ${emptied} (сеть ${hiddenVideo?.networkState})`);
  // Пробел и меню — у своей панели; у родных контролов (Windows до
  // этапа W) их нет, и проверять нечего.
  if (player()?.hasAttribute('data-player-native')) {
    await back();
    setView(tab);
    await sleep(600);
    await back();
    return;
  }
  player()?.focus();
  key('Space', ' ');
  await sleep(300);
  ok(!!video()?.paused && first?.dataset.playerState === 'idle', 'плеер: пробел — только у плеера показанного экрана', 'плеер: пробел задел скрытый плеер');
  control('settings')?.click();
  await sleep(150);
  ok(!!player()?.querySelector('[data-player-menu]'), 'плеер: меню открывается во втором стеке', 'плеер: меню второго стека не открылось');
  control('settings')?.click();
  await back();
  setView(tab);
  await sleep(600);
  await back();
}

/**
 * Поверх кадра при опенинге — ничего своего (правка 2026-11-12): ни плашки
 * «Пропустить опенинг», ни отдельной ⏩. Перемотка — только ⏩ в ряду
 * панели (её правило проверяет `checkPlayerSkipButton`): с видимой панелью
 * она там, Fill; панель спряталась — над кадром пусто. Фикстура: опенинг
 * 5–20 с, эндинг 45–58 с.
 */
export async function checkPlayerSkip(open: () => unknown): Promise<void> {
  if (!(await hasFixture('пропуск по меткам'))) return;
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await back();
    return;
  }
  const element = video()!;
  // Только кнопки пропуска: плашка «Продолжить с…» и автопропуск — законные
  // надстройки, и есть они или нет, зависит от истории фикстуры.
  const over = () => [...(player()?.querySelectorAll('[data-skip], [data-skip-solo], .player-skip') ?? [])]
    .map((node) => node.className || node.tagName).join(', ');
  await standAt(6);
  const weight = control('skip')?.querySelector<SVGElement>('svg')?.dataset.weight ?? 'нет';
  const shownOver = over();
  ok(weight === 'fill' && shownOver === '',
    'плеер: в опенинге с панелью — ⏩ в ряду (Fill), поверх кадра ничего',
    `плеер: в опенинге с панелью — ⏩ ${weight}, поверх кадра «${shownOver}»`);
  if (element.paused) await element.play().catch(() => undefined);
  const hidden = await waitFor(() => player()?.querySelector<HTMLElement>('.player-chrome')?.dataset.playerChrome === 'hidden', 8_000);
  const hiddenOver = over();
  const inside = element.currentTime < 20;
  ok(hidden && inside && hiddenOver === '',
    `плеер: в опенинге без панели поверх кадра пусто (${element.currentTime.toFixed(1)} с)`,
    `плеер: в опенинге без панели — панель скрыта ${hidden}, ${element.currentTime.toFixed(1)} с, поверх кадра «${hiddenOver}»`);
  element.pause();
  await back();
}

const currentEpisode = () => Number(screen().querySelector('.episode--current .episode-number')?.textContent ?? 0);

/** Карточка следующей серии: отсчёт, пауза, «Досмотреть титры», автопереход, «Вы ещё смотрите?». */
export async function checkPlayerNext(open: () => unknown): Promise<void> {
  if (!(await hasFixture('карточка следующей серии'))) return;
  await invoke('player_interaction').catch(() => undefined);
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await back();
    return;
  }
  const element = video()!;
  const card = () => player()?.querySelector<HTMLElement>('[data-next-card]');
  element.currentTime = 44;
  const appeared = await waitFor(() => !!card(), 6_000);
  ok(appeared && card()?.dataset.nextCard === 'countdown', `плеер: карточка следующей серии с отсчётом — «${card()?.textContent?.trim().slice(0, 50)}»`, `плеер: карточки нет (${card()?.dataset.nextCard ?? 'нет'})`);
  if (!appeared) {
    await back();
    return;
  }
  element.pause();
  const frozen = card()?.textContent;
  await sleep(2_200);
  ok(card()?.textContent === frozen, 'плеер: пауза держит отсчёт', 'плеер: отсчёт идёт на паузе');
  // Перемотка назад, в середину: отсчёт не должен увести в следующую серию
  // (Nexus 5 поймал: двойное касание с 10 с, а серия сменилась).
  element.currentTime = 10;
  void element.play().catch(() => undefined);
  const cleared = await waitFor(() => !card(), 4_000);
  ok(cleared, 'плеер: перемотка назад, до порога, убрала карточку и отсчёт', `плеер: карточка осталась после перемотки на 10 с (${card()?.dataset.nextCard ?? ''})`);
  element.currentTime = 44;
  const again = await waitFor(() => !!card(), 6_000);
  element.pause();
  ok(again, 'плеер: у порога карточка показалась снова', 'плеер: карточка не вернулась у порога после перемотки назад');
  if (!again) {
    await back();
    return;
  }
  [...(card()?.querySelectorAll('button') ?? [])].find((b) => b.textContent?.includes('Досмотреть'))?.click();
  await sleep(300);
  ok(!card(), 'плеер: «Досмотреть титры» убрала карточку', 'плеер: карточка осталась после «Досмотреть титры»');
  await back();

  // Автопереход: отсчёт доходит до нуля — включается вторая серия.
  if (!(await startAt(open))) return;
  const first = currentEpisode();
  video()!.currentTime = 45;
  const moved = await waitFor(() => currentEpisode() !== first && currentEpisode() > 0, 20_000);
  ok(moved, `плеер: автопереход — серия ${first} → ${currentEpisode()}`, `плеер: автопереход не случился (серия ${currentEpisode()})`);
  video()?.pause();
  await back();

  // Три автоперехода подряд без действий — вместо отсчёта вопрос.
  for (let i = 0; i < 3; i += 1) await invoke('player_autoplayed').catch(() => undefined);
  if (!(await startAt(open))) return;
  video()!.currentTime = 45;
  const asked = await waitFor(() => card()?.dataset.nextCard === 'still', 8_000);
  ok(asked && /ещё смотрите/.test(card()?.textContent ?? ''), 'плеер: после трёх автопереходов — «Вы ещё смотрите?»', `плеер: вопроса нет (${card()?.dataset.nextCard ?? 'карточки нет'})`);
  await invoke('player_interaction').catch(() => undefined);
  video()?.pause();
  await back();
}

/** Два клика по сериям подряд — играет вторая. */
export async function checkPlayerRace(open: () => unknown): Promise<void> {
  if (!(await hasFixture('гонка кликов'))) return;
  await fixture({ on: true, prepareDelayMs: 900 });
  try {
    open();
    await showEpisodes();
    await waitFor(() => screen().querySelectorAll('.episode-open').length > 1, 20_000);
    const rows = screen().querySelectorAll<HTMLElement>('.episode-open');
    rows[0]?.click();
    await sleep(150);
    rows[1]?.click();
    const second = Number(rows[1]?.querySelector('.episode-number')?.textContent ?? rows[1]?.closest('.episode')?.querySelector('.episode-number')?.textContent ?? 0);
    const playing = await waitFor(() => state() === 'playing', 20_000);
    await sleep(1_500);
    ok(playing && currentEpisode() === second && state() === 'playing',
      `плеер: два клика подряд — играет серия ${currentEpisode()}`,
      `плеер: гонка — серия ${currentEpisode()} вместо ${second}, состояние «${state()}»`);
    video()?.pause();
    await back();
  } finally {
    await plain();
  }
}

/** Панели серий и озвучки внутри плеера; смена озвучки держит секунду. */
export async function checkPlayerEpisodes(open: () => unknown): Promise<void> {
  const width = window.innerWidth;
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await back();
    return;
  }
  // Рядом с колонкой «Серии» (от 1360) кнопок в панели нет (2.5): окно
  // открывается там, где кнопка есть, — в полном экране.
  if (besideColumn()) await enterFull();
  control('episodes')?.click();
  const pane = () => player()?.querySelector<HTMLElement>('[data-player-pane]');
  await waitFor(() => !!pane(), 2_000);
  const rows = pane()?.querySelectorAll('.player-pane-row').length ?? 0;
  // При одной колонке список серий — на своей странице, а в герое строка
  // «Серии ›» с их числом: сверяем с ним.
  // В колонке от 1360 у длинных — кусок и «Показать все серии (N)» (F1).
  const entry = screen().querySelector('.release-episodes-entry-value')?.textContent ?? '';
  const more = /\((\d+)\)/.exec(screen().querySelector('.release-episodes-more')?.textContent ?? '')?.[1];
  const listed = Number(more ?? 0)
    || screen().querySelectorAll('.episode-open').length
    || Number(/^(\d+)/.exec(entry.replace(/\s/g, ''))?.[1] ?? 0);
  ok(pane()?.dataset.playerPane === 'episodes' && rows === listed, `плеер: панель серий — ${rows} строк`, `плеер: панель серий — ${rows} строк при ${listed} в списке`);
  // Карточка над кнопками, как ⚙, а не шторка во всю высоту, и серии —
  // сеткой номеров (замечание с Windows, 2026-11-04).
  const box = pane()?.getBoundingClientRect();
  const frame = player()?.getBoundingClientRect();
  const list = pane()?.querySelector('.player-pane-list');
  const columns = list ? getComputedStyle(list).gridTemplateColumns.split(/\s+/).filter(Boolean).length : 0;
  // На узком экране (≤ 520) — нижний лист во всю высоту плеера: карточкой
  // там на список оставалось меньше ряда. Дальше — карточка над кнопками.
  const sheet = window.innerWidth <= 520;
  const card = !!box && !!frame && box.right <= frame.right + 1 && box.left >= frame.left - 1
    && (sheet ? box.height <= frame.height + 1 : box.height < frame.height - 1);
  // Текущая серия — выбранное `accent-surface` и `accent-text`, а не
  // сплошной `accent-solid` главного действия (2.4).
  const current = pane()?.querySelector<HTMLElement>('.player-episode[aria-current="true"]');
  if (current) {
    const style = getComputedStyle(current);
    const host = player()!;
    const same = (a: string, token: string) => {
      const x = rgba(a);
      const y = rgba(getComputedStyle(host).getPropertyValue(token));
      return x.every((value, index) => Math.abs(value - y[index]!) <= (index === 3 ? 0.02 : 1));
    };
    const fine = same(style.backgroundColor, '--accent-surface') && same(style.color, '--accent-text');
    ok(fine, 'плеер: текущая серия в окне «Серии» — accent-surface и accent-text',
      `плеер: текущая серия — фон ${style.backgroundColor}, цвет ${style.color}`);
  }
  ok(card && columns >= 4, `плеер: серии — карточка ${Math.round(box?.width ?? 0)}×${Math.round(box?.height ?? 0)} в плеере ${Math.round(frame?.height ?? 0)} px высотой, сетка в ${columns} колонок`,
    `плеер: серии — не карточка с сеткой (${Math.round(box?.height ?? 0)} из ${Math.round(frame?.height ?? 0)} px, колонок ${columns})`);
  control('episodes')?.click();
  const voiceover = control('voiceover');
  // Значок озвучки не должен повторять громкость (замечание с Windows).
  const glyph = (name: string) => control(name)?.querySelector('svg')?.innerHTML ?? '';
  if (voiceover) {
    ok(glyph('voiceover') !== '' && glyph('voiceover') !== glyph('mute'), 'плеер: у «Озвучки» свой значок, не как у звука', 'плеер: у «Озвучки» значок звука');
  }
  if (!voiceover) {
    uiLog('info', 'плеер: у релиза одна озвучка — смена не проверена');
    video()?.pause();
    await leaveFull(width);
    await back();
    return;
  }
  video()!.currentTime = 30;
  await sleep(500);
  const second = video()!.currentTime;
  voiceover.click();
  await waitFor(() => pane()?.dataset.playerPane === 'voiceover', 2_000);
  const other = pane()?.querySelector<HTMLElement>('.player-pane-row:not([aria-current="true"])');
  const name = other?.querySelector('.player-pane-name')?.textContent ?? '';
  other?.click();
  const switched = await waitFor(() => state() === 'playing' && Math.abs((video()?.currentTime ?? 0) - second) <= 3, 25_000);
  ok(switched, `плеер: озвучка «${name}» — та же серия с ${video()?.currentTime.toFixed(1)} с`, `плеер: смена озвучки — состояние «${state()}», ${video()?.currentTime.toFixed(1)} с вместо ${second.toFixed(1)}`);
  video()?.pause();
  await leaveFull(width);
  await back();
}

/** Смена качества держит позицию и паузу. */
export async function checkPlayerQuality(open: () => unknown): Promise<void> {
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await back();
    return;
  }
  const element = video()!;
  element.currentTime = 25;
  await sleep(600);
  element.pause();
  await sleep(300);
  const second = element.currentTime;
  control('settings')?.click();
  await sleep(150);
  player()?.querySelector<HTMLElement>('[data-quality="360"]')?.click();
  const switched = await waitFor(() => player()?.dataset.playerQuality === '360' && state() === 'paused' && element.readyState >= 1, 15_000);
  const drift = Math.abs(element.currentTime - second);
  ok(switched && drift <= 1 && element.paused, `плеер: качество 360p — та же секунда (${element.currentTime.toFixed(1)}), на паузе`, `плеер: качество — ${player()?.dataset.playerQuality}p, состояние «${state()}», сдвиг ${drift.toFixed(1)} с`);
  await back();
}

/**
 * Качество уровнем мастер-плейлиста (этап 4c, вариант B): переключение без
 * перезагрузки — источник `<video>` тот же, плеер не уходит в загрузку и
 * восстановление, позиция не прыгает назад; «Авто» есть и запоминается.
 */
export async function checkPlayerAutoQuality(open: () => unknown): Promise<void> {
  if (!(await hasFixture('«Авто»'))) return;
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await back();
    return;
  }
  const element = video()!;
  if (player()?.dataset.playerEngine !== 'hls') {
    uiLog('info', `плеер: «Авто» не проверено — движок «${player()?.dataset.playerEngine}», мастер-плейлист только у hls.js`);
    element.pause();
    await back();
    return;
  }
  control('settings')?.click();
  await sleep(150);
  const autoItem = () => player()?.querySelector<HTMLElement>('[data-quality="auto"]');
  ok(!!autoItem(), 'плеер: в меню качества есть «Авто» — варианты выровнены', 'плеер: «Авто» в меню нет — мастер-плейлиста нет');
  if (!autoItem()) {
    element.pause();
    await back();
    return;
  }
  // Цель — не то качество, что играет: иначе переключать нечего.
  await waitFor(() => !!player()?.dataset.playerLevel, 5_000);
  const target = player()?.dataset.playerLevel === '360' ? '720' : '360';
  await sleep(1_000);
  const src = element.currentSrc;
  const from = element.currentTime;
  const seen = new Set<string>();
  let backwards = false;
  let last = from;
  const watch = window.setInterval(() => {
    seen.add(state());
    if (element.currentTime + 0.25 < last) backwards = true;
    last = element.currentTime;
  }, 50);
  player()?.querySelector<HTMLElement>(`[data-quality="${target}"]`)?.click();
  const switched = await waitFor(() => player()?.dataset.playerLevel === target, 20_000);
  window.clearInterval(watch);
  const reloaded = element.currentSrc !== src || seen.has('loading') || seen.has('recovering') || seen.has('resolving');
  ok(
    switched && !reloaded && !backwards,
    `плеер: ${target}p уровнем — без перезагрузки, источник тот же, с ${from.toFixed(1)} до ${element.currentTime.toFixed(1)} с без рывка назад`,
    `плеер: ${target}p уровнем — уровень ${player()?.dataset.playerLevel ?? '—'}, состояния [${[...seen].join(', ')}], источник ${element.currentSrc === src ? 'тот же' : 'новый'}, рывок назад ${backwards}`,
  );

  control('settings')?.click();
  await sleep(150);
  autoItem()?.click();
  const auto = await waitFor(() => player()?.hasAttribute('data-player-auto') ?? false, 3_000);
  await sleep(300);
  const saved = (await invoke<{ settings: { auto_quality: boolean } }>('player_setup')).settings.auto_quality;
  ok(auto && saved && element.currentSrc === src, 'плеер: «Авто» включено без перезагрузки и запомнено', `плеер: «Авто» — метка ${auto}, в настройках ${saved}`);

  // Обратно к выбранному качеству: «Авто» выключается и тоже запоминается.
  control('settings')?.click();
  await sleep(150);
  player()?.querySelector<HTMLElement>('[data-quality="720"]')?.click();
  await sleep(300);
  const restored = !(await invoke<{ settings: { auto_quality: boolean } }>('player_setup')).settings.auto_quality;
  ok(restored && !player()?.hasAttribute('data-player-auto'), 'плеер: выбор 720p снимает «Авто»', 'плеер: после выбора 720p «Авто» осталось');
  element.pause();
  await back();
}

interface Settings {
  rate: number;
  autoplay_next: boolean;
  auto_skip: boolean;
  engine: string;
  auto_quality: boolean;
}
const playerSettings = async (): Promise<Settings> => (await invoke<{ settings: Settings }>('player_setup')).settings;

/**
 * Автопропуск (№15, этап 4e): вошли в опенинг — плашка с «Отменой», через
 * 2 с прыжок за него; «Отмена» запрещает автопропуск до конца серии.
 * Опенинг фикстуры — 5–20 с; в него надо **доиграть**, а не перемотать:
 * ручная перемотка внутрь сама запрещает автопропуск.
 */
export async function checkPlayerAutoSkip(open: () => unknown): Promise<void> {
  if (!(await hasFixture('автопропуск'))) return;
  const original = await playerSettings();
  await invoke('set_player_settings', { settings: { ...original, auto_skip: true } });
  const plaque = () => player()?.querySelector<HTMLElement>('[data-autoskip]');
  try {
    // 1. Доиграли до опенинга — плашка, потом прыжок.
    if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) return;
    const element = video()!;
    element.currentTime = 3;
    const shown = await waitFor(() => plaque()?.dataset.autoskip === 'opening', 6_000);
    const at = element.currentTime;
    ok(shown, `плеер: автопропуск — плашка с «Отменой» на ${at.toFixed(1)} с`, `плеер: в опенинге нет плашки автопропуска (${element.currentTime.toFixed(1)} с)`);
    const jumped = await waitFor(() => element.currentTime >= 20, 4_000);
    ok(jumped && !plaque(), `плеер: через 2 с — прыжок за опенинг (${element.currentTime.toFixed(1)} с)`, `плеер: автопропуск не прыгнул (${element.currentTime.toFixed(1)} с)`);
    element.pause();
    await back();

    // 2. «Отмена» — остаёмся в опенинге, плашка больше не приходит.
    if (!(await startAt(open))) return;
    const again = video()!;
    again.currentTime = 3;
    if (await waitFor(() => !!plaque(), 6_000)) {
      player()?.querySelector<HTMLElement>('[data-autoskip-cancel]')?.click();
      await sleep(3_000);
      const stayed = again.currentTime < 20 && again.currentTime > 6 && !plaque();
      ok(stayed, `плеер: «Отмена» — опенинг играет дальше (${again.currentTime.toFixed(1)} с), плашки нет`, `плеер: после «Отмены» — ${again.currentTime.toFixed(1)} с, плашка ${!!plaque()}`);
    } else {
      uiLog('error', 'FAIL плеер: для «Отмены» плашка не появилась');
    }
    again.pause();
    await back();

    // 3. Ручная перемотка внутрь опенинга — плашки нет.
    if (!(await startAt(open))) return;
    const third = video()!;
    third.pause();
    player()?.focus();
    key('Digit2', '2'); // 20 % от 60 с — 12 с, внутри опенинга
    await waitFor(() => third.currentTime > 11, 2_000);
    await third.play().catch(() => undefined);
    const quiet = !(await waitFor(() => !!plaque(), 2_500));
    ok(quiet, 'плеер: перемотка внутрь опенинга — автопропуск молчит', 'плеер: перемотали внутрь опенинга, а плашка пришла');
    third.pause();
    await back();
  } finally {
    await invoke('set_player_settings', { settings: original });
  }
}

/** Покадрово, справка «?», масштаб (№39, №40, этап 4e). */
export async function checkPlayerExtras(open: () => unknown): Promise<void> {
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await back();
    return;
  }
  const element = video()!;
  player()?.focus();
  const before = element.currentTime;
  key('Period', '.');
  await waitFor(() => element.paused && Math.abs(element.currentTime - before) > 0.01, 2_000);
  const step = element.currentTime - before;
  ok(element.paused && step > 0.02 && step < 0.1, `плеер: «.» — пауза и кадр вперёд (+${step.toFixed(3)} с)`, `плеер: «.» — пауза ${element.paused}, шаг ${step.toFixed(3)} с`);
  const mid = element.currentTime;
  key('Comma', 'б');
  await waitFor(() => element.currentTime < mid - 0.01, 2_000);
  ok(element.currentTime < mid, 'плеер: «,» («б») — кадр назад', `плеер: «,» не сдвинул назад (${mid.toFixed(3)} → ${element.currentTime.toFixed(3)})`);

  key('Slash', ',', { shiftKey: true });
  const help = await waitFor(() => !!player()?.querySelector('[data-player-pane="help"]'), 2_000);
  const rows = player()?.querySelectorAll('[data-player-pane="help"] .player-help-row').length ?? 0;
  ok(help && rows >= 10, `плеер: «?» — справка по клавишам (${rows} строк)`, `плеер: «?» — справки нет (${rows} строк)`);
  key('Escape', 'Escape');
  ok(await waitFor(() => !player()?.querySelector('[data-player-pane]'), 2_000), 'плеер: Esc закрыл справку', 'плеер: Esc не закрыл справку');

  control('settings')?.click();
  await sleep(150);
  player()?.querySelector<HTMLElement>('[data-fit="cover"]')?.click();
  await sleep(100);
  const fit = getComputedStyle(element).objectFit;
  ok(player()?.dataset.playerFit === 'cover' && fit === 'cover', 'плеер: масштаб «Заполнить» — object-fit: cover', `плеер: масштаб — ${player()?.dataset.playerFit}, object-fit ${fit}`);
  player()?.querySelector<HTMLElement>('[data-fit="contain"]')?.click();
  key('Escape', 'Escape');
  // Строка S в справке называет оба действия и шаг из настроек (1.3).
  key('Slash', ',', { shiftKey: true });
  await waitFor(() => !!player()?.querySelector('[data-player-pane="help"]'), 2_000);
  const sRow = [...(player()?.querySelectorAll<HTMLElement>('.player-help-row') ?? [])]
    .find((row) => row.querySelector('.player-help-keys')?.textContent?.trim() === 'S');
  const sText = sRow?.querySelector('.player-pane-name')?.textContent?.trim() ?? '';
  ok(/^Пропустить опенинг или вперёд на \d+ с$/.test(sText), `плеер: справка — S «${sText}»`, `плеер: справка — у S «${sText}»`);
  key('Escape', 'Escape');
  await waitFor(() => !player()?.querySelector('[data-player-pane]'), 2_000);
  await extrasAbovePanel();
  await back();
}

/**
 * Надстройки лежат над панелью (1.1): в полном экране панель накрывает весь
 * кадр, и карточка следующей серии под её градиентом выглядела выключенной.
 * Порядок слоёв меряется так: панели на миг возвращается `pointer-events`,
 * и `elementFromPoint` в центре карточки обязан вернуть карточку, а не
 * панель. Сам контейнер надстроек щелчки не ловит — шкала под ним
 * нажимается.
 */
async function extrasAbovePanel(): Promise<void> {
  if (!(await hasFixture('надстройки над панелью'))) return;
  const width = window.innerWidth;
  const element = video();
  if (!element) return;
  const card = () => player()?.querySelector<HTMLElement>('[data-next-card]');
  element.currentTime = 44;
  void element.play().catch(() => undefined);
  const shown = await waitFor(() => !!card(), 6_000);
  element.pause();
  if (!shown) {
    ok(false, '', 'плеер: надстройки над панелью — карточка следующей серии не появилась');
    return;
  }
  player()?.focus();
  key('KeyF', 'а');
  await waitFor(() => !!player()?.dataset.playerFullscreen, 3_000);
  player()?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
  await sleep(300);
  const chrome = player()?.querySelector<HTMLElement>('.player-chrome');
  const extras = player()?.querySelector<HTMLElement>('.player-extras');
  const box = card()!.getBoundingClientRect();
  const was = chrome?.style.pointerEvents ?? '';
  if (chrome) chrome.style.pointerEvents = 'auto';
  const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
  if (chrome) chrome.style.pointerEvents = was;
  const onTop = !!hit && !!card()?.contains(hit);
  const visible = chrome?.dataset.playerChrome === 'visible';
  let opacity = 1;
  for (let node: Element | null = card()!; node && node !== player(); node = node.parentElement) {
    opacity *= Number(getComputedStyle(node).opacity);
  }
  const passThrough = !!extras && getComputedStyle(extras).pointerEvents === 'none'
    && getComputedStyle(card()!).pointerEvents !== 'none';
  ok(onTop && visible && opacity === 1 && passThrough,
    'плеер: карточка следующей серии над панелью — сверху при видимой панели, прозрачность 1, контейнер щелчки пропускает',
    `плеер: карточка под панелью — сверху ${onTop} (${hit ? (hit as HTMLElement).className : 'ничего'}), панель видна ${visible}, прозрачность ${opacity}, контейнер пропускает щелчки ${passThrough}`);
  await leaveFull(width);
}

/**
 * Старт следующей серии (№38, DoD 4e): ссылку следующей ядро разматывает
 * заранее, и медиана пяти стартов по Shift+N на фикстуре — не больше 1 с.
 */
export async function checkPlayerNextStart(open: () => unknown): Promise<void> {
  if (!(await hasFixture('старт следующей серии'))) return;
  await nextStart(open, false);
}

/**
 * То же на живом kodik (`--live`, хвост этапа 4e): размотка настоящая,
 * сегменты идут с CDN через прокси, грани CDN капризны (docs/API.md).
 * Порог — `LIVE_NEXT_START_MS`, замер — в docs/PLAYER.md.
 */
export async function checkPlayerNextStartLive(open: () => unknown): Promise<void> {
  await fixture({ on: false }).catch(() => undefined);
  await nextStart(open, true);
}

/** Живой порог старта следующей серии: медиана из 5 по Shift+N. */
const LIVE_NEXT_START_MS = 3_000;

async function nextStart(open: () => unknown, live: boolean): Promise<void> {
  const wait = live ? 20_000 : 10_000;
  const before = callCounts();
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await back();
    return;
  }
  // На живом прогоне ссылку уже размотал `checkPlayerLive` — нового
  // вызова может не быть; предзагрузку проверяет фикстурный вариант.
  if (!live) {
    const prefetched = await waitFor(() => callsSince(before, 'prefetch_playback') > 0, 5_000);
    ok(prefetched, 'плеер: ссылку следующей серии ядро разматывает заранее', 'плеер: предзагрузки следующей серии не было');
  }
  const starts: number[] = [];
  const position = () => player()?.dataset.playerPosition ?? '';
  for (let round = 0; round < 5; round += 1) {
    // Соседи серии приходят от ядра после старта: без них Shift+N некуда.
    await waitFor(() => !!player()?.querySelector('[data-player-control="next"]:not([disabled])'), 5_000);
    player()?.focus();
    const was = position();
    const from = performance.now();
    key('KeyN', 'N', { shiftKey: true });
    // Новая серия — по смене номера в разметке, потом — пошла.
    const changed = await waitFor(() => position() !== was, 5_000);
    const playing = changed && (await waitFor(() => state() === 'playing' && (video()?.currentTime ?? 0) > 0.05, wait));
    if (!playing) break;
    starts.push(performance.now() - from);
    player()?.focus();
    const next = position();
    key('KeyP', 'P', { shiftKey: true });
    await waitFor(() => position() !== next, 5_000);
    await waitFor(() => state() === 'playing' && (video()?.currentTime ?? 0) > 0.05, wait);
  }
  starts.sort((a, b) => a - b);
  const median = starts[Math.floor(starts.length / 2)] ?? Infinity;
  const list = starts.map(Math.round).join(', ');
  if (live) {
    uiLog('info', `замер: старт следующей серии, живой kodik — медиана ${Math.round(median)} мс из ${starts.length} (${list})`);
    ok(
      starts.length === 5 && median <= LIVE_NEXT_START_MS,
      `плеер: старт следующей серии на живом kodik — медиана ${Math.round(median)} мс (порог ${LIVE_NEXT_START_MS})`,
      `плеер: старт следующей серии на живом kodik — ${starts.length} из 5, медиана ${Math.round(median)} мс (порог ${LIVE_NEXT_START_MS})`,
    );
    video()?.pause();
    await back();
    return;
  }
  // DoD этапа 4e — 1 с на фикстуре на десктопе. Эмулятор — не телефон:
  // там это замер в отчёт, а не порог (§8, этап 3).
  if (/Android/.test(navigator.userAgent)) {
    uiLog('info', `замер: старт следующей серии на Android — медиана ${Math.round(median)} мс из ${starts.length} (${starts.map(Math.round).join(', ')})`);
    video()?.pause();
    await back();
    return;
  }
  ok(
    starts.length === 5 && median <= 1_000,
    `плеер: старт следующей серии — медиана ${Math.round(median)} мс из 5 (${starts.map(Math.round).join(', ')})`,
    `плеер: старт следующей серии — ${starts.length} из 5, медиана ${Math.round(median)} мс`,
  );
  video()?.pause();
  await back();
}

/**
 * Media Session вебвью (№35, этап 4d): пока играет — метаданные серии и
 * «playing», ушли с экрана — сессия отпущена. Что ОС её видит и клавиши
 * доходят (замер M5), проверяет человек: `--manual=panel`.
 */
export async function checkPlayerSession(open: () => unknown): Promise<void> {
  const session = (navigator as unknown as { mediaSession?: { metadata: { title: string; artist: string } | null; playbackState: string } }).mediaSession;
  if (!session || /Android/.test(navigator.userAgent)) {
    uiLog('info', 'плеер: Media Session вебвью не проверена — её нет, сессию держит хозяин');
    return;
  }
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await back();
    return;
  }
  const set = await waitFor(() => !!session.metadata?.title && session.playbackState === 'playing', 3_000);
  ok(set, `плеер: Media Session — «${session.metadata?.title}», «${session.metadata?.artist}», ${session.playbackState}`,
    `плеер: Media Session — метаданные ${JSON.stringify(session.metadata?.title ?? null)}, состояние ${session.playbackState}`);
  // Замер M5 (`SMOKE_QUERY=mediakeys=1`): медиаклавишу ⏯ нажимает человек
  // или шлёт скрипт замера, увидев эту строку в логе.
  if (new URLSearchParams(location.search).get('mediakeys') === '1') {
    uiLog('info', 'замер M5: жду медиаклавишу ⏯');
    const byKey = await waitFor(() => !!video()?.paused, 20_000);
    uiLog('info', `замер M5: медиаклавиша ⏯ ${byKey ? 'дошла до плеера — пауза' : 'не дошла за 20 с'}`);
    ok(byKey, 'плеер: медиаклавиша ⏯ дошла через Media Session (замер M5)', 'плеер: медиаклавиша ⏯ не дошла (замер M5)');
  }
  video()?.pause();
  ok(await waitFor(() => session.playbackState === 'paused', 2_000), 'плеер: Media Session — пауза видна системе', `плеер: после паузы состояние ${session.playbackState}`);
  await back();
  // Состояние WebKit после снятия может вернуть «paused» сам — без
  // метаданных и обработчиков «Сейчас играет» нас всё равно не покажет.
  const released = await waitFor(() => session.metadata === null, 3_000);
  ok(released, `плеер: ушли с экрана — сессия отпущена (состояние «${session.playbackState}»)`, `плеер: после ухода метаданные ${JSON.stringify(session.metadata?.title ?? null)}`);
}

/** Ожидание сегмента — крутилка через полсекунды и уходит, когда поехало. */
export async function checkPlayerBuffering(open: () => unknown): Promise<void> {
  if (!(await hasFixture('буферизация'))) return;
  // Задержка — до старта: с мастер-плейлистом у уровней есть битрейт, и
  // hls.js растягивает буфер до 120 с — вся фикстура (60 с) успела бы
  // загрузиться за секунду, и ждать было бы нечего.
  await fixture({ on: true, segmentDelayMs: 3_000 });
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await plain();
    await back();
    return;
  }
  try {
    video()!.currentTime = 50;
    const spun = await waitFor(() => !!player()?.querySelector('[data-player-buffering]'), 4_000);
    ok(spun, 'плеер: ожидание сегмента — крутилка', 'плеер: ждём сегмент, а крутилки нет');
    const gone = await waitFor(() => !player()?.querySelector('[data-player-buffering]') && state() === 'playing', 15_000);
    ok(gone, 'плеер: сегмент пришёл — крутилка ушла', `плеер: крутилка осталась (состояние «${state()}»)`);
  } finally {
    await plain();
  }
  video()?.pause();
  await back();
}

/** «Нет сети» поверх видео и продолжение, когда сеть вернулась. */
export async function checkPlayerOffline(
  setView: (view: string) => void,
  open: () => unknown,
  openOther?: () => unknown,
): Promise<void> {
  // Выключатель сети, как и фикстура, есть только у отладочной сборки.
  if (!(await hasFixture('«нет сети»'))) return;
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await back();
    return;
  }
  const pull = (window as unknown as { __anixPull?: (distance: number) => string }).__anixPull;
  const tab = document.querySelector<HTMLElement>('.nav-item[data-tab][aria-current="page"]')?.dataset.tab ?? 'catalog';
  try {
    await invoke('simulate_offline', { on: true });
    // Обрыв замечает любой запрос API — его делает обновление «Обзора».
    setView('overview');
    await sleep(500);
    // На Android «Обзор» иногда ещё не готов к подтягиванию — повторяем,
    // пока плашка каркаса не скажет, что связи нет.
    let pulled = '';
    for (let attempt = 0; attempt < 3; attempt += 1) {
      pulled = pull?.(160) ?? 'нет __anixPull';
      if (await waitFor(() => !!document.querySelector('.connection-bar'), 5_000)) break;
      await sleep(1_000);
    }
    setView(tab);
    if (!document.querySelector('.connection-bar')) {
      // Запасной путь — любой запрос к API через фронт: открыть поверх
      // экрана с плеером релиз, которого нет в кэше, и вернуться.
      uiLog('info', `плеер: подтягивание «Обзора» не дошло до API (${pulled}) — открываю другой релиз`);
      await sleep(300);
      openOther?.();
      await waitFor(() => !!document.querySelector('.connection-bar'), 8_000);
      await back();
    }
    const badge = await waitFor(() => !!player()?.querySelector('[data-player-offline]'), 8_000);
    ok(badge, 'плеер: без сети — плашка поверх видео', 'плеер: сети нет, а плашки нет');
  } finally {
    await invoke('simulate_offline', { on: false }).catch(() => undefined);
  }
  document.querySelector<HTMLElement>('.connection-bar button')?.click();
  const back_ = await waitFor(() => !player()?.querySelector('[data-player-offline]'), 10_000);
  ok(back_, 'плеер: сеть вернулась — плашка ушла', 'плеер: сеть вернулась, а плашка висит');
  video()?.pause();
  await back();
}

/**
 * «Продолжить просмотр» в «Обзоре»: при недосмотренной серии полка есть, а
 * карточка открывает релиз и сразу запускает ту самую серию
 * (`open_release_resume`).
 *
 * Это проверка **только полки**. Прогресс она готовит сама и всегда
 * (CLAUDE.md, «Настройки и загрузки прогона — свои»): полка зависела от
 * того, на какой секунде оставили фикстуру предыдущие проверки и что
 * накопилось в `target/smoke-config`. Связку «плеер записал прогресс →
 * запись есть в `continue_watching`» она поэтому не доказывает — её держит
 * `checkPlayerProgress` (пауза на 36-й секунде и уход с экрана, обе записи
 * читаются из ядра); сломайся запись в плеере — упадёт та, а не эта.
 */
export async function checkPlayerContinueShelf(
  setView: (view: string) => void,
  releaseId?: number,
): Promise<void> {
  if (!(await hasFixture('«Продолжить просмотр»'))) return;
  if (releaseId === undefined) {
    uiLog('info', '«Продолжить просмотр» не проверено: релиз для подготовки прогресса не передан');
    return;
  }
  // 25-я секунда — внутри 60-секундной фикстуры.
  const voiceover = (await bridge.voiceovers(releaseId).catch(() => []))[0];
  const source = voiceover ? (await bridge.sources(releaseId, voiceover.id).catch(() => []))[0] : undefined;
  if (!voiceover || !source) {
    uiLog('info', '«Продолжить просмотр» не проверено: у релиза нет озвучки или источника — прогресс не подготовить');
    return;
  }
  await bridge.setWatchProgress(releaseId, source.id, 1, voiceover.id, 25, 60, 'самопроверка', null);
  const seeded = (await bridge.continueWatching(50).catch(() => [])).some((item) => item.release_id === releaseId);
  if (!seeded) {
    uiLog('error', 'FAIL «Продолжить просмотр»: записанный прогресс (25 с из 60) не появился в `continue_watching`');
    return;
  }
  try {
    // Полка перечитывается при показе «Обзора»: уходим с него и возвращаемся.
    setView('catalog');
    await sleep(300);
    setView('overview');
    await sleep(600);
    const shown = await waitFor(() => !!screen().querySelector('.resume-card'), 8_000);
    if (!shown) {
      uiLog('error', 'FAIL «Продолжить просмотр»: полки нет, хотя недосмотренная серия в ядре есть');
      return;
    }
    const card = screen().querySelector<HTMLElement>('.resume-card')!;
    const note = card.querySelector('.resume-card-note')?.textContent ?? '';
    const want = note.match(/^(\d+) серия/)?.[1] ?? '';
    card.click();
    const playing = await waitFor(
      () => state() === 'playing' && (video()?.currentTime ?? 0) > 0.3,
      25_000,
    );
    const position = player()?.dataset.playerPosition ?? '';
    ok(playing && position === want,
      `«Продолжить просмотр» (прогресс подготовлен проверкой): карточка «${note}» открыла релиз и запустила ${position} серию`,
      `«Продолжить просмотр»: ждали ${want} серию, плеер — «${state()}», серия ${position || 'нет'}`);
    video()?.pause();
    await back();
  } finally {
    // Прибираемся: подготовленный прогресс прогон за собой не оставляет.
    await sleep(300);
    await bridge.setWatchProgress(releaseId, source.id, 1, voiceover.id, 0, null, 'самопроверка', null)
      .catch(() => undefined);
  }
}

/**
 * Скорость и настройки — две разные кнопки и на компьютере: ⚙ не несёт
 * скоростей, «1×» открывает меню только со скоростью, и вместе они не
 * открываются (замечание владельца с компьютера, 2026-11-08).
 */
export async function checkPlayerSpeedSplit(open: () => unknown): Promise<void> {
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await back();
    return;
  }
  player()?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
  await sleep(200);
  const menu = () => player()?.querySelector<HTMLElement>('[data-player-menu]');
  control('settings')?.click();
  await sleep(200);
  const settingsRates = menu()?.querySelectorAll('[data-rate]').length ?? -1;
  const settingsMode = menu()?.dataset.playerMenu ?? 'нет';
  ok(!!menu() && settingsRates === 0 && settingsMode === '',
    'плеер: в ⚙ нет скоростей',
    `плеер: ⚙ — меню ${!!menu()}, скоростей в нём ${settingsRates}, режим «${settingsMode}»`);
  control('speed')?.click();
  await sleep(200);
  const speedOnly = menu()?.dataset.playerMenu === 'speed'
    && (menu()?.querySelectorAll('[data-rate]').length ?? 0) > 0
    && !menu()?.querySelector('[data-quality], [data-fit], [data-menu-autoskip]');
  const menus = player()?.querySelectorAll('[data-player-menu]').length ?? 0;
  ok(speedOnly && menus === 1,
    'плеер: «1×» открывает только скорость, меню одно',
    `плеер: «1×» — только скорость ${speedOnly}, меню открыто ${menus}`);
  control('speed')?.click();
  await sleep(200);
  ok(!menu(), 'плеер: повторное «1×» закрывает меню', 'плеер: повторное «1×» меню не закрыло');
  video()?.pause();
  await back();
}

/**
 * Все окна плеера — одно устройство (замечание владельца, 2026-11-08):
 * открыто одно за раз, у каждого шапка «название и ✕», одна ширина, один
 * угол, один фон; пока окно открыто, плашек угла не видно; ✕ закрывает.
 * Окна открываются по очереди, не закрывая прежнее, — так и ловится
 * наложение.
 */
export async function checkPlayerPanels(open: () => unknown): Promise<void> {
  const width = window.innerWidth;
  if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
    await back();
    return;
  }
  // «Озвучка» и «Серии» не дублируют колонку справа (2.5): плеер в
  // странице рядом с ней (от 1360) — кнопок нет; в полном экране — есть;
  // в одну колонку (< 1360) — есть.
  await columnsDedupe();
  await enterFull();
  const panels = () => [...(player()?.querySelectorAll<HTMLElement>('[data-player-menu], [data-player-pane]') ?? [])];
  const openers: [string, () => void][] = [
    ['настройки', () => control('settings')?.click()],
    ['скорость', () => control('speed')?.click()],
    ['серии', () => control('episodes')?.click()],
    ['озвучка', () => control('voiceover')?.click()],
    ['справка', () => {
      player()?.focus();
      player()?.dispatchEvent(new KeyboardEvent('keydown', { key: '?', code: 'Slash', shiftKey: true, bubbles: true }));
    }],
  ];
  type Frame = { width: number; right: number; bottom: number; background: string; radius: string };
  let first: Frame | null = null;
  for (const [name, openIt] of openers) {
    player()?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
    await sleep(150);
    if (name === 'озвучка' && !control('voiceover')) {
      uiLog('info', 'плеер: окно озвучки не проверено — у релиза одна озвучка');
      continue;
    }
    openIt();
    await sleep(250);
    const list = panels();
    const panel = list[0];
    if (list.length !== 1 || !panel) {
      ok(false, '', `плеер: окно «${name}» — открыто окон ${list.length}`);
      continue;
    }
    const title = panel.querySelector('.player-pane-head .player-pane-title')?.textContent?.trim() ?? '';
    const close = !!panel.querySelector('.player-pane-head [data-player-close]');
    const box = panel.getBoundingClientRect();
    const frame = player()!.getBoundingClientRect();
    const style = getComputedStyle(panel);
    const now: Frame = {
      width: Math.round(box.width),
      right: Math.round(frame.right - box.right),
      bottom: Math.round(frame.bottom - box.bottom),
      background: style.backgroundColor,
      radius: style.borderTopLeftRadius,
    };
    first ??= now;
    const same = now.width === first.width && now.right === first.right && now.bottom === first.bottom
      && now.background === first.background && now.radius === first.radius;
    const extras = player()?.querySelector<HTMLElement>('.player-extras');
    const extrasHidden = !extras || getComputedStyle(extras).display === 'none';
    ok(!!title && close && same && extrasHidden,
      `плеер: окно «${title}» — одно, шапка с ✕, рамка как у первого (${now.width} px, угол ${now.right}/${now.bottom})`,
      `плеер: окно «${name}» — заголовок «${title}», ✕ ${close}, рамка ${JSON.stringify(now)} при первой ${JSON.stringify(first)}, плашки угла скрыты ${extrasHidden}`);
  }
  panels()[0]?.querySelector<HTMLElement>('[data-player-close]')?.click();
  await sleep(200);
  ok(panels().length === 0, 'плеер: ✕ закрывает окно', `плеер: после ✕ открыто окон ${panels().length}`);
  video()?.pause();
  await leaveFull(width);
  await back();
}

/** 2.5: где в панели есть «Озвучка» и «Серии». */
async function columnsDedupe(): Promise<void> {
  const present = () => ['voiceover', 'episodes'].filter((name) => !!control(name));
  if (window.innerWidth <= 719) {
    uiLog('info', 'плеер: «Озвучка» и «Серии» рядом с колонкой не проверены — окно телефона');
    return;
  }
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const said: string[] = [];
  const problems: string[] = [];
  try {
    await resizeTo(window_, 1440, 900);
    await sleep(400);
    player()?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
    const beside = present();
    (beside.length === 0 ? said : problems).push(`1440 в странице: [${beside.join(', ')}]`);
    await enterFull();
    await sleep(200);
    const full = present();
    (full.includes('episodes') ? said : problems).push(`1440 в полном экране: [${full.join(', ')}]`);
    await leaveFull();
    await resizeTo(window_, 1100, 800);
    await sleep(400);
    const narrow = present();
    (narrow.includes('episodes') ? said : problems).push(`1100 в странице: [${narrow.join(', ')}]`);
  } finally {
    await resizeTo(window_, original.width, original.height);
    await sleep(300);
  }
  ok(problems.length === 0, `плеер: «Озвучка» и «Серии» не дублируют колонку — ${said.join('; ')}`,
    `плеер: «Озвучка» и «Серии» рядом с колонкой — ${problems.join('; ')}`);
}

/**
 * Плеер уничтожен с запущенными таймерами (автоскрытие, сторожа) — таймеры
 * обязаны сняться вместе с ним. Без `Drop` у `Timer` замыкание
 * освобождалось, а `setTimeout`/`setInterval` срабатывал по нему:
 * «closure invoked recursively or after being dropped» (плавала в полном
 * прогоне после возврата сети). Здесь — нарочно и детерминированно.
 */
export async function checkPlayerDisposeTimers(open: () => unknown): Promise<void> {
  const caught: string[] = [];
  const listen = (event: ErrorEvent): void => {
    if (/closure invoked|after being dropped/i.test(event.message)) caught.push(event.message);
  };
  window.addEventListener('error', listen);
  const leave = async (): Promise<boolean> => {
    for (let step = 0; step < 3 && screen().querySelector('.release'); step += 1) {
      document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
      await sleep(300);
    }
    return !screen().querySelector('.release');
  };
  const original = await playerSettings();
  const plaque = () => player()?.querySelector<HTMLElement>('[data-autoskip]');
  try {
    // 1. Автоскрытие: тронуть панель — таймер на 3 с — и сразу уйти.
    if (!(await startAt(open))) return;
    player()?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
    const goneHide = await leave();
    // 2. Автопропуск: плашка в опенинге — таймер прыжка на 2 с — и сразу
    // уйти. Его `dispose` не снимал вовсе.
    let armed = false;
    if (await hasFixture('уничтожение с таймером автопропуска')) {
      await invoke('set_player_settings', { settings: { ...original, auto_skip: true } });
      if (await startAt(open)) {
        const element = video()!;
        element.currentTime = 3;
        armed = await waitFor(() => plaque()?.dataset.autoskip === 'opening', 6_000);
      }
    }
    const goneSkip = await leave();
    await sleep(5_000);
    ok(
      goneHide && goneSkip && caught.length === 0,
      `плеер: уничтожен с запущенными таймерами (автоскрытие, автопропуск ${armed ? 'взведён' : 'не взвёлся'}) — ни один не выстрелил по освобождённому замыканию`,
      `плеер: после уничтожения — релиз ушёл ${goneHide}/${goneSkip}, автопропуск ${armed}, ошибок замыкания ${caught.length}: ${caught[0] ?? ''}`,
    );
  } finally {
    window.removeEventListener('error', listen);
    await invoke('set_player_settings', { settings: original });
  }
}

// ── правки плеера (`docs/archive/PLAYER-UX.md`, 2026-11-12) ──

/** Делит строку по запятым верхнего уровня — вне скобок. */
function splitTop(text: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let start = 0;
  for (let index = 0; index < text.length; index += 1) {
    const char = text[index];
    if (char === '(') depth += 1;
    else if (char === ')') depth -= 1;
    else if (char === ',' && depth === 0) {
      parts.push(text.slice(start, index).trim());
      start = index + 1;
    }
  }
  parts.push(text.slice(start).trim());
  return parts.filter(Boolean);
}

/**
 * Цвет вертикального `linear-gradient` на высоте `y` (координата окна) в
 * рамке `box`. Понимает то, что пишет плеер: направление `to top` / `to
 * bottom` (по умолчанию), остановки цветом с позицией в px или % или без
 * неё. Цвет интерполируется в предумноженном виде, как у CSS.
 */
function gradientAt(gradient: string, box: DOMRect, y: number): Rgba {
  const inner = gradient.slice(gradient.indexOf('(') + 1, gradient.lastIndexOf(')'));
  const args = splitTop(inner);
  let up = false;
  if (args[0]?.startsWith('to ')) {
    up = args[0] === 'to top';
    args.shift();
  } else if (/deg$/.test(args[0] ?? '')) {
    up = parseFloat(args[0] ?? '180') === 0;
    args.shift();
  }
  const length = box.height;
  const offset = up ? box.bottom - y : y - box.top;
  const stops = args.map((arg, index) => {
    const close = arg.lastIndexOf(')');
    const colorText = close >= 0 ? arg.slice(0, close + 1) : arg.split(/\s+/)[0] ?? '';
    const rest = arg.slice(colorText.length).trim();
    let at = index === 0 ? 0 : index === args.length - 1 ? length : NaN;
    if (rest.endsWith('px')) at = parseFloat(rest);
    else if (rest.endsWith('%')) at = (parseFloat(rest) / 100) * length;
    return { color: rgba(colorText), at };
  });
  const premul = ([r, g, b, a]: Rgba): Rgba => [r * a, g * a, b * a, a];
  const unpremul = ([r, g, b, a]: Rgba): Rgba => (a > 0 ? [r / a, g / a, b / a, a] : [0, 0, 0, 0]);
  const first = stops[0];
  const last = stops[stops.length - 1];
  if (!first || !last) return [0, 0, 0, 0];
  if (offset <= first.at) return first.color;
  if (offset >= last.at) return last.color;
  for (let index = 1; index < stops.length; index += 1) {
    const from = stops[index - 1]!;
    const to = stops[index]!;
    if (offset <= to.at) {
      const share = to.at > from.at ? (offset - from.at) / (to.at - from.at) : 1;
      const a = premul(from.color);
      const b = premul(to.color);
      return unpremul(a.map((value, channel) => value + (b[channel]! - value) * share) as Rgba);
    }
  }
  return last.color;
}

/**
 * Что под знаком поверх кадра: кадр `frame` (худший случай — белый) и над
 * ним заливки и градиенты `hosts` снизу вверх. Слои одного
 * `background-image` CSS кладёт первым сверху.
 */
function frameUnder(text: Element, frame: Rgba, hosts: Element[]): Rgba {
  const box = text.getBoundingClientRect();
  const y = box.top + box.height / 2;
  let result = frame;
  for (const host of hosts) {
    const style = getComputedStyle(host);
    const fill = rgba(style.backgroundColor);
    if (fill[3] > 0) result = over(fill, result);
    if (style.backgroundImage !== 'none') {
      const rect = host.getBoundingClientRect();
      for (const layer of splitTop(style.backgroundImage).reverse()) {
        if (layer.startsWith('linear-gradient')) result = over(gradientAt(layer, rect, y), result);
      }
    }
  }
  return result;
}

/** Lc знака поверх белого кадра: его цвет против того, что под ним. */
export function lcOnWhite(text: Element, hosts: Element[]): number {
  const white: Rgba = [255, 255, 255, 1];
  return Math.abs(apca(rgba(getComputedStyle(text).color), frameUnder(text, white, hosts)));
}

/** Настройки плеера на время проверки — и обратно, что бы ни случилось. */
async function withPlayerSettings<T>(patch: Partial<Settings> & { skip_forward_seconds?: number }, run: () => Promise<T>): Promise<T> {
  const original = await invoke<{ settings: Settings }>('player_setup').then((setup) => setup.settings);
  await invoke('set_player_settings', { settings: { ...original, ...patch } });
  try {
    return await run();
  } finally {
    await invoke('set_player_settings', { settings: original }).catch(() => undefined);
  }
}

/** Поставить секунду на паузе и дождаться, пока панель её увидит. */
async function standAt(second: number): Promise<void> {
  const element = video();
  if (!element) return;
  element.pause();
  element.currentTime = second;
  await waitFor(() => Math.abs(element.currentTime - second) < 0.3, 2_000);
  // Панель узнаёт секунду по `timeupdate`, а на Android после перемотки на
  // паузе он приходит позже: ждём её шкалу, иначе ⏩ и S считают по старой.
  await waitFor(() => {
    const now = Number(player()?.querySelector('[data-player-timeline]')?.getAttribute('aria-valuenow') ?? NaN);
    return Math.abs(now - second) <= 1;
  }, 3_000);
  await sleep(200);
}

/** Есть ли правило с этим классом в листах приложения. */
function cssMentions(fragment: string): boolean {
  for (const sheet of document.styleSheets) {
    let rules: CSSRuleList;
    try {
      rules = sheet.cssRules;
    } catch {
      continue;
    }
    for (const rule of rules) {
      if (rule.cssText.includes(fragment)) return true;
    }
  }
  return false;
}

/**
 * Перемотка опенинга — одна кнопка с одним правилом (`docs/archive/PLAYER-UX.md`,
 * 1.3): ⏩ в ряду всегда; внутри размеченного опенинга — Fill и прыжок в
 * его конец, вне разметки — Light и вперёд на шаг из настроек; S — то же;
 * подписи у кнопки нет, имя называет действие. На серии с метками и без.
 * Фикстура длится 60 с, поэтому шаг на время проверки — 10 с, а «вне
 * разметки» — 25-я секунда (между опенингом 5–20 и эндингом 45–58).
 */
export async function checkPlayerSkipButton(open: () => unknown): Promise<void> {
  if (!(await hasFixture('кнопка перемотки'))) return;
  const STEP = 10;
  const skip = () => control('skip');
  const weight = () => skip()?.querySelector<SVGElement>('svg')?.dataset.weight ?? 'нет';
  const label = () => skip()?.getAttribute('aria-label') ?? 'нет';
  const osd = () => player()?.querySelector('.player-osd')?.textContent?.trim() ?? '';
  ok(!cssMentions('player-skip--large'), 'плеер: крупной плашки пропуска в сборке нет', 'плеер: `.player-skip--large` ещё в листах');
  await withPlayerSettings({ skip_forward_seconds: STEP }, async () => {
    for (const marks of [true, false]) {
      const kind = marks ? 'с метками' : 'без меток';
      await fixture({ on: true, noMarks: !marks });
      try {
        if (!(await startAt(open)) || player()?.hasAttribute('data-player-native')) {
          await back();
          continue;
        }
        const element = video()!;
        await standAt(1);
        const atStart = !!skip() && label() === `Вперёд на ${STEP} секунд` && weight() === 'regular'
          && (skip()?.textContent?.trim() ?? '') === '';
        ok(atStart, `плеер (${kind}): на 1-й секунде ⏩ в ряду — «${label()}», значок ${weight()}, без подписи`,
          `плеер (${kind}): на 1-й секунде ⏩ — есть ${!!skip()}, «${label()}», значок ${weight()}, текст «${skip()?.textContent?.trim()}»`);
        // Вне разметки — вперёд на шаг: кнопкой и клавишей S.
        await standAt(25);
        skip()?.click();
        const forward = await waitFor(() => Math.abs(element.currentTime - (25 + STEP)) <= 0.5, 2_000);
        const said = osd();
        ok(forward && said === '+10 с', `плеер (${kind}): ⏩ вне разметки — ${element.currentTime.toFixed(1)} с, OSD «${said}»`,
          `плеер (${kind}): ⏩ вне разметки — ${element.currentTime.toFixed(1)} с вместо ${25 + STEP}, OSD «${said}»`);
        await standAt(25);
        player()?.focus();
        key('KeyS', 'ы');
        const byKey = await waitFor(() => Math.abs(element.currentTime - (25 + STEP)) <= 0.5, 2_000);
        ok(byKey, `плеер (${kind}): S вне разметки — тоже +${STEP} с`, `плеер (${kind}): S вне разметки — ${element.currentTime.toFixed(1)} с`);
        if (marks) {
          await standAt(6);
          const inside = label() === 'Пропустить опенинг' && weight() === 'fill';
          skip()?.click();
          const landed = await waitFor(() => Math.abs(element.currentTime - 20) <= 0.5, 2_000);
          const saidInside = osd();
          ok(inside && landed && saidInside === 'Опенинг пропущен',
            `плеер: ⏩ внутри опенинга — «Пропустить опенинг», Fill, прыжок на ${element.currentTime.toFixed(1)} с, OSD «${saidInside}»`,
            `плеер: ⏩ внутри опенинга — «${label()}», значок ${weight()}, ${element.currentTime.toFixed(1)} с вместо 20, OSD «${saidInside}»`);
          await standAt(6);
          player()?.focus();
          key('KeyS', 'ы');
          ok(await waitFor(() => Math.abs(element.currentTime - 20) <= 0.5, 2_000), 'плеер: S внутри опенинга — в его конец',
            `плеер: S внутри опенинга — ${element.currentTime.toFixed(1)} с`);
          await standAt(46);
          ok(/^Следующая серия \d+$/.test(label()) && weight() === 'fill', `плеер: ⏩ на эндинге в конце серии — «${label()}»`,
            `плеер: ⏩ на эндинге — «${label()}», значок ${weight()}`);
        }
        element.pause();
        await back();
      } finally {
        await plain();
      }
    }
  });
}

/**
 * Плеер после «Продолжить» — в кадре (`docs/archive/PLAYER-UX.md`, 2.1): на 1100×800
 * и 500×800 прямоугольник плеера целиком внутри видимой части экрана
 * (допуск 1 px); на 1440×900, где плеер и так в кадре, прокрутка не
 * трогается; автопереход к следующей серии при странице, прокрученной к
 * комментариям, прокрутку не меняет.
 */
export async function checkPlayerReveal(open: () => unknown, releaseId: number): Promise<void> {
  if (/Android/.test(navigator.userAgent) || window.innerWidth <= 719) {
    uiLog('info', 'плеер: подводка в кадр не проверена — окно телефона ширину не меняет, а плеер там только в полном экране');
    return;
  }
  if (!(await hasFixture('подводка плеера в кадр'))) return;
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  // Своя история: без неё «Продолжить» нет. 25-я секунда — внутри
  // 60-секундной фикстуры, вне опенинга и эндинга.
  const voiceover = (await bridge.voiceovers(releaseId).catch(() => []))[0];
  const source = voiceover ? (await bridge.sources(releaseId, voiceover.id).catch(() => []))[0] : undefined;
  if (!voiceover || !source) {
    uiLog('info', 'плеер: подводка в кадр не проверена — у релиза нет озвучки');
    return;
  }
  // Прогресс — во всех озвучках и источниках: страница продолжает в той,
  // что запомнена выбором, а её меняют предыдущие проверки (смена озвучки
  // в панели плеера). С прогрессом только в первой при одной колонке
  // оставалось «Смотреть», оно вело на страницу серий, и серия «не
  // заиграла» (полный прогон этапа 6).
  const pairs: [number, number][] = [];
  for (const voice of await bridge.voiceovers(releaseId).catch(() => [])) {
    for (const from of await bridge.sources(releaseId, voice.id).catch(() => [])) pairs.push([voice.id, from.id]);
  }
  const seed = async (): Promise<void> => {
    for (const [voiceId, sourceId] of pairs) {
      await bridge.setWatchProgress(releaseId, sourceId, 1, voiceId, 25, 60, 'самопроверка', null);
    }
  };
  await seed();
  const scroller = () => screen();
  const said: string[] = [];
  const problems: string[] = [];
  const startContinue = async (): Promise<boolean> => {
    // Прогон на прежней ширине записал свою секунду — у начала серии
    // продолжать нечего, и «Продолжить» сменилось бы на «Смотреть».
    await seed();
    open();
    const ready = await waitFor(() => !!screen().querySelector('.release-action .btn--primary:not([disabled])'), 20_000);
    if (!ready) return false;
    await sleep(500);
    scroller().scrollTop = 0;
    await sleep(200);
    screen().querySelector<HTMLElement>('.release-continue, .release-action .btn--primary')?.click();
    return waitFor(() => state() === 'playing', 25_000);
  };
  try {
    for (const [width, height] of [[1100, 800], [500, 800]] as const) {
      await resizeTo(window_, width, height);
      await sleep(400);
      if (!(await startContinue())) {
        problems.push(`${width}×${height}: серия не заиграла`);
        await back();
        continue;
      }
      // Плавная прокрутка — ждём, пока встанет.
      let last = -1;
      await waitFor(() => {
        const now = scroller().scrollTop;
        const still = now === last;
        last = now;
        return still;
      }, 3_000);
      await sleep(300);
      const box = player()!.getBoundingClientRect();
      const view = scroller().getBoundingClientRect();
      const top = Math.max(view.top, 0);
      const bottom = Math.min(view.bottom, window.innerHeight);
      const inside = box.top >= top - 1 && box.bottom <= bottom + 1;
      (inside ? said : problems).push(`${width}×${height}: плеер ${Math.round(box.top)}–${Math.round(box.bottom)} в видимой ${Math.round(top)}–${Math.round(bottom)}`);
      video()?.pause();
      await back();
    }
    // 1440×900: первый запуск подводит плеер в кадр; второй — строкой в
    // колонке «Серии», когда плеер уже виден целиком, — прокрутку не трогает.
    await resizeTo(window_, 1440, 900);
    await sleep(400);
    open();
    await waitFor(() => !!screen().querySelector('.release-action .btn--primary:not([disabled])'), 20_000);
    await sleep(500);
    scroller().scrollTop = 0;
    await sleep(200);
    screen().querySelector<HTMLElement>('.release-action .btn--primary')?.click();
    await waitFor(() => state() === 'playing', 25_000);
    await sleep(800);
    const box = player()?.getBoundingClientRect();
    const view = scroller().getBoundingClientRect();
    const framed = !!box && box.top >= view.top - 1 && box.bottom <= Math.min(view.bottom, window.innerHeight) + 1;
    const before = scroller().scrollTop;
    const first = player()?.dataset.playerPosition ?? '';
    const row = [...screen().querySelectorAll<HTMLElement>('.release-body > .release-episodes .episode-open')]
      .find((node) => !node.closest('.episode--current'));
    row?.click();
    await waitFor(() => (player()?.dataset.playerPosition ?? '') !== first && state() === 'playing', 25_000);
    await sleep(800);
    const kept = Math.abs(scroller().scrollTop - before) <= 1;
    (framed && kept && !!row ? said : problems).push(`1440×900: после «Продолжить» плеер в кадре ${framed}; строка колонки — серия ${first} → ${player()?.dataset.playerPosition ?? '—'}, прокрутка ${Math.round(before)} → ${Math.round(scroller().scrollTop)}`);
    // Автопереход при прокрученной к комментариям странице — прокрутка та же.
    await waitFor(() => !!screen().querySelector('.comments-block'), 10_000);
    scroller().scrollTop = scroller().scrollHeight;
    await sleep(400);
    const scrolled = scroller().scrollTop;
    const position = player()?.dataset.playerPosition ?? '';
    const element = video();
    if (element) {
      element.currentTime = 45;
      void element.play().catch(() => undefined);
    }
    const moved = await waitFor(() => (player()?.dataset.playerPosition ?? '') !== position && state() === 'playing', 25_000);
    await sleep(800);
    const steady = Math.abs(scroller().scrollTop - scrolled) <= 1;
    (moved && steady ? said : problems).push(`автопереход ${position} → ${player()?.dataset.playerPosition ?? '—'}: прокрутка ${Math.round(scrolled)} → ${Math.round(scroller().scrollTop)}`);
    video()?.pause();
    await back();
  } finally {
    await resizeTo(window_, original.width, original.height);
    // Не досмотренной: у просмотренной строка приглушена целиком, и
    // проверки тона строки серии мерили бы её.
    for (const [voiceId, sourceId] of pairs) {
      await bridge.setWatchProgress(releaseId, sourceId, 1, voiceId, 0, 60, 'самопроверка', null).catch(() => undefined);
    }
  }
  ok(problems.length === 0, `плеер: после «Продолжить» в кадре — ${said.join('; ')}`, `плеер: подводка в кадр — ${problems.join('; ')}`);
}

/**
 * Пауза и пуск в PiP (2026-11-15): ManagedMediaSource событием
 * `endstreaming` останавливает загрузку hls.js, а снимает её только
 * `startstreaming` — его WebKit присылает, лишь когда окно приложения снова
 * в фокусе. Пока окно скрыто за PiP, видео после пуска стояло. Здесь
 * скрытое окно изображено руками: `startstreaming` до hls.js не доходит,
 * `endstreaming` пришёл, данные впереди выкинуты. Пуск обязан вернуть
 * загрузку сам (`engine.js`, `onWantsData`).
 */
export async function checkPlayerStreamingPause(open: () => unknown): Promise<void> {
  if (!(await hasFixture('пауза загрузки ManagedMediaSource'))) return;
  // Медленные сегменты — впереди мало буфера, и источник ещё открыт.
  await fixture({ on: true, segmentDelayMs: 800 });
  const swallow = (event: Event) => event.stopImmediatePropagation();
  // hls.js подключает источник адресом `blob:` — ловим его при создании.
  const caught: { source: MediaSource | null } = { source: null };
  const create = URL.createObjectURL;
  URL.createObjectURL = (object: Blob | MediaSource) => {
    if (object instanceof MediaSource) caught.source = object;
    return create.call(URL, object);
  };
  try {
    const started = await startAt(open);
    URL.createObjectURL = create;
    if (!started || player()?.hasAttribute('data-player-native')) {
      await back();
      return;
    }
    const element = video()!;
    const source = caught.source;
    const name = source?.constructor?.name ?? '';
    if (!source || name !== 'ManagedMediaSource') {
      uiLog('info', `плеер: пауза загрузки ManagedMediaSource не проверена — источник «${name || 'src'}»`);
      element.pause();
      await back();
      return;
    }
    // Подальше от конца фикстуры: у загруженного до конца источника
    // `endstreaming` hls.js не слушает.
    element.currentTime = 5;
    await waitFor(() => element.currentTime > 6, 10_000);
    // Слушатель с захватом на самой цели срабатывает раньше слушателя hls.js.
    source.addEventListener('startstreaming', swallow, true);
    element.pause();
    const open_ = source.readyState === 'open';
    source.dispatchEvent(new Event('endstreaming'));
    // Начатый фрагмент догружается — дальше загрузка стоит.
    await sleep(1_500);
    const ranges = element.buffered;
    const end = ranges.length ? ranges.end(ranges.length - 1) : 0;
    const at = element.currentTime;
    await element.play().catch(() => undefined);
    // Срок — доиграть загруженное и ещё 8 с: сторож застревания (18 с)
    // разматывает серию заново и спас бы и без починки.
    const moved = await waitFor(() => element.currentTime > end + 2, (end - at) * 1_000 + 8_000);
    ok(open_ && end < element.duration - 3 && moved,
      `плеер: загрузка остановлена (endstreaming) — пуск сам её вернул: ${at.toFixed(1)} → ${element.currentTime.toFixed(1)} с при буфере до ${end.toFixed(1)}`,
      `плеер: после endstreaming видео встало — ${at.toFixed(1)} → ${element.currentTime.toFixed(1)} с, буфер до ${end.toFixed(1)}, источник открыт ${open_}`);
    element.pause();
    await back();
  } finally {
    URL.createObjectURL = create;
    caught.source?.removeEventListener('startstreaming', swallow, true);
    await plain();
  }
}
