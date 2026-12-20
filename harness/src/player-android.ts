/**
 * Плеер на Android, этап 3 (`docs/PLAYER.md` §8, замеры A1, A2, A4, A7).
 *
 * Полный экран элемента требует настоящего жеста, а синтетический щелчок
 * его не даёт. Поэтому проверка **просит** касание у скрипта прогона:
 * пишет в лог строку `adb: input …` с координатами в физических пикселях,
 * а `scripts/android-player.sh` выполняет её через `adb shell` и ждёт
 * следующую. Касание — настоящее, через систему ввода.
 */
import { showEpisodes } from './episodes';
import { getCurrentWindow, invoke, uiLog } from './bridge';
import { resizeTo } from './diagnose';
import { fixture } from './player';
import { lcOnWhite } from './player-panel';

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
const ok = (pass: boolean, good: string, bad: string) =>
  uiLog(pass ? 'info' : 'error', pass ? `OK   ${good}` : `FAIL ${bad}`);

export const isAndroid = () => /Android/.test(navigator.userAgent);

/** Точка элемента в физических пикселях экрана. */
function point(element: Element | null | undefined, share = 0.5): [number, number] | null {
  if (!element) return null;
  const rect = element.getBoundingClientRect();
  const ratio = window.devicePixelRatio || 1;
  return [
    Math.round((rect.left + rect.width * share) * ratio),
    Math.round((rect.top + rect.height / 2) * ratio),
  ];
}

/** Прокрутить элемент в середину экрана — касание по невидимому мимо. */
async function reveal(element: Element | null | undefined): Promise<void> {
  element?.scrollIntoView({ block: 'center', inline: 'center' });
  await sleep(500);
}

/** Просьба к скрипту прогона: выполнить `adb shell <command>`. */
function adb(command: string): void {
  uiLog('info', `adb: ${command}`);
}

async function back(): Promise<void> {
  document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
  await sleep(600);
}

/** Есть ли кто-то, кто выполнит просьбы `adb:` — скрипт ставит `&adb=1`. */
const assisted = () => new URLSearchParams(location.search).get('adb') === '1';

