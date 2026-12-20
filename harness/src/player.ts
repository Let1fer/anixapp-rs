/**
 * Проверки плеера, этап 1 (`docs/PLAYER.md` §7.3): движки, восстановление,
 * прогресс, освобождение движка.
 *
 * Идут на фикстуре: 60 секунд HLS из `harness/fixtures/hls/`, которые ядро
 * отдаёт вместо размотки любой серии (`player_fixture`, только отладочная
 * сборка под `ANIX_SMOKE`). Поток при этом идёт обычным путём прокси —
 * подменяется источник, а не мост. Фикстура ломается по заказу: отказ на
 * сегменте, на манифесте, задержки.
 *
 * Плеер виден только через разметку (ADR-012): `.player[data-player-state]`,
 * `[data-player-engine]`, и число живых hls.js — `window.__anixPlayerEngines`.
 */
import { showEpisodes } from './episodes';
import { asBridgeError, bridge, invoke, uiLog } from './bridge';

interface FixtureOrder {
  on: boolean;
  failSegment?: [number, number, number] | null;
  manifestStatus?: number | null;
  allStatus?: number | null;
  segmentDelayMs?: number;
  prepareDelayMs?: number;
  expire?: boolean;
  /** «Скачать» фикстуру как эту серию (этап 4a). */
  download?: {
    embedUrl: string;
    releaseId: number;
    sourceId: number;
    voiceoverId: number;
    position: number;
    title: string;
  } | null;
  forgetDownload?: boolean;
  /** Серия без меток опенинга и эндинга (`docs/archive/PLAYER-UX.md`, 1.3). */
  noMarks?: boolean;
}

interface FixtureStats {
  on: boolean;
  segments: number;
  failures: number;
}

interface PlayerSettings {
  rate: number;
  autoplay_next: boolean;
  auto_skip: boolean;
  engine: string;
}

export const fixture = (order: FixtureOrder) => invoke<FixtureStats>('player_fixture', { order: { ...order } });
const fixtureStats = () => invoke<FixtureStats>('player_fixture_stats');
const setupPlayer = () => invoke<{ settings: PlayerSettings }>('player_setup');
const setPlayerSettings = (settings: PlayerSettings) =>
  invoke<PlayerSettings>('set_player_settings', { settings });

/** Живой прогон (`--live`): видео — настоящий kodik. */
const live = new URLSearchParams(location.search).get('net') === '1';

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

async function waitFor(condition: () => boolean, timeoutMs: number): Promise<boolean> {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (condition()) return true;
    await sleep(100);
  }
  return condition();
}

function screen(): HTMLElement {
  return document.querySelector<HTMLElement>('.screen[data-active="true"]') ?? document.documentElement;
}

const player = () => screen().querySelector<HTMLElement>('.player[data-player]');
const video = () => player()?.querySelector<HTMLVideoElement>('video') ?? null;
const state = () => player()?.dataset.playerState ?? '';
const liveEngines = () =>
  (window as unknown as { __anixPlayerEngines?: () => number }).__anixPlayerEngines?.() ?? -1;

const isMac = () => /Macintosh|Mac OS X/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent);

/** Открывает релиз и запускает первую серию. Возвращает, заиграло ли. */
async function startEpisode(open: () => unknown): Promise<boolean> {
  open();
  const ready = await showEpisodes();
  if (!ready) {
    uiLog('error', 'FAIL плеер: у релиза нет серий — проверять нечего');
    return false;
  }
  screen().querySelector<HTMLElement>('.episode-open')?.click();
  const playing = await waitFor(
    () => state() === 'playing' && (video()?.currentTime ?? 0) > 0.5,
    25_000,
  );
  if (!playing) {
    uiLog('error', `FAIL плеер: серия не заиграла за 25 с (состояние «${state()}»)`);
  }
  return playing;
}

async function back(): Promise<void> {
  document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
  await sleep(600);
}

/** Включает фикстуру на время проверки и выключает за собой. */
async function onFixture<T>(run: () => Promise<T>, order: Partial<FixtureOrder> = {}): Promise<T | null> {
  try {
    await fixture({ on: true, ...order });
  } catch (error) {
    uiLog('info', `плеер на фикстуре не проверен: ${asBridgeError(error).message}`);
    return null;
  }
  try {
    return await run();
  } finally {
    // Обратно без поломок: на кассете фикстура остаётся включённой (видео
    // не ходит в сеть), в живом прогоне — выключается, дальше играет kodik.
    await fixture({ on: !live }).catch(() => undefined);
  }
}

