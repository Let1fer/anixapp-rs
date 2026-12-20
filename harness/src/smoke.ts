/**
 * Самопроверка фронта: прогоняет путь пользователя без участия человека
 * и пишет вердикты в лог процесса.
 *
 * Нужна потому, что кликнуть в окно автоматически нельзя, а скриншот
 * ненадёжен: окно перекрывается, на спящем дисплее он вовсе чёрный.
 *
 * Запуск: `VITE_SMOKE=1 cargo tauri dev`.
 */
import {
  asBridgeError,
  bridge,
  callCounts,
  closeWindow,
  freezeEarlyThemes,
  invoke,
  getCurrentWindow,
  LogicalSize,
  uiLog,
  type Release,
} from './bridge';

// `hls.js` подключает сама страница проверки: самопроверка не должна тянуть
// зависимости фронта.
interface HlsInstance {
  on: (event: unknown, cb: (event: unknown, data: { fatal: boolean; details: string }) => void) => void;
  loadSource: (url: string) => void;
  attachMedia: (video: HTMLVideoElement) => void;
  destroy: () => void;
}
declare const Hls: {
  isSupported: () => boolean;
  new (config?: unknown): HlsInstance;
  Events: { ERROR: unknown };
};
import {
  checkActionSheet,
  checkBackClosesOverlay,
  checkBackButton,
  // Зона W1: переносы названий, шрифт 130 %, папки коллекций, контраст.
  checkCollectionFolders,
  checkLargeText,
  checkTextContrast,
  checkHeaderSignIn,
  checkHeroBar,
  checkNavIcons,
  checkPhoneBack,
  checkShortcutHint,
  checkDeepLink,
  checkBackNavigation,
  checkCardMeta,
  checkFullscreen,
  checkCatalogTabs,
  checkTabStrip,
  checkTabStrips,
  checkTabsScrollAway,
  checkListRowsLook,
  checkCatalogToolbar,
  checkCardTitleWords,
  checkCatalogSubtitle,
  checkSearchEmpty,
  checkSearchFranchise,
  checkCatalogSortMenu,
  checkCollectionSearch,
  checkHeaderScope,
  checkListSearch,
  checkListSearchTabs,
  checkListsCollections,
  checkCollectionsEntry,
  checkListsControls,
  checkCollectionDescription,
  checkHint,
  checkLists,
  checkListsView,
  checkListsSkeletons,
  checkCollectionPage,
  checkCollectionHero,
  checkCollectionSorts,
  checkSkeletonShape,
  checkShowAll,
  checkSignInAction,
  checkSignInForm,
  checkSignUpForms,
  checkQrSignIn,
  checkActionRow,
  checkAgeBadge,
  checkCollectionsSignIn,
  checkDotPhrases,
  checkEmptyAction,
  checkSignUpInvite,
  checkFilterRows,
  checkOverviewHero,
  checkPickLabels,
  checkPlatformSettings,
  checkBehaviourSettings,
  checkSearchClear,
  checkAvatars,
  checkComments,
  checkCommentWriteAnonymous,
  checkEpisodeRow,
  checkEpisodesPage,
  checkLastEpisode,
  checkPhoneHero,
  checkRecommended,
  checkRelated,
  checkReleasePanel,
  checkVoiceoverCounts,
  // Зона R2: панель одним рядом, порядок блоков, тон серии, пустой блок
  // комментариев, цель под пальцем и сворачивание ветки ответов.
  checkPanelRow,
  checkEpisodesBeforeComments,
  checkEpisodeTone,
  checkEpisodeCurrent,
  checkCommentFoot,
  checkCommentThread,
  checkMyRating,
  checkFavoriteHeart,
  checkFieldFocus,
  checkToastDedup,
  checkSectionSpacing,
  checkControlsFlushLeft,
  checkCatalogFirstFrame,
  checkDownloadsPhone,
  checkDownloadsPause,
  checkDownloadDialog,
  checkReleaseHeroUx2,
  checkReleaseVoiceLine,
  checkReleaseCaption,
  checkEpisodeStateButton,
  checkCollectionTile,
  checkMotionPass,
  checkCardHoverActions,
  checkRailArrows,
  checkSchedule,
  checkSettingsSections,
  checkProfileStats,
  checkHeroTargets,
  checkCommentsEmpty,
  checkRepliesToggle,
  checkActionSheetScrolled,
  checkDescription,
  checkFacts,
  checkLabelsFit,
  checkListStats,
  checkFiguresGroup,
  checkMenuAnchoring,
  checkReleaseLayout,
  checkReleaseHeroGrid,
  checkPhoneSearch,
  checkProfile,
  checkProfileSocialTabs,
  checkProfileFriendsAnonymous,
  checkPhoneShell,
  checkReroll,
  checkPullRefresh,
  checkOffline,
  checkStaleReturn,
  checkGridWindow,
  checkSafeArea,
  checkSystemBack,
  checkTouchFeedback,
  checkDisplayFont,
  checkNoStaleSkeletons,
  checkRating,
  checkSearch,
  checkSearchAll,
  checkSearchLayout,
  checkStatusBadge,
  checkCardFavorite,
  checkCardProgress,
  checkPosterFrame,
  checkListTonesAndBlack,
  checkTitles,
  checkGridWidths,
  checkImageFade,
  checkCollections,
  checkOverviewBlocks,
  checkQuickTiles,
  checkPopular,
  checkShowAllShelf,
  checkDiscussing,
  checkOwnProfile,
  checkProfileCover,
  checkTouchTargets,
  checkTabbarCurrent,
  checkShelves,
  checkRailCards,
  checkSpeed,
  checkImageWeight,
  checkInfiniteScroll,
  checkKeyboardBack,
  checkNestedScroll,
  checkResumeSelection,
  checkTabSwitch,
  checkScreenMotion,
  checkRowActions,
  // Зона T2: контуры у нажимаемого, пилюля поиска и сетка на телефоне.
  checkNoOutlines,
  checkSearchPill,
  checkGridDensity,
  // Зона S2: тема и шина входа. Зона T1: загрузки кнопкой в шапке,
  // экран со своей шапкой и полка истории без заголовка.
  checkTheme,
  checkDownloadsButton,
  checkDetailHeader,
  checkHistoryShelf,
  checkAuthBus,
  // Зона U1: шапка телефона, экран фильтра, поиск людей, «Ещё случайный».
  checkPhoneHeader,
  checkFilterScreen,
  checkPeopleSearch,
  reportFullscreenSupport,
  reportPlayerPlatform,
  measureEngine,
  measureTheatre,
  walkLayout,
  // Зона V2: правила дизайн-системы — регистр подписей, слои, шкала текста.
  checkLabelCase,
  checkZIndexTokens,
  checkPhoneTypeScale,
  // Зона DS: дизайн-система, этап 10 — APCA, значки набора, роли цвета.
  checkApca,
  checkNonTextContrast,
  checkMinFontSize,
  checkIconTokens,
  checkNoLiteralColors,
  checkPlayerTheme,
  checkOverlayEdges,
  checkErrorNotEmpty,
  watchErrors,
  // DS7: состояния и настройки.
  checkSettingsSwitches,
  checkStateSurfaces,
} from './diagnose';
import { checkPhoneLayout, checkPlayerAndroid, isAndroid } from './player-android';
import { captureScreens, captureSkeletons } from './capture';
import { measureFrames } from './frames';
import { checkShotsMobile } from './shots';
import {
  checkPlayerAutohide,
  checkPlayerDisposeTimers,
  checkPlayerSpeedSplit,
  checkPlayerPanels,
  checkPlayerAutoQuality,
  checkPlayerAutoSkip,
  checkPlayerExtras,
  checkPlayerNextStart,
  checkPlayerContinueShelf,
  checkPlayerNextStartLive,
  checkPlayerSession,
  checkPlayerBuffering,
  checkPlayerEpisodes,
  checkPlayerFullscreen,
  checkPlayerKeys,
  checkPlayerNext,
  checkPlayerOffline,
  checkPlayerPanel,
  checkPlayerQuality,
  checkPlayerRace,
  checkPlayerReveal,
  checkPlayerSkip,
  checkPlayerSkipButton,
  checkPlayerStreamingPause,
  checkPlayerTwoStacks,
} from './player-panel';
import {
  checkPlayerDispose,
  checkPlayerDownloaded,
  checkPlayerEngines,
  checkPlayerGiveUp,
  checkPlayerLive,
  checkPlayerProgress,
  checkPlayerRecovery,
  fixture,
} from './player';

