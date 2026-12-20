/**
 * Мост для самопроверки: только то, что ей нужно.
 *
 * Отдельно от фронта намеренно. Самопроверка работает через DOM и команды
 * ядра, поэтому переживает смену фронта — сегодня она проверяет Leptos ровно
 * тем же кодом, каким вчера проверяла Svelte. Вкомпилированная во фронт, она
 * потеряла бы это свойство (см. `docs/ARCHITECTURE.md`).
 *
 * Обращается к `window.__TAURI__`, который включается `withGlobalTauri`:
 * пакетов `@tauri-apps/api` тут нет, чтобы не тянуть сборку фронта.
 */
interface TauriGlobal {
  core: { invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T> };
  window: {
    getCurrentWindow: () => {
      innerSize: () => Promise<{ toLogical: (scale: number) => { width: number; height: number } }>;
      scaleFactor: () => Promise<number>;
      setSize: (size: unknown) => Promise<void>;
      setFullscreen: (value: boolean) => Promise<void>;
      isFullscreen: () => Promise<boolean>;
      isFocused: () => Promise<boolean>;
      close: () => Promise<void>;
    };
    LogicalSize: new (width: number, height: number) => unknown;
  };
}

declare global {
  interface Window {
    __TAURI__: TauriGlobal;
  }
}

export const invoke = <T>(cmd: string, args?: Record<string, unknown>): Promise<T> =>
  window.__TAURI__.core.invoke<T>(cmd, args);

/** Сколько раз позвали каждую команду моста. */
const calls = new Map<string, number>();

/** Удалось ли подменить `invoke` счётчиком. */
let counting = false;

/**
 * Считает вызовы моста, подменяя `invoke` на обёртку.
 *
 * Единственный способ узнать, сколько запросов стоит открытие экрана:
 * снаружи это не видно, а изнутри фронта считать — значит мерить не то,
 * что делает фронт, а то, что он про себя думает.
 *
 * Само поле `core.invoke` только для чтения — присваивание падает с
 * «Attempted to assign to readonly property». Поэтому подменяем не поле,
 * а весь `core`: он у `__TAURI__` обычный. Если и это не выйдет, честно
 * говорим, что счётчика нет, — молча мерить нечего.
 */
/** Самое раннее `data-theme` окна — с загрузки самопроверки (этап 11). */
const themes: string[] = [];

/** Первое значение темы, которое застала самопроверка, и все смены за 3 с. */
export function earlyThemes(): string[] {
  return [...themes];
}

let themeObserver: MutationObserver | null = null;

function watchEarlyTheme(): void {
  const root = document.documentElement;
  const note = (): void => {
    const value = root.getAttribute('data-theme') ?? '(нет)';
    if (themes[themes.length - 1] !== value) themes.push(value);
  };
  note();
  themeObserver = new MutationObserver(note);
  themeObserver.observe(root, { attributes: true, attributeFilter: ['data-theme'] });
}

/**
 * Запуск кончился — дальше тему меняют сами проверки (фокус поля ставит
 * светлую на время замера), и в «первый кадр» это попадать не должно.
 */
export function freezeEarlyThemes(): void {
  themeObserver?.disconnect();
  themeObserver = null;
}

export function countCalls(): boolean {
  watchEarlyTheme();
  const tauri = window.__TAURI__;
  const core = tauri.core;
  const original = core.invoke.bind(core);
  // Самопроверка подключается лениво (`ui/index.html`, только при
  // `?smoke=1`), и на медленном эмуляторе «Каталог» успевает смонтироваться
  // и спросить вкладки раньше обёртки. Тогда «первый» перехваченный вызов —
  // уже повторный, на экране выдача, и скелетона ждать неоткуда: первый кадр
  // прошёл без нас, проверка честно говорит «не проверен».
  const late = !!document.querySelector('.catalog');
  const wrapper = <T>(cmd: string, args?: Record<string, unknown>): Promise<T> => {
    calls.set(cmd, (calls.get(cmd) ?? 0) + 1);
    // Первый ответ со вкладками каталога задерживается: так прогон видит
    // первый кадр «Каталога» «медленной сети» и проверяет, что на нём уже
    // скелетон, а не пустота (`docs/archive/UX-PASS-2.md`, 1.11).
    if (cmd === 'catalog_tabs' && calls.get(cmd) === 1 && !late) {
      watchFirstFrame();
      return new Promise((resolve) => setTimeout(resolve, FIRST_TABS_DELAY)).then(() =>
        original<T>(cmd, args));
    }
    if (holding?.(cmd)) {
      return new Promise<T>((resolve) => {
        parked.push(() => resolve(original<T>(cmd, args)));
      });
    }
    return original<T>(cmd, args);
  };
  try {
    Object.defineProperty(tauri, 'core', {
      value: { ...core, invoke: wrapper },
      configurable: true,
      writable: true,
    });
    counting = tauri.core.invoke !== original;
  } catch {
    counting = false;
  }
  return counting;
}