export async function checkPlayerAndroid(open: () => unknown): Promise<void> {
  if (!isAndroid()) return;
  const element = document.createElement('video');
  uiLog('info', `замер A4: родной HLS — canPlayType «${element.canPlayType('application/vnd.apple.mpegurl') || 'нет'}»`);
  uiLog('info', `замер A1: document.fullscreenEnabled=${document.fullscreenEnabled}`);
  if (!assisted()) {
    uiLog('info', 'плеер Android: касания не проверены — нужен scripts/android-player.sh (&adb=1)');
    return;
  }

  // Настоящий путь телефона: плеер только в полном экране (ADR-019).
  document.documentElement.removeAttribute('data-smoke-inline');
  open();
  await showEpisodes();
  await reveal(screen().querySelector('.episode-open'));
  // Координаты — только когда строка встала: после «Скачано» экран ещё
  // доезжает, и касание по снятой раньше точке уходило мимо (Nexus 5).
  const steady = async () => {
    let last = '';
    for (let i = 0; i < 20; i += 1) {
      const at = point(screen().querySelector('.episode-open'));
      const key = at ? at.join(',') : '';
      if (at && key === last) return at;
      last = key;
      await sleep(250);
    }
    return point(screen().querySelector('.episode-open'));
  };
  const row = await steady();
  if (!row) {
    uiLog('error', 'FAIL плеер Android: у релиза нет серий');
    return;
  }
  // Запуск касанием — пусть автозапуск получит настоящий жест.
  adb(`input tap ${row[0]} ${row[1]}`);
  if (!(await waitFor(() => !!player(), 5_000))) {
    const again = await steady();
    uiLog('info', `плеер Android: касание в ${row.join(',')} плеер не открыло — ещё раз в ${again?.join(',')}`);
    if (again) adb(`input tap ${again[0]} ${again[1]}`);
  }
  const playing = await waitFor(() => state() === 'playing' && (video()?.currentTime ?? 0) > 0.5, 30_000);
  ok(playing, `плеер Android: серия играет (${player()?.dataset.playerEngine})`, `плеер Android: серия не заиграла («${state()}»)`);
  if (!playing) return;
  // Замер A8: запрет сна ставит плагин хозяина (`FLAG_KEEP_SCREEN_ON`).
  adb('dumpsys window windows | grep -c KEEP_SCREEN_ON');
  await sleep(800);
  ok(!player()?.hasAttribute('data-player-native') && !video()?.controls,
    'плеер Android: своя панель, родных контролов нет',
    'плеер Android: родные контролы');

  // Плеера на странице нет (`fullscreen_only`, решение 2026-11-08):
  // касание серии само открывает полный экран — без кнопки.
  const entered = await waitFor(() => !!player()?.dataset.playerFullscreen, 10_000);
  const mode = player()?.dataset.playerFullscreen ?? '';
  const element_ = document.fullscreenElement === player();
  ok(entered && element_, 'плеер Android: касание серии сразу открыло полный экран элемента',
    `плеер Android: после касания серии полный экран «${mode || 'нет'}», элемента ${element_}`);
  await sleep(1_500);
  const immersive = document.documentElement.hasAttribute('data-immersive');
  const landscape = window.innerWidth > window.innerHeight;
  ok(immersive && landscape, `плеер Android: иммерсивный режим, альбомная ${window.innerWidth}×${window.innerHeight}`,
    `плеер Android: иммерсивный ${immersive}, альбомная ${landscape} (${window.innerWidth}×${window.innerHeight})`);
  player()?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
  await sleep(300);
  const chrome = player()?.querySelector('.player-chrome');
  const visibleInside = !!chrome && chrome.getBoundingClientRect().bottom <= window.innerHeight + 1;
  ok(visibleInside, 'плеер Android: панель внутри экрана в полном экране', 'плеер Android: панель уехала за экран');
  uiLog('info', `adb-проверка: dumpsys window — полосы скрыты?`);
  adb('dumpsys window | grep -E "mHidden|isVisible|statusBars|navigationBars" | head -5');

  // Двойное касание справа: +10 с.
  const surface = player()?.querySelector('.player-surface');
  const right = point(surface, 0.85);
  if (right) {
    // С середины: от конца +10 с уводят в автопереход к следующей серии.
    video()!.currentTime = 10;
    await sleep(800);
    const before = video()!.currentTime;
    adb(`input tap ${right[0]} ${right[1]} & sleep 0.12; input tap ${right[0]} ${right[1]}`);
    const moved = await waitFor(() => video()!.currentTime >= before + 8, 6_000);
    ok(moved, `плеер Android: двойное касание справа — ${before.toFixed(1)} → ${video()!.currentTime.toFixed(1)} с`,
      `плеер Android: двойное касание не перемотало (${before.toFixed(1)} → ${video()!.currentTime.toFixed(1)})`);
  }
  // Свайп на четверть ширины: (25²)/25 = 25 с.
  const from = point(surface, 0.3);
  const to = point(surface, 0.55);
  if (from && to) {
    await sleep(800);
    const before = video()!.currentTime;
    adb(`input swipe ${from[0]} ${from[1]} ${to[0]} ${to[1]} 400`);
    const moved = await waitFor(() => video()!.currentTime >= before + 15, 6_000);
    ok(moved, `плеер Android: свайп — ${before.toFixed(1)} → ${video()!.currentTime.toFixed(1)} с`,
      `плеер Android: свайп не перемотал (${before.toFixed(1)} → ${video()!.currentTime.toFixed(1)})`);
  }
  await checkPhoneBar();
  await checkPhonePanel();
  await checkPhoneTouch();
  await checkTimelineDrag();
  await checkMediaKeys();
  await checkBoostAndLock();
  await checkPip();

  // Системная «назад» в полном экране закрывает плеер: пауза, на странице
  // плеера нет, а под ним — тот же список серий, с которого запускали.
  const element2 = video();
  if (element2?.paused) await element2.play().catch(() => undefined);
  await sleep(800);
  adb('input keyevent KEYCODE_BACK');
  const left = await waitFor(() => !player()?.dataset.playerFullscreen && !document.fullscreenElement, 6_000);
  await sleep(1_000);
  const box = player()?.getBoundingClientRect();
  const offPage = !!box && box.width <= 1 && box.height <= 1;
  const listShown = !!screen().querySelector('.release-episodes--page .episode-open');
  ok(left && !!video()?.paused && offPage && listShown,
    'плеер Android: «назад» закрыл полный экран — пауза, плеера на странице нет, список серий на месте',
    `плеер Android: «назад» — полный экран ${player()?.dataset.playerFullscreen ?? 'нет'}, пауза ${video()?.paused},`
      + ` плеер ${Math.round(box?.width ?? 0)}×${Math.round(box?.height ?? 0)}, список серий ${listShown}`);
  await waitFor(() => window.innerWidth < window.innerHeight, 8_000);
  ok(!document.documentElement.hasAttribute('data-immersive'), 'плеер Android: полосы вернулись', 'плеер Android: иммерсивный режим остался после выхода');

  // Замер A7: уход в фон пишет прогресс.
  const second = video()!.currentTime;
  adb('input keyevent KEYCODE_HOME');
  await sleep(2_500);
  uiLog('info', `замер A7: ушли в фон на ${second.toFixed(1)} с, видимость «${document.visibilityState}»`);
  adb('am start -n com.anixapp.rs/.MainActivity');
  await sleep(2_000);
  video()?.pause();
  // Первая «назад» закрывает страницу серий, вторая — экран релиза.
  await back();
  await back();
  // Перемотка телефона: запуск синтетическим щелчком —
  // полного экрана без жеста не дадут, будет театр той же раскладки.
  await checkPhoneSkip(() => startPhone(open));
  document.documentElement.setAttribute('data-smoke-inline', '');
}

/**
 * PiP силами активити (этап 4b, замер A5): окно сжимается, вебвью тот же.
 * DoD: видео играет в PiP не меньше 60 с, `is_active()` и
 * `visibilitychange` его не останавливают, выход возвращает обычный вид.
 * Фикстура длится 60 с — на полпути позиция возвращается к началу, чтобы
 * набрать минуту игры.
 */