async function step<T>(name: string, action: () => Promise<T>): Promise<T> {
  try {
    const value = await action();
    uiLog('info', `OK   ${name}`);
    return value;
  } catch (error) {
    uiLog('error', `FAIL ${name}: ${asBridgeError(error).message}`);
    throw error;
  }
}

/** Во что обошлась одна проверка. */
interface Spent {
  name: string;
  ms: number;
  /** Вызовов моста — почти все уходят в сеть. */
  calls: number;
  /** Загруженных ресурсов: постеры и кадры через прокси. */
  loads: number;
}

const spent: Spent[] = [];

const flags = new URLSearchParams(location.search);

/**
 * Живая сеть: `&net=1`. Без него ответы API приходят из кассеты (ADR-016),
 * а то, чего кассета не заменит — размотка kodik и само видео, — пропускается.
 * Ставит `scripts/smoke.sh --live` или `--record`.
 */
const live = flags.get('net') === '1';

/**
 * Тихий прогон: `&quiet=1` (по умолчанию у `scripts/smoke.sh`, выключает
 * `--show`). Окно стоит за краем экрана без фокуса, а полный экран не
 * включается: полный экран элемента WebKit делает отдельным пространством
 * macOS, и прогон мелькал на весь экран. Плеер, получив отказ, уходит
 * в «театр» внутри окна — его проверки принимают оба пути. Сам Fullscreen
 * API остаётся включённым, и `reportFullscreenSupport` проверяет его
 * по-настоящему; полный экран элемента целиком — видимым прогоном.
 */
const quiet = flags.get('quiet') === '1';
if (quiet && !isAndroid()) {
  Element.prototype.requestFullscreen = function requestFullscreen() {
    return Promise.reject(new DOMException('тихий прогон: полный экран выключен', 'NotAllowedError'));
  };
  const prototype = Object.getPrototypeOf(getCurrentWindow()) as { setFullscreen: (on: boolean) => Promise<void> };
  prototype.setFullscreen = async () => undefined;
}

/**
 * Набор проверок: `&only=release,menu` — только те, чьё имя содержит одно из
 * слов (без регистра) или попадает в набор из [`SUITES`]. Полный прогон —
 * без флага. Для работы над одним экраном: минута вместо шести.
 */
const SUITES: Record<string, string[]> = {
  // Экран релиза и всё, что на нём живёт.
  release: [
    'Release', 'Related', 'Recommended', 'Rating', 'Facts', 'Titles', 'Description', 'Menu',
    'Episode', 'Voiceover', 'Comments', 'CommentWrite', 'Replies', 'AgeBadge', 'ActionRow', 'ListStats',
    'LabelsFit', 'Speed', 'ResumeSelection', 'PanelRow', 'LastEpisode', 'Hero', 'RowActions',
    // Второй проход (`docs/archive/UX-PASS-2.md`): страница релиза, полки, интервалы.
    'ReleaseHeroUx2', 'RailArrows', 'SectionSpacing', 'MyRating', 'FavoriteHeart',
    // V11: диалог «Скачать серии» (№ 6), группа оценок (№ 3), линия ветки
    // (№ 15), подпись под кнопкой (№ 2), «В коллекцию» (№ 17).
    'DownloadDialog', 'FiguresGroup', 'CommentThread', 'ReleaseCaption', 'CollectionTile',
    // Проход improve-app (`docs/ux/`): строка озвучки, колонка серий.
    'ReleaseVoiceLine', 'MotionPass',
    // «Ещё случайный» и верхняя строка — круглые кнопки поверх обложки.
    'Reroll', 'DetailHeader',
  ],
  // Навигация: стеки, «назад», переходы, меню разделов.
  nav: [
    'Back', 'TabSwitch', 'ScreenMotion', 'DeepLink', 'NestedScroll', 'Tabbar', 'PhoneShell',
    'PhoneBack', 'DetailHeader',
  ],
  // Телефонная раскладка.
  phone: [
    'Phone', 'Tabbar', 'SafeArea', 'TouchTargets', 'TouchFeedback', 'PullRefresh',
    // Второй проход: загрузки строками, пилюля, настройки разделами.
    'DownloadsPhone', 'DownloadsPause', 'SearchPill', 'SettingsSections',
    // V11, № 3: группа «Оценки и списки» — телефонная раскладка.
    'FiguresGroup',
  ],
  // Каталог, поиск, списки.
  catalog: [
    'Catalog', 'Search', 'Lists', 'List', 'Grid', 'Card', 'InfiniteScroll', 'Filter',
    // Второй проход: действия карточки, ряд управления, первый кадр, поля.
    'CardHoverActions', 'ControlsFlushLeft', 'CatalogFirstFrame', 'FieldFocus', 'ToastDedup',
    // Проход improve-app (`docs/ux/`).
    'CardTitleWords', 'CatalogSubtitle', 'SearchEmpty',
    // Ревью самопроверки (2026-12-05): форма заготовок, строки «Списков».
    'SkeletonShape', 'TabsScrollAway',
    // V11, № 12: рамка постера.
    'PosterFrame',
  ],
  overview: [
    'Overview', 'Shelves', 'Shelf', 'Discussing', 'QuickTiles', 'Popular', 'RailCards',
    // Второй проход: стрелки полок, интервалы, расписание неделей.
    'RailArrows', 'SectionSpacing', 'Schedule',
  ],
  profile: ['Profile', 'History', 'Avatars', 'ProfileStats', 'TabsScrollAway'],
  collections: ['Collection', 'SkeletonShape'],
  // Шторка действий и жесты над релизом.
  actions: ['ActionSheet', 'RowActions', 'StatusBadge'],
  // Плеер на фикстуре (`docs/PLAYER.md`, этап 1).
  player: ['Player'],
  // Правила дизайн-системы (`docs/archive/DESIGN-MIGRATION.md`, этап 10).
  design: [
    'Contrast', 'MinFontSize', 'IconTokens', 'LiteralColors', 'PlayerTheme', 'OverlayEdges',
    'ErrorNotEmpty', 'NavIcons', 'TabbarCurrent', 'ZIndex', 'LabelCase', 'TypeScale', 'CardMeta',
    'CatalogToolbar', 'ListsControls',
    // DS7: состояния и настройки.
    'SettingsSwitches', 'StateSurfaces',
    // V11, № 12: тона списков в светлой теме и ступени чёрной.
    'ListTones',
  ],
  // Вход: форма пароля, QR (V11, № 16), разделы настроек.
  auth: ['SignIn', 'QrSignIn', 'SettingsSections', 'HeaderSignIn'],
};

const only: string[] | null = (() => {
  const raw = flags.get('only');
  if (!raw) return null;
  return raw
    .split(',')
    .map((word) => word.trim())
    .filter(Boolean)
    .flatMap((word) => SUITES[word.toLowerCase()] ?? [word])
    .map((word) => word.toLowerCase());
})();

function wanted(name: string): boolean {
  return !only || only.some((word) => name.toLowerCase().includes(word));
}