/**
 * Оба движка играют фикстуру: hls.js везде, родной HLS — на macOS
 * (`engines` от ядра: на остальных платформах его нет).
 */
export async function checkPlayerEngines(open: () => unknown): Promise<void> {
  const original = (await setupPlayer()).settings;
  const engines = isMac() ? ['hls', 'native'] : ['hls'];
  try {
    for (const engine of engines) {
      await setPlayerSettings({ ...original, engine });
      await onFixture(async () => {
        if (!(await startEpisode(open))) return;
        const label = player()?.dataset.playerEngine ?? '';
        uiLog(
          label === engine ? 'info' : 'error',
          label === engine
            ? `OK   плеер: движок ${engine} играет фикстуру (${video()?.currentTime.toFixed(1)} с)`
            : `FAIL плеер: просили движок ${engine}, играет «${label}»`,
        );
        const stats = await fixtureStats();
        uiLog(
          stats.segments > 0 ? 'info' : 'error',
          stats.segments > 0
            ? `OK   плеер: поток шёл через прокси и фикстуру, сегментов ${stats.segments}`
            : 'FAIL плеер: фикстура не отдала ни одного сегмента — играет не она',
        );
        const src = video()?.currentSrc ?? '';
        const leaked = src && !src.startsWith('blob:') && !src.startsWith('http://127.0.0.1:');
        uiLog(
          leaked ? 'error' : 'info',
          leaked ? `FAIL плеер: источник мимо прокси — ${src}` : 'OK   плеер: источник только через прокси',
        );
        video()?.pause();
        await back();
      });
    }
  } finally {
    await setPlayerSettings(original);
  }
}

/**
 * Восстановление после протухшей ссылки — путь замера K2: посреди серии
 * все выданные ссылки начинают отвечать 410, следующий сегмент не
 * грузится, плеер разматывает серию заново и продолжает с той же секунды.
 * Отклонение позиции — не больше 2 с (DoD этапа 1).
 */
export async function checkPlayerRecovery(open: () => unknown): Promise<void> {
  // Сегменты — с задержкой с самого старта: с мастер-плейлистом hls.js
  // растягивает буфер до 120 с и на MediaSource (Android) успевает взять
  // всю фикстуру, и перемотка на 40 с в сеть бы уже не пошла.
  await onFixture(async () => {
    if (!(await startEpisode(open))) return;
    const element = video();
    if (!element) return;
    await waitFor(() => element.currentTime > 2, 10_000);
    const recoveries = () => Number(player()?.dataset.playerRecoveries ?? 0);
    const before = recoveries();
    await fixture({ on: true, expire: true, segmentDelayMs: 300 });
    // Дальше буфера: следующий сегмент обязан пойти в сеть по старой ссылке.
    element.currentTime = 40;
    const recovered = await waitFor(() => recoveries() > before, 30_000);
    if (!recovered) {
      uiLog('error', `FAIL плеер: протухшая ссылка не дошла до восстановления (состояние «${state()}», ${element.currentTime.toFixed(1)} с)`);
      element.pause();
      await back();
      return;
    }
    const resumed = await waitFor(() => state() === 'playing' && element.currentTime > 40.2, 20_000);
    const at = element.currentTime;
    const steps = recoveries() - before;
    // После восстановления играем с места сбоя: не раньше и не дальше 2 с
    // (плюс секунда на сам опрос).
    const ok = resumed && at >= 39.5 && at - 40 <= 3;
    uiLog(
      ok ? 'info' : 'error',
      ok
        ? `OK   плеер: ссылка протухла на 40 с — размотал заново за ${steps} шаг(а), играет с ${at.toFixed(1)} с`
        : `FAIL плеер: после протухшей ссылки — играет ${resumed}, позиция ${at.toFixed(1)} с, шагов ${steps}`,
    );
    element.pause();
    await back();
  }, { segmentDelayMs: 1_500 });
}

/**
 * Без шанса на восстановление (всё отвечает 410) плеер честно показывает
 * ошибку с «Повторить», а не крутится вечно.
 */