async function checkPip(): Promise<void> {
  const element = video();
  if (!element) return;
  if (element.paused) await element.play().catch(() => undefined);
  element.currentTime = 2;
  await sleep(1_000);
  player()?.querySelector<HTMLElement>('[data-player-control="pip"]')?.click();
  const entered = await waitFor(() => document.documentElement.hasAttribute('data-pip'), 10_000);
  uiLog('info', `замер A5: PiP — ${entered ? 'вошли' : 'нет'}, окно ${window.innerWidth}×${window.innerHeight}, видимость «${document.visibilityState}», плеер в PiP ${!!player()?.hasAttribute('data-player-pip')}`);
  ok(entered, 'плеер Android: своя кнопка открыла PiP', 'плеер Android: PiP не открылся');
  if (!entered) return;
  await sleep(1_500);
  const rect = element.getBoundingClientRect();
  const fills = rect.width >= window.innerWidth - 2 && rect.height >= window.innerHeight - 2;
  ok(fills, `плеер Android: в PiP видео на всё окно (${Math.round(rect.width)}×${Math.round(rect.height)})`,
    `плеер Android: в PiP видео ${Math.round(rect.width)}×${Math.round(rect.height)} при окне ${window.innerWidth}×${window.innerHeight}`);

  let played = 0;
  let last = element.currentTime;
  let stalls = 0;
  let paused = false;
  const hidden = new Set<string>();
  const started = Date.now();
  let rewound = false;
  while (Date.now() - started < 66_000) {
    await sleep(2_000);
    const now = element.currentTime;
    if (now > last) played += now - last;
    else stalls += 1;
    last = now;
    paused ||= element.paused;
    hidden.add(document.visibilityState);
    // До конца не доигрываем: конец — это автопереход и смена серии.
    if (now > 40) {
      element.currentTime = 2;
      last = 2;
      rewound = true;
    }
  }
  uiLog('info', `замер A5: за 66 с в PiP сыграно ${played.toFixed(1)} с, остановок ${stalls}, пауза ${paused}, возврат к началу ${rewound}, видимость [${[...hidden].join(', ')}]`);
  ok(played >= 60 && !paused, `плеер Android: в PiP играет ${played.toFixed(0)} с без паузы`,
    `плеер Android: в PiP сыграно ${played.toFixed(1)} с, пауза ${paused}, остановок ${stalls}`);

  adb('am start -n com.anixapp.rs/.MainActivity');
  const back_ = await waitFor(() => !document.documentElement.hasAttribute('data-pip'), 10_000);
  await sleep(1_000);
  const full = !!player()?.dataset.playerFullscreen;
  ok(back_ && !player()?.hasAttribute('data-player-pip') && !element.paused && full,
    `плеер Android: из PiP — обратно в полный экран («${player()?.dataset.playerFullscreen}»), видео играет`,
    `плеер Android: выход из PiP — data-pip ${!back_}, плеер в PiP ${!!player()?.hasAttribute('data-player-pip')},`
      + ` пауза ${element.paused}, полный экран ${full}`);
}

/**
 * Медиасессия хозяина (этап 4d): клавиши гарнитуры приходят через систему
 * в `MediaSessionCompat`, оттуда — странице событием.
 */
async function checkMediaKeys(): Promise<void> {
  const element = video();
  if (!element) return;
  if (element.paused) await element.play().catch(() => undefined);
  await sleep(1_500);
  adb('input keyevent KEYCODE_MEDIA_PAUSE');
  const paused = await waitFor(() => element.paused, 5_000);
  ok(paused, 'плеер Android: медиаклавиша «пауза» через сессию хозяина', 'плеер Android: медиаклавиша «пауза» не дошла до плеера');
  adb('input keyevent KEYCODE_MEDIA_PLAY');
  const playing = await waitFor(() => !element.paused, 5_000);
  ok(playing, 'плеер Android: медиаклавиша «пуск» — играет', 'плеер Android: медиаклавиша «пуск» не дошла до плеера');
}

/**
 * ×2 по долгому нажатию (№30) и блокировка 🔒 (№31). Долгое нажатие —
 * настоящее: `input swipe` с одной и той же точкой и длительностью.
 */