const totalCalls = (): number => [...callCounts().values()].reduce((sum, count) => sum + count, 0);
const totalLoads = (): number => performance.getEntriesByType('resource').length;

/**
 * Прогоняет проверку и запоминает, во что она обошлась.
 *
 * Без замера оптимизировать самопроверку — гадать: десять минут и сотни
 * запросов размазаны по сотне проверок. Упавшая проверка больше не рвёт
 * прогон: исключение пишется в лог, остальные идут дальше.
 */
async function timed(name: string, run: () => unknown): Promise<void> {
  freezeEarlyThemes();
  if (!wanted(name)) return;
  const started = performance.now();
  const calls = totalCalls();
  const loads = totalLoads();
  const width = window.innerWidth;
  try {
    await run();
  } catch (error) {
    uiLog('error', `FAIL ${name} упала: ${String(error)}`);
  }
  // Проверка, сузившая окно, обязана его вернуть: иначе все следующие
  // «десктопные» проверки молча идут на телефонной ширине — так и было,
  // пока этого никто не сторожил.
  if (Math.abs(window.innerWidth - width) > 1) {
    uiLog('error', `FAIL ${name} оставила окно шириной ${window.innerWidth} вместо ${width}`);
  }
  spent.push({
    name,
    ms: performance.now() - started,
    calls: totalCalls() - calls,
    loads: totalLoads() - loads,
  });
}

/** Сводка: самые дорогие проверки и самые частые команды моста. */
function reportSpent(startedAt: number): void {
  const total = performance.now() - startedAt;
  const sum = (pick: (item: Spent) => number) => spent.reduce((acc, item) => acc + pick(item), 0);
  uiLog(
    'info',
    `замер: ${spent.length} проверок, ${(total / 1000).toFixed(0)} с всего,`
      + ` в проверках ${(sum((item) => item.ms) / 1000).toFixed(0)} с,`
      + ` вызовов моста ${totalCalls()}, ресурсов ${totalLoads()}`,
  );
  for (const item of [...spent].sort((a, b) => b.ms - a.ms).slice(0, 25)) {
    uiLog(
      'info',
      `замер: ${(item.ms / 1000).toFixed(1).padStart(5)} с`
        + ` ${String(item.calls).padStart(4)} выз. ${String(item.loads).padStart(4)} рес.  ${item.name}`,
    );
  }
  const commands = [...callCounts().entries()].sort((a, b) => b[1] - a[1]).slice(0, 15);
  uiLog('info', `замер: команды — ${commands.map(([cmd, count]) => `${cmd} ${count}`).join(', ')}`);
}

interface CassetteStats {
  mode: string;
  hits: number;
  misses: number;
  missed: string[];
}

/**
 * Сколько ответов API пришло из кассеты, а сколько из сети. Промахи в
 * режиме воспроизведения — новые запросы: они дописаны в кассету, и
 * следующий прогон обойдётся без сети (ADR-016).
 */
async function reportCassette(): Promise<void> {
  const stats = await invoke<CassetteStats | null>('cassette_stats').catch(() => null);
  if (!stats) {
    uiLog('info', `кассета: выключена — ответы API из сети${live ? '' : ' (а флага net нет)'}`);
    return;
  }
  uiLog(
    'info',
    `кассета: ${stats.mode}, из записи ${stats.hits}, из сети ${stats.misses}`
      + (stats.missed.length ? ` — впервые: ${stats.missed.slice(0, 8).join(' | ')}` : ''),
  );
}

/** Играет `url` и ждёт первого реально отрисованного кадра. */
function play(url: string, timeoutMs = 25_000): Promise<string> {
  return new Promise((resolve, reject) => {
    const video = document.createElement('video');
    video.muted = true;
    video.playsInline = true;
    // За пределами вьюпорта: проверяем воспроизведение, а не вид.
    video.style.cssText = 'position:fixed;left:-9999px;width:320px';
    document.body.append(video);

    let hls: HlsInstance | null = null;
    const done = (outcome: () => void): void => {
      clearTimeout(timer);
      hls?.destroy();
      video.remove();
      outcome();
    };
    const timer = setTimeout(
      () => done(() => reject(new Error(`таймаут ${timeoutMs} мс`))),
      timeoutMs,
    );

    video.addEventListener('loadedmetadata', () => {
      // Кнопка субтитров в родных контролах бесполезна ровно тогда, когда
      // дорожек нет: показывать её незачем. Меряем на живом потоке.
      const tracks = Array.from(video.textTracks).map(
        (track) => `${track.kind}/${track.language || '?'}/${track.label || '?'}`,
      );
      uiLog(
        'info',
        `дорожек субтитров: ${video.textTracks.length}` +
          (tracks.length ? ` — ${tracks.join(', ')}` : ''),
      );
      // Кнопку субтитров WebKit может рисовать и без текстовых дорожек —
      // из-за групп в самом манифесте. Смотрим, что там на самом деле.
      void fetch(url)
        .then((response) => response.text())
        .then((manifest) => {
          const media = manifest
            .split('\n')
            .filter((line) => line.startsWith('#EXT-X-MEDIA'))
            .map((line) => line.slice(0, 90));
          uiLog(
            'info',
            media.length
              ? `группы в манифесте (${media.length}): ${media.join(' | ')}`
              : 'в манифесте нет ни одной группы EXT-X-MEDIA',
          );
        })
        .catch((error) => uiLog('info', `манифест не прочитался: ${String(error)}`));
    });

    video.addEventListener('timeupdate', () => {
      // Ждём именно движения времени: `playing` срабатывает до первого кадра.
      if (video.currentTime > 0) done(() => resolve(useHls ? 'hls.js' : 'нативный HLS'));
    });

    // `hls.js` подключает фронт, а на этом шаге плеера ещё нет. WKWebView
    // играет HLS сам (`canPlayType` → `maybe`), поэтому проверка не
    // пропускается, а идёт нативным путём.
    const useHls = typeof Hls !== 'undefined' && Hls.isSupported();
    if (useHls) {
      hls = new Hls({ enableWorker: true });
      hls.on(Hls.Events.ERROR, (_event, data) => {
        if (data.fatal) done(() => reject(new Error(data.details)));
      });
      hls.loadSource(url);
      hls.attachMedia(video);
    } else {
      video.src = url;
    }
    void video.play().catch(() => {
      // Автовоспроизведение может быть заблокировано — ждём timeupdate.
    });
  });
}