export async function checkPlayerGiveUp(open: () => unknown): Promise<void> {
  await onFixture(
    async () => {
      open();
      await showEpisodes();
      screen().querySelector<HTMLElement>('.episode-open')?.click();
      const failed = await waitFor(() => state() === 'error', 40_000);
      const pane = player()?.querySelector('.player-error[role="alert"]');
      const retry = [...(pane?.querySelectorAll('button') ?? [])].some((b) => b.textContent?.includes('Повторить'));
      uiLog(
        failed && retry ? 'info' : 'error',
        failed && retry
          ? `OK   плеер: при мёртвом источнике — ошибка с «Повторить»: «${pane?.querySelector('p')?.textContent?.trim().slice(0, 80)}»`
          : `FAIL плеер: мёртвый источник — состояние «${state()}», кнопка «Повторить» ${retry}`,
      );
      // «Подробности» есть, и в них нет адресов прокси с сессионным токеном.
      const details = pane?.querySelector('details')?.textContent ?? '';
      const native = !!player()?.hasAttribute('data-player-native');
      const clean = !details.includes('127.0.0.1') && !/[0-9a-f]{32}/.test(details);
      uiLog(
        native || (details.includes('Подробности') && clean) ? 'info' : 'error',
        native
          ? 'плеер: «Подробности» — у своей панели, здесь родные контролы'
          : details.includes('Подробности') && clean
            ? 'OK   плеер: у ошибки есть «Подробности», без адресов и токена'
            : `FAIL плеер: «Подробности» ${details ? 'с адресом или токеном' : 'нет'}`,
      );
      await back();
    },
    { allStatus: 410 },
  );
}

/**
 * Прогресс: пауза записывает секунду сразу, отметка серии в списке
 * обновляется по шине, а «Продолжить» видит запись.
 */
export async function checkPlayerProgress(open: () => unknown): Promise<void> {
  await onFixture(async () => {
    if (!(await startEpisode(open))) return;
    const element = video();
    if (!element) return;
    element.currentTime = 36;
    await waitFor(() => element.currentTime >= 36 && state() === 'playing', 10_000);
    element.pause();
    await sleep(800);
    const second = element.currentTime;
    const releaseId = Number(screen().querySelector<HTMLElement>('[data-release]')?.dataset.release);
    const entry = (await bridge.continueWatching(50)).find((item) => item.release_id === releaseId);
    const saved = entry ? Math.abs(entry.seconds - second) <= 1 : false;
    uiLog(
      saved ? 'info' : 'error',
      saved
        ? `OK   плеер: пауза записала ${entry?.seconds.toFixed(1)} с, «Продолжить» видит серию`
        : `FAIL плеер: пауза на ${second.toFixed(1)} с, а в «Продолжить» ${entry ? entry.seconds : 'нет записи'}`,
    );
    // Недосмотренная серия — «осталось N мин» (или доля, если длительность
    // неизвестна), DESIGN.md, строка серии.
    const mark = [...screen().querySelectorAll('.episode-mark .episode-left')]
      .map((node) => node.textContent?.trim() ?? '')
      .find((label) => /^(осталось \d+ мин|просмотрено \d+ %)$/.test(label));
    uiLog(
      mark ? 'info' : 'error',
      mark
        ? `OK   плеер: отметка серии обновилась без перезагрузки экрана — «${mark}»`
        : 'FAIL плеер: после записи прогресса отметки серии в списке нет',
    );
    // Уход с экрана тоже пишет прогресс: секунда переживает «назад».
    element.currentTime = 41;
    await sleep(400);
    await back();
    await sleep(500);
    const after = (await bridge.continueWatching(50)).find((item) => item.release_id === releaseId);
    const kept = after ? Math.abs(after.seconds - 41) <= 1.5 : false;
    uiLog(
      kept ? 'info' : 'error',
      kept
        ? `OK   плеер: «назад» записал ${after?.seconds.toFixed(1)} с`
        : `FAIL плеер: после «назад» в «Продолжить» ${after ? after.seconds : 'нет записи'} вместо 41`,
    );
    // Прибираемся: прогон не оставляет выдуманный прогресс.
    if (after) {
      await bridge.setWatchProgress(after.release_id, after.source_id, after.position, after.voiceover_id, 0, null, 'самопроверка', null);
    }
  });
}

/**
 * Жизненный цикл: скрытый экран отпускает движок и возвращается с той же
 * секунды; уничтоженный — отпускает его насовсем.
 */