async function checkBoostAndLock(): Promise<void> {
  const element = video();
  if (!element) return;
  if (element.paused) await element.play().catch(() => undefined);
  element.currentTime = 5;
  await sleep(800);
  const surface = player()?.querySelector('.player-surface');
  // Плеер и так в полном экране: другого вида у него на телефоне нет.
  await sleep(500);
  // Точка, где сверху именно поверхность видео: в середине бывают плашки.
  const rect = surface?.getBoundingClientRect();
  if (!rect) return;
  const spots: [number, number][] = [[0.5, 0.5], [0.3, 0.45], [0.7, 0.45], [0.5, 0.3]];
  const hit = (sx: number, sy: number) => document.elementFromPoint(rect.left + rect.width * sx, rect.top + rect.height * sy);
  uiLog('info', `плеер Android: в середине плеера сверху «${hit(0.5, 0.5)?.className ?? '—'}»`);
  const spot = spots.find(([sx, sy]) => hit(sx, sy)?.closest('.player-surface')) ?? [0.5, 0.5];
  const ratio = window.devicePixelRatio || 1;
  const middle: [number, number] = [
    Math.round((rect.left + rect.width * spot[0]) * ratio),
    Math.round((rect.top + rect.height * spot[1]) * ratio),
  ];
  const before = element.playbackRate;
  uiLog('info', `плеер Android: долгое нажатие в ${middle.join(',')}, на паузе ${element.paused}, панель ${player()?.dataset.chrome}`);
  adb(`input swipe ${middle[0]} ${middle[1]} ${middle[0]} ${middle[1]} 2500`);
  // Скрипт выполняет просьбу с задержкой — ждём с запасом и запоминаем
  // наибольшую скорость за время нажатия.
  let during = before;
  const boosted = await waitFor(() => {
    during = Math.max(during, element.playbackRate);
    return during >= before * 2 - 0.01;
  }, 12_000);
  const restored = await waitFor(() => Math.abs(element.playbackRate - before) < 0.01, 5_000);
  ok(boosted && restored, `плеер Android: долгое нажатие — ×2 (${before} → ${during}), отпустили — ${element.playbackRate}`,
    `плеер Android: долгое нажатие — скорость ${before} → ${during}, после ${element.playbackRate}`);
  await sleep(600);

  // Блокировка: кнопка в панели, потом жесты молчат.
  player()?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
  await sleep(300);
  const lock = player()?.querySelector<HTMLElement>('[data-player-control="lock"]');
  const visible = !!lock && getComputedStyle(lock).display !== 'none';
  ok(visible, 'плеер Android: кнопка блокировки на сенсорной панели', 'плеер Android: кнопки блокировки нет');
  if (!visible) return;
  lock!.click();
  const locked = await waitFor(() => player()?.hasAttribute('data-player-locked') ?? false, 2_000);
  const right = point(surface, 0.85);
  const at = element.currentTime;
  const started = performance.now();
  if (right) adb(`input tap ${right[0]} ${right[1]} & sleep 0.12; input tap ${right[0]} ${right[1]}`);
  // Касание доходит с задержкой скрипта: ждём «Разблокировать» — знак, что
  // оно дошло, — и сравниваем сдвиг с тем, что видео прошло само.
  await waitFor(() => !!player()?.querySelector('[data-player-unlock]'), 10_000);
  await sleep(1_000);
  const natural = ((performance.now() - started) / 1000) * element.playbackRate;
  const still = element.currentTime - at < natural + 3;
  const chromeHidden = getComputedStyle(player()!.querySelector('.player-chrome')!).display === 'none';
  const unlock = await waitFor(() => !!player()?.querySelector('[data-player-unlock]'), 2_000);
  // Под замком нет затемнения кадра (3.1).
  const quiet = !shown(player()?.querySelector('.player-dim'));
  ok(quiet, 'плеер Android: под замком нет затемнения', 'плеер Android: под замком видно затемнение');
  ok(locked && still && chromeHidden && unlock,
    'плеер Android: под замком двойное касание не перематывает, панели нет, касание показывает «Разблокировать»',
    `плеер Android: замок — ${locked}, перемотка ${!still}, панель скрыта ${chromeHidden}, «Разблокировать» ${unlock}`);
  player()?.querySelector<HTMLElement>('[data-player-unlock]')?.click();
  const unlocked = await waitFor(() => !player()?.hasAttribute('data-player-locked'), 2_000);
  ok(unlocked, 'плеер Android: «Разблокировать» снимает замок', 'плеер Android: замок не снялся');
}

/**
 * Панель телефона (2026-11-08): без громкости, выбора озвучки и серии и
 * кнопки выхода из полного экрана; скорость — своей кнопкой.
 */
async function checkPhoneBar(): Promise<void> {
  player()?.querySelector<HTMLElement>('.player-surface')?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
  const shownControl = (name: string): boolean => {
    const node = player()?.querySelector<HTMLElement>(`[data-player-control="${name}"]`);
    return !!node && node.getBoundingClientRect().width > 0;
  };
  const volume = !!player()?.querySelector<HTMLElement>('.player-volume')?.getBoundingClientRect().width;
  const extra = ['voiceover', 'episodes', 'fullscreen'].filter(shownControl);
  const speed = shownControl('speed');
  ok(!volume && extra.length === 0 && speed,
    'плеер Android: панель телефона — без громкости, озвучки, серий и выхода из полного экрана, скорость своей кнопкой',
    `плеер Android: панель телефона — громкость ${volume}, лишние [${extra.join(', ')}], скорость ${speed}`);
  const element = video();
  if (!speed || !element) return;
  player()?.querySelector<HTMLElement>('[data-player-control="speed"]')?.click();
  // Окно скорости — то же меню, что у ⚙, только со скоростью.
  const menu = () => player()?.querySelector<HTMLElement>('[data-player-menu]');
  const opened = await waitFor(() => menu()?.dataset.playerMenu === 'speed', 2_000);
  const onlySpeed = !menu()?.querySelector('[data-quality], [data-fit], [data-menu-autoskip]');
  menu()?.querySelector<HTMLElement>('[data-rate="1.5"]')?.click();
  const set = await waitFor(() => Math.abs(element.playbackRate - 1.5) < 0.01, 2_000);
  const labelOf = () => player()?.querySelector('[data-player-control="speed"]')?.textContent?.trim() ?? '';
  const relabeled = await waitFor(() => labelOf().startsWith('1,5') || labelOf().startsWith('1.5'), 2_000);
  const label = labelOf();
  const closed = await waitFor(() => !menu(), 2_000);
  ok(opened && onlySpeed && set && relabeled && closed,
    `плеер Android: кнопка скорости — выбор 1,5, подпись «${label}»`,
    `плеер Android: скорость — меню ${opened}, только скорость ${onlySpeed}, скорость ${element.playbackRate}, подпись «${label}»`);
  // Обратно 1× тем же меню.
  if (!menu()) player()?.querySelector<HTMLElement>('[data-player-control="speed"]')?.click();
  await waitFor(() => !!menu(), 2_000);
  menu()?.querySelector<HTMLElement>('[data-rate="1"]')?.click();
  await sleep(300);
}