/** Какие вызовы придерживать (съёмка заготовок): `null` — никакие. */
let holding: ((cmd: string) => boolean) | null = null;
const parked: (() => void)[] = [];

/**
 * Придержать ответы ядра: экран, впервые спросивший данные, стоит на
 * заготовке, пока их не отпустят (`releaseHeld`). Только для съёмки — так
 * видно «медленную сеть» без сети. Работает поверх `countCalls`.
 */
export function holdCalls(which: (cmd: string) => boolean): boolean {
  holding = which;
  return counting;
}

/** Отпустить придержанное: ответы уходят в фронт в порядке вызовов. */
export function releaseHeld(): void {
  holding = null;
  for (const run of parked.splice(0)) run();
}

/** На сколько задерживается первый ответ со вкладками каталога. */
const FIRST_TABS_DELAY = 1_200;

/** Был ли в «Каталоге» скелетон, пока вкладки задерживались. */
const firstFrame = { watched: false, skeleton: false, mounted: false };

/** Следит за «Каталогом», пока ответ со вкладками задержан. */
function watchFirstFrame(): void {
  firstFrame.watched = true;
  const look = (): void => {
    if (document.querySelector('.catalog')) firstFrame.mounted = true;
    if (document.querySelector('.catalog .skeleton')) firstFrame.skeleton = true;
  };
  const observer = new MutationObserver(look);
  observer.observe(document.documentElement, { childList: true, subtree: true });
  setTimeout(() => {
    look();
    observer.disconnect();
  }, FIRST_TABS_DELAY);
}

/** Итог наблюдения за первым кадром «Каталога». */
export function catalogFirstFrame(): { watched: boolean; skeleton: boolean } {
  // Каталог не смонтирован, пока ответ задержан, — первого кадра не было.
  return { watched: firstFrame.watched && firstFrame.mounted, skeleton: firstFrame.skeleton };
}

/** Работает ли счётчик вызовов. */
export function countsAvailable(): boolean {
  return counting;
}

/** Снимок счётчиков: сколько раз что позвали к этому моменту. */
export function callCounts(): Map<string, number> {
  return new Map(calls);
}

/** Сколько раз позвали команду с прошлого снимка. */
export function callsSince(before: Map<string, number>, cmd: string): number {
  return (calls.get(cmd) ?? 0) - (before.get(cmd) ?? 0);
}

export const getCurrentWindow = () => window.__TAURI__.window.getCurrentWindow();

/**
 * Закрывает окно за собой.
 *
 * Прогон идёт без человека, и оставленное окно — это не только мусор на
 * экране: следующий запуск упирается в занятый порт 1420, а `pkill` по
 * `tauri dev` бьёт по обёртке cargo, но не по самому приложению, и окно
 * переживает «остановку» прогона. Поэтому закрывается изнутри.
 */
export async function closeWindow(): Promise<void> {
  try {
    await window.__TAURI__.window.getCurrentWindow().close();
  } catch (error) {
    // Чаще всего это отсутствующее право `core:window:allow-close`
    // в `src-tauri/capabilities/default.json`.
    uiLog('error', `FAIL окно не закрылось само: ${String(error)}`);
  }
}
export const LogicalSize = () => window.__TAURI__.window.LogicalSize;

/** Пишет в лог процесса: смотреть глазами на окно ненадёжно. */
export function uiLog(level: 'info' | 'warn' | 'error', message: string): void {
  void invoke('ui_log', { level, message }).catch(() => {
    // Лог — вспомогательный: его отказ не должен ронять проверку.
  });
}

export interface BridgeFailure {
  kind: string;
  message: string;
}

export function asBridgeError(error: unknown): BridgeFailure {
  if (error && typeof error === 'object' && 'kind' in error && 'message' in error) {
    return error as BridgeFailure;
  }
  return { kind: 'unknown', message: String(error) };
}