export async function runSmoke(): Promise<void> {
  uiLog('info', '--- самопроверка началась ---');
  // На Android плеер живёт только в полном экране (ADR-019), а
  // синтетический щелчок жеста не даёт — общие проверки плеера шли бы в
  // театре. Метка оставляет им плеер на странице; путь «только полный
  // экран» проверяет `checkPlayerAndroid` настоящими касаниями, сняв её.
  // Только здесь, в начале прогона, а не при загрузке модуля: модуль
  // грузится и в обычной сборке, и метка, поставленная при загрузке,
  // выключала полный экран у человека (телефон, 2026-11-08).
  if (isAndroid()) document.documentElement.setAttribute('data-smoke-inline', '');
  // Буфер замеров ресурсов по умолчанию — 250 записей, а прогон грузит
  // тысячи постеров: без этого счёт ресурсов встал бы на первой сотне.
  performance.setResourceTimingBufferSize(1_000_000);
  const startedAt = performance.now();

  // Ошибка в компоненте иначе видна только в консоли вебвью, куда не
  // заглянуть: снаружи это выглядит как пустой экран без объяснений.
  window.addEventListener('error', (event) =>
    uiLog('error', `FAIL ошибка вебвью: ${event.message} (${event.filename}:${event.lineno})`),
  );
  window.addEventListener('unhandledrejection', (event) =>
    uiLog('error', `FAIL необработанный отказ: ${String(event.reason)}`),
  );

  // На кассете видео тоже не ходит в сеть: размотка любой серии отдаёт
  // фикстуру (`docs/PLAYER.md` §7.2). Живой прогон играет настоящий kodik.
  if (!live) {
    await fixture({ on: true }).then(
      () => uiLog('info', 'видео: фикстура вместо kodik — прогон на кассете'),
      (error: unknown) => uiLog('info', `видео: фикстуры нет (${String(error)})`),
    );
  }

  // Нужен и в обходе вёрстки, поэтому объявлен снаружи попытки.
  let opened: Release | null = null;
  uiLog(
    'info',
    `вебвью: MSE=${'MediaSource' in window}, ` +
      `hls.js=${typeof Hls !== 'undefined' && Hls.isSupported()}, ` +
      `WebGPU=${'gpu' in navigator}`,
  );
  // От этих трёх зависит, сколько компонентов придётся писать руками:
  // `popover` даёт верхний слой и закрытие по клику мимо, `<dialog>` —
  // ловушку фокуса и Escape, anchor-positioning — привязку меню к кнопке.
  uiLog(
    'info',
    'платформа: ' +
      [
        `popover=${Object.prototype.hasOwnProperty.call(HTMLElement.prototype, 'popover')}`,
        `dialog.showModal=${typeof HTMLDialogElement !== 'undefined' && typeof HTMLDialogElement.prototype.showModal === 'function'}`,
        `anchor-name=${CSS.supports('anchor-name', '--x')}`,
        `position-area=${CSS.supports('position-area', 'bottom')}`,
        `content-visibility=${CSS.supports('content-visibility', 'auto')}`,
        `:has=${CSS.supports('selector(:has(*))')}`,
        `view-transitions=${typeof document.startViewTransition === 'function'}`,
        `view-transition-name=${CSS.supports('view-transition-name', 'x')}`,
        `pointer-coarse=${matchMedia('(pointer: coarse)').matches}`,
        // От этого зависит, нужен ли hls.js вообще: если вебвью играет HLS
        // сам, плеер можно свести к обычному <video>.
        `native-hls=${document.createElement('video').canPlayType('application/vnd.apple.mpegurl') || 'нет'}`,
      ].join(', '),
  );

  reportFullscreenSupport();
  reportPlayerPlatform();
  // Формула контраста — раньше всех вердиктов, которые на ней стоят; за
  // ошибками следим весь прогон, вердикт — в `checkErrorNotEmpty`.
  checkApca();
  watchErrors();

  try {
    const ongoing = await step('каталог: онгоинги', () =>
      bridge.filterReleases({ sort: 'last_update', status: 'airing', category: null }),
    );
    uiLog('info', `онгоингов на странице: ${ongoing.content.length}, всего ${ongoing.total_count}`);

    // Списки ведут себя по-разному в зависимости от входа, и проверять надо
    // обе ветки — какая именно доступна, зависит от того, вошёл ли пользователь.
    const account = await bridge.currentAccount();
    try {
      const list = await bridge.bookmarks('watching');
      uiLog(
        account ? 'info' : 'error',
        account
          ? `OK   свой список «смотрю»: ${list.total_count}`
          : 'FAIL список отдался без входа',
      );
    } catch (error) {
      const { kind } = asBridgeError(error);
      const expected = !account && kind === 'not_signed_in';
      uiLog(
        expected ? 'info' : 'error',
        expected
          ? 'OK   списки без входа просят войти'
          : `FAIL список не прочитался: ${kind}`,
      );
    }

    const page = await step('поиск', () => bridge.searchReleases('наруто'));
    const release = page.content[0];
    if (!release) throw new Error('пустая выдача');
    opened = release;
    uiLog('info', `релиз: ${release.title_ru ?? release.title_original} (#${release.id})`);

    const voiceovers = await step('озвучки', () => bridge.voiceovers(release.id));

    // Ищем озвучку, у которой есть Kodik: он в приоритете.
    let picked: { voiceoverId: number; sourceId: number } | null = null;
    for (const voiceover of voiceovers) {
      const sources = await bridge.sources(release.id, voiceover.id);
      const kodik = sources.find((s) => s.name.toLowerCase() === 'kodik');
      if (kodik) {
        picked = { voiceoverId: voiceover.id, sourceId: kodik.id };
        break;
      }
    }
    if (!picked) throw new Error('ни у одной озвучки нет Kodik');
    uiLog('info', `OK   источник Kodik найден`);

    const episodes = await step('серии', () =>
      bridge.episodes(release.id, picked.voiceoverId, picked.sourceId),
    );
    const embed = episodes[0]?.url;
    if (!embed) throw new Error('у первой серии нет ссылки');

    // Размотка kodik и видео — это CDN, а не API: кассета их не заменит.
    // Их проверяет живой прогон (`scripts/smoke.sh --live`).
    if (!live) {
      uiLog('info', 'размотка и воспроизведение не проверены: прогон на кассете, нужен --live');
    } else {
      const playback = await step('размотка и проксирование', () =>
        bridge.preparePlayback(embed),
      );
      uiLog(
        'info',
        `выбрано ${playback.quality}p из [${playback.variants.map((v) => v.quality).join(', ')}]`,
      );
      const marks = playback.skip;
      uiLog(
        'info',
        marks
          ? `метки пропуска: опенинг ${marks.opening ? `${marks.opening.start}-${marks.opening.end}` : 'нет'}, ` +
              `эндинг ${marks.ending ? `${marks.ending.start}-${marks.ending.end}` : 'нет'}`
          : 'метки пропуска: источник не дал',
      );
      if (!playback.url.startsWith('http://127.0.0.1:')) {
        uiLog('error', `FAIL наружу ушла непроксированная ссылка: ${playback.url}`);
        return;
      }

      const via = await step('воспроизведение', () => play(playback.url));
      uiLog('info', `OK   видео играет через ${via}`);
      // План плеера, замер M1: какой MediaSource выберет hls.js.
      await measureEngine(playback.url);
    }

    // `nowrite=1` — прогон под настоящим входом (разовый, с разрешения
    // владельца): прогресс и очередь не пишутся — со входом ядро отправило
    // бы отметку серии в чужой аккаунт.
    const first = episodes[0];
    if (!first) throw new Error('список серий пуст');
    if (flags.get('nowrite') === '1') {
      uiLog('info', 'запись прогресса и очереди пропущена: nowrite=1');
    } else {
    // Прогресс просмотра: запись и чтение через настоящее хранилище.
    await step('запись прогресса', () =>
      bridge.setWatchProgress(
        first.release_id,
        first.source_id,
        first.position,
        picked.voiceoverId,
        421.5,
        1440,
        'самопроверка',
        null,
      ),
    );
    const resume = await step('чтение прогресса', () =>
      bridge.resumePosition(first.release_id, first.source_id, first.position),
    );
    uiLog(
      resume === 421.5 ? 'info' : 'error',
      resume === 421.5
        ? 'OK   продолжение с 421.5 с'
        : `FAIL прогресс не вернулся: ${resume}`,
    );
    // Очередь загрузок: постановка и снятие, без реального скачивания —
    // серия весит двести мегабайт, качать её на каждой самопроверке незачем.
    const id = await step('постановка в очередь', () =>
      bridge.enqueueDownload(
        release.id,
        picked.voiceoverId,
        picked.sourceId,
        first.position,
        'самопроверка',
        embed,
      ),
    );
    const queue = await step('чтение очереди', () => bridge.downloads());
    const mine = queue.find((entry) => entry.id === id);
    uiLog(
      mine ? 'info' : 'error',
      mine
        ? `OK   в очереди: «${mine.title}», состояние ${mine.status.state}`
        : 'FAIL запись не появилась в очереди',
    );
    // Обычно запись сразу снимается: серия весит двести мегабайт, качать её
    // на каждой самопроверке незачем. С VITE_SMOKE_DOWNLOAD=1 загрузка идёт
    // до конца — так проверяется весь путь вместе с рабочим процессом.
    if (false) {
      uiLog('info', 'загрузка оставлена в очереди — рабочий процесс её подхватит');
    } else {
      await step('снятие из очереди', () => bridge.removeDownload(id));
    }

    // Прибираемся: самопроверка идёт по настоящему хранилищу и не должна
    // оставлять в нём выдуманный прогресс. Ноль ядро не считает возобновимым.
    const unfinished = await step('список «Продолжить»', () =>
      bridge.continueWatching(),
    );
    uiLog(
      unfinished.some((u) => u.release_id === first.release_id) ? 'info' : 'error',
      unfinished.some((u) => u.release_id === first.release_id)
        ? `OK   в списке «Продолжить» ${unfinished.length} запись(ей)`
        : 'FAIL записи нет в списке «Продолжить»',
    );

    await bridge.setWatchProgress(
      first.release_id,
      first.source_id,
      first.position,
      picked.voiceoverId,
      0,
      null,
      'самопроверка',
      null,
    );
    }
  } catch {
    // Каждый шаг уже сообщил о себе.
  } finally {
    // Путь просмотра через ядро — одной строкой замера: он идёт до обхода.
    spent.push({
      name: 'путь просмотра (ядро)',
      ms: performance.now() - startedAt,
      calls: totalCalls(),
      loads: totalLoads(),
    });
    // Обход вёрстки по всем экранам и ширинам.
    const hooks = window as unknown as {
      __anixSetView?: (v: string) => void;
      __anixOpenRelease?: (r: unknown) => void;
    };
    // Крючки выставляет фронт, когда смонтировался. Путь через ядро на
    // кассете проходит за десятую долю секунды — раньше, чем фронт успевает,
    // и без ожидания обход молча пропускался: «зелёный» прогон из одной
    // проверки. Медленная сеть эту гонку прятала.
    const mountedBy = performance.now() + 20_000;
    while (!hooks.__anixSetView && performance.now() < mountedBy) {
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    if (!hooks.__anixSetView) {
      uiLog('error', 'FAIL крючки фронта не появились за 20 с — обход вёрстки не состоялся');
    } else {
      const setView = hooks.__anixSetView;
      uiLog('info', '--- обход вёрстки ---');
      // «Герой-мерзавец»: у него много кадров, и полоса кадров — самое
      // подозрительное место на странице релиза.
      const dense = await bridge.release(20247).catch(() => null);
      const target = dense ?? opened;
      if (dense) uiLog('info', `плотная карточка: ${dense.title_ru}, кадров ${dense.screenshots.length}`);
      // Снимки экранов для разбора интерфейса (`docs/ux/`) — только по явному
      // `--only=capture`, в полный прогон не входят.
      // `--only=capture-release` — только экраны, в имени которых есть слово.
      const capture = only?.find((word) => word.startsWith('capture'));
      if (capture === 'capture-skeleton') {
        await timed(capture, () => captureSkeletons(
          setView,
          target && hooks.__anixOpenRelease ? () => hooks.__anixOpenRelease?.(target) : undefined,
        ));
      } else if (capture === 'capture-frames') {
        await timed(capture, () => measureFrames(
          setView,
          target && hooks.__anixOpenRelease ? () => hooks.__anixOpenRelease?.(target) : undefined,
        ));
      } else if (capture) {
        await timed(capture, () => captureScreens(
          setView,
          target && hooks.__anixOpenRelease ? () => hooks.__anixOpenRelease?.(target) : undefined,
          capture.slice('capture-'.length),
        ));
      }
      // Раньше обхода: подсказка живёт на «Расписании», а экраны не
      // размонтируются — своё состояние она читает один раз, при первом
      // показе экрана. Обход открывает и «Расписание» тоже, и после него
      // возвращать подсказку через ядро уже некому: компонент её больше
      // не перечитает.
      await timed('checkHint', () => checkHint(setView));
      await timed('walkLayout', () => walkLayout(
        setView,
        target ? () => hooks.__anixOpenRelease?.(target) : undefined,
      ));
      await timed('checkImageWeight', () => checkImageWeight(setView));
      await timed('checkCatalogTabs', () => checkCatalogTabs(setView));
      await timed('checkTabStrip', () => checkTabStrip(setView));
      await timed('checkCatalogToolbar', () => checkCatalogToolbar(setView));
      // Проход improve-app (`docs/ux/`): F3, F7, F5.
      await timed('checkCardTitleWords', () => checkCardTitleWords(setView));
      await timed('checkCatalogSubtitle', () => checkCatalogSubtitle(setView));
      await timed('checkSearchEmpty', () => checkSearchEmpty(setView));
      await timed('checkSearchFranchise', () => checkSearchFranchise(setView));
      checkCatalogFirstFrame();
      await timed('checkControlsFlushLeft', () => checkControlsFlushLeft(setView));
      await timed('checkCatalogSortMenu', () => checkCatalogSortMenu(setView));
      await timed('checkCardMeta', () => checkCardMeta(setView));
      await timed('checkLists', () => checkLists(setView));
      await timed('checkListsControls', () => checkListsControls(setView));
      await timed('checkListsView', () => checkListsView(setView));
      await timed('checkListsSkeletons', () => checkListsSkeletons(setView));
      await timed('checkSignInAction', () => checkSignInAction(setView));
      await timed('checkSettingsSections', () => checkSettingsSections(setView));
      await timed('checkQrSignIn', () => checkQrSignIn(setView));
      await timed('checkSignInForm', () => checkSignInForm(setView));
      await timed('checkFieldFocus', () => checkFieldFocus(setView));
      await timed('checkToastDedup', () => checkToastDedup());
      await timed('checkSignUpForms', () => checkSignUpForms(setView));
      await timed('checkShowAll', () => checkShowAll(setView));
      await timed('checkSearch', () => checkSearch(setView));
      await timed('checkSearchAll', () => checkSearchAll(setView));
      // Раскладка поиска: одно поле, на десктопе — в пилюле шапки.
      await timed('checkSearchLayout', () => checkSearchLayout(setView));
      await timed('checkStatusBadge', () => checkStatusBadge(setView));
      await timed('checkCardFavorite', () => checkCardFavorite(setView));
      await timed('checkCardProgress', () => checkCardProgress(setView));
      await timed('checkPosterFrame', () => checkPosterFrame(setView));
      await timed('checkCardHoverActions', () => checkCardHoverActions(setView));
      await timed('checkActionSheet', () => checkActionSheet(setView));
      await timed('checkBackClosesOverlay', () => checkBackClosesOverlay(setView));
      // Сразу за ней и на прокрученном экране: обход вёрстки оставляет
      // каталог прокрученным, и шторка обязана этого не замечать.
      await timed('checkActionSheetScrolled', () => checkActionSheetScrolled(setView));
      await timed('checkAvatars', () => checkAvatars());
      await timed('checkProfile', () => checkProfile(setView));
      await timed('checkProfileStats', () => checkProfileStats(setView));
      await timed('checkProfileSocialTabs', () => checkProfileSocialTabs(setView));
        await timed('checkProfileFriendsAnonymous', () => checkProfileFriendsAnonymous(setView));
      await timed('checkOwnProfile', () => checkOwnProfile(setView));
      await timed('checkProfileCover', () => checkProfileCover(setView));
      await timed('checkHistoryShelf', () => checkHistoryShelf(setView));
      await timed('checkGridWidths', () => checkGridWidths(setView));
      await timed('checkImageFade', () => checkImageFade(setView));
      await timed('checkPhoneShell', () => checkPhoneShell(setView));
      await timed('checkTabbarCurrent', () => checkTabbarCurrent(setView));
      await timed('checkHeaderScope', () => checkHeaderScope(setView));
      await timed('checkListSearch', () => checkListSearch(setView));
      await timed('checkListSearchTabs', () => checkListSearchTabs(setView));
      await timed('checkCollectionSearch', () => checkCollectionSearch(setView));
      await timed('checkPeopleSearch', () => checkPeopleSearch(setView));
      await timed('checkReroll', () => checkReroll(setView));
      await timed('checkPhoneSearch', () => checkPhoneSearch(
        setView,
        target && hooks.__anixOpenRelease
          ? () => hooks.__anixOpenRelease?.(target)
          : undefined,
      ));
      await timed('checkSearchPill', () => checkSearchPill(setView));
      await timed('checkPhoneHeader', () => checkPhoneHeader(setView));
      await timed('checkFilterScreen', () => checkFilterScreen(setView));
      await timed('checkGridDensity', () => checkGridDensity(setView));
      await timed('checkPhoneTypeScale', () => checkPhoneTypeScale(setView));
      await timed('checkPullRefresh', () => checkPullRefresh(setView));
      await timed('checkOffline', () => checkOffline(setView));
      await timed('measureTheatre', () => measureTheatre(setView));
      await timed('checkStaleReturn', () => checkStaleReturn(setView));
      await timed('checkSafeArea', () => checkSafeArea(setView));
      await timed('checkTouchFeedback', () => checkTouchFeedback());
      // Контуры — после обхода вёрстки: к этому месту прогона в разметке
      // живут все экраны, где успели побывать, и проверка видит их разом.
      await timed('checkNoOutlines', () => checkNoOutlines());
      await timed('checkLabelCase', () => checkLabelCase());
      await timed('checkZIndexTokens', () => checkZIndexTokens());
      await timed('checkNoLiteralColors', () => checkNoLiteralColors());
      await timed('checkDisplayFont', () => checkDisplayFont());
      await timed('checkCollections', () => checkCollections(setView));
      await timed('checkListsCollections', () => checkListsCollections(setView));
      await timed('checkCollectionsEntry', () => checkCollectionsEntry(setView));
      await timed('checkCollectionSorts', () => checkCollectionSorts(setView));
      // Форма заготовок против содержимого: ответ придержан самой проверкой.
      await timed('checkSkeletonShape', () => checkSkeletonShape(setView));
      await timed('checkCollectionPage', () => checkCollectionPage(setView));
      // V11, № 11: шапка коллекции частями релиза.
      await timed('checkCollectionHero', () => checkCollectionHero(setView));
      await timed('checkCollectionDescription', () => checkCollectionDescription(setView));
      // Полосы вкладок обходят и дни расписания. Подсказка оттуда читает своё
      // состояние один раз, при первом показе экрана, — поэтому `checkHint`
      // стоит раньше, перед обходом вёрстки, и сюда не переносится.
      await timed('checkTabStrips', () => checkTabStrips(setView));
      await timed('checkTabsScrollAway', () => checkTabsScrollAway(setView));
      await timed('checkListRowsLook', () => checkListRowsLook(setView));
      await timed('checkSchedule', () => checkSchedule(setView));
      await timed('checkShelves', () => checkShelves(setView));
      await timed('checkRailCards', () => checkRailCards(setView));
      await timed('checkRailArrows', () => checkRailArrows(
        setView,
        target && hooks.__anixOpenRelease ? () => hooks.__anixOpenRelease?.(target) : undefined,
      ));
      await timed('checkOverviewBlocks', () => checkOverviewBlocks(setView));
      await timed('checkSectionSpacing', () => checkSectionSpacing(
        setView,
        target && hooks.__anixOpenRelease ? () => hooks.__anixOpenRelease?.(target) : undefined,
      ));
      await timed('checkDiscussing', () => checkDiscussing(setView));
      await timed('checkTouchTargets', () => checkTouchTargets(setView));
      await timed('checkQuickTiles', () => checkQuickTiles(setView));
      // Вход в «Популярное» с десктопа: плиток там нет, ведёт полка.
      // После `checkQuickTiles`: та возвращает окно на прежнюю ширину.
      await timed('checkPopular', () => checkPopular(setView));
      // Последней из «Обзора»: она уходит на экран полки и возвращается,
      // а остальные проверки ждут сам «Обзор» в корне вкладки.
      await timed('checkShowAllShelf', () => checkShowAllShelf(setView));
      await timed('checkInfiniteScroll:catalog', () => checkInfiniteScroll(setView, 'catalog'));
      await timed('checkInfiniteScroll:lists', () => checkInfiniteScroll(setView, 'lists'));
      if (target && hooks.__anixOpenRelease) {
        const open = hooks.__anixOpenRelease;
        // Панель «Серии» у релиза — с 1360 (DESIGN.md, «Layout»), а окно
        // прогона — 1280: на нём релиз в одну панель, серии страницей.
        // Проверки релиза и плеера писались рядом с панелью, поэтому блок
        // идёт на 1440 и в конце возвращает окно. Телефонные проверки внутри
        // сужают окно сами и возвращают его к 1440. На Android окно не
        // меняется вовсе.
        const desk = window.innerWidth >= 720 && !isAndroid();
        const was = desk ? { width: window.innerWidth, height: window.innerHeight } : null;
        if (was && was.width < 1360) {
          await getCurrentWindow().setSize(new (LogicalSize())(1440, was.height));
          const started = performance.now();
          while (Math.abs(window.innerWidth - 1440) > 1 && performance.now() - started < 3_000) {
            await new Promise((resolve) => setTimeout(resolve, 20));
          }
        }
        await timed('checkBackNavigation', () => checkBackNavigation(setView, () => open(target)));
        await timed('checkTabSwitch', () => checkTabSwitch(setView));
        await timed('checkScreenMotion', () => checkScreenMotion(setView, () => open(target)));
        await timed('checkKeyboardBack', () => checkKeyboardBack(setView, () => open(target)));
        await timed('checkSystemBack', () => checkSystemBack(setView, () => open(target)));
        await timed('checkBackButton', () => checkBackButton(setView, () => open(target)));
        await timed('checkDeepLink', () => checkDeepLink(setView));
        await timed('checkNestedScroll', () => checkNestedScroll(setView, () => open(target)));
        await timed('checkResumeSelection', () => checkResumeSelection(() => open(target)));
        // Плеер на фикстуре: движки, восстановление, прогресс, жизненный цикл.
        await timed('checkPlayerEngines', () => checkPlayerEngines(() => open(target)));
        await timed('checkPlayerRecovery', () => checkPlayerRecovery(() => open(target)));
        await timed('checkPlayerGiveUp', () => checkPlayerGiveUp(() => open(target)));
        await timed('checkPlayerProgress', () => checkPlayerProgress(() => open(target)));
        await timed('checkPlayerDispose', () => checkPlayerDispose(setView, () => open(target)));
        // Своя панель, этап 2.
        await timed('checkPlayerPanel', () => checkPlayerPanel(() => open(target)));
        await timed('checkPlayerAutohide', () => checkPlayerAutohide(() => open(target)));
        await timed('checkPlayerDisposeTimers', () => checkPlayerDisposeTimers(() => open(target)));
        await timed('checkPlayerSpeedSplit', () => checkPlayerSpeedSplit(() => open(target)));
        await timed('checkPlayerPanels', () => checkPlayerPanels(() => open(target)));
        await timed('checkPlayerKeys', () => checkPlayerKeys(() => open(target)));
        await timed('checkPlayerFullscreen', () => checkPlayerFullscreen(setView, () => open(target)));
        await timed('checkPlayerTwoStacks', () => checkPlayerTwoStacks(setView, () => open(target)));
        await timed('checkPlayerSkip', () => checkPlayerSkip(() => open(target)));
        await timed('checkPlayerSkipButton', () => checkPlayerSkipButton(() => open(target)));
        await timed('checkPlayerStreamingPause', () => checkPlayerStreamingPause(() => open(target)));
        await timed('checkPlayerNext', () => checkPlayerNext(() => open(target)));
        await timed('checkPlayerRace', () => checkPlayerRace(() => open(target)));
        await timed('checkPlayerEpisodes', () => checkPlayerEpisodes(() => open(target)));
        await timed('checkPlayerReveal', () => checkPlayerReveal(() => open(target), target.id));
        await timed('checkPhoneLayout', () => checkPhoneLayout(() => open(target)));
        await timed('checkPlayerQuality', () => checkPlayerQuality(() => open(target)));
        await timed('checkPlayerAutoQuality', () => checkPlayerAutoQuality(() => open(target)));
        await timed('checkPlayerAutoSkip', () => checkPlayerAutoSkip(() => open(target)));
        await timed('checkPlayerExtras', () => checkPlayerExtras(() => open(target)));
        await timed('checkPlayerNextStart', () => checkPlayerNextStart(() => open(target)));
        await timed('checkPlayerSession', () => checkPlayerSession(() => open(target)));
        await timed('checkPlayerBuffering', () => checkPlayerBuffering(() => open(target)));
        // Запасной запрос к API — релиз, которого в кэше нет: другой id.
        await timed('checkPlayerOffline', () => checkPlayerOffline(setView, () => open(target), () => open({ ...target, id: target.id + 1 })));
        await timed('checkPlayerDownloaded', () => checkPlayerDownloaded(setView, () => open(target), target.id));
        await timed('checkPlayerContinueShelf', () => checkPlayerContinueShelf(setView, target.id));
        if (live) await timed('checkPlayerLive', () => checkPlayerLive(() => open(target)));
        if (live) await timed('checkPlayerNextStartLive', () => checkPlayerNextStartLive(() => open(target)));
        // Android: настоящие касания через `scripts/android-player.sh`.
        await timed('checkPlayerAndroid', () => checkPlayerAndroid(() => open(target)));
        // Ранний выход из проверки метку не вернул бы.
        if (isAndroid()) document.documentElement.setAttribute('data-smoke-inline', '');
        await timed('checkShotsMobile', () => checkShotsMobile(setView, () => open(target)));
        await timed('checkSpeed', () => checkSpeed(setView, () => open(target)));
        await timed('checkActionRow', () => checkActionRow(() => open(target)));
        await timed('checkRating', () => checkRating(() => open(target)));
        await timed('checkListStats', () => checkListStats(() => open(target)));
        await timed('checkFiguresGroup', () => checkFiguresGroup(() => open(target)));
        await timed('checkLabelsFit', () => checkLabelsFit(() => open(target)));
        await timed('checkFacts', () => checkFacts(() => open(target)));
        await timed('checkTitles', () => checkTitles(() => open(target)));
        await timed('checkDescription', () => checkDescription(() => open(target)));
        await timed('checkMenuAnchoring', () => checkMenuAnchoring(() => open(target)));
        await timed('checkReleaseLayout', () => checkReleaseLayout(() => open(target)));
        // Всё, что приехало вместе с новыми полями релиза. Идут после
        // раскладки: часть из них открывает другие релизы и меняет ширину
        // окна, и прежним проверкам это только мешало бы.
        await timed('checkAgeBadge', () => checkAgeBadge(open, target));
        await timed('checkReleasePanel', () => checkReleasePanel(open, target));
        await timed('checkRecommended', () => checkRecommended(open, target));
        await timed('checkRelated', () => checkRelated(open, target));
        await timed('checkRowActions', () => checkRowActions(setView, open, target));
        await timed('checkVoiceoverCounts', () => checkVoiceoverCounts(() => open(target)));
        await timed('checkComments', () => checkComments(open, target));
        await timed('checkCommentWriteAnonymous', () => checkCommentWriteAnonymous(open, target));
        await timed('checkRepliesToggle', () => checkRepliesToggle(open, target));
        await timed('checkCommentsEmpty', () => checkCommentsEmpty(open));
        await timed('checkEpisodeRow', () => checkEpisodeRow(() => open(target)));
        await timed('checkEpisodeTone', () => checkEpisodeTone(() => open(target)));
        // DS7: строка текущей серии, ряд комментария, своя оценка.
        await timed('checkEpisodeCurrent', () => checkEpisodeCurrent(() => open(target)));
        await timed('checkCommentFoot', () => checkCommentFoot(open, target));
        // V11, № 15: подпись момента выхода и линия ветки.
        await timed('checkCommentThread', () => checkCommentThread(open, target));
        await timed('checkMyRating', () => checkMyRating(() => open(target)));
        await timed('checkFavoriteHeart', () => checkFavoriteHeart(() => open(target)));
        await timed('checkReleaseHeroUx2', () => checkReleaseHeroUx2(() => open(target), target.id));
        await timed('checkReleaseHeroGrid', () => checkReleaseHeroGrid(() => open(target)));
        await timed('checkReleaseVoiceLine', () => checkReleaseVoiceLine(() => open(target)));
        // V11, № 6: диалог «Скачать серии» из меню серий.
        await timed('checkDownloadDialog', () => checkDownloadDialog(() => open(target)));
        await timed('checkReleaseCaption', () => checkReleaseCaption(() => open(target)));
        await timed('checkEpisodeStateButton', () => checkEpisodeStateButton(() => open(target)));
        await timed('checkCollectionTile', () => checkCollectionTile(() => open(target)));
        await timed('checkMotionPass', () => checkMotionPass(() => open(target)));
        await timed('checkHeroTargets', () => checkHeroTargets());
        await timed('checkPhoneHero', () => checkPhoneHero(() => open(target)));
        // Телефонные: меняют ширину окна и возвращают её обратно.
        await timed('checkPanelRow', () => checkPanelRow(open, target));
        await timed('checkEpisodesBeforeComments', () => checkEpisodesBeforeComments(open, target));
        await timed('checkLastEpisode', () => checkLastEpisode(open));
        await timed('checkEpisodesPage', () => checkEpisodesPage(open));
        // Зона T1: верхняя строка у экрана, который называет себя сам.
        // Тоже телефонная — меняет ширину окна и возвращает её.
        await timed('checkDetailHeader', () => checkDetailHeader(setView, () => open(target)));
        // Зона V1: строка по прокрутке и скрим у экранов с героем, одна
        // «назад» на телефоне. Телефонные — меняют ширину и возвращают.
        await timed('checkHeroBar', () => checkHeroBar(setView, () => open(target)));
        await timed('checkPhoneBack', () => checkPhoneBack(setView));
        // Последней в блоке: раздувает каталог до трёхсот карточек.
        await timed('checkGridWindow', () => checkGridWindow(setView, () => open(target)));
        // Зона W1: подпись выбора озвучки, строки фразами, вход из
        // коллекций релиза.
        await timed('checkPickLabels', () => checkPickLabels(() => open(target)));
        await timed('checkDotPhrases', () => checkDotPhrases(() => open(target)));
        await timed('checkCollectionsSignIn', () => checkCollectionsSignIn(setView, () => open(target)));
        if (was && was.width < 1360) {
          await getCurrentWindow().setSize(new (LogicalSize())(was.width, was.height));
          const started = performance.now();
          while (Math.abs(window.innerWidth - was.width) > 1 && performance.now() - started < 3_000) {
            await new Promise((resolve) => setTimeout(resolve, 20));
          }
        }
      }
      await timed('checkNoStaleSkeletons', () => checkNoStaleSkeletons(setView));
      // Зона W2: шрифт 130 % на 436 px, папки коллекций и контраст текста
      // в обеих темах. Контраст — после всех экранов, но до `checkTheme`:
      // он сам ставит тему атрибутом и возвращает прежнюю.
      await timed('checkLargeText', () => checkLargeText(setView));
      await timed('checkCollectionFolders', () => checkCollectionFolders(setView));
      await timed('checkTextContrast', () => checkTextContrast(
        setView,
        target && hooks.__anixOpenRelease
          ? () => hooks.__anixOpenRelease?.(target)
          : undefined,
      ));
      // Берут замеры обхода `checkTextContrast` (обе темы, две ширины);
      // запущенные отдельно (`--only`), обходят экраны сами.
      await timed('checkNonTextContrast', () => checkNonTextContrast(
        setView,
        target && hooks.__anixOpenRelease
          ? () => hooks.__anixOpenRelease?.(target)
          : undefined,
      ));
      await timed('checkMinFontSize', () => checkMinFontSize(
        setView,
        target && hooks.__anixOpenRelease
          ? () => hooks.__anixOpenRelease?.(target)
          : undefined,
      ));
      // Зона V1: значки навигации, подсказка клавиш, «Войти» в шапке.
      await timed('checkNavIcons', () => checkNavIcons());
      // По всему документу: к этому месту в разметке живут почти все экраны,
      // меню и плеер. Тема у `checkPlayerTheme` ставится и возвращается сама.
      await timed('checkIconTokens', () => checkIconTokens());
      await timed('checkOverlayEdges', () => checkOverlayEdges());
      await timed('checkPlayerTheme', () => checkPlayerTheme());
      // Зона V11-P: статусы списков по темам и ступени чёрной темы.
      await timed('checkListTonesAndBlack', () => checkListTonesAndBlack());
      await timed('checkShortcutHint', () => checkShortcutHint());
      await timed('checkHeaderSignIn', () => checkHeaderSignIn(setView));
      // Зона W1: поле поиска, шеврон фильтра, пустое состояние, настройки
      // по платформе, герой «Обзора».
      await timed('checkSearchClear', () => checkSearchClear(setView));
      await timed('checkFilterRows', () => checkFilterRows(setView));
      await timed('checkEmptyAction', () => checkEmptyAction(setView));
      await timed('checkSignUpInvite', () => checkSignUpInvite(setView));
      await timed('checkPlatformSettings', () => checkPlatformSettings(setView));
      await timed('checkBehaviourSettings', () => checkBehaviourSettings(setView));
      await timed('checkOverviewHero', () => checkOverviewHero(setView));
      // DS7: переключатели и «глаз» пароля в настройках; вид пустот и
      // подсказок по всему документу — к этому месту их в разметке почти все.
      await timed('checkSettingsSwitches', () => checkSettingsSwitches(setView));
      await timed('checkStateSurfaces', () => checkStateSurfaces());
      // Выключает сеть и возвращает её; сломанные экраны чинит «Повторить».
      await timed('checkErrorNotEmpty', () => checkErrorNotEmpty(setView));
      // Настройки и вход — последними: тема перекрашивает всё окно, а шина
      // входа перезапрашивает личные экраны целиком. Прежним проверкам это
      // только мешало бы.
      await timed('checkTheme', () => checkTheme(setView));
      await timed('checkDownloadsButton', () => checkDownloadsButton(setView));
      await timed('checkDownloadsPhone', () => checkDownloadsPhone(setView));
      // V11, № 7: пауза и шапка «Загрузок».
      await timed('checkDownloadsPause', () => checkDownloadsPause(setView));
      await timed('checkAuthBus', () => checkAuthBus(setView));
      await timed('checkFullscreen', () => checkFullscreen());
    }
    reportSpent(startedAt);
    await reportCassette();
    if (only) uiLog('info', `набор: только ${flags.get('only')} — это не полный прогон`);
    uiLog('info', '--- самопроверка завершена ---');
  }
}

/**
 * Прогон вместе с уборкой: окно закрывается за собой.
 *
 * Иначе оставленное окно висит до `pkill`, а `pkill` по `tauri dev` бьёт
 * по обёртке cargo и приложение переживает его вместе с занятым портом.
 * Оставить окно открытым можно явно — `?smoke=1&keep=1`, когда прогон
 * смотрят глазами.
 */
/**
 * Тур по экранам для ревью глазами: `?smoke=1&tour=1&keep=1`.
 *
 * Ничего не проверяет — ходит по экранам и после каждого пишет в лог
 * `tour: <имя>`, по которому снаружи снимают окно. На маке у вебвью нет
 * CDP, и это единственный способ получить снимки всех экранов без рук.
 */
async function runTour(): Promise<void> {
  const hooks = window as unknown as {
    __anixSetView?: (view: string) => void;
    __anixOpenLink?: (link: { kind: string; id: number }) => void;
  };
  const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
  const screen = () => document.querySelector<HTMLElement>('.screen[data-active="true"]');
  const stop = async (name: string, settle = 2500) => {
    await wait(settle);
    uiLog('info', `tour: ${name}`);
    await wait(2200);
  };
  const back = async () => {
    document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
    await wait(800);
  };
  const sectionAction = (title: string): HTMLElement | null => {
    const head = [...document.querySelectorAll<HTMLElement>('.section-head')].find(
      (node) => node.querySelector('.section-title')?.textContent?.trim() === title,
    );
    return head?.querySelector<HTMLElement>('.section-action') ?? null;
  };

  try {
    await getCurrentWindow().setSize(new (LogicalSize())(1440, 900));
  } catch {
    uiLog('info', 'tour: размер окна не сменился');
  }
  await wait(1500);
  hooks.__anixSetView?.('overview');
  await stop('overview', 5000);
  hooks.__anixSetView?.('catalog');
  await stop('catalog', 4000);
  [...screen()?.querySelectorAll<HTMLElement>('button') ?? []]
    .find((b) => /Фильтр/.test(b.getAttribute('aria-label') ?? b.textContent ?? ''))
    ?.click();
  await stop('catalog-filters');
  [...screen()?.querySelectorAll<HTMLElement>('button') ?? []]
    .find((b) => /Фильтр/.test(b.getAttribute('aria-label') ?? b.textContent ?? ''))
    ?.click();
  hooks.__anixSetView?.('overview');
  await wait(1000);
  sectionAction('Популярное')?.click();
  await stop('popular', 4000);
  await back();
  hooks.__anixSetView?.('collections');
  await stop('collections', 4000);
  screen()?.querySelector<HTMLElement>('.collection-card')?.click();
  await stop('collection-page', 4000);
  await back();
  hooks.__anixSetView?.('catalog');
  await wait(600);
  hooks.__anixOpenLink?.({ kind: 'release', id: 609 });
  await stop('release', 5000);
  screen()?.scrollTo(0, 900);
  await stop('release-down', 1500);
  screen()?.scrollTo(0, 2400);
  await stop('release-down2', 1500);
  sectionAction('Комментарии')?.click();
  await stop('comments', 4000);
  await back();
  await back();
  hooks.__anixSetView?.('lists');
  await stop('lists');
  hooks.__anixSetView?.('profile');
  await stop('profile');
  hooks.__anixSetView?.('settings');
  await stop('settings');
  hooks.__anixSetView?.('search');
  await stop('search');
  hooks.__anixSetView?.('downloads');
  await stop('downloads');
  document.documentElement.setAttribute('data-theme', 'light');
  hooks.__anixSetView?.('catalog');
  await stop('catalog-light');
  hooks.__anixSetView?.('overview');
  await stop('overview-light');
  document.documentElement.setAttribute('data-theme', 'dark');
  await stop('конец', 500);
}

export async function runSmokeAndClose(): Promise<void> {
  try {
    if (location.search.includes('tour')) {
      await runTour();
      return;
    }
    await runSmoke();
  } finally {
    if (location.search.includes('keep') || location.hash.includes('keep')) {
      uiLog('info', 'окно оставлено открытым: попросили `keep`');
    } else {
      await closeWindow();
    }
  }
}