/**
 * Перетаскивание по шкале настоящим пальцем: видео встаёт туда, где
 * отпустили, а не плетётся за пальцем с перезапросами потока.
 */
async function checkTimelineDrag(): Promise<void> {
  const element = video();
  const timeline = player()?.querySelector<HTMLElement>('[data-player-timeline]');
  if (!element || !timeline) return;
  player()?.querySelector<HTMLElement>('.player-surface')?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
  await sleep(400);
  const rect = timeline.getBoundingClientRect();
  const ratio = window.devicePixelRatio || 1;
  const y = Math.round((rect.top + rect.height / 2) * ratio);
  const from = Math.round((rect.left + rect.width * 0.1) * ratio);
  const to = Math.round((rect.left + rect.width * 0.6) * ratio);
  let seeks = 0;
  const count = () => { seeks += 1; };
  element.addEventListener('seeking', count);
  adb(`input swipe ${from} ${y} ${to} ${y} 900`);
  const target = element.duration * 0.6;
  const landed = await waitFor(() => Math.abs(element.currentTime - target) < element.duration * 0.05, 10_000);
  element.removeEventListener('seeking', count);
  ok(landed && seeks <= 2,
    `плеер Android: перетаскивание по шкале — встали на ${element.currentTime.toFixed(0)} с из ${target.toFixed(0)}, перемоток ${seeks}`,
    `плеер Android: перетаскивание — позиция ${element.currentTime.toFixed(0)} при цели ${target.toFixed(0)}, перемоток ${seeks}`);
}

// ── панель телефона (`docs/archive/PLAYER-UX.md`, этапы 3–4) ──

const control = (name: string) =>
  player()?.querySelector<HTMLElement>(`[data-player-control="${name}"]`) ?? null;
/**
 * Довести анимации до конца: в тихом окне кадров нет, и въезд экрана
 * стоит на первом кадре с `opacity: 0` (CLAUDE.md). Бесконечные (кольцо)
 * `finish()` не принимают — их пропускаем.
 */
function settleAnimations(): void {
  for (const animation of document.getAnimations()) {
    try {
      animation.finish();
    } catch {
      // бесконечная анимация
    }
  }
}

const shown = (node: Element | null | undefined): boolean => {
  if (!node) return false;
  settleAnimations();
  const rect = node.getBoundingClientRect();
  if (rect.width === 0 || rect.height === 0) return false;
  for (let at: Element | null = node; at; at = at.parentElement) {
    const style = getComputedStyle(at);
    if (style.display === 'none' || style.visibility === 'hidden' || Number(style.opacity) === 0) return false;
  }
  return true;
};
const chromeShown = () => player()?.querySelector<HTMLElement>('.player-chrome')?.dataset.playerChrome === 'visible';

/** Показать панель движением мыши и дождаться. */
async function poke(): Promise<void> {
  player()?.dispatchEvent(new PointerEvent('pointermove', { bubbles: true }));
  await waitFor(chromeShown, 2_000);
  await sleep(300);
}

/**
 * Касание пальцем по поверхности: `pointerdown` и `pointerup` с
 * `pointerType: touch`. Синтетическое — обработчики касаний те же, что у
 * настоящего (`chrome.rs`, `touch_down` / `touch_up`).
 */
function tap(x: number, y: number, id = 1): void {
  const target = document.elementFromPoint(x, y) ?? player()?.querySelector('.player-surface');
  const init = { bubbles: true, cancelable: true, pointerType: 'touch', pointerId: id, isPrimary: id === 1, clientX: x, clientY: y };
  target?.dispatchEvent(new PointerEvent('pointerdown', init));
  target?.dispatchEvent(new PointerEvent('pointerup', init));
}

/** Уйти с экрана релиза целиком: полный экран, страница серий, релиз. */
async function leave(): Promise<void> {
  for (let step = 0; step < 4 && (player()?.dataset.playerFullscreen || screen().querySelector('.release')); step += 1) {
    await back();
  }
}