/** Команды, которыми пользуется самопроверка. */
export const bridge = {
  filterReleases: (filter: unknown, page = 0) =>
    invoke<{ content: unknown[]; total_count: number; has_more: boolean }>('filter_releases', {
      filter,
      page,
    }),
  release: (id: number) => invoke<Release | null>('release', { id }),
  /** `by` — поле, с которым сверяется запрос: title, studio, director, author. */
  searchReleases: (query: string, by = 'title', page = 0) =>
    invoke<{ content: Release[]; total_count: number }>('search_releases', { query, by, page }),
  bookmarks: (list: string, page = 0) =>
    invoke<{ content: Release[]; total_count: number }>('bookmarks', { list, page }),
  currentAccount: () =>
    invoke<{ login: string; avatar: string | null } | null>('current_account'),
  /// Профиль по номеру. Чужой доступен без входа.
  profile: (id: number) =>
    invoke<{ profile: { login: string; avatar: string | null } | null }>('profile', { id }),
  proxyBase: () => invoke<string>('proxy_base'),
  /** Платформа от ядра: `android`, `macos`, `windows`, `linux`. */
  platform: () => invoke<string>('platform'),
  /** Байты, штуки и попадания в кэш — считает прокси, а не вебвью. */
  imageStats: () => invoke<[number, number, number]>('image_stats'),
  imageStatsByWidth: () => invoke<[number, number, number][]>('image_stats_by_width'),
  voiceovers: (releaseId: number) => invoke<{ id: number; name: string }[]>('voiceovers', { releaseId }),
  sources: (releaseId: number, voiceoverId: number) =>
    invoke<{ id: number; name: string }[]>('sources', { releaseId, voiceoverId }),
  episodes: (releaseId: number, voiceoverId: number, sourceId: number) =>
    invoke<Episode[]>('episodes', { releaseId, voiceoverId, sourceId }),
  preparePlayback: (embedUrl: string, maxQuality: number | null = null) =>
    invoke<Playback>('prepare_playback', { embedUrl, maxQuality }),
  setWatchProgress: (
    releaseId: number,
    sourceId: number,
    position: number,
    voiceoverId: number,
    seconds: number,
    duration: number | null,
    title: string,
    image: string | null,
  ) =>
    invoke<void>('set_watch_progress', {
      releaseId,
      sourceId,
      position,
      voiceoverId,
      seconds,
      duration,
      title,
      image,
    }),
  resumePosition: (releaseId: number, sourceId: number, position: number) =>
    invoke<number | null>('resume_position', { releaseId, sourceId, position }),
  continueWatching: (limit = 10) => invoke<Unfinished[]>('continue_watching', { limit }),
  downloads: () => invoke<DownloadEntry[]>('downloads'),
  enqueueDownload: (
    releaseId: number,
    voiceoverId: number,
    sourceId: number,
    position: number,
    title: string,
    embedUrl: string,
  ) =>
    invoke<number>('enqueue_download', {
      releaseId,
      voiceoverId,
      sourceId,
      position,
      title,
      embedUrl,
    }),
  removeDownload: (id: number) => invoke<void>('remove_download', { id }),
  /** «Приостановить все» и «Продолжить все» (V11, № 7). */
  pauseDownloads: () => invoke<void>('pause_downloads'),
  resumeDownloads: () => invoke<void>('resume_downloads'),
  /** Настройки целиком: нужны ради списка закрытых подсказок. */
  settings: () => invoke<{ dismissed_hints: string[] }>('settings'),
  /**
   * Закрывает подсказку или возвращает её обратно.
   *
   * Возврат — не прихоть проверки: закрытие подсказки переживает перезапуск,
   * и без него проверка сработала бы ровно один раз за жизнь установки, а
   * дальше молчала бы — молчание же неотличимо от успеха.
   */
  setHintDismissed: (key: string, dismissed: boolean) =>
    invoke<void>('set_hint_dismissed', { key, dismissed }),
};

export interface Release {
  id: number;
  title_ru: string | null;
  title_original: string | null;
  image: string | null;
  screenshots: string[];
}

export interface Episode {
  release_id: number;
  source_id: number;
  position: number;
  url: string | null;
}

export interface Playback {
  url: string;
  quality: number;
  variants: { quality: number }[];
  skip: { opening: { start: number; end: number } | null; ending: { start: number; end: number } | null } | null;
}

export interface Unfinished {
  release_id: number;
  source_id: number;
  position: number;
  voiceover_id: number;
  seconds: number;
  duration: number | null;
  title: string;
  image: string | null;
}

export interface DownloadEntry {
  id: number;
  title: string;
  position: number;
  status: { state: string };
}