export async function checkPlayerDispose(setView: (view: string) => void, open: () => unknown): Promise<void> {
  await onFixture(async () => {
    const before = liveEngines();
    if (!(await startEpisode(open))) return;
    const engine = player()?.dataset.playerEngine;
    const holder = player();
    await sleep(1500);
    const second = video()?.currentTime ?? 0;
    // Уход на другую вкладку: экран жив, но скрыт.
    const tab = document.querySelector<HTMLElement>('.nav-item[data-tab][aria-current="page"]')?.dataset.tab ?? 'catalog';
    setView(tab === 'overview' ? 'catalog' : 'overview');
    await sleep(800);
    const hiddenState = holder?.dataset.playerState;
    const hiddenVideo = holder?.querySelector('video');
    const released = hiddenState === 'idle' && !!hiddenVideo?.paused && liveEngines() === Math.max(before, 0);
    uiLog(
      released ? 'info' : 'error',
      released
        ? 'OK   плеер: скрытый экран поставил паузу и отпустил движок'
        : `FAIL плеер: скрытый экран — состояние «${hiddenState}», пауза ${hiddenVideo?.paused}, живых hls.js ${liveEngines()} (было ${before})`,
    );
    setView(tab);
    const back_ = await waitFor(
      () => state() === 'paused' && (video()?.readyState ?? 0) >= 1 && Math.abs((video()?.currentTime ?? 0) - second) <= 2,
      15_000,
    );
    const at = video()?.currentTime ?? 0;
    const same = back_ && Math.abs(at - second) <= 2;
    uiLog(
      same ? 'info' : 'error',
      same
        ? `OK   плеер: возврат на экран — источник снова с ${at.toFixed(1)} с, на паузе`
        : `FAIL плеер: возврат — состояние «${state()}», позиция ${at.toFixed(1)} вместо ${second.toFixed(1)}`,
    );
    await back();
    const freed = await waitFor(() => liveEngines() === Math.max(before, 0), 3_000);
    uiLog(
      freed || engine !== 'hls' ? 'info' : 'error',
      freed || engine !== 'hls'
        ? `OK   плеер: «назад» уничтожил плеер, живых hls.js ${liveEngines()}`
        : `FAIL плеер: после «назад» живых hls.js ${liveEngines()} (было ${before}) — движок не отпущен`,
    );
  });
}

/**
 * Живой прогон (`--live`): настоящая серия kodik через плеер экрана релиза —
 * размотка, прокси, hls.js. Фикстура здесь не участвует.
 */
export async function checkPlayerLive(open: () => unknown): Promise<void> {
  if (!(await startEpisode(open))) return;
  const engine = player()?.dataset.playerEngine ?? '';
  const src = video()?.currentSrc ?? '';
  const proxied = src.startsWith('blob:') || src.startsWith('http://127.0.0.1:');
  const ok = engine === 'hls' && proxied;
  uiLog(
    ok ? 'info' : 'error',
    ok
      ? `OK   плеер: kodik играет через hls.js и прокси (${video()?.currentTime.toFixed(1)} с, ${player()?.dataset.playerQuality}p)`
      : `FAIL плеер: kodik — движок «${engine}», источник ${src.slice(0, 60)}`,
  );
  video()?.pause();
  await back();
}

interface ScreenData {
  episodes: { position: number; url: string | null }[];
  voiceover_id: number | null;
  source_id: number | null;
}

/** Играет ли скачанный файл: родной движок, адрес `/local/`, метка плеера. */
function playsDownloaded(): { ok: boolean; why: string } {
  const element = video();
  const src = element?.currentSrc ?? '';
  const local = !!player()?.hasAttribute('data-player-local');
  const engine = player()?.dataset.playerEngine ?? '';
  const ok = local && engine === 'native' && /^http:\/\/127\.0\.0\.1:\d+\/[0-9a-f]+\/local\/\d+$/.test(src);
  return { ok, why: `метка ${local}, движок «${engine}», источник ${src.replace(/\/[0-9a-f]{32}\//, '/…/')}` };
}

/**
 * Офлайн (этап 4a, `docs/PLAYER.md` §4.13): серия, скачанная настоящим
 * загрузчиком (фикстура → сегменты → сборка MP4), играет при выключенной
 * сети — и с той же страницы релиза, и из библиотеки «Скачано». API
 * отключён выключателем, CDN фикстуры отвечает 503 на всё: если плеер
 * пойдёт в сеть, он не заиграет.
 */