/** Запустить первую серию в раскладке «только полный экран». */
async function startPhone(open: () => unknown): Promise<boolean> {
  open();
  await showEpisodes();
  const ready = await waitFor(() => screen().querySelectorAll('.episode-open').length > 0, 20_000);
  if (!ready) return false;
  screen().querySelector<HTMLElement>('.episode-open')?.click();
  const playing = await waitFor(() => state() === 'playing' && !!player()?.dataset.playerFullscreen, 25_000);
  if (!playing) uiLog('error', `FAIL панель телефона: серия не заиграла в полном экране («${state()}», ${player()?.dataset.playerFullscreen ?? 'нет'})`);
  return playing;
}

/**
 * Раскладка телефона (этап 3): ⏯ точно в центре кадра (±2 px), цель ≥ 72,
 * ⏮ ⏭ ≥ 56; наверху качество, скорость и замок с текущими значениями; в
 * нижнем ряду справа ровно масштаб, PiP (если есть) и перемотка; ⚙ нет;
 * при видимой панели кадр затемнён; подпись серии и время на белом кадре —
 * Lc ≥ 60.
 */
export async function checkPhonePanel(): Promise<void> {
  if (!player()?.hasAttribute('data-player-only-full')) {
    uiLog('info', 'панель телефона не проверена — плеер не в раскладке «только полный экран»');
    return;
  }
  await poke();
  video()?.pause();
  await sleep(300);
  const problems: string[] = [];
  const said: string[] = [];
  const frame = player()!.getBoundingClientRect();
  const play = player()?.querySelector<HTMLElement>('.player-center [data-player-control="play"]');
  const box = play?.getBoundingClientRect();
  if (!box) {
    problems.push('⏯ в центре нет');
  } else {
    const dx = box.left + box.width / 2 - (frame.left + frame.width / 2);
    const dy = box.top + box.height / 2 - (frame.top + frame.height / 2);
    (Math.abs(dx) <= 2 && Math.abs(dy) <= 2 && box.width >= 72 && box.height >= 72 ? said : problems)
      .push(`⏯ ${Math.round(box.width)}×${Math.round(box.height)}, от центра ${dx.toFixed(1)}/${dy.toFixed(1)}`);
  }
  for (const name of ['previous', 'next']) {
    const side = player()?.querySelector<HTMLElement>(`.player-center [data-player-control="${name}"]`);
    if (side) {
      const rect = side.getBoundingClientRect();
      (rect.width >= 56 && rect.height >= 56 ? said : problems).push(`${name} ${Math.round(rect.width)}×${Math.round(rect.height)}`);
    }
  }
  const top = player()?.querySelector<HTMLElement>('.player-top');
  const inTop = (name: string) => !!top?.querySelector(`[data-player-control="${name}"]`) && shown(control(name));
  const quality = control('quality')?.textContent?.trim() ?? '';
  const speed = control('speed')?.textContent?.trim() ?? '';
  const level = player()?.dataset.playerQuality ?? '';
  const qualityRight = player()?.hasAttribute('data-player-auto') ? quality.startsWith('Авто') : quality.startsWith(`${level}p`);
  const topOk = inTop('quality') && inTop('speed') && inTop('lock') && qualityRight && /×/.test(speed);
  (topOk ? said : problems).push(`наверху качество «${quality}» (${level}p), скорость «${speed}», замок ${inTop('lock')}`);
  const bar = player()?.querySelector<HTMLElement>('.player-bar');
  const groups = bar ? [...bar.querySelectorAll<HTMLElement>(':scope > .player-bar-group')] : [];
  const right = groups[groups.length - 1];
  const names = right ? [...right.querySelectorAll<HTMLElement>('[data-player-control]')].filter(shown).map((node) => node.dataset.playerControl) : [];
  const pip = shown(control('pip'));
  const want = pip ? ['fit', 'pip', 'skip'] : ['fit', 'skip'];
  (names.join(',') === want.join(',') ? said : problems).push(`справа внизу [${names.join(', ')}]`);
  const fit = control('fit');
  const fitIcon = fit?.querySelector<SVGElement>('svg')?.dataset.icon ?? '';
  (fitIcon === 'arrows-out' && /^Масштаб: /.test(fit?.getAttribute('aria-label') ?? '') ? said : problems)
    .push(`масштаб «${fit?.getAttribute('aria-label') ?? 'нет'}» (${fitIcon})`);
  const gear = shown(control('settings'));
  if (gear) problems.push('⚙ на телефоне есть');
  const dim = player()?.querySelector<HTMLElement>('.player-dim');
  const dimFill = dim ? getComputedStyle(dim).backgroundColor : 'нет';
  (shown(dim) ? said : problems).push(`затемнение ${dimFill}`);
  const chrome = player()?.querySelector<HTMLElement>('.player-chrome');
  const hosts = [dim, chrome].filter((node): node is HTMLElement => !!node);
  for (const [name, node] of [['подпись серии', player()?.querySelector('.player-top-episode')], ['время', player()?.querySelector('.player-time')]] as const) {
    if (!node || !node.textContent?.trim()) continue;
    const lc = lcOnWhite(node, hosts);
    (lc >= 60 ? said : problems).push(`${name} Lc ${lc.toFixed(0)}`);
  }
  if (problems.length > 0) {
    const all = [...(player()?.querySelectorAll<HTMLElement>('[data-player-control]') ?? [])].map((node) => {
      const rect = node.getBoundingClientRect();
      let hiddenBy = '';
      for (let at: Element | null = node; at && !hiddenBy; at = at.parentElement) {
        const style = getComputedStyle(at);
        if (style.display === 'none') hiddenBy = `display@${at.className}`;
        else if (style.visibility === 'hidden') hiddenBy = `visibility@${at.className}`;
        else if (Number(style.opacity) === 0) hiddenBy = `opacity@${at.className}`;
      }
      return `${node.dataset.playerControl}:${Math.round(rect.width)}x${Math.round(rect.height)}${hiddenBy ? `(${hiddenBy})` : ''}`;
    });
    uiLog('info', `панель телефона, кнопки: ${all.join(' ')}`);
  }
  ok(problems.length === 0, `панель телефона: ${said.join('; ')}`, `панель телефона: ${problems.join('; ')} (прочее: ${said.join('; ')})`);
  // Масштаб — по кругу, OSD называет режим.
  if (fit) {
    const was = player()?.dataset.playerFit ?? '';
    fit.click();
    const osd = await waitFor(() => !!player()?.querySelector('.player-osd'), 1_000)
      ? player()?.querySelector('.player-osd')?.textContent?.trim() ?? '' : '';
    const now = player()?.dataset.playerFit ?? '';
    ok(now !== was && /^(Вписать|Растянуть|Заполнить)$/.test(osd), `панель телефона: масштаб ${was} → ${now}, OSD «${osd}»`,
      `панель телефона: масштаб ${was} → ${now}, OSD «${osd}»`);
    for (let round = 0; round < 2 && (player()?.dataset.playerFit ?? '') !== was; round += 1) {
      control('fit')?.click();
      await sleep(100);
    }
  }
}

/**
 * Перемотка телефона (правка 2026-11-12): ⏩ живёт только в нижнем ряду
 * панели. В размеченном опенинге при скрытой панели поверх кадра её нет;
 * касание по кадру показывает панель — и ⏩ там, Fill.
 */
export async function checkPhoneSkip(start: () => Promise<boolean>): Promise<void> {
  const skip = () => [...(player()?.querySelectorAll<HTMLElement>('[data-player-control="skip"]') ?? [])].find(shown);
  const hidden = () => player()?.querySelector<HTMLElement>('.player-chrome')?.dataset.playerChrome === 'hidden';
  await fixture({ on: true });
  if (!(await start())) return;
  const element = video()!;
  element.currentTime = 6;
  if (element.paused) await element.play().catch(() => undefined);
  const hid = await waitFor(hidden, 8_000);
  const over = !!skip() || !!player()?.querySelector('[data-skip-solo], .player-skip');
  ok(hid && !over && element.currentTime < 20,
    `перемотка телефона: в опенинге при скрытой панели поверх кадра ⏩ нет (${element.currentTime.toFixed(1)} с)`,
    `перемотка телефона: в опенинге — панель скрыта ${hid}, ⏩ поверх кадра ${over} (${element.currentTime.toFixed(1)} с)`);
  const box = player()?.querySelector('.player-surface')?.getBoundingClientRect();
  if (box) tap(box.left + box.width / 2, box.top + box.height * 0.3);
  const row = await waitFor(() => !!skip(), 2_000);
  const weight = skip()?.querySelector<SVGElement>('svg')?.dataset.weight ?? 'нет';
  const inBar = !!skip()?.closest('.player-bar, .player-row, .player-chrome');
  ok(row && weight === 'fill' && inBar && element.currentTime < 20,
    'перемотка телефона: касание показало панель — ⏩ в ряду, Fill',
    `перемотка телефона: после касания ⏩ ${row}, значок ${weight}, в панели ${inBar} (${element.currentTime.toFixed(1)} с)`);
  element.pause();
  await leave();
}

/**
 * Касания (этап 4): касание по свободному месту видимую панель прячет, в
 * полосе управления мимо кнопки — продлевает; после касания панель живёт
 * 4,5–6 с; двойное касание справа ставит отметку в правую треть; два пальца
 * не перематывают.
 */