export async function checkPlayerDownloaded(
  setView: (view: string) => void,
  open: () => unknown,
  releaseId: number,
): Promise<void> {
  await onFixture(async () => {
    open();
    if (!(await showEpisodes())) {
      uiLog('error', 'FAIL плеер офлайн: у релиза нет серий');
      return;
    }
    const anchor = screen().querySelector<HTMLElement>('.episode')?.dataset.anchor ?? '';
    const position = Number(anchor.replace('episode-', ''));
    const data = await invoke<ScreenData>('release_screen', { id: releaseId, voiceoverId: null, sourceId: null });
    const embed = data.episodes.find((episode) => episode.position === position)?.url;
    if (!embed || data.source_id == null || data.voiceover_id == null) {
      uiLog('error', `FAIL плеер офлайн: не нашёл ссылку ${position} серии`);
      await back();
      return;
    }
    const started = Date.now();
    await fixture({
      on: true,
      download: {
        embedUrl: embed,
        releaseId,
        sourceId: data.source_id,
        voiceoverId: data.voiceover_id,
        position,
        title: 'Фикстура',
      },
    });
    uiLog('info', `плеер офлайн: фикстура скачана и собрана в MP4 за ${Date.now() - started} мс`);
    const segments = (await fixtureStats()).segments;
    try {
      await invoke('simulate_offline', { on: true });
      await fixture({ on: true, allStatus: 503 });

      // 1. Страница релиза: тот же эмбед, ядро подменяет его файлом.
      screen().querySelector<HTMLElement>('.episode-open')?.click();
      const playing = await waitFor(() => state() === 'playing' && (video()?.currentTime ?? 0) > 0.5, 15_000);
      const first = playsDownloaded();
      uiLog(
        playing && first.ok ? 'info' : 'error',
        playing && first.ok
          ? 'OK   плеер офлайн: скачанная серия играет со страницы релиза без сети'
          : `FAIL плеер офлайн: со страницы релиза — состояние «${state()}», ${first.why}`,
      );
      const element = video();
      if (playing && element) {
        // Метки пропуска без сети взять негде — они запомнены при загрузке.
        element.currentTime = 6;
        // Метки дошли — ⏩ в ряду называет пропуск опенинга.
        const skip = await waitFor(
          () => player()?.querySelector('[data-player-control="skip"]')?.getAttribute('aria-label') === 'Пропустить опенинг',
          6_000,
        );
        uiLog(
          skip ? 'info' : 'error',
          skip
            ? 'OK   плеер офлайн: ⏩ — «Пропустить опенинг» по меткам, запомненным при загрузке'
            : 'FAIL плеер офлайн: на 6 с скачанной серии ⏩ не называет пропуск опенинга',
        );
        // Перемотка за середину — это Range по файлу.
        element.currentTime = 40;
        const sought = await waitFor(() => state() === 'playing' && element.currentTime > 40.5, 10_000);
        uiLog(
          sought ? 'info' : 'error',
          sought
            ? `OK   плеер офлайн: перемотка по файлу — играет с ${element.currentTime.toFixed(1)} с`
            : `FAIL плеер офлайн: перемотка на 40 с — состояние «${state()}», ${element.currentTime.toFixed(1)} с`,
        );
        const menuNote = player()?.dataset.playerQuality === '720';
        uiLog(
          menuNote ? 'info' : 'error',
          menuNote
            ? 'OK   плеер офлайн: качество скачанного — 720p, как при загрузке'
            : `FAIL плеер офлайн: качество скачанного «${player()?.dataset.playerQuality}»`,
        );
        element.pause();
      }
      await back();

      // 2. Библиотека «Скачано»: вход, который работает и без страницы релиза.
      setView('downloads');
      await waitFor(() => !!screen().querySelector('.downloads'), 5_000);
      [...screen().querySelectorAll<HTMLElement>('[role="tab"]')]
        .find((tab) => tab.textContent?.includes('Скачано'))
        ?.click();
      const button = await waitFor(() => !!screen().querySelector('[data-downloads-play]'), 8_000);
      if (!button) {
        uiLog('error', 'FAIL плеер офлайн: в «Скачано» нет кнопки «Смотреть» у скачанной серии');
      } else {
        screen().querySelector<HTMLElement>('[data-downloads-play]')?.click();
        const fromLibrary = await waitFor(
          () => state() === 'playing' && (video()?.currentTime ?? 0) > 0.5 && playsDownloaded().ok,
          15_000,
        );
        uiLog(
          fromLibrary ? 'info' : 'error',
          fromLibrary
            ? 'OK   плеер офлайн: «Смотреть» в «Скачано» играет без сети'
            : `FAIL плеер офлайн: из «Скачано» — состояние «${state()}», ${playsDownloaded().why}`,
        );
        video()?.pause();
        screen().querySelector<HTMLElement>('[data-downloads-close]')?.click();
        await waitFor(() => !player(), 3_000);
      }
      const after = (await fixtureStats()).segments;
      uiLog(
        after === segments ? 'info' : 'error',
        after === segments
          ? 'OK   плеер офлайн: ни одного запроса к CDN за время просмотра'
          : `FAIL плеер офлайн: к CDN ушло ${after - segments} запрос(ов) сегментов`,
      );
      setView('catalog');
    } finally {
      await invoke('simulate_offline', { on: false }).catch(() => undefined);
      await fixture({ on: true, forgetDownload: true }).catch(() => undefined);
    }
  });
}