export async function checkPhoneTouch(): Promise<void> {
  const element = video();
  if (!element) return;
  if (element.paused) await element.play().catch(() => undefined);
  element.currentTime = 25;
  await sleep(500);
  const frame = () => player()!.getBoundingClientRect();
  // 1. Свободное место — центр верхней трети, под ней нет кнопок.
  await poke();
  let f = frame();
  tap(f.left + f.width / 2, f.top + f.height / 6);
  const hid = await waitFor(() => !chromeShown(), 1_500);
  ok(hid, 'касания: касание по свободному месту прячет видимую панель', 'касания: касание по свободному месту панель не спрятало');
  // Спрятанная панель касаний не ловит: в точке кнопки «назад» сверху —
  // поверхность видео, а не невидимая кнопка.
  if (hid) {
    await sleep(300);
    const backButton = player()?.querySelector<HTMLElement>('.player-top > .player-button')?.getBoundingClientRect();
    if (backButton) {
      const hit = document.elementFromPoint(backButton.left + backButton.width / 2, backButton.top + backButton.height / 2);
      ok(!!hit?.closest('.player-surface'), 'касания: у спрятанной панели кнопки касаний не ловят',
        `касания: у спрятанной панели в точке «назад» — «${(hit as HTMLElement | null)?.className ?? 'ничего'}»`);
    }
  }
  // 2. Полоса управления мимо кнопки — над шкалой, в поле `space-4`.
  await poke();
  const timeline = player()?.querySelector<HTMLElement>('[data-player-timeline]')?.getBoundingClientRect();
  if (timeline) {
    f = frame();
    tap(f.left + f.width * 0.45, timeline.top - 8);
    await sleep(700);
    ok(chromeShown(), 'касания: касание в полосе управления мимо кнопки панель не прячет',
      'касания: касание у шкалы мимо кнопки спрятало панель');
  }
  // 3. После касания — 5 с: не меньше 4,5 и не больше 6.
  await waitFor(() => !chromeShown(), 8_000);
  f = frame();
  tap(f.left + f.width / 2, f.top + f.height / 6);
  await waitFor(chromeShown, 1_500);
  const from = performance.now();
  await waitFor(() => !chromeShown(), 9_000);
  const lived = (performance.now() - from) / 1000 + 0.3;
  ok(lived >= 4.5 && lived <= 6, `касания: после касания панель живёт ${lived.toFixed(1)} с`, `касания: после касания панель жила ${lived.toFixed(1)} с (ждали 4,5–6)`);
  // 4. Двойное касание справа — отметка в правой трети.
  f = frame();
  const x = f.left + f.width * 0.85;
  const y = f.top + f.height / 2;
  tap(x, y);
  await sleep(120);
  tap(x, y);
  const osd = await waitFor(() => !!player()?.querySelector('.player-osd'), 1_000)
    ? player()!.querySelector<HTMLElement>('.player-osd')! : null;
  const center = osd ? osd.getBoundingClientRect().left + osd.getBoundingClientRect().width / 2 : 0;
  const third = osd?.dataset.osdSide === 'forward' && center >= f.left + (f.width * 2) / 3;
  ok(third, `касания: двойное касание справа — отметка «${osd?.textContent?.trim()}» в правой трети`,
    `касания: двойное касание справа — отметка ${osd ? `«${osd.textContent?.trim()}» сторона ${osd.dataset.osdSide ?? 'нет'}, центр ${Math.round(center - f.left)} из ${Math.round(f.width)}` : 'не появилась'}`);
  await sleep(1_200);
  // 5. Два пальца: разведение на 150 px — не перемотка.
  f = frame();
  const surface = player()?.querySelector('.player-surface');
  const at = element.currentTime;
  const started = performance.now();
  const cx = f.left + f.width / 2;
  const cy = f.top + f.height / 2;
  const fire = (type: string, id: number, px: number) => surface?.dispatchEvent(new PointerEvent(type, {
    bubbles: true, cancelable: true, pointerType: 'touch', pointerId: id, isPrimary: id === 1, clientX: px, clientY: cy,
  }));
  fire('pointerdown', 1, cx - 20);
  await sleep(30);
  fire('pointerdown', 2, cx + 20);
  for (let step = 1; step <= 5; step += 1) {
    await sleep(30);
    fire('pointermove', 1, cx - 20 - step * 15);
    fire('pointermove', 2, cx + 20 + step * 15);
  }
  fire('pointerup', 2, cx + 95);
  fire('pointerup', 1, cx - 95);
  await sleep(500);
  const natural = ((performance.now() - started) / 1000) * element.playbackRate;
  const drift = Math.abs(element.currentTime - at - (element.paused ? 0 : natural));
  ok(drift <= 1, `касания: два пальца (разведение 150 px) не перематывают — сдвиг ${drift.toFixed(2)} с сверх игры`,
    `касания: два пальца перемотали на ${drift.toFixed(1)} с`);
}

/**
 * Раскладка телефона на маке (этапы 3–4): окно 844×390 — альбомный
 * телефон, метка самопроверки `data-smoke-only-full` включает «только
 * полный экран» (в тихом прогоне он уходит в театр). Касания —
 * синтетические, теми же обработчиками. Настоящие — на эмуляторе
 * (`scripts/android-player.sh`).
 */
export async function checkPhoneLayout(open: () => unknown): Promise<void> {
  if (isAndroid()) return;
  try {
    await fixture({ on: true });
  } catch {
    uiLog('info', 'панель телефона на маке не проверена — фикстуры видео нет');
    return;
  }
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const root = document.documentElement;
  root.setAttribute('data-smoke-only-full', '');
  try {
    await resizeTo(window_, 844, 390);
    await sleep(400);
    if (await startPhone(open)) {
      await checkPhonePanel();
      await checkPhoneTouch();
      video()?.pause();
    }
    await leave();
    await checkPhoneSkip(() => startPhone(open));
  } finally {
    root.removeAttribute('data-smoke-only-full');
    await invoke('player_interaction').catch(() => undefined);
    await resizeTo(window_, original.width, original.height);
  }
}
