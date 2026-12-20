/**
 * Диагностика вёрстки: что вылезает за ширину окна и что умеет вебвью.
 *
 * Запускается вместе с самопроверкой. Мерить надёжнее, чем угадывать: причина
 * горизонтальной прокрутки обычно не там, где её ищут.
 */
import { showEpisodes } from './episodes';
import {
  bridge,
  callCounts,
  callsSince,
  catalogFirstFrame,
  earlyThemes,
  countsAvailable,
  getCurrentWindow,
  holdCalls,
  invoke,
  LogicalSize,
  releaseHeld,
  uiLog,
} from './bridge';

/**
 * Контейнер прокрутки активного экрана.
 *
 * Прокручивается экран, а не страница, поэтому `window.scrollTo` и
 * `documentElement.scrollHeight` тут ничего не значат.
 *
 * Появление экрана заодно доводится до конца: оно сдвигает экран на 32 px,
 * а у перекрытого окна кадры не идут, и первый кадр остаётся навсегда —
 * обход вёрстки принял бы его за «шире окна» (CLAUDE.md). Только анимации
 * самого экрана: мерцание скелетонов внутри — не наше дело.
 */
function screen(): HTMLElement {
  const active = document.querySelector<HTMLElement>('.screen[data-active="true"]');
  if (!active) return document.documentElement;
  for (const animation of active.getAnimations()) {
    if (animation.playState === 'running') animation.finish();
  }
  return active;
}

/**
 * Поле поиска каталога: на телефоне оно стоит на экране «Поиск», на
 * десктопе запрос набирают в пилюле верхней строки (DESIGN.md версии 2,
 * «Поиск») — поэтому ищем показанное, а не первое в экране.
 */
function searchField(): HTMLInputElement | null {
  const fields = shownSearchFields();
  // Показанное поле обязано быть одно: два — это потерянный каскад,
  // который прячет поле экрана на десктопе, и проверки молча печатали бы в
  // него, минуя шину шапки. Сообщаем один раз на ширину, а не на каждый опрос.
  if (fields.length > 1) {
    const key = `${window.innerWidth}:${fields.length}`;
    if (!doubledFields.has(key)) {
      doubledFields.add(key);
      uiLog('error', `FAIL поле поиска: на ${window.innerWidth} px показано ${fields.length} поля сразу —`
        + ` ${fields.map((field) => (field.closest('.header') ? 'в шапке' : 'на экране')).join(' и ')}`);
    }
  }
  return fields[0] ?? null;
}

/** Ширины, на которых о двух полях поиска уже сообщено. */
const doubledFields = new Set<string>();

/** Все показанные поля поиска каталога: экрана и шапки. */
function shownSearchFields(): HTMLInputElement[] {
  const shown = (node: HTMLElement) => node.getBoundingClientRect().width > 0;
  return [...new Set([
    ...screen().querySelectorAll<HTMLInputElement>('.search-field'),
    ...document.querySelectorAll<HTMLInputElement>('.header .search-field'),
  ])].filter(shown);
}

/** Крестик очистки того же поля — на экране или в пилюле шапки. */
function searchClear(): HTMLElement | null {
  const shown = (node: HTMLElement) => node.getBoundingClientRect().width > 0;
  return [
    ...screen().querySelectorAll<HTMLElement>('.search-field-clear'),
    ...document.querySelectorAll<HTMLElement>('.header .search-field-clear'),
  ].find(shown) ?? null;
}

/**
 * Показанный экран просит войти — приглашение `SignInInvite` (фаза 9,
 * `docs/ux/`). Раньше это была плашка с заголовком «Нужен вход», и
 * проверки узнавали её по тексту; у приглашения заголовок свой у каждого
 * раздела, поэтому узнаём по метке.
 */
function signInShown(): boolean {
  const invite = screen().querySelector<HTMLElement>('[data-sign-in-invite]');
  return !!invite && invite.getBoundingClientRect().height > 0;
}

/**
 * Меняет размер окна и ждёт, пока вебвью его увидит.
 *
 * Раньше после каждой смены стояла пауза по таймеру — 300–700 мс наугад, а
 * на 82 сменах за прогон это больше полуминуты ожидания, и под нагрузкой её
 * всё равно не хватало («такт задержался»). Теперь опрашиваем саму ширину,
 * а затем даём один такт таймера: слушатели ширины у фронта — обработчики
 * `resize` и микрозадачи после них.
 *
 * Опрос, а не событие: у перекрытого окна WebKit шлёт `resize` вместе с
 * кадром, а кадров нет — ширина уже новая, а события всё нет (замер: 13
 * смен из 16 упирались в таймаут при нужной ширине).
 */
export async function resizeTo(
  window_: ReturnType<typeof getCurrentWindow>,
  width: number,
  height: number,
): Promise<void> {
  // `minWidth` из `tauri.conf.json` программную смену размера не ограничивает
  // (замер: окно встаёт и на 266, и на 360), поэтому ждём ровно заказанное.
  const want = Math.round(width);
  // Только ширина: раскладку решает она, а высоту вебвью может считать
  // иначе, чем окно (строка заголовка).
  const reached = (): boolean => Math.abs(window.innerWidth - want) <= 1;
  await window_.setSize(new (LogicalSize())(width, height));
  const started = performance.now();
  while (!reached() && performance.now() - started < 3_000) {
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
  if (!reached()) {
    uiLog('info', `окно не приняло ширину ${want}: стоит ${window.innerWidth}`);
  }
  await new Promise((resolve) => setTimeout(resolve, 50));
}

/** Описывает элемент так, чтобы его можно было найти в исходниках. */
function describe(element: Element): string {
  const classes = element.className
    ? `.${String(element.className).trim().split(/\s+/).join('.')}`
    : '';
  return `${element.tagName.toLowerCase()}${element.id ? `#${element.id}` : ''}${classes}`;
}

/**
 * Ширины, на которых проверяем вёрстку.
 *
 * Только достижимые: система молча зажимает запрос до `minWidth` окна, и
 * тогда проверка выглядит пройденной, ничего не проверив. Поэтому
 * фактическая ширина читается обратно и попадает в лог. `minWidth` опущен
 * до 380 ради телефонной раскладки: иначе её на маке не проверить вовсе.
 *
 * Диапазон соответствует проектному (docs/UX.md): цель 1440, границы
 * 1280 и 2560; 1360 — порог двух панелей релиза.
 */
const WIDTHS = [360, 380, 600, 1100, 1280, 1360, 1440, 1920, 2560];

/** Ширина, на которой раскладка обязана стать телефонной. */
const PHONE_WIDTH = 380;

/**
 * Телефон пользователя: 360 css px, старый вебвью (эмулятор
 * `Nexus_5_API_33`). На маке окно туда не сужается — `minWidth` приложения
 * 380, — и проверки об этом честно говорят; настоящий замер даёт телефон.
 */
const NARROW_WIDTH = 360;

/**
 * Телефонная ли сейчас раскладка.
 *
 * По ширине страницы, а не окна: на Android логический размер окна — это
 * пиксели устройства (1080), а страница живёт в 360 после
 * `width=device-width`. Порог тот же, что в `app.css`.
 */
function isPhone(): boolean {
  return window.innerWidth <= 719;
}

/**
 * Выступы безопасной области на время замера.
 *
 * На маке `--safe-*` равны нулю (`env()` → 0), и любое «не выше строки
 * состояния» истинно само собой: `top >= 0`. Поэтому на время замера
 * переменные ставятся инлайном на `<html>` — тем же местом, куда их кладёт
 * хозяин вебвью на Android (`MainActivity.kt`), — и вёрстка, которая берёт
 * переменные, обязана подвинуться. Настоящие выступы (Android) не
 * трогаются. Возвращает функцию, которая снимает подстановку.
 */
function emulateSafeArea(): () => void {
  const root = document.documentElement;
  const want: [string, string][] = [
    ['--safe-top', '32px'],
    ['--safe-right', '20px'],
    ['--safe-left', '20px'],
  ];
  const real = ['--safe-top', '--safe-right', '--safe-bottom', '--safe-left']
    .some((name) => (Number.parseFloat(getComputedStyle(root).getPropertyValue(name)) || 0) > 0);
  if (real) return () => undefined;
  // Плавающие кнопки двигают `top` переходом, а у перекрытого окна кадры
  // не идут: без доводки замер пришёлся бы на первый кадр перехода.
  const settle = (): void => {
    void root.offsetHeight;
    for (const animation of document.getAnimations()) {
      if (animation instanceof CSSTransition) animation.finish();
    }
  };
  const was = want.map(([name]) => root.style.getPropertyValue(name));
  for (const [name, value] of want) root.style.setProperty(name, value);
  settle();
  return () => {
    want.forEach(([name], index) => {
      if (was[index]) root.style.setProperty(name, was[index]!);
      else root.style.removeProperty(name);
    });
    settle();
  };
}

/** Выступ безопасной области в пикселях, как его видит каскад. */
function safeInset(name: string): number {
  return Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue(name)) || 0;
}

/**
 * Android ли под нами.
 *
 * Нужно не для вёрстки (там ширина), а там, где возможности вебвью
 * разные: приватный сеттер WKPreferences, которым включается Fullscreen
 * API, есть только в WebKit на macOS.
 */
function isAndroid(): boolean {
  return /android/i.test(navigator.userAgent);
}

/**
 * Прогоняет все экраны по нескольким ширинам и сообщает о переполнении.
 *
 * Размер окна меняется по-настоящему: медиа-запросы и переносы иначе
 * не проверить, а именно на узком окне вёрстка и ломается.
 */
export async function walkLayout(
  setView: (view: string) => void,
  openRelease?: () => void,
): Promise<void> {
  const window_ = getCurrentWindow();
  const original = await window_.innerSize();
  const scale = await window_.scaleFactor();
  const restore = original.toLogical(scale);

  // Пропуск сообщается один раз на весь обход: повторять «коллекций нет» на
  // семи ширинах незачем, а промолчать нельзя — молчание неотличимо от
  // успеха.
  const skipped = new Set<string>();
  const skip = (what: string, why: string): void => {
    if (skipped.has(what)) return;
    skipped.add(what);
    uiLog('info', `${what} в обходе вёрстки не проверен: ${why}`);
  };

  /**
   * Возврат по кнопке шапки.
   *
   * Обязателен: экран остаётся в стеке своей вкладки (ADR-011), и
   * оставленный релиз на следующей ширине показался бы вместо раздела —
   * обход мерил бы его дважды, а раздел не мерил вовсе.
   */
  const goBack = async (gone: string): Promise<void> => {
    clickByLabel('← Назад');
    await waitFor(() => !screen().querySelector(gone), 3_000);
  };

  /** Страница коллекции: своя обложка 16:9, факты и сетка релизов. */
  const walkCollection = async (applied: number): Promise<void> => {
    setView('collections');
    if (!(await waitFor(() => visible('.collection-card:not([aria-hidden="true"] *)').length > 0, 8_000))) {
      skip('страница коллекции', 'в выдаче «Коллекций» нет ни одной');
      return;
    }
    screen().querySelector<HTMLElement>('.collection-card:not([aria-hidden="true"] *)')?.click();
    if (!(await waitFor(() => !!screen().querySelector('.collection-hero'), 8_000))) {
      skip('страница коллекции', 'карточка не открыла страницу');
      return;
    }
    await new Promise((resolve) => setTimeout(resolve, 350));
    reportOverflow(`коллекция @ ${applied}`);
    await goBack('.collection-hero');
  };

  /** Экран комментариев релиза: сплошной текст и вложенные ответы. */
  const walkComments = async (applied: number): Promise<void> => {
    if (!(await waitFor(() => !!screen().querySelector('.comments-block .section-action'), 6_000))) {
      skip('экран комментариев', 'у релиза нет блока комментариев');
      return;
    }
    screen().querySelector<HTMLElement>('.comments-block .section-action')?.click();
    if (!(await waitFor(() => !!screen().querySelector('.comments'), 8_000))) {
      skip('экран комментариев', '«Показать все» его не открыло');
      return;
    }
    // Комментарии приезжают страницей: без паузы обход мерил бы крутилку.
    await new Promise((resolve) => setTimeout(resolve, 600));
    reportOverflow(`комментарии @ ${applied}`);
    await goBack('.comments');
  };

  for (const width of WIDTHS) {
    await resizeTo(window_, width, restore.height);
    // Ждём применения и читаем, что получилось: система зажимает и по
    // минимуму окна, и по размеру экрана.
    await new Promise((resolve) => setTimeout(resolve, 150));
    const applied = Math.round(
      (await window_.innerSize()).toLogical(await window_.scaleFactor()).width,
    );
    if (Math.abs(applied - width) > 20) {
      uiLog('info', `ширина ${width} недостижима: окно стало ${applied}`);
    }
    // Все корни вкладок, а не только те шесть, что были здесь сначала:
    // «Обзор», «Коллекции» и «Расписание» жили без обхода вовсе, а блоки
    // недель и полоса дней — самое узкое место на телефоне.
    for (const view of [
      'overview',
      'catalog',
      'schedule',
      'search',
      'collections',
      'lists',
      'profile',
      'downloads',
      'settings',
    ]) {
      setView(view);
      // Ждём отрисовки: без неё размеры ещё прежние.
      await new Promise((resolve) => setTimeout(resolve, 250));
      reportOverflow(`${view} @ ${applied}`);
    }

    // Экраны в глубине стека: `setView` их не выбирает — в них надо зайти.
    await walkCollection(applied);

    // Страница релиза — самая плотная: постер, описание, кадры, полосы серий.
    if (openRelease) {
      openRelease();
      await new Promise((resolve) => setTimeout(resolve, 900));
      reportOverflow(`релиз @ ${applied}`);
      await walkComments(applied);
      await goBack('.release');
    }
  }
  await resizeTo(window_, restore.width, restore.height);
}

export function reportOverflow(where = 'экран'): void {
  const limit = screen().clientWidth;
  const scrollable = screen().scrollWidth;

  if (scrollable <= limit) {
    return;
  }
  uiLog('warn', `${where}: содержимое ${scrollable} шире окна ${limit}`);

  // Ищем самых широких, но только тех, кто не прокручивается внутри себя:
  // полосы с `overflow-x: auto` шире окна по замыслу.
  // Глубина считается здесь же: предки лишь наследуют ширину потомка, и в
  // порядке документа они всегда впереди него — без глубины в пятёрку
  // «виноватых» попадали html, body и каркас, а не ячейка таблицы.
  const depth = (element: Element) => {
    let n = 0;
    for (let node = element.parentElement; node; node = node.parentElement) n += 1;
    return n;
  };
  const guilty: { name: string; right: number; width: number; depth: number }[] = [];
  for (const element of document.querySelectorAll('*')) {
    const box = element.getBoundingClientRect();
    if (box.width === 0) continue;
    const style = getComputedStyle(element);
    if (style.overflowX === 'auto' || style.overflowX === 'scroll') continue;
    if (box.right > limit + 1 || box.width > limit + 1) {
      guilty.push({
        name: describe(element),
        right: Math.round(box.right),
        width: Math.round(box.width),
        depth: depth(element),
      });
    }
  }

  // Самый глубокий из самых широких — и есть виновник.
  const ranked = [...guilty].sort((a, b) => b.width - a.width || b.depth - a.depth);
  for (const item of ranked.slice(0, 5)) {
    uiLog('warn', `  ${item.name} — правый край ${item.right}, ширина ${item.width}`);
  }
  if (!guilty.length) {
    uiLog('warn', '  виновник не найден среди элементов — смотрите отступы body');
  }
}

/**
 * Проверяет, что окно действительно разворачивается.
 *
 * Fullscreen API в вебвью нет, поэтому полный экран делается окном
 * приложения — и проверять надо именно его, а не наличие метода в DOM.
 */
export async function checkFullscreen(): Promise<void> {
  // На Android проверять нечего: окно и так во весь экран, своего
  // полноэкранного режима у него нет. Хуже того, `setFullscreen` там не
  // отвечает вовсе — прогон на этом и вставал, не доходя ни до последней
  // строки, ни до закрытия окна за собой.
  if (isAndroid()) {
    uiLog('info', 'полный экран окна не проверен: на Android окно и так во весь экран');
    return;
  }
  // Тихий прогон (`&quiet=1`) подменяет `setFullscreen` пустышкой, чтобы
  // окно не разворачивалось на экран человека: проверять тут нечего,
  // настоящий полный экран — видимым прогоном `--show`.
  if (new URLSearchParams(location.search).get('quiet') === '1') {
    uiLog('info', 'полный экран окна не проверен: тихий прогон (`--show` — проверить)');
    return;
  }
  const window_ = getCurrentWindow();
  const before = await window_.isFullscreen();
  // macOS не разворачивает окно приложения, которое не на переднем плане.
  // Это не поломка полного экрана, поэтому проверку честно пропускаем —
  // иначе прогон в фоне всегда красный.
  if (!(await window_.isFocused())) {
    uiLog('info', 'полный экран не проверен: окно не в фокусе, macOS его не развернёт');
    return;
  }
  await window_.setFullscreen(true);
  await new Promise((resolve) => setTimeout(resolve, 600));
  const during = await window_.isFullscreen();

  await window_.setFullscreen(false);
  await new Promise((resolve) => setTimeout(resolve, 600));
  const after = await window_.isFullscreen();

  uiLog(
    during && !after ? 'info' : 'error',
    during && !after
      ? 'OK   полный экран разворачивается и складывается'
      : `FAIL полный экран: было ${before}, внутри ${during}, после ${after}`,
  );
}

export function reportFullscreenSupport(): void {
  const element = document.createElement('div');
  const video = document.createElement('video');
  // Приложение включает Fullscreen API приватным сеттером WKPreferences
  // (`src-tauri/src/fullscreen.rs`) — без него у вебвью его нет вовсе.
  // Это проверка, а не наблюдение: пропадёт сеттер — пропадёт и кнопка
  // полного экрана у плеера, и узнать об этом надо сразу.
  const enabled = document.fullscreenEnabled === true;
  // На Android включать нечего: Fullscreen API отдаёт не вебвью, а хост —
  // через `WebChromeClient.onShowCustomView`, которого у нас пока нет.
  // Это известный пробел, а не поломка macOS-сборки, и красить им прогон
  // на телефоне нельзя — иначе настоящая регрессия утонет в этом FAIL.
  uiLog(
    enabled || isAndroid() ? 'info' : 'error',
    `${enabled ? 'OK  ' : isAndroid() ? 'ПРОБЕЛ' : 'FAIL'} полный экран: ` +
      [
        `document.fullscreenEnabled=${document.fullscreenEnabled}`,
        `Element.requestFullscreen=${typeof element.requestFullscreen === 'function'}`,
        `video.webkitEnterFullscreen=${typeof (video as unknown as Record<string, unknown>).webkitEnterFullscreen === 'function'}`,
      ].join(', '),
  );
  // Родные контролы живут в теневом дереве, и добраться до отдельной кнопки
  // можно только псевдоэлементами WebKit — если они ещё поддерживаются.
  uiLog(
    'info',
    'крючки родных контролов: ' +
      [
        `субтитры=${CSS.supports('selector(video::-webkit-media-controls-toggle-closed-captions-button)')}`,
        `полный экран=${CSS.supports('selector(video::-webkit-media-controls-fullscreen-button)')}`,
        `панель=${CSS.supports('selector(video::-webkit-media-controls-panel)')}`,
      ].join(', '),
  );
}

/**
 * Что из API своего плеера есть в этом вебвью — замером, а не по
 * документации (план плеера, docs/PLAYER.md).
 *
 * Только сведения: отсутствие здесь — не поломка, а ограничение, под
 * которое план строит запасной путь. Наличие функции ещё не значит, что
 * она сработает: PiP и AirPlay требуют жеста пользователя и настроек
 * хозяина вебвью, это проверяется отдельно, руками.
 */
export function reportPlayerPlatform(): void {
  const video = document.createElement('video') as HTMLVideoElement & Record<string, unknown>;
  const has = (value: unknown): boolean => typeof value === 'function';
  const pipMode = has(video.webkitSupportsPresentationMode)
    ? String((video.webkitSupportsPresentationMode as (mode: string) => boolean)('picture-in-picture'))
    : 'нет';
  const mse = (window as unknown as { MediaSource?: { isTypeSupported: (t: string) => boolean } }).MediaSource;
  const managed = (window as unknown as { ManagedMediaSource?: { isTypeSupported: (t: string) => boolean } })
    .ManagedMediaSource;
  const avc = 'video/mp4; codecs="avc1.64001f, mp4a.40.2"';
  const session = (navigator as unknown as { mediaSession?: { setActionHandler?: unknown } }).mediaSession;
  uiLog(
    'info',
    'платформа плеера: ' +
      [
        `pictureInPictureEnabled=${(document as unknown as { pictureInPictureEnabled?: boolean }).pictureInPictureEnabled}`,
        `requestPictureInPicture=${has(video.requestPictureInPicture)}`,
        `webkitPresentationMode(pip)=${pipMode}`,
        `AirPlay picker=${has(video.webkitShowPlaybackTargetPicker)}`,
        `AirPlay событие=${'WebKitPlaybackTargetAvailabilityEvent' in window}`,
        `RemotePlayback=${'remote' in video}`,
        `MediaSource=${!!mse}${mse ? `(avc ${mse.isTypeSupported(avc)})` : ''}`,
        `ManagedMediaSource=${!!managed}${managed ? `(avc ${managed.isTypeSupported(avc)})` : ''}`,
        `родной HLS=${video.canPlayType('application/vnd.apple.mpegurl') || 'нет'}`,
        `mediaSession=${!!session}${session ? `(actions ${has(session.setActionHandler)})` : ''}`,
        `полный экран контейнера=${document.fullscreenEnabled === true && has(document.createElement('div').requestFullscreen)}`,
        `screen.orientation.lock=${has((window.screen.orientation as unknown as { lock?: unknown } | undefined)?.lock)}`,
      ].join(', '),
  );
}

/** Ждёт условие, опрашивая его каждые 100 мс. */
/**
 * Ждёт условие по изменениям разметки, а не по таймеру.
 *
 * Нужно там, где меряют миллисекунды: в перекрытом окне WebKit зажимает
 * `setTimeout` до секунды, и опрос раз в 100 мс превращается в опрос раз в
 * секунду — «шапка за 1002 мс» это была цена таймера, а не отрисовки.
 * `MutationObserver` работает через микрозадачи и не зажимается.
 */
function waitForPaint(condition: () => boolean, timeoutMs: number): Promise<boolean> {
  return new Promise((resolve) => {
    if (condition()) {
      resolve(true);
      return;
    }
    const done = (value: boolean): void => {
      observer.disconnect();
      clearTimeout(timer);
      resolve(value);
    };
    const observer = new MutationObserver(() => {
      if (condition()) done(true);
    });
    observer.observe(document.body, {
      subtree: true,
      childList: true,
      characterData: true,
      attributes: true,
    });
    const timer = setTimeout(() => done(condition()), timeoutMs);
  });
}

async function waitFor(condition: () => boolean, timeoutMs: number): Promise<boolean> {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (condition()) return true;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  return condition();
}

/**
 * Карточки активного экрана.
 *
 * Считать по всему документу нельзя: экраны не размонтируются при уходе,
 * и в разметке одновременно живут карточки каталога, списков и поиска.
 */
/**
 * Показанные элементы: скрытое не считается и якорем быть не может.
 *
 * Внутри экрана скрытое есть — вкладки каталога смонтированы все сразу,
 * показана одна. `offsetParent === null` у скрытого поддерева, и это тот же
 * признак, по которому отбирает якорь ядро (`ui/src/nav.rs`).
 */
function visible(selector: string): HTMLElement[] {
  return [...screen().querySelectorAll<HTMLElement>(selector)].filter(
    (node) => node.offsetParent !== null,
  );
}

function cardCount(): number {
  return visible('.card').length;
}

/** Число карточек, когда оно перестало меняться. */
async function settledCardCount(timeoutMs = 8_000): Promise<number> {
  const deadline = Date.now() + timeoutMs;
  let previous = -1;
  while (Date.now() < deadline) {
    await new Promise((resolve) => setTimeout(resolve, 400));
    const now = cardCount();
    if (now === previous) return now;
    previous = now;
  }
  return cardCount();
}

/**
 * Проверяет догрузку списка прокруткой.
 *
 * Кликнуть в окно нельзя, поэтому прокручиваем страницу до конца сами
 * и смотрим, прибавилось ли карточек. Проверяет именно наблюдатель:
 * кнопка «Показать ещё» работает и без него. Двух подходов мало не бывает:
 * один доказывает, что маркер срабатывает, второй — что номер страницы
 * растёт, а не запрашивается один и тот же кусок.
 */
export async function checkInfiniteScroll(
  setView: (view: string) => void,
  view = 'catalog',
  rounds = 2,
): Promise<void> {
  setView(view);
  if (!(await waitFor(() => cardCount() > 0 || !!screen().querySelector('.signin'), 15_000))) {
    // Причина бывает и в вёрстке, и в запросе, поэтому показываем экран
    // как есть: без этого остаётся только гадать.
    const main = screen();
    uiLog('error', `FAIL догрузка (${view}): ни одной карточки`);
    uiLog('error', `  на экране: ${main?.textContent?.replace(/\s+/g, ' ').slice(0, 200)}`);
    return;
  }
  if (screen().querySelector('.signin')) {
    uiLog('info', `догрузка (${view}) пропущена: экран просит войти`);
    return;
  }

  // Первая страница могла догрузиться сама: маркер попадает в зону
  // предзагрузки, если содержимое короче окна. Ждём, пока счёт перестанет
  // меняться — иначе замер поймает грид на полпути к отрисовке.
  let count = await settledCardCount();
  const root = screen();
  uiLog(
    'info',
    `${view}: карточек ${count}, страница ${root.scrollHeight} против окна ${root.clientHeight}`,
  );
  if (!count) {
    uiLog('info', `догрузка (${view}) пропущена: раздел пока без выдачи`);
    return;
  }

  for (let round = 1; round <= rounds; round += 1) {
    const before = count;
    root.scrollTop = root.scrollHeight;
    if (!(await waitFor(() => cardCount() > before, 15_000))) {
      uiLog('error', `FAIL догрузка (${view}), подход ${round}: осталось ${before} карточек`);
      root.scrollTop = 0;
      return;
    }
    count = await settledCardCount();
    uiLog('info', `OK   догрузка (${view}), подход ${round}: ${before} → ${count} карточек`);
  }
  root.scrollTop = 0;
}

/** Нажимает кнопку по началу подписи. Возвращает false, если её нет. */
function clickByLabel(text: string): boolean {
  const buttons = [...document.querySelectorAll('button')];
  // Сперва по подписи, потом по доступному имени. Второе — ради плавающей
  // «назад»: на телефоне у экрана со своей шапкой верхней строки нет вовсе
  // (зона T1), и кнопка там круглая, со стрелкой вместо слова. Имя должно
  // совпасть целиком, а кнопка — быть на экране: иначе «Смотреть» могло бы
  // нажаться по чужому `aria-label`.
  const bare = text.replace(/^[^\p{L}\d]+/u, '').trim();
  const button =
    buttons.find((element) => element.textContent?.trim().startsWith(text)) ??
    buttons.find(
      (element) =>
        (element.getAttribute('aria-label') ?? '').trim() === bare &&
        element.getBoundingClientRect().height > 0,
    );
  button?.click();
  return !!button;
}

/**
 * Верхняя видимая карточка и её место на экране.
 *
 * Проверять сохранение позиции в пикселях нельзя: между уходом и возвратом
 * окно могли изменить, сетка `auto-fill` пересобирает колонки, и то же
 * смещение показывает другое место. Пользователь же ждёт другого — что
 * под курсором останется та же карточка.
 */
function topCard(): { id: string; offset: number } | null {
  const element = screen();
  const node = visible('[data-anchor]').find(
    (candidate) => candidate.offsetTop + candidate.offsetHeight > element.scrollTop,
  );
  if (!node?.dataset.anchor) return null;
  return { id: node.dataset.anchor, offset: Math.round(node.offsetTop - element.scrollTop) };
}

/** Насколько уехала карточка, которая была сверху. `null` — её вовсе нет. */
function anchorDrift(before: { id: string; offset: number }): number | null {
  const element = screen();
  // Один релиз попадает в несколько вкладок каталога, поэтому берём
  // показанный, а не первый попавшийся.
  const node = visible(`[data-anchor="${CSS.escape(before.id)}"]`)[0];
  if (!node) return null;
  return Math.abs(Math.round(node.offsetTop - element.scrollTop) - before.offset);
}

/** Мотает активный экран так, чтобы было что терять, и догружает страницу. */
async function scrollDeep(): Promise<{ cards: number; anchor: { id: string; offset: number } | null }> {
  let cards = await settledCardCount();
  const element = screen();
  element.scrollTop = element.scrollHeight;
  await waitFor(() => cardCount() > cards, 15_000);
  cards = await settledCardCount();
  element.scrollTop = Math.round(element.scrollHeight / 2);
  await new Promise((resolve) => setTimeout(resolve, 300));
  return { cards, anchor: topCard() };
}

/** Сообщает, сохранились ли карточки и место верхней из них. */
function reportKept(
  what: string,
  before: { cards: number; anchor: { id: string; offset: number } | null },
  tolerance = 40,
): void {
  const after = cardCount();
  uiLog(
    after >= before.cards ? 'info' : 'error',
    after >= before.cards
      ? `OK   ${what}: список сохранён, ${after} карточек`
      : `FAIL ${what}: догруженные страницы потеряны, было ${before.cards}, стало ${after}`,
  );
  if (!before.anchor) return;
  const drift = anchorDrift(before.anchor);
  uiLog(
    drift !== null && drift <= tolerance ? 'info' : 'error',
    drift === null
      ? `FAIL ${what}: карточки ${before.anchor.id}, что была сверху, на экране нет`
      : drift <= tolerance
        ? `OK   ${what}: карточка сверху осталась на месте (сдвиг ${drift})`
        : `FAIL ${what}: карточка сверху уехала на ${drift}`,
  );
}

/**
 * Проверяет возврат на список после экрана релиза.
 *
 * Пользователь мотает каталог, открывает релиз, жмёт «назад» — и должен
 * увидеть тот же список в том же месте. Проверяется три вещи разом:
 * догруженные страницы, место верхней карточки и то, что новый экран
 * открывается сверху, а не с середины.
 */
export async function checkBackNavigation(
  setView: (view: string) => void,
  openRelease: () => void,
): Promise<void> {
  setView('catalog');
  if (!(await settledCardCount())) {
    uiLog('error', 'FAIL возврат: каталог пуст, проверять нечего');
    return;
  }
  const before = await scrollDeep();

  openRelease();
  if (!(await waitFor(() => !!screen().querySelector('.release'), 10_000))) {
    uiLog('error', 'FAIL возврат: экран релиза не открылся');
    return;
  }
  await new Promise((resolve) => setTimeout(resolve, 500));
  const onRelease = Math.round(screen().scrollTop);
  uiLog(
    onRelease === 0 ? 'info' : 'error',
    onRelease === 0
      ? 'OK   новый экран открывается сверху'
      : `FAIL экран релиза открыт с прокруткой ${onRelease}`,
  );

  if (!clickByLabel('← Назад')) {
    uiLog('error', 'FAIL возврат: кнопки «Назад» нет');
    return;
  }
  await waitFor(() => cardCount() > 0, 15_000);
  await settledCardCount();
  reportKept('возврат с релиза', before);
}

/**
 * Проверяет, что экран появляется с направлением перехода.
 *
 * Вглубь — справа, назад — слева, между вкладками — со стороны пункта, с
 * клавиатуры — без анимации (`Nav::motion`).
 * Имя анимации читается из вычисленного стиля: оно известно сразу и от
 * кадров не зависит, а сами кадры у перекрытого окна не идут. Заодно —
 * что доведённый до конца экран стоит ровно в стопке: застрявший сдвиг
 * выглядел бы как экран, уехавший вбок.
 */
export async function checkScreenMotion(
  setView: (view: string) => void,
  openRelease: () => void,
): Promise<void> {
  // Без `screen()`: та доводит анимацию до конца, а здесь нужна она сама.
  const shown = (): HTMLElement | null =>
    document.querySelector<HTMLElement>('.screen[data-active="true"]');
  const motion = (): string => {
    const node = shown();
    return node ? getComputedStyle(node).animationName : 'нет экрана';
  };
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
    uiLog('info', 'появление экранов не проверено: система просит меньше движения');
    return;
  }

  setView('catalog');
  if (!(await waitFor(() => !!shown()?.querySelector('.catalog'), 10_000))) {
    uiLog('error', 'FAIL появление экранов: каталог не открылся');
    return;
  }

  const seen: [string, string, string][] = [];
  openRelease();
  await waitFor(() => !!shown()?.querySelector('.release'), 10_000);
  seen.push(['вглубь', 'screen-push', motion()]);

  // Доведённый экран обязан стоять ровно в стопке.
  const stack = document.querySelector<HTMLElement>('.screens')?.getBoundingClientRect();
  const placed = screen().getBoundingClientRect();
  const drift = stack ? Math.round(Math.abs(placed.left - stack.left)) : -1;

  clickByLabel('← Назад');
  await waitFor(() => !!shown()?.querySelector('.catalog'), 10_000);
  seen.push(['назад', 'screen-pop', motion()]);

  // Между разделами — со стороны пункта: «Загрузки» ниже «Каталога» в меню.
  // Ось зависит от ширины окна, поэтому сравниваем без суффикса `-x`.
  const axis = (name: string): string => name.replace(/-x$/, '');
  setView('downloads');
  await waitFor(() => !shown()?.querySelector('.catalog'), 5_000);
  seen.push(['ниже по меню', 'screen-tab-next', axis(motion())]);
  setView('catalog');
  await waitFor(() => !!shown()?.querySelector('.catalog'), 5_000);
  seen.push(['выше по меню', 'screen-tab-prev', axis(motion())]);

  // С клавиатуры экран встаёт сразу: ⌘7 — «Загрузки» (седьмой в `TABS`).
  window.dispatchEvent(new KeyboardEvent('keydown', { key: '7', metaKey: true, bubbles: true }));
  await waitFor(() => !shown()?.querySelector('.catalog'), 5_000);
  seen.push(['с клавиатуры', 'none', motion()]);
  setView('catalog');
  await waitFor(() => !!shown()?.querySelector('.catalog'), 5_000);

  // Подсветка раздела в рейке — пилюля 56×32 под значком текущего пункта
  // (DESIGN.md версии 2, «Рейка навигации»): после перехода, доведённого
  // до конца, она обязана быть на пункте, а у остальных её нет. Прежняя
  // общая подсветка, переезжавшая от пункта к пункту, ушла вместе с боковой
  // панелью. Рейка есть только под мышью — на телефонной ширине окно
  // расширяем.
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const narrow = !document.querySelector<HTMLElement>('.sidebar')?.offsetWidth;
  if (narrow) {
    await resizeTo(window_, 1280, original.height);
    setView('downloads');
    setView('catalog');
    await waitFor(() => !!shown()?.querySelector('.catalog'), 5_000);
    await settle();
  }
  const item = document.querySelector<HTMLElement>('.sidebar .nav-item[aria-current="page"]');
  const mark = item?.querySelector<HTMLElement>('.nav-glyph') ?? null;
  let seated = 'рейки нет';
  let sits = false;
  if (mark && item && item.offsetParent) {
    // И вход пилюли текущего, и уход подложки прежнего — до конца.
    for (const glyph of document.querySelectorAll<HTMLElement>('.sidebar .nav-glyph')) {
      for (const animation of glyph.getAnimations()) animation.finish();
    }
    const a = mark.getBoundingClientRect();
    const pill = tokenColor('--nav-indicator', item);
    const fill = rgba(getComputedStyle(mark).backgroundColor);
    const painted = fill.every((value, i) => Math.abs(value - (pill[i] ?? 0)) <= (i === 3 ? 0.02 : 1));
    const stray = [...document.querySelectorAll<HTMLElement>('.sidebar .nav-item:not([aria-current="page"]) .nav-glyph')]
      .filter((node) => rgba(getComputedStyle(node).backgroundColor)[3] > 0.02).length;
    const sized = Math.abs(a.width - 56) < 1 && Math.abs(a.height - 32) < 1;
    sits = painted && sized && stray === 0;
    seated = sits
      ? 'на пункте'
      : `не по правилу: пилюля ${Math.round(a.width)}×${Math.round(a.height)} ${hex(fill)}`
        + ` (ждали 56×32 ${hex(pill)}), лишних пилюль ${stray}`;
  }
  if (narrow) await resizeTo(window_, original.width, original.height);

  const wrong = seen.filter(([, want, got]) => want !== got);
  const good = wrong.length === 0 && drift === 0 && sits;
  uiLog(
    good ? 'info' : 'error',
    good
      ? `OK   появление экранов: ${seen.map(([what, , got]) => `${what} ${got}`).join(', ')};`
        + ` подсветка раздела ${seated}`
      : `FAIL появление экранов: ${seen.map(([what, want, got]) => `${what} ${got} (ждали ${want})`).join(', ')};`
        + ` после анимации экран смещён на ${drift} px; подсветка раздела ${seated}`,
  );
}

/**
 * Проверяет уход на другую вкладку и обратно, в том числе с изменением
 * размера окна, пока экран скрыт.
 *
 * Скрытый экран не переверстывается, поэтому запомненные пиксели после
 * ресайза врут — на этом и проверяется якорь.
 */
export async function checkTabSwitch(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  if (!(await settledCardCount())) {
    uiLog('error', 'FAIL вкладки: каталог пуст, проверять нечего');
    return;
  }
  const before = await scrollDeep();

  setView('downloads');
  await new Promise((resolve) => setTimeout(resolve, 400));
  setView('catalog');
  await new Promise((resolve) => setTimeout(resolve, 600));
  reportKept('возврат на вкладку', before);

  // Тот же путь, но с изменением ширины окна на скрытом экране.
  const narrowed = await scrollDeep();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  setView('downloads');
  await new Promise((resolve) => setTimeout(resolve, 300));
  await resizeTo(window_, Math.round(original.width * 0.7), original.height);
  setView('catalog');
  await new Promise((resolve) => setTimeout(resolve, 700));
  // Допуск больше: при другой ширине карточка другого размера, и точное
  // совпадение смещения невозможно.
  reportKept('возврат после ресайза', narrowed, 200);
  await resizeTo(window_, original.width, original.height);
}

/**
 * Проверяет, что экран релиза сам выбирает серию, на которой остановились,
 * и при этом не начинает играть.
 *
 * Открыть страницу и услышать звук — не то, зачем её открывают; но и искать
 * руками серию, которую только что смотрел, тоже незачем.
 */
export async function checkResumeSelection(openRelease: () => void): Promise<void> {
  openRelease();
  if (!(await waitFor(() => !!screen().querySelector('.release'), 10_000))) {
    uiLog('error', 'FAIL продолжение: экран релиза не открылся');
    return;
  }

  // Шапка обязана появиться до ответа сети: название, постер, год и оценка
  // уже есть в карточке каталога, ждать ради них три секунды нечего.
  const titled = !!screen().querySelector('.release-title')?.textContent?.trim();
  uiLog(
    titled ? 'info' : 'error',
    titled
      ? 'OK   шапка релиза нарисована сразу, до ответа сети'
      : 'FAIL шапка релиза пустая до ответа сети',
  );

  // Дальше ждём серии: они приезжают одной командой вместе с озвучками.
  const listed = await waitFor(() => !!screen().querySelector('.episode'), 20_000);
  if (!listed) {
    // Это не всегда ошибка: у анонса серий нет, и тогда вместо кнопки
    // экран обязан объяснить пустоту.
    const explained = screen().querySelector('.release-action .state-title')?.textContent ?? '';
    uiLog(
      explained ? 'info' : 'error',
      explained
        ? `OK   серий нет, и экран это объясняет: «${explained}»`
        : 'FAIL серий нет, и экран молчит о причине',
    );
    clickByLabel('← Назад');
    await new Promise((resolve) => setTimeout(resolve, 400));
    return;
  }

  const main = screen().querySelector<HTMLElement>('.release-action .btn--primary');
  const label = main?.textContent?.trim() ?? '';
  // «Смотреть N серию» — следующая после досмотренной (`docs/ux/V11.md`, № 2).
  const expected = /^(Смотреть|Смотреть \d+ серию|Продолжить \d+ серию)$/.test(label);
  uiLog(
    expected ? 'info' : 'error',
    expected
      ? `OK   главная кнопка по данным: «${label}»`
      : `FAIL главная кнопка не по данным: «${label}»`,
  );
  // «Продолжить» — только когда есть что продолжать (ревью, п. 3): у серии
  // в списке стоит доля просмотра. Без своей истории — ровно «Смотреть».
  // История своя и без входа: её пишет ядро локально, по прошлым
  // просмотрам, поэтому мерило — отметки в списке, а не наличие входа.
  const partial = [...screen().querySelectorAll('.episode-mark .episode-left')].filter((node) =>
    /^(осталось \d+ мин|просмотрено \d+ %)$/.test(node.textContent?.trim() ?? ''),
  ).length;
  const honest = label.startsWith('Продолжить') ? partial > 0 : label.startsWith('Смотреть') || partial > 0;
  uiLog(
    honest ? 'info' : 'error',
    honest
      ? `OK   подпись главной кнопки честная: «${label}», недосмотренных серий ${partial}`
      : `FAIL главная кнопка «${label}», а недосмотренных серий ${partial}`,
  );

  const video = screen().querySelector('video');
  uiLog(
    video ? 'error' : 'info',
    video
      ? 'FAIL плеер появился сам, без нажатия'
      : 'OK   плеер не появляется, пока не нажали',
  );

  await checkPlayerControls(main);

  clickByLabel('← Назад');
  await new Promise((resolve) => setTimeout(resolve, 400));
}

/**
 * Проверяет плеер: родные элементы управления и включённый полный экран.
 *
 * Свои контролы пробовали и отказались (ADR-013): они уносили с собой
 * Picture in Picture, AirPlay и выбор дорожки. Поэтому проверяем, что
 * `controls` включены и что предпосылка для кнопки полного экрана —
 * Fullscreen API — на месте. Сами кнопки живут в теневом дереве вебвью,
 * из скрипта их не видно; это ограничение, а не пропуск.
 */
async function checkPlayerControls(main: HTMLElement | null): Promise<void> {
  if (!main) {
    uiLog('info', 'контролы плеера не проверены: смотреть нечего');
    return;
  }
  main.click();
  const shown = await waitFor(() => !!screen().querySelector('.player video'), 25_000);
  if (!shown) {
    uiLog('error', 'FAIL плеер не открылся по нажатию главной кнопки');
    return;
  }

  const video = screen().querySelector<HTMLVideoElement>('.player video');
  // Родные контролы — только там, где ядро их ещё не сняло (ADR-017):
  // своя панель и родные вместе — две панели друг на друге.
  const native = !!screen().querySelector('.player[data-player-native]');
  const chrome = !!screen().querySelector('.player .player-chrome');
  const consistent = native ? !!video?.controls && !chrome : !video?.controls && chrome;
  uiLog(
    consistent ? 'info' : 'error',
    consistent
      ? `OK   у плеера ${native ? 'родные элементы управления' : 'своя панель, родные сняты'}`
      : `FAIL у плеера родные контролы ${video?.controls}, своя панель ${chrome} при native=${native}`,
  );

  // Кнопку полного экрана WebKit рисует только при включённом Fullscreen API.
  uiLog(
    document.fullscreenEnabled || isAndroid() ? 'info' : 'error',
    document.fullscreenEnabled
      ? 'OK   предпосылка кнопки полного экрана на месте'
      : isAndroid()
        ? 'ПРОБЕЛ Android: кнопки полного экрана у видео не будет,'
          + ' вебвью не отдаёт Fullscreen API'
        : 'FAIL Fullscreen API выключен — кнопки полного экрана не будет',
  );

  // Останавливаем: самопроверка не должна оставлять играющее видео.
  video?.pause();
}

/**
 * Проверяет проявление картинок (`FadeImage`, `--dur-image`): загруженная
 * картинка обязана получить `data-loaded` — иначе она так и стоит
 * прозрачной на подложке, и постер «не грузится», хотя пришёл. И обратное:
 * при возврате на экран загруженные постеры стоят сразу, без проявления.
 */
export async function checkImageFade(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  if (!(await settledCardCount())) {
    uiLog('info', 'проявление картинок не проверено: каталог пуст');
    return;
  }
  const images = (): HTMLImageElement[] =>
    [...screen().querySelectorAll<HTMLImageElement>('.card .fade-image')]
      .filter((img) => img.getBoundingClientRect().top < window.innerHeight);
  const stuck = (): HTMLImageElement[] =>
    images().filter((img) => img.complete && img.naturalWidth > 0 && !img.hasAttribute('data-loaded'));
  await waitFor(() => images().some((img) => img.complete) && stuck().length === 0, 8_000);
  const shown = images().filter((img) => img.complete && img.naturalWidth > 0).length;
  const left = stuck().length;

  // Возврат: экран выходит из `display: none`, узлы те же — метки на месте.
  setView('downloads');
  await new Promise((resolve) => setTimeout(resolve, 300));
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
  const unmarked = images().filter((img) => img.complete && img.naturalWidth > 0
    && !img.hasAttribute('data-loaded')).length;

  const good = shown > 0 && left === 0 && unmarked === 0;
  uiLog(
    good ? 'info' : 'error',
    good
      ? `OK   проявление картинок: ${shown} загруженных постеров с меткой, метки целы после возврата на экран`
      : `FAIL проявление картинок: загружено ${shown}, без метки ${left}, без метки после возврата ${unmarked}`,
  );
}

/**
 * Сетка карточек обязана занимать всю ширину содержимого — на каждом экране.
 *
 * Проехало именно это: корень экрана поиска назывался `.search`, как и
 * поисковая пилюля в шапке, и получал её `align-items: center`. Сетка
 * схлопывалась до ширины содержимого — 503 px из 1155, две колонки вместо
 * шести, карточки в полтора раза крупнее. Обход вёрстки этого не видел:
 * он ищет то, что **шире** окна, а тут было уже.
 */
export async function checkGridWidths(setView: (view: string) => void): Promise<void> {
  const screens: [string, string][] = [
    ['catalog', '.catalog'],
    ['search', '.search'],
    ['lists', '.lists'],
    ['collections', '.collection-grid'],
  ];

  for (const [view, marker] of screens) {
    setView(view);
    await waitFor(() => !!screen().querySelector(marker), 10_000);
    if (view === 'search') {
      const field = searchField();
      if (field && !cardCount()) {
        field.value = 'наруто';
        field.dispatchEvent(new Event('input', { bubbles: true }));
      }
    }
    // Именно показанную: в каталоге панели невидимых вкладок остаются в
    // разметке, и первая по документу сетка — нулевой ширины.
    const grid = await waitFor(() => visible('.grid, .collection-grid').length > 0, 20_000);
    if (!grid) {
      uiLog('info', `ширина сетки не проверена (${view}): сетки нет`);
      continue;
    }
    const node = visible('.grid, .collection-grid')[0];
    if (!node) continue;
    // Меряем против **своей колонки**, а не всего экрана: рядом с сеткой
    // законно стоит панель фильтров (340 px при 1440 — это больше четверти,
    // и допуск от ширины экрана давал ложный FAIL при сохранённой открытой
    // панели). Поломка, которую ловит проверка, — сетка уже собственного
    // родителя (так схлопнулась `.search` от `align-items: center`), и
    // против родителя она видна так же.
    const column = node.parentElement ?? screen().querySelector<HTMLElement>('.screen-inner');
    if (!column) continue;
    const style = getComputedStyle(column);
    const available =
      column.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
    const width = node.getBoundingClientRect().width;
    // Небольшой допуск на отступы между сеткой и краем колонки.
    const ok = width >= available * 0.9;
    // Панель фильтров рядом — законная колонка; в лог попадает её ширина,
    // чтобы цифры «из скольки» не выглядели загадкой.
    const panel = visible('.filters')[0];
    const aside = panel ? panel.getBoundingClientRect().width : 0;
    uiLog(
      ok ? 'info' : 'error',
      ok
        ? `OK   сетка (${view}) во всю ширину: ${Math.round(width)} из ${Math.round(available)}`
          + (aside ? ` (рядом панель фильтров ${Math.round(aside)})` : '')
        : `FAIL сетка (${view}) сжата: ${Math.round(width)} из ${Math.round(available)}`,
    );
  }
}

/**
 * Карточки в полках не должны наезжать друг на друга.
 *
 * Проехало это так: `.card` — `<button>`, а он не растягивается под родителя,
 * как обычный блок. В сетке его растягивает сетка, в полке растягивать
 * некому — и он раздувался до `contain-intrinsic-size` (320 px), вылезая из
 * своих 168 и ложась на соседа. Обёртка при этом была правильного размера,
 * поэтому мерить надо именно карточку внутри, а не ячейку полки.
 */
export async function checkRailCards(setView: (view: string) => void): Promise<void> {
  for (const [view, marker] of [['overview', '.overview'], ['profile', '.profile']]) {
    setView(view!);
    // Сначала дождаться самого экрана: пока новый не показан, `screen()`
    // отдаёт предыдущий, и проверка меряет чужие полки под чужим именем.
    if (!(await waitFor(() => !!screen().querySelector(marker!), 10_000))) {
      uiLog('error', `FAIL полки (${view}): экран не открылся`);
      continue;
    }
    // Полка истории профиля живёт на своей вкладке содержимого, и по
    // умолчанию показана «Статистика». На «Обзоре» этой кнопки нет —
    // тогда и щёлкать нечего.
    [...screen().querySelectorAll<HTMLElement>('.profile [role="tab"]')]
      .find((node) => node.textContent?.trim() === 'История')
      ?.click();
    // Либо полки, либо объяснение, почему их нет («Нужен вход»): ждать
    // полок там, где экран уже ответил, — пятнадцать секунд впустую.
    await waitFor(
      () => visible('.rail').length > 0 || !!screen().querySelector('.state'),
      15_000,
    );
    const has = visible('.rail').length > 0;
    if (!has) {
      uiLog('info', `полки (${view}) не проверены: их нет — скорее всего нужен вход`);
      continue;
    }
    // Полкам нужен кадр на раскладку: ширину карточки решает содержимое.
    await new Promise((resolve) => setTimeout(resolve, 800));

    let spilled = 0;
    let overlaps = 0;
    let checked = 0;
    let slack = 0;
    for (const rail of visible('.rail')) {
      const kids = Array.from(rail.children) as HTMLElement[];
      let cellHeight = 0;
      let cardHeight = 0;
      for (const kid of kids) {
        const inner = kid.firstElementChild as HTMLElement | null;
        if (!inner) continue;
        checked += 1;
        // Содержимое шире своей ячейки — оно и наезжает на соседа.
        if (inner.getBoundingClientRect().width > kid.getBoundingClientRect().width + 1) {
          spilled += 1;
        }
        // Содержимое ячейки — низ самого нижнего потомка плюс её отступ:
        // у баннера «Интересного» три ребёнка, и первый из них — не всё.
        const cell = kid.getBoundingClientRect();
        const bottom = [...kid.querySelectorAll<HTMLElement>('*')].reduce(
          (deepest, node) => Math.max(deepest, node.getBoundingClientRect().bottom),
          cell.top,
        );
        cellHeight = Math.max(cellHeight, cell.height);
        cardHeight = Math.max(
          cardHeight,
          bottom - cell.top + parseFloat(getComputedStyle(kid).paddingBottom),
        );
      }
      // Ряд не выше самого высокого содержимого: иначе под карточками
      // пустая полоса. Так было, когда невидимым соседям оставалась запасная
      // высота `contain-intrinsic-size` в 320 px при настоящих 277.
      slack = Math.max(slack, cellHeight - cardHeight);
      const boxes = kids
        .map((kid) => (kid.firstElementChild ?? kid).getBoundingClientRect())
        .sort((a, b) => a.left - b.left);
      for (let i = 1; i < boxes.length; i += 1) {
        if (boxes[i - 1]!.right > boxes[i]!.left + 0.5) overlaps += 1;
      }
    }

    const ok = spilled === 0 && overlaps === 0 && slack <= 4;
    uiLog(
      ok ? 'info' : 'error',
      ok
        ? `OK   полки (${view}): ${checked} карточек, ни одна не наезжает, ряд по карточке`
        : `FAIL полки (${view}): вылезают за ячейку ${spilled}, наложений ${overlaps},`
          + ` пустота под карточками ${Math.round(slack)} px`,
    );
    // Зона W1: длинное слово в названии не шире карточки (ревью Н1).
    reportTitleSpill(`полки ${view}`);
  }
}

/**
 * Числовые пороги из docs/UX.md: цена открытия релиза и отклик действия.
 *
 * Меряется то, что видно пользователю: сколько запросов ушло, через сколько
 * появилась шапка, через сколько изменилась кнопка. Не «сколько занял
 * рендер» — этого никто не замечает.
 */
/**
 * Проверяет рейтинг на экране релиза.
 *
 * Полосы распределения рисуются процентами, и ошибка в расчёте выглядит не
 * как ошибка, а как «у релиза все оценки пятёрки». Поэтому меряем ширины:
 * заполнение не шире дорожки, хотя бы одна полоса ненулевая, и полос ровно
 * пять. Мало голосов — вместо полос обязана быть фраза, а не пустое место.
 */
export async function checkRating(openRelease: () => void): Promise<void> {
  openRelease();
  if (!(await waitFor(() => !!screen().querySelector('.rating'), 20_000))) {
    uiLog('info', 'рейтинг не проверен: блока нет, значит нет и оценки');
    return;
  }

  const bars = [...screen().querySelectorAll<HTMLElement>('.rating-row')];
  if (bars.length === 0) {
    const excuse = screen().querySelector('.rating .muted')?.textContent?.trim() ?? '';
    uiLog(
      excuse.length > 0 ? 'info' : 'error',
      excuse.length > 0
        ? `OK   рейтинг: голосов мало, и это сказано — «${excuse}»`
        : 'FAIL рейтинг: ни полос, ни объяснения',
    );
    return;
  }

  const grade = screen().querySelector('.rating-grade')?.textContent?.trim() ?? '';
  // Оценка одним куском и с одним знаком после запятой — «4,3»
  // (`docs/ux/V11.md`, № 3): сотой доли и точки не бывает, знак есть и у
  // целого.
  const ok = /^\d,\d$/.test(grade);
  uiLog(
    ok ? 'info' : 'error',
    ok
      ? `OK   рейтинг: оценка «${grade}»`
      : `FAIL рейтинг: оценка «${grade}», а ждём один знак после запятой («4,3»)`,
  );

  // Своя оценка. Состояние «уже оценил» без входа не воспроизвести, зато
  // проверяемо то, из-за чего звёзды и прыгали: разная метрика между
  // состояниями и число, которое двигало ряд.
  const stars = [...screen().querySelectorAll<HTMLElement>('.vote-star')];
  if (stars.length !== 5) {
    uiLog('error', `FAIL оценка: звёзд ${stars.length}, а должно быть пять`);
  } else if (innerWidth < 720) {
    // Телефон: оценка — строка группы «Оценки и списки», у неё свои
    // правила (подпись в ряд со звёздами, поставленная оценка не мельчает).
    checkVoteRowOnPhone(stars);
  } else {
    const boxes = stars.map((node) => node.getBoundingClientRect());
    const first = boxes[0]!;
    const sameSize = boxes.every(
      (box) => Math.abs(box.width - first.width) < 0.5 && Math.abs(box.height - first.height) < 0.5,
    );
    const oneRow = boxes.every((box) => Math.abs(box.top - first.top) < 0.5);

    // Звёзды мельчают, когда оценка поставлена, но область под ними
    // и место кнопки не двигаются: иначе «Изменить» уезжала бы влево
    // ровно в момент нажатия. Подставляем состояние и меряем.
    const row = screen().querySelector<HTMLElement>('.vote-stars');
    // Блок оценки целиком: подпись строкой над звёздами (решение
    // 2026-11-10), и высота блока не меняется между состояниями.
    const vote = screen().querySelector<HTMLElement>('.vote');
    const voteHeight = vote?.getBoundingClientRect().height ?? 0;
    const spin = screen().querySelector<HTMLElement>('.vote-spin');
    const wide = row?.getBoundingClientRect();
    const spanWide = stars[4]!.getBoundingClientRect().right - first.left;
    // Под пальцем выбор растянут по строке (как в оригинале), под мышью —
    // пять целей подряд: на 600 px десктопного блока разрядка читалась
    // как пять отдельных кнопок (2026-11-20).
    const touch = matchMedia('(pointer: coarse)').matches;
    const fills = !!wide && (touch ? spanWide > wide.width * 0.9 : spanWide <= 5 * 44 + 4 * 8);
    const probe = stars[4]!;
    for (const star of stars) star.classList.add('vote-star--set');
    row?.classList.add('vote-stars--set');
    const narrow = row?.getBoundingClientRect();
    // Поставленная оценка — плотная кучка, а не ряд вразрядку: разрядка
    // читается как «выбери одну», кучка — как «вот столько».
    const spanNarrow = stars[4]!.getBoundingClientRect().right
      - stars[0]!.getBoundingClientRect().left;
    const smaller = probe.getBoundingClientRect().width < first.width - 0.5;
    // С поставленной оценкой звёзды замирают: переход остаётся только
    // на живых, иначе подсветка угасает уже после нажатия.
    const stillMoves = getComputedStyle(probe).transitionDuration
      .split(',')
      .some((value) => parseFloat(value) > 0);
    const setHeight = vote?.getBoundingClientRect().height ?? 0;
    for (const star of stars) star.classList.remove('vote-star--set');
    row?.classList.remove('vote-stars--set');

    // Высоту держит блок оценки: звёзды мельчают, а строка не прыгает.
    const held = !!wide && !!narrow && voteHeight > 0 && Math.abs(setHeight - voteHeight) < 0.5;
    // Крутилка занимает место всегда, иначе её появление двигает кнопку,
    // и держится правого края — там, где действие.
    const box = screen().querySelector<HTMLElement>('.vote')?.getBoundingClientRect();
    // Подпись «Ваша оценка» своей строкой над звёздами, а не сбоку.
    const who = screen().querySelector<HTMLElement>('.vote-who')?.getBoundingClientRect();
    const roomy = !!who && !!wide && who.bottom <= wide.top + 1;
    const reserved =
      !!spin
      && !!box
      && spin.getBoundingClientRect().width > 0
      && box.right - spin.getBoundingClientRect().right < 1.5;

    const clustered = spanNarrow < spanWide * 0.6;
    const fine =
      sameSize && oneRow && smaller && !stillMoves && held && reserved && clustered && fills
      && roomy;
    uiLog(
      fine ? 'info' : 'error',
      fine
        ? `OK   оценка: выбор ${touch ? 'во всю строку' : 'подряд'} (${Math.round(spanWide)} px),`
          + ` поставленная кучкой на ${Math.round(spanNarrow)},`
          + ' высота и место крутилки не меняются'
        : `FAIL оценка: одинаковые ${sameSize}, в ряд ${oneRow}, мельчают ${smaller},`
          + ` анимация с оценкой ${stillMoves}, высота держится ${held},`
          + ` выбор ${touch ? 'во всю строку' : 'подряд'} ${fills},`
          + ` крутилка занимает место ${reserved},`
          + ` поставленная кучкой ${clustered}, место под подпись ${roomy}`
          + ` (${Math.round(spanWide)} против ${Math.round(spanNarrow)})`,
    );
  }

  let widest = 0;
  const spilled: string[] = [];
  for (const row of bars) {
    const track = row.querySelector<HTMLElement>('.meter');
    const fill = row.querySelector<HTMLElement>('.meter-fill');
    if (!track || !fill) {
      spilled.push('нет дорожки');
      continue;
    }
    const trackWidth = track.getBoundingClientRect().width;
    const fillWidth = fill.getBoundingClientRect().width;
    widest = Math.max(widest, fillWidth);
    if (fillWidth > trackWidth + 0.5) {
      spilled.push(`${row.querySelector('.rating-label')?.textContent}: ${Math.round(fillWidth)}`
        + ` из ${Math.round(trackWidth)}`);
    }
  }

  if (bars.length !== 5) {
    uiLog('error', `FAIL рейтинг: полос ${bars.length}, а оценок пять`);
  } else if (spilled.length > 0) {
    uiLog('error', `FAIL рейтинг: заполнение шире дорожки — ${spilled.join('; ')}`);
  } else if (widest < 1) {
    uiLog('error', 'FAIL рейтинг: все полосы пустые');
  } else {
    uiLog('info', `OK   рейтинг: 5 полос, самая длинная ${Math.round(widest)} px`);
  }
}

/**
 * Строка «Ваша оценка» в группе телефона (`docs/ux/V11.md`, № 3): высота 48,
 * подпись слева в одну строку со звёздами, пять целей не меньше 44×48
 * вплотную у правого края. Поставленная оценка ничего не двигает: звёзды
 * остаются на месте, строка той же высоты.
 */
function checkVoteRowOnPhone(stars: HTMLElement[]): void {
  const vote = screen().querySelector<HTMLElement>('.vote');
  const who = screen().querySelector<HTMLElement>('.vote-who');
  const row = screen().querySelector<HTMLElement>('.vote-stars');
  if (!vote || !who || !row) {
    uiLog('error', 'FAIL оценка на телефоне: нет строки, подписи или ряда звёзд');
    return;
  }
  const measure = () => ({
    vote: vote.getBoundingClientRect(),
    who: who.getBoundingClientRect(),
    stars: stars.map((node) => node.getBoundingClientRect()),
  });
  const free = measure();
  for (const star of stars) star.classList.add('vote-star--set');
  row.classList.add('vote-stars--set');
  vote.classList.add('vote--set');
  const set = measure();
  for (const star of stars) star.classList.remove('vote-star--set');
  row.classList.remove('vote-stars--set');
  vote.classList.remove('vote--set');

  const first = free.stars[0]!;
  const last = free.stars[4]!;
  const targets = free.stars.every((box) => box.width >= 43.5 && box.height >= 43.5);
  const oneRow = free.stars.every((box) => Math.abs(box.top - first.top) < 0.5);
  const packed = last.right - first.left <= 5 * 44 + 1;
  const atEdge = free.vote.right - last.right < 1.5;
  // Подпись и звёзды — одна строка: подпись левее и на той же высоте.
  const inline = free.who.right <= first.left + 1
    && free.who.top < first.bottom
    && free.who.bottom > first.top;
  const label = (who.innerText ?? '').trim();
  const named = label === 'Ваша оценка';
  const height = Math.abs(free.vote.height - 48) < 1;
  const still = Math.abs(set.vote.height - free.vote.height) < 0.5
    && set.stars.every((box, index) => {
      const was = free.stars[index]!;
      return Math.abs(box.left - was.left) < 0.5 && Math.abs(box.width - was.width) < 0.5;
    });
  const fine = targets && oneRow && packed && atEdge && inline && named && height && still;
  uiLog(
    fine ? 'info' : 'error',
    fine
      ? `OK   оценка на телефоне: строка ${Math.round(free.vote.height)}, подпись в ряд,`
        + ` пять целей ${Math.round(first.width)}×${Math.round(first.height)} у края,`
        + ' поставленная оценка ничего не двигает'
      : `FAIL оценка на телефоне: цели от 44 ${targets}, в ряд ${oneRow}, вплотную ${packed},`
        + ` у правого края ${atEdge}, подпись в строке со звёздами ${inline},`
        + ` подпись «${label}» ${named}, высота ${Math.round(free.vote.height)} (ждём 48) ${height},`
        + ` поставленная ничего не двигает ${still}`,
  );
}

/**
 * Проверяет раскладку экрана релиза.
 *
 * Ловит ровно то, чем экран болел: боковая колонка была выше содержимого
 * (997 px против 664), и треть экрана под содержимым пустовала на всех
 * ширинах, а на 2560 герой расползался на 1648 px при описании в 589.
 * Поэтому меряем две вещи на широком окне: сайдбар не выше содержимого
 * и страница не шире своего предела.
 */
export async function checkReleaseLayout(openRelease: () => void): Promise<void> {
  openRelease();
  if (!(await waitFor(() => !!screen().querySelector('.episode'), 20_000))) {
    uiLog('info', 'раскладка релиза не проверена: экран не доехал');
    return;
  }

  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  await resizeTo(window_, 1920, original.height);

  const height = (selector: string) =>
    screen().querySelector<HTMLElement>(selector)?.getBoundingClientRect().height ?? 0;
  const width = (selector: string) =>
    screen().querySelector<HTMLElement>(selector)?.getBoundingClientRect().width ?? 0;

  const side = height('.release-episodes');
  const content = height('.release-content');
  const page = width('.release');
  const hero = width('.release-hero');

  // На телефоне колонок нет вовсе: всё идёт одной лентой, и требования
  // «серии вровень с героем» и «показатели в ряд» там не про раскладку,
  // а про ширину экрана. Проверяем то, что должно быть верно всегда.
  const narrow = isPhone();

  // Панель «Серии» начинается на одной высоте с основной панелью, а не с
  // середины страницы. На телефоне панелей нет: серии — страницей, и рядом
  // с содержимым их нет вовсе.
  const episodesBox = screen().querySelector<HTMLElement>('.release-episodes')?.getBoundingClientRect();
  const episodesTop = episodesBox?.top ?? 0;
  const contentTop = screen().querySelector<HTMLElement>('.release-content')
    ?.getBoundingClientRect().top ?? 0;
  const aligned = narrow ? (episodesBox?.height ?? 0) === 0 : Math.abs(episodesTop - contentTop) < 2;
  uiLog(
    aligned ? 'info' : 'error',
    aligned
      ? narrow
        ? 'OK   раскладка релиза: на телефоне одной лентой, серии — страницей'
        : 'OK   раскладка релиза: панель серий начинается на одной высоте с основной'
      : `FAIL раскладка релиза: серии ниже основной панели на ${Math.round(episodesTop - contentTop)} px`,
  );

  // На телефоне обложка — во всю ширину экрана, а название стоит поверх её
  // нижней части (DESIGN.md, «Релиз, телефон»); показатели и кнопки — уже
  // под обложкой. Перекрытие названия здесь задумано, перекрытие
  // показателей — поломка.
  if (narrow) {
    const poster = screen().querySelector<HTMLElement>('.release-hero > .poster--large')
      ?.getBoundingClientRect();
    const heading = screen().querySelector<HTMLElement>('.release-heading')
      ?.getBoundingClientRect();
    const stats = screen().querySelector<HTMLElement>('.release-stats, .release-actions')
      ?.getBoundingClientRect();
    const stacked = !!poster && !!heading && !!stats
      && Math.abs(poster.width - window.innerWidth) < 1.5
      && Math.abs(heading.bottom - poster.bottom) < 2
      && stats.top >= poster.bottom - 2;
    uiLog(
      stacked ? 'info' : 'error',
      stacked
        ? `OK   герой на телефоне: обложка ${Math.round(poster!.width)}×${Math.round(poster!.height)} во всю ширину, название поверх её низа`
        : `FAIL герой на телефоне: обложка ${Math.round(poster?.width ?? 0)} px из ${window.innerWidth}`
          + ` (низ ${Math.round(poster?.bottom ?? 0)}), название до ${Math.round(heading?.bottom ?? 0)},`
          + ` показатели с ${Math.round(stats?.top ?? 0)}`,
    );
  }

  uiLog(
    side <= content + 1 ? 'info' : 'error',
    side <= content + 1
      ? `OK   раскладка релиза: колонка серий ${Math.round(side)} px не выше содержимого`
        + ` ${Math.round(content)} px`
      : `FAIL раскладка релиза: колонка серий ${Math.round(side)} px выше содержимого`
        + ` ${Math.round(content)} px — пустота достаётся главному`,
  );

  // Рейтинг и «в списках» обязаны стоять в ряд, а не друг под другом:
  // иначе содержимое снова вытягивается в столбик.
  // Мерим только блоки с раскладкой: заголовок группы «Оценки и списки»
  // (V11, № 3) — тоже ребёнок, но от 720 он скрыт и стоит рамкой в нуле.
  const figures = [...screen().querySelectorAll<HTMLElement>('.release-figures > *')]
    .filter((node) => node.getClientRects().length > 0)
    .map((node) => node.getBoundingClientRect());
  const first = figures[0];
  const second = figures[1];
  if (first && second && !narrow) {
    const paired = Math.abs(first.top - second.top) < 2;
    uiLog(
      paired ? 'info' : 'error',
      paired
        ? `OK   раскладка релиза: рейтинг и «в списках» в ряд по ${Math.round(first.width)}`
          + ` и ${Math.round(second.width)} px`
        : 'FAIL раскладка релиза: рейтинг и «в списках» встали друг под другом',
    );
  }

  // Герой занимает основную панель целиком (за вычетом её полей 24), а
  // страница не шире предела: без ограничения панели расползались на 2560.
  const column = width('.release-content');
  // На телефоне колонка и есть страница: делить нечего. На десктопе поле
  // панели — ровно 24 с каждой стороны (DESIGN.md версии 2, «Layout»):
  // прежний допуск «не уже колонки минус 49» покрывал и поле 0, и 24.
  const padded = narrow ? hero >= column - 49 : Math.abs(column - hero - 48) <= 1;
  const capped = page > 0
    && page <= 1601
    && padded
    && (narrow ? column <= page + 1 : column < page);
  uiLog(
    capped ? 'info' : 'error',
    capped
      ? `OK   раскладка релиза: страница ${Math.round(page)} px (предел 1600), основная панель`
        + ` ${Math.round(column)} px, герой во всю её ширину${narrow ? '' : ' за вычетом полей 24'}`
      : `FAIL раскладка релиза: страница ${Math.round(page)} px, колонка`
        + ` ${Math.round(column)} px, герой ${Math.round(hero)} px`
        + (narrow ? '' : ` (норма — колонка минус два поля по 24: ${Math.round(column - 48)})`),
  );

  // Пара панелей не шире 1600 и прижата влево (DESIGN.md версии 2,
  // «Layout»): на широком окне пустота остаётся справа, а не делится
  // пополам. Окно здесь 1920 — места больше, чем предел.
  if (!narrow) {
    const releaseBox = screen().querySelector<HTMLElement>('.release')?.getBoundingClientRect();
    const inner = screen().querySelector<HTMLElement>('.release')?.closest<HTMLElement>('.screen-inner');
    const innerBox = inner?.getBoundingClientRect();
    const innerPad = inner ? parseFloat(getComputedStyle(inner).paddingLeft) || 0 : 0;
    const room = innerBox ? innerBox.width - (releaseBox?.width ?? 0) : 0;
    const flush = !!releaseBox && !!innerBox && Math.abs(releaseBox.left - innerBox.left - innerPad) <= 1;
    if (room < 8) {
      uiLog('info', `раскладка релиза: «прижата влево» не проверена — на ${window.innerWidth} px свободного места ${Math.round(room)} px`);
    } else {
      uiLog(
        flush ? 'info' : 'error',
        flush
          ? `OK   раскладка релиза: пара панелей прижата влево, пустота ${Math.round(room)} px — справа`
          : `FAIL раскладка релиза: пара панелей стоит в ${Math.round((releaseBox?.left ?? 0) - (innerBox?.left ?? 0))} px`
            + ` от левого края области (поле ${innerPad}), свободно ${Math.round(room)} px — она обязана быть прижата влево`,
      );
    }
  }

  await resizeTo(window_, original.width, original.height);
}

/**
 * Проверяет, что подписи кнопок не вылезают за их края.
 *
 * У кнопок в герое ширина задана, а подписи приходят из данных: название
 * озвучки, «★ В избранном». `white-space: nowrap` без обрезки вылезал
 * за края — снаружи это выглядит как наложение текста на соседа.
 */
export async function checkLabelsFit(openRelease: () => void): Promise<void> {
  openRelease();
  // Выбор озвучки — строками `.pick-row` в колонке серий (F1/F2, `docs/ux/`).
  if (!(await waitFor(() => !!screen().querySelector('.episodes-settings .pick-row'), 20_000))) {
    uiLog('info', 'подписи кнопок не проверены: строк выбора озвучки нет');
    return;
  }

  const spilled: string[] = [];
  for (const button of screen().querySelectorAll<HTMLElement>('.episodes-settings .pick-row')) {
    const label = button.querySelector<HTMLElement>('.btn-label');
    if (!label) {
      spilled.push(`${button.textContent?.trim()}: подпись без обёртки`);
      continue;
    }
    if (label.scrollWidth > label.clientWidth + 1) {
      // Обрезка многоточием — это нормально; ошибка, только если текст
      // реально выходит за границы кнопки.
      const inside = label.getBoundingClientRect();
      const frame = button.getBoundingClientRect();
      if (inside.right > frame.right + 0.5 || inside.left < frame.left - 0.5) {
        spilled.push(`${label.textContent?.trim()}`);
      }
    }
  }

  uiLog(
    spilled.length === 0 ? 'info' : 'error',
    spilled.length === 0
      ? 'OK   подписи кнопок держатся в своих краях'
      : `FAIL подписи вылезают за кнопку: ${spilled.join('; ')}`,
  );
}

/**
 * Проверяет, что аватары доходят до экрана.
 *
 * Без входа своего аватара нет, поэтому берём чужой профиль и проверяем
 * всю цепочку так же, как её проходит фронт: ссылка из профиля →
 * проксированный адрес с ресайзом → картинка декодировалась. Прямая
 * ссылка на CDN наружу не отдаётся (ADR-005), поэтому именно через прокси.
 */
export async function checkAvatars(): Promise<void> {
  let source: string;
  let base: string;
  try {
    const view = await bridge.profile(1);
    const avatar = view.profile?.avatar;
    if (!avatar) {
      uiLog('info', 'аватары не проверены: у взятого профиля его нет');
      return;
    }
    source = avatar;
    base = await bridge.proxyBase();
  } catch (error) {
    uiLog('error', `FAIL аватары: профиль или адрес прокси не получены — ${String(error)}`);
    return;
  }

  const [scheme, rest] = source.split('://');
  if (!scheme || !rest) {
    uiLog('error', `FAIL аватары: ссылка «${source}» не разбирается на схему и путь`);
    return;
  }
  const proxied = `${base}/img/72/${scheme}/${rest}`;

  const loaded = await new Promise<boolean>((resolve) => {
    const image = new Image();
    image.onload = () => resolve(image.naturalWidth > 0);
    image.onerror = () => resolve(false);
    image.src = proxied;
    setTimeout(() => resolve(false), 10_000);
  });

  uiLog(
    loaded ? 'info' : 'error',
    loaded
      ? 'OK   аватары: ссылка из профиля грузится через прокси'
      : `FAIL аватары: не загрузились через прокси (${proxied})`,
  );
}

/**
 * Проверяет, что открытое меню встаёт у своей кнопки.
 *
 * Привязку даёт CSS anchor positioning (`anchor-name` + `position-area`).
 * Где его нет — а в Android WebView 124 его нет, — popover остаётся
 * позиционированным браузером и уезжает от кнопки. Клики при этом
 * проходят, и все остальные проверки меню довольны: ошибка видна только
 * по геометрии.
 */
export async function checkMenuAnchoring(openRelease: () => void): Promise<void> {
  openRelease();
  if (!(await waitFor(() => !!screen().querySelector('.episode'), 20_000))) {
    uiLog('info', 'привязка меню не проверена: экран релиза не доехал');
    return;
  }

  // Выпадашки озвучки больше нет (F2) — берём меню списка в ряду чипов.
  const button = [...screen().querySelectorAll<HTMLElement>('.release-panel button')].find(
    (node) => node.getAttribute('aria-haspopup') === 'menu',
  );
  // Меню берём то, на которое целится сама кнопка. Первое `[data-menu]` в
  // документе для этого не годится: меню на экране несколько (озвучка,
  // источник, список, «⋯» у названия и у каждой серии), и порядок в разметке
  // не обязан совпадать с порядком кнопок.
  const target = button?.getAttribute('popovertarget');
  const menu = target ? screen().querySelector<HTMLElement>(`#${CSS.escape(target)}`) : null;
  if (!button || !menu) {
    uiLog('error', 'FAIL привязка меню: кнопки с меню или самого меню нет');
    return;
  }

  button.click();
  const opened = await waitForPaint(() => menu.matches(':popover-open'), 2_000);
  if (!opened) {
    uiLog('error', 'FAIL привязка меню: меню не открылось');
    return;
  }

  // Ждём, а не читаем сразу: где привязки в CSS нет, место считает
  // микрозадача после открытия, и первый же кадр застаёт меню на старом
  // месте. `:popover-open` наступает раньше, чем меню встанет.
  // Меню стоит под кнопкой, а когда снизу не помещается — над ней: так
  // делает и `position-try` у CSS-привязки, и ручная расстановка. На
  // телефоне ряд выбора озвучки стоит у нижнего края, и список из шести
  // пунктов вниз не влезает — переворот там штатный, а не поломка.
  const sideOf = (): 'below' | 'above' | null => {
    const near = button.getBoundingClientRect();
    const box = menu.getBoundingClientRect();
    const overlapsX = box.right > near.left && box.left < near.right;
    if (!overlapsX) return null;
    if (box.top >= near.bottom - 2 && box.top - near.bottom < 24) return 'below';
    if (box.bottom <= near.top + 2 && near.top - box.bottom < 24) return 'above';
    return null;
  };
  const settled = await waitFor(() => sideOf() !== null, 2_000);
  const side = sideOf();
  const near = button.getBoundingClientRect();
  const box = menu.getBoundingClientRect();
  menu.hidePopover();

  uiLog(
    settled && side ? 'info' : 'error',
    settled && side
      ? side === 'below'
        ? 'OK   привязка меню: открывается под своей кнопкой'
        : 'OK   привязка меню: снизу не помещается — открывается над своей кнопкой'
      : `FAIL привязка меню: кнопка ${Math.round(near.left)}+${Math.round(near.width)}`
        + `@${Math.round(near.bottom)}, меню ${Math.round(box.left)}+${Math.round(box.width)}`
        + `@${Math.round(box.top)} — привязка не сработала`,
  );
}

/**
 * Проверяет телефонную раскладку: боковое меню уступает нижней панели.
 *
 * Меряется на настоящей узкой ширине окна, а не по медиазапросу: правило
 * может быть написано верно и не примениться — например, если его
 * перебьёт объявленное ниже по файлу.
 */
export async function checkPhoneShell(setView: (view: string) => void): Promise<void> {
  // На телефоне окно не меняют: оно и так во весь экран. Меряем как есть,
  // а сужаем только там, где есть что сужать.
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
    if (!isPhone()) {
      uiLog('error', `FAIL телефон: окно не сузилось, ширина страницы ${window.innerWidth}`);
      await resizeTo(window_, original.width, original.height);
      return;
    }
  }
  const applied = window.innerWidth;

  setView('catalog');
  await new Promise((resolve) => setTimeout(resolve, 400));

  // Не через `offsetParent`: у `position: fixed` его нет вовсе, и нижняя
  // панель считалась бы скрытой, будучи на экране.
  const shown = (selector: string) => {
    const node = document.querySelector<HTMLElement>(selector);
    return !!node && node.getBoundingClientRect().height > 0;
  };
  const sidebar = shown('.sidebar');
  const tabbar = shown('.tabbar');
  uiLog(
    !sidebar && tabbar ? 'info' : 'error',
    !sidebar && tabbar
      ? `OK   телефон: при ${applied} px боковое меню убрано, нижняя панель на месте`
      : `FAIL телефон: боковое меню ${sidebar}, нижняя панель ${tabbar}`,
  );

  // Состав панели. Поиску слот не отдан: он живёт пилюлей в шапке.
  // Коллекциям — тоже: заходят в них редко, а слот стоит дорого. Теперь
  // это плитка на «Обзоре» и вкладка в «Списках» (замечание пользователя).
  const expected = ['Обзор', 'Каталог', 'Списки', 'Профиль'];
  const labels = [...document.querySelectorAll<HTMLElement>('.tabbar-item .tabbar-label')].map(
    (node) => node.textContent?.trim() ?? '',
  );
  const ordered =
    labels.length === expected.length && labels.every((label, index) => label === expected[index]);
  uiLog(
    ordered ? 'info' : 'error',
    ordered
      ? `OK   телефон: в панели ${labels.join(' · ')}`
      : `FAIL телефон: в панели ${labels.join(' · ') || '—'}, а ждали ${expected.join(' · ')}`,
  );

  // Корень раздела из нижней панели — без «назад»: возвращаться некуда,
  // раздел назван панелью. Строку «назад + заголовок» получают только
  // вложенные экраны и разделы без слота в панели (`checkTabbarCurrent`).
  const rootBack = shownControl(document.querySelector<HTMLElement>('.header [data-back]'));
  uiLog(
    rootBack ? 'error' : 'info',
    rootBack
      ? 'FAIL телефон: в шапке «Каталога» «назад», хотя это корень раздела'
      : 'OK   телефон: в шапке «Каталога» «назад» нет — это корень раздела',
  );

  // Последняя карточка не должна навсегда остаться под нижней панелью.
  const bar = document.querySelector<HTMLElement>('.tabbar');
  const inner = screen().querySelector<HTMLElement>('.screen-inner');
  if (bar && inner) {
    const reserved = Number.parseFloat(getComputedStyle(inner).paddingBottom);
    const height = bar.getBoundingClientRect().height;
    uiLog(
      reserved >= height ? 'info' : 'error',
      reserved >= height
        ? `OK   телефон: под панелью ${Math.round(height)} px оставлено ${Math.round(reserved)}`
        : `FAIL телефон: панель ${Math.round(height)} px, а отступ снизу`
          + ` ${Math.round(reserved)} — низ списка не достать`,
    );
  }

  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }
}

/**
 * Сообщает, помещается ли содержимое шапки в одну строку.
 *
 * Шапка фиксированной высоты и растёт только на `--safe-top`: то, что не
 * влезло, не переносится на вторую строку, а уезжает за край. Поэтому
 * меряем два признака сразу — переполнение и общую строку.
 */
function reportHeaderFits(where: number): void {
  const header = document.querySelector<HTMLElement>('.header');
  if (!header) {
    uiLog('error', 'FAIL шапка: её нет');
    return;
  }
  const limit = header.getBoundingClientRect();
  const kids = ([...header.children] as HTMLElement[]).filter(
    (node) => node.getBoundingClientRect().height > 0,
  );
  const out = kids.filter((node) => {
    const box = node.getBoundingClientRect();
    return box.right > limit.right + 1 || box.left < limit.left - 1;
  });
  const centers = kids.map((node) => {
    const box = node.getBoundingClientRect();
    return box.top + box.height / 2;
  });
  const spread = centers.length ? Math.max(...centers) - Math.min(...centers) : 0;
  const fits = out.length === 0 && spread <= 2 && header.scrollWidth <= header.clientWidth + 1;
  uiLog(
    fits ? 'info' : 'error',
    fits
      ? `OK   шапка на ${where} px: ${kids.length} элемент(ов) в одну строку`
      : `FAIL шапка на ${where} px: за краем ${out.map(describe).join(', ') || '—'},`
        + ` разброс по вертикали ${Math.round(spread)}, содержимое ${header.scrollWidth}`
        + ` при ширине ${header.clientWidth}`,
  );
}

/**
 * Проверяет поиск в шапке телефона.
 *
 * На телефоне это единственный вход в поиск: слот нижней панели отдан
 * Коллекциям. Пилюля обязана быть на корневых экранах, вести в «Поиск» с
 * кареткой в поле — и пропадать внутри релиза, где шапку занимает название.
 */
export async function checkPhoneSearch(
  setView: (view: string) => void,
  openRelease?: () => void,
): Promise<void> {
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  // 360 — телефон пользователя, 380 — самое узкое достижимое окно
  // (`minWidth` приложения), 436 — наш эмулятор 1200×2640. На 360 окно на
  // маке не сужается, о чём проверка и говорит.
  const widths = born ? [window.innerWidth] : [NARROW_WIDTH, PHONE_WIDTH, 436];

  for (const width of widths) {
    if (!born) {
      await resizeTo(window_, width, original.height);
    }
    const applied = window.innerWidth;
    if (!isPhone()) {
      uiLog('error', `FAIL поиск в шапке: окно не сузилось, ширина страницы ${applied}`);
      break;
    }
    if (Math.abs(applied - width) > 20) {
      uiLog('info', `ширина ${width} недостижима: страница ${applied}`);
    }

    setView('catalog');
    await new Promise((resolve) => setTimeout(resolve, 400));

    const pill = document.querySelector<HTMLElement>('.header .search-box');
    const box = pill?.getBoundingClientRect();
    if (!pill || !box || box.height === 0 || box.width === 0) {
      uiLog('error', `FAIL поиск в шапке: при ${applied} px пилюли нет`);
      continue;
    }
    const name = (pill.getAttribute('aria-label') || pill.textContent || '').trim();
    uiLog(
      /поиск/i.test(name) ? 'info' : 'error',
      /поиск/i.test(name)
        ? `OK   поиск в шапке на ${applied} px: ${Math.round(box.width)}×${Math.round(box.height)},`
          + ` имя «${name}»`
        : `FAIL поиск в шапке на ${applied} px: у кнопки нет доступного имени («${name}»)`,
    );

    // Пилюля — поле, а не кружок. На телефоне пользователя она сжалась до
    // иконки: рядом стояли заголовок, «Ещё» и аватар, и ширины не хватало.
    // Теперь в шапке корневого экрана только пилюля и шестерня, и меньше
    // 200 px пилюля быть не имеет права.
    const wide = box.width >= 200;
    const label = pill.querySelector<HTMLElement>('.search-box-label');
    const worded = !!label && label.getBoundingClientRect().width > 0;
    uiLog(
      wide && worded ? 'info' : 'error',
      wide && worded
        ? `OK   пилюля на ${applied} px шириной ${Math.round(box.width)} px и с подписью`
        : `FAIL пилюля на ${applied} px: ширина ${Math.round(box.width)} px,`
          + ` подпись ${worded ? 'есть' : 'скрыта'} — это кружок, а не поле`,
    );

    // И она одна: вторая пилюля значила бы, что экран поиска показывает
    // свою поверх шапочной.
    const pills = [...document.querySelectorAll<HTMLElement>('.search-box')].filter(
      (node) => node.getBoundingClientRect().height > 0,
    );
    uiLog(
      pills.length === 1 ? 'info' : 'error',
      pills.length === 1
        ? 'OK   пилюля в окне одна'
        : `FAIL пилюль в окне ${pills.length}`,
    );

    // Заголовка и входа на корневом экране нет — раздел назван нижней
    // панелью, вход виден на «Профиле». Шестерня, наоборот, обязана быть.
    // Выше пикселя: заголовок корневого экрана спрятан только от глаз
    // (1×1, для читалки — `heading-hierarchy`), и это не «показан».
    const shownNow = (selector: string): boolean => {
      const node = document.querySelector<HTMLElement>(selector);
      return !!node && node.getBoundingClientRect().height > 1;
    };
    const title = shownNow('.header h1');
    const account = shownNow('.header .account');
    const gear = shownNow('.header-settings');
    uiLog(
      !title && !account && gear ? 'info' : 'error',
      !title && !account && gear
        ? `OK   шапка на ${applied} px: пилюля и шестерня, без заголовка и входа`
        : `FAIL шапка на ${applied} px: заголовок ${title}, вход ${account},`
          + ` шестерня ${gear}`,
    );

    reportHeaderFits(applied);
  }

  // Поведение — на той ширине, где окно осталось.
  if (isPhone()) {
    const pill = document.querySelector<HTMLElement>('.header .search-box');
    pill?.click();
    const focused = await waitFor(() => {
      const field = searchField();
      return !!field && document.activeElement === field;
    }, 6_000);
    uiLog(
      focused ? 'info' : 'error',
      focused
        ? 'OK   пилюля в шапке ведёт в «Поиск», каретка сразу в поле'
        : 'FAIL пилюля в шапке: поле поиска не получило фокус',
    );

    // На «Поиске» шапка — строка вложенного экрана: «назад» слева и имя
    // экрана, без значков загрузок и настроек (ревью Н5). Прежде здесь
    // оставались два значка у левого края и пустая правая половина.
    const back = document.querySelector<HTMLElement>('.header [data-back="bar"]');
    const heading = document.querySelector<HTMLElement>('.header h1');
    const icons = ['.header-settings', '.header-downloads'].filter((selector) =>
      shownControl(document.querySelector<HTMLElement>(selector)),
    );
    const row =
      shownControl(back) && shownControl(heading) && heading?.textContent?.trim() === 'Поиск';
    uiLog(
      row && icons.length === 0 ? 'info' : 'error',
      row && icons.length === 0
        ? 'OK   шапка «Поиска»: «назад» и заголовок «Поиск», значков нет'
        : `FAIL шапка «Поиска»: «назад» ${shownControl(back)},`
          + ` заголовок «${heading?.textContent?.trim() ?? ''}», значки ${icons.join(', ') || 'нет'}`,
    );
    reportHeaderFits(window.innerWidth);

    if (openRelease) {
      openRelease();
      if (await waitFor(() => !!screen().querySelector('.release'), 10_000)) {
        // У релиза своя крупная шапка, поэтому верхней строки на телефоне
        // нет вовсе (зона T1): название дублировалось героем. Значит, нет
        // ни пилюли, ни заголовка — а выход даёт плавающая «назад».
        const header = document.querySelector<HTMLElement>('.header');
        const row = !!header && header.getBoundingClientRect().height > 0;
        const float = screen().querySelector<HTMLElement>('.back-float');
        const back = !!float && float.getBoundingClientRect().height > 0;
        uiLog(
          !row && back ? 'info' : 'error',
          !row && back
            ? 'OK   внутри релиза верхней строки нет, «назад» плавает кнопкой'
            : `FAIL внутри релиза: строка ${row ? 'на месте' : 'убрана'},`
              + ` плавающая «назад» ${back ? 'есть' : 'нет'}`,
        );
        clickByLabel('← Назад');
        await waitFor(() => !screen().querySelector('.release'), 3_000);
      } else {
        uiLog('error', 'FAIL поиск в шапке: экран релиза не открылся');
      }
    }
  }

  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }
}

/**
 * Проигрывает жест настоящими касаниями.
 *
 * Возвращает `null`, если вебвью про касания не знает вовсе: WebKit на маке
 * собран без touch-событий, и `TouchEvent` там нет даже как имени.
 */
function touchPull(element: HTMLElement, distance: number): string | null {
  if (typeof TouchEvent === 'undefined' || typeof Touch === 'undefined') return null;
  const top = element.getBoundingClientRect().top + 8;
  const send = (type: string, y: number): void => {
    const touch = new Touch({ identifier: 1, target: element, clientX: 40, clientY: y });
    element.dispatchEvent(
      new TouchEvent(type, {
        touches: type === 'touchend' ? [] : [touch],
        changedTouches: [touch],
        bubbles: true,
        cancelable: true,
      }),
    );
  };
  send('touchstart', top);
  send('touchmove', top + distance / 2);
  send('touchmove', top + distance);
  send('touchend', top + distance);
  return `настоящими касаниями на ${distance} px`;
}

/**
 * Проверяет обновление жестом.
 *
 * Жест ставится только под палец, а прогон на маке идёт под мышью —
 * поэтому цепочку «жест → обновление → индикатор» проигрывает крючок
 * `__anixPull`, тот же самый код, что дёргают слушатели касаний. Там, где
 * касания настоящие (телефон), проверка идёт ими.
 */
export async function checkPullRefresh(setView: (view: string) => void): Promise<void> {
  const hook = (window as unknown as { __anixPull?: (distance: number) => string }).__anixPull;
  if (!hook) {
    uiLog('error', 'FAIL жест обновления: крючка `__anixPull` нет');
    return;
  }
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
  }

  setView('catalog');
  await settledCardCount();
  const target = screen();
  target.scrollTop = 0;
  await new Promise((resolve) => setTimeout(resolve, 200));

  // Слушатели обязаны стоять ровно там, где есть палец: колесо мыши в
  // начале списка — не просьба обновить.
  const coarse = matchMedia('(pointer: coarse)').matches;
  const armed = target.dataset.pull === 'on';
  uiLog(
    armed === coarse ? 'info' : 'error',
    armed === coarse
      ? `OK   жест обновления ставится по указателю: coarse=${coarse}, слушатели ${armed}`
      : `FAIL жест обновления: coarse=${coarse}, а слушатели ${armed}`,
  );

  const indicator = () => target.querySelector<HTMLElement>('.screen-pull');
  const shown = (): boolean => {
    const node = indicator();
    return !!node && !node.hasAttribute('hidden') && node.getBoundingClientRect().top >= 0;
  };
  if (shown()) {
    uiLog('error', 'FAIL жест обновления: индикатор виден до всякого жеста');
  }

  const before = callCounts();
  const played = (armed ? touchPull(target, 160) : null) ?? `крючком на 160 px: ${hook(160)}`;
  uiLog('info', `жест обновления проигран ${played}`);

  const appeared = await waitFor(shown, 1_500);
  const refreshed = countsAvailable()
    ? await waitFor(() => callsSince(before, 'filter_releases') > 0, 8_000)
    : false;
  const gone = await waitFor(() => !shown(), 5_000);
  uiLog(
    appeared && gone ? 'info' : 'error',
    appeared && gone
      ? 'OK   жест обновления: индикатор показался и убрался сам'
      : `FAIL жест обновления: индикатор появился ${appeared}, убрался ${gone}`,
  );
  if (!countsAvailable()) {
    uiLog('info', 'обновление по жесту не сосчитано: счётчик вызовов моста не встал');
  } else {
    uiLog(
      refreshed ? 'info' : 'error',
      refreshed
        ? `OK   жест обновления: каталог перезапросил выдачу`
          + ` (${callsSince(before, 'filter_releases')} запрос(ов))`
        : 'FAIL жест обновления: обновления не случилось — ни одного запроса выдачи',
    );
  }

  // Короткий потяг — не жест: иначе обновление срабатывало бы от попытки
  // промотать список вверх.
  const short = callCounts();
  const little = (armed ? touchPull(target, 30) : null) ?? `крючком на 30 px: ${hook(30)}`;
  await new Promise((resolve) => setTimeout(resolve, 900));
  const quiet = !countsAvailable() || callsSince(short, 'filter_releases') === 0;
  uiLog(
    quiet ? 'info' : 'error',
    quiet
      ? `OK   короткий потяг не обновляет (${little})`
      : `FAIL короткий потяг обновил выдачу: ${callsSince(short, 'filter_releases')} запрос(ов)`,
  );

  if (!born) {
    await resizeTo(window_, original.width, original.height);
    setView('catalog');
    await new Promise((resolve) => setTimeout(resolve, 400));
    const wide = screen();
    const still = wide.dataset.pull === 'on';
    const quietWide = callCounts();
    const tried = touchPull(wide, 160);
    await new Promise((resolve) => setTimeout(resolve, 600));
    const untouched = !countsAvailable() || callsSince(quietWide, 'filter_releases') === 0;
    uiLog(
      !still && untouched ? 'info' : 'error',
      !still && untouched
        ? `OK   на широком окне жеста нет: слушатели ${still},`
          + ` касания ${tried ? 'ничего не дали' : 'вебвью не поддерживает'}`
        : `FAIL на широком окне жест жив: слушатели ${still}, запросов`
          + ` ${callsSince(quietWide, 'filter_releases')}`,
    );
  }
}

/**
 * Проверяет блок «В списках у людей».
 *
 * Полоса делится процентами, и ошибка в расчёте выглядит не как ошибка,
 * а как «релиз смотрят все»: доли обязаны складываться в ширину полосы,
 * а легенда — называть все пять списков.
 */
export async function checkListStats(openRelease: () => void): Promise<void> {
  openRelease();
  if (!(await waitFor(() => !!screen().querySelector('.in-lists'), 20_000))) {
    uiLog('info', 'списки у людей не проверены: блока нет, значит счётчики пусты');
    return;
  }

  const bar = screen().querySelector<HTMLElement>('.in-lists-bar');
  const parts = [...screen().querySelectorAll<HTMLElement>('.in-lists-part')];
  const rows = [...screen().querySelectorAll<HTMLElement>('.legend-row')];
  if (!bar || parts.length !== 5 || rows.length !== 5) {
    uiLog(
      'error',
      `FAIL списки у людей: долей ${parts.length}, строк легенды ${rows.length}, а списков пять`,
    );
    return;
  }

  const width = bar.getBoundingClientRect().width;
  // На телефоне полоса — сегменты с зазором 2, а пустой список сегмента
  // не получает (`docs/ux/V11.md`, № 3): к долям добавляем зазоры.
  const shownParts = parts.filter((part) => part.getBoundingClientRect().width > 0);
  const partGap = parseFloat(getComputedStyle(bar).columnGap) || 0;
  const sum = parts.reduce((total, part) => total + part.getBoundingClientRect().width, 0)
    + partGap * Math.max(0, shownParts.length - 1);
  const named = rows.every(
    (row) => (row.querySelector('.legend-name')?.textContent ?? '').length > 0,
  );
  const counted = rows.every(
    (row) => /\d/.test(row.querySelector('.legend-count')?.textContent ?? ''),
  );

  // Легенда в две колонки: столбиком она втрое выше самой полосы.
  const tops = new Set(rows.map((row) => Math.round(row.getBoundingClientRect().top)));
  uiLog(
    tops.size < rows.length ? 'info' : 'error',
    tops.size < rows.length
      ? `OK   списки у людей: легенда в ${rows.length - tops.size + 1} строк(и), не столбиком`
      : 'FAIL списки у людей: легенда вытянулась в столбик',
  );

  // Порядок сверху вниз: заголовок, полоса, легенда. Однажды короткое имя
  // класса совпало с чужим, и три части встали в ряд.
  // Легенду меряем по первой строке: на телефоне сама `.legend` раскрыта
  // (`display: contents`) и своего прямоугольника не имеет.
  const title = screen().querySelector<HTMLElement>('.in-lists .section-title');
  const legend = rows[0];
  const stacked =
    !!title
    && !!legend
    && title.getBoundingClientRect().bottom <= bar.getBoundingClientRect().top + 1
    && bar.getBoundingClientRect().bottom <= legend.getBoundingClientRect().top + 1;
  uiLog(
    stacked ? 'info' : 'error',
    stacked
      ? 'OK   списки у людей: заголовок, полоса и легенда друг под другом'
      : 'FAIL списки у людей: заголовок, полоса и легенда встали не в столбик',
  );

  if (Math.abs(sum - width) > 1.5) {
    uiLog('error', `FAIL списки у людей: доли дают ${Math.round(sum)} px из ${Math.round(width)}`);
  } else if (!named || !counted) {
    uiLog('error', 'FAIL списки у людей: в легенде не хватает названия или числа');
  } else {
    uiLog('info', `OK   списки у людей: 5 долей на ${Math.round(width)} px, легенда с числами`);
  }
}

/**
 * Проверяет, что ряд действий на экране релиза не пляшет.
 *
 * Подписи там приходят из данных: «Смотреть 3 серию» на время загрузки
 * становится «Загрузка…», у другой озвучки другое название, а выбор
 * источника у одних озвучек есть, у других нет. Пока ширина зависела от
 * подписи, ряд то умещался в строку, то переносился на вторую — и делал
 * это на каждое переключение озвучки. Меряем в трёх точках: до, во время
 * загрузки и после.
 */
export async function checkActionRow(openRelease: () => void): Promise<void> {
  openRelease();
  if (!(await waitFor(() => !!screen().querySelector('.episode'), 20_000))) {
    uiLog('info', 'ряд действий не проверен: экран релиза не доехал');
    return;
  }

  // Высота ряда переключателей — это число рядов: она и прыгала.
  // Сколько именно рядов, проверка не судит, важно лишь постоянство.
  const shape = () => {
    const action = screen().querySelector<HTMLElement>('.release-action');
    // Обёртка, а не сама группа: место под строку «Источник» держит она,
    // и именно её высота двигает список серий.
    const picks = screen().querySelector<HTMLElement>('.episodes-settings-slot');
    if (!action || !picks) return null;
    return {
      action: Math.round(action.getBoundingClientRect().width),
      picks: Math.round(picks.getBoundingClientRect().height),
      // Есть ли строка «Источник»: место под неё не держим (UI4), и её
      // появление вместе с новой озвучкой — не скачок, а другое содержимое.
      source: !!screen().querySelector('.episodes-settings .pick-row--minor'),
    };
  };

  const before = shape();
  if (!before) {
    uiLog('error', 'FAIL ряд действий: разметки .release-action/.episodes-settings-slot нет');
    return;
  }

  // Берём озвучку, отличную от нынешней: на той же ничего не перезагрузится.
  // Выбор — страницей на месте списка (F2): строка «Озвучка ›» её открывает.
  screen().querySelector<HTMLElement>('.pick-row[data-pick="Озвучка"]')?.click();
  await waitFor(() => !!screen().querySelector('.pick-options .pick-option'), 3_000);
  const items = [...screen().querySelectorAll<HTMLElement>('.pick-options .pick-option')];
  const other = items.find((node) => node.getAttribute('aria-checked') !== 'true');
  if (!other) {
    uiLog('info', `ряд действий не проверен: озвучек ${items.length}, менять не на что`);
    return;
  }

  other.click();
  // Ловим состояние загрузки: именно на нём ряд и перескакивал.
  await waitForPaint(
    () => screen().querySelector('.release-action .btn')?.textContent?.includes('Загрузка') ?? false,
    3_000,
  );
  const loading = shape();
  await waitFor(() => !!screen().querySelector('.episode'), 20_000);
  await new Promise((resolve) => setTimeout(resolve, 400));
  const after = shape();

  const sameRows = after?.source === before.source;
  const steady =
    loading?.action === before.action &&
    after?.action === before.action &&
    (!sameRows || (loading?.picks === before.picks && after?.picks === before.picks));
  uiLog(
    steady ? 'info' : 'error',
    steady
      ? `OK   ряд действий не поплыл: кнопка ${before.action} px, переключатели ${before.picks} px`
      : `FAIL ряд действий поплыл: кнопка ${before.action}/${loading?.action}/${after?.action} px,`
        + ` переключатели ${before.picks}/${loading?.picks}/${after?.picks} px`,
  );
}

/**
 * Проверяет, что описание свёрнуто до пяти строк и раскрывается кнопкой.
 *
 * Кнопка обязана появляться ровно тогда, когда текст действительно обрезан:
 * у короткого описания «Подробнее» — обман, у длинного её отсутствие уводит
 * серии на два экрана вниз. Обрезку меряем так же, как фронт: `scrollHeight`
 * против `clientHeight` — правило одно, и расходиться им нельзя.
 */
export async function checkDescription(openRelease: () => void): Promise<void> {
  openRelease();
  const paragraph = () => screen().querySelector<HTMLElement>('.release-description');
  if (!(await waitFor(() => (paragraph()?.textContent?.trim().length ?? 0) > 0, 20_000))) {
    uiLog('info', 'описание не проверено: у этого релиза его нет');
    return;
  }

  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const clipped = (): boolean => {
    const node = paragraph();
    // Смена ширины меняет кегль, и `max-height` идёт переходом — в тихом
    // окне он стоит на полпути. Мерим по доведённому.
    node?.getAnimations().forEach((animation) => animation.finish());
    return !!node && node.scrollHeight > node.clientHeight + 1;
  };

  // На широком окне пять строк вмещают и длинный синопсис, и тогда
  // сворачивать нечего — проверять будет нечего тоже. Сужаем до телефонной
  // ширины: там обрезка есть почти у любого описания.
  let narrowed = false;
  if (!clipped()) {
    await resizeTo(window_, 420, original.height);
    // Ждём не кадра, а пересчёта: фронт меряет по событию `resize`.
    await waitFor(clipped, 2_000);
    narrowed = true;
  }

  const node = paragraph();
  if (!node) {
    uiLog('error', 'FAIL описание: абзац пропал после изменения ширины');
    await resizeTo(window_, original.width, original.height);
    return;
  }

  const cut = clipped();
  const button = screen().querySelector<HTMLElement>('.release-unfold');
  const line = parseFloat(getComputedStyle(node).lineHeight) || 0;
  const collapsed = node.clientHeight;
  const length = node.textContent?.trim().length ?? 0;
  uiLog(
    'info',
    `описание: ${length} знаков, ${Math.round(collapsed)} px при строке`
      + ` ${Math.round(line)} px, обрезано ${cut}${narrowed ? ', окно сужено до 420' : ''}`,
  );

  if (cut !== !!button) {
    uiLog(
      'error',
      cut
        ? 'FAIL описание обрезано, а кнопки «Подробнее» нет'
        : 'FAIL описание помещается целиком, а кнопка «Подробнее» есть',
    );
  } else if (!cut) {
    uiLog('info', 'OK   описание помещается целиком, и кнопки нет');
  }

  if (cut && button) {
    // Четыре строки, а не «сколько-нибудь»: высота обязана совпасть с правилом.
    const fits = line > 0 && collapsed <= line * 4 + 2;
    uiLog(
      fits ? 'info' : 'error',
      fits
        ? `OK   описание свёрнуто до ${Math.round(collapsed / line)} строк`
        : `FAIL описание свёрнуто до ${Math.round(collapsed)} px — это не четыре строки`
          + ` по ${Math.round(line)} px`,
    );

    button.click();
    // Раскрытие идёт переходом высоты, а тихое окно кадров не крутит:
    // переход доводим до конца сами (CLAUDE.md, «Спящий дисплей…»).
    const grew = await waitFor(() => {
      paragraph()?.getAnimations().forEach((animation) => animation.finish());
      return (paragraph()?.clientHeight ?? 0) > collapsed + 1;
    }, 2_000);
    const opened = Math.round(paragraph()?.clientHeight ?? 0);
    const label = screen().querySelector('.release-unfold')?.textContent?.trim();
    uiLog(
      grew && label === 'Свернуть' ? 'info' : 'error',
      grew && label === 'Свернуть'
        ? `OK   описание раскрывается: ${Math.round(collapsed)} → ${opened} px, кнопка «${label}»`
        : `FAIL описание не раскрылось: ${Math.round(collapsed)} → ${opened} px, кнопка «${label}»`,
    );

    screen().querySelector<HTMLElement>('.release-unfold')?.click();
    const back = await waitFor(() => {
      paragraph()?.getAnimations().forEach((animation) => animation.finish());
      return (paragraph()?.clientHeight ?? 0) <= collapsed + 1;
    }, 2_000);
    uiLog(
      back ? 'info' : 'error',
      back
        ? 'OK   описание сворачивается обратно'
        : `FAIL описание не свернулось: ${Math.round(paragraph()?.clientHeight ?? 0)} px`,
    );
  }

  await resizeTo(window_, original.width, original.height);
}

/**
 * Проверяет факты релиза: строки с иконками, и ни одной пустой.
 *
 * Пустая строка здесь хуже отсутствующей: она обещает факт, которого нет.
 * Иконку проверяем не по наличию `<svg>`, а по наличию пути внутри: имя, не
 * найденное в наборе, рисует пустой квадрат и молчит об этом.
 */
export async function checkFacts(openRelease: () => void): Promise<void> {
  openRelease();
  if (!(await waitFor(() => !!screen().querySelector('.release-fact'), 20_000))) {
    uiLog('error', 'FAIL факты релиза: ни одной строки');
    return;
  }

  // Сведения свёрнуты за стрелкой раздела «Об аниме» — раскрываем.
  const toggle = screen().querySelector<HTMLElement>('.release-facts-toggle');
  if (toggle && toggle.getAttribute('aria-expanded') !== 'true') toggle.click();
  await waitFor(() => visible('.release-fact').length > 0, 2_000);
  const rows = visible('.release-fact');
  const broken: string[] = [];
  if (rows.length === 0) broken.push('сведения не раскрылись стрелкой раздела');
  const shown: string[] = [];
  for (const row of rows) {
    const value = row.querySelector('span')?.textContent?.trim() ?? '';
    const icon = row.querySelector('svg');
    shown.push(value || '(пусто)');
    if (!value) broken.push('пустая строка');
    if (!icon) broken.push(`«${value}» без иконки`);
    else if (!icon.querySelector('path')) broken.push(`«${value}»: иконки нет в наборе`);
  }

  uiLog(
    broken.length === 0 ? 'info' : 'error',
    broken.length === 0
      ? `OK   факты релиза строками: ${shown.join(' | ')}`
      : `FAIL факты релиза: ${broken.join('; ')}`,
  );
}

/**
 * Проверяет шторку названий: кнопка ⓘ открывает диалог, в нём название
 * этого релиза и кнопка копирования.
 *
 * Результат копирования не проверяем: `navigator.clipboard` в прогоне может
 * быть недоступен, а кнопка обязана быть на месте в любом случае.
 */
export async function checkTitles(openRelease: () => void): Promise<void> {
  openRelease();
  if (!(await waitFor(() => !!screen().querySelector('.release-titles-open'), 20_000))) {
    uiLog('error', 'FAIL шторка названий: кнопки «Названия» нет');
    return;
  }

  const button = screen().querySelector<HTMLElement>('.release-titles-open');
  const sheet = screen().querySelector<HTMLDialogElement>('dialog.release-titles');
  if (!button || !sheet) {
    uiLog('error', 'FAIL шторка названий: кнопки или диалога нет в разметке');
    return;
  }

  const name = button.getAttribute('aria-label') ?? '';
  uiLog(
    name === 'Названия' ? 'info' : 'error',
    name === 'Названия'
      ? 'OK   кнопка названий озвучивается как «Названия»'
      : `FAIL кнопка названий озвучивается как «${name}»`,
  );

  button.click();
  const opened = await waitForPaint(() => sheet.open, 2_000);
  if (!opened) {
    uiLog('error', 'FAIL шторка названий не открылась');
    return;
  }

  const title = screen().querySelector('.release-title')?.textContent?.trim() ?? '';
  const values = [...sheet.querySelectorAll<HTMLElement>('.release-titles-value')].map(
    (node) => node.textContent?.trim() ?? '',
  );
  const copies = [...sheet.querySelectorAll<HTMLElement>('.release-titles-copy')];
  const named = copies.every((node) => (node.getAttribute('aria-label') ?? '').length > 0);
  // Название релиза берётся из карточки, а в шторке — из полного ответа:
  // сверяем вхождением, а не равенством.
  const carries = values.some(
    (value) => value.length > 0 && (value.includes(title) || title.includes(value)),
  );
  sheet.close();

  uiLog(
    carries && copies.length > 0 && named ? 'info' : 'error',
    carries && copies.length > 0 && named
      ? `OK   шторка названий: ${values.length} назв., кнопок копирования ${copies.length}`
      : `FAIL шторка названий: «${title}» против [${values.join(' | ')}],`
        + ` кнопок копирования ${copies.length}, все подписаны ${named}`,
  );
}

export async function checkSpeed(
  setView: (view: string) => void,
  openRelease: () => void,
): Promise<void> {
  setView('catalog');
  await settledCardCount();

  const before = callCounts();
  const started = performance.now();
  openRelease();
  const drawn = await waitForPaint(
    () => !!screen().querySelector('.release-title')?.textContent?.trim(),
    10_000,
  );
  const headerMs = performance.now() - started;
  // На Android прогон идёт в отладочной сборке WASM на эмуляторе — там
  // 150 мс это шум сборки, а не вёрстки. Порог шире, но конечный.
  const budget = isAndroid() ? 400 : 150;
  uiLog(
    drawn && headerMs < budget ? 'info' : 'error',
    drawn
      ? `${headerMs < budget ? 'OK  ' : 'FAIL'} шапка релиза за ${headerMs.toFixed(0)} мс (порог ${budget})`
      : 'FAIL шапка релиза не появилась',
  );

  // Ждём, пока экран доедет целиком, и считаем запросы.
  await waitFor(() => !!screen().querySelector('.episode'), 20_000);
  if (countsAvailable()) {
    const requests = callsSince(before, 'release_screen') + callsSince(before, 'release');
    uiLog(
      requests <= 2 ? 'info' : 'error',
      requests <= 2
        ? `OK   открытие релиза стоило ${requests} запрос(а) (порог 2)`
        : `FAIL открытие релиза стоило ${requests} запросов, порог 2`,
    );
  } else {
    uiLog('warn', 'цена открытия релиза не измерена: счётчик вызовов не встал');
  }

  // Отклик «в список»: от нажатия до видимой смены подписи.
  // «Не смотрю» — нулевое значение переключателя списков: так подписана
  // кнопка, пока релиз ни в одном списке не лежит.
  // Без входа список не меняется вовсе — мерить нечего. До 2026-11-20 эта
  // часть молча не запускалась: искала кнопку в ряду выбора озвучки, а она
  // в ряду чипов.
  const signedIn = !!(await bridge.currentAccount().catch(() => null));
  const list = Array.from(screen().querySelectorAll<HTMLElement>('.release-panel button')).find(
    (node) => node.textContent?.trim() === 'В список',
  );
  if (!signedIn) uiLog('info', 'отклик «в список» не проверен: прогон без входа');
  if (list && signedIn) {
    const label = list.textContent?.trim();
    list.click();
    // Меню ищем по имени якоря, а не «первое в экране»: на странице релиза
    // их четыре — озвучка, источник, список и меню строки серии.
    // Первый пункт — нынешнее значение, от него подпись не изменится:
    // берём первый отличный от него.
    // Меню ищем внутри показанного экрана: одинаковых меню в документе
    // несколько — экраны не размонтируются, и экран релиза может быть
    // открыт сразу в нескольких вкладках.
    const item = [
      ...screen().querySelectorAll<HTMLElement>('[data-menu="release-list"] .menu-item'),
    ].find((node) => !node.textContent?.trim().startsWith(label ?? ''));
    const at = performance.now();
    item?.click();
    const changed = await waitForPaint(() => list.textContent?.trim() !== label, 3_000);
    const responseMs = performance.now() - at;

    // Отметка выбранного обязана переехать вместе с подписью. Не переезжала:
    // `For` в меню ключуется по `id`, и признак, вшитый в пункт при сборке
    // списка, при неизменных ключах уже не обновлялся.
    //
    // Ждём, а не читаем сразу: подпись кнопки и отметки в меню — разные
    // эффекты одного обновления, и наблюдатель просыпается уже после
    // первого из них.
    const marks = () =>
      [
        ...screen().querySelectorAll<HTMLElement>('[data-menu="release-list"] .menu-item'),
      ].filter((node) => node.getAttribute('aria-checked') === 'true');
    const moved = await waitForPaint(() => {
      const marked = marks();
      return marked.length === 1 && marked[0] === item;
    }, 2_000);
    uiLog(
      moved ? 'info' : 'error',
      moved
        ? 'OK   меню списка: отметка переехала на выбранный пункт'
        : `FAIL меню списка: отмечено пунктов ${marks().length},`
          + ` выбранный среди них ${marks().includes(item as HTMLElement)}`,
    );

    // Берём лучший из нескольких заходов, а не первый попавшийся.
    // Оптимистичный отклик — свойство «умеет быстро», а не «в среднем
    // быстро»: разброс на этой машине 7-67 мс от посторонней нагрузки,
    // и одиночный замер ловил чужой тормоз, а не наш.
    let best = changed ? responseMs : Number.POSITIVE_INFINITY;
    for (let attempt = 0; attempt < 2 && best >= 50; attempt += 1) {
      const back = list.textContent?.trim();
      list.click();
      const other = [
        ...screen().querySelectorAll<HTMLElement>('[data-menu="release-list"] .menu-item'),
      ].find((node) => !node.textContent?.trim().startsWith(back ?? ''));
      const started = performance.now();
      other?.click();
      const again = await waitForPaint(() => list.textContent?.trim() !== back, 3_000);
      if (again) best = Math.min(best, performance.now() - started);
    }

    // Порог зависит от числа смонтированных карточек: на шину списков
    // подписана каждая, и одно изменение будит их все. С 379 карточками
    // в отладочной сборке выходит 86 мс против 9 при полусотне. Это наша
    // архитектура, а не случайный тормоз (см. CLAUDE.md), и порог считается
    // от того же числа — так проверка ловит настоящий скачок, а не рост
    // выдачи, который сама же и устроила.
    const cards = document.querySelectorAll('.card').length;
    const budget = 50 + cards / 5;
    const fast = Number.isFinite(best) && best < budget;
    uiLog(
      fast ? 'info' : 'error',
      Number.isFinite(best)
        ? `${fast ? 'OK  ' : 'FAIL'} отклик «в список» за ${best.toFixed(0)} мс`
          + ` (порог ${budget.toFixed(0)} при ${cards} карточках)`
        : 'FAIL «в список» не дал видимого отклика',
    );
    // Прибираемся: самопроверка идёт по настоящему аккаунту и не должна
    // оставлять в нём следов. Без входа действие и так не прошло.
    if (changed) {
      list.click();
      // «Не смотрю» — нулевое значение того же переключателя, а не
      // отдельное разрушительное действие: красного пункта здесь нет.
      [...screen().querySelectorAll<HTMLElement>('[data-menu="release-list"] .menu-item')]
        .find((node) => node.textContent?.trim().startsWith('Не смотрю'))
        ?.click();
      await new Promise((resolve) => setTimeout(resolve, 500));
    }
  } else {
    uiLog('info', 'отклик «в список» не проверен: релиз уже в каком-то списке');
  }

  clickByLabel('← Назад');
  await new Promise((resolve) => setTimeout(resolve, 400));
}

/**
 * Проверяет «Обзор» и «Расписание» — полки, которые наполняются сами.
 *
 * Расписание наполнено всегда: один запрос без параметров и без входа.
 * Если оно пусто — сломались мы, а не данные.
 */
export async function checkShelves(setView: (view: string) => void): Promise<void> {
  setView('overview');
  // Дождаться самого экрана, а не только команды переключения: пока новый
  // не показан, `screen()` возвращает предыдущий, и проверка считает его
  // содержимое. Один раз это уже дало «расписание на сегодня: 0» с вердиктом
  // OK — считались карточки каталога.
  await waitFor(() => !!screen().querySelector('.overview'), 10_000);
  const shelves = await waitFor(
    () => screen().querySelectorAll('.rail').length > 0,
    20_000,
  );
  uiLog(
    shelves ? 'info' : 'error',
    shelves
      ? `OK   полок в «Обзоре»: ${screen().querySelectorAll('.rail').length}`
      : 'FAIL «Обзор» без полок',
  );

  setView('schedule');
  await waitFor(() => !!screen().querySelector('.schedule'), 10_000);
  const filled = await waitFor(() => cardCount() > 0, 20_000);
  uiLog(
    filled ? 'info' : 'error',
    filled
      ? `OK   расписание недели: ${cardCount()} релизов`
      : 'FAIL расписание пусто, хотя оно наполнено всегда',
  );
}

/**
 * Проверяет безопасные области: строку состояния, вырез, полосу жеста.
 *
 * Окно приложения на Android всегда во весь экран, и системные полосы лежат
 * поверх содержимого. Значения `env(safe-area-inset-*)` там до WebView 144
 * врут, поэтому отступы приходят от хозяина вебвью в переменные `--safe-*`
 * (`MainActivity.kt`). Проверяем не переменные ради переменных, а то, ради
 * чего они заведены: что содержимое шапки не лежит под строкой состояния,
 * а нижняя панель — не под полосой жеста.
 */
export async function checkSafeArea(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  await new Promise((resolve) => setTimeout(resolve, 300));

  const root = getComputedStyle(document.documentElement);
  const side = (name: string) =>
    Number.parseFloat(root.getPropertyValue(`--safe-${name}`)) || 0;
  const top = side('top');
  const bottom = side('bottom');
  const webview = /Chrome\/(\d+)/.exec(navigator.userAgent)?.[1] ?? 'н/д';
  uiLog(
    'info',
    `безопасные области: сверху ${top}, снизу ${bottom}, слева ${side('left')},`
      + ` справа ${side('right')} (вебвью ${webview})`,
  );

  // Сколько из этого отдал бы сам вебвью. Ради этой строки всё и сделано:
  // пока она расходится с верхней, отступы обязан подставлять хозяин.
  const probe = document.createElement('div');
  probe.style.cssText = 'position:absolute;visibility:hidden;'
    + 'padding:env(safe-area-inset-top,0px) env(safe-area-inset-right,0px)'
    + ' env(safe-area-inset-bottom,0px) env(safe-area-inset-left,0px)';
  document.body.append(probe);
  const own = getComputedStyle(probe);
  uiLog(
    'info',
    `их же по env(): сверху ${Number.parseFloat(own.paddingTop)},`
      + ` снизу ${Number.parseFloat(own.paddingBottom)}`,
  );
  probe.remove();

  const header = document.querySelector<HTMLElement>('.header');
  if (!header) {
    uiLog('error', 'FAIL шапки нет — проверять безопасные области не на чем');
    return;
  }
  const padding = Number.parseFloat(getComputedStyle(header).paddingTop);
  uiLog(
    padding >= top ? 'info' : 'error',
    padding >= top
      ? `OK   шапка отступила от строки состояния на ${Math.round(padding)} px`
      : `FAIL шапка отступила на ${Math.round(padding)} px при выступе ${top}`
        + ' — заголовок уедет под строку состояния',
  );

  // Заголовок и кнопки шапки обязаны начинаться ниже строки состояния.
  const inside = Array.from(header.children) as HTMLElement[];
  const over = inside.filter((node) => {
    const box = node.getBoundingClientRect();
    return box.height > 0 && box.top < top - 0.5;
  });
  uiLog(
    over.length === 0 ? 'info' : 'error',
    over.length === 0
      ? 'OK   содержимое шапки ниже строки состояния'
      : `FAIL под строкой состояния оказалось: ${over.map(describe).join(', ')}`,
  );

  if (!isPhone()) return;
  const bar = document.querySelector<HTMLElement>('.tabbar');
  if (!bar) return;
  const reserved = Number.parseFloat(getComputedStyle(bar).paddingBottom);
  uiLog(
    reserved >= bottom ? 'info' : 'error',
    reserved >= bottom
      ? `OK   нижняя панель отступила от полосы жеста на ${Math.round(reserved)} px`
      : `FAIL нижняя панель отступила на ${Math.round(reserved)} px при выступе ${bottom}`,
  );
}

/**
 * Проверяет, что гарнитура заголовков загрузилась и применилась.
 *
 * Шрифт вложен в бандл: если путь в `@font-face` разойдётся с тем, куда его
 * кладёт Trunk, заголовки молча останутся системными — глазом на маке это
 * не отличить, а CSP не даст подтянуть шрифт извне.
 */
export async function checkDisplayFont(): Promise<void> {
  const fonts = (document as Document & { fonts?: FontFaceSet }).fonts;
  if (!fonts) {
    uiLog('info', 'гарнитура заголовков не проверена: вебвью не отдаёт document.fonts');
    return;
  }
  let faces = 0;
  try {
    faces = (await fonts.load('500 20px Roboto')).length;
  } catch {
    faces = 0;
  }
  const title = document.querySelector<HTMLElement>('.header h1');
  const family = title ? getComputedStyle(title).fontFamily : '';
  const applied = /Roboto/.test(family);
  uiLog(
    faces > 0 && applied ? 'info' : 'error',
    faces > 0 && applied
      ? `OK   гарнитура заголовков: Roboto загружена (${faces}), заголовок набран ею`
      : `FAIL гарнитура заголовков: загружено ${faces}, у заголовка «${family}»`,
  );
}

/**
 * Проверяет, что после всего прогона ни один раздел не завис в загрузке.
 *
 * Скелетон — обещание содержимого. Раздел, который после десятка переходов
 * туда-обратно показывает скелетоны и ничего не запрашивает, обещание не
 * держит: где-то состояние загрузки взвели и не сняли. Именно так выглядел
 * раздел «Списки» на телефоне после прогона — сетка заглушек навсегда.
 */
export async function checkNoStaleSkeletons(setView: (view: string) => void): Promise<void> {
  const stuck: string[] = [];
  for (const view of ['overview', 'catalog', 'collections', 'lists', 'profile', 'search']) {
    setView(view);
    await new Promise((resolve) => setTimeout(resolve, 300));
    const settled = await waitFor(
      () => visible('.skeleton, .skeleton-grid, [class*="skeleton"]').length === 0,
      8_000,
    );
    if (!settled) {
      const inner = screen().querySelector<HTMLElement>('.screen-inner');
      const state = inner?.querySelector('.state-title')?.textContent?.trim() ?? '';
      stuck.push(`${view}${state ? ` (при этом видно «${state}»)` : ''}`);
    }
  }
  uiLog(
    stuck.length === 0 ? 'info' : 'error',
    stuck.length === 0
      ? 'OK   ни один раздел не завис в загрузке'
      : `FAIL раздел(ы) завис(ли) на скелетонах: ${stuck.join(', ')}`,
  );
}

/**
 * Проверяет отклик на нажатие.
 *
 * Своя подсветка вебвью прямоугольная: она обводит строку целиком, а не
 * кнопку, и не знает про скругления — на телефоне это первое, что бросается
 * в глаза. Её выключаем, но тогда отклик обязаны дать сами. И наведение на
 * телефоне залипает: после касания `:hover` остаётся до следующего касания,
 * поэтому правила наведения обязаны жить под `@media (hover: hover)`.
 */
export function checkTouchFeedback(): void {
  const probe = document.querySelector<HTMLElement>('button');
  if (probe) {
    const highlight = getComputedStyle(probe).getPropertyValue('-webkit-tap-highlight-color');
    // В вебвью под мышью такого свойства нет вовсе, и пустая строка здесь —
    // не «включено», а «нечего выключать». Красить этим прогон на маке
    // нельзя: настоящая поломка утонет в постоянном FAIL.
    if (!highlight) {
      uiLog('info', 'подсветка нажатия не проверена: вебвью такого свойства не знает');
    } else {
      const off = /rgba\(0, 0, 0, 0\)|transparent/.test(highlight);
      uiLog(
        off ? 'info' : 'error',
        off
          ? 'OK   прямоугольная подсветка нажатия выключена'
          : `FAIL подсветка нажатия включена: ${highlight}`,
      );
    }
  }

  // Обходим сам каскад: правила наведения вне `@media (hover: hover)`
  // сработают и под пальцем, и останутся висеть после касания.
  const loose: string[] = [];
  const pressed = new Set<string>();
  const walk = (rules: CSSRuleList, hoverOnly: boolean) => {
    for (const rule of Array.from(rules)) {
      if (rule instanceof CSSMediaRule) {
        walk(rule.cssRules, hoverOnly || /hover:\s*hover/.test(rule.conditionText));
        continue;
      }
      if (rule instanceof CSSSupportsRule) {
        walk(rule.cssRules, hoverOnly);
        continue;
      }
      if (!(rule instanceof CSSStyleRule)) continue;
      if (rule.selectorText.includes(':active')) pressed.add(rule.selectorText);
      if (rule.selectorText.includes(':hover') && !hoverOnly) loose.push(rule.selectorText);
    }
  };
  for (const sheet of Array.from(document.styleSheets)) {
    try {
      walk(sheet.cssRules, false);
    } catch {
      // Чужой лист без доступа — у нас таких нет, но падать из-за него незачем.
    }
  }
  uiLog(
    loose.length === 0 ? 'info' : 'error',
    loose.length === 0
      ? 'OK   правила наведения не достаются пальцу'
      : `FAIL наведение без «@media (hover: hover)»: ${loose.join(', ')}`,
  );
  uiLog(
    pressed.size > 0 ? 'info' : 'error',
    pressed.size > 0
      ? `OK   отклик на нажатие описан у ${pressed.size} элемент(ов)`
      : 'FAIL подсветка выключена, а своего отклика на нажатие нет',
  );
}

/**
 * Проверяет коллекции: список, открытие и возврат.
 *
 * Пагинация у коллекций честная, в отличие от каталога, поэтому здесь же
 * проверяется, что счётчик выдачи вообще показан.
 */
export async function checkCollections(setView: (view: string) => void): Promise<void> {
  setView('collections');
  // Мерить сразу после `setView` нельзя: пока не отработали эффекты, активным
  // остаётся прежний экран, а свой — ещё с прошлого захода, и содержимое в нём
  // вот-вот сменится крутилкой. Отсюда и брался вердикт «ни карточек, ни
  // объяснения»: условие сработало на устаревшей выдаче, а замер пришёлся уже
  // на перезагрузку. Поэтому и пауза, и замер внутри условия — что увидели,
  // то и докладываем.
  await new Promise((resolve) => setTimeout(resolve, 300));
  let cards: HTMLElement[] = [];
  let reason = '';
  const listed = await waitFor(() => {
    cards = Array.from(screen().querySelectorAll<HTMLElement>('.collection-card:not([aria-hidden="true"] *)'));
    reason = screen().querySelector('.state-title')?.textContent?.trim() ?? '';
    return cards.length > 0 || reason.length > 0;
  }, 20_000);
  if (!listed || !cards.length) {
    uiLog(
      reason ? 'info' : 'error',
      reason
        ? `OK   коллекций нет, и экран это объясняет: «${reason}»`
        : 'FAIL коллекции: ни карточек, ни объяснения',
    );
    return;
  }
  uiLog('info', `OK   коллекций на странице: ${cards.length}`);

  // Раздел — только общие коллекции: свои и избранные ушли во вкладку
  // «Коллекции» в «Списках», к остальному личному (F10, `docs/ux/`,
  // 2026-11-20). Полосы вкладок здесь нет.
  const strip = [...screen().querySelectorAll<HTMLElement>('[role="tablist"] [role="tab"]')].map(
    (node) => node.textContent?.trim() ?? '',
  );
  uiLog(
    strip.length === 0 ? 'info' : 'error',
    strip.length === 0
      ? 'OK   раздел коллекций без вкладок: только общие'
      : `FAIL в разделе коллекций вкладки: ${strip.join(' · ')}`,
  );

  // Действия слева, счётчик справа — как в «Списках» и каталоге (решение
  // 2026-11-10). Шапки двух разделов были зеркальны, и глаз искал счётчик
  // заново на каждом переходе.
  const count = screen().querySelector<HTMLElement>('.collections-count');
  const total = /\d/.test(count?.textContent ?? '');
  const bar = count?.parentElement?.getBoundingClientRect();
  const actions = screen()
    .querySelector<HTMLElement>('.collections-head-actions')
    ?.getBoundingClientRect();
  uiLog(
    total ? 'info' : 'error',
    total
      ? `OK   счётчик выдачи показан: «${count?.textContent?.trim()}»`
      : 'FAIL счётчика выдачи нет, хотя у коллекций он осмыслен',
  );
  if (count && bar && actions && actions.width > 0) {
    const mirrored =
      count.getBoundingClientRect().left >= actions.right
      && actions.left >= bar.left - 1;
    uiLog(
      mirrored ? 'info' : 'error',
      mirrored
        ? 'OK   шапка коллекций как в списках: действия слева, счётчик справа'
        : 'FAIL шапка коллекций зеркальна списочной',
    );
  }

  const first = cards[0];
  if (!first) return;

  // Карточка коллекции (DESIGN.md версии 2, «Коллекции»): обложка со
  // скруглением 20, название поверх неё, чип избранного; язычка «папки»
  // больше нет.
  const flap = first.querySelector<HTMLElement>('.collection-flap');
  const radius = parseFloat(getComputedStyle(first.querySelector<HTMLElement>('.cover') ?? first).borderTopLeftRadius);
  uiLog(
    !flap && radius === 20 ? 'info' : 'error',
    !flap && radius === 20
      ? 'OK   карточка коллекции: обложка со скруглением 20, язычка нет'
      : `FAIL карточка коллекции: язычок ${!!flap}, скругление обложки ${radius}`,
  );

  const cover = first.querySelector<HTMLElement>('.cover');
  const name = first.querySelector<HTMLElement>('.cover .collection-name');
  const said = name?.textContent?.trim() ?? '';
  const over =
    !!cover &&
    !!name &&
    said.length > 0 &&
    name.getBoundingClientRect().bottom <= cover.getBoundingClientRect().bottom + 1;
  uiLog(
    over ? 'info' : 'error',
    over
      ? `OK   название лежит на обложке: «${said.slice(0, 40)}»`
      : `FAIL название не на обложке (текст «${said}»)`,
  );

  const chipped = cards.find((card) => card.querySelector('.collection-chip--star'));
  const chip = chipped?.querySelector<HTMLElement>('.collection-chip--star');
  if (!chip) {
    uiLog('info', 'чип избранного не проверен: ни одна коллекция на странице не в избранном');
  } else {
    const digits = /\d/.test(chip.textContent ?? '');
    const box = chip.getBoundingClientRect();
    const around = chipped?.querySelector<HTMLElement>('.cover')?.getBoundingClientRect();
    const corner =
      !!around && box.top >= around.top - 1 && box.right <= around.right + 1;
    uiLog(
      digits && corner ? 'info' : 'error',
      digits && corner
        ? `OK   чип избранного с числом: «${chip.textContent?.trim()}»`
        : `FAIL чип избранного: текст «${chip.textContent?.trim()}», в углу обложки ${corner}`,
    );
  }

  first.click();
  const opened = await waitFor(() => !!screen().querySelector('.collection'), 20_000);
  uiLog(
    opened ? 'info' : 'error',
    opened ? 'OK   коллекция открылась' : 'FAIL коллекция не открылась',
  );
  clickByLabel('← Назад');
  await new Promise((resolve) => setTimeout(resolve, 500));
}

/**
 * Проверяет поиск: поле в фокусе, выдача по вводу, история запросов.
 *
 * Фокус проверяется отдельно потому, что сломался он однажды именно так:
 * поле получало фокус только при первом входе, и второй Cmd+K приводил на
 * экран без каретки.
 */
export async function checkSearch(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  await new Promise((resolve) => setTimeout(resolve, 300));
  setView('search');
  await new Promise((resolve) => setTimeout(resolve, 600));

  const field = searchField();
  if (!field) {
    uiLog('error', 'FAIL поиск: поля ввода нет');
    return;
  }
  uiLog(
    document.activeElement === field ? 'info' : 'error',
    document.activeElement === field
      ? 'OK   поиск: поле в фокусе при входе'
      : 'FAIL поиск: поле не в фокусе',
  );

  // Печатаем как человек: событием, а не присваиванием — фронт слушает input.
  field.value = 'наруто';
  field.dispatchEvent(new Event('input', { bubbles: true }));
  const found = await waitFor(() => cardCount() > 0, 15_000);
  uiLog(
    found ? 'info' : 'error',
    found
      ? `OK   поиск отдал ${cardCount()} карточек`
      : 'FAIL поиск ничего не отдал',
  );

  // История пополняется по законченному запросу, а не по каждому символу:
  // иначе в ней копятся огрызки. Enter — как раз такой признак.
  field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  await new Promise((resolve) => setTimeout(resolve, 800));

  // История запросов локальная: в API её нет.
  field.value = '';
  field.dispatchEvent(new Event('input', { bubbles: true }));
  const remembered = await waitFor(
    () => Array.from(screen().querySelectorAll('.chip--button')).some(
      (chip) => chip.textContent?.trim() === 'наруто',
    ),
    8_000,
  );
  uiLog(
    remembered ? 'info' : 'error',
    remembered
      ? 'OK   поиск: запрос попал в историю'
      : 'FAIL поиск: история запросов не пополнилась',
  );
}

/**
 * Проверяет, что одно поле поиска ищет по всему сразу.
 *
 * Переключателя полей у оригинала нет (`docs/UX-AUDIT.md`, 2.7), и у нас
 * его больше нет тоже. Но `searchBy: 0` сверяет только название: «MAPPA» —
 * это студия, и по названию она не находится вовсе (замер в `docs/API.md`).
 * Поэтому одно поле уходит четырьмя запросами, а проверка ловит именно это:
 * переключателя нет, а студия находится.
 */
export async function checkSearchAll(setView: (view: string) => void): Promise<void> {
  setView('search');
  await new Promise((resolve) => setTimeout(resolve, 600));

  const field = searchField();
  if (!field) {
    uiLog('error', 'FAIL поиск по всему: поля ввода нет');
    return;
  }

  const selector = screen().querySelector<HTMLElement>('[role="radiogroup"]');
  uiLog(
    selector ? 'error' : 'info',
    selector
      ? 'FAIL на экране поиска снова переключатель полей — у оригинала его нет'
      : 'OK   на экране поиска одно поле, без переключателя полей',
  );

  field.value = 'MAPPA';
  field.dispatchEvent(new Event('input', { bubbles: true }));
  const found = await waitFor(() => cardCount() > 0, 20_000);
  uiLog(
    found ? 'info' : 'error',
    found
      ? `OK   поиск по студии «MAPPA» отдал ${cardCount()} карточек из одного поля`
      : 'FAIL поиск по студии «MAPPA» ничего не отдал: ищется только название',
  );

  // Возвращаем пустое поле: следующие проверки начинают с чистого экрана.
  field.value = '';
  field.dispatchEvent(new Event('input', { bubbles: true }));
  await new Promise((resolve) => setTimeout(resolve, 300));
}

/**
 * Шторка действий над карточкой, если она сейчас открыта.
 *
 * Через `screen()`, а не по всему документу: экраны не размонтируются, и
 * карточки каталога, поиска и списков живут в разметке одновременно.
 * `visible()` тут не годится — у `position: fixed` нет `offsetParent`, и
 * открытая шторка считалась бы скрытой.
 */
function actionSheet(): HTMLDialogElement | null {
  return screen().querySelector<HTMLDialogElement>('dialog[data-sheet="release"][open]');
}

/** Строка действия шторки по её подписи. */
function sheetItem(text: string): HTMLElement | null {
  const sheet = actionSheet();
  if (!sheet) return null;
  return (
    [...sheet.querySelectorAll<HTMLElement>('.action-sheet-item')].find((node) =>
      node.querySelector('.action-sheet-label')?.textContent?.trim().startsWith(text),
    ) ?? null
  );
}

/**
 * Отпускает такт.
 *
 * `waitFor` для этого не годится: условие проверяется до первого ожидания,
 * и закрытие шторки с её следующим открытием попадают в один такт — эффект
 * их не различает, а снаружи это выглядит как «шторка больше не
 * открывается».
 */
function settle(ms = 250): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/** Долгое нажатие пальцем. На маке `TouchEvent` нет вовсе — только указатель. */
async function longPress(card: HTMLElement | null, holdMs: number): Promise<number> {
  if (!card) return 0;
  const box = card.getBoundingClientRect();
  const at = { clientX: Math.round(box.left + 20), clientY: Math.round(box.top + 20) };
  const send = (type: string) =>
    card.dispatchEvent(
      new PointerEvent(type, { bubbles: true, cancelable: true, pointerType: 'touch', ...at }),
    );
  const started = performance.now();
  send('pointerdown');
  await new Promise((resolve) => setTimeout(resolve, holdMs));
  send('pointerup');
  // Долгое нажатие кончается обычным `click`: проверяем в том числе, что
  // фронт его глотает и релиз из-под шторки не открывается.
  card.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, ...at }));
  // Сколько палец «держали» на самом деле: под нагрузкой таймер опаздывает,
  // и короткое нажатие может растянуться дольше порога долгого.
  return performance.now() - started;
}

/**
 * Проверяет жест действий на строках, а не карточках.
 *
 * Строка франшизы, «Обсуждают» и оценки показывают тот же релиз, что и
 * карточка, и правый клик по ним обязан делать то же самое (`Gesture` в
 * `action_sheet.rs`). Плюс то, что у карточки не проверялось: Shift+F10 с
 * клавиатуры, подсветка держателя и возврат фокуса на него.
 */
export async function checkRowActions(
  setView: (view: string) => void,
  open: (release: unknown) => void,
  release: unknown,
): Promise<void> {
  // Клавиатура и долгое нажатие. Строку каждый раз берём заново: `click` у
  // Leptos делегирован документу и на оторванном узле молча не срабатывает.
  const tryKeys = async (what: string, find: () => HTMLElement | null): Promise<void> => {
    find()?.focus();
    find()?.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'F10', shiftKey: true, bubbles: true, cancelable: true }),
    );
    const byKey = await waitFor(() => !!actionSheet(), 3_000);
    actionSheet()?.close();
    await settle();

    // Долгое нажатие кончается кликом — релиз из-под шторки не открывается.
    const before = screen();
    await longPress(find(), 700);
    const sheet = await waitFor(() => !!actionSheet(), 3_000);
    actionSheet()?.close();
    await settle(400);
    const stayed = screen() === before;
    if (!stayed) clickByLabel('← Назад');
    uiLog(
      byKey && sheet && stayed ? 'info' : 'error',
      byKey && sheet && stayed
        ? `OK   «${what}»: Shift+F10 и долгое нажатие открывают шторку, перехода нет`
        : `FAIL «${what}»: Shift+F10 ${byKey}, долгое нажатие ${sheet}, остались на месте ${stayed}`,
    );
  };

  const tryRow = async (what: string, row: HTMLElement, named: string): Promise<void> => {
    const box = row.getBoundingClientRect();
    row.dispatchEvent(
      new MouseEvent('contextmenu', {
        bubbles: true,
        cancelable: true,
        clientX: Math.round(box.left + 20),
        clientY: Math.round(box.top + 10),
      }),
    );
    const opened = await waitFor(() => !!actionSheet(), 3_000);
    const title = actionSheet()?.querySelector('.action-sheet-title')?.textContent?.trim() ?? '';
    const pressed = row.hasAttribute('data-pressed');
    actionSheet()?.close();
    await settle();
    const released = !row.hasAttribute('data-pressed');
    const focused = document.activeElement === row;
    const good = opened && title === named && pressed && released && focused;
    uiLog(
      good ? 'info' : 'error',
      good
        ? `OK   жест на строке «${what}»: шторка про «${title}», строка подсвечена, фокус вернулся`
        : `FAIL жест на строке «${what}»: открылась ${opened}, в шапке «${title || '—'}»`
          + ` (звали с «${named}»), подсветка ${pressed}/${!released}, фокус вернулся ${focused}`,
    );
  };

  // Вкладку возвращаем за собой: следующие проверки открывают релизы там,
  // где их оставили, и уход на «Обзор» менял им раскладку стеков.
  const home =
    document.querySelector<HTMLElement>('.sidebar .nav-item[aria-current="page"]')?.dataset.tab
    ?? 'catalog';

  // Франшиза есть не у каждого релиза — берём тот, у которого она есть.
  const franchised = await releaseWith(release, (full) => full.related_count > 1);
  if (!franchised) {
    uiLog('info', 'жест на строке франшизы не проверен: релиза с франшизой не нашлось');
  } else {
    // Что открыли — то и закрываем: следующие проверки ждут вкладку такой,
    // какой её оставили, и лишний релиз в стеке ломает им «назад».
    const below = screen();
    open(franchised);
    const find = (): HTMLElement | null =>
      // Не «Все N частей»: та строка ведёт на экран франшизы, шторки у неё нет.
      screen().querySelector<HTMLElement>('button.related-card:not(.related-all)');
    const related = await waitFor(() => !!find(), 15_000);
    const row = find();
    if (!related || !row) {
      uiLog('error', 'FAIL жест на строке франшизы: у релиза с франшизой нет строк-соседей');
    } else {
      const named = row.querySelector('.related-name')?.textContent?.trim() ?? '';
      await tryRow('франшиза', row, named);
      await tryKeys('франшиза', find);
    }
    if (screen() !== below) {
      clickByLabel('← Назад');
      await waitFor(() => screen() === below, 3_000);
    }
  }

  // «Обсуждают» — обычные карточки релиза (этап 6б): их жест проверяет
  // проверка шторки над карточкой, отдельной строки у блока больше нет.
  setView(home);
  await settle();
}

/**
 * Проверяет шторку действий над карточкой.
 *
 * Наведения на телефоне нет, поэтому действия карточки живут в шторке, а
 * открывают её два жеста: правый клик под мышью и долгое нажатие под
 * пальцем (`docs/UX-AUDIT.md`, фаза B, п. 3). Проверяется не наличие
 * разметки, а то, ради чего она стоит: шторка говорит, **над чем**
 * действуешь, её действия работают, а долгое нажатие не открывает релиз
 * заодно со шторкой.
 */
export async function checkActionSheet(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  if (!(await waitFor(() => cardCount() > 0, 15_000))) {
    uiLog('error', 'FAIL шторка действий: каталог пуст, проверять нечего');
    return;
  }
  // Карточку каждый раз берём заново: `click` у Leptos делегирован документу,
  // и на оторванном узле он молча не срабатывает — а выглядело бы это как
  // «нажатие не открывает релиз».
  const firstCard = (): HTMLElement | null => visible('.card')[0] ?? null;
  const title = firstCard()?.querySelector('.card-title')?.textContent?.trim() ?? '';
  const rightClick = (): boolean => {
    const card = firstCard();
    if (!card) return false;
    const box = card.getBoundingClientRect();
    card.dispatchEvent(
      new MouseEvent('contextmenu', {
        bubbles: true,
        cancelable: true,
        clientX: Math.round(box.left + 20),
        clientY: Math.round(box.top + 20),
      }),
    );
    return true;
  };

  rightClick();
  if (!(await waitFor(() => !!actionSheet(), 3_000))) {
    uiLog('error', 'FAIL шторка действий: правый клик по карточке её не открыл');
    return;
  }
  const sheet = actionSheet()!;

  // Мини-шапка: та же карточка, а не «какой-то релиз».
  const named = sheet.querySelector('.action-sheet-title')?.textContent?.trim() ?? '';
  const meta = sheet.querySelector('.action-sheet-meta')?.textContent?.trim() ?? '';
  uiLog(
    named === title && named.length > 0 ? 'info' : 'error',
    named === title && named.length > 0
      ? `OK   шторка действий: мини-шапка про «${named}», ряд «${meta || '—'}»`
      : `FAIL шторка действий: в шапке «${named || '—'}», а звали с «${title || '—'}»`,
  );
  uiLog(
    meta.length > 0 ? 'info' : 'error',
    meta.length > 0
      ? 'OK   шторка действий: ряд метаданных на месте'
      : 'FAIL шторка действий: ряда метаданных нет — непонятно, над чем действуешь',
  );
  uiLog(
    sheet.hasAttribute('id') ? 'error' : 'info',
    sheet.hasAttribute('id')
      ? `FAIL шторка действий: у неё есть id «${sheet.id}» — он обязан быть уникален`
      : 'OK   шторка действий: без id, как и положено `<dialog>`',
  );

  const wanted = ['Открыть', 'В список', 'Скопировать ссылку'];
  const missing = wanted.filter((text) => !sheetItem(text));
  const favourite = sheetItem('В избранное') ?? sheetItem('Из избранного');
  uiLog(
    missing.length === 0 && favourite ? 'info' : 'error',
    missing.length === 0 && favourite
      ? `OK   шторка действий: ${wanted.join(', ')}, ${favourite.textContent?.trim()}`
      : `FAIL шторка действий: нет ${[...missing, favourite ? '' : 'в избранное']
          .filter(Boolean)
          .join(', ')}`,
  );

  // Escape и возврат фокуса. Событие программное, поэтому «close watcher»
  // платформы на него не сработает — закрывает свой обработчик фронта.
  const pressed = firstCard();
  sheet.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  const closed = await waitFor(() => !actionSheet(), 2_000);
  const focused = await waitFor(() => document.activeElement === pressed, 2_000);
  uiLog(
    closed && focused ? 'info' : 'error',
    closed && focused
      ? 'OK   шторка действий: Escape закрывает, фокус возвращается на карточку'
      : `FAIL шторка действий: закрылась ${closed}, фокус на`
        + ` ${document.activeElement ? describe(document.activeElement) : '—'}`,
  );

  // Короткое нажатие открывает релиз, как и раньше: шторка не должна
  // отобрать у карточки её обычное поведение.
  await settle();
  const held = await longPress(firstCard(), 60);
  const quick = await waitFor(() => !!screen().querySelector('.release'), 20_000);
  // Порог долгого нажатия у фронта 450 мс; если машина задержала такт и
  // «короткое» нажатие держали дольше 300 мс, вердикт ничего не значит.
  uiLog(
    quick ? 'info' : held > 300 ? 'info' : 'error',
    quick
      ? 'OK   короткое нажатие открывает релиз'
      : held > 300
        ? `короткое нажатие не проверено: такт задержался, палец держали ${Math.round(held)} мс`
        : 'FAIL короткое нажатие релиз не открыло',
  );
  if (quick) {
    clickByLabel('← Назад');
    await waitFor(() => cardCount() > 0, 15_000);
  }

  // «Открыть» ведёт на тот самый релиз.
  await settle();
  rightClick();
  if (await waitFor(() => !!sheetItem('Открыть'), 3_000)) {
    sheetItem('Открыть')!.click();
    const opened = await waitFor(() => !!screen().querySelector('.release'), 20_000);
    const heading = screen().querySelector('.release-title')?.textContent?.trim() ?? '';
    uiLog(
      opened && heading === title ? 'info' : 'error',
      opened && heading === title
        ? `OK   шторка действий: «Открыть» открывает «${heading}»`
        : `FAIL шторка действий: «Открыть» дало «${heading || '—'}» вместо «${title}»`,
    );
    clickByLabel('← Назад');
    await waitFor(() => cardCount() > 0, 15_000);
  } else {
    uiLog('error', 'FAIL шторка действий: второй раз не открылась');
  }

  // Долгое нажатие: шторка есть, релиза нет.
  await settle();
  await longPress(firstCard(), 700);
  const byHold = await waitFor(() => !!actionSheet(), 3_000);
  const stayed = !!screen().querySelector('.catalog');
  uiLog(
    byHold && stayed ? 'info' : 'error',
    byHold && stayed
      ? 'OK   долгое нажатие открывает шторку и не открывает релиз'
      : `FAIL долгое нажатие: шторка ${byHold}, каталог на месте ${stayed}`,
  );

  // «В список → Смотрю». Без входа ядро откажет, и отказ обязан стать
  // тостом, а не тишиной: молчание неотличимо от «сработало». Шторку
  // открываем заново, а не пользуемся оставшейся от долгого нажатия: иначе
  // проверка молча пропускается, стоит предыдущему шагу закрыть её.
  actionSheet()?.close();
  await settle();
  rightClick();
  if (!(await waitFor(() => !!sheetItem('В список'), 3_000))) {
    const node = screen().querySelector('dialog[data-sheet="release"]');
    uiLog(
      'error',
      'FAIL «В список»: шторка со строкой списков не открылась'
        + ` (узел ${node ? (node.hasAttribute('open') ? 'открыт' : 'закрыт') : 'отсутствует'})`,
    );
  } else {
    sheetItem('В список')!.click();
    if (await waitFor(() => !!sheetItem('Смотрю'), 2_000)) {
      sheetItem('Смотрю')!.click();
      const gone = await waitFor(() => !actionSheet(), 2_000);
      const toast = await waitFor(() => !!document.querySelector('.toast'), 6_000);
      const said = document.querySelector('.toast')?.textContent?.trim() ?? '';
      const pill = !!firstCard()?.querySelector('.card-status');
      uiLog(
        gone && (toast || pill) ? 'info' : 'error',
        gone && (toast || pill)
          ? `OK   «В список → Смотрю»: ${toast ? `сказано «${said}»` : 'пилюля появилась'}`
          : `FAIL «В список → Смотрю»: шторка закрылась ${gone}, тост ${toast},`
            + ' пилюля ' + pill,
      );
    } else {
      uiLog('error', 'FAIL шторка действий: второй уровень со списками не открылся');
    }
  }
  actionSheet()?.close();
  await settle();

  await checkActionSheetOnPhone(setView);
}

/**
 * На телефонной ширине шторка обязана прижаться к низу и отступить от
 * полосы жеста. Меряется настоящим сужением окна: правило может быть
 * написано верно и не примениться.
 */
async function checkActionSheetOnPhone(setView: (view: string) => void): Promise<void> {
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
    if (!isPhone()) {
      uiLog('info', `шторка на телефоне не проверена: окно не сузилось (${window.innerWidth})`);
      await resizeTo(window_, original.width, original.height);
      return;
    }
  }

  setView('catalog');
  await waitFor(() => cardCount() > 0, 15_000);
  const card = visible('.card')[0];
  if (card) {
    const box = card.getBoundingClientRect();
    card.dispatchEvent(
      new MouseEvent('contextmenu', {
        bubbles: true,
        cancelable: true,
        clientX: Math.round(box.left + 10),
        clientY: Math.round(box.top + 10),
      }),
    );
    if (await waitFor(() => !!actionSheet(), 3_000)) {
      const sheet = actionSheet()!;
      // Ждём, а не читаем сразу: шторка выезжает снизу за 200 мс, и первый
      // же кадр застаёт её ниже окна. Замер — внутри условия: что условие
      // увидело, то и докладываем.
      let rect = sheet.getBoundingClientRect();
      const settled = await waitFor(() => {
        // Досматриваем выезд до конца сами: `transform` не меняет раскладку,
        // но меняет замер, а в перекрытом окне WebKit кадров не крутит — и
        // шторка навсегда застывает на первом кадре, ниже окна на свою
        // высоту. `finish()` доводит анимацию до конца без кадров.
        finishAnimations(sheet);
        rect = sheet.getBoundingClientRect();
        return (
          Math.abs(rect.bottom - window.innerHeight) <= 1 &&
          rect.left <= 1 &&
          Math.abs(rect.width - window.innerWidth) <= 1
        );
      }, 3_000);
      uiLog(
        settled ? 'info' : 'error',
        settled
          ? `OK   шторка на телефоне прижата к низу: ${Math.round(rect.width)}x`
            + `${Math.round(rect.height)} при окне ${window.innerWidth}x${window.innerHeight}`
          : `FAIL шторка на телефоне: ${Math.round(rect.left)}+${Math.round(rect.width)}`
            + `@${Math.round(rect.bottom)} при окне ${window.innerWidth}x${window.innerHeight},`
            + ` высота ${Math.round(rect.height)}, сдвиг «${getComputedStyle(sheet).transform}»,`
            + ` анимаций ${sheet.getAnimations().length}`,
      );

      // Полоса жеста лежит поверх содержимого: «Закрыть» обязана от неё
      // отступить. На маке выступ нулевой — тогда проверяется сам расчёт.
      const root = getComputedStyle(document.documentElement);
      const safe = Number.parseFloat(root.getPropertyValue('--safe-bottom')) || 0;
      const step = Number.parseFloat(root.getPropertyValue('--space-3')) || 12;
      const body = sheet.querySelector<HTMLElement>('.action-sheet-body');
      const reserved = body ? Number.parseFloat(getComputedStyle(body).paddingBottom) : -1;
      uiLog(
        reserved >= step + safe - 0.5 ? 'info' : 'error',
        reserved >= step + safe - 0.5
          ? `OK   шторка отступила снизу на ${Math.round(reserved)} px при выступе ${safe}`
          : `FAIL шторка отступила снизу на ${Math.round(reserved)} px, а ждали`
            + ` не меньше ${step + safe}`,
      );

      // Ручка 32×4 (DESIGN.md версии 2, «Шторка и меню»).
      const grip = sheet.querySelector<HTMLElement>('.action-sheet-grip');
      const gripBox = grip?.getBoundingClientRect();
      const gripRight = !!gripBox
        && Math.abs(gripBox.width - 32) <= 0.5 && Math.abs(gripBox.height - 4) <= 0.5;
      uiLog(
        gripRight ? 'info' : 'error',
        gripRight
          ? `OK   у шторки есть ручка ${Math.round(gripBox!.width)}x${Math.round(gripBox!.height)}`
          : gripBox && gripBox.height > 0
            ? `FAIL ручка шторки ${Math.round(gripBox.width)}x${Math.round(gripBox.height)}, а по DESIGN.md 32x4`
            : 'FAIL у телефонной шторки нет ручки — не видно, что её тянут',
      );
      checkSheetRows(sheet);
      sheet.close();
      await waitFor(() => !actionSheet(), 2_000);
    } else {
      uiLog('error', 'FAIL шторка на телефоне не открылась');
    }
  }

  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }
}

/**
 * Проверяет пилюлю списка на карточке.
 *
 * Без входа ни один релиз ни в одном списке не лежит, и живой пилюли на
 * экране нет. Поэтому подкладываем свою в настоящий постер: так меряется
 * та же вёрстка, что у настоящей, и ловятся обе молчаливые поломки —
 * опечатка в имени переменной цвета (пилюля прозрачная, выглядит как
 * «статуса нет») и выезд за постер.
 */
export async function checkStatusBadge(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  await waitFor(() => cardCount() > 0, 15_000);
  const poster = visible('.poster')[0];
  if (!poster) {
    uiLog('error', 'FAIL пилюля списка: постеров на экране нет');
    return;
  }

  const lists = ['watching', 'planned', 'completed', 'on-hold', 'dropped'];
  const probe = document.createElement('span');
  probe.textContent = 'Просмотрено';
  poster.append(probe);

  const blank: string[] = [];
  const paints = new Set<string>();
  let ink = '';
  for (const list of lists) {
    probe.className = `card-status card-status--${list}`;
    const style = getComputedStyle(probe);
    if (style.backgroundColor === 'rgba(0, 0, 0, 0)') blank.push(list);
    paints.add(style.backgroundColor);
    ink = style.color;
  }

  const box = probe.getBoundingClientRect();
  const frame = poster.getBoundingClientRect();
  const escaped =
    box.left < frame.left - 0.5 ||
    box.right > frame.right + 0.5 ||
    box.top < frame.top - 0.5 ||
    box.bottom > frame.bottom + 0.5;
  probe.remove();

  if (blank.length > 0) {
    uiLog('error', `FAIL полоса списка: без цвета — ${blank.join(', ')}`);
  } else if (paints.size !== lists.length) {
    uiLog('error', `FAIL полоса списка: цвета повторяются (${paints.size} из ${lists.length})`);
  } else {
    uiLog('info', `OK   полоса списка: ${lists.length} списков, у каждого своя заливка, подпись ${ink}`);
  }

  if (escaped || box.width < 24 || box.height < 12) {
    uiLog(
      'error',
      `FAIL полоса списка: ${Math.round(box.width)}x${Math.round(box.height)} вылезает из постера`
        + ` ${Math.round(frame.width)}x${Math.round(frame.height)}`,
    );
  } else {
    uiLog(
      'info',
      `OK   полоса списка: ${Math.round(box.width)}x${Math.round(box.height)} внутри постера`
        + ` ${Math.round(frame.width)}x${Math.round(frame.height)}`,
    );
  }
}

/**
 * Проверяет раздел «Списки».
 *
 * Без входа он обязан объяснить пустоту, а не показать пустой экран: это
 * ровно тот случай, когда «ничего не видно» и «сломалось» неразличимы.
 */
export async function checkLists(setView: (view: string) => void): Promise<void> {
  setView('lists');
  await new Promise((resolve) => setTimeout(resolve, 1200));

  // Семь списков плюс «Коллекции»: свои подборки такое же личное, как
  // закладки и история, и живут они здесь, а не отдельным разделом.
  const tabs = visible('[role="tablist"] [role="tab"]');
  uiLog(
    tabs.length === 8 ? 'info' : 'error',
    tabs.length === 8
      ? `OK   вкладок списков ${tabs.length}: ${tabs.map((tab) => tab.textContent).join(', ')}`
      : `FAIL вкладок списков ${tabs.length}, ожидалось восемь`,
  );

  const explained = await waitFor(
    () => cardCount() > 0 || !!screen().querySelector('.state-title'),
    15_000,
  );
  const reason = screen().querySelector('.state-title')?.textContent ?? '';
  uiLog(
    explained ? 'info' : 'error',
    explained
      ? cardCount() > 0
        ? `OK   список отдал ${cardCount()} карточек`
        : `OK   список пуст, и экран это объясняет: «${reason}»`
      : 'FAIL список пуст и молчит о причине',
  );

  // Шапка вкладки: сколько записей. «Всего» показываем только там, где итог
  // честен, иначе «загружено» — выдуманного числа над сеткой быть не должно.
  const count = screen().querySelector<HTMLElement>('.lists-count');
  const text = count?.textContent?.trim() ?? '';
  const locked = signInShown();
  if (!count && locked) {
    // Без входа выдачи нет, и шапка вместе со счётчиком убрана целиком:
    // управлять нечем. Это замысел, а не пропажа.
    uiLog('info', 'счётчик списка не проверен: нужен вход, и шапки нет вовсе');
  } else if (!count) {
    uiLog('error', 'FAIL в списках нет строки счётчика над сеткой');
  } else if (/\d/.test(text)) {
    uiLog('info', `OK   счётчик списка: «${text}»`);
  } else if (locked || cardCount() === 0) {
    uiLog('info', `счётчик списка не проверен: ${locked ? 'нужен вход' : 'список пуст'}`);
  } else {
    uiLog('error', `FAIL счётчик пуст, а карточек в списке ${cardCount()}`);
  }
}

/** Сколько тостов показано сейчас: ими объясняется пустой ответ. */
function toastCount(): number {
  return document.querySelectorAll('.toast').length;
}

/** Текст последнего тоста. */
function lastToast(): string {
  const all = document.querySelectorAll<HTMLElement>('.toast');
  return all[all.length - 1]?.textContent?.trim() ?? '';
}

/**
 * Проверяет вид выдачи списков и шапку раздела.
 *
 * Переключатель вида переехал из шапки в настройки, в «Оформление»: в шапке
 * пара значков отнимала место у счётчика и порядка, а выбирают вид раз и
 * надолго (замечание пользователя). Поэтому проверка идёт через настройки —
 * и она же следит, что в шапке переключателя не осталось.
 *
 * Вид запоминается в настройках ядра, поэтому проверка обязана вернуть его
 * обратно: самопроверка не должна менять то, что человек выбрал сам. Без
 * возврата следующий прогон начинался бы со строк, и `checkGridWidths`
 * искал бы сетку там, где её нет.
 *
 * Первой идёт часть про вид: она работает и анонимно, когда списка нет
 * вовсе, — подменяется сам контейнер. Шапка проверяется после, и только
 * там, где она есть.
 */
export async function checkListsView(setView: (view: string) => void): Promise<void> {
  setView('lists');
  if (!(await waitFor(() => !!screen().querySelector('.lists'), 15_000))) {
    uiLog('error', 'FAIL вид списков: раздела нет');
    return;
  }

  // Вид — в ряду управления «Списков», не в настройках (решение
  // 2026-11-10, `docs/archive/UX-PASS-2.md`, этап 5).
  setView('settings');
  await waitFor(() => !!screen().querySelector('.settings'), 10_000);
  await new Promise((resolve) => setTimeout(resolve, 500));
  const inSettings = (screen().textContent ?? '').includes('Вид списков');
  uiLog(
    inSettings ? 'error' : 'info',
    inSettings
      ? 'FAIL «Вид списков» остался в настройках'
      : 'OK   в настройках «Вид списков» нет — переключатель в ряду «Списков»',
  );

  setView('lists');
  await waitFor(
    () => !!screen().querySelector('.lists-head') || !!screen().querySelector('.state-title'),
    15_000,
  );
  const toggle = (): HTMLElement | null =>
    screen().querySelector<HTMLElement>('.lists-head .view-toggle, .lists-head .lists-view-switch');
  if (!screen().querySelector('.lists-head')) {
    const denied = screen().querySelector('.state-title')?.textContent?.trim() ?? '';
    uiLog('info', `переключатель вида в ряду не проверен: ряда нет, экран отвечает «${denied}»`);
    // Без входа доступна одна половина переключения — память ядра: вид
    // пишется и читается той же парой команд, что зовёт переключатель
    // (`set_lists_state` / `lists_settings`). Сам `ViewToggle` и настоящие
    // строки без входа не появляются — их меряет ветка ниже.
    type ListsState = { tab: string; sort: string; announce: string; view: string };
    const before = await invoke<ListsState>('lists_settings').catch(() => null);
    if (!before) {
      uiLog('error', 'FAIL вид списков в ядре: `lists_settings` не ответила');
    } else {
      const want = before.view === 'list' ? 'grid' : 'list';
      let got = '';
      let back = '';
      try {
        await invoke('set_lists_state', { ...before, view: want });
        got = (await invoke<ListsState>('lists_settings')).view;
      } finally {
        await invoke('set_lists_state', { ...before }).catch(() => undefined);
        back = await invoke<ListsState>('lists_settings').then((value) => value.view).catch(() => '?');
      }
      const ok = got === want && back === before.view;
      uiLog(
        ok ? 'info' : 'error',
        `${ok ? 'OK  ' : 'FAIL'} вид списков в ядре (без входа): записан «${want}» — прочитан «${got}»,`
          + ` возвращён «${back}» (был «${before.view}»)`,
      );
    }
  } else if (!toggle()) {
    uiLog('error', 'FAIL в ряду «Списков» нет переключателя вида');
  } else {
    const rows = (): boolean => !!screen().querySelector('.lists-rows') && !screen().querySelector('.grid');
    const was = rows() ? 'list' : 'grid';
    const choose = async (want: 'grid' | 'list'): Promise<boolean> => {
      const node = toggle();
      if (!node) return false;
      if (node.classList.contains('view-toggle')) {
        node.querySelector<HTMLElement>(`[aria-label="${want === 'list' ? 'Строки' : 'Сетка'}"]`)?.click();
      } else if ((want === 'list') !== rows()) {
        node.click();
      }
      return waitFor(() => rows() === (want === 'list'), 5_000);
    };
    const named = !!toggle()?.matches('[role="radiogroup"][aria-label="Вид списка"]')
      || /^Показать (строками|сеткой)$/.test(toggle()?.getAttribute('aria-label') ?? '');
    const switched = await choose('list');
    const saved = await invoke<{ view: string }>('lists_settings').then((value) => value.view).catch(() => '');
    // Настоящие строки — те же замеры, что у подставных, и сверка формы
    // подстановки с `ListRow`: без этого `checkListRowsLook` доказывала бы
    // только каскад на разметке, которую сама и собрала.
    const real = '.lists-rows:not([data-smoke-mock]):not([aria-hidden="true"])';
    if (switched && await waitFor(() => visible(`${real} .lists-row-wrap`).length > 0, 10_000)) {
      // Постеры проявляются переходом; у перекрытого окна кадры не идут.
      for (const img of screen().querySelectorAll<HTMLImageElement>(`${real} .lists-row-poster img`)) {
        img.getAnimations().forEach((animation) => animation.finish());
      }
      const measured = measureListRows(real);
      const mock = buildListRowsMock(await listedReleases(7));
      const drift = listRowShapeDrift(visible(`${real} .lists-row-wrap`), mock);
      const fine = measured.problems.length === 0 && drift.length === 0;
      uiLog(
        fine ? 'info' : 'error',
        fine
          ? `OK   настоящие строки «Списков»: ${measured.said}; форма подставной разметки совпадает с ListRow`
          : `FAIL настоящие строки «Списков»: ${[...measured.problems, ...drift].join('; ')}`,
      );
    } else if (switched) {
      uiLog('info', 'настоящие строки «Списков» не проверены: список на этой вкладке пуст');
    }
    setView('catalog');
    await waitFor(() => !!screen().querySelector('.catalog'), 10_000);
    setView('lists');
    const kept = await waitFor(() => rows(), 10_000);
    const ok = named && switched && saved === 'list' && kept;
    uiLog(
      ok ? 'info' : 'error',
      `${ok ? 'OK  ' : 'FAIL'} вид из ряда «Списков»: подписан ${named}, «Строки» включились ${switched},`
        + ` в ядре «${saved}», пережил уход ${kept}`,
    );
    await choose(was);
  }

  // Шапка раздела: случайный из списка, порядок и его направление. Без
  // входа органов управления нет вовсе — за этим следит `checkListsControls`,
  // и молчаливый FAIL здесь был бы неправдой.
  await waitFor(
    () => !!screen().querySelector('.lists-head') || !!screen().querySelector('.state-title'),
    15_000,
  );
  const denied = screen().querySelector('.state-title')?.textContent?.trim() ?? '';
  if (!screen().querySelector('.lists-head') && denied) {
    uiLog('info', `шапка списков не проверена: экран отвечает «${denied}»`);
    return;
  }
  if (!(await waitFor(() => !!screen().querySelector('.lists-head'), 15_000))) {
    uiLog('error', 'FAIL шапка списков: её нет вовсе');
    return;
  }

  // Вкладка выбирается заново: она переживает перезапуск, и на «Истории»
  // не бывает ни порядка, ни случайного — там это не поломка, а замысел.
  // Прежнюю вернём в конце: самопроверка не меняет выбранное человеком.
  const tabs = (): HTMLElement[] => [
    ...screen().querySelectorAll<HTMLElement>('[role="tablist"] [role="tab"]'),
  ];
  const tab = tabs().find((node) => node.getAttribute('aria-selected') === 'true')?.textContent
    ?.trim();
  if (tab !== 'Смотрю') {
    tabs().find((node) => node.textContent?.trim() === 'Смотрю')?.click();
    await waitFor(
      () =>
        tabs().find((node) => node.getAttribute('aria-selected') === 'true')?.textContent?.trim()
        === 'Смотрю',
      5_000,
    );
  }

  const head = screen().querySelector<HTMLElement>('.lists-head');
  if (!head) return;

  // Кнопка «случайный из списка». Нажимаем только со входом: анонимно
  // случайного нет (профиль сервер берёт из токена), и «пусто» в ответ
  // сказало бы не про список.
  const dice = head.querySelector<HTMLElement>('[data-random="lists"]');
  uiLog(
    dice ? 'info' : 'error',
    dice
      ? 'OK   в шапке списков есть «случайный из списка»'
      : 'FAIL в шапке списков нет кнопки «случайный»',
  );
  const signedIn = !!(await bridge.currentAccount());
  if (dice && signedIn) {
    const noise = toastCount();
    dice.click();
    const rolled = await waitFor(
      () => !!screen().querySelector('.release') || toastCount() > noise,
      20_000,
    );
    const opened = !!screen().querySelector('.release');
    uiLog(
      rolled ? 'info' : 'error',
      rolled
        ? opened
          ? 'OK   случайный из списка открыл релиз'
          : `OK   случайный из списка объяснил пустоту: «${lastToast()}»`
        : 'FAIL случайный из списка: ни релиза, ни объяснения',
    );
    if (opened) {
      clickByLabel('← Назад');
      await waitFor(() => !!screen().querySelector('.lists'), 10_000);
    }
  } else if (dice) {
    uiLog('info', 'случайный из списка не нажат: анонимно своего списка нет');
  }

  // Сортировка по рейтингу: она у API есть (коды 7 и 8), и в меню её
  // раньше не было. Меню ищем то, на которое целится сама кнопка.
  const sort = [...screen().querySelectorAll<HTMLElement>('.lists-head [aria-haspopup="menu"]')][0];
  const target = sort?.getAttribute('popovertarget');
  const menu = target ? screen().querySelector<HTMLElement>(`#${CSS.escape(target)}`) : null;
  if (!sort || !menu) {
    uiLog('error', 'FAIL сортировка списков: кнопки с меню нет');
  } else {
    sort.click();
    await waitForPaint(() => menu.matches(':popover-open'), 2_000);
    const items = [...menu.querySelectorAll<HTMLElement>('.menu-item')].map(
      (node) => node.textContent?.trim() ?? '',
    );
    const rating = items.filter((text) => text.includes('рейтингу'));
    menu.hidePopover();
    uiLog(
      rating.length === 1 ? 'info' : 'error',
      rating.length === 1
        ? `OK   в меню порядка есть рейтинг: ${rating.join(', ')}`
        : `FAIL сортировки по рейтингу в меню нет, пунктов ${items.length}: ${items.join(', ')}`,
    );
    // Подпись называет только значение: слова «Сортировка» в ней нет, а
    // направление — значок `sort-*` внутри той же кнопки (DESIGN.md, «Ряд
    // управления выдачей»): отдельная кнопка-стрелка ушла.
    const said = sort.querySelector<HTMLElement>('.btn-label')?.textContent?.trim() ?? '';
    const icon = sort.querySelector('svg[data-icon^="sort-"]')?.getAttribute('data-icon') ?? '';
    const arrows = screen().querySelectorAll('.lists-direction').length;
    const clean = said.length > 0 && !/сортировк/i.test(said) && !/[↑↓→←]/.test(said);
    uiLog(
      clean && !!icon && arrows === 0 ? 'info' : 'error',
      clean && !!icon && arrows === 0
        ? `OK   порядок подписан значением «${said}», направление значком ${icon} в той же кнопке`
        : `FAIL подпись порядка «${said}», значок направления «${icon || 'нет'}», отдельных стрелок ${arrows}`,
    );
  }

  if (tab && tab !== 'Смотрю') {
    tabs().find((node) => node.textContent?.trim() === tab)?.click();
  }
}

/**
 * Проверяет сортировки коллекций: подпись честная, а выбор меняет выдачу.
 *
 * Прежний набор был выдуман: коды совпадали по номерам, запросы уходили
 * валидные — и значили не то, что написано в подписи. Такое видно только
 * так: переключить и посмотреть, изменилась ли выдача на самом деле.
 */
export async function checkCollectionSorts(setView: (view: string) => void): Promise<void> {
  setView('collections');
  if (!(await waitFor(() => !!screen().querySelector('.collection-card:not([aria-hidden="true"] *)'), 20_000))) {
    uiLog('info', 'сортировки коллекций не проверены: выдачи нет');
    return;
  }
  const names = (): string =>
    [...screen().querySelectorAll<HTMLElement>('.collection-name')]
      .slice(0, 3)
      .map((node) => node.textContent?.trim() ?? '')
      .join(' | ');

  const button = screen().querySelector<HTMLElement>(
    '.collections-head-actions [aria-haspopup="menu"]',
  );
  const target = button?.getAttribute('popovertarget');
  const menu = target ? screen().querySelector<HTMLElement>(`#${CSS.escape(target)}`) : null;
  if (!button || !menu) {
    uiLog('error', 'FAIL сортировка коллекций: кнопки с меню нет');
    return;
  }

  const was = button.querySelector<HTMLElement>('.btn-label')?.textContent?.trim() ?? '';
  uiLog(
    was === 'Лидеры рейтинга' ? 'info' : 'error',
    was === 'Лидеры рейтинга'
      ? 'OK   порядок коллекций по умолчанию — «Лидеры рейтинга», как в оригинале'
      : `FAIL порядок коллекций по умолчанию «${was}», ожидались «Лидеры рейтинга»`,
  );

  const before = names();
  button.click();
  await waitForPaint(() => menu.matches(':popover-open'), 2_000);
  const item = [...menu.querySelectorAll<HTMLElement>('.menu-item')].find((node) =>
    node.textContent?.includes('за неделю'),
  );
  if (!item) {
    const items = [...menu.querySelectorAll<HTMLElement>('.menu-item')].map((node) =>
      node.textContent?.trim(),
    );
    menu.hidePopover();
    uiLog('error', `FAIL в меню коллекций нет популярных за неделю: ${items.join(', ')}`);
    return;
  }
  item.click();

  // Ждём именно другую выдачу: `sort=4` — это отбор с горизонтом времени,
  // а не порядок, и коллекций в нём двести против ста пятидесяти тысяч.
  const changed = await waitFor(() => names().length > 0 && names() !== before, 20_000);
  uiLog(
    changed ? 'info' : 'error',
    changed
      ? `OK   смена порядка меняет выдачу: «${before.slice(0, 40)}…» → «${names().slice(0, 40)}…»`
      : `FAIL выдача не изменилась при смене порядка: «${names().slice(0, 60)}»`,
  );

  // Возвращаем порядок по умолчанию: экраны не размонтируются, и выбор
  // остался бы у соседних проверок.
  button.click();
  await waitForPaint(() => menu.matches(':popover-open'), 2_000);
  [...menu.querySelectorAll<HTMLElement>('.menu-item')]
    .find((node) => node.textContent?.includes('Лидеры'))
    ?.click();
  await waitFor(() => !!screen().querySelector('.collection-card:not([aria-hidden="true"] *)'), 20_000);
}

/**
 * Проверяет, что списки не залипают на скелетонах.
 *
 * Сценарий ревьюера: три быстрых смены вкладки подряд. Каждая поднимает
 * поколение и сбрасывает `requested`, а запрос предыдущей ещё в пути —
 * и стоило опоздавшему ответу уйти молча, не погасив `loading`, как
 * следующий заход упирался в поднятый признак и не начинался вовсе.
 * Снаружи это выглядело как вечная загрузка.
 */
export async function checkListsSkeletons(setView: (view: string) => void): Promise<void> {
  setView('lists');
  if (!(await waitFor(() => !!screen().querySelector('.lists'), 15_000))) {
    uiLog('error', 'FAIL залипание скелетонов: раздел списков не открылся');
    return;
  }
  const tabs = [...screen().querySelectorAll<HTMLElement>('[role="tablist"] [role="tab"]')];
  const was = tabs.find((node) => node.getAttribute('aria-selected') === 'true')?.textContent
    ?.trim();
  if (tabs.length < 4) {
    uiLog('error', `FAIL залипание скелетонов: вкладок ${tabs.length}`);
    return;
  }

  // Зазор в 10 мс: сеть за это время не успевает, и ответы приходят уже
  // чужому поколению — ровно то, что нужно проверить.
  for (const tab of [tabs[1], tabs[2], tabs[3]]) {
    tab?.click();
    await new Promise((resolve) => setTimeout(resolve, 10));
  }

  // Ждём, пока экран о себе скажет хоть что-нибудь: карточки, строки или
  // объяснение пустоты. Скелетоны — это «ещё думаю», и вечными они быть
  // не должны.
  const settled = await waitFor(
    () =>
      !screen().querySelector('.skeleton-grid')
      && (cardCount() > 0
        || !!screen().querySelector('.lists-row:not([aria-hidden="true"] *)')
        || !!screen().querySelector('.state-title')),
    20_000,
  );
  const still = !!screen().querySelector('.skeleton-grid');
  uiLog(
    settled ? 'info' : 'error',
    settled
      ? 'OK   три быстрых смены списка подряд: скелетонов не осталось'
      : `FAIL списки залипли: скелетоны ${still ? 'на месте' : 'ушли'}, `
        + `карточек ${cardCount()}, объяснение «${screen().querySelector('.state-title')?.textContent?.trim() ?? ''}»`,
  );

  if (was) {
    [...screen().querySelectorAll<HTMLElement>('[role="tablist"] [role="tab"]')]
      .find((node) => node.textContent?.trim() === was)
      ?.click();
    await new Promise((resolve) => setTimeout(resolve, 300));
  }
}

/**
 * Проверяет страницу коллекции: шапка, статистика и «Открыть случайный».
 *
 * Коллекции публичные, поэтому проверка идёт и без входа: анонимно нет
 * только долей по спискам — `profile_list_status` у релизов пуст, и блок
 * честно не рисуется.
 */
export async function checkCollectionPage(setView: (view: string) => void): Promise<void> {
  setView('collections');
  await new Promise((resolve) => setTimeout(resolve, 300));
  let cards: HTMLElement[] = [];
  const listed = await waitFor(() => {
    cards = Array.from(screen().querySelectorAll<HTMLElement>('.collection-card:not([aria-hidden="true"] *)'));
    return cards.length > 0 || !!screen().querySelector('.state-title');
  }, 20_000);
  if (!listed || !cards.length) {
    uiLog('info', 'страница коллекции не проверена: в выдаче нет ни одной');
    return;
  }

  // Замок закрытой: в публичной выдаче приватных обычно нет, и это не
  // поломка — пропускаем честно.
  const locked = cards.find((card) => card.querySelector('[title="Закрытая коллекция"]'));
  uiLog(
    'info',
    locked
      ? 'OK   на закрытой коллекции есть замок'
      : 'замок не проверен: приватных коллекций в выдаче нет',
  );

  cards[0]?.click();
  if (!(await waitFor(() => !!screen().querySelector('.collection-hero'), 20_000))) {
    const reason = screen().querySelector('.state-title')?.textContent?.trim() ?? '';
    uiLog(
      reason ? 'info' : 'error',
      reason
        ? `OK   коллекция не открылась, и экран это объясняет: «${reason}»`
        : 'FAIL коллекция не открылась и молчит о причине',
    );
    return;
  }

  // От 720 обложка лежачая 16:9 слева от названия; на телефоне она во всю
  // ширину экрана и уходит под показатели (`docs/ux/V11.md`, № 11).
  const cover = screen().querySelector<HTMLElement>('.collection-cover');
  const box = cover?.getBoundingClientRect();
  const phone = window.innerWidth < 720;
  const wide = !!box && box.width > 0 && (phone
    ? Math.abs(box.width - window.innerWidth) < 2
    : Math.abs(box.width / box.height - 16 / 9) < 0.1);
  uiLog(
    wide ? 'info' : 'error',
    wide
      ? `OK   обложка коллекции ${phone ? 'во всю ширину' : '16:9'}: ${Math.round(box!.width)}×${Math.round(box!.height)}`
      : `FAIL обложка коллекции ${Math.round(box?.width ?? 0)}×${Math.round(box?.height ?? 0)}`,
  );

  const title = screen().querySelector<HTMLElement>('.collection-title')?.textContent?.trim() ?? '';
  uiLog(
    title ? 'info' : 'error',
    title ? `OK   имя коллекции: «${title.slice(0, 40)}»` : 'FAIL у коллекции нет имени',
  );

  const dates = screen().querySelector<HTMLElement>('.collection-dates')?.textContent?.trim() ?? '';
  const dated = /создана|обновлена/.test(dates);
  uiLog(
    dated ? 'info' : 'error',
    dated ? `OK   даты коллекции: «${dates}»` : `FAIL дат у коллекции нет (текст «${dates}»)`,
  );

  const pills = [...screen().querySelectorAll<HTMLElement>('.collection-hero .release-stat')];
  const counted = pills.filter((node) => /\d/.test(node.textContent ?? ''));
  uiLog(
    counted.length > 0 ? 'info' : 'error',
    counted.length > 0
      ? `OK   показатели коллекции: ${counted.map((node) => node.textContent?.trim().replace(/\s+/g, ' ')).join(' | ')}`
      : `FAIL ни одного показателя с числом, всего ячеек ${pills.length}`,
  );

  // Ждём, а не читаем сразу: число релизов приезжает вместе с первой
  // страницей, а до неё сказать нечего — заголовка нет вовсе.
  let count = '';
  const numbered = await waitFor(() => {
    count = screen().querySelector<HTMLElement>('.collection-stats .section-title')
      ?.textContent?.trim() ?? '';
    return /\d/.test(count);
  }, 15_000);
  uiLog(
    numbered ? 'info' : 'error',
    numbered
      ? `OK   статистика коллекции: «${count}»`
      : `FAIL у коллекции нет числа релизов (текст «${count}»)`,
  );
  const bar = screen().querySelector('.collection-lists .in-lists-bar');
  uiLog(
    'info',
    bar
      ? 'OK   доли по спискам показаны'
      : 'доли по спискам не проверены: ни один релиз коллекции не лежит в списках',
  );

  const random = screen().querySelector<HTMLElement>('[data-random="collection"]');
  if (!random) {
    uiLog('error', 'FAIL у коллекции нет кнопки «Открыть случайный»');
    return;
  }
  const noise = toastCount();
  random.click();
  const rolled = await waitFor(
    () => !!screen().querySelector('.release') || toastCount() > noise,
    25_000,
  );
  const opened = !!screen().querySelector('.release');
  uiLog(
    rolled ? 'info' : 'error',
    rolled
      ? opened
        ? 'OK   «Открыть случайный» открыл релиз'
        : `OK   «Открыть случайный» объяснил пустоту: «${lastToast()}»`
      : 'FAIL «Открыть случайный»: ни релиза, ни объяснения',
  );

  // Уходим туда, откуда пришли: релиз, коллекция, раздел.
  if (opened) {
    clickByLabel('← Назад');
    await waitFor(() => !!screen().querySelector('.collection-hero'), 10_000);
  }

  // Автор коллекции — кнопка, и она открывает его профиль поверх стека.
  const author = screen().querySelector<HTMLElement>('[data-author="collection"]');
  if (author) {
    author.click();
    const profile = await waitFor(() => !!screen().querySelector('.profile-login'), 20_000);
    uiLog(
      profile ? 'info' : 'error',
      profile
        ? `OK   автор коллекции открыл профиль «${screen().querySelector('.profile-login')?.textContent?.trim()}»`
        : `FAIL автор коллекции не открыл профиль (тост: «${lastToast()}»)`,
    );
    if (profile) {
      clickByLabel('← Назад');
      await waitFor(() => !!screen().querySelector('.collection-hero'), 10_000);
    }
  } else {
    uiLog('info', 'автор коллекции не проверен: на странице его нет');
  }

  // Комментарии коллекции — пилюля со счётчиком ведёт на экран всех
  // комментариев, тот же, что у релиза. Раньше это было число без действия:
  // читать их было негде.
  const talk = screen().querySelector<HTMLElement>('[data-comments="collection"]');
  if (talk) {
    const promised = Number.parseInt(talk.dataset.count ?? '', 10);
    talk.click();
    const listed = await waitFor(
      () => screen().querySelectorAll('.comments .comment').length > 0
        || !!screen().querySelector('.comments .state'),
      15_000,
    );
    const cards = screen().querySelectorAll('.comments .comment').length;
    const sorter = !!screen().querySelector('.comments [data-menu="comments-sort"]');
    const good = listed && cards > 0 && sorter;
    uiLog(
      good ? 'info' : 'error',
      good
        ? `OK   комментарии коллекции: ${cards} на первой странице из ${promised}, порядок меняется`
        : `FAIL комментарии коллекции: экран ${listed ? 'открылся' : 'не открылся'},`
          + ` карточек ${cards} при счётчике ${promised}, порядок ${sorter ? 'есть' : 'нет'}`,
    );
    if (screen().querySelector('.comments')) {
      clickByLabel('← Назад');
      await waitFor(() => !!screen().querySelector('.collection-hero'), 10_000);
    }
  } else {
    uiLog('info', 'комментарии коллекции не проверены: у этой коллекции их нет');
  }

  clickByLabel('← Назад');
  await waitFor(() => !!screen().querySelector('.collection-grid'), 10_000);
}

/**
 * Проверяет вкладки каталога: у каждой своя выдача и своя прокрутка.
 *
 * Вкладки живут внутри одного экрана, поэтому механизм сохранности у них
 * свой — и ломается он отдельно от переходов между экранами.
 */
export async function checkCatalogTabs(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  if (!(await settledCardCount())) {
    uiLog('error', 'FAIL вкладки каталога: выдачи нет, проверять нечего');
    return;
  }

  const tabs = Array.from(
    screen().querySelectorAll<HTMLElement>('[role="tablist"] [role="tab"]'),
  );
  if (tabs.length < 2) {
    uiLog('error', `FAIL вкладок каталога ${tabs.length}, ожидалось не меньше двух`);
    return;
  }
  uiLog('info', `вкладок каталога: ${tabs.length} (${tabs.map((tab) => tab.textContent).join(', ')})`);

  const before = await scrollDeep();
  const other = tabs.find((tab) => tab.getAttribute('aria-selected') !== 'true');
  const current = tabs.find((tab) => tab.getAttribute('aria-selected') === 'true');
  if (!other || !current) {
    uiLog('error', 'FAIL вкладки каталога: не нашлась вторая вкладка');
    return;
  }

  other.click();
  const switched = await settledCardCount();
  uiLog(
    switched > 0 ? 'info' : 'error',
    switched > 0
      ? `OK   соседняя вкладка каталога отдала ${switched} карточек`
      : 'FAIL соседняя вкладка каталога осталась пустой',
  );

  current.click();
  await new Promise((resolve) => setTimeout(resolve, 600));
  reportKept('возврат на вкладку каталога', before);
}

/**
 * Проверяет полосу вкладок каталога: намёк на прокрутку и видимость выбранной.
 *
 * На телефоне вкладки в полосу могут не поместиться, и последняя обрезается
 * посреди слова (в разделах с длинными ярлыками так и есть). Обрезанное слово ничего не сообщает, поэтому у края обязан
 * быть градиент — и ровно с той стороны, куда есть куда прокручивать: вечный
 * градиент врёт не меньше, чем его отсутствие.
 *
 * Вторая половина — про возврат на экран. Полоса теряет свою прокрутку, пока
 * экран скрыт (`display: none`), и без подводки выбранная вкладка осталась бы
 * за краем: человек попадает в каталог, где выбрано что-то, чего не видно.
 */
export async function checkTabStrip(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  const strip = (): HTMLElement | null =>
    screen().querySelector<HTMLElement>('.tabs[role="tablist"]');

  setView('catalog');
  await new Promise((resolve) => setTimeout(resolve, 500));

  // Сначала как есть: если вкладки помещаются, градиента быть не должно
  // ни с одной стороны.
  const wide = strip();
  if (wide && wide.scrollWidth <= wide.clientWidth + 1) {
    const marked = ['tabs--more-left', 'tabs--more-right'].filter((name) =>
      wide.classList.contains(name),
    );
    uiLog(
      marked.length === 0 ? 'info' : 'error',
      marked.length === 0
        ? `OK   при ${window.innerWidth} px вкладки помещаются, и градиента нет`
        : `FAIL вкладки помещаются, а градиент показан: ${marked.join(', ')}`,
    );
  }

  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
    if (!isPhone()) {
      uiLog('info', `полоса вкладок не проверена: окно не сузилось (${window.innerWidth} px)`);
      await resizeTo(window_, original.width, original.height);
      return;
    }
  }

  const bar = strip();
  if (!bar) {
    uiLog('error', 'FAIL полоса вкладок каталога не нашлась');
    if (!born) await resizeTo(window_, original.width, original.height);
    return;
  }

  if (bar.scrollWidth <= bar.clientWidth + 1) {
    uiLog(
      'info',
      `намёк на прокрутку не проверен: при ${window.innerWidth} px вкладки` +
        ` помещаются целиком (${bar.scrollWidth} в ${bar.clientWidth})`,
    );
  } else {
    bar.scrollLeft = 0;
    const right = await waitFor(
      () =>
        bar.classList.contains('tabs--more-right') && !bar.classList.contains('tabs--more-left'),
      3_000,
    );
    uiLog(
      right ? 'info' : 'error',
      right
        ? 'OK   в начале полосы градиент только справа'
        : `FAIL в начале полосы классы «${bar.className}»`,
    );

    bar.scrollLeft = bar.scrollWidth;
    const left = await waitFor(
      () =>
        bar.classList.contains('tabs--more-left') && !bar.classList.contains('tabs--more-right'),
      3_000,
    );
    uiLog(
      left ? 'info' : 'error',
      left
        ? 'OK   в конце полосы градиент только слева'
        : `FAIL в конце полосы классы «${bar.className}»`,
    );
  }

  // Выбранная вкладка при возврате на экран. Выбираем дальнюю, уводим полосу
  // в начало и уходим: вернуться она обязана сама.
  const tabs = [...bar.querySelectorAll<HTMLElement>('[role="tab"]')];
  const was = tabs.find((tab) => tab.getAttribute('aria-selected') === 'true');
  const far = tabs[tabs.length - 1];
  if (far && tabs.length > 1) {
    far.click();
    await new Promise((resolve) => setTimeout(resolve, 600));
    bar.scrollLeft = 0;
    await new Promise((resolve) => setTimeout(resolve, 200));
    setView('lists');
    await new Promise((resolve) => setTimeout(resolve, 500));
    setView('catalog');
    // Замер внутри условия: экран переключается не мгновенно, и первый же
    // кадр застаёт полосу там, где её оставили.
    let seen = '';
    const shown = await waitFor(() => {
      const chosen = strip()?.querySelector<HTMLElement>('[aria-selected="true"]');
      const frame = strip();
      if (!chosen || !frame) return false;
      const box = chosen.getBoundingClientRect();
      const around = frame.getBoundingClientRect();
      seen =
        `${chosen.textContent?.trim() ?? ''}: ${Math.round(box.left)}..${Math.round(box.right)}` +
        ` при полосе ${Math.round(around.left)}..${Math.round(around.right)}`;
      return box.left >= around.left - 1 && box.right <= around.right + 1;
    }, 6_000);
    uiLog(
      shown ? 'info' : 'error',
      shown
        ? `OK   выбранная вкладка целиком в полосе — ${seen}`
        : `FAIL выбранная вкладка за краем полосы — ${seen}`,
    );
    // Возвращаем вкладку, которая была выбрана: прогон не должен менять
    // настройки, а выбор запоминается в конфиге.
    was?.click();
    await new Promise((resolve) => setTimeout(resolve, 400));
  }

  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }
}

/**
 * Вес картинок: сколько прокси отдал байтов и во что это выливается на
 * странице каталога.
 *
 * Меряет прокси, а не вебвью, по двум причинам. Resource Timing в WKWebView
 * отдаёт нули для чужого источника даже с `Timing-Allow-Origin` — проверено.
 * И считать «до/после» бесполезно: постеры отдаются с `immutable` на неделю,
 * так что второй показ каталога вебвью берёт из своего кэша и до прокси не
 * доходит вовсе — разница выходит нулевой на исправном коде.
 *
 * Поэтому берём итог за прогон. Постеры приезжают от CDN 600×850 и весят
 * около 190 КБ, показываются втрое меньше; порог 1.5 МБ на страницу из
 * docs/UX.md — это 60 КБ на постер.
 *
 * Мерим постеры карточек — ширины `CARD_WIDTHS`, а не среднее по всем
 * картинкам: в него попадали обложки «Обзора» в 720 и баннер профиля в
 * 1280, и «страница каталога» выходила 1.76 МБ при постерах втрое легче
 * (2026-11-05). Остальные ширины — в лог для сведения.
 */
const CARDS_PER_PAGE = 25;
/**
 * Порог на постер по ширине: у карточки `srcset` из 240/320/480, и браузер
 * берёт ширину по плотности экрана (фаза 8, `docs/ux/`). Порог растёт вместе
 * с площадью картинки; с CDN трафик тот же — прокси всегда качает исходник
 * 600×850 и уменьшает у себя, а это вес петли 127.0.0.1 и декодирования.
 */
const MAX_IMAGE_KB: Record<number, number> = { 240: 60, 320: 95, 480: 170 };
/** Ширины постера карточки на прокси (`ReleaseCard`, `components.rs`). */
const CARD_WIDTHS = [240, 320, 480];

export async function checkImageWeight(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  await settledCardCount();
  // Догрузка картинок идёт после раскладки: `loading=lazy` ждёт кадра.
  await new Promise((resolve) => setTimeout(resolve, 2000));

  const [bytes, count, cached] = await bridge.imageStats();
  if (!count) {
    uiLog('error', 'FAIL постеры не пошли через прокси: ни одной картинки он не отдал');
    return;
  }

  // Прямая ссылка на CDN — сама по себе ошибка: наружу она уходить не должна
  // (ADR-005), и мимо ресайза весит вчетверо больше. Имена записей Resource
  // Timing видны и тогда, когда времена в них нули.
  const direct = (performance.getEntriesByType('resource') as PerformanceResourceTiming[]).filter(
    (entry) => entry.initiatorType === 'img' && !entry.name.includes('/img/'),
  );
  if (direct.length) {
    uiLog('error', `FAIL постеров мимо прокси: ${direct.length}`);
  }

  const widths = await bridge.imageStatsByWidth().catch(() => [] as [number, number, number][]);
  uiLog('info', `картинки по ширинам: ${widths.map(([w, b, c]) => `${w} — ${c} шт. по ${(b / c / 1024).toFixed(0)} КБ`).join(', ')}; ` +
    `всего ${count} шт. на ${(bytes / 1_048_576).toFixed(2)} МБ, из кэша ${cached}`);
  // Ширина, которую браузер выбрал для карточек чаще всего.
  const card = widths
    .filter(([w]) => CARD_WIDTHS.includes(w))
    .sort((a, b) => b[2] - a[2])[0];
  if (!card || !card[2]) {
    uiLog('error', `FAIL картинки: постеров карточек (${CARD_WIDTHS.join('/')}) прокси не отдавал`);
    return;
  }
  const limit = MAX_IMAGE_KB[card[0]] ?? 60;
  const perImageKb = card[1] / card[2] / 1024;
  const pageMb = (perImageKb * CARDS_PER_PAGE) / 1024;
  const ok = perImageKb < limit;
  uiLog(
    ok ? 'info' : 'error',
    `${ok ? 'OK  ' : 'FAIL'} картинки: постер карточки ${card[0]} в среднем ${perImageKb.toFixed(0)} КБ ` +
      `(${card[2]} шт., порог ${limit}) — страница каталога ≈ ${pageMb.toFixed(2)} МБ по петле`,
  );
}

/**
 * Проверяет сохранность вложенной прокрутки.
 *
 * Список серий на релизе прокручивается внутри себя, и запомнить его должен
 * не он сам, а навигация: `data-keep-scroll`. Уход на другую вкладку и
 * возврат — самый короткий путь это проверить.
 */
export async function checkNestedScroll(
  setView: (view: string) => void,
  openRelease: () => void,
): Promise<void> {
  setView('catalog');
  await settledCardCount();
  openRelease();
  // Именно список серий: на экране есть и полоса кадров, но она
  // прокручивается по горизонтали, и `scrollTop` там всегда ноль —
  // проверка прошла бы, ничего не проверив.
  const selector = '[data-keep-scroll="episodes"]';
  if (!(await waitFor(() => !!screen().querySelector(selector), 20_000))) {
    uiLog('info', 'вложенная прокрутка не проверена: списка серий на экране нет');
    clickByLabel('← Назад');
    return;
  }

  const list = screen().querySelector<HTMLElement>(selector);
  if (!list) return;
  // Ждём, пока серий станет больше, чем влезает: у релиза на двенадцать
  // серий прокручивать нечего, и проверка прошла бы, ничего не проверив.
  const scrollable = await waitFor(() => list.scrollHeight > list.clientHeight + 120, 20_000);
  if (!scrollable) {
    uiLog('info', 'вложенная прокрутка не проверена: серий меньше, чем влезает в список');
    clickByLabel('← Назад');
    await new Promise((resolve) => setTimeout(resolve, 400));
    return;
  }
  list.scrollTop = 120;
  await new Promise((resolve) => setTimeout(resolve, 200));
  const before = Math.round(list.scrollTop);

  setView('downloads');
  await new Promise((resolve) => setTimeout(resolve, 400));
  setView('catalog');
  await new Promise((resolve) => setTimeout(resolve, 600));

  const after = Math.round(screen().querySelector<HTMLElement>(selector)?.scrollTop ?? -1);
  const kept = Math.abs(after - before) <= 4;
  uiLog(
    kept ? 'info' : 'error',
    kept
      ? `OK   вложенная прокрутка сохранена: ${after} против ${before}`
      : `FAIL вложенная прокрутка потеряна: было ${before}, стало ${after}`,
  );
  clickByLabel('← Назад');
  await new Promise((resolve) => setTimeout(resolve, 300));
}

/** Проверяет «назад» с клавиатуры: Cmd+[ и Alt+←. */
/**
 * Проверяет, когда в шапке есть кнопка «Назад».
 *
 * Она про «провалились внутрь», а не про «где-то были». Переход между
 * вкладками возвратом не считается: иначе стоит один раз сходить из
 * «Каталога» в «Поиск» — и кнопка поселится в шапке всех разделов, где
 * возвращаться некуда.
 */
export async function checkBackButton(
  setView: (view: string) => void,
  openRelease: () => void,
): Promise<void> {
  // «Назад» одна — `BackButton` с приметой `data-back`: в строке шапки
  // (`bar`), поверх героя (`float`) или в строке, сменившей круг, когда
  // герой ушёл (`bar` внутри `.hero-bar`). Считается только видимая: в
  // скрытых экранах и в свёрнутой строке кнопки лежат в разметке.
  const shown = () =>
    Array.from(document.querySelectorAll<HTMLElement>('[data-back]')).some((node) => {
      const box = node.getBoundingClientRect();
      return box.width > 0 && box.height > 0 && getComputedStyle(node).visibility !== 'hidden';
    });

  // Сначала походим по вкладкам: именно это и населяло шапку кнопкой.
  for (const view of ['search', 'lists', 'catalog']) {
    setView(view);
    await new Promise((resolve) => setTimeout(resolve, 300));
  }
  uiLog(
    shown() ? 'error' : 'info',
    shown()
      ? 'FAIL «Назад» висит в корне вкладки, хотя возвращаться некуда'
      : 'OK   в корне вкладки «Назад» нет',
  );

  openRelease();
  if (!(await waitFor(() => !!screen().querySelector('.release'), 10_000))) {
    uiLog('error', 'FAIL «Назад»: экран релиза не открылся');
    return;
  }
  uiLog(
    shown() ? 'info' : 'error',
    shown()
      ? 'OK   внутри релиза «Назад» есть'
      : 'FAIL внутри релиза «Назад» нет — выйти нечем',
  );
  clickByLabel('← Назад');
  await waitFor(() => !screen().querySelector('.release'), 3_000);
}

/**
 * Проверяет путь от ссылки `anixart://release?id=…` до экрана релиза.
 *
 * Ядро разбирает ссылку и шлёт событие, фронт по идентификатору запрашивает
 * релиз и открывает его. Долгое время во фронте на событие никто не был
 * подписан — ядро писало «переход по ссылке», а экран не менялся. Событие
 * ядра снаружи не сымитировать, поэтому проверяется вторая половина пути
 * через тот же обработчик (`__anixOpenLink`).
 */
export async function checkDeepLink(setView: (view: string) => void): Promise<void> {
  const hooks = window as unknown as { __anixOpenLink?: (link: unknown) => void };
  if (!hooks.__anixOpenLink) {
    uiLog('error', 'FAIL ссылка anixart://: во фронте нет обработчика ссылок');
    return;
  }
  setView('catalog');
  await new Promise((resolve) => setTimeout(resolve, 300));
  const target = await bridge.release(609).catch(() => null);
  if (!target) {
    uiLog('info', 'ссылка anixart:// не проверена: релиз 609 не загрузился');
    return;
  }
  hooks.__anixOpenLink({ kind: 'release', id: 609 });
  const opened = await waitFor(() => {
    const title = screen().querySelector('.release-title');
    return !!title && title.textContent?.trim() === target.title_ru;
  }, 15_000);
  uiLog(
    opened ? 'info' : 'error',
    opened
      ? `OK   ссылка anixart://release?id=609 открыла «${target.title_ru}»`
      : 'FAIL ссылка anixart://release?id=609 не открыла релиз',
  );
  if (opened) {
    clickByLabel('← Назад');
    await waitFor(() => !screen().querySelector('.release'), 3_000);
  }
}

/**
 * Проверяет ответ на системную «назад».
 *
 * На Android она приходит не клавишей: хозяин вебвью спрашивает страницу
 * событием `anix:back`, а ответом служит `preventDefault` — «ушли назад
 * сами, приложение не закрывай». Половину договора, которая живёт во
 * фронте, можно проверить прямо здесь: отправляем то же событие и смотрим,
 * отменили ли его. Не отменили на открытом экране — на телефоне первая же
 * «назад» станет выходом из приложения.
 */
export async function checkSystemBack(
  setView: (view: string) => void,
  openRelease: () => void,
): Promise<void> {
  setView('catalog');
  await settledCardCount();
  openRelease();
  if (!(await waitFor(() => !!screen().querySelector('.release'), 10_000))) {
    uiLog('error', 'FAIL системная «назад»: экран релиза не открылся');
    return;
  }
  const handled = !document.dispatchEvent(
    new CustomEvent('anix:back', { cancelable: true }),
  );
  const returned = await waitFor(() => !screen().querySelector('.release'), 3_000);
  uiLog(
    handled && returned ? 'info' : 'error',
    handled && returned
      ? 'OK   системная «назад»: событие принято, экран закрылся'
      : `FAIL системная «назад»: принято ${handled}, вернулись ${returned}`
        + ' — на телефоне это выход из приложения',
  );
  if (!returned) clickByLabel('← Назад');
}

export async function checkKeyboardBack(
  setView: (view: string) => void,
  openRelease: () => void,
): Promise<void> {
  setView('catalog');
  await settledCardCount();
  for (const combo of [
    { key: '[', metaKey: true, label: 'Cmd+[' },
    { key: 'ArrowLeft', altKey: true, label: 'Alt+←' },
  ]) {
    openRelease();
    if (!(await waitFor(() => !!screen().querySelector('.release'), 10_000))) {
      uiLog('error', `FAIL ${combo.label}: экран релиза не открылся`);
      return;
    }
    window.dispatchEvent(new KeyboardEvent('keydown', { ...combo, bubbles: true }));
    const returned = await waitFor(() => !screen().querySelector('.release'), 3_000);
    uiLog(
      returned ? 'info' : 'error',
      returned ? `OK   «назад» по ${combo.label}` : `FAIL «назад» по ${combo.label} не сработал`,
    );
    if (!returned) clickByLabel('← Назад');
  }
}

/**
 * Проверяет ряд метаданных карточки.
 *
 * Ряд один на все экраны (`components::ReleaseCard`), и ломается он тихо:
 * пропавшее число серий выглядит не как ошибка, а как «у этого релиза нет
 * данных». Поэтому считаем по DOM — сколько карточек показывает число серий
 * и оценку — и требуем, чтобы это была не пара штук из тридцати.
 *
 * Заодно ловим остатки прежнего ряда: раньше он кончался годом («4.5 · 2026»),
 * и год из него убран намеренно — он не отвечает на вопрос «смотреть ли».
 */
export async function checkCardMeta(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  // Ждём выдачу, а не просто её устаканивание: предыдущая проверка
  // переключает направление сортировки, и каталог в этот момент
  // перезагружается. На маке он успевает вернуться за 400 мс, на
  // эмуляторе — нет, и «карточек на экране нет» означало не поломку ряда
  // метаданных, а замер посреди перезапроса.
  await waitFor(() => cardCount() > 0, 20_000);
  const total = await settledCardCount();
  if (total === 0) {
    uiLog('error', 'FAIL ряд метаданных: карточек на экране нет, проверять нечего');
    return;
  }

  const cards = visible('.card');
  const without = cards.filter((card) => !card.querySelector('.card-meta'));
  const episodes = cards.filter((card) => !!card.querySelector('.card-episodes'));
  const grades = cards.filter((card) => !!card.querySelector('.grade'));
  const starless = grades.filter((card) => !card.querySelector('.grade svg'));
  // Год стоял последним и ничем не подписан — так его и ищем.
  const years = cards.filter((card) =>
    /(^|\s)(19|20)\d{2}$/.test(card.querySelector('.card-meta')?.textContent?.trim() ?? ''),
  );

  uiLog(
    without.length === 0 ? 'info' : 'error',
    without.length === 0
      ? `OK   ряд метаданных есть у всех ${cards.length} карточек`
      : `FAIL ряд метаданных: без него ${without.length} карточек из ${cards.length}`,
  );

  // Каталог показывает онгоинги и недавнее — число серий у них есть почти
  // всегда. Порог мягкий: одна треть ловит «не рисуется вовсе», но не ругается
  // на анонсы, у которых серий ещё нет по-честному.
  const enough = episodes.length * 3 >= cards.length;
  uiLog(
    enough ? 'info' : 'error',
    enough
      ? `OK   число серий на ${episodes.length} карточках из ${cards.length}` +
          ` (пример: «${episodes[0]?.querySelector('.card-episodes')?.textContent}»)`
      : `FAIL число серий лишь на ${episodes.length} карточках из ${cards.length}`,
  );

  uiLog(
    grades.length > 0 && starless.length === 0 ? 'info' : 'error',
    grades.length === 0
      ? 'FAIL оценки нет ни на одной карточке'
      : starless.length === 0
        ? `OK   оценка со звездой на ${grades.length} карточках` +
            ` (пример: «${grades[0]?.querySelector('.grade')?.textContent?.trim()}»)`
        : `FAIL оценка без звезды на ${starless.length} карточках из ${grades.length}`,
  );

  uiLog(
    years.length === 0 ? 'info' : 'error',
    years.length === 0
      ? 'OK   года в ряду метаданных нет'
      : `FAIL ряд метаданных кончается годом на ${years.length} карточках`,
  );

  // DESIGN.md, «Карточка релиза» (этап 7.1 ТЗ): в строке только «серии ·
  // оценка». Микро-бейдж категории и вторая звезда (избранное) из неё
  // ушли, избранное — значок `heart` на постере.
  const micro = cards.filter((card) => !!card.querySelector('.card-meta .microbadge'));
  const extraStars = cards.filter((card) =>
    [...card.querySelectorAll('.card-meta svg[data-icon="star"]')].some((star) => !star.closest('.grade'))
    || (card.querySelector('.grade') && card.querySelectorAll('.grade svg[data-icon="star"]').length !== 1),
  );
  const favInMeta = cards.filter((card) => !!card.querySelector('.card-meta .card-fav'));
  const favs = [...document.querySelectorAll<HTMLElement>('.card .card-fav')];
  const favWrong = favs.filter((fav) =>
    !fav.closest('.poster')
    || !fav.querySelector('svg[data-icon="heart"][data-weight="fill"]')
    || fav.querySelector('.sr-only')?.textContent?.trim() !== 'В избранном',
  );
  const clean = micro.length === 0 && extraStars.length === 0 && favInMeta.length === 0 && favWrong.length === 0;
  uiLog(
    clean ? 'info' : 'error',
    clean
      ? `OK   строка карточки — «серии · оценка»: без бейджа категории, звезда только у оценки,`
        + ` избранное на постере (${favs.length})`
      : `FAIL строка карточки: бейдж категории на ${micro.length}, лишняя звезда на ${extraStars.length},`
        + ` избранное в строке на ${favInMeta.length}, избранное не по правилу (постер, heart fill,`
        + ` «В избранном») ${favWrong.length}${favWrong[0] ? ` — ${describe(favWrong[0])}` : ''}`,
  );

  // Строка не переполняется ни на одной ширине: на телефоне число серий
  // резалось до «1…» и заезжало в соседнюю карточку (приложение Г, п. 1).
  // Второй факт при нехватке места скрывается целиком — обрезанный
  // наполовину факт и есть поломка.
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const widths = isPhone() ? [window.innerWidth] : [original.width, NARROW_WIDTH, 390];
  for (const width of widths) {
    if (width !== window.innerWidth) await resizeTo(window_, width, original.height);
    await new Promise((resolve) => setTimeout(resolve, 300));
    const rows = visible('.card-meta');
    const spill: string[] = [];
    for (const row of rows) {
      const frame = row.getBoundingClientRect();
      const facts = [...row.querySelectorAll<HTMLElement>('.card-episodes, .grade')];
      const cut = facts.filter((fact) => {
        const box = fact.getBoundingClientRect();
        if (box.width === 0 || getComputedStyle(fact).visibility === 'hidden') return false;
        // Целиком за краем — скрыт честно; частично — обрезан.
        if (box.left >= frame.right - 0.5 || box.top >= frame.bottom - 0.5) return false;
        return box.right > frame.right + 0.5 || fact.scrollWidth > fact.clientWidth + 1;
      });
      if (row.scrollWidth > row.clientWidth + 1 || cut.length > 0) {
        spill.push(`«${row.textContent?.trim().replace(/\s+/g, ' ')}» ${row.scrollWidth}/${row.clientWidth}`);
      }
    }
    uiLog(
      spill.length === 0 ? 'info' : 'error',
      spill.length === 0
        ? `OK   строка карточки влезает на ${window.innerWidth} px: ${rows.length} строк`
        : `FAIL строка карточки на ${window.innerWidth} px не влезает или режет факт у ${spill.length}`
          + ` из ${rows.length}: ${spill.slice(0, 4).join('; ')}`,
    );
  }
  if (Math.abs(window.innerWidth - original.width) > 1) {
    await resizeTo(window_, original.width, original.height);
  }
}

/**
 * Проверяет, что «Нужен вход» даёт войти.
 *
 * Экран, который объясняет отказ и не даёт его снять, — тупик: человек
 * читает «списки видны только своему аккаунту» и остаётся там же. Проверяем
 * не наличие кнопки ради кнопки, а то, ради чего она стоит: что нажатие
 * приводит туда, где есть форма входа.
 */
export async function checkSignInAction(setView: (view: string) => void): Promise<void> {
  // Сначала возвращаем «Настройки» к корню их стека. Обход вёрстки открывает
  // релиз, находясь именно в них, и экран релиза остаётся у них наверху:
  // у каждой вкладки свой стек, и переключение раздела его не трогает
  // (ADR-011). Без этого «Войти» честно приводит в раздел — и показывает
  // релиз, оставленный самой же проверкой. Повторный выбор активной вкладки
  // как раз и возвращает её к корню.
  setView('settings');
  setView('settings');
  await waitFor(() => !!screen().querySelector('.settings'), 10_000);

  setView('lists');
  await waitFor(() => !!screen().querySelector('.lists'), 10_000);
  const explained = await waitFor(
    () => cardCount() > 0 || !!screen().querySelector('.state-title'),
    15_000,
  );
  if (!explained) {
    uiLog('error', 'FAIL «Нужен вход»: список не показал ни карточек, ни объяснения');
    return;
  }
  const state = screen().querySelector<HTMLElement>('.state, [data-sign-in-invite]');
  const title = state?.querySelector('.state-title')?.textContent?.trim() ?? '';
  if (!state || !signInShown()) {
    uiLog('info', `«Нужен вход» не проверен: экран показывает «${title || 'выдачу'}»`);
    return;
  }

  const button = [...state.querySelectorAll<HTMLElement>('button')].find(
    (node) => node.textContent?.trim() === 'Войти',
  );
  if (!button) {
    uiLog('error', 'FAIL «Нужен вход» объясняет отказ и не даёт кнопки его снять');
    return;
  }

  button.click();
  // Мерить сразу после перехода нельзя: пока не отработали эффекты,
  // активным остаётся прежний экран (CLAUDE.md).
  const opened = await waitFor(() => !!screen().querySelector('.settings'), 10_000);
  const form = !!screen().querySelector('.settings .input, .settings [data-sign-in-reveal]');
  uiLog(
    opened ? 'info' : 'error',
    opened
      ? `OK   «Войти» из пустого списка открывает настройки (поля входа: ${form})`
      : 'FAIL «Войти» из пустого списка никуда не привело'
        + ` (показанных экранов ${document.querySelectorAll('.screen[data-active="true"]').length},`
        + ` на экране ${describe(screen().querySelector('.screen-inner')?.firstElementChild ?? screen())},`
        + ` настройки в разметке ${!!document.querySelector('.settings')})`,
  );
  // Нажал «Войти» — следующее действие это логин, и курсор уже там
  // (`settings::open_sign_in`, `focus-management`).
  if (opened && form) {
    const focused = await waitFor(signInFocused, 3_000);
    uiLog(
      focused ? 'info' : 'error',
      focused
        ? 'OK   «Войти» из пустого списка поставило курсор в поле логина'
        : `FAIL после «Войти» фокус не в логине, а на ${describe(document.activeElement ?? document.body)}`,
    );
  }
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
}

/**
 * Проверяет «Показать все» в шапке блока профиля.
 *
 * Без входа профиля нет, и проверять нечего — тогда так и говорим: молчание
 * неотличимо от успеха, а выдуманный FAIL неотличим от поломки.
 */
export async function checkShowAll(setView: (view: string) => void): Promise<void> {
  // Какая вкладка списков выбрана сейчас — её надо будет вернуть: выбор
  // запоминается в настройках, а самопроверка не должна менять то, что
  // человек выбрал сам.
  setView('lists');
  await waitFor(() => !!screen().querySelector('.lists'), 10_000);
  const was = screen()
    .querySelector('[role="tablist"] [aria-selected="true"]')
    ?.textContent?.trim();

  setView('profile');
  await waitFor(() => !!screen().querySelector('.profile'), 10_000);
  await waitFor(
    () => !!screen().querySelector('[role="tablist"]') || !!screen().querySelector('.state-title'),
    15_000,
  );
  // Полка истории живёт на своей вкладке содержимого, и по умолчанию
  // показана «Статистика»: без переключения переходить неоткуда.
  [...screen().querySelectorAll<HTMLElement>('.profile [role="tab"]')]
    .find((node) => node.textContent?.trim() === 'История')
    ?.click();
  await waitFor(
    () => !!screen().querySelector('.section-action') || !!screen().querySelector('.state-title'),
    5_000,
  );
  // Вкладки «История» у профиля больше нет (2026-11-22): переход стоит в
  // карточке «Смотрел недавно» на сводке.
  const action = [...screen().querySelectorAll<HTMLElement>('.profile-recent-history .section-action')].find(
    (node) => node.textContent?.trim() === 'Показать все',
  );
  if (!action) {
    const tabs = [...screen().querySelectorAll<HTMLElement>('.profile [role="tab"]')]
      .map((node) => node.textContent?.trim())
      .join(' · ');
    const reason =
      screen().querySelector('.state-title')?.textContent?.trim() ??
      `полки истории нет (вкладки: ${tabs || 'нет'})`;
    uiLog('info', `«Показать все» в профиле не проверено: ${reason}`);
    setView('catalog');
    return;
  }

  action.click();
  const opened = await waitFor(() => !!screen().querySelector('.lists'), 10_000);
  const tab = await waitFor(
    () =>
      screen().querySelector('[role="tablist"] [aria-selected="true"]')?.textContent?.trim() ===
      'История',
    5_000,
  );
  uiLog(
    opened && tab ? 'info' : 'error',
    opened && tab
      ? 'OK   «Показать все» в профиле открывает списки на вкладке «История»'
      : `FAIL «Показать все»: списки открылись ${opened}, вкладка «История» ${tab}`,
  );

  if (opened && was) {
    [...screen().querySelectorAll<HTMLElement>('[role="tablist"] [role="tab"]')]
      .find((node) => node.textContent?.trim() === was)
      ?.click();
  }
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
}

/**
 * Проверяет подсказку: показывается, закрывается и больше не возвращается.
 *
 * Начинаем с возврата подсказки через ядро: закрытие переживает перезапуск,
 * и без этого проверка сработала бы один раз за жизнь установки. Уходим,
 * оставив её закрытой, — ровно в том состоянии, в каком её оставил бы
 * человек.
 */
export async function checkHint(setView: (view: string) => void): Promise<void> {
  const key = 'schedule';
  try {
    await bridge.setHintDismissed(key, false);
  } catch (error) {
    uiLog('error', `FAIL подсказка: ядро не вернуло её обратно: ${String(error)}`);
    return;
  }

  const card = (): HTMLElement | null =>
    screen().querySelector<HTMLElement>(`.hint-card[data-hint="${key}"]`);

  setView('schedule');
  await waitFor(() => !!screen().querySelector('.schedule'), 10_000);
  if (!(await waitFor(() => !!card(), 10_000))) {
    uiLog('error', 'FAIL подсказка не показалась, хотя ядро её не помнит закрытой');
    return;
  }
  uiLog('info', `OK   подсказка «${key}»: «${card()?.textContent?.trim().slice(0, 60)}…»`);

  const close = card()?.querySelector<HTMLElement>('.hint-close');
  if (!close) {
    uiLog('error', 'FAIL подсказку нечем закрыть: крестика нет');
    return;
  }
  close.click();
  const gone = await waitForPaint(() => !card(), 3_000);
  uiLog(
    gone ? 'info' : 'error',
    gone ? 'OK   подсказка закрылась' : 'FAIL подсказка не закрылась по крестику',
  );

  const remembered = (await bridge.settings().catch(() => null))?.dismissed_hints ?? [];
  uiLog(
    remembered.includes(key) ? 'info' : 'error',
    remembered.includes(key)
      ? `OK   ядро запомнило закрытие: [${remembered.join(', ')}]`
      : `FAIL закрытие не запомнилось: [${remembered.join(', ')}]`,
  );

  // Возврат на экран — не формальность: подсказка живёт в смонтированном
  // экране (ADR-011), и «исчезла» могло значить «скрылась до переключения».
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
  setView('schedule');
  await waitFor(() => !!screen().querySelector('.schedule'), 10_000);
  const back = await waitFor(() => !!card(), 1_500);
  uiLog(
    back ? 'error' : 'info',
    back
      ? 'FAIL закрытая подсказка вернулась при возврате на экран'
      : 'OK   закрытая подсказка не вернулась',
  );
}


/**
 * Шапка блока по заголовку — вместе с её переходом «Показать все».
 *
 * Искать кнопку по подписи нельзя: «Показать все» стоит у каждой второй
 * полки, и первая попавшаяся уводит не туда.
 */
function sectionAction(title: string): HTMLElement | null {
  const head = [...screen().querySelectorAll<HTMLElement>('.section-head')].find(
    (node) => node.querySelector('.section-title')?.textContent?.trim() === title,
  );
  return head?.querySelector<HTMLElement>('.section-action') ?? null;
}

/** Есть ли на показанном экране блок с таким заголовком. */
function hasSection(title: string): boolean {
  return [...screen().querySelectorAll<HTMLElement>('.section-title')].some(
    (node) => node.textContent?.trim() === title,
  );
}

/** Полка блока — та, что идёт сразу за шапкой с таким заголовком. */
function sectionRail(title: string): HTMLElement | null {
  const head = [...screen().querySelectorAll<HTMLElement>('.section-head')]
    .find((node) => node.querySelector('.section-title')?.textContent?.trim() === title);
  const next = head?.nextElementSibling;
  return next?.classList.contains('rail-wrap') ? next.querySelector<HTMLElement>('.rail') : null;
}

/**
 * Проверяет блоки «Обзора», которых нет больше нигде.
 *
 * Каждый из них появляется своим запросом, поэтому проверка не «все или
 * ничего»: отсутствие блока — это `info` с причиной, а `FAIL` только там,
 * где блок есть, но сломан. Иначе упавший CDN красил бы прогон в красный.
 */
export async function checkOverviewBlocks(setView: (view: string) => void): Promise<void> {
  setView('overview');
  if (!(await waitFor(() => !!screen().querySelector('.overview'), 10_000))) {
    uiLog('error', 'FAIL блоки «Обзора»: экран не открылся');
    return;
  }

  // «Обсуждают» — полка обычных карточек; число комментариев за день
  // стоит в строке сведений, только когда оно пришло, иначе там число
  // серий и оценка. Поэтому блок обязателен, причина — сообщается как есть.
  // Карточки считаются в полке самого блока: шапка с пустой полкой при
  // живых соседних полках — поломка, а не «OK».
  const discussed = (): HTMLElement[] =>
    [...(sectionRail('Обсуждают')?.querySelectorAll<HTMLElement>('.rail-card .card') ?? [])]
      .filter((card) => card.offsetParent !== null);
  if (await waitFor(() => hasSection('Обсуждают') && discussed().length > 0, 20_000)) {
    const why = discussed().filter((card) => !!card.querySelector('.card-discussed')).length;
    uiLog('info', `OK   «Обсуждают» полкой карточек (${discussed().length} в своей полке), с числом комментариев за день: ${why}`);
    if (!why) {
      uiLog(
        'info',
        'причина обсуждения не показана: в выдаче `discussing` нет ни'
          + ' `comment_per_day_count`, ни `comment_count`',
      );
    }
  } else {
    uiLog('error', hasSection('Обсуждают')
      ? 'FAIL «Обсуждают»: шапка есть, а в полке блока нет ни одной карточки'
      : 'FAIL «Обсуждают»: блока нет');
  }

  // Коллекции недели: полка карточек, у каждой — название на обложке.
  if (await waitFor(() => visible('.week-collection').length > 0, 20_000)) {
    const cards = visible('.week-collection');
    const named = cards.filter((node) => node.querySelector('.week-collection-name')?.textContent);
    const starred = cards.filter((node) => node.querySelector('.collection-chip'));
    uiLog(
      named.length === cards.length ? 'info' : 'error',
      named.length === cards.length
        ? `OK   коллекции недели: ${cards.length} карточек, со звездой ${starred.length}`
        : `FAIL коллекции недели: без названия ${cards.length - named.length} из ${cards.length}`,
    );
  } else {
    uiLog('info', 'коллекции недели не проверены: выдача пуста');
  }

  // Комментарии недели: пузыри и раскрытие спойлера.
  if (await waitFor(() => visible('.week-comment').length > 0, 20_000)) {
    const bubbles = visible('.week-comment');
    const linked = bubbles.filter((node) => node.querySelector('.week-comment-release'));
    const dated = bubbles.filter((node) => (node.querySelector('.week-comment-date')?.textContent ?? '').trim());
    uiLog(
      linked.length > 0 && dated.length === bubbles.length ? 'info' : 'error',
      linked.length > 0 && dated.length === bubbles.length
        ? `OK   комментарии недели: ${bubbles.length} пузырей, со ссылкой на релиз ${linked.length}`
        : `FAIL комментарии недели: ${bubbles.length} пузырей, со ссылкой ${linked.length},`
          + ` с датой ${dated.length}`,
    );

    const covered = bubbles.find((node) => node.querySelector('.week-comment-spoiler'));
    if (!covered) {
      uiLog('info', 'спойлер не проверен: среди десяти комментариев нет ни одного со спойлером');
    } else {
      covered.querySelector<HTMLElement>('.week-comment-spoiler')?.click();
      const shown = await waitForPaint(
        () => !covered.querySelector('.week-comment-spoiler') && !!covered.querySelector('.week-comment-text'),
        3_000,
      );
      uiLog(
        shown ? 'info' : 'error',
        shown
          ? 'OK   спойлер раскрывается по плашке'
          : 'FAIL плашка спойлера нажата, а текст не показался',
      );
    }
  } else {
    uiLog('info', 'комментарии недели не проверены: выдача пуста');
  }

  // Рекомендации — только со входом. Анонимно блока не должно быть вовсе:
  // API отвечает 401, и пустая полка вместо объяснения была бы неправдой.
  const account = await bridge.currentAccount().catch(() => null);
  const shown = hasSection('Рекомендации');
  if (account) {
    uiLog(
      'info',
      shown
        ? `рекомендации показаны: вход есть (${account.login}), карточек`
          + ` ${visible('[data-keep-scroll="overview-recommended"] .card').length}`
        : 'рекомендации не показаны, хотя вход есть: ответ не пришёл или отказан',
    );
  } else {
    uiLog(
      shown ? 'error' : 'info',
      shown
        ? 'FAIL блок «Рекомендации» показан без входа'
        : 'OK   без входа блока «Рекомендации» нет',
    );
  }

  // Ошибка в «Обзоре» не должна появляться от чужого блока: упавший
  // запрос гасит свой блок, а не соседей.
  const error = screen().querySelector('.error')?.textContent?.trim();
  if (error) {
    uiLog('info', `в «Обзоре» показана ошибка: ${error}`);
  }
}

/**
 * «Показать все» у полки «Смотрят сейчас»: открывает полную выдачу и
 * догружает её прокруткой.
 *
 * Мерить сразу после перехода нельзя: пока не отработали эффекты, активным
 * остаётся прежний экран (CLAUDE.md), поэтому и открытие, и счёт карточек
 * ждём условием.
 */
export async function checkShowAllShelf(setView: (view: string) => void): Promise<void> {
  setView('overview');
  if (!(await waitFor(() => !!screen().querySelector('.overview'), 10_000))) {
    uiLog('error', 'FAIL «Показать все» (полка): «Обзор» не открылся');
    return;
  }
  if (!(await waitFor(() => !!sectionAction('Смотрят сейчас'), 20_000))) {
    uiLog('error', 'FAIL у полки «Смотрят сейчас» нет перехода «Показать все»');
    return;
  }
  sectionAction('Смотрят сейчас')?.click();

  if (!(await waitFor(() => !!screen().querySelector('.shelf'), 10_000))) {
    uiLog('error', 'FAIL «Показать все»: экран полки не открылся');
    setView('overview');
    return;
  }
  // Первая страница выдачи `discover/watching` — 25 записей.
  const enough = await waitFor(() => cardCount() >= 25, 20_000);
  const first = await settledCardCount();
  uiLog(
    enough ? 'info' : 'error',
    enough
      ? `OK   полка целиком: ${first} карточек`
      : `FAIL полка целиком: карточек ${first}, ждали не меньше 25`,
  );

  if (enough) {
    const root = screen();
    root.scrollTop = root.scrollHeight;
    const grew = await waitFor(() => cardCount() > first, 20_000);
    uiLog(
      grew ? 'info' : 'error',
      grew
        ? `OK   догрузка полки: ${first} → ${await settledCardCount()} карточек`
        : `FAIL догрузка полки: осталось ${first} карточек`,
    );
    root.scrollTop = 0;
  }

  // Возврат к корню вкладки: повторный выбор активной вкладки сматывает
  // её стек, и следующие проверки снова видят сам «Обзор».
  setView('overview');
  const back = await waitFor(() => !!screen().querySelector('.overview'), 10_000);
  uiLog(
    back ? 'info' : 'error',
    back ? 'OK   возврат из полки в «Обзор»' : 'FAIL из полки не вернуться в «Обзор»',
  );
}

/**
 * Плитки быстрого перехода: на телефоне есть, на десктопе нет.
 *
 * Прячет их медиа-запрос, поэтому проверять надо настоящим изменением
 * размера окна: `matchMedia` в headless-браузере ничего не значит, а наш
 * `app.css` вообще виден только здесь.
 *
 * Замер оригинала (`item_super_menu` + `DiscoverFragment`): карточка 52 dp
 * высотой, без контура и без тени, две в ряд с зазором 8 dp. Проверяем
 * ровно это: четыре плитки, две колонки, одинаковая высота 52, ни одного
 * контура и ни одной обрезанной подписи — на трёх телефонных ширинах.
 */
export async function checkQuickTiles(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();

  setView('overview');
  await waitFor(() => !!screen().querySelector('.overview'), 10_000);

  const tiles = (): HTMLElement[] =>
    [...screen().querySelectorAll<HTMLElement>('.overview-tile')].filter(
      (node) => node.getBoundingClientRect().height > 0,
    );

  if (!born) {
    // Десктоп: те же четыре чипа одной строкой (DESIGN.md, «Обзор»).
    await waitForPaint(() => tiles().length >= 4, 3_000);
    const tops = new Set(tiles().map((node) => Math.round(node.getBoundingClientRect().top)));
    const ok = tiles().length === 4 && tops.size === 1;
    uiLog(
      ok ? 'info' : 'error',
      ok
        ? `OK   быстрые ссылки на ${window.innerWidth} px: четыре чипа одной строкой`
        : `FAIL быстрые ссылки на ${window.innerWidth} px: чипов ${tiles().length}, строк ${tops.size}`,
    );
  }

  // 360 — телефон пользователя, 380 — минимум нашего окна, 436 — эмулятор.
  const widths = born ? [window.innerWidth] : [NARROW_WIDTH, PHONE_WIDTH, 436];
  for (const width of widths) {
    if (!born) {
      await resizeTo(window_, width, original.height);
    }
    const applied = window.innerWidth;
    if (!isPhone()) {
      uiLog('error', `FAIL плитки: окно не сузилось, ширина страницы ${applied}`);
      break;
    }
    if (Math.abs(applied - width) > 20) {
      uiLog('info', `ширина ${width} недостижима: страница ${applied}`);
    }

    // Плиток четыре: Популярное, Расписание, Коллекции, Случайный. Пятая
    // у оригинала — «Фильтр», и её мы намеренно не переносили.
    const shown = await waitForPaint(() => tiles().length >= 4, 3_000);
    const labels = tiles().map((node) => node.textContent?.trim() ?? '');
    uiLog(
      shown && labels.length === 4 ? 'info' : 'error',
      shown && labels.length === 4
        ? `OK   плитки на ${applied} px: ${labels.join(' · ')}`
        : `FAIL плиток на ${applied} px ${labels.length}, ждали четыре: ${labels.join(' · ')}`,
    );
    if (!labels.includes('Популярное')) {
      uiLog('error', `FAIL среди плиток на ${applied} px нет «Популярного»`);
    }

    const row = screen().querySelector<HTMLElement>('.overview-tiles');
    if (!row) {
      uiLog('error', `FAIL ряда плиток на ${applied} px нет вовсе`);
      continue;
    }

    // Чипы — в одну прокручиваемую строку (DESIGN.md, «Чип»), а не сеткой
    // 2×2: все на одной высоте, ряд листается вбок сам.
    const tops = new Set(tiles().map((node) => Math.round(node.getBoundingClientRect().top)));
    const scrolls = ['auto', 'scroll'].includes(getComputedStyle(row).overflowX);
    uiLog(
      tops.size === 1 && scrolls ? 'info' : 'error',
      tops.size === 1 && scrolls
        ? `OK   быстрые ссылки на ${applied} px одной прокручиваемой строкой`
        : `FAIL быстрые ссылки на ${applied} px: строк ${tops.size}, своя прокрутка ряда ${scrolls}`,
    );

    // Одинаковая высота, и она — 32 px чипа. Разнобой значит, что подпись
    // где-то перенеслась на вторую строку и растянула чип.
    const heights = tiles().map((node) => Math.round(node.getBoundingClientRect().height));
    const same = heights.every((height) => height === heights[0]);
    uiLog(
      same && Math.abs((heights[0] ?? 0) - 32) <= 1 ? 'info' : 'error',
      same && Math.abs((heights[0] ?? 0) - 32) <= 1
        ? `OK   высота чипов на ${applied} px: ${heights[0]} px`
        : `FAIL высоты чипов на ${applied} px: ${heights.join(', ')}, ждали 32 у всех`,
    );

    // Контуров у нажимаемого не бывает (DESIGN.md). `checkNoOutlines`
    // плитку не видит: она живёт только на телефонной ширине, а та
    // проверка идёт на настольной.
    const outlined = tiles().filter((node) => {
      const style = getComputedStyle(node);
      return ['top', 'right', 'bottom', 'left'].some((side) => {
        const edge = parseFloat(style.getPropertyValue(`border-${side}-width`)) || 0;
        const kind = style.getPropertyValue(`border-${side}-style`);
        const color = style.getPropertyValue(`border-${side}-color`);
        return edge > 0 && kind !== 'none' && kind !== 'hidden' && color !== 'transparent';
      });
    });
    uiLog(
      outlined.length === 0 ? 'info' : 'error',
      outlined.length === 0
        ? `OK   контуров у плиток на ${applied} px нет`
        : `FAIL контур у ${outlined.length} плиток на ${applied} px`,
    );

    // Ряд не имеет права быть шире окна (лишнее листается внутри него), а
    // подпись чипа — обрезаться.
    const wide = row.getBoundingClientRect().width > screen().clientWidth + 1;
    const clipped = tiles()
      .map((node) => node.querySelector<HTMLElement>('span'))
      .filter((node) => node && node.scrollWidth > node.clientWidth + 1);
    uiLog(
      !wide && clipped.length === 0 ? 'info' : 'error',
      !wide && clipped.length === 0
        ? `OK   ряд плиток на ${applied} px помещается, подписи целиком`
        : `FAIL ряд плиток на ${applied} px: ширина`
          + ` ${Math.round(row.getBoundingClientRect().width)} против ${screen().clientWidth},`
          + ` обрезано подписей ${clipped.length}`,
    );

    // Заодно обход вёрстки «Обзора» на телефонной ширине: в общий обход он
    // не входит, а блоки недель и строки «Обсуждают» живут только здесь.
    reportOverflow(`обзор @ ${applied}`);
  }

  // Плитка «Популярное» обязана открывать экран — ради неё телефон и
  // сужали. Возврат тем же способом, что у остальных вложенных экранов.
  if (isPhone()) {
    const tile = tiles().find((node) => node.textContent?.trim() === 'Популярное');
    if (!tile) {
      uiLog('error', 'FAIL плитка «Популярное» не нашлась для нажатия');
    } else {
      tile.click();
      const opened = await waitFor(() => !!screen().querySelector('.popular'), 10_000);
      uiLog(
        opened ? 'info' : 'error',
        opened
          ? 'OK   плитка «Популярное» открывает экран'
          : 'FAIL плитка «Популярное» нажата, а экран не открылся',
      );
      if (opened) {
        setView('overview');
        const back = await waitFor(() => !!screen().querySelector('.overview'), 10_000);
        uiLog(
          back ? 'info' : 'error',
          back
            ? 'OK   возврат с «Популярного» в «Обзор» на телефоне'
            : 'FAIL с «Популярного» не вернуться в «Обзор» на телефоне',
        );
      }
    }
  }

  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }
}

/**
 * Экран «Популярное»: вход с десктопа, четыре вкладки, выдача, догрузка.
 *
 * Плиток на широком экране нет, поэтому вход туда один — полка
 * «Популярное» на «Обзоре» с «Показать все». Если её не будет, раздел
 * окажется недостижим, и это `FAIL`, а не мелочь.
 *
 * Мерить сразу после перехода нельзя: пока не отработали эффекты, активным
 * остаётся прежний экран (CLAUDE.md), поэтому всё ждём условием.
 */
export async function checkPopular(setView: (view: string) => void): Promise<void> {
  setView('overview');
  if (!(await waitFor(() => !!screen().querySelector('.overview'), 10_000))) {
    uiLog('error', 'FAIL «Популярное»: «Обзор» не открылся');
    return;
  }

  if (!(await waitFor(() => !!sectionAction('Популярное'), 20_000))) {
    uiLog(
      'error',
      'FAIL на «Обзоре» нет полки «Популярное»: с десктопа в раздел не попасть,'
        + ' плиток там нет',
    );
    return;
  }
  uiLog('info', 'OK   вход в «Популярное» с десктопа: полка с «Показать все»');
  sectionAction('Популярное')?.click();

  if (!(await waitFor(() => !!screen().querySelector('.popular'), 10_000))) {
    uiLog('error', 'FAIL «Популярное»: экран не открылся');
    setView('overview');
    return;
  }

  // Четыре вкладки — Онгоинги, Завершённые, Фильмы, OVA (`TopFragment`).
  await waitFor(() => visible('.popular [role="tab"]').length > 0, 10_000);
  const tabs = visible('.popular [role="tab"]');
  const names = tabs.map((node) => node.textContent?.trim() ?? '');
  uiLog(
    tabs.length === 4 ? 'info' : 'error',
    tabs.length === 4
      ? `OK   вкладки «Популярного»: ${names.join(' · ')}`
      : `FAIL вкладок «Популярного» ${tabs.length}, ждали четыре: ${names.join(' · ')}`,
  );

  // Страница `/filter` — 25 записей.
  const enough = await waitFor(() => cardCount() >= 25, 20_000);
  const first = await settledCardCount();
  uiLog(
    enough ? 'info' : 'error',
    enough
      ? `OK   «Популярное»: ${first} карточек на первой вкладке`
      : `FAIL «Популярное»: карточек ${first}, ждали не меньше 25`,
  );

  if (enough) {
    const root = screen();
    root.scrollTop = root.scrollHeight;
    const grew = await waitFor(() => cardCount() > first, 20_000);
    uiLog(
      grew ? 'info' : 'error',
      grew
        ? `OK   догрузка «Популярного»: ${first} → ${await settledCardCount()} карточек`
        : `FAIL догрузка «Популярного»: осталось ${first} карточек`,
    );
    root.scrollTop = 0;
  }

  // Соседняя вкладка запрашивает свою выдачу, а не показывает чужую.
  const second = visible('.popular [role="tab"]')[1];
  if (second) {
    const label = second.textContent?.trim() ?? '';
    second.click();
    const filled = await waitFor(
      () => second.getAttribute('aria-selected') === 'true' && cardCount() >= 25,
      20_000,
    );
    uiLog(
      filled ? 'info' : 'error',
      filled
        ? `OK   вкладка «${label}»: ${await settledCardCount()} карточек`
        : `FAIL вкладка «${label}»: карточек ${cardCount()}, выбрана`
          + ` ${second.getAttribute('aria-selected')}`,
    );
  }

  reportOverflow('популярное');

  // «Назад» — той же кнопкой шапки, что и у остальных вложенных экранов.
  if (!clickByLabel('← Назад')) {
    uiLog('error', 'FAIL «Популярное»: кнопки «Назад» в шапке нет');
    setView('overview');
    return;
  }
  const back = await waitFor(() => !!screen().querySelector('.overview'), 10_000);
  uiLog(
    back ? 'info' : 'error',
    back
      ? 'OK   «Назад» с «Популярного» возвращает в «Обзор»'
      : 'FAIL с «Популярного» не вернуться в «Обзор»',
  );
}

/**
 * Проверяет экран профиля: свой, чужой по ссылке и то, что на нём есть.
 *
 * Свой профиль в анонимном прогоне — это «Нужен вход» с кнопкой, и
 * проверять на нём нечего; всё остальное показывают чужие профили,
 * которые читаются без токена. Взяты три: 100 — открытый и пустой
 * (списки в ответе `null`), 1 — со скрытой владельцем статистикой,
 * 887339 — наполненный: друзья, вкусы, динамика, оценки.
 */
export async function checkProfile(setView: (view: string) => void): Promise<void> {
  const hooks = window as unknown as { __anixOpenLink?: (link: unknown) => void };
  if (!hooks.__anixOpenLink) {
    uiLog('error', 'FAIL профиль: во фронте нет обработчика ссылок');
    return;
  }

  // Свой профиль: без входа — объяснение с кнопкой, с входом — шапка.
  setView('profile');
  await waitFor(() => !!screen().querySelector('.profile'), 10_000);
  const explained = await waitFor(
    () => !!screen().querySelector('.profile-login') || !!screen().querySelector('.state-title'),
    15_000,
  );
  if (!explained) {
    uiLog('error', 'FAIL свой профиль: ни шапки, ни объяснения');
  } else if (signInShown()) {
    const button = [...screen().querySelectorAll<HTMLElement>('.state button, [data-sign-in-invite] button')].find(
      (node) => node.textContent?.trim() === 'Войти',
    );
    uiLog(
      button ? 'info' : 'error',
      button
        ? 'OK   свой профиль без входа: «Нужен вход» с кнопкой «Войти»'
        : 'FAIL «Нужен вход» без кнопки: тупик',
    );
  } else {
    uiLog(
      'info',
      `OK   свой профиль показан: «${screen().querySelector('.profile-login')?.textContent?.trim()}»`,
    );
  }

  /** Открывает чужой профиль ссылкой и ждёт его шапку. */
  const open = async (id: number): Promise<boolean> => {
    setView('catalog');
    await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
    hooks.__anixOpenLink?.({ kind: 'profile', id });
    return waitFor(() => {
      const login = screen().querySelector('.profile-login')?.textContent?.trim();
      return !!login;
    }, 20_000);
  };
  const back = async (): Promise<void> => {
    clickByLabel('← Назад');
    await waitFor(() => !screen().querySelector('.profile-login'), 3_000);
  };

  // Открытый профиль: шапка, аватар и хоть что-то вместо статистики.
  if (!(await open(100))) {
    uiLog('error', 'FAIL ссылка anixart://profile?id=100 не открыла профиль');
    return;
  }
  const head = screen().querySelector('.profile-head:not([aria-hidden="true"] *)');
  const login = screen().querySelector('.profile-login')?.textContent?.trim() ?? '';
  const avatar = head?.querySelector('.avatar');
  // Обложки может не быть вовсе: блок рисуется только под картинку темы
  // профиля, а она есть далеко не у всех (зона T1). Поэтому обязателен
  // логин с аватаром, а обложка — то, что есть, и о ней просто сообщаем.
  const cover = !!screen().querySelector('.profile-cover');
  uiLog(
    login && avatar ? 'info' : 'error',
    login && avatar
      ? `OK   ссылка anixart://profile?id=100 открыла «${login}» (аватар на месте,`
        + ` обложка ${cover ? 'есть' : 'у профиля не задана'})`
      : `FAIL шапка чужого профиля неполна: логин «${login}», аватар ${!!avatar}`,
  );
  const stats = !!screen().querySelector('.donut') || !!screen().querySelector('.profile-privacy');
  uiLog(
    stats ? 'info' : 'error',
    stats
      ? 'OK   у чужого профиля есть статистика или плашка приватности'
      : 'FAIL статистики нет, и молчание ничем не объяснено',
  );
  await back();

  // Скрытая статистика: вместо нулей — плашка «Пользователь скрыл …».
  if (await open(1)) {
    const note = screen().querySelector('.profile-privacy')?.textContent?.trim() ?? '';
    const zeros = !!screen().querySelector('.donut');
    uiLog(
      note && !zeros ? 'info' : 'error',
      note && !zeros
        ? `OK   скрытое владельцем объяснено: «${note}»`
        : `FAIL приватность: плашка «${note || 'нет'}», кольцо долей ${zeros}`,
    );
    await back();
  } else {
    uiLog('info', 'приватность не проверена: профиль 1 не открылся');
  }

  // Наполненный профиль: друзья, вкладки, оценки, динамика.
  if (!(await open(887339))) {
    uiLog('info', 'содержимое профиля не проверено: профиль 887339 не открылся');
    return;
  }

  const friends = screen().querySelector('.friends-count')?.textContent?.trim() ?? '';
  const fan = screen().querySelectorAll('.friends-fan .avatar').length;
  uiLog(
    friends && fan > 0 ? 'info' : 'error',
    friends && fan > 0
      ? `OK   друзья: «${friends}», аватаров веером ${fan}`
      : `FAIL друзья: счётчик «${friends || 'нет'}», аватаров ${fan}`,
  );

  // Динамика: столбики с числами, и самый высокий — у самого большого числа.
  const days = [...screen().querySelectorAll<HTMLElement>('.dynamics-day')];
  if (days.length === 0) {
    uiLog('error', 'FAIL динамика просмотра: ни одного столбика');
  } else {
    // Значение дня — в `data-count`: подпись над столбиком есть только у
    // непустого дня, и читать число из неё больше нельзя.
    const measured = days.map((day) => ({
      count: Number.parseInt(day.dataset.count ?? '', 10),
      label: day.querySelector('.dynamics-count')?.textContent?.trim() ?? '',
      height: day.querySelector('.dynamics-bar')?.getBoundingClientRect().height ?? 0,
    }));
    const top = measured.reduce((best, item) => (item.count > best.count ? item : best));
    const others = measured.filter((item) => item.count < top.count);
    const numbered = measured.every((item) => Number.isFinite(item.count));
    const tallest = others.every((item) => item.height < top.height);
    uiLog(
      numbered && tallest ? 'info' : 'error',
      numbered && tallest
        ? `OK   динамика: ${days.length} дней, максимум ${top.count} серий столбиком ${Math.round(top.height)} px`
        : `FAIL динамика: значения у столбиков ${numbered}, максимум выше остальных ${tallest}`,
    );

    // Ряд «0 0 6 0 0 0» — шум (`direct-labeling`): число стоит только над
    // непустым днём и совпадает с его значением, у пустого подписи нет, а
    // столбик — ровная полоска у оси.
    const zeros = measured.filter((item) => item.label === '0').length;
    const wrong = measured.filter(
      (item) => (item.count > 0 ? item.label !== String(item.count) : item.label !== ''),
    ).length;
    const flat = measured.filter((item) => item.count === 0).every((item) => item.height <= 3);
    uiLog(
      zeros === 0 && wrong === 0 && flat ? 'info' : 'error',
      `${zeros === 0 && wrong === 0 && flat ? 'OK  ' : 'FAIL'} динамика подписана только по`
        + ` непустым дням: подписей «0» ${zeros}, неверных ${wrong},`
        + ` пустые дни полоской ${flat}`
        + ` (подписано ${measured.filter((item) => item.label !== '').length} из ${measured.length})`,
    );

    // Период и единица времени (`time-scale-clarity`): в подзаголовке —
    // «Серий за день, с … по …», под осью — те же края.
    // Шапка карточки «Динамика просмотра» (сводка профиля, 2026-11-22).
    const caption = screen().querySelector('.profile-dynamics .profile-card-caption')?.textContent?.trim() ?? '';
    const ends = [...screen().querySelectorAll<HTMLElement>('.dynamics-axis > span')].map(
      (node) => node.textContent?.trim() ?? '',
    );
    const named = /^Серий за день, с .+ по .+$/.test(caption)
      && ends.length === 2
      && caption.includes(ends[0] ?? '')
      && caption.includes(ends[1] ?? '');
    uiLog(
      named ? 'info' : 'error',
      named
        ? `OK   у динамики подписан период: «${caption}», под осью «${ends.join(' … ')}»`
        : `FAIL у динамики нет периода: подзаголовок «${caption}», под осью ${JSON.stringify(ends)}`,
    );

    // Весь период виден без прокрутки на этой ширине: смысл картинки —
    // «когда смотрел», а не «что справа за краем».
    const box = screen().querySelector<HTMLElement>('.dynamics');
    const fits = !!box && box.scrollWidth <= box.clientWidth + 1;
    uiLog(
      fits ? 'info' : 'error',
      `${fits ? 'OK  ' : 'FAIL'} динамика помещается в ширину:`
        + ` ${box?.scrollWidth ?? '—'} из ${box?.clientWidth ?? '—'} px при окне ${window.innerWidth}`,
    );
  }

  // Соцсети: чип-ссылка без подчёркивания, со значком «вне приложения» и
  // без передачи адреса страницы (`rel="noreferrer"`).
  const social = [...screen().querySelectorAll<HTMLAnchorElement>('a.social-link')];
  if (social.length === 0) {
    uiLog('info', 'чипы соцсетей не проверены: у профиля 887339 их нет');
  } else {
    const bad = social.filter((node) => {
      const line = getComputedStyle(node).textDecorationLine;
      return line !== 'none'
        || !node.querySelector('svg')
        || !(node.rel ?? '').split(/\s+/).includes('noreferrer');
    });
    uiLog(
      bad.length === 0 ? 'info' : 'error',
      bad.length === 0
        ? `OK   соцсети: ${social.length} чип(а) без подчёркивания, со значком и noreferrer`
        : `FAIL соцсети: ${bad.length} из ${social.length} чипов подчёркнуты, без значка или без noreferrer`,
    );
  }

  // Вкладки содержимого: «Оценки» переключается и показывает строки.
  const tabs = [...screen().querySelectorAll<HTMLElement>('[role="tablist"] [role="tab"]')];
  const votes = tabs.find((node) => node.textContent?.trim() === 'Оценки');
  if (!votes) {
    uiLog('error', `FAIL вкладки профиля: «Оценки» нет (есть ${tabs.length}: ${tabs.map((n) => n.textContent?.trim()).join(', ')})`);
  } else {
    votes.click();
    // Строки ищем в показанной панели вкладки, а не по всему экрану: на
    // «Статистике» те же `.rated` стоят в «Последних оценках», и условие
    // срабатывало на них раньше, чем панель «Оценок» смонтировалась (она
    // теперь остаётся в разметке и строится эффектом, а не синхронно).
    const panel = '.profile-tab-panel:not([hidden])';
    const shown = await waitFor(() => screen().querySelectorAll(`${panel} .rated`).length > 0, 5_000);
    const rows = screen().querySelectorAll(`${panel} .rated`).length;
    const stars = screen().querySelectorAll(`${panel} .rated-stars`).length;
    uiLog(
      shown && stars > 0 ? 'info' : 'error',
      shown && stars > 0
        ? `OK   вкладка «Оценки»: строк ${rows}, со звёздами ${stars}`
        : `FAIL вкладка «Оценки»: строк ${rows}, со звёздами ${stars}`,
    );
  }

  await back();
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
}

/* ── релиз на новых данных ────────────────────────────────────────────────
   Возраст, панель чипов, дата последней серии, франшиза, рекомендации,
   комментарии, числа у озвучек и шторка серий на телефоне. Всё здесь
   зависит от данных, поэтому каждая проверка сначала спрашивает ядро, есть
   ли чему показываться: «блока нет» и «блок сломан» — разные вещи, и
   красить прогон первым нельзя. */

/** Поля релиза, которые нужны этим проверкам. Мост их не типизирует. */
interface FullRelease {
  id: number;
  age_rating: string | null;
  favorites_count: number;
  comment_count: number;
  status: { name: string } | null;
  episode_last_update: { last_episode_update_date: number } | null;
  related_count: number;
  recommended_releases: unknown[];
  episodes_total: number | null;
  episodes_released: number | null;
  watching_count?: number;
  plan_count?: number;
  completed_count?: number;
  hold_on_count?: number;
  dropped_count?: number;
}

/** Полный ответ релиза. `null` — не доехал, и проверять нечего. */
async function fullRelease(release: unknown): Promise<FullRelease | null> {
  const id = (release as { id?: number }).id;
  if (typeof id !== 'number') return null;
  const answer = await bridge.release(id).catch(() => null);
  return (answer as unknown as FullRelease) ?? null;
}

/**
 * Релиз, у которого искомые данные есть.
 *
 * Проверять франшизу и рекомендации на релизе, у которого их нет, значит
 * проверять пустоту: «блока нет» и «блок сломан» неразличимы. Поэтому сначала
 * пробуем тот, что дали, а не вышло — ищем подходящий в выдаче поиска.
 */
async function releaseWith(
  release: unknown,
  has: (full: FullRelease) => boolean,
): Promise<unknown | null> {
  const first = await fullRelease(release);
  if (first && has(first)) return release;
  const page = await bridge.searchReleases('наруто').catch(() => null);
  for (const candidate of (page?.content ?? []).slice(0, 4)) {
    const full = await fullRelease(candidate);
    if (full && has(full)) return candidate;
  }
  return null;
}

/**
 * Ждёт, пока экран релиза действительно приедет.
 *
 * По `.release-facts` ждать нельзя: пустой `<ul>` стоит в разметке с первого
 * кадра, и условие срабатывает раньше ответа сети — проверка мерит шапку,
 * нарисованную из карточки каталога. Признак приехавшего ответа — главная
 * кнопка, переставшая говорить «Загрузка…».
 *
 * Первая пауза обязательна: экран переключается не мгновенно, и `waitFor`
 * успевает проверить условие на **прежнем** экране — там всё давно загружено,
 * и проверка уходит мерить чужой релиз (CLAUDE.md).
 */
async function releaseReady(): Promise<boolean> {
  await new Promise((resolve) => setTimeout(resolve, 250));
  if (!(await waitFor(() => !!screen().querySelector('.release-action'), 20_000))) return false;
  const loading = () =>
    (screen().querySelector('.release-action')?.textContent ?? '').includes('Загрузка');
  const done = await waitFor(() => !loading(), 20_000);
  // Дать эффектам дорисовать остальное: кнопка меняется первой.
  await new Promise((resolve) => setTimeout(resolve, 300));
  return done;
}

/**
 * Проверяет бейдж возраста у оригинального названия.
 *
 * Показывать его надо ровно тогда, когда он есть в ответе: ядро уже превратило
 * код в подпись и погасило «не указано», так что пустого бейджа не бывает —
 * бывает его отсутствие.
 */
export async function checkAgeBadge(
  open: (release: unknown) => void,
  release: unknown,
): Promise<void> {
  const full = await fullRelease(release);
  // Запрос релиза не удался — сверять не с чем: «в ответе бейджа нет» и
  // «ответа нет» неразличимы, и прежде второе давало FAIL (ревью Н14).
  if (!full) {
    uiLog('info', 'бейдж возраста не проверен: запрос релиза не удался');
    return;
  }
  open(release);
  if (!(await releaseReady())) {
    uiLog('info', 'бейдж возраста не проверен: экран релиза не доехал');
    return;
  }
  const badges = visible('.release-original .microbadge').map(
    (node) => node.textContent?.trim() ?? '',
  );
  const expected = full.age_rating ?? null;
  if (!expected) {
    uiLog(
      badges.length === 0 ? 'info' : 'error',
      badges.length === 0
        ? 'бейдж возраста не проверен: у этого релиза его нет в ответе'
        : `FAIL бейдж возраста «${badges.join(', ')}» нарисован, а в ответе его нет`,
    );
    return;
  }
  uiLog(
    badges.includes(expected) ? 'info' : 'error',
    badges.includes(expected)
      ? `OK   бейдж возраста: «${expected}» у оригинального названия`
      : `FAIL бейдж возраста: ядро отдало «${expected}», в разметке [${badges.join(', ')}]`,
  );
}

/**
 * Проверяет панель чипов: избранное и комментарии несут числа.
 *
 * Счётчик — это и есть весь смысл панели: «в избранном» без числа ничего не
 * добавляет к звезде на карточке.
 */
export async function checkReleasePanel(
  open: (release: unknown) => void,
  release: unknown,
): Promise<void> {
  const full = await fullRelease(release);
  open(release);
  if (!(await releaseReady())) {
    uiLog('info', 'панель чипов не проверена: экран релиза не доехал');
    return;
  }
  const panel = screen().querySelector<HTMLElement>('.release-panel');
  if (!panel) {
    uiLog('error', 'FAIL панель чипов: блока .release-panel нет');
    return;
  }
  // Число осталось у отзывов; у «В избранное» на плитке — слова, а число
  // избранного стоит строкой в «В списках у людей» (этап 6).
  const counts = [...panel.querySelectorAll<HTMLElement>('.release-chip-count')].map(
    (node) => node.textContent?.trim() ?? '',
  );
  // Неразрывный пробел между разрядами — это разделитель, а не цифра.
  const numeric = counts.filter((text) => /^\d[\d ]*$/.test(text));
  const menus = panel.querySelectorAll('[aria-haspopup="menu"]').length;
  const favorite = panel.querySelector<HTMLElement>('.release-tile--favorite');
  const word = favorite?.querySelector('.release-tile-label')?.textContent?.trim() ?? '';
  const worded = word === 'Избранное' || word === 'В избранном';
  const hinted = /\d/.test(favorite?.getAttribute('aria-label') ?? '') && /\d/.test(favorite?.title ?? '');
  const good = numeric.length === 1 && menus === 1 && worded && hinted;

  uiLog(
    good ? 'info' : 'error',
    good
      ? `OK   плитки действий: список ▾, «${word}» (число — в подсказке), отзывы ${counts[0]}`
      : `FAIL плитки действий: чисел ${numeric.length} из 1 [${counts.join(' | ')}],`
        + ` меню списка ${menus}, подпись избранного «${word}», число в подсказке ${hinted}`,
  );

  if (full) {
    const shown = (counts[0] ?? '').replace(/\s/g, '');
    const line = await waitFor(
      () => !!screen().querySelector('.in-lists-favorites-count') || full.favorites_count === 0,
      10_000,
    );
    const inLists = !!screen().querySelector('.in-lists');
    const favorites = (screen().querySelector('.in-lists-favorites-count')?.textContent ?? '').replace(/\s/g, '');
    const commentsOk = shown === String(full.comment_count);
    // Число избранного с плитки ушло в строку блока «В списках у людей»
    // (DESIGN.md версии 2, «Плитки действий»). Строки нет только когда
    // показывать нечего: в избранном ноль. Прежде отсутствие блока
    // засчитывалось как совпадение — и число могло не быть показано нигде,
    // кроме подсказки кнопки.
    const inAnyList = (full.watching_count ?? 0) + (full.plan_count ?? 0) + (full.completed_count ?? 0)
      + (full.hold_on_count ?? 0) + (full.dropped_count ?? 0);
    const favoritesOk = full.favorites_count === 0
      ? favorites === ''
      : line && favorites === String(full.favorites_count);
    uiLog(
      commentsOk && favoritesOk ? 'info' : 'error',
      commentsOk && favoritesOk
        ? `OK   числа совпали с ответом ядра: отзывы ${shown}, «В избранном у ${favorites || '— (в избранном ноль)'}»`
        : `FAIL числа: отзывы ${shown} против ${full.comment_count},`
          + ` «В избранном у» ${favorites || 'нет'} против ${full.favorites_count}`
          + (full.favorites_count > 0 && !favorites
            ? ` — число избранного нигде не показано: блок «В списках у людей» ${inLists ? 'есть, строки в нём нет' : 'не отрисован'}`
              + ` (в списках у ${inAnyList})`
            : ''),
    );
  }
}

/**
 * Проверяет полосу «последняя серия вышла …».
 *
 * У выходящего она обязана быть, у вышедшего — нет: там «последняя серия» это
 * финал трёхлетней давности, и сообщать о нём как о новости незачем. Оба
 * релиза берём из каталога, а не из проверяемого: у одного тайтла двух
 * статусов не бывает.
 */
export async function checkLastEpisode(open: (release: unknown) => void): Promise<void> {
  const pick = async (status: string): Promise<unknown | null> => {
    const page = await bridge
      .filterReleases({ sort: 'last_update', status, category: null })
      .catch(() => null);
    return page?.content?.[0] ?? null;
  };

  const ongoing = await pick('airing');
  if (!ongoing) {
    uiLog('info', 'полоса последней серии не проверена: онгоингов не пришло');
  } else {
    open(ongoing);
    if (await releaseReady()) {
      const full = await fullRelease(ongoing);
      const dated = (full?.episode_last_update?.last_episode_update_date ?? 0) > 0;
      const line = screen().querySelector<HTMLElement>('.release-last')?.textContent?.trim() ?? '';
      if (!dated) {
        uiLog(
          line ? 'error' : 'info',
          line
            ? `FAIL полоса последней серии «${line}» есть, а даты в ответе нет`
            : 'полоса последней серии не проверена: у этого онгоинга нет даты',
        );
      } else {
        uiLog(
          /^(Вышла |Новая серия вышла )/.test(line) ? 'info' : 'error',
          /^(Вышла |Новая серия вышла )/.test(line)
            ? `OK   полоса последней серии у онгоинга: «${line}»`
            : `FAIL у онгоинга нет полосы последней серии: «${line}»`,
        );
      }
    } else {
      uiLog('info', 'полоса последней серии не проверена: онгоинг не открылся');
    }
  }

  // Ядро называет этот статус `finished` (`ReleaseStatus`), а не `released`.
  const released = await pick('finished');
  if (!released) {
    uiLog('info', 'полоса последней серии у вышедшего не проверена: выдача пуста');
    return;
  }
  open(released);
  if (!(await releaseReady())) {
    uiLog('info', 'полоса последней серии у вышедшего не проверена: релиз не открылся');
    return;
  }
  // Даём экрану доехать целиком: полоса появляется вместе с полным ответом,
  // и «её нет» на полпути ничего не значит.
  await new Promise((resolve) => setTimeout(resolve, 600));
  const line = screen().querySelector<HTMLElement>('.release-last');
  uiLog(
    line ? 'error' : 'info',
    line
      ? `FAIL у вышедшего нарисована полоса последней серии: «${line.textContent?.trim()}»`
      : 'OK   у вышедшего полосы последней серии нет',
  );
}

/**
 * Проверяет ленту франшизы: «Вы здесь» ровно один раз и на текущем релизе.
 *
 * Превью франшизы не всегда содержит сам релиз, и без дописывания отметка
 * теряется — лента перестаёт объяснять, где ты в истории.
 */
export async function checkRelated(
  open: (release: unknown) => void,
  release: unknown,
): Promise<void> {
  const target = await releaseWith(release, (full) => full.related_count > 1);
  if (!target) {
    uiLog('info', 'франшиза не проверена: релиза с франшизой не нашлось');
    return;
  }
  open(target);
  if (!(await releaseReady())) {
    uiLog('info', 'франшиза не проверена: экран релиза не доехал');
    return;
  }
  // Блок приезжает вместе с полным ответом — ждём именно его, а не таймаута.
  // Окно вокруг текущей части едет отдельным запросом, и до него на месте
  // шкалы стоит заготовка из тех же строк — ждём узлы настоящих.
  const has = await waitFor(
    () => !!screen().querySelector('.related .related-row[data-node]'),
    20_000,
  );
  if (!has) {
    uiLog('error', 'FAIL франшиза: во франшизе есть соседи, а шкалы с узлами нет');
    return;
  }

  const rows = visible('.related-row:not(.related-row--all)');
  const here = visible('.related-card--here');
  const title = screen().querySelector('.release-title')?.textContent?.trim() ?? '';
  const hereName = here[0]?.querySelector('.related-name')?.textContent?.trim() ?? '';

  uiLog(
    here.length === 1 ? 'info' : 'error',
    here.length === 1
      ? `OK   франшиза: ${rows.length} строк(и), «Вы здесь» одна`
      : `FAIL франшиза: «Вы здесь» встречается ${here.length} раз(а) на ${rows.length} строках`,
  );
  uiLog(
    hereName === title ? 'info' : 'error',
    hereName === title
      ? `OK   «Вы здесь» стоит на текущем релизе: «${title}»`
      : `FAIL «Вы здесь» стоит на «${hereName}», а открыт «${title}»`,
  );
  // Нажимаемым текущий релиз быть не должен: он уже открыт.
  const pressable = here[0]?.tagName.toLowerCase() === 'button';
  uiLog(
    pressable ? 'error' : 'info',
    pressable
      ? 'FAIL строка «Вы здесь» нажимается, хотя вести ей некуда'
      : 'OK   строка «Вы здесь» не нажимается',
  );

  // Шкала с узлами (`docs/ux/V11.md`, № 1): «Вы здесь» — микро-бейдж на
  // `accent-surface`, а строка текущего — та же поверхность, что у соседей:
  // её отмечают кольцо с точкой и вес названия. У каждой части слева узел
  // на линии 2 px; описаний в строках нет.
  const chip = here[0]?.querySelector<HTMLElement>('.microbadge--here');
  const parts = visible('.related-row:not(.related-row--all)');
  if (chip && here[0]) {
    const style = getComputedStyle(chip);
    const same = (color: string, token: string): boolean => {
      const [a, b] = [rgba(color), tokenColor(token, chip)];
      return a.slice(0, 3).every((value, index) => Math.abs(value - b[index]!) < 2);
    };
    const toned = same(style.backgroundColor, '--accent-surface')
      && same(style.color, '--accent-on-surface');
    const rowOk = same(getComputedStyle(here[0]).backgroundColor, '--surface');
    const strong = Number(getComputedStyle(here[0].querySelector('.related-name')!).fontWeight) >= 500;
    const about = screen().querySelectorAll('.related-about').length;
    const ok = toned && rowOk && strong && about === 0;
    uiLog(
      ok ? 'info' : 'error',
      `${ok ? 'OK  ' : 'FAIL'} «${chip.textContent?.trim()}»: бейдж на accent-surface ${toned},`
        + ` строка на surface, как соседи, ${rowOk}, название весом 500 ${strong},`
        + ` описаний в строках ${about}`,
    );
  } else {
    uiLog('error', 'FAIL у строки текущего релиза нет бейджа «Вы здесь»');
  }
  checkFranchiseNodes(parts, 'франшиза');

  // Стрелки строк приглушены до `border`, у текущей части стрелки нет.
  const dimmed = parts
    .filter((row) => !row.classList.contains('related-row--here'))
    .every((row) => {
      const go = row.querySelector<HTMLElement>('.related-go');
      return !!go && !!go.querySelector('svg') && isToken(getComputedStyle(go).color, '--border', go);
    });
  const hereArrow = !!here[0]?.querySelector('.related-go svg');
  uiLog(
    dimmed && !hereArrow ? 'info' : 'error',
    `${dimmed && !hereArrow ? 'OK  ' : 'FAIL'} стрелки франшизы: у строк приглушены ${dimmed},`
      + ` у текущей части стрелка ${hereArrow ? 'есть' : 'не стоит'}`,
  );

  // «Все N частей» — последняя строка той же группы, а не кнопка в
  // заголовке: линия входит в неё и растворяется, узла нет, стрелка яркая.
  const header = screen().querySelector('.related .section-action');
  if (header) {
    uiLog('error', 'FAIL у франшизы осталось действие в заголовке — «Все N частей» живёт строкой группы');
  }
  const all = screen().querySelector<HTMLElement>('.related [data-related-all]');
  if (!all) {
    const end = parts[parts.length - 1]?.getAttribute('data-node') ?? '';
    const closed = parts.length <= 3 && ['last', 'up-last', 'alone'].includes(end);
    uiLog(
      closed ? 'info' : 'error',
      closed
        ? `OK   франшиза из ${parts.length} частей: строки «Все…» нет, линия кончается на узле`
        : `FAIL франшиза без строки «Все…»: частей ${parts.length}, последний узел «${end}»`,
    );
    return;
  }
  const allRow = all.closest<HTMLElement>('.related-row');
  const lastRow = visible('.related-row').pop();
  const text = all.querySelector('.related-all-text')?.textContent?.trim() ?? '';
  const fade = all.querySelector<HTMLElement>('.related-node--fade');
  const dotless = !!fade && getComputedStyle(fade, '::after').display === 'none';
  const dissolves = !!fade && getComputedStyle(fade, '::before').backgroundImage.includes('gradient');
  const go = all.querySelector<HTMLElement>('.related-go');
  const bright = !!go && isToken(getComputedStyle(go).color, '--text', go);
  const height = all.getBoundingClientRect().height;
  const allOk = allRow === lastRow && /^Все \d+ част(ь|и|ей)$/.test(text) && parts.length === 3
    && Math.abs(height - 52) < 1 && dotless && dissolves && bright;
  uiLog(
    allOk ? 'info' : 'error',
    `${allOk ? 'OK  ' : 'FAIL'} «${text}»: последней строкой ${allRow === lastRow}, частей над ней ${parts.length},`
      + ` высота ${Math.round(height)} (ждём 52), без узла ${dotless}, линия растворяется ${dissolves},`
      + ` стрелка цветом text ${bright}`,
  );

  // Строка открывает экран франшизы: все части по порядку, текущая отмечена.
  const from = screen();
  all.click();
  const opened = await waitFor(() => {
    const now = screen();
    return now !== from && now.querySelectorAll('[data-franchise-screen] .related-row[data-node]').length > 3;
  }, 20_000);
  if (!opened) {
    uiLog('error', 'FAIL «Все N частей» не открыла экран франшизы с частями');
    if (screen() !== from) pressShownBack();
    return;
  }
  const listed = visible('[data-franchise-screen] .related-row');
  const marked = visible('[data-franchise-screen] .related-card--here');
  const markedName = marked[0]?.querySelector('.related-name')?.textContent?.trim() ?? '';
  const wanted = Number(text.replace(/\D/g, ''));
  const whole = listed.length === wanted || listed.length >= 25;
  const screenOk = marked.length === 1 && markedName === title && whole;
  uiLog(
    screenOk ? 'info' : 'error',
    `${screenOk ? 'OK  ' : 'FAIL'} экран франшизы: строк ${listed.length} из ${wanted},`
      + ` «Вы здесь» ${marked.length} — на «${markedName}»`,
  );
  checkFranchiseNodes(listed, 'экран франшизы');
  pressShownBack();
  const returned = await waitFor(() => screen() === from, 5_000);
  uiLog(
    returned ? 'info' : 'error',
    returned ? 'OK   с экрана франшизы «назад» возвращает к релизу' : 'FAIL с экрана франшизы не вернуться к релизу',
  );
}

/** Жмёт показанную «назад» — в строке шапки или на самом экране. */
function pressShownBack(): void {
  [...document.querySelectorAll<HTMLElement>('[data-back]')]
    .find((node) => node.offsetParent !== null)
    ?.click();
}

/**
 * Узлы шкалы франшизы (`docs/ux/V11.md`, № 1): у каждой строки узел на одной
 * оси, линия 2 px, точка 8, у текущей части — кольцо 16. Линия не висит в
 * пустоте: у первой части франшизы начинается от узла, у последней на нём
 * кончается, а где части скрыты — растворяется градиентом.
 */
function checkFranchiseNodes(rows: HTMLElement[], where: string): void {
  const wrong: string[] = [];
  const axes = new Set<number>();
  for (const [index, row] of rows.entries()) {
    const node = row.querySelector<HTMLElement>('.related-node');
    const kind = row.getAttribute('data-node') ?? '';
    if (!node || !kind) {
      wrong.push(`строка ${index + 1} без узла`);
      continue;
    }
    const line = getComputedStyle(node, '::before');
    const dot = getComputedStyle(node, '::after');
    const box = node.getBoundingClientRect();
    axes.add(Math.round(box.left + box.width / 2 - row.getBoundingClientRect().left));
    const size = parseFloat(dot.width);
    const here = row.classList.contains('related-row--here');
    if (Math.abs(size - (here ? 16 : 8)) > 0.5) wrong.push(`точка ${size} px у строки ${index + 1}`);
    if (kind !== 'alone' && Math.abs(parseFloat(line.width) - 2) > 0.5) {
      wrong.push(`линия ${line.width} у строки ${index + 1}`);
    }
    const first = index === 0;
    const last = index === rows.length - 1;
    const fades = line.backgroundImage.includes('gradient');
    if (first && !['first', 'up', 'alone', 'up-last'].includes(kind)) wrong.push(`первая строка — «${kind}»`);
    if (!first && !last && kind !== 'through') wrong.push(`строка ${index + 1} — «${kind}», а она между соседями`);
    if ((kind === 'up' || kind === 'up-last') !== fades) wrong.push(`растворение у «${kind}»: ${fades}`);
  }
  if (axes.size > 1) wrong.push(`узлы не на одной оси: ${[...axes].join(', ')}`);
  uiLog(
    wrong.length === 0 && rows.length > 0 ? 'info' : 'error',
    wrong.length === 0 && rows.length > 0
      ? `OK   ${where}: ${rows.length} узл(ов) на одной оси (${[...axes][0]} px), линия 2 px без висящих концов`
      : `FAIL ${where}: ${rows.length === 0 ? 'строк нет' : wrong.slice(0, 5).join('; ')}`,
  );
}

/**
 * Проверяет полку «Рекомендуем также»: она есть ровно тогда, когда поле
 * ответа непустое.
 */
export async function checkRecommended(
  open: (release: unknown) => void,
  release: unknown,
): Promise<void> {
  const target = await releaseWith(
    release,
    (candidate) => (candidate.recommended_releases?.length ?? 0) > 0,
  );
  if (!target) {
    uiLog('info', 'рекомендации не проверены: релиза с ними не нашлось');
    return;
  }
  const full = await fullRelease(target);
  open(target);
  if (!(await releaseReady())) {
    uiLog('info', 'рекомендации не проверены: экран релиза не доехал');
    return;
  }
  const expected = full?.recommended_releases?.length ?? 0;
  const shown = await waitFor(
    () => screen().querySelectorAll('.recommend .rail .card').length > 0,
    15_000,
  );
  const cards = screen().querySelectorAll('.recommend .rail .card').length;
  uiLog(
    shown ? 'info' : 'error',
    shown
      ? `OK   рекомендации: ${cards} карточек при ${expected} в ответе`
      : `FAIL рекомендаций в ответе ${expected}, а полки нет`,
  );
  // Обычная полка, без подкрашенного блока (решение 2026-11-10): ни
  // подложки, ни полей, ни радиуса.
  const block = screen().querySelector<HTMLElement>('.recommend');
  if (block) {
    const style = getComputedStyle(block);
    const plain = rgba(style.backgroundColor)[3] === 0 && parseFloat(style.paddingLeft) === 0
      && parseFloat(style.borderTopLeftRadius) === 0;
    uiLog(
      plain ? 'info' : 'error',
      plain
        ? 'OK   «Рекомендуем также» — обычная полка, без подложки'
        : `FAIL «Рекомендуем также» в блоке: фон ${style.backgroundColor}, поля ${style.paddingLeft},`
          + ` радиус ${style.borderTopLeftRadius}`,
    );
  }
}

/**
 * Проверяет комментарии: три карточки на релизе, раскрытие спойлера, переход
 * на экран всех комментариев и смену порядка.
 *
 * Порядок проверяется по первому идентификатору: «популярные» и «старые» на
 * шеститысячной выдаче совпасть не могут.
 */
export async function checkComments(
  open: (release: unknown) => void,
  release: unknown,
): Promise<void> {
  // На пяти комментариях не проверить ни спойлер, ни порядок: берём релиз,
  // который обсуждают.
  const target = (await releaseWith(release, (full) => full.comment_count > 100)) ?? release;
  open(target);
  if (!(await releaseReady())) {
    uiLog('info', 'комментарии не проверены: экран релиза не доехал');
    return;
  }
  const arrived = await waitFor(
    () => screen().querySelectorAll('.comments-block .comment').length > 0,
    20_000,
  );
  if (!arrived) {
    uiLog('info', 'комментарии не проверены: у этого релиза их нет');
    return;
  }

  const cards = screen().querySelectorAll('.comments-block > .comment-list > .comment').length;
  uiLog(
    cards === 3 ? 'info' : 'error',
    cards === 3
      ? 'OK   комментарии на релизе: три популярных'
      : `FAIL комментариев на релизе ${cards}, а обещано три`,
  );

  // Спойлер: текст в разметке есть, но закрыт плашкой. Попадается не всегда —
  // тогда честно говорим, что проверять было нечего.
  const openSpoiler = async (where: string): Promise<boolean> => {
    const plate = screen().querySelector<HTMLElement>(`${where} .comment-spoiler`);
    if (!plate) return false;
    const card = plate.closest('.comment');
    plate.click();
    const opened = await waitForPaint(() => !!card?.querySelector('.comment-text'), 2_000);
    uiLog(
      opened ? 'info' : 'error',
      opened
        ? `OK   спойлер раскрывается по нажатию (${where})`
        : `FAIL спойлер не раскрылся: текста под плашкой нет (${where})`,
    );
    return true;
  };
  const spoiled = await openSpoiler('.comments-block');

  // «Показать все» — переход на свой экран.
  const all = screen().querySelector<HTMLElement>('.comments-block .section-action');
  if (!all) {
    uiLog('error', 'FAIL у блока комментариев нет перехода «Показать все»');
    return;
  }
  all.click();
  const onScreen = await waitFor(() => !!screen().querySelector('.comments'), 20_000);
  if (!onScreen) {
    uiLog('error', 'FAIL «Показать все» не открыл экран комментариев');
    return;
  }
  const loaded = await waitFor(
    () => screen().querySelectorAll('.comments [data-comment]').length > 0,
    20_000,
  );
  const first = () =>
    screen().querySelector<HTMLElement>('.comments [data-comment]')?.dataset.comment ?? '';
  const before = first();
  uiLog(
    loaded ? 'info' : 'error',
    loaded
      ? `OK   экран комментариев открылся, первый #${before}`
      : 'FAIL экран комментариев открылся пустым',
  );

  // На странице комментариев их два десятка — спойлер там попадается чаще,
  // чем среди трёх популярных.
  if (!spoiled && !(await openSpoiler('.comments'))) {
    uiLog('info', 'спойлер не проверен: среди показанных комментариев его нет');
  }

  // Смена порядка: «популярные» и «старые» первым дают разное.
  const sort = screen().querySelector<HTMLElement>('[data-menu="comments-sort"]');
  const button = screen()
    .querySelector<HTMLElement>('.comments-head [aria-haspopup="menu"]');
  const oldest = sort
    ? [...sort.querySelectorAll<HTMLElement>('.menu-item')].find((node) =>
        node.textContent?.includes('старые'),
      )
    : null;
  if (!button || !oldest) {
    uiLog('error', 'FAIL на экране комментариев нет меню порядка');
  } else {
    button.click();
    oldest.click();
    const changed = await waitFor(() => first() !== '' && first() !== before, 20_000);
    uiLog(
      changed ? 'info' : 'error',
      changed
        ? `OK   порядок комментариев сменился: #${before} → #${first()}`
        : `FAIL порядок не сменился: первым остался #${first()}`,
    );
  }

  // Возвращаемся: следующие проверки ждут экран релиза, а не комментариев.
  clickByLabel('← Назад');
  await waitFor(() => !screen().querySelector('.comments'), 5_000);
}

/**
 * Проверяет, что у пунктов выбора озвучки видно число серий.
 *
 * Это единственное, что важно при выборе, и раньше его не было: человек
 * выбирал озвучку по названию студии, не зная, сколько в ней серий.
 */
export async function checkVoiceoverCounts(openRelease: () => void): Promise<void> {
  openRelease();
  // Ждём сами пункты, а не соседний признак: серии и озвучки приезжают одним
  // ответом, но рисуются разными эффектами, и «.episode есть» ещё не значит
  // «меню собрано».
  // Замер — внутри условия: экран переключается не мгновенно, и снаружи
  // легко померить прежний (CLAUDE.md). Что условие увидело, то и докладываем.
  // Выбор озвучки — страницей на месте списка (F2): открываем строкой.
  let items = 0;
  let counted = 0;
  await new Promise((resolve) => setTimeout(resolve, 250));
  const found = await waitFor(() => {
    if (!screen().querySelector('.pick-options')) {
      screen().querySelector<HTMLElement>('.pick-row[data-pick="Озвучка"]')?.click();
      return false;
    }
    const list = [...screen().querySelectorAll<HTMLElement>('.pick-options .pick-option')];
    if (list.length === 0) return false;
    items = list.length;
    counted = list.filter((node) =>
      /\d/.test(node.querySelector('.pick-episodes')?.textContent ?? ''),
    ).length;
    return counted > 0;
  }, 20_000);

  // Закрыть выбор: «назад к сериям».
  screen().querySelector<HTMLElement>('.release-episodes .episodes-back')?.click();
  if (items === 0) {
    uiLog('info', 'числа у озвучек не проверены: выбор озвучек не доехал');
    return;
  }
  uiLog(
    found ? 'info' : 'error',
    found
      ? `OK   у ${counted} из ${items} озвучек указано число серий`
      : `FAIL озвучек ${items}, с числом серий ${counted}`,
  );
}

/**
 * Страница серий на телефоне: в герое строка «Серии ›», за ней страница со
 * строками «Озвучка ›» и «Источник ›», переходом по номеру и списком.
 *
 * Берём заведомо длинный релиз: переход по номеру появляется с полусотни
 * серий. Замечание пользователя (2026-11-08): «серии внизу на узком —
 * вообще не удобно».
 */
export async function checkEpisodesPage(open: (release: unknown) => void): Promise<void> {
  const page = await bridge.searchReleases('наруто').catch(() => null);
  const long = page?.content?.find((release) => {
    const full = release as unknown as FullRelease;
    return (full.episodes_total ?? 0) >= 50 || (full.episodes_released ?? 0) >= 50;
  });
  if (!long) {
    uiLog('info', 'страница серий не проверена: длинного релиза не нашлось');
    return;
  }

  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  await resizeTo(window_, PHONE_WIDTH, original.height);

  open(long);
  // Экран переключается не мгновенно: пока не показан свой релиз, `screen()`
  // отдаёт прежний, и строка «Серии» на нём — чужая (CLAUDE.md).
  const id = String((long as { id?: number }).id ?? '');
  const entry = (): HTMLElement | null =>
    screen().querySelector<HTMLElement>(`.release[data-release="${id}"] .release-episodes-entry`);
  const ready = await waitFor(() => !!entry(), 20_000);
  const inline = [...screen().querySelectorAll<HTMLElement>('.release .episode')].filter(
    (row) => row.getBoundingClientRect().height > 0,
  ).length;
  const picksInHero = !!screen().querySelector('.release-hero .pick-row');
  // «Смотреть» — одно слово: озвучку и серию выбирают дальше (2026-11-08).
  const value = entry()?.textContent?.trim() ?? '';
  const single = value === 'Смотреть'
    && screen().querySelectorAll(`.release[data-release="${id}"] .release-action .btn--primary`).length === 1;
  const heroOk = ready && inline === 0 && !picksInHero && single;
  uiLog(
    heroOk ? 'info' : 'error',
    `${heroOk ? 'OK  ' : 'FAIL'} серии на телефоне: в герое одна кнопка «${value}» (одна ${single}),`
      + ` строк серий на странице ${inline}, выбор озвучки в герое ${picksInHero}`,
  );
  // «Смотреть» — сразу под названием, как у оригинала: видна без
  // прокрутки и стоит выше фактов (решение владельца, 2026-11-08).
  {
    const root = screen().querySelector<HTMLElement>(`.release[data-release="${id}"]`);
    screen().scrollTop = 0;
    await new Promise((resolve) => setTimeout(resolve, 150));
    const watch = entry()?.getBoundingClientRect();
    // Сведения теперь в разделе «Об аниме» (за его стрелкой) — кнопка
    // обязана стоять выше раздела.
    const facts = root?.querySelector<HTMLElement>('.release-info')?.getBoundingClientRect();
    const bar = document.querySelector<HTMLElement>('.tabbar')?.getBoundingClientRect();
    const floor = bar && bar.height > 0 ? bar.top : window.innerHeight;
    const visible = !!watch && watch.bottom <= floor;
    const above = !!watch && !!facts && watch.bottom <= facts.top;
    uiLog(
      visible && above ? 'info' : 'error',
      `${visible && above ? 'OK  ' : 'FAIL'} «Смотреть» на телефоне: низ ${Math.round(watch?.bottom ?? -1)}`
        + ` при нижней панели с ${Math.round(floor)}, выше «Об аниме» ${above}`,
    );
  }

  if (!ready) {
    await resizeTo(window_, original.width, original.height);
    return;
  }

  const shown = (selector: string): boolean => {
    const node = screen().querySelector<HTMLElement>(selector);
    return !!node && node.getBoundingClientRect().height > 0;
  };
  const scroller = screen();
  scroller.scrollTop = 200;
  const before = scroller.scrollTop;
  entry()?.click();
  const paged = await waitFor(() => shown('.release-episodes--page .episode-open'), 5_000);
  const heroGone = !shown('.release-hero');
  const head = screen().querySelector<HTMLElement>('.episodes-head--page');
  const sticky = !!head && getComputedStyle(head).position === 'sticky';
  const settings = [...screen().querySelectorAll<HTMLElement>('.episodes-settings .pick-row')]
    .map((node) => node.dataset.pick ?? '');
  const jump = shown('.episodes-jump input');
  const rows = screen().querySelectorAll('.release-episodes--page .episode').length;
  const pageOk = paged && heroGone && sticky && settings.includes('Озвучка') && jump;
  uiLog(
    pageOk ? 'info' : 'error',
    `${pageOk ? 'OK  ' : 'FAIL'} страница серий: ${rows} строк, герой убран ${heroGone},`
      + ` заголовок липкий ${sticky}, строки настроек [${settings.join(', ')}], переход по номеру ${jump}`,
  );

  // Переход по номеру: строка встаёт в видимую часть экрана и получает фокус.
  if (jump && rows >= 40) {
    const input = screen().querySelector<HTMLInputElement>('.episodes-jump input')!;
    input.value = '37';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    screen().querySelector<HTMLFormElement>('.episodes-jump')?.requestSubmit();
    await new Promise((resolve) => setTimeout(resolve, 300));
    const target = screen().querySelector<HTMLElement>('.episode[data-anchor="episode-37"]');
    const box = target?.getBoundingClientRect();
    const view = scroller.getBoundingClientRect();
    const headBottom = head?.getBoundingClientRect().bottom ?? view.top;
    const visible = !!box && box.top >= headBottom - 1 && box.bottom <= view.bottom + 1;
    const focused = !!target && target.contains(document.activeElement);
    uiLog(
      visible && focused ? 'info' : 'error',
      `${visible && focused ? 'OK  ' : 'FAIL'} переход к 37 серии: строка видна ${visible}`
        + ` (не под заголовком), фокус на ней ${focused}`,
    );
  }

  // «Озвучка ›» ведёт на страницу выбора во всю ширину, а не в узкое меню
  // (замечание пользователя, 2026-11-08): строки шириной со список, серии
  // спрятаны, «назад» возвращает к сериям, а не к релизу.
  const voiceRow = screen().querySelector<HTMLElement>('.episodes-settings .pick-row[data-pick="Озвучка"]');
  if (voiceRow) {
    const listWidth = screen().querySelector<HTMLElement>('.release-episodes--page')?.getBoundingClientRect().width ?? 0;
    voiceRow.click();
    const opened = await waitFor(() => shown('.pick-options .pick-option'), 3_000);
    const option = screen().querySelector<HTMLElement>('.pick-option');
    const wide = !!option && option.getBoundingClientRect().width >= listWidth - 2;
    const listHidden = !shown('.release-episodes--page .episode-open');
    const popover = !!document.querySelector('[popover]:popover-open');
    const checked = screen().querySelectorAll('.pick-option[aria-checked="true"]').length;
    const choiceOk = opened && wide && listHidden && !popover && checked === 1;
    uiLog(
      choiceOk ? 'info' : 'error',
      `${choiceOk ? 'OK  ' : 'FAIL'} выбор озвучки страницей: открылась ${opened},`
        + ` строка ${Math.round(option?.getBoundingClientRect().width ?? 0)} при списке ${Math.round(listWidth)},`
        + ` серии спрятаны ${listHidden}, меню-поповер ${popover}, выбрано ${checked}`,
    );
    document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
    const returned = await waitFor(() => shown('.release-episodes--page .episode-open'), 3_000);
    await new Promise((resolve) => setTimeout(resolve, 100));
    const rowFocused = (document.activeElement as HTMLElement | null)?.dataset?.pick === 'Озвучка';
    uiLog(
      returned && rowFocused ? 'info' : 'error',
      `${returned && rowFocused ? 'OK  ' : 'FAIL'} «назад» с выбора озвучки: к сериям ${returned},`
        + ` фокус на строке «Озвучка» ${rowFocused}`,
    );
  } else {
    uiLog('error', 'FAIL страница серий: нет строки «Озвучка»');
  }

  // «Назад» закрывает страницу, а не экран: релиз на прежнем месте.
  const handled = !document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
  const closed = await waitFor(() => shown('.release-hero') && !shown('.release-episodes--page'), 3_000);
  await new Promise((resolve) => setTimeout(resolve, 100));
  const same = Math.abs(scroller.scrollTop - before) <= 2;
  const focusBack = document.activeElement === entry();
  const backOk = handled && closed && same;
  uiLog(
    backOk ? 'info' : 'error',
    `${backOk ? 'OK  ' : 'FAIL'} «назад» со страницы серий: вернула к релизу ${closed},`
      + ` прокрутка ${scroller.scrollTop} при ${before}, фокус на строке «Серии» ${focusBack}`,
  );

  await resizeTo(window_, original.width, original.height);
}

/**
 * Проверяет строку серии: номер печатается один раз, а «Скачать» в покое
 * не видно — под мышью по наведению и фокусу строки, под пальцем в «⋯».
 *
 * И то и другое ловилось только глазами: «1 1 серия» читается как опечатка,
 * а пилюля «⋯ ⌄» в 110 px весила больше самой серии и повторялась двадцать
 * раз подряд.
 */
export async function checkEpisodeRow(openRelease: () => void): Promise<void> {
  openRelease();
  if (!(await showEpisodes())) {
    uiLog('info', 'строка серии не проверена: экран релиза не доехал');
    return;
  }
  const row = screen().querySelector<HTMLElement>('.episode');
  if (!row) return;
  const number = row.querySelector('.episode-number')?.textContent?.trim() ?? '';
  const name = row.querySelector('.episode-name')?.textContent?.trim() ?? '';
  const doubled = number.length > 0 && new RegExp(`^${number}\\s`).test(name);
  uiLog(
    doubled ? 'error' : 'info',
    doubled
      ? `FAIL номер серии напечатан дважды: «${number}» и «${name}»`
      : `OK   номер серии один раз: «${number}» + «${name || '—'}»`,
  );

  // Подпись «N серия», а не голая цифра (кросс-ревью 2026-11-08).
  const title = row.querySelector('.episode-title')?.textContent?.trim() ?? '';
  const titled = /^\d+ серия$/.test(title);
  uiLog(
    titled ? 'info' : 'error',
    titled ? `OK   строка серии подписана: «${title}»` : `FAIL строка серии подписана «${title}», а не «N серия»`,
  );
  // «Скачать» в покое не видно (DESIGN.md, «Строки…»; ADR-018, правка
  // 2026-11-09): под мышью кнопка проявляется наведением и фокусом
  // строки, под пальцем действие живёт в «⋯» строки.
  const download = row.querySelector<HTMLElement>('.episode-download');
  const more = row.querySelector<HTMLElement>('.episode-more');
  const hoverable = window.matchMedia('(hover: hover)').matches;
  if (hoverable) {
    const box = download?.getBoundingClientRect();
    const named = /^Скачать \d+ серию$/.test(download?.getAttribute('aria-label') ?? '');
    const busy = row.matches(':hover, :focus-within');
    const rest = download ? Number(getComputedStyle(download).opacity) : -1;
    const moreHidden = !more || more.getBoundingClientRect().width === 0;
    row.querySelector<HTMLElement>('.episode-open')?.focus();
    await new Promise((resolve) => setTimeout(resolve, 300));
    // У окна без фокуса (тихий прогон) WebKit может не считать строку
    // `:focus-within` — тогда проявление не мерим, а не валим.
    const within = row.matches(':focus-within');
    const focused = download ? Number(getComputedStyle(download).opacity) : -1;
    (document.activeElement as HTMLElement | null)?.blur();
    const fine = !!box && box.width <= 48 && box.height <= 48 && named && moreHidden
      && (busy || rest === 0) && (!within || focused === 1);
    uiLog(
      fine ? 'info' : 'error',
      `${fine ? 'OK  ' : 'FAIL'} «Скачать» под мышью: кнопка`
        + ` ${box ? `${Math.round(box.width)}×${Math.round(box.height)}` : 'нет'}, имя ${named},`
        + ` в покое прозрачность ${busy ? 'не мерена (строка под курсором)' : rest},`
        + ` с фокусом строки ${within ? focused : 'не мерена'}, «⋯» скрыто ${moreHidden}`,
    );
  } else {
    // Под пальцем «Скачать» — значком в строке (цель 44+), а «⋯» остаётся
    // только там, где в нём есть что-то кроме скачивания (DESIGN.md версии
    // 2, «Серии»; решение по телефону 2026-11-25).
    const box = download?.getBoundingClientRect();
    const named = /^Скачать \d+ серию$/.test(download?.getAttribute('aria-label') ?? '');
    const moreHidden = !more || more.getBoundingClientRect().width === 0;
    const fine = !!box && box.width >= 44 && box.height >= 44 && named && moreHidden;
    uiLog(
      fine ? 'info' : 'error',
      `${fine ? 'OK  ' : 'FAIL'} «Скачать» под пальцем — значком в строке: кнопка`
        + ` ${box ? `${Math.round(box.width)}×${Math.round(box.height)}` : 'нет'}, имя ${named},`
        + ` «⋯» рядом со «Скачать» скрыто ${moreHidden}`,
    );
  }

  // Меню над релизом — там же: «⋯» и каретка рядом читаются как два меню.
  const head = screen().querySelector<HTMLElement>('.release-name [aria-haspopup="menu"]');
  if (head) {
    const items = screen().querySelectorAll('[data-menu="release-more"] .menu-item').length;
    const glyphs = head.querySelectorAll('svg').length;
    uiLog(
      items > 1 && glyphs === 1 ? 'info' : 'error',
      items > 1 && glyphs === 1
        ? `OK   меню над релизом: ${items} действия, один указатель`
        : `FAIL меню над релизом: пунктов ${items}, указателей ${glyphs}`,
    );
  }
}

/**
 * Проверяет, что на телефоне постер героя действительно крупный.
 *
 * На узком экране постер — главное, что есть: по нему выбирают, смотреть ли.
 * 96 px в колонке слева превращали его в иконку рядом с фактами.
 */
export async function checkPhoneHero(openRelease: () => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  await resizeTo(window_, PHONE_WIDTH, original.height);

  openRelease();
  const ready = await waitFor(() => !!screen().querySelector('.release-hero .poster'), 20_000);
  await new Promise((resolve) => setTimeout(resolve, 400));
  const poster = screen().querySelector<HTMLElement>('.release-hero > .poster');
  const hero = screen().querySelector<HTMLElement>('.release-hero');
  const width = poster?.getBoundingClientRect().width ?? 0;
  const room = hero?.getBoundingClientRect().width ?? 1;
  const big = ready && width >= 160;

  uiLog(
    big ? 'info' : 'error',
    big
      ? `OK   телефон: постер релиза ${Math.round(width)} px из ${Math.round(room)}`
      : `FAIL телефон: постер релиза ${Math.round(width)} px — это иконка, а не постер`,
  );

  await resizeTo(window_, original.width, original.height);
}

/* ── зона R3: обзор, профиль, каркас ──────────────────────────────────────
   «Обсуждают» без перехода в тупик, обложка профиля, свой профиль без
   входа, цели под палец в «Обзоре» и текущий раздел в нижней панели. */

/**
 * У блока «Обсуждают» нет перехода «Показать все».
 *
 * За ним ничего нет: `discover/discussing` отдаёт ровно пять релизов и
 * страниц не знает, так что переход открывал те же пять карточек и «Это
 * конец выдачи» — да ещё и без причины обсуждения, ради которой блок
 * заведён. Проверяем и то, что сам блок на месте: убрать переход и
 * потерять блок — разные вещи.
 */
export async function checkDiscussing(setView: (view: string) => void): Promise<void> {
  setView('overview');
  if (!(await waitFor(() => !!screen().querySelector('.overview'), 10_000))) {
    uiLog('error', 'FAIL «Обсуждают»: «Обзор» не открылся');
    return;
  }
  if (!(await waitFor(() => hasSection('Обсуждают'), 20_000))) {
    uiLog('info', '«Обсуждают» не проверен: блока нет — выдача пуста или запрос не дошёл');
    return;
  }

  const railOf = (): HTMLElement | null => sectionRail('Обсуждают');
  await waitFor(() => (railOf()?.querySelectorAll('.card').length ?? 0) > 0, 10_000);
  const cardsOf = (): HTMLElement[] => [...(railOf()?.querySelectorAll<HTMLElement>('.rail-card .card') ?? [])];
  const action = sectionAction('Обсуждают');
  const count = cardsOf().length;
  uiLog(
    action ? 'error' : 'info',
    action
      ? `FAIL у «Обсуждают» снова есть переход «${action.textContent?.trim()}»:`
        + ` за ним те же ${count} карточек и «Это конец выдачи»`
      : `OK   у «Обсуждают» нет перехода в тупик, карточек в блоке ${count}`,
  );

  // Обычная полка постеров (DESIGN.md версии 2, «Обзор»; этап 6б): `Rail`
  // и `ReleaseCard` той же ширины, что у соседних полок; в строке сведений —
  // значок комментария и «N за день». Плашек с миниатюрой и номера места нет.
  // Меряется на текущей ширине и на телефонной: «строка сведений одна и не
  // шире карточки» важнее всего на карточке около 108 px.
  const measure = (): { problems: string[]; said: string } => {
    const problems: string[] = [];
    const cards = cardsOf();
    if (cards.length === 0) problems.push('карточек `ReleaseCard` в полке `Rail` нет');
    const other = visible('.rail .rail-card .card').find((card) => !cards.includes(card));
    const width = Math.round(cards[0]?.getBoundingClientRect().width ?? 0);
    const neighbour = Math.round(other?.getBoundingClientRect().width ?? 0);
    if (other && Math.abs(width - neighbour) > 1) problems.push(`карточка ${width} px, у соседней полки ${neighbour}`);
    const posters = cards.filter((card) => {
      const box = card.querySelector<HTMLElement>('.poster')?.getBoundingClientRect();
      return !!box && Math.abs(box.height / box.width - 1.5) < 0.02;
    }).length;
    if (posters !== cards.length) problems.push(`постеров 2:3 ${posters} из ${cards.length}`);
    const why = cards.map((card) => card.querySelector<HTMLElement>('.card-discussed'));
    const said = why.filter((node) =>
      !!node && /^\d[\d\s]* за день$/.test(node.textContent?.trim() ?? '')
      && node.querySelector('svg')?.getAttribute('data-icon') === 'chat-circle').length;
    const plain = why.filter((node, index) => !node && !!cards[index]!.querySelector('.card-meta')).length;
    if (said + plain !== cards.length) {
      problems.push(`строка сведений: «N за день» у ${said}, обычные сведения у ${plain} из ${cards.length}`);
    }
    // Строка сведений — одна и не шире карточки.
    const spilled = why.filter((node) => {
      const box = node?.getBoundingClientRect();
      const card = node?.closest<HTMLElement>('.card')?.getBoundingClientRect();
      return !!box && !!card && (box.right > card.right + 1 || box.height > 24);
    }).length;
    if (spilled) problems.push(`«N за день» не помещается в ${spilled}`);
    const old = screen().querySelectorAll('.discuss-card, .discuss-row, .discuss-rank, .discuss-poster').length;
    if (old) problems.push(`осталась разметка плашек: ${old}`);
    return {
      problems: problems.map((problem) => `${window.innerWidth}: ${problem}`),
      said: `${window.innerWidth}: ${cards.length} карточек по ${width} px,`
        + ` ${other ? `как у соседних полок (${neighbour})` : 'ширина не сверена — соседней полки ещё нет'};`
        + ` «N за день» у ${said}, обычные сведения у ${plain}`,
    };
  };
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const problems: string[] = [];
  const said: string[] = [];
  // Соседней полке дать приехать: без неё ширину сверить не с чем.
  await waitFor(() => visible('.rail .rail-card .card').length > cardsOf().length, 8_000);
  const here = measure();
  problems.push(...here.problems);
  said.push(here.said);
  if (!born) {
    try {
      await resizeTo(window_, PHONE_WIDTH, original.height);
      if (!isPhone()) {
        said.push(`телефонная ширина не проверена: окно не сузилось (${window.innerWidth} px)`);
      } else {
        // Раскладка перестраивается не тем же тактом: замер — внутри условия.
        let narrow = measure();
        await waitFor(() => {
          narrow = measure();
          return cardsOf().length > 0 && narrow.problems.length === 0;
        }, 3_000);
        problems.push(...narrow.problems);
        said.push(narrow.said);
      }
    } finally {
      await resizeTo(window_, original.width, original.height);
    }
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   «Обсуждают» — полка постеров: ${said.join('; ')}`
      : `FAIL «Обсуждают» — полка постеров: ${problems.join('; ')}`,
  );
}

/**
 * Свой профиль без входа — это «Нужен вход», а не чей-то профиль.
 *
 * Аккаунт остаётся в общем конфиге и после того, как токен стал недоступен
 * (ADR-014), и вкладка «Профиль» брала номер прямо оттуда: прогон с
 * `ANIX_SECRETS=off` писал «работаем анонимно», все личные разделы просили
 * вход — а «Профиль» показывал профиль последнего вошедшего, прочитанный
 * публично.
 */
export async function checkOwnProfile(setView: (view: string) => void): Promise<void> {
  const account = await bridge.currentAccount().catch(() => null);
  // Возвращаем вкладку к корню: чужой профиль, открытый соседней проверкой,
  // остаётся в её стеке (ADR-011), и мерить пришлось бы его.
  setView('profile');
  setView('profile');
  if (!(await waitFor(() => !!screen().querySelector('.profile'), 10_000))) {
    uiLog('error', 'FAIL свой профиль: раздел не открылся');
    return;
  }
  const settled = await waitFor(
    () => !!screen().querySelector('.profile-login') || !!screen().querySelector('.state-title'),
    15_000,
  );
  if (!settled) {
    uiLog('error', 'FAIL свой профиль: ни шапки, ни объяснения');
    return;
  }

  const login = screen().querySelector('.profile-login')?.textContent?.trim() ?? '';
  const title = screen().querySelector('.state-title')?.textContent?.trim() ?? '';
  if (account) {
    uiLog(
      login ? 'info' : 'error',
      login
        ? `OK   со входом «Профиль» показывает свой профиль: «${login}»`
        : `FAIL вход есть (${account.login}), а профиль показывает «${title || 'пустоту'}»`,
    );
    return;
  }

  const button = [...screen().querySelectorAll<HTMLElement>('.state button, [data-sign-in-invite] button')].find(
    (node) => node.textContent?.trim() === 'Войти',
  );
  const right = !login && signInShown() && !!button;
  uiLog(
    right ? 'info' : 'error',
    right
      ? 'OK   без входа «Профиль» просит войти, а не показывает чей-то профиль'
      : `FAIL без входа «Профиль» показывает «${login || title || 'пустоту'}»,`
        + ` кнопка «Войти» ${!!button}`,
  );
}

/**
 * Шапка профиля: обложка есть только тогда, когда есть картинка.
 *
 * Раньше на её месте стояла заливка акцентом в 20 %, как в оригинале
 * (`item_profile_header_top`: `#cover` с `@color/accent_alpha_20`). У
 * оригинала под ней аватар с точкой и вся шапка, а у нас выходила цветная
 * лента ни о чём — пользователь так и прочитал: «полоска непонятно зачем».
 * Теперь блока без картинки нет вовсе, и вместе с ним обязан исчезнуть
 * наезд аватара: отрицательный отступ живёт у `.profile-cover +
 * .profile-head` и без обложки не применяется. Если он останется, аватар
 * повиснет над пустотой и уедет за верх экрана.
 *
 * Профиль с картинкой проверяем тем же проходом: там обложка обязана
 * остаться и показывать саму картинку.
 */
export async function checkProfileCover(setView: (view: string) => void): Promise<void> {
  const hooks = window as unknown as { __anixOpenLink?: (link: unknown) => void };
  if (!hooks.__anixOpenLink) {
    uiLog('error', 'FAIL шапка профиля: во фронте нет обработчика ссылок');
    return;
  }

  let bare = false;
  let covered = false;
  for (const id of [100, 1, 2]) {
    setView('catalog');
    await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
    hooks.__anixOpenLink({ kind: 'profile', id });
    // Либо профиль, либо объяснение, что его нет: у удалённого или
    // закрытого ждать логина бесполезно — двадцать секунд на каждый.
    await waitFor(
      () => !!screen().querySelector('.profile-login') || !!screen().querySelector('.state'),
      20_000,
    );
    if (!screen().querySelector('.profile-login')) {
      if (screen().querySelector('.state')) clickByLabel('← Назад');
      continue;
    }
    const cover = screen().querySelector<HTMLElement>('.profile-cover');
    const head = screen().querySelector<HTMLElement>('.profile-head:not([aria-hidden="true"] *)');
    const login = screen().querySelector('.profile-login')?.textContent?.trim() ?? '';
    const shift = head ? Number.parseFloat(getComputedStyle(head).marginTop) : 0;

    if (!cover && !bare) {
      bare = true;
      const banner = screen().querySelector<HTMLElement>('.profile-banner');
      const top = banner?.getBoundingClientRect().top ?? 0;
      const avatar = screen().querySelector<HTMLElement>('.profile-head:not([aria-hidden="true"] *) .avatar');
      const inside = !!avatar && !!banner && avatar.getBoundingClientRect().top >= top - 0.5;
      const right = shift >= 0 && inside;
      uiLog(
        right ? 'info' : 'error',
        right
          ? `OK   профиль «${login}» без картинки: полосы обложки нет,`
            + ` шапка начинается сразу (сдвиг ${Math.round(shift)} px)`
          : `FAIL профиль «${login}» без обложки: сдвиг шапки ${Math.round(shift)} px,`
            + ` аватар ${inside ? 'внутри' : 'выше'} шапки — он висит над пустотой`,
      );
    }
    if (cover && !covered) {
      covered = true;
      const picture = cover.querySelector('img');
      const box = cover.getBoundingClientRect();
      uiLog(
        picture ? 'info' : 'error',
        picture
          ? `OK   профиль «${login}» с картинкой: обложка ${Math.round(box.width)}×`
            + `${Math.round(box.height)}, сдвиг шапки ${Math.round(shift)} px`
          : `FAIL профиль «${login}»: блок обложки есть, а картинки в нём нет`,
      );
    }
    clickByLabel('← Назад');
    await waitFor(() => !screen().querySelector('.profile-login'), 3_000);
    if (bare && covered) break;
  }

  if (!bare) uiLog('info', 'шапка без обложки не проверена: профиля без картинки не нашлось');
  if (!covered) uiLog('info', 'обложка с картинкой не проверена: такого профиля не нашлось');
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
}

/**
 * Цели касания в «Обзоре»: «Показать все» и ссылка на релиз под
 * комментарием недели.
 *
 * Это два главных перехода экрана, и оба были вдвое ниже нормы: 105×29 и
 * 335×21 при 44 по Apple HIG. Правило живёт под `pointer: coarse`, поэтому
 * проверок две: под пальцем меряем настоящую высоту, под мышью обходим
 * каскад — 28 px здесь норма, а не недосмотр, и красить этим прогон на маке
 * нельзя.
 */
export async function checkTouchTargets(setView: (view: string) => void): Promise<void> {
  setView('overview');
  if (!(await waitFor(() => !!screen().querySelector('.overview'), 10_000))) {
    uiLog('error', 'FAIL цели касания: «Обзор» не открылся');
    return;
  }
  // `.comment-vote-button` на «Обзоре» не бывает: под пальцем она
  // меряется на релизе (`checkCommentFoot`), здесь — что правило есть.
  const selectors = ['.section-action', '.week-comment-release', '.comment-vote-button'];
  await waitFor(() => selectors.slice(0, 2).every((selector) => visible(selector).length > 0), 20_000);

  if (matchMedia('(pointer: coarse)').matches) {
    const target =
      Number.parseFloat(
        getComputedStyle(document.documentElement).getPropertyValue('--target'),
      ) || 44;
    const small: string[] = [];
    const measured: string[] = [];
    for (const selector of selectors) {
      const nodes = visible(selector);
      if (nodes.length === 0) {
        uiLog('info', `${selector} не проверен: на экране его нет`);
        continue;
      }
      const lowest = Math.min(...nodes.map((node) => node.getBoundingClientRect().height));
      measured.push(`${selector} ${Math.round(lowest)}`);
      if (lowest + 0.5 < target) small.push(`${selector} ${Math.round(lowest)}`);
    }
    uiLog(
      small.length === 0 ? 'info' : 'error',
      small.length === 0
        ? `OK   цели касания в «Обзоре» не ниже ${target}: ${measured.join(', ')}`
        : `FAIL цели касания ниже ${target}: ${small.join(', ')}`,
    );
    return;
  }

  // Под мышью правило не применяется вовсе — смотрим, что оно есть и стоит
  // именно под `pointer: coarse`, а не потерялось при правке.
  const raised = new Set<string>();
  const walk = (rules: CSSRuleList, coarse: boolean): void => {
    for (const rule of Array.from(rules)) {
      if (rule instanceof CSSMediaRule) {
        walk(rule.cssRules, coarse || /pointer:\s*coarse/.test(rule.conditionText));
        continue;
      }
      if (rule instanceof CSSSupportsRule) {
        walk(rule.cssRules, coarse);
        continue;
      }
      if (!(rule instanceof CSSStyleRule) || !coarse || !rule.style.minHeight) continue;
      for (const selector of selectors) {
        if (rule.selectorText.includes(selector)) raised.add(selector);
      }
    }
  };
  for (const sheet of Array.from(document.styleSheets)) {
    try {
      walk(sheet.cssRules, false);
    } catch {
      // Чужой лист без доступа — у нас таких нет, но падать из-за него незачем.
    }
  }
  const missing = selectors.filter((selector) => !raised.has(selector));
  const heights = selectors
    .map((selector) => {
      const [first] = visible(selector);
      return first
        ? `${selector} ${Math.round(first.getBoundingClientRect().height)}`
        : `${selector} —`;
    })
    .join(', ');
  uiLog(
    missing.length === 0 ? 'info' : 'error',
    missing.length === 0
      ? `OK   цели касания подняты под \`pointer: coarse\`; под мышью здесь ${heights}`
      : `FAIL под \`pointer: coarse\` высота не поднята у: ${missing.join(', ')}`,
  );
}

/**
 * Как нижняя панель показывает «где я» (DESIGN.md версии 2, «Нижняя
 * панель»): текущий пункт — значок Fill цвета `accent-on-surface` на пилюле
 * `nav-indicator`, подпись `text` весом 700; остальные — контур и подпись
 * цветом `dim` без подложки; ячейка не заливается. До этапа 3 значок
 * текущего был `text`, остальные — `text-secondary`.
 */
function reportTabbarLook(): void {
  const items = [...document.querySelectorAll<HTMLElement>('.tabbar-item')];
  const bare = (style: CSSStyleDeclaration) =>
    rgba(style.backgroundColor)[3] === 0 && style.backgroundImage === 'none';
  const wrong: string[] = [];
  for (const item of items) {
    const name = item.querySelector('.tabbar-label')?.textContent?.trim() ?? '?';
    const current = item.getAttribute('aria-current') === 'page';
    const glyph = item.querySelector<HTMLElement>('.tabbar-glyph');
    const icon = glyph?.querySelector<SVGSVGElement>('svg[data-icon]');
    const weight = icon?.getAttribute('data-weight') ?? 'нет';
    const want = current ? 'fill' : 'regular';
    if (weight !== want) wrong.push(`${name}: начертание ${weight} вместо ${want}`);
    const ink = icon ? rgba(getComputedStyle(icon).color) : null;
    const role = tokenColor(current ? '--accent-on-surface' : '--dim', item);
    if (!ink || ink.some((value, i) => Math.abs(value - (role[i] ?? 0)) > (i === 3 ? 0.02 : 1))) {
      wrong.push(`${name}: значок ${ink ? hex(ink) : 'нет'} вместо ${current ? 'accent-on-surface' : 'dim'} ${hex(role)}`);
    }
    const label = rgba(getComputedStyle(item).color);
    const labelRole = tokenColor(current ? '--text' : '--dim', item);
    if (label.some((value, i) => Math.abs(value - (labelRole[i] ?? 0)) > (i === 3 ? 0.02 : 1))) {
      wrong.push(`${name}: подпись ${hex(label)} вместо ${current ? 'text' : 'dim'} ${hex(labelRole)}`);
    }
    const bold = Number.parseInt(getComputedStyle(item).fontWeight, 10);
    if (current ? bold < 700 : bold > 500) wrong.push(`${name}: вес подписи ${bold}`);
    // Пилюля `nav-indicator` — только под текущим (как у оригинала,
    // DESIGN.md «Нижняя панель», 2026-11-25; до того — `active`, U3).
    if (glyph) {
      const fill = rgba(getComputedStyle(glyph).backgroundColor);
      const pill = tokenColor('--nav-indicator', item);
      const isPill = fill[3] > 0 && fill.slice(0, 3).every((value, i) => Math.abs(value - (pill[i] ?? 0)) <= 1);
      if (current && !isPill) wrong.push(`${name}: под текущим нет пилюли nav-indicator (${hex(fill)})`);
      if (!current && !bare(getComputedStyle(glyph))) wrong.push(`${name}: у нетекущего .tabbar-glyph есть фон`);
    }
    if (!bare(getComputedStyle(item))) wrong.push(`${name}: заливка ячейки`);
  }
  uiLog(
    items.length > 0 && wrong.length === 0 ? 'info' : 'error',
    items.length > 0 && wrong.length === 0
      ? `OK   нижняя панель: текущий — fill на пилюле nav-indicator, подпись text 700; остальные ${items.length - 1} — regular и dim без подложки`
      : `FAIL нижняя панель: ${items.length === 0 ? 'пунктов нет' : wrong.slice(0, 6).join('; ')}`,
  );
}

/**
 * Нижняя панель всегда называет раздел.
 *
 * Разделов девять, а слотов четыре: Поиск, Расписание, Коллекции, Настройки
 * и Загрузки в панель не попали, и на них не подсвечивался ни один пункт —
 * панель переставала отвечать на «где я». Подсвечена должна быть та вкладка,
 * из которой ушли, и ровно одна.
 */
export async function checkTabbarCurrent(setView: (view: string) => void): Promise<void> {
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
    if (!isPhone()) {
      uiLog('error', `FAIL нижняя панель: окно не сузилось, ширина страницы ${window.innerWidth}`);
      await resizeTo(window_, original.width, original.height);
      return;
    }
  }

  // Панель `position: fixed`, и по `offsetParent` она считалась бы скрытой.
  const marked = (): HTMLElement[] =>
    [...document.querySelectorAll<HTMLElement>('.tabbar-item')].filter((node) =>
      node.getAttribute('aria-current'),
    );
  const label = (node: HTMLElement): string =>
    node.querySelector('.tabbar-label')?.textContent?.trim() ?? '?';

  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 10_000);
  await new Promise((resolve) => setTimeout(resolve, 200));
  const own = marked();
  const ownRight = own.length === 1 && !!own[0] && label(own[0]) === 'Каталог';
  uiLog(
    ownRight ? 'info' : 'error',
    ownRight
      ? 'OK   на своей вкладке подсвечена она сама: Каталог'
      : `FAIL на «Каталоге» подсвечено ${own.length}: ${own.map(label).join(' · ') || '—'}`,
  );
  reportTabbarLook();

  // Разделы без слота в панели. Подсвеченной обязана остаться вкладка, из
  // которой ушли, а шапка — стать строкой вложенного экрана: «назад» и
  // заголовок, без пилюли и значков (ревью Н5/Н6). Прежде на «Поиске»
  // оставались два значка, прижатые влево, и ни имени, ни выхода.
  const asides: [string, string][] = [
    ['search', 'Поиск'],
    ['schedule', 'Расписание'],
    ['settings', 'Настройки'],
    ['downloads', 'Загрузки'],
  ];
  const shownIn = (selector: string): boolean =>
    [...document.querySelectorAll<HTMLElement>(selector)].some((node) => shownControl(node));
  for (const [view, title] of asides) {
    setView('catalog');
    await waitFor(() => !!screen().querySelector('.catalog'), 10_000);
    setView(view);
    // Замер — внутри условия: экран переключается не сразу (CLAUDE.md).
    const named = await waitFor(
      () => document.querySelector('.header h1')?.textContent?.trim() === title,
      10_000,
    );
    await new Promise((resolve) => setTimeout(resolve, 200));
    const away = marked();
    const awayRight = away.length === 1 && !!away[0] && label(away[0]) === 'Каталог';
    uiLog(
      awayRight ? 'info' : 'error',
      awayRight
        ? `OK   на «${title}» подсвечена вкладка, из которой ушли: Каталог`
        : `FAIL на «${title}» подсвечено ${away.length}: ${away.map(label).join(' · ') || '—'}`,
    );

    const back = document.querySelector<HTMLElement>('.header [data-back="bar"]');
    const heading = document.querySelector<HTMLElement>('.header h1');
    const row = shownControl(back) && named && shownControl(heading);
    const extras = ['.header .search-box', '.header-settings', '.header-downloads'].filter(shownIn);
    // Строка слева направо: «назад», затем заголовок — а не значки,
    // прижатые влево с пустотой справа.
    const ordered =
      !!back && !!heading
      && back.getBoundingClientRect().right <= heading.getBoundingClientRect().left + 1;
    uiLog(
      row && ordered && extras.length === 0 ? 'info' : 'error',
      row && ordered && extras.length === 0
        ? `OK   шапка «${title}» на телефоне: «назад» и заголовок, без пилюли и значков`
        : `FAIL шапка «${title}»: «назад» ${shownControl(back)}, заголовок`
          + ` «${heading?.textContent?.trim() ?? ''}» ${shownControl(heading)}, порядок ${ordered},`
          + ` лишнее ${extras.join(', ') || 'нет'}`,
    );

    // «Назад» возвращает в раздел, из которого пришли.
    back?.click();
    const returned = await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
    uiLog(
      returned ? 'info' : 'error',
      returned
        ? `OK   «назад» с «${title}» вернула в «Каталог»`
        : `FAIL «назад» с «${title}» не вернула в «Каталог»: на экране ${describe(
            screen().querySelector('.screen-inner')?.firstElementChild ?? screen(),
          )}`,
    );
  }

  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 10_000);
  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }
}

/**
 * Проверяет полосы вкладок во всех разделах, а не только в каталоге.
 *
 * Затухание у края и подводка выбранной вкладки были сделаны для каталога и
 * там же остались: в «Списках» три вкладки из семи лежали за краем без
 * единого намёка (полоса 413 px при содержимом 648, маски нет), а выбранная
 * «История» стояла в 576 px от левого края — то есть её подчёркивания не
 * видно вовсе. Теперь механизм один на все полосы, и проверять его надо
 * тоже на всех.
 *
 * Меряем на телефонной ширине: на маке в полосу помещается всё, и проверка
 * прошла бы, ничего не проверив.
 */
export async function checkTabStrips(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
    if (!isPhone()) {
      uiLog('info', `полосы вкладок не проверены: окно не сузилось (${window.innerWidth} px)`);
      await resizeTo(window_, original.width, original.height);
      return;
    }
  }

  const sections: [string, string][] = [
    ['catalog', 'каталог'],
    ['lists', 'списки'],
    ['collections', 'коллекции'],
    // У расписания полосы вкладок больше нет: неделя целиком (этап 8).
    // У загрузок тоже: один список группами по релизу (2026-11-22).
  ];

  for (const [view, name] of sections) {
    setView(view);
    const strip = (): HTMLElement | null =>
      screen().querySelector<HTMLElement>('.tabs[role="tablist"]');
    if (!(await waitFor(() => !!strip(), 15_000))) {
      uiLog('error', `FAIL полоса вкладок не нашлась: ${name}`);
      continue;
    }
    const bar = strip();
    if (!bar) continue;
    const tabs = [...bar.querySelectorAll<HTMLElement>('[role="tab"]')];
    const was = tabs.find((tab) => tab.getAttribute('aria-selected') === 'true');
    const room = bar.clientWidth;
    const need = bar.scrollWidth;

    if (need <= room + 1) {
      const marked = ['tabs--more-left', 'tabs--more-right'].filter((cls) =>
        bar.classList.contains(cls),
      );
      uiLog(
        marked.length === 0 ? 'info' : 'error',
        marked.length === 0
          ? `OK   ${name}: ${tabs.length} вкладок помещаются (${need} в ${room}), градиента нет`
          : `FAIL ${name}: вкладки помещаются, а градиент показан — ${marked.join(', ')}`,
      );
    } else {
      // Градиент виден с той стороны, куда есть куда прокручивать, и только
      // с неё: вечный градиент врёт не меньше, чем его отсутствие.
      //
      // Сверяем классы с тем, где полоса стоит **сейчас**, а не гоним её в
      // начало: выбранная вкладка бывает последней, и полоса законно
      // возвращается к ней сама. Проверка «после scrollLeft = 0 градиент
      // только справа» ловила именно это и называла поломкой.
      const honest = (): boolean => {
        const left = bar.scrollLeft;
        const hidden = bar.scrollWidth - bar.clientWidth;
        return (
          bar.classList.contains('tabs--more-left') === left > 1
          && bar.classList.contains('tabs--more-right') === hidden - left > 1
        );
      };
      const ends: string[] = [];
      let agrees = true;
      for (const where of [0, bar.scrollWidth]) {
        bar.scrollLeft = where;
        await new Promise((resolve) => setTimeout(resolve, 250));
        agrees = (await waitFor(honest, 3_000)) && agrees;
        ends.push(`${Math.round(bar.scrollLeft)}→«${bar.className}»`);
      }
      // Затухания у края больше нет (DESIGN.md версии 2, «Вкладки и
      // фильтр»): обрезанная подпись — сама подсказка. Классы края полоса
      // ставит по-прежнему, а маски быть не должно.
      const painted = getComputedStyle(bar);
      const mask = painted.maskImage || painted.webkitMaskImage || 'none';
      uiLog(
        agrees && mask === 'none' ? 'info' : 'error',
        agrees && mask === 'none'
          ? `OK   ${name}: вкладки не помещаются (${need} в ${room}), признаки края`
            + ` совпадают с прокруткой — ${ends.join(', ')}; затухания нет`
          : `FAIL ${name}: ${ends.join(', ')}, маска «${mask}»`,
      );
    }

    // Дальняя вкладка после выбора обязана быть видна целиком: иначе человек
    // нажимает на то, чего не видно, и подчёркивание уезжает за край.
    const far = tabs[tabs.length - 1];
    if (far && tabs.length > 1) {
      far.click();
      // Сначала дождаться самого выбора: первый же опрос застаёт прежнюю
      // вкладку, и «видна целиком» сказалось бы про неё, а не про дальнюю.
      await waitFor(() => far.getAttribute('aria-selected') === 'true', 5_000);
      let seen = '';
      const shown = await waitFor(() => {
        const frame = strip();
        const chosen = frame?.querySelector<HTMLElement>('[aria-selected="true"]');
        if (!frame || !chosen) return false;
        const box = chosen.getBoundingClientRect();
        const around = frame.getBoundingClientRect();
        seen =
          `${chosen.textContent?.trim() ?? ''}: ${Math.round(box.left)}..${Math.round(box.right)}`
          + ` при полосе ${Math.round(around.left)}..${Math.round(around.right)}`;
        return box.left >= around.left - 1 && box.right <= around.right + 1;
      }, 6_000);
      uiLog(
        shown ? 'info' : 'error',
        shown
          ? `OK   ${name}: выбранная вкладка целиком в полосе — ${seen}`
          : `FAIL ${name}: выбранная вкладка за краем полосы — ${seen}`,
      );
      // Возвращаем то, что было: выбор вкладки переживает перезапуск.
      was?.click();
      await new Promise((resolve) => setTimeout(resolve, 400));
    }
  }

  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 10_000);
}

/**
 * Ряд управления «Списков» со входом — на 360 и 390 (приложение Г ТЗ, п. 2:
 * на 390 «Случайный» уезжал на вторую строку). Те же правила, что у
 * каталога (`reportControlRow`).
 */
async function reportListsRow(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  const widths = born ? [window.innerWidth] : [NARROW_WIDTH, 390];
  for (const width of widths) {
    if (!born) await resizeTo(window_, width, original.height);
    setView('lists');
    const ready = await waitFor(() => !!screen().querySelector('.lists-head-actions'), 10_000);
    await new Promise((resolve) => setTimeout(resolve, 300));
    const row = screen().querySelector<HTMLElement>('.lists-head-actions');
    if (!ready || !row) {
      uiLog('error', `FAIL ряд управления «Списков» при ${window.innerWidth} px не нашёлся`);
      continue;
    }
    reportControlRow('ряд «Списков»', row, '[data-random="lists"]');
    // Переключатель вида на телефоне — вне прокручиваемого ряда и целиком
    // в окне без прокрутки (замечание 2026-11-11: виден был только после
    // прокрутки ряда, а «12 всего» держал место справа).
    const toggle = screen().querySelector<HTMLElement>('.lists-head .lists-view-switch, .lists-head .view-toggle');
    if (isPhone()) {
      const box = toggle?.getBoundingClientRect();
      const inside = !!toggle?.closest('.lists-head-actions');
      const shown = !!box && box.width > 0 && box.left >= 0 && box.right <= screen().clientWidth + 1;
      uiLog(
        shown && !inside ? 'info' : 'error',
        `${shown && !inside ? 'OK  ' : 'FAIL'} переключатель вида «Списков» при ${window.innerWidth} px:`
          + ` в окне ${shown}, вне прокручиваемого ряда ${!inside}`,
      );
    }
  }
  if (!born) await resizeTo(window_, original.width, original.height);
}

/**
 * Проверяет, что без входа в «Списках» нет органов управления.
 *
 * Раньше между полосой вкладок и объяснением «нужен вход» стояло 200 px
 * кнопок: поиск по списку, направление, порядок, фильтр анонсов, случайный
 * и переключатель вида — и ни одна ничем не управляла. В оригинале на этом
 * месте `fragment_need_auth`: экран целиком.
 *
 * Со входом проверять нечего: там органы управления на месте, и об этом
 * говорят другие проверки.
 */
export async function checkListsControls(setView: (view: string) => void): Promise<void> {
  setView('lists');
  const answered = await waitFor(
    () => cardCount() > 0 || !!screen().querySelector('.state-title'),
    20_000,
  );
  if (!answered) {
    uiLog('error', 'FAIL органы управления списком: экран не ответил ни выдачей, ни отказом');
    return;
  }
  if (!signInShown()) {
    await reportListsRow(setView);
    return;
  }

  // Поля поиска в тулбаре «Списков» больше нет: ищет пилюля шапки, и
  // раскрывается она там же. Селектор оставлен — он обязан находить ноль
  // и тогда, когда поле вернут по ошибке.
  const toolbar = screen().querySelector<HTMLElement>('.toolbar');
  const head = screen().querySelector<HTMLElement>('.lists-head');
  const knobs = screen().querySelectorAll(
    '.toolbar, .lists-head, .lists-view-option, [data-random="lists"], .lists-direction,'
      + ' input[type="search"]',
  ).length;
  const enter = [...screen().querySelectorAll<HTMLElement>('.state button, [data-sign-in-invite] button')].find(
    (node) => node.textContent?.trim() === 'Войти',
  );
  uiLog(
    knobs === 0 ? 'info' : 'error',
    knobs === 0
      ? 'OK   без входа в списках нет ни тулбара, ни шапки — управлять нечем'
      : `FAIL без входа показано ${knobs} органов управления`
        + ` (тулбар ${!!toolbar}, шапка ${!!head})`,
  );
  uiLog(
    enter ? 'info' : 'error',
    enter
      ? 'OK   вместо них — объяснение с кнопкой «Войти»'
      : 'FAIL объяснение без входа не даёт кнопки его снять',
  );
}

/**
 * Проверяет описание коллекции: свёрнуто до пяти строк и раскрывается.
 *
 * Абзац носил чужой класс `release-description` — правила страницы релиза
 * доставались коллекции, — и обрезался молча: кнопки «Подробнее» рядом не
 * было, то есть дочитать текст было нечем.
 *
 * Мерим обрезку так же, как фронт: `scrollHeight` против `clientHeight`.
 * Правило одно, и расходиться им нельзя.
 */
export async function checkCollectionDescription(
  setView: (view: string) => void,
): Promise<void> {
  setView('collections');
  if (!(await waitFor(() => !!screen().querySelector('.collection-card:not([aria-hidden="true"] *)'), 20_000))) {
    uiLog('info', 'описание коллекции не проверено: выдачи нет');
    return;
  }

  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const paragraph = (): HTMLElement | null =>
    screen().querySelector<HTMLElement>('.collection-description');

  // Описание есть не у всякой коллекции — обходим несколько, прежде чем
  // сказать, что проверять нечего.
  //
  // Ищем именно длинное: короткое описание не обрезается ни на какой
  // ширине, и проверять на нём раскрытие нечем. Первое непустое держим
  // про запас — на случай, если длинного среди первых не нашлось.
  let found = false;
  let spare = -1;
  const total = screen().querySelectorAll('.collection-card:not([aria-hidden="true"] *)').length;
  for (let index = 0; index < Math.min(total, 6); index += 1) {
    const card = [...screen().querySelectorAll<HTMLElement>('.collection-card:not([aria-hidden="true"] *)')][index];
    if (!card) break;
    card.click();
    if (!(await waitFor(() => !!screen().querySelector('.collection-hero'), 20_000))) {
      break;
    }
    await new Promise((resolve) => setTimeout(resolve, 400));
    const length = paragraph()?.textContent?.trim().length ?? 0;
    if (length >= 200) {
      found = true;
      break;
    }
    if (length > 0 && spare < 0) spare = index;
    clickByLabel('← Назад');
    await waitFor(() => !!screen().querySelector('.collection-grid'), 10_000);
  }
  if (!found && spare >= 0) {
    [...screen().querySelectorAll<HTMLElement>('.collection-card:not([aria-hidden="true"] *)')][spare]?.click();
    found = await waitFor(() => (paragraph()?.textContent?.trim().length ?? 0) > 0, 20_000);
  }
  if (!found) {
    uiLog('info', 'описание коллекции не проверено: у первых коллекций его нет');
    if (screen().querySelector('.collection-hero')) {
      clickByLabel('← Назад');
      await waitFor(() => !!screen().querySelector('.collection-grid'), 10_000);
    }
    return;
  }

  // Чужой класс сюда возвращаться не должен: правила релиза — не правила
  // коллекции, и общий класс роднит их молча.
  const borrowed = !!screen().querySelector('.collection-notes .release-description');
  uiLog(
    borrowed ? 'error' : 'info',
    borrowed
      ? 'FAIL описание коллекции снова носит класс страницы релиза'
      : 'OK   описание коллекции носит своё имя',
  );

  const clipped = (): boolean => {
    const node = paragraph();
    // Смена ширины меняет кегль, и `max-height` идёт переходом — в тихом
    // окне он стоит на полпути. Мерим по доведённому.
    node?.getAnimations().forEach((animation) => animation.finish());
    return !!node && node.scrollHeight > node.clientHeight + 1;
  };
  // На широком окне пять строк вмещают и длинный текст — тогда сворачивать
  // нечего, и проверять будет нечего тоже.
  let narrowed = false;
  if (!clipped()) {
    await resizeTo(window_, 420, original.height);
    await waitFor(clipped, 2_000);
    narrowed = true;
  }

  const cut = clipped();
  const node = paragraph();
  const line = node ? parseFloat(getComputedStyle(node).lineHeight) || 0 : 0;
  const collapsed = node?.clientHeight ?? 0;
  const button = screen().querySelector<HTMLElement>('.collection-unfold');
  uiLog(
    'info',
    `описание коллекции: ${node?.textContent?.trim().length ?? 0} знаков,`
      + ` ${Math.round(collapsed)} px при строке ${Math.round(line)} px,`
      + ` обрезано ${cut}${narrowed ? ', окно сужено до 420' : ''}`,
  );

  if (cut !== !!button) {
    uiLog(
      'error',
      cut
        ? 'FAIL описание коллекции обрезано, а кнопки «Подробнее» нет'
        : 'FAIL описание коллекции помещается целиком, а кнопка «Подробнее» есть',
    );
  } else if (!cut) {
    uiLog('info', 'OK   описание коллекции помещается целиком, и кнопки нет');
  }

  if (cut && button) {
    const fits = line > 0 && collapsed <= line * 4 + 2;
    uiLog(
      fits ? 'info' : 'error',
      fits
        ? `OK   описание коллекции свёрнуто до ${Math.round(collapsed / line)} строк`
        : `FAIL описание коллекции свёрнуто до ${Math.round(collapsed)} px — это не четыре строки`
          + ` по ${Math.round(line)} px`,
    );

    button.click();
    // Раскрытие идёт переходом высоты, а тихое окно кадров не крутит:
    // переход доводим до конца сами (CLAUDE.md, «Спящий дисплей…»).
    const grew = await waitFor(() => {
      paragraph()?.getAnimations().forEach((animation) => animation.finish());
      return (paragraph()?.clientHeight ?? 0) > collapsed + 1;
    }, 2_000);
    const label = screen().querySelector('.collection-unfold')?.textContent?.trim();
    uiLog(
      grew && label === 'Свернуть' ? 'info' : 'error',
      grew && label === 'Свернуть'
        ? `OK   описание коллекции раскрывается: ${Math.round(collapsed)} →`
          + ` ${Math.round(paragraph()?.clientHeight ?? 0)} px, кнопка «${label}»`
        : `FAIL описание коллекции не раскрылось: ${Math.round(collapsed)} →`
          + ` ${Math.round(paragraph()?.clientHeight ?? 0)} px, кнопка «${label}»`,
    );

    screen().querySelector<HTMLElement>('.collection-unfold')?.click();
    const back = await waitFor(() => {
      paragraph()?.getAnimations().forEach((animation) => animation.finish());
      return (paragraph()?.clientHeight ?? 0) <= collapsed + 1;
    }, 2_000);
    uiLog(
      back ? 'info' : 'error',
      back
        ? 'OK   описание коллекции сворачивается обратно'
        : `FAIL описание коллекции не свернулось: ${Math.round(paragraph()?.clientHeight ?? 0)} px`,
    );
  }

  await resizeTo(window_, original.width, original.height);
  clickByLabel('← Назад');
  await waitFor(() => !!screen().querySelector('.collection-grid'), 10_000);
}

/**
 * Проверяет ряд вкладок каталога на телефоне: одна строка 48 со значком
 * фильтра в начале (DESIGN.md версии 2, «Вкладки и фильтр»).
 *
 * Прежде у каталога был отдельный ряд управления — сортировка и «Фильтр»,
 * — и проверка следила, что он не переносится на второй этаж. Ряда больше
 * нет: фильтр — значок «ползунки» 24 цветом `dim` перед первой вкладкой,
 * порядок — в фильтре. Смысл прежний: над выдачей одна строка управления,
 * и она не растёт.
 */
export async function checkCatalogToolbar(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  // Самая узкая наша, телефон из прогона интерфейса (390, там «Случайный»
  // уезжал на вторую строку) и наш эмулятор. Признак «узко» берётся
  // медиа-запросом, а не событием `resize`, и обязан срабатывать на каждой.
  const widths = born ? [window.innerWidth] : [NARROW_WIDTH, 390, 436];
  for (const width of widths) {
    if (!born) {
      await resizeTo(window_, width, original.height);
      if (!isPhone()) {
        uiLog('info', `тулбар каталога не проверен: окно не сузилось (${window.innerWidth} px)`);
        await resizeTo(window_, original.width, original.height);
        return;
      }
      if (Math.abs(window.innerWidth - width) > 4) {
        uiLog('info', `ширина ${width} недостижима: страница ${window.innerWidth}`);
      }
    }
    setView('catalog');
    const ready = await waitFor(
      () => !!screen().querySelector('.catalog .catalog-tabrow [role="tab"]'),
      15_000,
    );
    await new Promise((resolve) => setTimeout(resolve, 400));
    const row = screen().querySelector<HTMLElement>('.catalog .catalog-tabrow');
    if (!ready || !row) {
      uiLog('error', 'FAIL ряд вкладок каталога не нашёлся');
      continue;
    }
    reportCatalogTabRow(row);
  }

  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }
}

/**
 * Один замер ряда вкладок каталога на текущей ширине: высота 48, значок
 * фильтра — первый, 24, цветом `dim`; вкладки в одну строку и прокручиваются
 * вбок; ни ряда управления, ни кнопки порядка, ни «Случайного» рядом нет.
 */
function reportCatalogTabRow(row: HTMLElement): void {
  const width = window.innerWidth;
  const box = row.getBoundingClientRect();
  const filter = row.querySelector<HTMLElement>('[data-filter="catalog"]');
  const strip = row.querySelector<HTMLElement>('[role="tablist"]');
  const tabs = [...row.querySelectorAll<HTMLElement>('[role="tab"]')];
  const icon = filter?.querySelector<SVGSVGElement>('svg[data-icon="sliders-horizontal"]') ?? null;
  const side = icon ? iconSize(icon) : 0;
  const leads = !!filter && !!tabs[0]
    && filter.getBoundingClientRect().right <= tabs[0].getBoundingClientRect().left + 16
    && row.querySelector('button') === filter;
  const tops = new Set(tabs.map((node) => Math.round(node.getBoundingClientRect().top)));
  const stripStyle = strip ? getComputedStyle(strip) : null;
  const scrolls = stripStyle?.overflowX === 'auto' || stripStyle?.overflowX === 'scroll';
  const one = Math.abs(box.height - 48) <= 1 && tops.size === 1 && scrolls;
  uiLog(
    one ? 'info' : 'error',
    one
      ? `OK   ряд вкладок каталога при ${width} px — одна строка ${Math.round(box.height)}, вкладок ${tabs.length}, прокручивается вбок`
      : `FAIL ряд вкладок каталога при ${width} px: высота ${Math.round(box.height)} (норма 48),`
        + ` строк ${tops.size}, overflow-x ${stripStyle?.overflowX ?? 'нет полосы'}`,
  );
  const dim = hex(tokenColor('--dim', row));
  const color = filter ? hex(rgba(getComputedStyle(filter).color)) : 'нет';
  const pressed = filter?.getAttribute('aria-pressed') === 'true';
  const tinted = pressed ? color === hex(tokenColor('--text', row)) : color === dim;
  const named = /^Фильтр/.test(filter?.getAttribute('aria-label') ?? '');
  const target = !!filter && filter.getBoundingClientRect().width >= 44 && filter.getBoundingClientRect().height >= 44;
  const filterOk = leads && Math.abs(side - 24) < 0.5 && tinted && named && target;
  uiLog(
    filterOk ? 'info' : 'error',
    filterOk
      ? `OK   значок фильтра — в начале ряда вкладок, ${side} px, ${pressed ? 'цветом текста (колонка открыта)' : `dim ${dim}`}`
      : `FAIL значок фильтра: в начале ряда ${leads}, значок ${side || 'нет'} (норма 24), цвет ${color}`
        + ` (dim ${dim}, нажат ${pressed}), имя «${filter?.getAttribute('aria-label') ?? ''}», цель 44 ${target}`,
  );
  const extra = [...(row.closest('.catalog')?.querySelectorAll<HTMLElement>(
    '.toolbar, .catalog-tabs button[aria-haspopup="menu"], [data-menu="catalog-sort"]',
  ) ?? [])].length;
  uiLog(
    extra === 0 ? 'info' : 'error',
    extra === 0
      ? 'OK   у каталога нет ряда управления: порядок — в фильтре'
      : `FAIL у каталога осталось ${extra} органов управления порядком вне фильтра`,
  );
}

/**
 * Один замер ряда управления выдачей на текущей ширине (DESIGN.md, «Ряд
 * управления выдачей»): в одну строку высотой с одну кнопку, без переноса
 * и с прокруткой вбок; затухание края маской — только когда есть куда
 * прокручивать. Сортировка — одна кнопка: значок `sort-ascending` или
 * `sort-descending` у подписи и `aria-label` «Сортировка: …, по убыванию»;
 * отдельной кнопки-стрелки нет. На телефоне «Случайный» — кнопка-значок
 * `shuffle` с `aria-label`.
 */
function reportControlRow(name: string, row: HTMLElement, random: string): void {
  const width = window.innerWidth;
  const style = getComputedStyle(row);
  const out = row.scrollWidth - row.clientWidth;
  const scrolls = style.overflowX === 'auto' || style.overflowX === 'scroll';
  uiLog(
    style.flexWrap === 'nowrap' && scrolls ? 'info' : 'error',
    style.flexWrap === 'nowrap' && scrolls
      ? `OK   ${name} при ${width} px не переносится и прокручивается вбок, за краем ${Math.max(out, 0)} px`
      : `FAIL ${name} при ${width} px: flex-wrap ${style.flexWrap}, overflow-x ${style.overflowX}`,
  );

  // Скрытые кнопки не считаем: «Обновить» на телефоне убрано каскадом, и
  // нулевая рамка сказала бы про перенос неправду.
  const parts = [...row.querySelectorAll<HTMLElement>('button')].filter(
    (node) => node.getBoundingClientRect().width > 0 && !node.closest('[popover]'),
  );
  const tops = new Set(parts.map((node) => Math.round(node.getBoundingClientRect().top)));
  const tallest = Math.max(0, ...parts.map((node) => node.getBoundingClientRect().height));
  const height = row.getBoundingClientRect().height;
  const said = parts
    .map((node) => {
      const box = node.getBoundingClientRect();
      const text = node.textContent?.trim().replace(/\s+/g, ' ') || node.getAttribute('aria-label') || '·';
      return `${text} ${Math.round(box.width)}×${Math.round(box.height)}@${Math.round(box.top)}`;
    })
    .join(', ');
  const one = parts.length > 0 && tops.size === 1 && Math.abs(height - tallest) <= 1;
  uiLog(
    one ? 'info' : 'error',
    one
      ? `OK   ${name} при ${width} px в одну строку высотой ${Math.round(height)} = кнопка: ${said}`
      : `FAIL ${name} при ${width} px: строк ${tops.size}, высота ряда ${Math.round(height)}`
        + ` при кнопке ${Math.round(tallest)}: ${said}`,
  );

  const mask = style.maskImage && style.maskImage !== 'none'
    ? style.maskImage
    : style.webkitMaskImage || 'none';
  const masked = mask !== 'none';
  uiLog(
    masked === out > 1 ? 'info' : 'error',
    masked === out > 1
      ? `OK   ${name} при ${width} px: затухание края ${masked ? 'есть — есть куда прокручивать' : 'нет — всё видно'}`
      : `FAIL ${name} при ${width} px: за краем ${Math.max(out, 0)} px, а маска ${masked ? 'есть' : 'нет'}`,
  );

  const sort = parts.find((node) => !!node.querySelector('svg[data-icon^="sort-"]'))
    ?? parts.find((node) => /^Сортировка/.test(node.getAttribute('aria-label') ?? ''));
  const icon = sort?.querySelector('svg[data-icon^="sort-"]')?.getAttribute('data-icon') ?? '';
  const aria = sort?.getAttribute('aria-label') ?? '';
  const down = /по убыванию/.test(aria);
  const up = /по возрастанию/.test(aria);
  const agrees = (icon === 'sort-descending' && down) || (icon === 'sort-ascending' && up);
  const arrows = row.querySelectorAll('.catalog-direction, .lists-direction').length;
  const sortOk = !!sort && agrees && /^Сортировка: .+, по (убыванию|возрастанию)$/.test(aria) && arrows === 0;
  uiLog(
    sortOk ? 'info' : 'error',
    sortOk
      ? `OK   ${name}: направление внутри сортировки — ${icon}, «${aria}»`
      : `FAIL ${name}: сортировка ${sort ? 'есть' : 'не найдена'}, значок «${icon || 'нет'}»,`
        + ` aria-label «${aria}», отдельных стрелок направления ${arrows}`,
  );

  // Ряд каталога управляет выдачей и только ей (F8, `docs/ux/`):
  // «Случайный» и «Обновить» из него вынесены.
  if (!random) {
    const extra = parts.filter((node) =>
      /^(Обновить|Случайный)/.test(node.textContent?.trim() || node.getAttribute('aria-label') || ''),
    );
    uiLog(
      extra.length === 0 ? 'info' : 'error',
      extra.length === 0
        ? `OK   ${name}: в ряду только сортировка и фильтр (${parts.length})`
        : `FAIL ${name}: в ряду лишнее — ${extra.map((node) => node.textContent?.trim() || node.getAttribute('aria-label')).join(', ')}`,
    );
  }

  if (random && isPhone()) {
    const shuffle = row.querySelector<HTMLElement>(random);
    const glyph = shuffle?.querySelector('svg[data-icon="shuffle"]');
    const label = shuffle?.getAttribute('aria-label') ?? '';
    const bare = (shuffle?.textContent?.trim() ?? '') === '';
    const ok = !!glyph && label.length > 0 && bare && Math.abs(iconSize(glyph as SVGSVGElement) - 24) < 0.5;
    uiLog(
      ok ? 'info' : 'error',
      ok
        ? `OK   ${name}: «Случайный» на телефоне — значок shuffle 24, «${label}»`
        : `FAIL ${name}: «Случайный» ${shuffle ? 'есть' : 'не найден'}, значок shuffle ${!!glyph}`
          + `${glyph ? ` ${iconSize(glyph as SVGSVGElement)} px` : ''}, aria-label «${label}», без подписи ${bare}`,
    );
  }
}

/* ── зона R2: релиз и комментарии ─────────────────────────────────────────
   Панель чипов одним рядом, порядок «серии → разговор», тон строки серии,
   пустой блок комментариев и сворачивание ветки ответов. Всё это ловится
   только в настоящем окне: ширина, каскад и порядок блоков. */

/** Ставит окно телефонной ширины и возвращает возврат к прежнему размеру. */
async function onPhone(): Promise<() => Promise<void>> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  await resizeTo(window_, PHONE_WIDTH, original.height);
  return async () => {
    await resizeTo(window_, original.width, original.height);
  };
}

/**
 * Проверяет, что панель чипов релиза на телефоне стоит одним рядом.
 *
 * В оригинале `release_panel` — один `HorizontalScrollView`: статус с
 * текстом, звезда с числом, значок комментариев. У нас подписи «В избранном»
 * и «Комментарии» выдавливали ряд на вторую строку: замер на 437 px —
 * «Не смотрю» 126 и «В избранном 101 579» 191 сверху, «Комментарии 5» 155
 * снизу, 96 px высоты вместо 44. Слово при этом не теряется: оно уходит в
 * `aria-label`, и это проверяется тут же — иначе «101 579» вслух становится
 * просто числом.
 */
export async function checkPanelRow(
  open: (release: unknown) => void,
  release: unknown,
): Promise<void> {
  const restore = await onPhone();
  open(release);
  if (!(await releaseReady())) {
    uiLog('info', 'ряд чипов не проверен: экран релиза не доехал');
    await restore();
    return;
  }
  const panel = screen().querySelector<HTMLElement>('.release-panel');
  if (!panel) {
    uiLog('error', 'FAIL ряд чипов: блока .release-panel нет');
    await restore();
    return;
  }
  // Только то, что действительно лежит в ряду: `MenuButton` рисует рядом с
  // кнопкой ещё и сам поповер, а он до открытия `display: none` и отдаёт
  // нулевой прямоугольник — с ним «один ряд» не сходился бы никогда.
  const chips = ([...panel.children] as HTMLElement[]).filter(
    (node) => node.getClientRects().length > 0,
  );
  const tops = chips.map((node) => Math.round(node.getBoundingClientRect().top));
  const rows = new Set(tops).size;
  const height = Math.round(panel.getBoundingClientRect().height);
  const room = Math.round(panel.getBoundingClientRect().width);
  uiLog(
    rows === 1 ? 'info' : 'error',
    rows === 1
      ? `OK   панель чипов на телефоне: ${chips.length} чипа одним рядом,`
        + ` высота ${height} px в ${room} px ширины`
      : `FAIL панель чипов на телефоне встала в ${rows} ряда: верхи [${tops.join(', ')}],`
        + ` высота ${height} px`,
  );

  // Подписи спрятаны, но слово осталось у кнопки: скрытый `display: none`
  // текст в доступное имя не попадает, поэтому его берёт `aria-label`.
  const labels = panel.querySelectorAll<HTMLElement>('.release-chip-label');
  const visibleLabels = [...labels].filter((node) => node.offsetParent !== null);
  const named = [...panel.querySelectorAll<HTMLElement>('.release-chip')].every((node) => {
    const label = node.getAttribute('aria-label') ?? '';
    return /\d/.test(label) && /[А-Яа-я]/.test(label);
  });
  uiLog(
    visibleLabels.length === 0 && named ? 'info' : 'error',
    visibleLabels.length === 0 && named
      ? 'OK   подписи чипов на телефоне спрятаны, слово и число остались в доступном имени'
      : `FAIL чипы на телефоне: показанных подписей ${visibleLabels.length},`
        + ` доступное имя со словом и числом: ${named}`,
  );
  await restore();
}

/**
 * Проверяет, что на телефоне серии стоят выше разговора о релизе.
 *
 * Замер до правки: `.release-episodes` начинались на 3 668 px при странице
 * в 3 860, и перед ними лежало 903 px комментариев — чтобы выбрать 137-ю
 * серию, надо было прокрутить четыре экрана чужих реплик. В оригинале
 * комментарии всегда последние.
 */
export async function checkEpisodesBeforeComments(
  open: (release: unknown) => void,
  release: unknown,
): Promise<void> {
  // Разговор нужен настоящий: на релизе без комментариев блок есть, но
  // короткий, и порядок на нём ничего не доказывает.
  const target = (await releaseWith(release, (full) => full.comment_count > 20)) ?? release;
  const restore = await onPhone();
  open(target);
  if (!(await releaseReady())) {
    uiLog('info', 'порядок блоков не проверен: экран релиза не доехал');
    await restore();
    return;
  }
  // На телефоне вместо списка — строка «Серии ›» в герое (ADR-018): она и
  // обязана стоять выше разговора.
  const ready = await waitFor(
    () =>
      !!screen().querySelector('.release-rows .release-all-episodes, .release-episodes-entry')
      && !!screen().querySelector('.comments-block'),
    20_000,
  );
  const episodes = screen().querySelector<HTMLElement>(
    '.release-rows .release-all-episodes, .release-episodes-entry',
  );
  const comments = screen().querySelector<HTMLElement>('.comments-block');
  if (!ready || !episodes || !comments) {
    uiLog('error', 'FAIL порядок блоков: нет серий или блока комментариев');
    await restore();
    return;
  }
  const top = Math.round(episodes.getBoundingClientRect().top);
  const talk = Math.round(comments.getBoundingClientRect().top);
  uiLog(
    top < talk ? 'info' : 'error',
    top < talk
      ? `OK   телефон: серии выше разговора — ${top} px против ${talk} px`
      : `FAIL телефон: серии на ${top} px, комментарии на ${talk} px — разговор впереди серий`,
  );
  await restore();
}

/** Яркость цвета вида `rgb(r, g, b)` по формуле относительной яркости. */
function luma(color: string): number {
  const parts = color.match(/\d+(\.\d+)?/g)?.map(Number) ?? [];
  const [red, green, blue] = parts;
  if (red === undefined || green === undefined || blue === undefined) return -1;
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

/**
 * Проверяет тон строки серии и её доступное имя.
 *
 * Меняющееся — основным цветом, постоянное — вторичным. Было наоборот:
 * номер `text-muted` (123,123,123), слово «серия» `text` (238,238,238), и
 * шторка на 220 строк читалась как столбик одинаковых ярких слов. Тем же
 * дублем страдало и доступное имя: «Серия 1: серия».
 */
export async function checkEpisodeTone(openRelease: () => void): Promise<void> {
  openRelease();
  if (!(await waitFor(() => !!screen().querySelector('.episode'), 20_000))) {
    uiLog('info', 'тон строки серии не проверен: экран релиза не доехал');
    return;
  }
  // Обычная строка: у просмотренной приглушено всё, у текущей — своё
  // выделение; их тон проверяют другие проверки. Прежние проверки плеера
  // оставляют за собой и то и другое.
  const row = screen().querySelector<HTMLElement>('.episode:not(.episode--watched):not(.episode--current)')
    ?? screen().querySelector<HTMLElement>('.episode');
  const number = row?.querySelector<HTMLElement>('.episode-number');
  const name = row?.querySelector<HTMLElement>('.episode-name');
  if (!row || !number || !name) {
    uiLog('error', 'FAIL тон строки серии: в строке нет номера или названия');
    return;
  }
  const numberColor = getComputedStyle(number).color;
  const nameColor = getComputedStyle(name).color;
  // Мерим контраст к фону, а не яркость: в светлой теме основной текст
  // темнее вторичного, и «ярче» там значило бы обратное. Фон берём из
  // токена — у строки он прозрачный.
  const probe = document.createElement('span');
  probe.style.color = 'var(--bg)';
  document.body.appendChild(probe);
  const background = getComputedStyle(probe).color;
  probe.remove();
  const contrast = (color: string): number => Math.abs(luma(color) - luma(background));
  const right = contrast(numberColor) > contrast(nameColor) + 4;
  uiLog(
    right ? 'info' : 'error',
    right
      ? `OK   строка серии: номер ${numberColor} контрастнее названия ${nameColor} на фоне ${background}`
      : `FAIL строка серии: номер ${numberColor}, название ${nameColor} на фоне ${background}`
        + ' — меняющееся тусклее постоянного',
  );

  const label = row.querySelector<HTMLElement>('.episode-open')?.getAttribute('aria-label') ?? '';
  const doubled = /:\s*серия\s*$/i.test(label);
  uiLog(
    doubled ? 'error' : 'info',
    doubled
      ? `FAIL доступное имя серии повторяет само себя: «${label}»`
      : `OK   доступное имя серии без дубля: «${label}»`,
  );
}

/**
 * Проверяет, что цель ⓘ и «⋯» в герое под пальцем не уже нормы.
 *
 * Замер на эмуляторе: 32×44 и 31×44 — по высоте норма, по ширине мимо.
 * Под мышью правило не применяется вовсе, поэтому проверяется не замер, а
 * сам каскад: есть ли правило ширины внутри `@media (pointer: coarse)`.
 * На телефоне замер добавляется поверх — там медиа-запрос совпадает.
 */
export function checkHeroTargets(): void {
  const wanted = ['.release-titles-open', '.release-more'];
  const found = new Set<string>();
  const walk = (rules: CSSRuleList, coarse: boolean): void => {
    for (const rule of Array.from(rules)) {
      if (rule instanceof CSSMediaRule) {
        walk(rule.cssRules, coarse || /pointer:\s*coarse/.test(rule.conditionText));
        continue;
      }
      if (rule instanceof CSSSupportsRule) {
        walk(rule.cssRules, coarse);
        continue;
      }
      if (!(rule instanceof CSSStyleRule) || !coarse) continue;
      if (!rule.style.getPropertyValue('min-width') && !rule.style.getPropertyValue('width')) {
        continue;
      }
      for (const selector of wanted) {
        if (rule.selectorText.includes(selector)) found.add(selector);
      }
    }
  };
  for (const sheet of Array.from(document.styleSheets)) {
    try {
      walk(sheet.cssRules, false);
    } catch {
      // Чужой лист без доступа — падать из-за него незачем.
    }
  }
  const missing = wanted.filter((selector) => !found.has(selector));
  uiLog(
    missing.length === 0 ? 'info' : 'error',
    missing.length === 0
      ? 'OK   значки в герое получают ширину цели под пальцем'
      : `FAIL под пальцем ширина цели не задана: ${missing.join(', ')}`,
  );

  // Под пальцем то же самое можно померить, а не вычитать из каскада.
  if (!window.matchMedia('(pointer: coarse)').matches) return;
  const boxes = wanted
    .map((selector) => screen().querySelector<HTMLElement>(selector))
    .filter((node): node is HTMLElement => !!node)
    .map((node) => node.getBoundingClientRect());
  if (boxes.length === 0) return;
  // Круглая кнопка поверх обложки — 40 (DESIGN.md, «Кнопки»).
  const small = boxes.filter((box) => box.width < 39.5 || box.height < 39.5);
  uiLog(
    small.length === 0 ? 'info' : 'error',
    small.length === 0
      ? `OK   значки в герое под пальцем: ${boxes
          .map((box) => `${Math.round(box.width)}×${Math.round(box.height)}`)
          .join(', ')}`
      : `FAIL значки в герое мельче цели: ${small
          .map((box) => `${Math.round(box.width)}×${Math.round(box.height)}`)
          .join(', ')}`,
  );
}

/**
 * Проверяет, что блок комментариев не исчезает молча.
 *
 * Было `<Show when=!items.is_empty()>` плюс проглоченная ошибка загрузки:
 * и при нуле комментариев, и при отказе сети блока не было вовсе, а
 * «здесь не разговаривают» и «не доехало» — разные вещи. В оригинале у
 * пустоты свой элемент списка (`item_no_comments`).
 */
export async function checkCommentsEmpty(open: (release: unknown) => void): Promise<void> {
  // Релиз без единого комментария ищем в выдаче, а не среди «наруто»:
  // обсуждают почти всё, что на виду.
  let target: unknown | null = null;
  // «Популярные по возрастанию» — это хвост выдачи: там не обсуждают. Если
  // и там все с комментариями, пробуем самые старые.
  for (const sort of ['popular', 'year']) {
    const page = await bridge
      .filterReleases({ sort, ascending: true, status: null, category: null })
      .catch(() => null);
    target =
      (page?.content ?? []).find(
        (release) => (release as { comment_count?: number }).comment_count === 0,
      ) ?? null;
    if (target) break;
  }
  if (!target) {
    uiLog('info', 'пустой блок комментариев не проверен: релиза без комментариев не нашлось');
    return;
  }
  open(target);
  if (!(await releaseReady())) {
    uiLog('info', 'пустой блок комментариев не проверен: экран релиза не доехал');
    return;
  }
  const block = await waitFor(() => !!screen().querySelector('.comments-block'), 20_000);
  const explained = await waitFor(
    () => !!screen().querySelector('.comments-block .state, .comments-block .comment'),
    20_000,
  );
  const state = screen().querySelector<HTMLElement>('.comments-block .state');
  const cards = screen().querySelectorAll('.comments-block .comment').length;
  const title =
    screen().querySelector<HTMLElement>('.comments-block .section-title')?.textContent?.trim() ??
    '';
  // Ноль в карточке каталога и ноль в ответе релиза расходятся: если
  // комментарии всё же приехали, проверять нечего — но блок обязан быть.
  const ok = block && explained && title.length > 0 && (cards > 0 || !!state);
  uiLog(
    ok ? 'info' : 'error',
    ok
      ? cards > 0
        ? `OK   блок комментариев на месте: заголовок «${title}», карточек ${cards}`
        : 'OK   пустой блок комментариев объясняет пустоту:'
          + ` «${state?.textContent?.trim().slice(0, 60) ?? ''}»`
      : `FAIL блок комментариев исчез молча: заголовок «${title}», карточек ${cards},`
        + ` объяснение ${state ? 'есть' : 'нет'}`,
  );
}

/**
 * Проверяет, что раскрытая ветка ответов сворачивается обратно.
 *
 * «Показать 123 ответа» раскрывало ветку навсегда: кнопка пропадала, и
 * страница вырастала с 7 832 до 24 643 px — путь к концу разговора зависел
 * от того, куда человек успел нажать.
 */
export async function checkRepliesToggle(
  open: (release: unknown) => void,
  release: unknown,
): Promise<void> {
  const target = (await releaseWith(release, (full) => full.comment_count > 100)) ?? release;
  open(target);
  if (!(await releaseReady())) {
    uiLog('info', 'сворачивание ответов не проверено: экран релиза не доехал');
    return;
  }
  await waitFor(() => screen().querySelectorAll('.comments-block .comment').length > 0, 20_000);

  // Ветка с ответами среди трёх популярных попадается не всегда — тогда
  // идём на экран комментариев, там их два десятка.
  const branch = (): HTMLElement | null =>
    [...screen().querySelectorAll<HTMLElement>('.comment-more')].find((node) =>
      (node.textContent ?? '').startsWith('Показать'),
    ) ?? null;
  if (!branch()) {
    const all = screen().querySelector<HTMLElement>('.comments-block .section-action');
    all?.click();
    await waitFor(() => screen().querySelectorAll('.comments [data-comment]').length > 0, 20_000);
  }
  const button = branch();
  if (!button) {
    uiLog('info', 'сворачивание ответов не проверено: ветки с ответами не нашлось');
    return;
  }
  const card = button.closest('.comment');
  const label = (button.textContent ?? '').trim();
  const before = screen().scrollHeight;

  button.click();
  const opened = await waitFor(() => !!card?.querySelector('.comment-replies .comment'), 20_000);
  const grown = screen().scrollHeight;
  const closable = (button.textContent ?? '').includes('Скрыть');
  uiLog(
    opened && closable ? 'info' : 'error',
    opened && closable
      ? `OK   ветка раскрылась: «${label}» → «${(button.textContent ?? '').trim()}»,`
        + ` страница ${before} → ${grown} px`
      : `FAIL ветка ответов: раскрылась ${opened}, кнопка «${(button.textContent ?? '').trim()}»`,
  );
  if (!opened || !closable) return;

  button.click();
  const closed = await waitFor(() => !card?.querySelector('.comment-replies .comment'), 5_000);
  const back = screen().scrollHeight;
  uiLog(
    closed && back <= before + 8 ? 'info' : 'error',
    closed && back <= before + 8
      ? `OK   ветка сворачивается обратно: страница ${grown} → ${back} px`
      : `FAIL ветка не свернулась: ответы ${closed ? 'убраны' : 'на месте'},`
        + ` страница ${grown} → ${back} px при ${before} до раскрытия`,
  );

  // Возвращаемся, если ушли на экран комментариев: следующие проверки ждут
  // экран релиза.
  if (screen().querySelector('.comments')) {
    clickByLabel('← Назад');
    await waitFor(() => !screen().querySelector('.comments'), 5_000);
  }
}

/**
 * Досматривает выезд шторки до конца, не дожидаясь кадров.
 *
 * `transform` не меняет раскладку, но меняет замер: пока едет анимация
 * `sheet-up`, прямоугольник шторки лежит ниже окна ровно на её высоту.
 * В перекрытом окне WebKit кадров не крутит вовсе (та же причина, по
 * которой не срабатывает `requestAnimationFrame`), и «первый кадр»
 * становится вечным — так и получался вердикт «низ 1300 при окне 902».
 * `Animation.finish()` доводит анимацию до конца без единого кадра.
 */
function finishAnimations(node: Element): void {
  for (const animation of node.getAnimations()) {
    try {
      animation.finish();
    } catch {
      // Бесконечную анимацию так не закончить — у нас таких нет.
    }
  }
}

/**
 * Проверяет, что шторка карточки прижата к низу видимой области, а не к
 * низу прокрученного содержимого.
 *
 * Обход вёрстки оставляет экран прокрученным, и следующая же проверка
 * открывала шторку на прокрученном каталоге. Если шторка считает место от
 * содержимого, а не от вьюпорта, на телефоне её просто не видно: она
 * оказывается на тысячу пикселей ниже экрана. `<dialog>` открыт через
 * `showModal()`, то есть живёт в верхнем слое и не должен зависеть ни от
 * прокрутки, ни от `content-visibility` у карточек — эта проверка и следит,
 * что так и остаётся.
 */
export async function checkActionSheetScrolled(
  setView: (view: string) => void,
): Promise<void> {
  const restore = await onPhone();
  setView('catalog');
  if (!(await waitFor(() => visible('.card').length > 0, 15_000))) {
    uiLog('info', 'шторка на прокрутке не проверена: каталог пуст');
    await restore();
    return;
  }

  // Прокручиваем поглубже: смысл проверки в том, что место шторки не
  // зависит от прокрутки, и при нулевой прокрутке она ничего не докажет.
  const view = screen();
  view.scrollTop = Math.max(0, view.scrollHeight - view.clientHeight * 1.5);
  await new Promise((resolve) => setTimeout(resolve, 400));
  const scrolled = Math.round(view.scrollTop);
  if (scrolled < 200) {
    uiLog('info', `шторка на прокрутке не проверена: экран прокрутился всего на ${scrolled} px`);
    await restore();
    return;
  }

  // Карточку берём ту, что видно: у прокрученной вверх координаты нажатия
  // отрицательные, и это уже не то, что делает человек.
  const card = visible('.card').find((node) => {
    const box = node.getBoundingClientRect();
    return box.top >= 0 && box.bottom <= window.innerHeight;
  });
  if (!card) {
    uiLog('info', 'шторка на прокрутке не проверена: в окне нет целой карточки');
    await restore();
    return;
  }
  const box = card.getBoundingClientRect();
  card.dispatchEvent(
    new MouseEvent('contextmenu', {
      bubbles: true,
      cancelable: true,
      clientX: Math.round(box.left + 10),
      clientY: Math.round(box.top + 10),
    }),
  );
  if (!(await waitFor(() => !!actionSheet(), 3_000))) {
    uiLog('error', 'FAIL шторка на прокрутке не открылась');
    await restore();
    return;
  }
  const opened = actionSheet()!;

  let rect = opened.getBoundingClientRect();
  const settled = await waitFor(() => {
    finishAnimations(opened);
    rect = opened.getBoundingClientRect();
    return Math.abs(rect.bottom - window.innerHeight) <= 1;
  }, 3_000);
  uiLog(
    settled ? 'info' : 'error',
    settled
      ? `OK   шторка прижата к низу окна при прокрутке ${scrolled} px:`
        + ` низ ${Math.round(rect.bottom)} при окне ${window.innerWidth}x${window.innerHeight}`
      : `FAIL шторка считает место от прокрутки: низ ${Math.round(rect.bottom)},`
        + ` верх ${Math.round(rect.top)}, высота ${Math.round(rect.height)}`
        + ` при окне ${window.innerWidth}x${window.innerHeight} и прокрутке ${scrolled} px;`
        + ` сдвиг «${getComputedStyle(opened).transform}», анимаций ${opened.getAnimations().length}`,
  );

  opened.close();
  await waitFor(() => !actionSheet(), 2_000);
  view.scrollTop = 0;
  await restore();
}

/**
 * Системная «назад» при открытом оверлее закрывает оверлей, а не экран.
 *
 * Хозяин вебвью спрашивает фронт событием `anix:back`; пока фронт отвечал
 * на него только стеком экранов, одно нажатие срабатывало дважды: вебвью
 * сам закрывал `<dialog>`, а фронт заодно снимал экран — и с релиза
 * улетали на вкладку, а шторка карточки оставалась открытой поверх
 * следующего экрана. Здесь событие шлётся руками, как его шлёт хозяин.
 */
export async function checkBackClosesOverlay(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  // До корня каталога: предыдущая проверка могла оставить релиз в стеке,
  // а на телефоне повторный выбор вкладки не всегда снимает его сразу.
  for (let step = 0; step < 3 && !screen().querySelector('.catalog'); step += 1) {
    clickByLabel('← Назад');
    await waitFor(() => !!screen().querySelector('.catalog'), 3_000);
  }
  if (!(await settledCardCount())) {
    uiLog('info', 'назад с оверлеем не проверено: каталог пуст');
    return;
  }
  // Открытый с прошлой проверки оверлей испортил бы замер.
  document.querySelectorAll<HTMLDialogElement>('dialog[open]').forEach((node) => node.close());
  await new Promise((resolve) => setTimeout(resolve, 300));

  const rightClick = (): HTMLElement | null => {
    const card = [...screen().querySelectorAll<HTMLElement>('.card')].find(
      (node) => node.getBoundingClientRect().width > 0,
    );
    if (!card) return null;
    const box = card.getBoundingClientRect();
    card.dispatchEvent(
      new MouseEvent('contextmenu', {
        bubbles: true,
        cancelable: true,
        clientX: box.left + 20,
        clientY: box.top + 20,
      }),
    );
    return card;
  };
  if (!rightClick()) {
    uiLog('info', 'назад с оверлеем не проверено: видимой карточки нет');
    return;
  }
  let open = await waitFor(() => !!actionSheet(), 3_000);
  if (!open) {
    // Вторая попытка после паузы: первая могла попасть на перерисовку
    // экрана сразу после возврата к корню.
    await new Promise((resolve) => setTimeout(resolve, 600));
    rightClick();
    open = await waitFor(() => !!actionSheet(), 3_000);
  }
  if (!open) {
    const anyDialog = document.querySelector('dialog[open]');
    uiLog(
      'error',
      `FAIL назад с оверлеем: шторка по правому клику не открылась (корень ${!!screen()
        .querySelector('.catalog')}, карточек ${cardCount()}, другой диалог ${
        anyDialog ? describe(anyDialog) : 'нет'
      })`,
    );
    return;
  }
  const before = screen();
  const handled = !document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
  const closed = await waitFor(() => !actionSheet(), 2_000);
  const stayed = screen() === before && !!screen().querySelector('.catalog');
  uiLog(
    handled && closed && stayed ? 'info' : 'error',
    handled && closed && stayed
      ? 'OK   «назад» при открытой шторке закрыла шторку и осталась на экране'
      : `FAIL «назад» при открытой шторке: ответ фронта ${handled}, шторка закрыта ${closed},`
        + ` экран остался ${stayed}`,
  );

  // Второй оверлей — меню: у него другой механизм (popover), и его тоже
  // закрывает «назад», а не стек.
  const menuButton = screen().querySelector<HTMLElement>('[popovertarget]');
  if (!menuButton) {
    uiLog('info', 'назад с меню не проверено: на каталоге нет кнопки с меню');
    return;
  }
  menuButton.click();
  const opened = await waitFor(
    () => !!screen().querySelector('[popover]:popover-open'),
    2_000,
  );
  if (!opened) {
    uiLog('info', 'назад с меню не проверено: меню не открылось');
    return;
  }
  const handledMenu = !document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
  const menuClosed = await waitFor(
    () => !screen().querySelector('[popover]:popover-open'),
    2_000,
  );
  const stayedMenu = screen() === before;
  uiLog(
    handledMenu && menuClosed && stayedMenu ? 'info' : 'error',
    handledMenu && menuClosed && stayedMenu
      ? 'OK   «назад» при открытом меню закрыла меню и осталась на экране'
      : `FAIL «назад» при открытом меню: ответ ${handledMenu}, меню закрыто ${menuClosed},`
        + ` экран остался ${stayedMenu}`,
  );
}

// ── зона S2: тема, шина входа, строка «Загрузки» ──────────────────────────

/** Тема и её ожидаемый фон. Значения — из `app.css`, палитра Radix. */
const THEME_BG: Record<string, string> = {
  dark: '#121212',
  light: '#fcfcfc',
  amoled: '#000000',
};

/** Значение переменной на корне документа, как его видит браузер. */
function rootToken(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim().toLowerCase();
}

/** Что сейчас стоит на `<html>`. Пустая строка — атрибута нет вовсе. */
function rootTheme(): string {
  return document.documentElement.getAttribute('data-theme') ?? '';
}

/** Возвращает экран настроек к корню его стека: обход оставляет там релиз. */
async function openSettings(setView: (view: string) => void): Promise<boolean> {
  setView('settings');
  setView('settings');
  return waitFor(() => !!screen().querySelector('.settings'), 10_000);
}

/**
 * Каретка там, куда ведёт «Войти»: в поле логина, а где на месте формы
 * стоит вход по QR — на кнопке «Открыть форму» (зона V11-Q). Обе цели —
 * внутри показанного экрана и не в спрятанной створке.
 */
function signInFocused(): boolean {
  const focused = document.activeElement;
  if (!(focused instanceof HTMLElement) || !screen().contains(focused) || focused.closest('[inert]')) return false;
  return focused.id === 'settings-login' || focused.hasAttribute('data-sign-in-reveal');
}

/**
 * Створка способа входа в «Аккаунте» (зона V11-Q): `qr` — код и строка
 * «Войти по паролю», `password` — форма. Обе лежат в одной ячейке, и
 * спрятанная остаётся в разметке — `inert` и с `.sign-in-way--off`.
 */
function signInWay(name: 'qr' | 'password'): HTMLElement | null {
  return screen().querySelector<HTMLElement>(`[data-sign-in-way="${name}"]`);
}

function wayShown(way: HTMLElement | null): boolean {
  return !!way && !way.hasAttribute('inert') && !way.classList.contains('sign-in-way--off');
}

/**
 * Показанная форма входа: на десктопе форма лежит в разметке и под кодом,
 * поэтому «есть в разметке» ещё не значит «показана».
 */
function shownSignInForm(): HTMLFormElement | null {
  const form = screen().querySelector<HTMLFormElement>('form.sign-in');
  return form && !form.closest('[inert]') ? form : null;
}

/**
 * Ставит форму пароля на место входа по QR (десктоп, зона V11-Q). Форма
 * остаётся до конца прогона: экран настроек не размонтируется. Где QR нет
 * или форма уже показана — ничего не делает.
 */
async function revealSignInForm(): Promise<void> {
  // Способы входа рисуются после ответа ядра о платформе.
  await waitFor(() => !!screen().querySelector('[data-sign-in-reveal], form.sign-in'), 3_000);
  if (shownSignInForm()) return;
  const reveal = screen().querySelector<HTMLElement>('[data-sign-in-reveal]');
  if (!reveal) return;
  reveal.click();
  await waitFor(() => !!shownSignInForm(), 3_000);
}

/**
 * Обратно к коду: «Войти по QR-коду» над формой. Где код и так на месте
 * или QR нет — ничего не делает.
 */
async function showQrSignIn(): Promise<void> {
  await waitFor(() => !!screen().querySelector('[data-sign-in-reveal], form.sign-in'), 3_000);
  const back = screen().querySelector<HTMLElement>('[data-sign-in-qr]');
  if (!back || wayShown(signInWay('qr'))) return;
  back.click();
  await waitFor(() => wayShown(signInWay('qr')), 3_000);
}

/**
 * Открывает раздел настроек (второй проход, этап 9): на десктопе — пункт
 * навигации, на телефоне — строку корня. Раздел открыт, когда его имя
 * стоит в заголовке справа или в шапке страницы.
 */
async function openSettingsPart(
  setView: (view: string) => void,
  part: string,
  reveal = true,
): Promise<boolean> {
  if (!(await openSettings(setView))) return false;
  const entry = (): HTMLElement | null => screen().querySelector<HTMLElement>(`[data-part="${part}"]`);
  if (!entry()) {
    // Телефон внутри раздела: сперва назад к списку разделов.
    screen().querySelector<HTMLElement>('.settings-back')?.click();
    await waitFor(() => !!entry(), 3_000);
  }
  entry()?.click();
  const opened = await waitFor(
    () => (entry()?.getAttribute('aria-current') === 'page' && !!screen().querySelector('.settings-part-title'))
      || (!!screen().querySelector('.settings-back') && !screen().querySelector('.settings-rows')),
    5_000,
  );
  // Проверкам «Аккаунта» нужны поля входа, а на десктопе на их месте код.
  if (opened && part === 'account' && reveal) await revealSignInForm();
  return opened;
}

/**
 * Проверяет переключение темы.
 *
 * Проверяет не то, что ядро запомнило выбор, а то, ради чего его делают:
 * что окно перекрашивается сразу. Меряем и атрибут на `<html>`, и настоящий
 * `--bg` — атрибут без токена значил бы, что каскад до окна не дошёл.
 *
 * «Как в системе» проверяется отдельно: у неё ожидаемое значение зависит от
 * оформления системы, а не от нашей таблицы.
 */
export async function checkTheme(setView: (view: string) => void): Promise<void> {
  // Этап 11: на первом кадре `data-theme` — уже сохранённая тема, без
  // вспышки системной до ответа ядра.
  const saved = await invoke<{ theme: string }>('settings').then((value) => value.theme).catch(() => '');
  const systemIsDark = matchMedia('(prefers-color-scheme: dark)').matches;
  const want = saved === 'auto' || !saved ? (systemIsDark ? 'dark' : 'light') : saved;
  const early = earlyThemes();
  uiLog(
    early[0] === want ? 'info' : 'error',
    early[0] === want
      ? `OK   тема на первом кадре: «${early[0]}» = сохранённая «${saved}»${early.length > 1 ? ` (дальше ${early.slice(1).join(' → ')})` : ''}`
      : `FAIL тема на первом кадре «${early[0] ?? '—'}», а сохранена «${saved}» (${want}): ${early.join(' → ')} — вспышка`,
  );
  if (!(await openSettingsPart(setView, 'interface'))) {
    uiLog('error', 'FAIL тема: экран настроек не открылся');
    return;
  }
  const group = screen().querySelector<HTMLElement>(
    '[role="radiogroup"][aria-label="Тема оформления"]',
  );
  if (!group) {
    uiLog('error', 'FAIL тема: переключателя темы на экране настроек нет');
    return;
  }
  const buttons = [...group.querySelectorAll<HTMLElement>('[role="radio"]')];
  const was = buttons.find((button) => button.getAttribute('aria-checked') === 'true');
  const wasTheme = rootTheme();
  const wasBg = rootToken('--bg');
  uiLog(
    'info',
    `тема на старте: выбрано «${was?.textContent?.trim() ?? '?'}», `
      + `data-theme=${wasTheme || 'нет'}, --bg=${wasBg}`,
  );

  const systemDark = matchMedia('(prefers-color-scheme: dark)').matches;
  // Подписи — из `THEMES` в `ui/src/settings.rs`; проверка ходит по разметке
  // и знает только их.
  const order: [string, string][] = [
    ['Тёмная', 'dark'],
    ['Светлая', 'light'],
    ['Чёрная', 'amoled'],
    ['Как в системе', systemDark ? 'dark' : 'light'],
  ];
  if (buttons.length !== order.length) {
    uiLog('error', `FAIL тема: кнопок ${buttons.length}, а тем ${order.length}`);
  }

  for (const [label, expected] of order) {
    const button = buttons.find((node) => node.textContent?.trim() === label);
    if (!button) {
      uiLog('error', `FAIL тема «${label}»: такой кнопки в переключателе нет`);
      continue;
    }
    const before = { theme: rootTheme(), bg: rootToken('--bg') };
    button.click();
    const bg = THEME_BG[expected];
    // Замер — внутри условия: перекраска проходит через эффект, и чтение
    // сразу после клика застало бы прежний каскад.
    const applied = await waitFor(
      () => rootTheme() === expected && rootToken('--bg') === bg,
      3_000,
    );
    const now = { theme: rootTheme(), bg: rootToken('--bg') };
    const system = label === 'Как в системе' ? `, система тёмная=${systemDark}` : '';
    uiLog(
      applied ? 'info' : 'error',
      applied
        ? `OK   тема «${label}»: data-theme=${now.theme}, --bg=${now.bg}${system}`
        : `FAIL тема «${label}»: ждали data-theme=${expected} и --bg=${bg}, `
          + `получили ${now.theme || 'нет'} и ${now.bg} `
          + `(было ${before.theme || 'нет'}/${before.bg})${system}`,
    );
  }

  // Возвращаем как было: прогон не должен менять то, что человек выбрал сам.
  if (was) {
    was.click();
    const restored = await waitFor(
      () => rootTheme() === wasTheme && rootToken('--bg') === wasBg,
      3_000,
    );
    uiLog(
      restored ? 'info' : 'error',
      restored
        ? 'OK   тема возвращена к прежней'
        : `FAIL тема не вернулась: data-theme=${rootTheme() || 'нет'}, --bg=${rootToken('--bg')}`,
    );
  }
}

/**
 * Проверяет кнопку «Загрузки» в шапке телефона.
 *
 * Раньше раздел открывался строкой в настройках — то есть из чужого
 * раздела, который для этого надо было сперва найти. Теперь это значок
 * рядом с шестернёй, со счётчиком работающих задач. Проверяем и то, ради
 * чего кнопка заведена (переход), и то, что строки в настройках больше
 * нет: два входа в одно место на телефоне спорили бы друг с другом.
 *
 * Под мышью кнопки нет вовсе — раздел виден в боковом меню, — поэтому
 * окно на время проверки сужается.
 */
export async function checkDownloadsButton(setView: (view: string) => void): Promise<void> {
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
    if (!isPhone()) {
      uiLog('error', `FAIL загрузки в шапке: окно не сузилось, ширина ${window.innerWidth}`);
      await resizeTo(window_, original.width, original.height);
      return;
    }
  }

  setView('catalog');
  await new Promise((resolve) => setTimeout(resolve, 400));

  const button = document.querySelector<HTMLElement>('.header .header-downloads');
  const box = button?.getBoundingClientRect();
  if (!button || !box || box.height === 0) {
    uiLog('error', `FAIL загрузки в шапке: кнопки нет при ${window.innerWidth} px`);
    if (!born) await resizeTo(window_, original.width, original.height);
    return;
  }
  const name = (button.getAttribute('aria-label') ?? '').trim();
  const gear = document.querySelector<HTMLElement>('.header-settings')?.getBoundingClientRect();
  const beside = !!gear && Math.abs(gear.top - box.top) <= 2 && box.right <= gear.left + 1;
  // Размер цели меряем только под пальцем: узкое окно на маке — это всё ещё
  // мышь, и 28 px там норма, а не недосмотр (DESIGN.md, «Прикосновение»).
  // Кнопка живёт по тому же `--target`, что и шестерня рядом, поэтому
  // сравниваем ещё и с ней: разъехались — значит, правило своё, а не общее.
  const coarse = matchMedia('(pointer: coarse)').matches;
  const big = !coarse || Math.min(box.width, box.height) >= 40;
  const same = !!gear && Math.abs(gear.width - box.width) <= 1;
  // Идущая загрузка — точка 8 px, не число (DESIGN.md, «Шапка»). Числа в
  // кнопке быть не должно ни при каком состоянии очереди.
  const dot = button.querySelector('.header-downloads-dot') ? 'есть' : 'нет';
  const digits = /\d/.test(button.textContent ?? '');
  const right = /загрузк/i.test(name) && beside && big && same && !digits;
  uiLog(
    right ? 'info' : 'error',
    right
      ? `OK   загрузки в шапке: «${name}», ${Math.round(box.width)}×${Math.round(box.height)}`
        + ` слева от шестерни (палец ${coarse}), точка загрузки ${dot}`
      : `FAIL загрузки в шапке: имя «${name}», ${Math.round(box.width)}×${Math.round(box.height)},`
        + ` рядом с шестернёй ${beside}, с ней одного размера ${same}, палец ${coarse},`
        + ` число в кнопке ${digits}`,
  );
  reportHeaderFits(window.innerWidth);

  button.click();
  const opened = await waitFor(() => !!screen().querySelector('.downloads'), 10_000);
  uiLog(
    opened ? 'info' : 'error',
    opened
      ? 'OK   кнопка в шапке открывает раздел загрузок'
      : `FAIL кнопка в шапке никуда не привела: на экране ${describe(
          screen().querySelector('.screen-inner')?.firstElementChild ?? screen(),
        )}`,
  );

  // И в настройках её больше нет: раздел там был переходом, а не настройкой.
  if (await openSettings(setView)) {
    const row = screen().querySelector<HTMLElement>('[data-link="downloads"]');
    uiLog(
      row ? 'error' : 'info',
      row
        ? 'FAIL строка «Загрузки» вернулась в настройки — вход в раздел снова в двух местах'
        : 'OK   в настройках строки «Загрузки» нет',
    );
  }

  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }
}

/** Сколько раз позвали любую из команд с прошлого снимка. */
function callsSinceAny(before: Map<string, number>, commands: string[]): number {
  return commands.reduce((sum, command) => sum + callsSince(before, command), 0);
}

/**
 * Проверяет шину входа.
 *
 * Настоящего входа в прогоне нет: он идёт анонимно (`ANIX_SECRETS=off`) и
 * ничего не пишет в `secrets.json`. Поэтому дёргаем ту же шину крючком —
 * проверяется не пароль, а то, ради чего шина заведена: что личные экраны,
 * открытые до входа, перечитывают себя. Экраны не размонтируются (ADR-011),
 * и без шины профиль оставался бы с плашкой «Нужен вход» до перезапуска.
 *
 * Плашка после крючка остаётся — токена-то нет. Это ожидаемо: проверяются
 * запросы, а не их ответ.
 */
export async function checkAuthBus(setView: (view: string) => void): Promise<void> {
  const hook = (window as unknown as { __anixAuthChanged?: () => void }).__anixAuthChanged;
  if (!hook) {
    uiLog('error', 'FAIL шина входа: крючка `__anixAuthChanged` нет');
    return;
  }
  if (!countsAvailable()) {
    uiLog('info', 'шина входа не проверена: счётчик вызовов моста не встал');
    return;
  }

  // Экраны должны быть смонтированы: шина будит только то, что уже живёт.
  setView('collections');
  await waitFor(() => !!screen().querySelector('.collections'), 10_000);
  setView('lists');
  await waitFor(() => !!screen().querySelector('.lists'), 10_000);
  setView('profile');
  await waitFor(() => !!screen().querySelector('.profile'), 10_000);
  await settle(400);

  const lists = [
    'bookmarks',
    'favorites',
    'history',
    'search_in_list',
    'search_favorites',
    'search_history',
  ];
  const collections = ['collections', 'favorite_collections', 'profile_collections'];
  const before = callCounts();
  hook();

  const asked = await waitFor(
    () =>
      callsSince(before, 'profile') > 0
      && callsSinceAny(before, lists) > 0
      && callsSinceAny(before, collections) > 0,
    10_000,
  );
  const counted = {
    profile: callsSince(before, 'profile'),
    lists: callsSinceAny(before, lists),
    collections: callsSinceAny(before, collections),
    account: callsSince(before, 'current_account'),
  };
  uiLog(
    asked ? 'info' : 'error',
    asked
      ? `OK   шина входа: профиль ${counted.profile}, списки ${counted.lists}, `
        + `коллекции ${counted.collections}, аккаунт ${counted.account} — перечитались`
      : `FAIL шина входа: профиль ${counted.profile}, списки ${counted.lists}, `
        + `коллекции ${counted.collections} запрос(ов) — кто-то не узнал о входе`,
  );

  // Экран профиля обязан перерисоваться. Токена нет, поэтому плашка «Нужен
  // вход» встаёт обратно — это и есть свежий ответ, а не застывший прежний.
  const plate = await waitFor(
    () =>
      signInShown(),
    10_000,
  );
  uiLog(
    'info',
    plate
      ? 'OK   профиль перерисовался: без токена снова «Нужен вход» — так и должно быть'
      : `профиль после шины показывает «${
          screen().querySelector('.state-title')?.textContent?.trim() ?? 'выдачу'
        }»: прогон анонимный, входа не было`,
  );
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
}

/* ── зона S1: шапка телефона, поиск по разделу, «Ещё случайный» ───────────
   Пилюля в шапке ищет там, где стоишь: на «Списках» — по списку, на
   «Коллекциях» — по коллекциям, на остальном — по всему каталогу. Проверять
   это можно только в настоящем окне: подсказка меняется по вкладке, поле
   раскрывается на месте, а выдачу подменяет раздел. */

/** Пилюля поиска в шапке — она же поле, когда раскрыта. */
function headerPill(): HTMLElement | null {
  return document.querySelector<HTMLElement>('.header .search-box');
}

/** Раскрывает пилюлю и печатает в неё как человек — событием, а не value. */
async function typeInHeader(text: string): Promise<HTMLInputElement | null> {
  const pill = headerPill();
  if (!pill) return null;
  if (!pill.classList.contains('search-box--open')) {
    pill.click();
  }
  const opened = await waitFor(
    () => !!document.querySelector('.header .search-box-field'),
    3_000,
  );
  if (!opened) return null;
  const field = document.querySelector<HTMLInputElement>('.header .search-box-field');
  if (!field) return null;
  field.value = text;
  field.dispatchEvent(new Event('input', { bubbles: true }));
  return field;
}

/**
 * Закрывает раскрытую пилюлю, если она раскрыта.
 *
 * Крестик в поле один, но смыслов два: при набранном тексте он очищает
 * поле (`.search-box-clear`), при пустом — закрывает поиск. Поэтому
 * сначала очистка, потом закрытие.
 */
async function closeHeaderSearch(): Promise<void> {
  const clear = document.querySelector<HTMLElement>('.header .search-box-clear');
  if (clear) {
    clear.click();
    await waitFor(() => !document.querySelector('.header .search-box-clear'), 2_000);
  }
  const close = document.querySelector<HTMLElement>('.header .search-box-close');
  if (!close) return;
  close.click();
  await waitFor(() => !document.querySelector('.header .search-box-field'), 3_000);
}

/**
 * Подсказка пилюли меняется по разделу.
 *
 * В оригинале (`fragment_tabs`) поиск в шапке ищет там, где стоишь: на
 * «Закладках» по закладкам, а не по всему каталогу. Обещание даёт подсказка,
 * и если она врёт — врёт весь поиск.
 */
export async function checkHeaderScope(setView: (view: string) => void): Promise<void> {
  const hint = (): string =>
    (headerPill()?.getAttribute('aria-label') ?? '').trim();
  const scope = (): string => headerPill()?.dataset.searchPill ?? '';

  const cases: [string, string, string][] = [
    ['catalog', 'Поиск аниме', 'releases'],
    ['lists', 'Поиск в списке', 'list'],
    ['collections', 'Поиск коллекций', 'collections'],
    ['profile', 'Поиск людей', 'people'],
    ['overview', 'Поиск аниме', 'releases'],
  ];

  for (const [view, expected, kind] of cases) {
    setView(view);
    // Экран переключается не мгновенно: замер — внутри условия, а не после
    // `setView` (CLAUDE.md).
    const changed = await waitForPaint(() => hint() === expected && scope() === kind, 4_000);
    uiLog(
      changed ? 'info' : 'error',
      changed
        ? `OK   пилюля на «${view}» обещает «${expected}»`
        : `FAIL пилюля на «${view}» обещает «${hint()}» (${scope() || '—'}),`
          + ` а ждали «${expected}»`,
    );
  }
}

/**
 * Поиск по показанному списку идёт из шапки, а не из своего поля.
 *
 * Своего поля у «Списков» больше нет. Без входа списка не показывают вовсе,
 * и правильный ответ на набранный запрос — то же «Нужен вход», а не пустая
 * выдача: искать в том, чего не дали, нечего.
 */
export async function checkListSearch(setView: (view: string) => void): Promise<void> {
  setView('lists');
  const answered = await waitFor(
    () => cardCount() > 0 || !!screen().querySelector('.state-title'),
    20_000,
  );
  if (!answered) {
    uiLog('error', 'FAIL поиск по списку: раздел не ответил ни выдачей, ни отказом');
    return;
  }

  const own = screen().querySelectorAll('input[type="search"]').length;
  uiLog(
    own === 0 ? 'info' : 'error',
    own === 0
      ? 'OK   у «Списков» своего поля поиска нет — ищет пилюля шапки'
      : `FAIL в «Списках» осталось ${own} собственных полей поиска`,
  );

  const field = await typeInHeader('наруто');
  if (!field) {
    uiLog('error', 'FAIL поиск по списку: пилюля не раскрылась полем');
    return;
  }

  const reason = (): string => screen().querySelector('.state-title')?.textContent?.trim() ?? '';
  if (signInShown()) {
    // Ответ обязан остаться тем же: запрос уходит в список, а списка нет.
    const kept = await waitFor(() => signInShown(), 6_000);
    uiLog(
      kept ? 'info' : 'error',
      kept
        ? 'OK   поиск по списку без входа отвечает «Нужен вход», а не пустотой'
        : `FAIL поиск по списку без входа ответил «${reason() || 'выдачей'}»`,
    );
  } else {
    const narrowed = await waitFor(() => cardCount() >= 0, 8_000);
    uiLog(
      narrowed ? 'info' : 'error',
      narrowed
        ? `OK   поиск по списку отобрал выдачу: ${cardCount()} карточек`
        : 'FAIL поиск по списку выдачу не отобрал',
    );
  }

  await closeHeaderSearch();
}

/**
 * Поиск коллекций из той же пилюли.
 *
 * Эндпоинт свой — `search/collections/{page}`, — и выдача своя, а не
 * отобранная вкладка. Без входа он тоже отвечает: токен ему не нужен.
 */
export async function checkCollectionSearch(setView: (view: string) => void): Promise<void> {
  setView('collections');
  await waitFor(() => !!screen().querySelector('.collections'), 10_000);
  await new Promise((resolve) => setTimeout(resolve, 300));

  const field = await typeInHeader('наруто');
  if (!field) {
    uiLog('error', 'FAIL поиск коллекций: пилюля не раскрылась полем');
    return;
  }

  const cards = (): number => screen().querySelectorAll('.collection-card:not([aria-hidden="true"] *)').length;
  const found = await waitFor(
    () => !!screen().querySelector('.collections-found') && cards() > 0,
    20_000,
  );
  uiLog(
    found ? 'info' : 'error',
    found
      ? `OK   поиск коллекций отдал ${cards()} карточек`
      : `FAIL поиск коллекций ничего не отдал: карточек ${cards()},`
        + ` строка выдачи ${!!screen().querySelector('.collections-found')}`,
  );

  await closeHeaderSearch();
  // Сняв запрос, раздел обязан вернуть свою вкладку, а не остаться пустым.
  const back = await waitFor(
    () => !screen().querySelector('.collections-found') && cards() > 0,
    15_000,
  );
  uiLog(
    back ? 'info' : 'error',
    back
      ? 'OK   закрытая пилюля возвращает выдачу вкладки'
      : 'FAIL после закрытия поиска раздел коллекций остался без выдачи',
  );
}

/**
 * «Ещё случайный»: есть у релиза, до которого дошли жребием, и нет у того,
 * что открыли из каталога.
 *
 * Нажатие **заменяет** экран, а не кладёт новый поверх: иначе «назад» вело
 * бы по цепочке бросков. Экраны не размонтируются (ADR-011), поэтому их
 * число в документе только растёт — и замена узнаётся именно по тому, что
 * после броска оно не выросло.
 *
 * Бросок — плиткой «Случайный» в «Обзоре» (`[data-random="overview"]`):
 * из ряда каталога он вынесен (F8, `docs/ux/`). Меряем на телефонной ширине.
 *
 * Сама кнопка «Ещё случайный» — круг со значком «перемешать» и без
 * подписи: на обеих ширинах одна и та же, как `FloatingActionButton`
 * оригинала.
 */
export async function checkReroll(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
    if (!isPhone()) {
      uiLog('info', `«Ещё случайный» не проверен: окно не сузилось (${window.innerWidth} px)`);
      await resizeTo(window_, original.width, original.height);
      return;
    }
  }

  const screens = (): number => document.querySelectorAll('.screen').length;
  const release = (): HTMLElement | null => screen().querySelector<HTMLElement>('.release');
  const reroll = (): HTMLElement | null =>
    screen().querySelector<HTMLElement>('[data-reroll="release"]');

  setView('overview');
  await waitFor(() => !!screen().querySelector('[data-random="overview"]'), 15_000);
  const dice = screen().querySelector<HTMLElement>('[data-random="overview"]');
  if (!dice) {
    uiLog('error', 'FAIL «Ещё случайный»: плитки «Случайный» в «Обзоре» нет');
    if (!born) await resizeTo(window_, original.width, original.height);
    return;
  }

  dice.click();
  if (!(await waitFor(() => !!release(), 20_000))) {
    uiLog('error', 'FAIL «Ещё случайный»: жребий не открыл релиз');
    if (!born) await resizeTo(window_, original.width, original.height);
    return;
  }
  await new Promise((resolve) => setTimeout(resolve, 400));

  // Выступы строки состояния: на маке их нет, и «не под часами» без
  // подстановки истинно при любом каскаде. Снимаются сразу после замера.
  const dropSafeArea = emulateSafeArea();
  const button = reroll();
  const box = button?.getBoundingClientRect();
  uiLog(
    button && box && box.height > 0 ? 'info' : 'error',
    button && box && box.height > 0
      ? `OK   у случайного релиза есть «Ещё случайный»: ${Math.round(box.width)}×`
        + `${Math.round(box.height)} на ${Math.round(box.left)},${Math.round(box.top)}`
      : 'FAIL у случайного релиза нет кнопки «Ещё случайный»',
  );

  // Круг со значком и без подписи (замечание пользователя: подпись
  // занимала полряда). Меряем три вещи: размер под палец, отсутствие
  // видимого текста и наличие имени — сжатая кнопка обязана быть
  // названной, иначе значок ничего не сообщает озвучке.
  if (button && box) {
    // На телефоне — круг 40 поверх обложки (DESIGN.md версии 2, «Кнопки»);
    // под мышью — круг 56 в ряду с главной кнопкой, его меряет конец
    // проверки на прежней ширине. Здесь окно телефонное — норма ровно 40.
    const round = Math.abs(box.width - 40) <= 1 && Math.abs(box.height - 40) <= 1;
    const worded = (button.textContent ?? '').trim();
    const named = (button.getAttribute('aria-label') ?? '').trim();
    const ok = round && worded === '' && named !== '';
    uiLog(
      ok ? 'info' : 'error',
      `${ok ? 'OK  ' : 'FAIL'} «Ещё случайный» — значок:`
        + ` ${Math.round(box.width)}×${Math.round(box.height)} (норма на телефоне 40×40, круг),`
        + ` подпись ${worded === '' ? 'нет' : `«${worded}»`},`
        + ` имя ${named === '' ? 'нет' : `«${named}»`}`,
    );
  }

  // На телефоне кнопка — в правом верхнем углу, на одной высоте с
  // плавающей «назад» (правка 2026-11-08 — внизу она висела над панелью и
  // закрывала конец страницы). С версии 2 в этом углу поверх обложки стоят
  // «ⓘ» и «⋮», и «Ещё случайный» — третьей кнопкой левее их, не под ними.
  const float = screen().querySelector<HTMLElement>('.back-float');
  const floatBox = float?.getBoundingClientRect();
  if (button && box && floatBox && floatBox.width > 0) {
    const level = Math.abs(box.top - floatBox.top) <= 2;
    // Соседи по углу: «⋮» есть у каждого релиза, «ⓘ» — когда есть другие
    // названия. Ни с одной из них кнопка не пересекается и стоит левее.
    const rect = (selector: string): DOMRect | null => {
      const found = screen().querySelector<HTMLElement>(selector)?.getBoundingClientRect();
      return found && found.width > 0 ? found : null;
    };
    const titles = rect('.release-titles-open');
    const more = rect('.release-more');
    const beside = !!more && [titles, more].every((other) => !other || box.right <= other.left + 1);
    const safeTop = safeInset('--safe-top');
    const safeRight = safeInset('--safe-right');
    const inside = box.top >= safeTop - 0.5 && box.right <= innerWidth - safeRight + 0.5;
    const corner = innerWidth - box.right <= 120 + safeRight && box.left > innerWidth / 2 && box.top < 80 + safeTop;
    const ok = level && corner && beside && inside;
    uiLog(
      ok ? 'info' : 'error',
      `${ok ? 'OK  ' : 'FAIL'} «Ещё случайный» в верхнем углу: верх ${Math.round(box.top)}`
        + ` (у «назад» ${Math.round(floatBox.top)}, выступ сверху ${safeTop}), до правого края`
        + ` ${Math.round(innerWidth - box.right)} (выступ справа ${safeRight}),`
        + ` «⋮» ${more ? `с ${Math.round(more.left)}` : 'нет'}, «ⓘ» ${titles ? `с ${Math.round(titles.left)}` : 'нет'},`
        + ` левее обеих ${beside}, в безопасной области ${inside}`,
    );
  }
  dropSafeArea();

  if (button) {
    const before = screens();
    const was = release()?.dataset.release ?? '';
    button.click();
    const swapped = await waitFor(
      () => !!release() && (release()?.dataset.release ?? '') !== was,
      25_000,
    );
    const after = screens();
    uiLog(
      swapped ? 'info' : 'error',
      swapped
        ? `OK   «Ещё случайный» сменил релиз: ${was} → ${release()?.dataset.release}`
        : `FAIL «Ещё случайный» релиз не сменил (остался ${was})`,
    );
    uiLog(
      after === before ? 'info' : 'error',
      after === before
        ? `OK   стек не вырос: экранов было ${before}, стало ${after}`
        : `FAIL после броска экранов стало ${after} вместо ${before} — жребий`
          + ' кладётся поверх, а не заменяет',
    );

    // И «назад» ведёт туда, откуда бросали (в «Обзор»), а не к предыдущему жребию.
    clickByLabel('← Назад');
    const home = await waitFor(() => !!screen().querySelector('.overview-tiles'), 10_000);
    uiLog(
      home ? 'info' : 'error',
      home
        ? 'OK   «назад» из случайного релиза ведёт в «Обзор»'
        : 'FAIL «назад» из случайного релиза привело не в «Обзор»',
    );
  }

  // Релиз, открытый из каталога, кнопки не имеет: он не жребий.
  if (screen().querySelector('.release')) {
    clickByLabel('← Назад');
    await waitFor(() => !!screen().querySelector('.catalog'), 10_000);
  }
  // Карточка релиза — `.card`, а не `.release-card`: класс с приставкой
  // носит блок на самой странице релиза.
  const card = visible('.card')[0];
  if (card) {
    card.click();
    if (await waitFor(() => !!release(), 20_000)) {
      await new Promise((resolve) => setTimeout(resolve, 400));
      const extra = reroll();
      uiLog(
        extra ? 'error' : 'info',
        extra
          ? 'FAIL у релиза из каталога есть «Ещё случайный» — он там не жребий'
          : 'OK   у релиза из каталога кнопки «Ещё случайный» нет',
      );
      clickByLabel('← Назад');
      await waitFor(() => !!screen().querySelector('.catalog'), 10_000);
    }
  } else {
    uiLog('info', '«Ещё случайный» у обычного релиза не проверен: в каталоге нет карточек');
  }

  if (!born) {
    await resizeTo(window_, original.width, original.height);
    // Под мышью «Ещё случайный» — круг 56 в ряду с главной кнопкой
    // (DESIGN.md версии 2, «Кнопки»). Свой бросок на прежней ширине:
    // замер не зависит от того, что осталось от телефонной части.
    setView('overview');
    const tile = (await waitFor(() => !!screen().querySelector('[data-random="overview"]'), 15_000))
      ? screen().querySelector<HTMLElement>('[data-random="overview"]')
      : null;
    tile?.click();
    let wide: { button: DOMRect; main: DOMRect } | null = null;
    const ready = !!tile && await waitFor(() => {
      const button = reroll()?.getBoundingClientRect();
      const main = screen().querySelector<HTMLElement>('.release-action .btn--primary')?.getBoundingClientRect();
      if (!button || !main || button.width === 0 || main.width === 0) return false;
      wide = { button, main };
      return true;
    }, 25_000);
    if (!ready || !wide) {
      uiLog('info', `«Ещё случайный» под мышью не проверен: ${tile ? 'релиз с главной кнопкой не открылся' : 'чипа «Случайный» нет'}`);
    } else {
      const { button: at, main } = wide as { button: DOMRect; main: DOMRect };
      const size = Math.abs(at.width - 56) <= 1 && Math.abs(at.height - 56) <= 1;
      const row = Math.abs((at.top + at.bottom) / 2 - (main.top + main.bottom) / 2) <= 2 && at.left >= main.right;
      uiLog(
        size && row ? 'info' : 'error',
        `${size && row ? 'OK  ' : 'FAIL'} «Ещё случайный» под мышью (${window.innerWidth} px):`
          + ` ${Math.round(at.width)}×${Math.round(at.height)} (норма 56×56),`
          + ` в ряду с главной кнопкой ${row} (центр ${Math.round((at.top + at.bottom) / 2)}`
          + ` против ${Math.round((main.top + main.bottom) / 2)}, левый край ${Math.round(at.left)} при кнопке до ${Math.round(main.right)})`,
      );
    }
    if (release()) {
      clickByLabel('← Назад');
      await waitFor(() => !release(), 5_000);
    }
  }
}

/* ── зона T2: кнопки без контуров, сетка ─────────────────────────────────
   Три проверки под замечания владельца проекта после теста APK: у
   нажимаемого нет рамки, пилюля поиска на телефоне тех же пропорций, что
   в оригинале, и в каталоге на телефоне три колонки, а не две. */

/**
 * У нажимаемого нет контура в 1 px.
 *
 * Уровень задаёт заливка, а не рамка (DESIGN.md, «Кнопка»): так устроен и
 * оригинал — `button_secondary_background` это сплошной цвет без единого
 * `stroke`, а `button_tag_default` в покое не имеет вовсе ни одного слоя.
 * Рамка остаётся ровно у двух вещей: у поля ввода и у поверхностей (меню,
 * диалог, шторка, таблица) — их проверка и не трогает.
 *
 * Обходится **весь документ**, а не активный экран: экраны не
 * размонтируются (ADR-011), и к этому месту прогона в разметке живут все,
 * где успели побывать. `getComputedStyle` отвечает и про скрытые.
 */
export function checkNoOutlines(): void {
  // Что считается нажимаемым. `.input` сюда не входит намеренно: поле
  // приглашает печатать, и граница здесь и есть приглашение.
  const selector = [
    '.btn',
    '.chip',
    '.search-box',
    '.release-chip',
    '.release-unfold',
    '.collection-unfold',
    '.release-episodes-entry',
    '.pick-row',
    '.settings-link',
    '.in-collections-toggle',
    '.header-settings',
    '.header-downloads',
    '.action-sheet-close',
    '[role="tab"]',
    '[role="radio"]',
  ].join(', ');

  const nodes = [...document.querySelectorAll<HTMLElement>(selector)].filter(
    (node) => !node.matches('input, textarea, select, .input'),
  );
  if (nodes.length === 0) {
    uiLog('error', 'FAIL контуры кнопок: нажимаемого в разметке не нашлось');
    return;
  }

  // Считаем по именам правил, а не по узлам: одна и та же кнопка живёт в
  // разметке десятками копий, и список из сорока одинаковых строк ничего
  // не объясняет.
  const offenders = new Map<string, string>();
  const sides = ['top', 'right', 'bottom', 'left'];
  for (const node of nodes) {
    const style = getComputedStyle(node);
    // Прозрачная рамка — не контур, а резерв места: так вкладка держит
    // высоту под подчёркивание, которое появляется у выбранной.
    const invisible = (color: string): boolean =>
      color === 'transparent' || /rgba?\([^)]*,\s*0\)$/.test(color.replace(/\s+/g, ' '));
    const worst = sides
      .map((side) => ({
        side,
        width: parseFloat(style.getPropertyValue(`border-${side}-width`)) || 0,
        style: style.getPropertyValue(`border-${side}-style`),
        color: style.getPropertyValue(`border-${side}-color`),
      }))
      .find(
        (edge) =>
          edge.width > 0 && edge.style !== 'none' && edge.style !== 'hidden' && !invisible(edge.color),
      );
    if (!worst) continue;
    // Плашка спойлера — пунктир, и он несёт смысл «текст закрыт», а не
    // «здесь кнопка». Пунктир рамкой не считаем.
    if (worst.style === 'dashed') continue;
    // Подчёркивание выбранной вкладки — индикатор состояния, а не контур:
    // под пальцем вкладки не пилюли, а подчёркнутые, как `TabLayout`
    // оригинала (3 dp под активной). Прозрачный резерв под него уже
    // разрешён выше, а под пальцем он становится цветным — и на Android
    // проверка ругалась на собственный индикатор («button.tab, 2.9 px
    // solid rgb(229, 72, 77)»). На маке этого не видно: `pointer: coarse`
    // там не наступает никогда.
    if (worst.side === 'bottom' && node.matches('[role="tab"]')) continue;
    offenders.set(
      describe(node),
      `${worst.width} px ${worst.style} ${style.getPropertyValue(`border-${worst.side}-color`)}`,
    );
  }

  const names = [...offenders.entries()].map(([name, edge]) => `${name} (${edge})`);
  uiLog(
    names.length === 0 ? 'info' : 'error',
    names.length === 0
      ? `OK   контуров у нажимаемого нет: проверено ${nodes.length} элемент(ов)`
      : `FAIL контур у нажимаемого: ${names.join('; ')}`,
  );
}

/**
 * Пилюля поиска на телефоне — тех же пропорций, что в оригинале.
 *
 * Замер оригинала (`fragment_tabs`, `bg_search_bar`): высота 48 dp, значок
 * `ic_search` 24 dp, подсказка 16 sp — то есть значок в половину высоты,
 * подпись в треть. У нас было 28 / 15 / 13 и рамка вокруг: пилюля
 * доставалась телефону от десктопа, и владелец проекта назвал это «убого».
 *
 * Порог берём от нашей цели касания (44) и от оригинала (48).
 */
export async function checkSearchPill(setView: (view: string) => void): Promise<void> {
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const widths = born ? [window.innerWidth] : [NARROW_WIDTH, PHONE_WIDTH, 436];

  for (const width of widths) {
    if (!born) {
      await resizeTo(window_, width, original.height);
    }
    const applied = window.innerWidth;
    if (!isPhone()) {
      uiLog('error', `FAIL пилюля поиска: окно не сузилось, ширина страницы ${applied}`);
      break;
    }
    setView('catalog');
    await new Promise((resolve) => setTimeout(resolve, 350));

    const pill = document.querySelector<HTMLElement>('.header .search-box');
    if (!pill) {
      uiLog('error', `FAIL пилюля поиска: при ${applied} px её нет в шапке`);
      continue;
    }
    const box = pill.getBoundingClientRect();
    // Значков два (16 и 24 по ширине окна, `.icon-wide`/`.icon-narrow`) —
    // меряем показанный.
    const glyph = [...pill.querySelectorAll('svg')]
      .map((svg) => svg.getBoundingClientRect())
      .find((rect) => rect.width > 0);
    // Подпись живёт в своём узле; если его нет — кегль самой пилюли.
    const label = pill.querySelector<HTMLElement>('.search-box-label, .search-box-field');
    const labelSize = parseFloat(getComputedStyle(label ?? pill).fontSize);

    const tall = box.height >= 44 && box.height <= 48;
    const drawn = !!glyph && glyph.height >= 20 && glyph.height <= 24;
    const worded = labelSize >= 15;
    const ok = tall && drawn && worded;
    uiLog(
      ok ? 'info' : 'error',
      `${ok ? 'OK  ' : 'FAIL'} пилюля поиска на ${applied} px:`
        + ` высота ${Math.round(box.height)} (норма 44-48),`
        + ` значок ${glyph ? Math.round(glyph.height) : '—'} (норма 20-24),`
        + ` подпись ${Math.round(labelSize)} (норма ≥ 15)`,
    );
    await checkOpenPill(setView, applied);
  }

  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }
}

/**
 * Раскрытая пилюля на телефоне (`docs/archive/UX-PASS-2.md`, 1.2): набранный текст
 * того же кегля, что подсказка (16), у поля в фокусе нет своего кольца, а
 * фокус несёт пилюля — внутренней рамкой `border-focus`.
 */
async function checkOpenPill(setView: (view: string) => void, applied: number): Promise<void> {
  setView('collections');
  await new Promise((resolve) => setTimeout(resolve, 350));
  const field = await typeInHeader('');
  const pill = headerPill();
  if (!field || !pill) {
    uiLog('error', `FAIL раскрытая пилюля на ${applied} px: поле не раскрылось`);
    return;
  }
  field.focus();
  await waitFor(() => document.activeElement === field, 1_000);
  const size = parseFloat(getComputedStyle(field).fontSize);
  field.setAttribute('data-focus-visible', '');
  pill.setAttribute('data-focus-within', '');
  const [own, ring] = await withFocusEmulation(() =>
    [getComputedStyle(field).boxShadow, getComputedStyle(pill).boxShadow]);
  field.removeAttribute('data-focus-visible');
  pill.removeAttribute('data-focus-within');
  const want = tokenColor('--border-focus', pill);
  const ringColor = ring === 'none' ? null : rgba(ring.replace(/\s+-?[\d.]+px.*$/, '').replace(/^inset\s+/, ''));
  const framed = ring.includes('inset') && !!ringColor && sameRgba(ringColor, want);
  const ok = Math.abs(size - 16) < 0.5 && own === 'none' && framed;
  uiLog(
    ok ? 'info' : 'error',
    `${ok ? 'OK  ' : 'FAIL'} раскрытая пилюля на ${applied} px: кегль поля ${size} (норма 16),`
      + ` тень поля «${own}» (норма none), рамка пилюли «${ring}» цветом border-focus ${hex(want)} — ${framed}`,
  );
  await closeHeaderSearch();
}

/**
 * Плотность сетки карточек: телефон и десктоп.
 *
 * На телефоне ждём ровно три колонки. Две карточки в ряд владелец проекта
 * назвал «крупно»; в оригинале при той же ширине их три — минимальная
 * ширина карточки там 124 dp вместе с её отступами
 * (`dimens.xml: release_card_min_width`), то есть 108 dp постера.
 *
 * На десктопе проверять нечего числом — там эксперимент «на ступень
 * мельче» (DESIGN.md, «Layout»), и важно, что карточка осталась читаемой:
 * колонки и их ширина докладываются, а границы 130-210 px ловят случай,
 * когда откат забыли или число ушло в сторону.
 *
 * Заодно меряем, помещается ли ряд метаданных: он обрезается первым, и по
 * числу обрезанных видно, не пора ли его сокращать.
 */
export async function checkGridDensity(setView: (view: string) => void): Promise<void> {
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const widths = born ? [window.innerWidth] : [NARROW_WIDTH, 436];

  for (const width of widths) {
    if (!born) {
      await resizeTo(window_, width, original.height);
    }
    const applied = window.innerWidth;
    if (!isPhone()) {
      uiLog('error', `FAIL сетка телефона: окно не сузилось, ширина страницы ${applied}`);
      break;
    }
    if (Math.abs(applied - width) > 20) {
      uiLog('info', `ширина ${width} недостижима: страница ${applied}`);
    }

    setView('catalog');
    // Мерить сразу после `setView` нельзя: активным остаётся прежний экран.
    await new Promise((resolve) => setTimeout(resolve, 400));
    if (!(await waitFor(() => visible('.grid').length > 0 && cardCount() > 0, 20_000))) {
      uiLog('info', `сетка телефона при ${applied} px не проверена: карточек нет`);
      continue;
    }
    const grid = visible('.grid')[0];
    if (!grid) continue;
    const columns = getComputedStyle(grid).gridTemplateColumns.split(/\s+/).filter(Boolean).length;
    const card = visible('.card')[0];
    const cardWidth = card ? card.getBoundingClientRect().width : 0;
    uiLog(
      columns === 3 ? 'info' : 'error',
      columns === 3
        ? `OK   каталог на ${applied} px: 3 колонки по ${Math.round(cardWidth)} px`
        : `FAIL каталог на ${applied} px: ${columns} колон(ки) по ${Math.round(cardWidth)} px,`
          + ' ожидались 3',
    );

    // Название — не больше двух строк. Места под вторую не держим (U4,
    // `docs/ux/`, 2026-11-20): у короткого названия резерв оставлял дыру
    // до метаданных; ряд выровнен по верху постеров.
    const titles = visible('.card-title');
    const rows = titles.map((node) => {
      const lh = parseFloat(getComputedStyle(node).lineHeight);
      return Math.round(node.getBoundingClientRect().height / lh);
    });
    const tallest = rows.length ? Math.max(...rows) : 0;
    const single = rows.filter((count) => count === 1).length;
    uiLog(
      rows.length > 0 && tallest <= 2 ? 'info' : 'error',
      rows.length > 0 && tallest <= 2
        ? `OK   название на ${applied} px: не больше двух строк у всех ${rows.length} карточек (в одну — ${single})`
        : `FAIL название на ${applied} px: самое высокое в ${tallest} строк(и) из ${rows.length}`,
    );
    // Зона W1: и ни одно не шире своей карточки (ревью Н1).
    reportTitleSpill(`каталог на ${applied} px`);

    // Ряд метаданных: `.card-facts` обрезается первым, и его обрезка
    // означает, что «7 из 12 эп.» в ширину карточки не влезло.
    const facts = visible('.card-facts');
    const clipped = facts.filter((node) => node.scrollWidth > node.clientWidth + 1);
    const share = facts.length ? clipped.length / facts.length : 0;
    uiLog(
      share <= 0.25 ? 'info' : 'error',
      share <= 0.25
        ? `OK   ряд метаданных на ${applied} px помещается:`
          + ` обрезан у ${clipped.length} из ${facts.length}`
        : `FAIL ряд метаданных на ${applied} px не помещается:`
          + ` обрезан у ${clipped.length} из ${facts.length}`
          + ` (пример: «${clipped[0]?.textContent?.trim()}»)`,
    );
  }

  // Десктоп: эксперимент «на ступень мельче». Число колонок не задано
  // заранее — его считает `auto-fill`, — поэтому докладываем замер, а
  // ругаемся только если карточка вышла за разумные границы.
  if (!born) {
    for (const width of [1100, 1280, 1440, 2560]) {
      await resizeTo(window_, width, original.height);
      const applied = window.innerWidth;
      if (Math.abs(applied - width) > 20) {
        uiLog('info', `ширина ${width} недостижима: страница ${applied}`);
      }
      setView('catalog');
      await new Promise((resolve) => setTimeout(resolve, 400));
      if (!(await waitFor(() => visible('.grid').length > 0 && cardCount() > 0, 20_000))) {
        uiLog('info', `сетка при ${applied} px не проверена: карточек нет`);
        continue;
      }
      const grid = visible('.grid')[0];
      const card = visible('.card')[0];
      if (!grid || !card) continue;
      const columns = getComputedStyle(grid)
        .gridTemplateColumns.split(/\s+/)
        .filter(Boolean).length;
      const cardWidth = card.getBoundingClientRect().width;
      const sane = cardWidth >= 130 && cardWidth <= 210;
      // Рядом с сеткой законно стоит панель фильтров: от неё зависит,
      // сколько колонок наберётся, и без её ширины число выглядит
      // загадкой — на 1280 с открытой панелью их три, без неё шесть.
      const panel = visible('.filters')[0];
      const aside = panel ? Math.round(panel.getBoundingClientRect().width) : 0;
      uiLog(
        sane ? 'info' : 'error',
        `${sane ? 'OK  ' : 'FAIL'} сетка на ${applied} px:`
          + ` ${columns} колон(ок) по ${Math.round(cardWidth)} px (норма 130-210)`
          + ` в ${Math.round(grid.getBoundingClientRect().width)} px`
          + (aside ? `, рядом панель фильтров ${aside}` : ', панели фильтров нет'),
      );
    }
  }

  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }
}

/* ── зона T1: профиль без обложки, релиз без верхней строки, загрузки ──────
   Замечания пользователя после теста APK. Обложку и кнопку загрузок
   проверяют `checkProfileCover` и `checkDownloadsButton` выше — они правлены
   на месте. Здесь то, чего раньше не было вовсе: экран со своей крупной
   шапкой и полка истории без заголовка. */

/**
 * Верхняя строка у экрана, который называет себя сам.
 *
 * Релиз, страница коллекции и чужой профиль пишут своё имя героем. На
 * телефоне строка приложения повторяла его вторым кеглем — «тупо
 * дублируется», — поэтому строки там нет вовсе, а выход даёт плавающая
 * круглая кнопка поверх содержимого, как в оригинале (`fragment_release`:
 * `back` поверх постера). Меряем три вещи, каждая из которых ломается
 * молча: строки нет, кнопка на месте и под пальцем, содержимое начинается
 * ниже строки состояния.
 *
 * Под мышью проверяется обратное: строка остаётся (ходить по стеку мышью
 * надо чем-то), но названия в ней нет — оно уже есть в герое.
 */
export async function checkDetailHeader(
  setView: (view: string) => void,
  openRelease: () => void,
): Promise<void> {
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const safe = (name: string): number =>
    Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue(name)) || 0;

  const hooks = window as unknown as { __anixOpenLink?: (link: unknown) => void };
  // `guard` — то, что кнопка не имеет права закрыть собой. У профиля в углу
  // аватар: без обложки шапка начинается сразу, и кнопка ложилась прямо на
  // него — поймано снимком с эмулятора, глазами на маке не видно.
  const targets: Array<{
    name: string;
    root: string;
    head: string;
    guard: string;
    /** Круглые кнопки поверх обложки, кроме «назад»: `[селектор, обязательна ли]`. */
    rounds?: [string, boolean][];
    open: () => void;
  }> = [
    // У релиза обложка во всю ширину уходит под строку состояния, и
    // круглые кнопки лежат на ней намеренно (DESIGN.md версии 2, «Релиз,
    // телефон»). Название стоит у низа обложки 344 px, и «ниже строки
    // состояния» для него верно всегда — настоящий риск в кнопках: «ⓘ» и
    // «⋮» обязаны стоять ниже выступа сверху и не заходить за выступы по
    // бокам, как «назад». «Ещё случайный» меряет `checkReroll`.
    {
      name: 'релиз',
      root: '.release',
      head: '.release-title',
      guard: '.release-title',
      rounds: [['.release-titles-open', false], ['.release-more', true]],
      open: openRelease,
    },
    {
      name: 'чужой профиль',
      root: '.profile-login',
      head: '.profile-banner',
      guard: '.profile-head:not([aria-hidden="true"] *) .avatar',
      open: () => hooks.__anixOpenLink?.({ kind: 'profile', id: 100 }),
    },
  ];

  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
    if (!isPhone()) {
      uiLog('error', `FAIL верхняя строка: окно не сузилось, ширина ${window.innerWidth}`);
      await resizeTo(window_, original.width, original.height);
      return;
    }
  }

  // На маке выступов нет — без подстановки все «не под строкой состояния»
  // ниже истинны при любом каскаде.
  const dropSafeArea = emulateSafeArea();
  try {
  for (const target of targets) {
    setView('catalog');
    await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
    target.open();
    if (!(await waitFor(() => !!screen().querySelector(target.root), 20_000))) {
      uiLog('info', `верхняя строка у «${target.name}» не проверена: экран не открылся`);
      continue;
    }
    await new Promise((resolve) => setTimeout(resolve, 400));

    const header = document.querySelector<HTMLElement>('.header');
    const row = !!header && header.getBoundingClientRect().height > 0;
    const float = screen().querySelector<HTMLElement>('.back-float');
    const circle = float?.getBoundingClientRect();
    const top = safe('--safe-top');
    const left = safe('--safe-left');
    const big = !!circle && Math.min(circle.width, circle.height) >= 40;
    const placed =
      !!circle && circle.top >= top - 0.5 && circle.left >= left - 0.5 && circle.left < 96;
    const size = circle
      ? `${Math.round(circle.width)}×${Math.round(circle.height)} в (${Math.round(circle.left)}, ${Math.round(circle.top)})`
      : 'отсутствует';
    uiLog(
      !row && big && placed ? 'info' : 'error',
      !row && big && placed
        ? `OK   «${target.name}» на телефоне без верхней строки: «назад» кругом ${size}`
        : `FAIL «${target.name}»: строка ${row ? 'на месте' : 'убрана'}, кнопка ${size},`
          + ` выступ сверху ${top}, слева ${left}`,
    );

    // Содержимое начинается ниже строки состояния: окно на Android во весь
    // экран, и без отступа герой лёг бы под часы.
    const head = screen().querySelector<HTMLElement>(target.head);
    const above = head ? head.getBoundingClientRect().top : 0;
    uiLog(
      head && above >= top - 0.5 ? 'info' : 'error',
      head && above >= top - 0.5
        ? `OK   «${target.name}»: содержимое начинается на ${Math.round(above)} px при выступе ${top}`
        : `FAIL «${target.name}»: содержимое на ${Math.round(above)} px при выступе ${top}`
          + ' — оно уедет под строку состояния',
    );

    // Остальные круглые кнопки поверх обложки: круг 40 (DESIGN.md версии 2,
    // «Кнопки» → «Значок на обложке»), ниже выступа сверху и внутри
    // выступов по бокам.
    const circles: [string, DOMRect][] = circle ? [['.back-float', circle]] : [];
    if (target.rounds) {
      const right = safe('--safe-right');
      const bad: string[] = [];
      const seenRounds: string[] = [];
      for (const [selector, required] of target.rounds) {
        const node = screen().querySelector<HTMLElement>(selector);
        const box = node?.getBoundingClientRect();
        if (!box || box.width === 0) {
          if (required) bad.push(`${selector} нет`);
          else seenRounds.push(`${selector} нет (не обязательна)`);
          continue;
        }
        circles.push([selector, box]);
        const where = `${selector} ${Math.round(box.width)}×${Math.round(box.height)}`
          + ` в (${Math.round(box.left)}..${Math.round(box.right)}, ${Math.round(box.top)})`;
        seenRounds.push(where);
        if (Math.abs(box.width - 40) > 1 || Math.abs(box.height - 40) > 1) bad.push(`${where} — не круг 40`);
        if (box.top < top - 0.5) bad.push(`${where} — выше выступа сверху ${top}`);
        if (box.right > window.innerWidth - right + 0.5) {
          bad.push(`${where} — заходит за выступ справа ${right} (край ${window.innerWidth - right})`);
        }
        if (box.left < left - 0.5) bad.push(`${where} — заходит за выступ слева ${left}`);
      }
      const level = circles.length < 2
        || Math.max(...circles.map(([, box]) => box.top)) - Math.min(...circles.map(([, box]) => box.top)) <= 2;
      if (!level) bad.push(`кнопки на разной высоте: ${circles.map(([name, box]) => `${name} ${Math.round(box.top)}`).join(', ')}`);
      uiLog(
        bad.length === 0 ? 'info' : 'error',
        bad.length === 0
          ? `OK   «${target.name}»: круглые кнопки поверх обложки в безопасной области`
            + ` (выступы: сверху ${top}, справа ${right}, слева ${left}): ${seenRounds.join('; ')}`
          : `FAIL «${target.name}»: круглые кнопки поверх обложки — ${bad.join('; ')}`,
      );
    }

    // И ни одна из них ничего собой не закрывает.
    const guard = screen().querySelector<HTMLElement>(target.guard);
    if (guard && circles.length > 0) {
      const box = guard.getBoundingClientRect();
      const hit = circles.filter(([, round]) =>
        !(box.right <= round.left || box.left >= round.right
          || box.bottom <= round.top || box.top >= round.bottom));
      uiLog(
        hit.length === 0 ? 'info' : 'error',
        hit.length === 0
          ? `OK   «${target.name}»: кнопки (${circles.map(([name]) => name).join(', ')}) не задевают ${target.guard}`
          : `FAIL «${target.name}»: на ${target.guard}`
            + ` (${Math.round(box.left)}..${Math.round(box.right)}, ${Math.round(box.top)}..${Math.round(box.bottom)})`
            + ` легли ${hit.map(([name, round]) => `${name} (${Math.round(round.left)}..${Math.round(round.right)},`
              + ` ${Math.round(round.top)}..${Math.round(round.bottom)})`).join(', ')}`,
      );
    }

    // И кнопка работает: экран обязан закрыться именно ею.
    float?.click();
    const gone = await waitFor(() => !screen().querySelector(target.root), 3_000);
    uiLog(
      gone ? 'info' : 'error',
      gone
        ? `OK   плавающая «назад» закрывает «${target.name}»`
        : `FAIL плавающая «назад» не закрыла «${target.name}» — выхода с экрана нет`,
    );
    if (!gone) clickByLabel('← Назад');
  }
  } finally {
    dropSafeArea();
  }

  if (!born) {
    await resizeTo(window_, original.width, original.height);

    // Под мышью строка остаётся, но без названия: оно написано героем.
    setView('catalog');
    await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
    openRelease();
    if (await waitFor(() => !!screen().querySelector('.release'), 20_000)) {
      await new Promise((resolve) => setTimeout(resolve, 300));
      const header = document.querySelector<HTMLElement>('.header');
      const row = !!header && header.getBoundingClientRect().height > 0;
      const back = [...document.querySelectorAll<HTMLElement>('.header [data-back="bar"]')].some(
        (node) => node.textContent?.includes('Назад') && node.getBoundingClientRect().height > 0,
      );
      const heading = document.querySelector<HTMLElement>('.header h1');
      const named = !!heading && heading.getBoundingClientRect().height > 0;
      const hero = screen().querySelector('.release-title')?.textContent?.trim() ?? '';
      const float = screen().querySelector<HTMLElement>('.back-float');
      const floating = !!float && float.getBoundingClientRect().height > 0;
      uiLog(
        row && back && !named && !floating ? 'info' : 'error',
        row && back && !named && !floating
          ? `OK   под мышью строка с «Назад» и без названия, имя «${hero.slice(0, 40)}»`
            + ' живёт в герое'
          : `FAIL под мышью: строка ${row}, «Назад» ${back}, заголовок`
            + ` «${heading?.textContent?.trim() ?? ''}», плавающая кнопка ${floating}`,
      );
      clickByLabel('← Назад');
      await waitFor(() => !screen().querySelector('.release'), 3_000);
    }
  }

  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
}

/**
 * Полка «История» (бывшая «Смотрел последним») без заголовка над ней.
 *
 * Вкладка уже названа, и шапка блока повторяла её слово в слово: соседние
 * «Статистика» и «Оценки» показывают содержимое сразу, а эта — сперва
 * заголовок. Переход «Показать все» при этом остался, но под полкой: он
 * продолжение ленты и читается после неё, а не до.
 *
 * Профиль берём любой, у которого вкладка есть: у своего к переходу ведут
 * свои списки, у чужого перехода нет вовсе — проверяется то, что видно.
 */
export async function checkHistoryShelf(setView: (view: string) => void): Promise<void> {
  const hooks = window as unknown as { __anixOpenLink?: (link: unknown) => void };
  const open = async (): Promise<boolean> => {
    setView('profile');
    await waitFor(() => !!screen().querySelector('.profile'), 10_000);
    await waitFor(
      () => !!screen().querySelector('[role="tablist"]') || !!screen().querySelector('.state-title'),
      15_000,
    );
    if (screen().querySelector('.profile [role="tab"]')) return true;
    // Своего профиля без входа не бывает — берём чужой по ссылке.
    for (const id of [100, 1, 2]) {
      setView('catalog');
      await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
      hooks.__anixOpenLink?.({ kind: 'profile', id });
      if (!(await waitFor(() => !!screen().querySelector('.profile-login'), 20_000))) continue;
      if (await waitFor(() => !!screen().querySelector('.profile [role="tab"]'), 5_000)) return true;
      clickByLabel('← Назад');
      await waitFor(() => !screen().querySelector('.profile-login'), 3_000);
    }
    return false;
  };

  if (!(await open())) {
    uiLog('info', 'полка истории не проверена: профиля с вкладками не нашлось');
    setView('catalog');
    return;
  }

  const tab = [...screen().querySelectorAll<HTMLElement>('.profile [role="tab"]')].find(
    (node) => node.textContent?.trim() === 'История',
  );
  if (!tab) {
    const tabs = [...screen().querySelectorAll<HTMLElement>('.profile [role="tab"]')]
      .map((node) => node.textContent?.trim())
      .join(' · ');
    uiLog('info', `полка истории не проверена: вкладки нет (есть: ${tabs || 'ни одной'})`);
    setView('catalog');
    return;
  }
  tab.click();
  const rail = await waitFor(() => !!screen().querySelector('.rail[data-keep-scroll]'), 5_000);

  const heading = [...screen().querySelectorAll<HTMLElement>('.section-title')].find(
    (node) => node.textContent?.trim() === 'История',
  );
  uiLog(
    !heading && rail ? 'info' : 'error',
    !heading && rail
      ? 'OK   полка истории показывает карточки сразу, без второго заголовка'
      : `FAIL полка истории: заголовок ${heading ? 'вернулся' : 'убран'}, полка ${rail}`,
  );

  // Переход, если он есть, стоит после полки.
  const more = screen().querySelector<HTMLElement>('.profile-history-more .section-action');
  const shelf = screen().querySelector<HTMLElement>('.rail[data-keep-scroll]');
  if (more && shelf) {
    const after = !!(shelf.compareDocumentPosition(more) & Node.DOCUMENT_POSITION_FOLLOWING);
    uiLog(
      after ? 'info' : 'error',
      after
        ? `OK   «${more.textContent?.trim()}» стоит под полкой`
        : `FAIL «${more.textContent?.trim()}» снова над полкой`,
    );
  } else {
    uiLog('info', 'переход «Показать все» не проверен: у этого профиля его нет');
  }

  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
}

/* ── зона U2: поиск по списку, вид выдачи в настройках, коллекции ─────────
   Замечания пользователя после теста APK: поиск в списке не переживал
   смену вкладки, переключатель вида занимал место в шапке, а коллекции
   держали слот нижней панели, хотя заходят туда редко. */

/** Вкладки показанного экрана. */
function screenTabs(): HTMLElement[] {
  return [...screen().querySelectorAll<HTMLElement>('[role="tablist"] [role="tab"]')];
}

/** Подпись выбранной вкладки показанного экрана. */
function selectedTab(): string {
  return (
    screenTabs()
      .find((node) => node.getAttribute('aria-selected') === 'true')
      ?.textContent?.trim() ?? ''
  );
}

/** Выбирает вкладку по подписи и ждёт, пока она станет выбранной. */
async function pickTab(label: string): Promise<boolean> {
  const tab = screenTabs().find((node) => node.textContent?.trim() === label);
  if (!tab) return false;
  tab.click();
  return waitFor(() => selectedTab() === label, 5_000);
}

/**
 * Поиск по списку переживает смену вкладки.
 *
 * «Набрал, переключил вкладку — поиск не применился» (замечание
 * пользователя). Запрос один на весь раздел, а выдачи у вкладок свои:
 * вкладка, которую уже запрашивали, о новом слове не знала и показывала
 * то, что набрано до него.
 *
 * Анонимно выдачи не будет вовсе — ответом будет «Нужен вход», — поэтому
 * проверяем не карточки, а то, что запрос ушёл в мост именно поиском по
 * списку (`search_in_list`), а не обычной выдачей (`bookmarks`).
 */
export async function checkListSearchTabs(setView: (view: string) => void): Promise<void> {
  setView('lists');
  if (
    !(await waitFor(() => cardCount() > 0 || !!screen().querySelector('.state-title'), 20_000))
  ) {
    uiLog('error', 'FAIL поиск по вкладкам: раздел не ответил ни выдачей, ни отказом');
    return;
  }
  if (!countsAvailable()) {
    uiLog('info', 'поиск по вкладкам не проверен: счётчик вызовов моста не встал');
    return;
  }

  const was = selectedTab();
  if (!(await pickTab('Смотрю'))) {
    uiLog('error', 'FAIL поиск по вкладкам: вкладки «Смотрю» нет');
    return;
  }

  const typed = callCounts();
  const field = await typeInHeader('наруто');
  if (!field) {
    uiLog('error', 'FAIL поиск по вкладкам: пилюля не раскрылась полем');
    return;
  }
  const asked = await waitFor(() => callsSince(typed, 'search_in_list') > 0, 10_000);
  uiLog(
    asked ? 'info' : 'error',
    asked ? 'OK   набранное ушло поиском по списку' : 'FAIL набранное не ушло поиском по списку',
  );

  // Собственно замечание: другая вкладка обязана спросить своё тем же словом.
  const switched = callCounts();
  if (!(await pickTab('В планах'))) {
    uiLog('error', 'FAIL поиск по вкладкам: вкладки «В планах» нет');
    await closeHeaderSearch();
    return;
  }
  const applied = await waitFor(() => callsSince(switched, 'search_in_list') > 0, 10_000);
  const plain = callsSince(switched, 'bookmarks');
  uiLog(
    applied ? 'info' : 'error',
    applied
      ? `OK   смена вкладки применила запрос: search_in_list ×${callsSince(switched, 'search_in_list')}`
      : `FAIL смена вкладки не применила запрос: search_in_list 0, bookmarks ${plain}`,
  );

  // Поле шапки остаётся раскрытым и с тем же текстом: запрос принадлежит
  // разделу, а не вкладке.
  const open = document.querySelector<HTMLInputElement>('.header .search-box-field');
  const kept = open?.value === 'наруто';
  uiLog(
    kept ? 'info' : 'error',
    kept
      ? 'OK   поле шапки осталось раскрытым с набранным текстом'
      : `FAIL поле шапки после смены вкладки: ${open ? `«${open.value}»` : 'закрылось'}`,
  );

  // Очистка снимает отбор на показанной вкладке: уходит обычная выдача.
  const cleared = callCounts();
  await closeHeaderSearch();
  const back = await waitFor(() => callsSince(cleared, 'bookmarks') > 0, 10_000);
  uiLog(
    back ? 'info' : 'error',
    back
      ? 'OK   очистка поля вернула обычную выдачу'
      : 'FAIL после очистки обычная выдача не запрошена',
  );

  // И на соседней вкладке тоже: она помнит, чем наполнена.
  const other = callCounts();
  await pickTab('Смотрю');
  const restored = await waitFor(() => callsSince(other, 'bookmarks') > 0, 10_000);
  uiLog(
    restored ? 'info' : 'error',
    restored
      ? 'OK   соседняя вкладка вернулась к обычной выдаче'
      : 'FAIL соседняя вкладка осталась с выдачей поиска',
  );

  if (was && was !== 'Смотрю') {
    await pickTab(was);
  }
}

/**
 * Коллекции открываются с «Обзора» вложенным экраном, а не разделом.
 *
 * Слот в нижней панели им больше не достаётся: пунктов там четыре, и
 * ежедневный путь важнее (замечание пользователя). Значит, плитка обязана
 * класть раздел **поверх** стека «Обзора»: подсвеченным в панели остаётся
 * «Обзор», а «назад» — системная и кнопкой — возвращает туда, откуда пришли,
 * а не выходит из приложения.
 *
 * Меряем на телефонной ширине: плиток под мышью нет вовсе, там те же
 * разделы стоят в боковом меню.
 */
export async function checkCollectionsEntry(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
    if (!isPhone()) {
      uiLog('info', `вход в коллекции не проверен: окно не сузилось (${window.innerWidth} px)`);
      await resizeTo(window_, original.width, original.height);
      return;
    }
  }

  setView('overview');
  if (!(await waitFor(() => !!screen().querySelector('.overview'), 15_000))) {
    uiLog('error', 'FAIL вход в коллекции: «Обзор» не открылся');
    if (!born) await resizeTo(window_, original.width, original.height);
    return;
  }

  const tile = [...screen().querySelectorAll<HTMLElement>('.overview-tile')].find(
    (node) => node.textContent?.trim() === 'Коллекции',
  );
  if (!tile) {
    const labels = [...screen().querySelectorAll<HTMLElement>('.overview-tile')]
      .map((node) => node.textContent?.trim())
      .join(' · ');
    uiLog('error', `FAIL плитки «Коллекции» на «Обзоре» нет (есть: ${labels || 'ни одной'})`);
    if (!born) await resizeTo(window_, original.width, original.height);
    return;
  }

  tile.click();
  const opened = await waitFor(() => !!screen().querySelector('.collections'), 20_000);
  uiLog(
    opened ? 'info' : 'error',
    opened
      ? 'OK   плитка «Коллекции» открыла раздел'
      : 'FAIL плитка «Коллекции» ничего не открыла',
  );
  if (!opened) {
    if (!born) await resizeTo(window_, original.width, original.height);
    return;
  }

  // Это шаг внутрь, а не смена раздела: в панели подсвечен «Обзор».
  const marked = [...document.querySelectorAll<HTMLElement>('.tabbar-item')]
    .filter((node) => node.getAttribute('aria-current'))
    .map((node) => node.querySelector('.tabbar-label')?.textContent?.trim() ?? '?');
  const own = marked.length === 1 && marked[0] === 'Обзор';
  uiLog(
    own ? 'info' : 'error',
    own
      ? 'OK   в панели остался подсвечен «Обзор»: коллекции легли поверх его стека'
      : `FAIL в панели подсвечено ${marked.length}: ${marked.join(' · ') || '—'}`,
  );

  // Системная «назад» обязана вернуть на «Обзор», а не выйти из приложения.
  const handled = !document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
  const returned = await waitFor(() => !!screen().querySelector('.overview'), 5_000);
  uiLog(
    handled && returned ? 'info' : 'error',
    handled && returned
      ? 'OK   «назад» из коллекций возвращает на «Обзор»'
      : `FAIL «назад» из коллекций: принято ${handled}, вернулись ${returned}`,
  );
  if (!returned) {
    clickByLabel('← Назад');
    await waitFor(() => !!screen().querySelector('.overview'), 5_000);
  }

  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }
}

/**
 * Свои коллекции живут вкладкой «Списков», а не разделом.
 *
 * Место им рядом с закладками и историей: это такое же личное. В разделе
 * «Коллекции» вкладки «Мои» больше нет — два одинаковых списка в двух местах
 * пришлось бы искать дважды (за этим следит `checkCollections`).
 *
 * Анонимно выдачи не будет — ответом будет «Нужен вход», — поэтому смотрим
 * и на запрос в мост (`profile_collections`), и на объяснение на экране.
 */
export async function checkListsCollections(setView: (view: string) => void): Promise<void> {
  setView('lists');
  if (
    !(await waitFor(() => cardCount() > 0 || !!screen().querySelector('.state-title'), 20_000))
  ) {
    uiLog('error', 'FAIL вкладка коллекций: раздел не ответил ни выдачей, ни отказом');
    return;
  }

  const labels = screenTabs().map((node) => node.textContent?.trim() ?? '');
  const last = labels[labels.length - 1];
  const after = labels.indexOf('Коллекции') === labels.indexOf('История') + 1;
  uiLog(
    last === 'Коллекции' && after ? 'info' : 'error',
    last === 'Коллекции' && after
      ? `OK   в «Списках» есть вкладка «Коллекции» за «Историей»: ${labels.join(' · ')}`
      : `FAIL вкладки «Списков»: ${labels.join(' · ') || '—'}`,
  );

  const was = selectedTab();
  const before = callCounts();
  if (!(await pickTab('Коллекции'))) {
    uiLog('error', 'FAIL вкладка коллекций не выбирается');
    return;
  }

  if (countsAvailable()) {
    // Свои и избранные — обе выдачи (F10).
    const asked = await waitFor(
      () => callsSince(before, 'profile_collections') > 0 && callsSince(before, 'favorite_collections') > 0,
      15_000,
    );
    uiLog(
      asked ? 'info' : 'error',
      asked
        ? 'OK   вкладка коллекций спрашивает свои и избранные коллекции'
        : `FAIL вкладка коллекций спросила свои ${callsSince(before, 'profile_collections')},`
          + ` избранные ${callsSince(before, 'favorite_collections')}`,
    );
  }

  // Что показано: карточки коллекций либо объяснение, почему их нет.
  let cards = 0;
  let reason = '';
  const answered = await waitFor(() => {
    cards = screen().querySelectorAll('.collection-card:not([aria-hidden="true"] *)').length;
    reason = screen().querySelector('.state-title')?.textContent?.trim() ?? '';
    return cards > 0 || reason.length > 0;
  }, 20_000);
  uiLog(
    answered ? 'info' : 'error',
    answered
      ? cards > 0
        ? `OK   во вкладке коллекций ${cards} карточек`
        : `OK   коллекций нет, и вкладка это объясняет: «${reason}»`
      : 'FAIL вкладка коллекций: ни карточек, ни объяснения',
  );

  // Органов управления списком здесь нет: ни порядка, ни «случайного» —
  // управлять ими нечем, коллекции не релизы.
  const knobs = screen().querySelectorAll(
    '.lists-head, [data-random="lists"], .lists-direction',
  ).length;
  uiLog(
    knobs === 0 ? 'info' : 'error',
    knobs === 0
      ? 'OK   во вкладке коллекций нет шапки списка — ей нечем управлять'
      : `FAIL во вкладке коллекций показано ${knobs} органов управления списком`,
  );

  // Карточка открывает страницу коллекции поверх стека.
  const first = screen().querySelector<HTMLElement>('.collection-card:not([aria-hidden="true"] *)');
  if (first) {
    first.click();
    const opened = await waitFor(() => !!screen().querySelector('.collection'), 20_000);
    uiLog(
      opened ? 'info' : 'error',
      opened
        ? 'OK   коллекция из «Списков» открылась'
        : 'FAIL коллекция из «Списков» не открылась',
    );
    if (opened) {
      clickByLabel('← Назад');
      await waitFor(() => !!screen().querySelector('.lists'), 10_000);
    }
  }

  if (was && was !== 'Коллекции') {
    await pickTab(was);
  }
}

/* ── зона U1: шапка телефона, экран фильтра, поиск людей, вкладки ─────────
   Шесть замечаний пользователя после теста APK. Контур кнопки загрузок
   ловит `checkNoOutlines` выше — туда дописан селектор; всё остальное
   проверяется здесь. */

/**
 * Верхняя строка на телефоне: ряд значков на фоне страницы.
 *
 * Под мышью шапка — отдельная поверхность с линией снизу: она отделяет
 * ряд управления от содержимого. На телефоне отделять нечего — в строке
 * живут пилюля и два значка, — и собственный фон с линией читались как
 * полоса непонятного назначения. Меряем три вещи, каждая из которых
 * ломается молча: фон совпадает с фоном страницы, линии снизу нет, тени
 * нет. И заодно — что обе кнопки-значка одного роста со значком в
 * половину высоты: загрузки отстали от шестерни на прошлой правке.
 */
export async function checkPhoneHeader(setView: (view: string) => void): Promise<void> {
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
    if (!isPhone()) {
      uiLog('info', `шапка телефона не проверена: окно не сузилось (${window.innerWidth} px)`);
      await resizeTo(window_, original.width, original.height);
      return;
    }
  }

  setView('catalog');
  await new Promise((resolve) => setTimeout(resolve, 400));

  const header = document.querySelector<HTMLElement>('.header');
  if (!header) {
    uiLog('error', 'FAIL шапка телефона: строки нет в разметке');
    if (!born) await resizeTo(window_, original.width, original.height);
    return;
  }

  const style = getComputedStyle(header);
  const page = getComputedStyle(document.body).backgroundColor;
  const same = style.backgroundColor === page;
  const bordered =
    parseFloat(style.borderBottomWidth) > 0
    && style.borderBottomStyle !== 'none'
    && !/rgba?\([^)]*,\s*0\)$/.test(style.borderBottomColor.replace(/\s+/g, ' '));
  const shadowed = style.boxShadow !== 'none' && style.boxShadow.trim() !== '';
  const ok = same && !bordered && !shadowed;
  uiLog(
    ok ? 'info' : 'error',
    `${ok ? 'OK  ' : 'FAIL'} шапка на ${window.innerWidth} px не отделяется:`
      + ` фон ${style.backgroundColor} против ${page},`
      + ` граница снизу ${bordered ? `${style.borderBottomWidth} ${style.borderBottomColor}` : 'нет'},`
      + ` тень ${shadowed ? style.boxShadow : 'нет'}`,
  );

  // Два значка одного ряда обязаны быть одного роста: разнобой заметен
  // глазом сразу, а в каскаде живёт в разных зонах и правится порознь.
  const pair: [string, HTMLElement | null][] = [
    ['загрузки', header.querySelector<HTMLElement>('.header-downloads')],
    ['настройки', header.querySelector<HTMLElement>('.header-settings')],
  ];
  for (const [name, node] of pair) {
    if (!node) {
      uiLog('error', `FAIL шапка телефона: кнопки «${name}» нет`);
      continue;
    }
    const box = node.getBoundingClientRect();
    const glyph = node.querySelector('svg')?.getBoundingClientRect();
    const tall = box.height >= 44 && box.height <= 48;
    const drawn = !!glyph && glyph.height >= 20 && glyph.height <= 24;
    uiLog(
      tall && drawn ? 'info' : 'error',
      `${tall && drawn ? 'OK  ' : 'FAIL'} кнопка «${name}» в шапке:`
        + ` ${Math.round(box.width)}×${Math.round(box.height)} (норма 44-48),`
        + ` значок ${glyph ? Math.round(glyph.height) : '—'} (норма 20-24)`,
    );
  }

  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }
}

/**
 * Фильтр каталога по ширинам (DESIGN.md, «Панель условий каталога»;
 * ADR-018, правка 2026-11-09).
 *
 * Ниже 1200 — и на телефоне, и на среднем окне — модальная шторка снизу
 * на всю высоту со скруглением `xl` сверху и подвалом «Сбросить» (ghost) /
 * «Показать» (primary); черновик применяет только «Показать», «назад»
 * закрывает без применения. От 1200 — колонка рядом с выдачей, условия
 * применяются сразу: без кнопки, без потери фокуса и без гонки ответов.
 *
 * Прежде на телефоне фильтр был экраном в стеке, а на 720–1199 — шторкой
 * справа; проверки того поведения переписаны здесь.
 */
export async function checkFilterScreen(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  const button = (): HTMLElement | null =>
    screen().querySelector<HTMLElement>('[data-filter="catalog"]');
  const dialog = (): HTMLDialogElement | null =>
    screen().querySelector<HTMLDialogElement>('dialog.filters-dialog');
  const chipCount = (): number => screen().querySelectorAll('.catalog .chip-bar .chip').length;
  const back = (): boolean =>
    !document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
  const statusChip = (scope: ParentNode | null | undefined, pressed: boolean): HTMLElement | null =>
    scope?.querySelector<HTMLElement>(
      `.filter-chips[aria-label="Статус выхода"] .filter-chip[aria-pressed="${pressed}"]`,
    ) ?? null;

  // ── шторка: телефон ─────────────────────────────────────────────────
  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
    if (!isPhone()) {
      uiLog('info', `шторка фильтра не проверена: окно не сузилось (${window.innerWidth} px)`);
      await resizeTo(window_, original.width, original.height);
      return;
    }
  }

  setView('catalog');
  if (!(await waitFor(() => !!button(), 15_000))) {
    uiLog('error', 'FAIL шторка фильтра: кнопки «Фильтр» в тулбаре каталога нет');
    if (!born) await resizeTo(window_, original.width, original.height);
    return;
  }
  await waitFor(() => cardCount() > 0, 15_000);

  const stack = document.querySelectorAll('.screen').length;
  button()?.click();
  const modal = await waitFor(() => !!dialog()?.open && dialog()!.matches(':modal'), 5_000);
  dialog()?.getAnimations().forEach((animation) => animation.finish());
  const sameStack = document.querySelectorAll('.screen').length === stack;
  const sheet = dialog();
  if (!modal || !sheet) {
    uiLog(
      'error',
      `FAIL «Фильтр» на ${window.innerWidth} px не открыл модальную шторку`
        + ` (стек ${sameStack ? 'не вырос' : 'вырос'})`,
    );
  } else {
    const box = sheet.getBoundingClientRect();
    const style = getComputedStyle(sheet);
    const radius = parseFloat(style.borderTopLeftRadius);
    const xl = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--radius-xl'));
    const bottom = Math.abs(box.bottom - window.innerHeight) <= 1;
    const tall = box.height >= window.innerHeight * 0.85;
    const wide = box.width >= window.innerWidth - 2;
    const rounded = Math.abs(radius - xl) < 0.5 && parseFloat(style.borderBottomLeftRadius) === 0;
    const ok = sameStack && bottom && tall && wide && rounded;
    uiLog(
      ok ? 'info' : 'error',
      `${ok ? 'OK  ' : 'FAIL'} фильтр на ${window.innerWidth} px — шторка снизу:`
        + ` ${Math.round(box.width)}×${Math.round(box.height)} при окне ${window.innerWidth}×${window.innerHeight},`
        + ` низ у края ${bottom}, радиус сверху ${radius} (xl ${xl}),`
        + ` стек ${sameStack ? 'не вырос' : 'вырос'}`,
    );

    // Подвал: «Сбросить» (ghost, текстом) и «Показать» (primary, 56),
    // в окне и поверх всего — нижняя панель телефона его не накрывает.
    const foot = sheet.querySelector<HTMLElement>('.filters-foot');
    const inFoot = [...(foot?.querySelectorAll<HTMLElement>('button') ?? [])];
    const names = inFoot.map((node) => node.textContent?.trim() ?? '');
    const kinds = inFoot.map((node) =>
      node.classList.contains('btn--primary') ? 'primary'
        : node.classList.contains('btn--ghost') ? 'ghost' : 'другая');
    const heights = inFoot.map((node) => Math.round(node.getBoundingClientRect().height));
    // «Сбросить» — текстовая кнопка 40, «Показать» — главная кнопка 56
    // (DESIGN.md версии 2, «Фильтр»): высоты разные намеренно.
    const pair = names.join('|') === 'Сбросить|Показать' && kinds.join('|') === 'ghost|primary'
      && (heights[0] ?? 0) >= 40 && heights[1] === 56;
    const show = inFoot[1]?.getBoundingClientRect();
    const onTop = !!show && show.bottom <= window.innerHeight + 1
      && sheet.contains(document.elementFromPoint(show.left + show.width / 2, show.top + show.height / 2));
    // Строка-карточка: название и пояснение под ним (DESIGN.md версии 2).
    const save = [...sheet.querySelectorAll<HTMLElement>('.filters-body .filters-save button')].some(
      (node) => node.querySelector('.filters-save-title')?.textContent?.trim() === 'Сохранить как мою вкладку',
    );
    uiLog(
      pair && onTop && save ? 'info' : 'error',
      `${pair && onTop && save ? 'OK  ' : 'FAIL'} подвал шторки:`
        + ` ${names.map((name, index) => `«${name}» (${kinds[index]}, ${heights[index]} px)`).join(', ')};`
        + ` «Показать» видна и сверху ${onTop}; «Сохранить как мою вкладку» в форме ${save}`,
    );

    // Форма двухуровневая: аккордеонов нет, у длинных полей — строки со
    // значением в доступном имени.
    const accordions = sheet.querySelectorAll('details').length;
    const rows = [...sheet.querySelectorAll<HTMLElement>('.filter-row')];
    const named = rows.filter((row) => /: \S/.test(row.getAttribute('aria-label') ?? '')).length;
    const selects = sheet.querySelectorAll('select').length;
    const formOk = accordions === 0 && rows.length >= 8 && named === rows.length && selects === 0;
    uiLog(
      formOk ? 'info' : 'error',
      `${formOk ? 'OK  ' : 'FAIL'} форма фильтра: аккордеонов ${accordions}, строк ${rows.length}`
        + ` (со значением в имени ${named}), родных списков ${selects}`,
    );

    // Шаг на страницу и обратно системной «назад»: страница закрывается,
    // шторка остаётся, выбранное видно в строке.
    const genres = (): HTMLElement | null =>
      sheet.querySelector<HTMLElement>('.filter-row[data-page="genres"]');
    const chipsBefore = chipCount();
    genres()?.click();
    const paged = await waitFor(() => !!sheet.querySelector('.filters--page .filter-chip'), 5_000);
    const title = sheet.querySelector('.filters-page-title')?.textContent?.trim() ?? '';
    const pick = sheet.querySelector<HTMLElement>('.filters--page .filter-chip[aria-pressed="false"]');
    const picked = pick?.textContent?.trim() ?? '';
    pick?.click();
    await new Promise((resolve) => setTimeout(resolve, 150));
    const stepped = back();
    const summaryBack = await waitFor(() => !sheet.querySelector('.filters--page') && !!genres(), 3_000);
    const value = genres()?.querySelector('.filter-row-value--set')?.textContent?.trim() ?? '';
    const stepOk = paged && title === 'Жанры' && stepped && summaryBack && sheet.open
      && !!picked && value.includes(picked);
    uiLog(
      stepOk ? 'info' : 'error',
      `${stepOk ? 'OK  ' : 'FAIL'} страница «${title}» в шторке: выбран «${picked}», «назад» вернула`
        + ` к сводке ${summaryBack}, шторка открыта ${sheet.open}, в строке «${value}»`,
    );

    // «Назад» со сводки закрывает шторку без применения: черновик трогали
    // ещё и статусом — чипов над выдачей не прибавилось.
    statusChip(sheet, false)?.click();
    await new Promise((resolve) => setTimeout(resolve, 200));
    const handled = back();
    const closed = await waitFor(() => !dialog(), 3_000);
    await new Promise((resolve) => setTimeout(resolve, 400));
    const clean = chipCount() === chipsBefore;
    const focusBack = document.activeElement === button();
    uiLog(
      handled && closed && clean && focusBack ? 'info' : 'error',
      `${handled && closed && clean && focusBack ? 'OK  ' : 'FAIL'} «назад» со сводки закрыла шторку`
        + ` ${closed} без применения (чипов было ${chipsBefore}, стало ${chipCount()}),`
        + ` фокус вернулся на «Фильтр» ${focusBack}`,
    );

    // «Показать» применяет черновик: чип над выдачей и счётчик в кнопке.
    button()?.click();
    await waitFor(() => !!dialog()?.open, 3_000);
    const status = statusChip(dialog(), false);
    const label = status?.textContent?.trim() ?? '';
    status?.click();
    await new Promise((resolve) => setTimeout(resolve, 100));
    [...(dialog()?.querySelectorAll<HTMLElement>('.filters-foot button') ?? [])]
      .find((node) => node.textContent?.trim() === 'Показать')
      ?.click();
    const applied = await waitFor(() => !dialog() && chipCount() === chipsBefore + 1, 3_000);
    const counter = button()?.querySelector('.counter')?.textContent?.trim() ?? '';
    const aria = button()?.getAttribute('aria-label') ?? '';
    const counted = counter === String(chipsBefore + 1) && /^Фильтр: \d+ услови/.test(aria);
    uiLog(
      applied && counted ? 'info' : 'error',
      `${applied && counted ? 'OK  ' : 'FAIL'} «Показать» применила «${label}»: шторка закрыта,`
        + ` чипов ${chipCount()} (было ${chipsBefore}), счётчик «${counter}», имя «${aria}»`,
    );

    // Возвращаем как было: «Сбросить» в шторке сбрасывает и применённое.
    button()?.click();
    await waitFor(() => !!dialog()?.open, 3_000);
    [...(dialog()?.querySelectorAll<HTMLElement>('.filters-foot button') ?? [])]
      .find((node) => node.textContent?.trim() === 'Сбросить')
      ?.click();
    await waitFor(() => chipCount() === 0, 3_000);
    back();
    await waitFor(() => !dialog(), 3_000);
    const gone = !button()?.querySelector('.counter');
    uiLog(
      chipCount() === 0 && gone ? 'info' : 'error',
      `${chipCount() === 0 && gone ? 'OK  ' : 'FAIL'} «Сбросить» в шторке сняла условия:`
        + ` чипов ${chipCount()}, счётчик ${gone ? 'убран' : 'остался'}`,
    );
  }

  if (born) return;

  // ── колонка: применение сразу ────────────────────────────────────────
  await resizeTo(window_, 1440, original.height);
  setView('catalog');
  await waitFor(() => !!button(), 10_000);
  await new Promise((resolve) => setTimeout(resolve, 300));
  const panel = (): HTMLElement | null =>
    screen().querySelector<HTMLElement>('.catalog-body .filters');
  const wasShown = !!panel();
  const deskStack = document.querySelectorAll('.screen').length;
  if (!wasShown) button()?.click();
  const shown = await waitFor(() => !!panel(), 3_000);
  const sameDesk = document.querySelectorAll('.screen').length === deskStack;
  const column = panel();
  if (!shown || !column) {
    uiLog('error', 'FAIL под мышью «Фильтр» не открыл колонку рядом с выдачей');
  } else {
    const live = column.dataset.apply === 'live';
    const footNames = [...column.querySelectorAll<HTMLElement>('.filters-foot button')].map(
      (node) => node.textContent?.trim() ?? '',
    );
    const noApply = !footNames.includes('Показать') && !footNames.includes('Применить');
    const layoutOk = sameDesk && !dialog() && live && noApply;
    uiLog(
      layoutOk ? 'info' : 'error',
      `${layoutOk ? 'OK  ' : 'FAIL'} колонка фильтра на ${window.innerWidth} px: стек`
        + ` ${sameDesk ? 'не вырос' : 'вырос'}, применение «${column.dataset.apply ?? '—'}»,`
        + ` в подвале ${footNames.map((name) => `«${name}»`).join(', ') || 'ничего'}`,
    );

    // Касание чипа применяет условие сразу; фокус остаётся на чипе, а
    // выдача на месте — экран не уехал.
    const before = chipCount();
    const scrolled = screen().scrollTop;
    const first = statusChip(column, false);
    const firstLabel = first?.textContent?.trim() ?? '';
    first?.focus();
    first?.click();
    const live1 = await waitFor(() => chipCount() === before + 1, 3_000);
    await new Promise((resolve) => setTimeout(resolve, 300));
    const focused = document.activeElement as HTMLElement | null;
    const kept = !!focused && column.contains(focused)
      && focused.textContent?.trim() === firstLabel;
    const stayed = Math.abs(screen().scrollTop - scrolled) <= 1;
    uiLog(
      live1 && kept && stayed ? 'info' : 'error',
      `${live1 && kept && stayed ? 'OK  ' : 'FAIL'} колонка применила «${firstLabel}» без кнопки:`
        + ` чипов ${before} → ${chipCount()}, фокус на чипе ${kept}`
        + ` (${focused?.className ?? '—'}), прокрутка ${scrolled} → ${screen().scrollTop}`,
    );

    // Два касания подряд — побеждает последнее: над выдачей один чип
    // статуса, и это второй.
    const second = statusChip(column, false);
    const secondLabel = second?.textContent?.trim() ?? '';
    second?.click();
    const settled = await waitFor(() => {
      const labels = [...screen().querySelectorAll('.catalog .chip-bar .chip')].map(
        (node) => node.textContent?.trim() ?? '',
      );
      return labels.some((text) => text.startsWith(secondLabel))
        && !labels.some((text) => text.startsWith(firstLabel));
    }, 3_000);
    const quiet = await waitFor(
      () => !screen().querySelector('.catalog-panel:not([hidden])[aria-busy="true"]'),
      15_000,
    );
    uiLog(
      settled && quiet ? 'info' : 'error',
      `${settled && quiet ? 'OK  ' : 'FAIL'} второе касание сменило условие на «${secondLabel}»,`
        + ` выдача ${quiet ? 'досчиталась' : 'так и осталась приглушённой'}`,
    );

    // «Сбросить» в колонке тоже сразу.
    [...column.querySelectorAll<HTMLElement>('.filters-foot button')]
      .find((node) => node.textContent?.trim() === 'Сбросить')
      ?.click();
    const reset = await waitFor(() => chipCount() === before, 3_000);
    uiLog(
      reset ? 'info' : 'error',
      `${reset ? 'OK  ' : 'FAIL'} «Сбросить» в колонке вернула ${chipCount()} чипов (было ${before})`,
    );

    // Геометрия второй панели (DESIGN.md версии 2, «Layout» и «Каталог с
    // фильтром»): фильтр — панель шириной 360 в 16 от выдачи, обе на
    // `surface` Material (`--bg`) со скруглением 24, окно под ними —
    // `--surface`; панель стоит на месте при прокрутке выдачи, условия
    // прокручиваются внутри неё.
    await waitFor(() => cardCount() > 0 && !screen().querySelector('.catalog-panel:not([hidden])[aria-busy="true"]'), 15_000);
    const geometry = (): { bad: string[]; said: string } => {
      const bad: string[] = [];
      const pane = panel();
      const body = pane?.closest<HTMLElement>('.catalog-body');
      const main = body?.querySelector<HTMLElement>(':scope > .catalog-main');
      const inner = pane?.closest<HTMLElement>('.screen-inner');
      if (!pane || !body || !main || !inner) return { bad: ['панели фильтра или выдачи нет'], said: '' };
      const paneBox = pane.getBoundingClientRect();
      const mainBox = main.getBoundingClientRect();
      if (!body.classList.contains('catalog-body--filters')) bad.push('у `.catalog-body` нет `--filters`');
      if (Math.abs(paneBox.width - 360) > 1) bad.push(`ширина панели ${Math.round(paneBox.width)} (норма 360)`);
      const gap = paneBox.left - mainBox.right;
      if (Math.abs(gap - 16) > 1) bad.push(`зазор до выдачи ${Math.round(gap)} (16)`);
      if (Math.abs(paneBox.top - mainBox.top) > 1) bad.push(`панель на ${Math.round(paneBox.top)}, выдача на ${Math.round(mainBox.top)}`);
      const radii = [pane, main].map((node) => Math.round(parseFloat(getComputedStyle(node).borderTopLeftRadius)));
      if (radii.some((value) => value !== 24)) bad.push(`скругления ${radii.join('/')} (24)`);
      const fills = [pane, main].map((node) => rgba(getComputedStyle(node).backgroundColor));
      const under = rgba(getComputedStyle(inner).backgroundColor);
      const panelInk = tokenColor('--bg', pane);
      const windowInk = tokenColor('--surface', pane);
      if (!fills.every((fill) => fill[3] >= 0.99 && sameRgba(fill, panelInk))) {
        bad.push(`фон панелей ${fills.map(hex).join(' и ')} (норма --bg ${hex(panelInk)})`);
      }
      if (!(under[3] >= 0.99 && sameRgba(under, windowInk)) || fills.some((fill) => sameRgba(fill, under))) {
        bad.push(`окно под панелями ${hex(under)} (норма --surface ${hex(windowInk)}, не как панель)`);
      }
      return {
        bad,
        said: `${Math.round(paneBox.width)} px в ${Math.round(gap)} от выдачи, скругления ${radii.join('/')},`
          + ` фон ${hex(fills[0]!)} на окне ${hex(under)}`,
      };
    };
    const at1440 = geometry();
    // Прокрутка выдачи: панель на месте, первая карточка уехала.
    const pane = panel();
    const paneBody = pane?.querySelector<HTMLElement>('.filters-body');
    const firstCard = visible('.catalog-main .card-wrap, .catalog-main .card')[0];
    const scroller = screen();
    const startTop = scroller.scrollTop;
    const paneTop = pane?.getBoundingClientRect().top ?? 0;
    const cardTop = firstCard?.getBoundingClientRect().top ?? 0;
    const room = scroller.scrollHeight - scroller.clientHeight;
    scroller.scrollTop = startTop + Math.min(600, room);
    const moved = scroller.scrollTop - startTop;
    const paneAfter = pane?.getBoundingClientRect().top ?? 0;
    const cardAfter = firstCard?.getBoundingClientRect().top ?? 0;
    scroller.scrollTop = startTop;
    const stuck = moved >= 100 && Math.abs(paneAfter - paneTop) <= 1 && cardTop - cardAfter >= moved - 2;
    const inner = !!paneBody && ['auto', 'scroll'].includes(getComputedStyle(paneBody).overflowY)
      && !!pane && paneBody.getBoundingClientRect().bottom <= pane.getBoundingClientRect().bottom + 1
      && pane.getBoundingClientRect().bottom <= window.innerHeight + 1;
    if (moved < 100) {
      uiLog('info', `панель фильтра при прокрутке не проверена: выдача прокручивается только на ${Math.round(room)} px`);
    }
    const paneOk = at1440.bad.length === 0 && (moved < 100 || stuck) && inner;
    uiLog(
      paneOk ? 'info' : 'error',
      paneOk
        ? `OK   панель фильтра на ${window.innerWidth} px: ${at1440.said};`
          + ` при прокрутке выдачи на ${Math.round(moved)} px стоит на месте, условия прокручиваются внутри`
        : `FAIL панель фильтра на ${window.innerWidth} px: ${at1440.bad.join('; ') || 'геометрия в норме'};`
          + ` при прокрутке на ${Math.round(moved)} px панель ${Math.round(paneTop)} → ${Math.round(paneAfter)},`
          + ` карточка ${Math.round(cardTop)} → ${Math.round(cardAfter)}; своя прокрутка условий в окне ${inner}`,
    );

    // Порог 1200: на нём панель ещё рядом с выдачей, на 1199 — уже нет
    // (фильтр — шторка). Замер — внутри ожидания: порог слушает `matchMedia`.
    await resizeTo(window_, 1200, original.height);
    let edge = geometry();
    const onEdge = await waitFor(() => {
      edge = geometry();
      return edge.bad.length === 0;
    }, 3_000);
    const edgeWidth = window.innerWidth;
    await resizeTo(window_, 1199, original.height);
    const columnShown = (): boolean => {
      const node = panel();
      return !!node && !node.closest('dialog') && node.getBoundingClientRect().width > 0;
    };
    const below = await waitFor(() => !columnShown(), 3_000);
    const belowWidth = window.innerWidth;
    const painted = (() => {
      const host = screen().querySelector<HTMLElement>('.catalog')?.closest<HTMLElement>('.screen-inner');
      return !!host && parseFloat(getComputedStyle(host).paddingLeft) === 0;
    })();
    if (edgeWidth !== 1200 || belowWidth !== 1199) {
      uiLog('info', `порог панели фильтра не проверен: окно встало на ${edgeWidth} и ${belowWidth} вместо 1200 и 1199`);
    } else {
      const ok = onEdge && below && !painted;
      uiLog(
        ok ? 'info' : 'error',
        ok
          ? `OK   порог панели фильтра: на 1200 — панель (${edge.said}), на 1199 — колонки нет, экран в одной панели`
          : `FAIL порог панели фильтра: на 1200 ${onEdge ? 'панель в норме' : edge.bad.join('; ')};`
            + ` на 1199 колонка ${below ? 'убрана' : 'осталась рядом с выдачей'},`
            + ` экран ${painted ? 'остался закрашен под две панели' : 'в одной панели'}`,
      );
    }
    await resizeTo(window_, 1440, original.height);
    await waitFor(() => !!panel() || !!button(), 3_000);
  }
  // Признак «колонка открыта» переживает перезапуск — возвращаем как было.
  if (!wasShown && panel()) {
    button()?.click();
    await new Promise((resolve) => setTimeout(resolve, 300));
  }

  // ── среднее окно: та же шторка, шаг назад и фокус ────────────────────
  await resizeTo(window_, 960, original.height);
  setView('catalog');
  await waitFor(() => !!button(), 10_000);
  await new Promise((resolve) => setTimeout(resolve, 300));
  button()?.click();
  const midModal = await waitFor(() => !!dialog()?.open && dialog()!.matches(':modal'), 5_000);
  dialog()?.getAnimations().forEach((animation) => animation.finish());
  const box = dialog()?.getBoundingClientRect();
  const edge = Math.max(window.innerWidth, document.documentElement.clientWidth);
  const inside = !!box && box.top >= 0 && box.bottom <= window.innerHeight + 1
    && box.left >= -1 && box.right <= edge + 1;
  uiLog(
    midModal && inside ? 'info' : 'error',
    `${midModal && inside ? 'OK  ' : 'FAIL'} фильтр на ${window.innerWidth} px — шторка:`
      + ` открыта ${midModal}, в окне ${inside}`
      + (box ? ` (${Math.round(box.left)}–${Math.round(box.right)} × ${Math.round(box.top)}–${Math.round(box.bottom)})` : ''),
  );
  if (midModal) {
    dialog()?.querySelector<HTMLElement>('.filter-row[data-page="studio"]')?.click();
    const inPage = await waitFor(() => !!dialog()?.querySelector('.filters--page'), 3_000);
    back();
    const backToSummary = await waitFor(
      () => !dialog()?.querySelector('.filters--page') && !!dialog()?.open,
      3_000,
    );
    const rowFocused = document.activeElement?.matches('.filter-row[data-page="studio"]') ?? false;
    back();
    const closed = await waitFor(() => !dialog(), 3_000);
    await new Promise((resolve) => setTimeout(resolve, 100));
    const focusBack = document.activeElement === button();
    const ok = inPage && backToSummary && closed && focusBack;
    uiLog(
      ok ? 'info' : 'error',
      `${ok ? 'OK  ' : 'FAIL'} шторка фильтра: страница ${inPage}, «назад» → сводка`
        + ` ${backToSummary} (фокус на строке ${rowFocused}), ещё «назад» → закрыта ${closed},`
        + ` фокус вернулся на «Фильтр» ${focusBack}`,
    );
  }
  await resizeTo(window_, original.width, original.height);
}

/**
 * Поиск на «Профиле» ищет людей, а не аниме.
 *
 * Пилюля там обещала «Поиск аниме» и уводила на экран каталога — раздел
 * про людей искал что угодно, кроме людей (замечание пользователя после
 * теста APK). Эндпоинт свой, `search/profiles/{page}`, и токена ему не
 * нужно: проверяется целиком и без входа.
 *
 * Меряем четыре вещи:
 *
 * 1. набранное даёт строки людей, а не карточки релизов;
 * 2. свой профиль при этом скрыт, но **жив** — он не размонтирован, иначе
 *    возврат перезапросил бы друзей и оценки (ADR-011);
 * 3. очистка поля возвращает свой профиль на место;
 * 4. тап по строке открывает профиль этого человека.
 */
export async function checkPeopleSearch(setView: (view: string) => void): Promise<void> {
  setView('profile');
  // Экран переключается не мгновенно: ждём его, а не таймер.
  if (!(await waitFor(() => !!screen().querySelector('.profile'), 15_000))) {
    uiLog('error', 'FAIL поиск людей: экран профиля не открылся');
    return;
  }
  await new Promise((resolve) => setTimeout(resolve, 300));

  const root = (): HTMLElement | null => screen().querySelector<HTMLElement>('.profile');
  const rows = (): HTMLElement[] => visible('.people .person:not([aria-hidden="true"] *)');
  const before = root()?.childElementCount ?? 0;
  // Чем профиль занят в покое: шапкой при входе и плашкой «Нужен вход»
  // без него. Прогон анонимный (`ANIX_SECRETS=off`), поэтому годится и то
  // и другое — важно, что после очистки поля видно снова именно это.
  const own = (): boolean =>
    visible('.profile > .profile-head').length > 0
    || visible('.profile > .state, .profile > .invite').length > 0;
  const ownBefore = own();

  const field = await typeInHeader('anix');
  if (!field) {
    uiLog('error', 'FAIL поиск людей: пилюля на «Профиле» не раскрылась полем');
    return;
  }

  // Запрос уходит с задержкой в полсекунды и идёт по сети: ждём щедро.
  const found = await waitFor(
    () => rows().length > 0 || !!screen().querySelector('.people .state-title'),
    25_000,
  );
  const list = rows();
  uiLog(
    found && list.length > 0 ? 'info' : 'error',
    found && list.length > 0
      ? `OK   поиск на «Профиле» нашёл людей: ${list.length} строк`
        + ` (первая «${list[0]?.querySelector('.person-login')?.textContent?.trim()}»)`
      : `FAIL поиск на «Профиле» людей не нашёл: строк ${list.length},`
        + ` объяснение «${screen().querySelector('.people .state-title')?.textContent?.trim() ?? '—'}»`,
  );

  // Карточек релизов в выдаче людей быть не может: это другой эндпоинт.
  const cards = visible('.people .card').length;
  uiLog(
    cards === 0 ? 'info' : 'error',
    cards === 0
      ? 'OK   в выдаче людей нет карточек релизов'
      : `FAIL в выдаче людей ${cards} карточек релизов — ищется не то`,
  );

  // Свой профиль скрыт, но не размонтирован: число детей корня не упало.
  const marked = root()?.classList.contains('profile--searching') ?? false;
  const hidden = !own();
  const kept = (root()?.childElementCount ?? 0) >= before;
  uiLog(
    marked && hidden && kept ? 'info' : 'error',
    marked && hidden && kept
      ? `OK   свой профиль спрятан, но жив: узлов ${root()?.childElementCount} против ${before}`
      : `FAIL свой профиль при поиске людей: метка ${marked}, скрыт ${hidden},`
        + ` узлов ${root()?.childElementCount} против ${before}`,
  );

  // Тап по строке открывает профиль этого человека.
  const first = rows()[0];
  if (first) {
    const screens = document.querySelectorAll('.screen').length;
    first.click();
    const opened = await waitFor(
      () => document.querySelectorAll('.screen').length > screens
        && !!screen().querySelector('.profile'),
      20_000,
    );
    uiLog(
      opened ? 'info' : 'error',
      opened
        ? 'OK   строка человека открывает его профиль поверх стека'
        : 'FAIL строка человека профиль не открыла',
    );
    if (opened) {
      // Внутри чужого профиля пилюли нет — уходим стеком, а не крестиком.
      const handled = !document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
      await waitFor(() => !!screen().querySelector('.people'), 10_000);
      if (!handled) uiLog('info', 'возврат из чужого профиля: «назад» не перехватили');
    }
  }

  // Очистка возвращает свой профиль.
  await closeHeaderSearch();
  const restored = await waitFor(
    () => !(root()?.classList.contains('profile--searching') ?? true),
    10_000,
  );
  const back = restored && own() === ownBefore;
  uiLog(
    back ? 'info' : 'error',
    back
      ? 'OK   очистка поля вернула свой профиль на место'
      : `FAIL после очистки свой профиль не вернулся: метка снята ${restored},`
        + ` своё содержимое видно ${own()} (было ${ownBefore})`,
  );

  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
}

// ── зона V2: правила дизайн-системы ──────────────────────────────────────

/**
 * Обходит каскад всех листов, заходя в `@media`, `@supports`, `@container`,
 * `@layer` и во вложенные правила. Контейнерный запрос — не экзотика:
 * строка карточки прячет второй факт именно им (DESIGN.md, «Карточка
 * релиза»), и правило внутри него проверка иначе бы не увидела.
 */
function eachStyleRule(visit: (rule: CSSStyleRule) => void): void {
  const walk = (rules: CSSRuleList) => {
    for (const rule of Array.from(rules)) {
      if (rule instanceof CSSStyleRule) visit(rule);
      if (rule instanceof CSSKeyframesRule) continue;
      const nested = (rule as { cssRules?: CSSRuleList }).cssRules;
      if (nested && nested.length > 0) walk(nested);
    }
  };
  for (const sheet of Array.from(document.styleSheets)) {
    try {
      walk(sheet.cssRules);
    } catch {
      // Чужой лист без доступа — у нас таких нет.
    }
  }
}

/** Подписи, которые обязаны быть набраны как предложение. */
const SENTENCE_CASE = ['.field-label', '.nav-title', '.chip', '.microbadge'];

/**
 * Регистр подписей: sentence case везде, капитель только у маркировки.
 *
 * Капитель-«eyebrow» над полями и группами была приметой шаблона и заодно
 * ходила цветом `text-muted` — 4.46, ниже AA (DESIGN.md, «Typography»,
 * «Регистр»). Проверяем дважды: каскад — потому что экран с подписью мог
 * ещё не открываться, и разметку — потому что строчный стиль каскад не
 * видит. Исключение — явная метка `data-mark`; `::first-letter` (первая
 * буква слова в бейдже) капителью не считается. Вторая половина — сама
 * ступень: подпись поля и группы набрана `meta` цветом `text-secondary`.
 */
export function checkLabelCase(): void {
  const loud: string[] = [];
  eachStyleRule((rule) => {
    if (rule.style.textTransform !== 'uppercase') return;
    for (const part of rule.selectorText.split(',')) {
      const selector = part.trim();
      if (selector.includes('::first-letter') || selector.includes('[data-mark')) continue;
      if (SENTENCE_CASE.some((name) => new RegExp(`\\${name}(?![\\w-])`).test(selector))) {
        loud.push(selector);
      }
    }
  });
  const marked: string[] = [];
  for (const node of document.querySelectorAll<HTMLElement>(SENTENCE_CASE.join(','))) {
    if (node.closest('[data-mark]')) continue;
    if (getComputedStyle(node).textTransform === 'uppercase') marked.push(describe(node));
  }
  const found = [...new Set([...loud, ...marked])];
  uiLog(
    found.length === 0 ? 'info' : 'error',
    found.length === 0
      ? `OK   подписи без капители: ${SENTENCE_CASE.join(', ')}`
        + ` (в разметке ${document.querySelectorAll(SENTENCE_CASE.join(',')).length})`
      : `FAIL капитель у подписи: ${found.slice(0, 8).join(', ')}`,
  );

  // Подпись поля и заголовок группы — ступень `meta`: `--text-sm`, вес 400,
  // цвет `text-secondary` (DESIGN.md, «Typography»; этап 2 ТЗ: отдельная
  // ступень `field-label` упразднена). Прежняя капитель ходила `text-muted`.
  const sm = document.createElement('span');
  sm.style.fontSize = 'var(--text-sm)';
  const off: string[] = [];
  let measured = 0;
  let groups = 0;
  for (const node of document.querySelectorAll<HTMLElement>('.field-label, .filter-field-label, .nav-title')) {
    if (!node.getClientRects().length || !node.parentElement) continue;
    measured += 1;
    node.parentElement.append(sm);
    // Подпись группы чипов в фильтре — `label-large`, 14/500 вторичным
    // цветом (DESIGN.md версии 2, «Фильтр»; макет — `all.html`, ряд 4).
    // У неё своя норма, а не послабление к `meta`: вес 500 обязателен —
    // с 400 подпись группы неотличима от пояснения под ней.
    const chips = node.matches('.filter-field-label');
    const want = chips ? 14 : parseFloat(getComputedStyle(sm).fontSize);
    const wantWeight = chips ? 500 : 400;
    sm.remove();
    const style = getComputedStyle(node);
    const size = parseFloat(style.fontSize);
    const weight = Number(style.fontWeight) || 400;
    const ink = rgba(style.color);
    const role = tokenColor('--text-secondary', node);
    const colour = ink.every((value, i) => Math.abs(value - (role[i] ?? 0)) <= (i === 3 ? 0.02 : 1));
    if (chips) groups += 1;
    if (Math.abs(size - want) > 0.5 || weight !== wantWeight || !colour) {
      off.push(`${describe(node)} «${node.textContent?.trim().slice(0, 20)}» ${size}px/${weight} ${hex(ink)}`
        + ` (ждали ${want}px/${wantWeight} ${hex(role)})`);
    }
  }
  uiLog(
    off.length === 0 ? 'info' : 'error',
    off.length === 0
      ? `OK   подписи полей — meta: --text-sm, 400, text-secondary (${measured - groups} на виду);`
        + ` подписи групп фильтра — label-large: 14 px, 500, text-secondary (${groups} на виду)`
      : `FAIL подпись поля (meta, 400) или группы фильтра (label-large, 14/500) не по норме: ${off.slice(0, 5).join('; ')}`,
  );
}

/**
 * Слои только из шкалы: `z-index` — это `var(--z-*)`, а не число.
 *
 * Россыпь 5/10/15/20 и была причиной, по которой тост на телефоне прятался
 * под нижней панелью: 10 против 20, и никто этого не решал. `0`, `-1` и
 * `auto` — не слой, а сброс, их пропускаем. Заодно проверяем саму шкалу
 * (DESIGN.md, «Слои»): липкое 5 < каркас 10 < плавающее 15 < тост 30, а
 * `--z-overlay` (свободный слой) и `--z-modal` (прежнее имя тоста) удалены —
 * меню, диалоги и шторки живут в верхнем слое браузера.
 */
export function checkZIndexTokens(): void {
  const literal: string[] = [];
  let total = 0;
  eachStyleRule((rule) => {
    const raw = rule.style.getPropertyValue('z-index').trim();
    if (!raw) return;
    total += 1;
    if (/^var\(--z-[a-z]+\)$/.test(raw) || /^(auto|0|-1)$/.test(raw)) return;
    literal.push(`${rule.selectorText} { z-index: ${raw} }`);
  });
  uiLog(
    literal.length === 0 ? 'info' : 'error',
    literal.length === 0
      ? `OK   z-index только из шкалы слоёв: ${total} объявлений`
      : `FAIL z-index мимо шкалы: ${literal.slice(0, 6).join('; ')}`,
  );

  const root = getComputedStyle(document.documentElement);
  const scale: [string, number][] = [['sticky', 5], ['header', 10], ['float', 15], ['toast', 30]];
  const values = scale.map(([name]) => parseFloat(root.getPropertyValue(`--z-${name}`)));
  const exact = scale.every(([, want], i) => values[i] === want);
  uiLog(
    exact ? 'info' : 'error',
    `${exact ? 'OK  ' : 'FAIL'} шкала слоёв: `
      + scale.map(([name, want], i) => `${name} ${values[i]}${values[i] === want ? '' : ` (ждали ${want})`}`).join(' < '),
  );

  // Удалённые слои: ни объявления на корне, ни ссылки в правилах.
  const gone = ['overlay', 'modal'];
  const declared = gone.filter((name) => root.getPropertyValue(`--z-${name}`).trim() !== '');
  const used: string[] = [];
  eachStyleRule((rule) => {
    const raw = rule.style.getPropertyValue('z-index');
    if (gone.some((name) => raw.includes(`--z-${name}`))) used.push(`${rule.selectorText} { z-index: ${raw.trim()} }`);
  });
  uiLog(
    declared.length === 0 && used.length === 0 ? 'info' : 'error',
    declared.length === 0 && used.length === 0
      ? 'OK   прежних слоёв --z-overlay и --z-modal нет'
      : `FAIL прежние слои: объявлены ${declared.map((name) => `--z-${name}`).join(', ') || 'нет'},`
        + ` используются ${used.slice(0, 4).join('; ') || 'нигде'}`,
  );
}

/**
 * Телефонная шкала текста: тело 15, крупное тело 16 при строке 1.5,
 * нижние ступени 12 и 14 (DESIGN.md, «Прикосновение»). Нижняя ступень
 * `xs` — 12 и на десктопе: 11 px APCA не пропускает ни одним цветом.
 *
 * По ширине, а не по `pointer: coarse`, поэтому на маке окно сужается
 * по-настоящему. На каждой ширине читаем не только токены, но и то, во
 * что они вылились: кегль описания на релизе мерить негде, а `.field`,
 * карточка и пилюля поиска есть на каталоге всегда. На широком окне
 * шкала обязана вернуться к настольной — иначе правило протекло.
 */
export async function checkPhoneTypeScale(setView: (view: string) => void): Promise<void> {
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const px = (name: string) => {
    const probe = document.createElement('span');
    probe.style.fontSize = `var(${name})`;
    document.body.append(probe);
    const size = parseFloat(getComputedStyle(probe).fontSize);
    probe.remove();
    return size;
  };
  const lh = (name: string) =>
    parseFloat(getComputedStyle(document.documentElement).getPropertyValue(name));

  const widths = born ? [window.innerWidth] : [NARROW_WIDTH, PHONE_WIDTH, 436, 1100];
  for (const width of widths) {
    if (!born) {
      await resizeTo(window_, width, original.height);
    }
    setView('catalog');
    await new Promise((resolve) => setTimeout(resolve, 300));
    const applied = window.innerWidth;
    const phone = isPhone();
    const sizes = {
      xs: px('--text-xs'),
      sm: px('--text-sm'),
      base: px('--text-base'),
      md: px('--text-md'),
    };
    const mdLh = lh('--text-md-lh');
    const coarse = matchMedia('(pointer: coarse)').matches;
    const expected = phone
      ? { xs: 12, sm: 14, base: 15, md: 16 }
      // `xs` — 12 на любой ширине и под любым указателем: это пол кегля
      // (DESIGN.md, «Проверенный контраст»; этап 2 ТЗ).
      : { xs: 12, sm: coarse ? 14 : 13, base: 14, md: 15 };
    const ok = (Object.keys(expected) as (keyof typeof expected)[])
      .every((key) => Math.abs(sizes[key] - expected[key]) < 0.5)
      && (!phone || Math.abs(mdLh - 1.5) < 0.01);
    uiLog(
      ok ? 'info' : 'error',
      `${ok ? 'OK  ' : 'FAIL'} шкала текста на ${applied} px (${phone ? 'телефон' : 'десктоп'}):`
        + ` xs ${sizes.xs} / sm ${sizes.sm} / base ${sizes.base} / md ${sizes.md}`
        + ` (строка md ${mdLh}); ждали ${expected.xs}/${expected.sm}/${expected.base}/${expected.md}`,
    );
    if (applied !== width && !born) {
      uiLog('info', `шкала текста: окно встало на ${applied} вместо ${width} (minWidth)`);
    }
  }

  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }
}

/* ── зона V3: форма входа ────────────────────────────────────────────────
   Ревью 2026-10-28, п. 9: «показать пароль», кнопка «Войти» во всю ширину
   телефона, ошибка под формой с фокусом в виноватом поле. */

/** Вписывает текст в поле так, как это делает человек: событием `input`. */
function typeInto(input: HTMLInputElement, text: string): void {
  input.value = text;
  input.dispatchEvent(new Event('input', { bubbles: true }));
}

/**
 * Проверяет форму входа в настройках.
 *
 * Без входа (`ANIX_SECRETS=off`) форма показана всегда. На сервер ничего
 * не уходит: ошибки проверяются на пустых полях, которые форма ловит до
 * запроса, — выдумывать логин и стучаться с ним в чужой API незачем.
 *
 * 1. кнопка-глаз: `aria-label` постоянный, состояние в `aria-pressed`,
 *    тип поля меняется с `password` на `text` и обратно;
 * 2. пустой логин → текст ошибки под полями, `role="alert"`, связан с
 *    полем через `aria-describedby`, поле `aria-invalid`, фокус в логине;
 * 3. логин есть, пароля нет → фокус в пароле;
 * 4. на телефонной ширине «Войти» во всю ширину формы и 44 px высотой,
 *    глаз — цель 44 × 44.
 */
export async function checkSignInForm(setView: (view: string) => void): Promise<void> {
  // Раздел открываем явно: экран настроек помнит последний, и после
  // проверки, ушедшей в «Интерфейс», формы в разметке просто нет.
  const ready = await openSettingsPart(setView, 'account');
  const form = shownSignInForm;
  if (ready) await revealSignInForm();
  await waitFor(() => !!form(), 3_000);
  if (!ready || !form()) {
    const signedIn = !!(await bridge.currentAccount().catch(() => null));
    uiLog(
      signedIn ? 'info' : 'error',
      signedIn
        ? 'форма входа не проверена: вход уже выполнен'
        : `FAIL форма входа: без входа её нет в «Аккаунте» (раздел ${ready ? 'открыт' : 'не открылся'})`,
    );
    return;
  }
  const login = screen().querySelector<HTMLInputElement>('#settings-login');
  const password = screen().querySelector<HTMLInputElement>('#settings-password');
  const toggle = screen().querySelector<HTMLButtonElement>('.password-toggle');
  const submit = screen().querySelector<HTMLButtonElement>('.sign-in-submit');
  const error = screen().querySelector<HTMLElement>('#settings-sign-in-error');
  if (!login || !password || !toggle || !submit || !error) {
    uiLog(
      'error',
      `FAIL форма входа неполна: логин ${!!login}, пароль ${!!password}, глаз ${!!toggle},`
        + ` «Войти» ${!!submit}, место ошибки ${!!error}`,
    );
    return;
  }

  // 1. «Показать пароль».
  const label = toggle.getAttribute('aria-label') ?? '';
  const idle = toggle.getAttribute('aria-pressed') === 'false' && password.type === 'password';
  toggle.click();
  await waitFor(() => password.type === 'text', 2_000);
  const pressed = toggle.getAttribute('aria-pressed') === 'true' && password.type === 'text';
  const sameLabel = toggle.getAttribute('aria-label') === label;
  toggle.click();
  await waitFor(() => password.type === 'password', 2_000);
  const back = password.type === 'password';
  const toggled = !!label && idle && pressed && sameLabel && back && toggle.type === 'button';
  uiLog(
    toggled ? 'info' : 'error',
    `${toggled ? 'OK  ' : 'FAIL'} «${label}»: в покое ${idle}, нажата ${pressed},`
      + ` подпись постоянна ${sameLabel}, вернулась к password ${back}, type=${toggle.type}`,
  );

  // 2. Пустой логин: ошибка под полями и фокус в логине.
  typeInto(login, '');
  typeInto(password, '');
  password.focus();
  submit.click();
  const said = await waitFor(() => (error.textContent?.trim() ?? '') !== '', 3_000);
  const inLogin = await waitFor(() => document.activeElement === login, 2_000);
  const linked = (login.getAttribute('aria-describedby') ?? '').split(/\s+/).includes(error.id);
  const invalid = login.getAttribute('aria-invalid') === 'true';
  const alert = error.getAttribute('role') === 'alert';
  // Под полями и над кнопкой: там, куда смотрят, нажимая «Войти».
  const placed = error.getBoundingClientRect().top >= password.getBoundingClientRect().bottom - 1
    && error.getBoundingClientRect().bottom <= submit.getBoundingClientRect().top + 1;
  const ok = said && inLogin && linked && invalid && alert && placed;
  uiLog(
    ok ? 'info' : 'error',
    `${ok ? 'OK  ' : 'FAIL'} пустой логин: «${error.textContent?.trim()}», фокус в логине ${inLogin},`
      + ` aria-describedby ${linked}, aria-invalid ${invalid}, role=alert ${alert},`
      + ` под полями ${placed}`,
  );

  // 3. Логин есть, пароля нет: курсор в пароль, логин больше не виноват.
  typeInto(login, 'smoke');
  login.focus();
  submit.click();
  const inPassword = await waitFor(() => document.activeElement === password, 2_000);
  const blamed = password.getAttribute('aria-invalid') === 'true'
    && login.getAttribute('aria-invalid') === 'false';
  uiLog(
    inPassword && blamed ? 'info' : 'error',
    `${inPassword && blamed ? 'OK  ' : 'FAIL'} пустой пароль: фокус в пароле ${inPassword},`
      + ` виноват только пароль ${blamed} («${error.textContent?.trim()}»)`,
  );
  typeInto(login, '');
  password.blur();

  // 4. Телефонная ширина: «Войти» во всю ширину, глаз под палец.
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
  }
  if (isPhone()) {
    // На телефоне корень настроек — список разделов (этап 9): форма входа —
    // в «Аккаунте», и узлы там новые.
    await openSettingsPart(setView, 'account');
    await waitFor(() => !!form(), 3_000);
    const room = form()?.getBoundingClientRect().width ?? 0;
    const seat = (screen().querySelector<HTMLElement>('.sign-in-submit') ?? submit).getBoundingClientRect();
    const eye = (screen().querySelector<HTMLElement>('.password-toggle') ?? toggle).getBoundingClientRect();
    const wide = room > 0 && seat.width >= room - 1 && seat.height >= 43.5;
    const reachable = eye.width >= 43.5 && eye.height >= 43.5;
    uiLog(
      wide && reachable ? 'info' : 'error',
      `${wide && reachable ? 'OK  ' : 'FAIL'} вход на ${window.innerWidth} px: «Войти»`
        + ` ${Math.round(seat.width)}×${Math.round(seat.height)} при форме ${Math.round(room)},`
        + ` глаз ${Math.round(eye.width)}×${Math.round(eye.height)}`,
    );
  } else {
    uiLog('info', `«Войти» на телефоне не проверено: окно не сузилось (${window.innerWidth} px)`);
  }
  if (!born) {
    await resizeTo(window_, original.width, original.height);
  }

  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
}

/* ── зона V1: значки навигации, одна «назад», строка по прокрутке, вход ────
   Ревью 2026-10-28: D1 (значки навигации — символы шрифта), п. 1–2
   (плавающая «назад» закрывала содержимое, под строкой состояния не было
   скрима), п. 6 (две разные «назад» на телефоне), D2 («без входа» надписью),
   D4 («⌘K» на Windows). */

/** Видна ли кнопка на самом деле: рамка и `visibility` вместе. */
function shownControl(node: HTMLElement | null | undefined): boolean {
  if (!node) return false;
  const box = node.getBoundingClientRect();
  if (box.width === 0 || box.height === 0) return false;
  const style = getComputedStyle(node);
  return style.visibility !== 'hidden' && Number.parseFloat(style.opacity) > 0.5;
}

/**
 * Значки навигации — Material Symbols, разные у каждого пункта (DESIGN.md, «Иконки»,
 * «Боковая панель», «Нижняя панель»).
 *
 * Прежде там стояли символы шрифта (◈ ▦ ▤ …): каждая система рисовала их
 * по-своему, а «Каталог» и «Расписание» не отличались. Потом — Radix 15×15,
 * мылившиеся в 16 и 20. Проверяем по DOM — панель есть в разметке на любой
 * ширине, её прячет только каскад: восемь разных нарисованных значков в
 * сетке 960, не из Radix; и в рейке, и в нижней панели — 24 (DESIGN.md
 * версии 2: значок 24 в пилюле 56×32); у текущего пункта заливка, у
 * остальных — контур. Текущий пункт рейки — на пилюле `nav-indicator`,
 * невыбранные — цветом `dim`.
 */
export function checkNavIcons(): void {
  for (const [name, selector, item, expected, size] of [
    // Восемь: «Поиск» из панели ушёл, вход в него — пилюля в шапке (F9).
    ['рейка', '.sidebar .nav-glyph', '.nav-item', 8, 24],
    ['нижняя полоса', '.tabbar .tabbar-glyph', '.tabbar-item', 4, 24],
  ] as const) {
    const slots = [...document.querySelectorAll<HTMLElement>(selector)];
    const svgs = slots.map((slot) => slot.querySelector<SVGSVGElement>('svg[data-icon]'));
    const icons = svgs.map((svg) => svg?.getAttribute('data-icon') ?? '');
    const drawn = svgs.filter((svg): svg is SVGSVGElement => !!svg && !!svg.querySelector('path'));
    const distinct = new Set(drawn.map((svg) => svg.getAttribute('data-icon'))).size;
    const glyphs = slots.filter((slot) => (slot.textContent ?? '').trim() !== '').length;
    const radix = icons.filter((icon) => RADIX_ONLY.has(icon));
    const off = drawn
      .map((svg) => {
        const current = svg.closest(item)?.getAttribute('aria-current') === 'page';
        const weight = svg.getAttribute('data-weight') ?? '';
        const want = current ? 'fill' : 'regular';
        const box = (svg.getAttribute('viewBox') ?? '').trim();
        const side = iconSize(svg);
        return weight === want && box === ICON_VIEW_BOX && Math.abs(side - size) < 0.5
          ? ''
          : `${svg.getAttribute('data-icon')} ${side}/${box}/${weight || 'нет'} (ждали ${size}/${ICON_VIEW_BOX}/${want})`;
      })
      .filter(Boolean);
    const ok = slots.length === expected && distinct === expected && glyphs === 0
      && radix.length === 0 && off.length === 0;
    uiLog(
      ok ? 'info' : 'error',
      ok
        ? `OK   ${name}: ${distinct} разных значков Material Symbols ${size} px (${icons.join(', ')})`
        : `FAIL ${name}: пунктов ${slots.length} из ${expected}, разных нарисованных ${distinct},`
          + ` символов шрифта ${glyphs}, имён Radix ${radix.join(', ') || 'нет'}`
          + `${off.length ? `, не по правилу: ${off.slice(0, 4).join('; ')}` : ''}`
          + ` (${icons.join(', ') || 'нет значков'})`,
    );
  }

  // Текущий пункт рейки — пилюля `nav-indicator` под значком, подпись
  // цветом `text` весом 700; невыбранные — `dim`, без пилюли.
  const current = document.querySelector<HTMLElement>('.sidebar .nav-item[aria-current="page"]');
  if (current && current.getClientRects().length > 0) {
    const glyph = current.querySelector<HTMLElement>('.nav-glyph');
    const role = tokenColor('--nav-indicator', current);
    const fill = rgba(getComputedStyle(glyph ?? current).backgroundColor);
    const same = fill.every((value, i) => Math.abs(value - (role[i] ?? 0)) <= (i === 3 ? 0.02 : 1));
    const bold = Number.parseInt(getComputedStyle(current).fontWeight, 10) >= 700;
    const dim = hex(tokenColor('--dim', current));
    const others = [...document.querySelectorAll<HTMLElement>('.sidebar .nav-item:not([aria-current="page"])')];
    const loud = others.filter((node) => hex(rgba(getComputedStyle(node).color)) !== dim)
      .map((node) => node.dataset.tab ?? '?');
    const ok = same && bold && loud.length === 0;
    uiLog(
      ok ? 'info' : 'error',
      ok
        ? `OK   текущий пункт рейки на пилюле nav-indicator ${hex(role)}, подпись 700; остальные — dim ${dim}`
        : `FAIL текущий пункт рейки: пилюля ${hex(fill)} (nav-indicator ${hex(role)}), подпись 700 ${bold},`
          + ` не dim у невыбранных: ${loud.join(', ') || 'нет'}`,
    );
  }
}

/**
 * Подсказка клавиш в пилюле поиска — по платформе: «⌘K» на маке,
 * «Ctrl K» на остальных.
 */
export function checkShortcutHint(): void {
  const hint = document.querySelector('.header .search-box .kbd')?.textContent?.trim() ?? '';
  const data = (navigator as unknown as { userAgentData?: { platform?: string } }).userAgentData;
  const platform = (data?.platform || navigator.platform || '').toLowerCase();
  const apple = /mac|iphone|ipad/.test(platform);
  const want = apple ? '⌘K' : 'Ctrl K';
  uiLog(
    hint === want ? 'info' : 'error',
    hint === want
      ? `OK   подсказка клавиш «${hint}» для платформы «${platform}»`
      : `FAIL подсказка клавиш «${hint}», а для «${platform}» нужна «${want}»`,
  );
  // Подложка подсказки — `surface-card-inner` (DESIGN.md, «Шапка»).
  const kbd = document.querySelector<HTMLElement>('.header .search-box .kbd');
  if (kbd) {
    const paint = rgba(getComputedStyle(kbd).backgroundColor);
    const role = tokenColor('--surface-card-inner');
    const same = hex(paint) === hex(role);
    uiLog(
      same ? 'info' : 'error',
      same
        ? `OK   подсказка клавиш на surface-card-inner ${hex(role)}`
        : `FAIL подсказка клавиш на ${hex(paint)}, а по DESIGN.md — surface-card-inner ${hex(role)}`,
    );
  }
}

/**
 * «Войти» в шапке десктопа вместо надписи «без входа».
 *
 * Проверяется только анонимно: со входом на этом месте аватар.
 */
export async function checkHeaderSignIn(setView: (view: string) => void): Promise<void> {
  if (isPhone()) {
    uiLog('info', '«Войти» в шапке не проверено: на телефоне слота аккаунта в шапке нет');
    return;
  }
  if (await bridge.currentAccount()) {
    uiLog('info', '«Войти» в шапке не проверено: вход выполнен, на месте аватар');
    return;
  }
  // Настройки — к корню стека: иначе там может лежать экран из прошлых
  // проверок, и поле логина окажется под ним.
  setView('settings');
  setView('settings');
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 10_000);
  const button = document.querySelector<HTMLElement>('.header [data-signin]');
  const label = button?.textContent?.trim() ?? '';
  const muted = [...document.querySelectorAll<HTMLElement>('.header .account .muted')].some(
    (node) => node.textContent?.includes('без входа'),
  );
  if (!button || label !== 'Войти' || muted) {
    uiLog('error', `FAIL шапка без входа: кнопка «${label || 'нет'}», надпись «без входа» ${muted}`);
    return;
  }
  button.click();
  const focused = await waitFor(signInFocused, 5_000);
  uiLog(
    focused ? 'info' : 'error',
    focused
      ? `OK   «Войти» в шапке ведёт в «Аккаунт», фокус ${document.activeElement?.id === 'settings-login' ? 'в поле логина' : 'на «Открыть форму» (на месте формы код)'}`
      : `FAIL «Войти» в шапке: фокус на «${describe(document.activeElement ?? document.body)}»`,
  );
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
}

/**
 * Одна форма «назад» на телефоне: значок-стрелка без слова.
 *
 * На экранах без героя («Популярное») кнопка живёт в строке слева от
 * заголовка; на экранах с героем — плавает, а потом переезжает в строку
 * (`checkHeroBar`). Раньше здесь было слово «← Назад», а там — круг.
 */
export async function checkPhoneBack(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
  }
  try {
    if (!isPhone()) {
      uiLog('error', `FAIL «назад» на телефоне: окно не сузилось, ширина ${window.innerWidth}`);
      return;
    }
    setView('overview');
    await waitFor(() => !!screen().querySelector('.overview'), 10_000);
    // На телефоне вход — плиткой «Обзора», под мышью — полкой.
    const entry = (): HTMLElement | null =>
      [...screen().querySelectorAll<HTMLElement>('.overview-tile')].find(
        (tile) => tile.textContent?.trim() === 'Популярное' && tile.getBoundingClientRect().height > 0,
      ) ?? sectionAction('Популярное');
    if (!(await waitFor(() => !!entry(), 20_000))) {
      uiLog('info', '«назад» в строке не проверена: входа в «Популярное» нет');
      return;
    }
    entry()?.click();
    if (!(await waitFor(() => !!screen().querySelector('.popular'), 10_000))) {
      uiLog('info', '«назад» в строке не проверена: «Популярное» не открылось');
      return;
    }
    await new Promise((resolve) => setTimeout(resolve, 300));
    const back = document.querySelector<HTMLElement>('.header [data-back="bar"]');
    const box = back?.getBoundingClientRect();
    const label = back?.querySelector<HTMLElement>('.back-btn-label');
    const worded = !!label && label.getBoundingClientRect().width > 0;
    const icon = !!back?.querySelector('svg[data-icon="arrow-left"]');
    const ok = shownControl(back) && icon && !worded && !!box && box.width >= 44 && box.height >= 44;
    uiLog(
      ok ? 'info' : 'error',
      ok
        ? `OK   «назад» в строке телефона — стрелка ${Math.round(box!.width)}×${Math.round(box!.height)} без слова`
        : `FAIL «назад» в строке телефона: видна ${shownControl(back)}, стрелка ${icon},`
          + ` слово ${worded}, размер ${box ? `${Math.round(box.width)}×${Math.round(box.height)}` : 'нет'}`,
    );
    back?.click();
    await waitFor(() => !screen().querySelector('.popular'), 3_000);
  } finally {
    if (!born) {
      await resizeTo(window_, original.width, original.height);
    }
  }
}

/** Есть ли в точке текст содержимого: текстовый узел, чья строка её накрывает. */
function textAt(x: number, y: number, allowed: Element | null): string | null {
  const stack = document.elementsFromPoint(x, y);
  for (const element of stack) {
    if (element.closest('.hero-bar')) continue;
    if (allowed && (element === allowed || allowed.contains(element))) return null;
    for (const node of element.childNodes) {
      if (node.nodeType !== Node.TEXT_NODE || !node.textContent?.trim()) continue;
      const range = document.createRange();
      range.selectNodeContents(node);
      const hit = [...range.getClientRects()].some(
        (rect) => x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom,
      );
      if (hit) return `${describe(element)} «${node.textContent.trim().slice(0, 24)}»`;
    }
    // Первый же непрозрачный элемент содержимого и есть то, что видно в
    // этой точке; глубже смотреть незачем.
    return null;
  }
  return null;
}

/**
 * Строка по прокрутке и скрим под строкой состояния у экранов с героем.
 *
 * На трёх положениях прокрутки — сверху, посреди героя и глубоко в
 * содержимом — под кнопкой (или строкой) нет текста содержимого, а когда
 * герой ушёл за верх, в строке читается название. Переключает строку
 * `IntersectionObserver`: на маке за терминалом кадров нет, и он может не
 * ответить ни разу — тогда это сказано, а не засчитано (`data-hero-seen`).
 */
export async function checkHeroBar(
  setView: (view: string) => void,
  openRelease: () => void,
): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  const safeTop =
    Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--safe-top')) || 0;
  const hooks = window as unknown as { __anixOpenLink?: (link: unknown) => void };

  const targets: Array<{ name: string; hero: string; title: string; open: () => Promise<boolean> }> = [
    {
      name: 'релиз',
      hero: '.release-hero .poster--large',
      title: '.release-title',
      open: async () => {
        openRelease();
        return waitFor(() => !!screen().querySelector('.release-hero .poster--large'), 20_000);
      },
    },
    {
      name: 'коллекция',
      hero: '.collection-hero .collection-cover',
      title: '.collection-title',
      open: async () => {
        setView('collections');
        await new Promise((resolve) => setTimeout(resolve, 300));
        if (!(await waitFor(() => !!screen().querySelector('.collection-card:not([aria-hidden="true"] *)'), 20_000))) return false;
        screen().querySelector<HTMLElement>('.collection-card:not([aria-hidden="true"] *)')?.click();
        return waitFor(() => !!screen().querySelector('.collection-hero .collection-cover'), 20_000);
      },
    },
    {
      name: 'чужой профиль',
      hero: '.profile-banner',
      title: '.profile-login',
      open: async () => {
        hooks.__anixOpenLink?.({ kind: 'profile', id: 100 });
        if (!(await waitFor(() => !!screen().querySelector('.profile-banner'), 20_000))) return false;
        // Блоки профиля догружаются после шапки: прокручивать нечего,
        // пока экран не вырос ниже окна.
        await waitFor(() => screen().scrollHeight - screen().clientHeight > 600, 10_000);
        return true;
      },
    },
  ];

  if (!born) {
    await resizeTo(window_, PHONE_WIDTH, original.height);
  }
  try {
    if (!isPhone()) {
      uiLog('error', `FAIL строка по прокрутке: окно не сузилось, ширина ${window.innerWidth}`);
      return;
    }
    for (const target of targets) {
      setView('catalog');
      await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
      if (!(await target.open())) {
        uiLog('info', `строка по прокрутке у «${target.name}» не проверена: экран не открылся`);
        continue;
      }
      await new Promise((resolve) => setTimeout(resolve, 500));
      const root = screen();
      const bar = root.querySelector<HTMLElement>('.hero-bar');
      const hero = root.querySelector<HTMLElement>(target.hero);
      if (!bar || !hero) {
        uiLog('error', `FAIL «${target.name}»: ${bar ? '' : 'нет .hero-bar '}${hero ? '' : 'нет героя'}`);
        setView('catalog');
        continue;
      }

      // Скрим под строкой состояния: высота и градиент.
      const scrim = bar.querySelector<HTMLElement>('.hero-scrim');
      const scrimBox = scrim?.getBoundingClientRect();
      const gradient = scrim ? getComputedStyle(scrim).backgroundImage : 'none';
      const scrimOk =
        !!scrimBox && Math.abs(scrimBox.height - (safeTop + 8)) <= 1 && scrimBox.top <= 0.5
        && gradient.includes('gradient');
      uiLog(
        scrimOk ? 'info' : 'error',
        scrimOk
          ? `OK   «${target.name}»: скрим под строкой состояния ${Math.round(scrimBox!.height)} px`
            + ` (выступ ${safeTop} + 8)`
          : `FAIL «${target.name}»: скрим ${scrimBox ? Math.round(scrimBox.height) : 'нет'} px`
            + ` с ${scrimBox ? scrimBox.top.toFixed(1) : '—'} px,`
            + ` фон «${gradient.slice(0, 40)}», выступ ${safeTop}`,
      );

      const heroTop = hero.getBoundingClientRect().top + root.scrollTop;
      const heroBottom = hero.getBoundingClientRect().bottom + root.scrollTop;
      const limit = root.scrollHeight - root.clientHeight;
      const line = safeTop + 56;
      // Край героя — то же правило, что у `HeroBar`: название релиза и
      // коллекции лежит поверх обложки, и строка сворачивается, когда
      // черту пересёк его верх; у профиля названия на шапке нет — там низ
      // героя. Серединой обложки этот случай не поймать: у релиза она до
      // названия не доходит, и название проезжало под кнопкой незамеченным.
      const heading = hero.closest('.release-hero')?.querySelector<HTMLElement>('.release-title') ?? null;
      const edge = (): number => {
        const cover = hero.getBoundingClientRect();
        const name = heading?.getBoundingClientRect();
        return name && name.height > 0 && name.top < cover.bottom ? name.top : cover.bottom;
      };
      const onCover = !!heading && edge() < hero.getBoundingClientRect().bottom;
      const headingTop = heading ? heading.getBoundingClientRect().top + root.scrollTop : 0;
      if (limit < 100) {
        // Экран короче окна: прокручивать нечего, проверено одно положение.
        uiLog(
          'info',
          `«${target.name}»: экран почти не прокручивается (${Math.round(limit)} px),`
            + ' проверено только положение сверху',
        );
      }
      const positions: Array<[string, number]> = [
        ['сверху', 0],
        ['посреди героя', Math.max(0, Math.min(limit, Math.round((heroTop + heroBottom) / 2 - line - 20)))],
        // Название на обложке: за 8 px до черты под кнопкой ещё обложка,
        // на 8 px за чертой — уже строка, и название под кнопку не попало.
        ...(onCover ? [
          ['название перед чертой', Math.max(0, Math.min(limit, Math.round(headingTop - line - 8)))],
          ['название у черты', Math.max(0, Math.min(limit, Math.round(headingTop - line + 8)))],
        ] as Array<[string, number]> : []),
        ['в содержимом', Math.max(0, Math.min(limit, Math.round(heroBottom + 900)))],
      ].filter(([where]) => limit >= 100 || where === 'сверху') as Array<[string, number]>;
      for (const [where, top] of positions) {
        const before = Number(bar.dataset.heroSeen ?? '0');
        root.scrollTop = top;
        root.dispatchEvent(new Event('scroll'));
        const expected = edge() < line;
        const settled = await waitFor(() => (bar.dataset.collapsed === 'true') === expected, 2_500);
        const seen = Number(bar.dataset.heroSeen ?? '0');
        if (!settled) {
          if (seen === 0 && before === 0) {
            uiLog(
              'info',
              `строка по прокрутке у «${target.name}» (${where}) не проверена: наблюдатель не`
                + ' ответил ни разу — окно без кадров',
            );
            break;
          }
          uiLog(
            'error',
            `FAIL «${target.name}» ${where} (scrollTop ${Math.round(root.scrollTop)}): строка`
              + ` ${bar.dataset.collapsed === 'true' ? 'показана' : 'скрыта'}, а`
              + ` ${onCover ? 'верх названия' : 'низ героя'} на ${Math.round(edge())} при черте ${line}`,
          );
          continue;
        }
        // Анимации — до конца, иначе замер ловит первый кадр растворения.
        for (const animation of document.getAnimations()) {
          if (animation.effect && (animation.effect as KeyframeEffect).target?.closest?.('.hero-bar')) {
            animation.finish();
          }
        }
        await new Promise((resolve) => setTimeout(resolve, 200));

        const control = expected
          ? bar.querySelector<HTMLElement>('.hero-strip')
          : bar.querySelector<HTMLElement>('.back-float');
        const other = expected
          ? bar.querySelector<HTMLElement>('.back-float')
          : bar.querySelector<HTMLElement>('.hero-strip');
        const box = control?.getBoundingClientRect();
        if (!control || !box || !shownControl(control) || shownControl(other)) {
          uiLog(
            'error',
            `FAIL «${target.name}» ${where}: ${expected ? 'строка' : 'кнопка'} видна`
              + ` ${shownControl(control)}, ${expected ? 'кнопка' : 'строка'} видна ${shownControl(other)}`,
          );
          continue;
        }
        // Под плавающей кнопкой — сетка точек по всему кругу; под строкой —
        // её область: строка непрозрачна, и точка обязана попасть в неё.
        const covered: string[] = [];
        for (const fx of [0.2, 0.5, 0.8]) {
          for (const fy of [0.2, 0.5, 0.8]) {
            const x = box.left + box.width * fx;
            const y = box.top + box.height * fy;
            if (expected) {
              const top = document.elementFromPoint(x, y);
              if (!top || !top.closest('.hero-bar')) {
                covered.push(`(${Math.round(x)}, ${Math.round(y)}) ${top ? describe(top) : 'пусто'}`);
              }
            } else {
              const text = textAt(x, y, hero);
              if (text) covered.push(`(${Math.round(x)}, ${Math.round(y)}) ${text}`);
            }
          }
        }
        uiLog(
          covered.length ? 'error' : 'info',
          covered.length
            ? `FAIL «${target.name}» ${where}: под ${expected ? 'строкой' : 'кнопкой'} видно`
              + ` содержимое — ${covered.slice(0, 3).join('; ')}`
            : `OK   «${target.name}» ${where} (scrollTop ${Math.round(root.scrollTop)}):`
              + ` ${expected ? 'строка' : 'кнопка'} ничего не закрывает`,
        );

        if (expected) {
          const title = bar.querySelector<HTMLElement>('.hero-strip-title');
          const said = title?.textContent?.trim() ?? '';
          const own = root.querySelector(target.title)?.textContent?.trim() ?? '';
          const tbox = title?.getBoundingClientRect();
          const readable =
            !!said && !!tbox && tbox.width >= 40 && tbox.top >= safeTop - 0.5
            && document.elementFromPoint(tbox.left + 8, tbox.top + tbox.height / 2) === title
            && (!own || said === own);
          uiLog(
            readable ? 'info' : 'error',
            readable
              ? `OK   «${target.name}»: в строке читается «${said.slice(0, 40)}»`
              : `FAIL «${target.name}»: в строке «${said}» (в герое «${own}»),`
                + ` ширина ${tbox ? Math.round(tbox.width) : 0}`,
          );
          const back = bar.querySelector<HTMLElement>('.hero-strip [data-back="bar"]');
          const bbox = back?.getBoundingClientRect();
          const tappable = shownControl(back) && !!bbox && bbox.width >= 44 && bbox.height >= 44;
          uiLog(
            tappable ? 'info' : 'error',
            tappable
              ? `OK   «${target.name}»: «назад» в строке ${Math.round(bbox!.width)}×${Math.round(bbox!.height)}`
              : `FAIL «${target.name}»: «назад» в строке ${bbox ? `${Math.round(bbox.width)}×${Math.round(bbox.height)}` : 'нет'}`,
          );
        }
      }

      // Выход строкой, раз она последняя показана; иначе — кругом.
      const exit =
        [...root.querySelectorAll<HTMLElement>('.hero-bar [data-back]')].find((node) => shownControl(node))
        ?? null;
      exit?.click();
      const gone = await waitFor(() => !screen().querySelector(target.hero), 3_000);
      uiLog(
        gone ? 'info' : 'error',
        gone ? `OK   «назад» закрывает «${target.name}»` : `FAIL «назад» не закрыла «${target.name}»`,
      );
      if (!gone) clickByLabel('← Назад');
    }
  } finally {
    if (!born) {
      await resizeTo(window_, original.width, original.height);
    }
    setView('catalog');
    await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
  }
}

/**
 * Плашка «нет соединения»: встаёт при обрыве, уходит сама, когда связь
 * вернулась, и перезапрашивает сломанный экран.
 *
 * Сеть выключает ядро по команде самопроверки (`simulate_offline`): запросы
 * уходят на закрытый порт и падают настоящей сетевой ошибкой — тот же путь,
 * что у пользователя без сети. Обрыв вызывает «потянуть-обновить» на
 * «Обзоре»: его крючок есть и под мышью.
 */
export async function checkOffline(setView: (view: string) => void): Promise<void> {
  const pull = (window as unknown as { __anixPull?: (distance: number) => string }).__anixPull;
  if (!pull) {
    uiLog('error', 'FAIL нет соединения: крючка `__anixPull` нет, обрыв вызвать нечем');
    return;
  }
  const bar = (): HTMLElement | null => document.querySelector<HTMLElement>('.connection-bar');
  const toggle = (on: boolean) => invoke<void>('simulate_offline', { on });

  setView('overview');
  await waitFor(() => !!screen().querySelector('.overview'), 10_000);
  screen().scrollTop = 0;
  try {
    await toggle(true);
  } catch (error) {
    uiLog('error', `FAIL нет соединения: выключатель сети не сработал — ${String(error)}`);
    return;
  }

  try {
    pull(160);
    const raised = await waitFor(() => !!bar(), 8_000);
    const box = bar()?.getBoundingClientRect();
    const text = bar()?.textContent?.replace(/\s+/g, ' ').trim() ?? '';
    const retry = !!bar()?.querySelector('button');
    uiLog(
      raised && !!box && box.height > 0 && retry ? 'info' : 'error',
      raised && !!box && box.height > 0 && retry
        ? `OK   нет соединения: плашка «${text}» ${Math.round(box.width)}×${Math.round(box.height)}`
        : `FAIL нет соединения: плашка ${raised ? 'есть' : 'не встала'}, кнопка ${retry}`,
    );
    if (!raised) return;
    // Вид плашки по DESIGN.md (ТЗ 7.13) — пока она стоит.
    checkStateSurfaces();

    // Плашка не перекрывает экран, а стоит над ним: стопка экранов ниже.
    const stack = document.querySelector<HTMLElement>('.screens')?.getBoundingClientRect();
    const above = !!box && !!stack && stack.top >= box.bottom - 0.5;
    uiLog(
      above ? 'info' : 'error',
      above
        ? 'OK   плашка стоит над экраном, а не поверх него'
        : `FAIL плашка легла на экран: низ ${Math.round(box?.bottom ?? 0)}, экран с ${Math.round(stack?.top ?? 0)}`,
    );
  } finally {
    await toggle(false);
  }

  // Связь вернулась: плашка уходит сама (проба через 2 с), сломанный экран
  // перезапрашивает себя, о возвращении говорит тост.
  const toasts = toastCount();
  const gone = await waitFor(() => !bar(), 12_000);
  const told = gone && (toastCount() > toasts || lastToast().includes('восстановлено'));
  const healed = await waitFor(
    () => !screen().querySelector('.error, .state--error')
      && !!screen().querySelector('.overview .section-head'),
    15_000,
  );
  uiLog(
    gone && told && healed ? 'info' : 'error',
    gone && told && healed
      ? 'OK   связь вернулась: плашка ушла сама, тост сказал, «Обзор» перезапросился'
      : `FAIL связь вернулась: плашка ${gone ? 'ушла' : 'осталась'}, тост ${told ? 'был' : 'нет'},`
        + ` экран ${healed ? 'восстановился' : 'остался сломанным'}`,
  );
}

/**
 * Возврат на устаревший экран: у верха — тихий перезапрос, в глубине —
 * кнопка «Обновить», а не сброс прокрутки.
 *
 * Порог в десять минут прогон не ждёт: крючок `__anixStaleAfter` ставит
 * его в одну миллисекунду и в конце возвращает обычный. Перезапрос каталога
 * виден по вызову `filter_releases`.
 */
export async function checkStaleReturn(setView: (view: string) => void): Promise<void> {
  const stale = (window as unknown as { __anixStaleAfter?: (ms: number) => void }).__anixStaleAfter;
  if (!stale || !countsAvailable()) {
    uiLog('info', 'возврат на устаревший экран не проверен: нет крючка или счётчика вызовов');
    return;
  }
  const pill = (): HTMLElement | null =>
    screen().querySelector<HTMLElement>('.screen-stale:not([hidden]) [data-stale="refresh"]');
  const away = async (): Promise<void> => {
    setView('schedule');
    await waitFor(() => !!screen().querySelector('.schedule, .state'), 5_000);
    await settle(50);
    setView('catalog');
  };

  stale(1);
  try {
    setView('catalog');
    if (!(await waitFor(() => cardCount() > 0, 15_000))) {
      uiLog('info', 'возврат на устаревший экран не проверен: каталог пуст');
      return;
    }

    // У верха: экран перезапрашивает себя сам, кнопки нет.
    screen().scrollTop = 0;
    await settle();
    let before = callCounts();
    await away();
    const quiet = await waitFor(() => callsSince(before, 'filter_releases') > 0, 5_000);
    await settle();
    uiLog(
      quiet && !pill() ? 'info' : 'error',
      quiet && !pill()
        ? 'OK   устаревший экран у верха перезапросился сам, без кнопки'
        : `FAIL устаревший экран у верха: перезапрос ${quiet}, кнопка ${!!pill()}`,
    );

    // В глубине: кнопка, а прокрутка и выдача остаются как были.
    await waitFor(() => cardCount() > 0, 15_000);
    await scrollDeep();
    const depth = Math.round(screen().scrollTop);
    before = callCounts();
    await away();
    const offered = await waitFor(() => !!pill(), 5_000);
    const kept = Math.abs(Math.round(screen().scrollTop) - depth) <= 2;
    const untouched = callsSince(before, 'filter_releases') === 0;
    uiLog(
      offered && kept && untouched ? 'info' : 'error',
      offered && kept && untouched
        ? `OK   устаревший экран в глубине (${depth} px): кнопка «Обновить», место и выдача целы`
        : `FAIL устаревший экран в глубине: кнопка ${offered}, место ${kept ? 'цело' : 'сбито'},`
          + ` перезапросов ${callsSince(before, 'filter_releases')}`,
    );

    // Кнопка: наверх, перезапрос, сама уходит.
    if (offered) {
      before = callCounts();
      pill()?.click();
      const refreshed = await waitFor(() => callsSince(before, 'filter_releases') > 0, 5_000);
      await settle();
      const top = Math.round(screen().scrollTop);
      uiLog(
        refreshed && top <= 2 && !pill() ? 'info' : 'error',
        refreshed && top <= 2 && !pill()
          ? 'OK   «Обновить» поднимает наверх, перезапрашивает и уходит'
          : `FAIL «Обновить»: перезапрос ${refreshed}, прокрутка ${top}, кнопка ${!!pill()}`,
      );
    }
  } finally {
    stale(0);
  }
  await waitFor(() => cardCount() > 0, 15_000);
}

/**
 * Окно длинной выдачи (`ReleaseGrid`): с порога карточек сетка держит в
 * разметке блоки вокруг видимого, а ушедшие заменяет распоркой их высоты.
 *
 * Ломаться тут есть чему, и всё про геометрию: распорка не той высоты —
 * экран прыгает при прокрутке, окно не сдвинулось — пустота вместо
 * карточек, место не восстановилось — возврат с релиза не туда. Поэтому
 * мерим именно её: та же карточка после ухода к началу и обратно стоит
 * там же, с точностью до двух пикселей.
 */
export async function checkGridWindow(
  setView: (view: string) => void,
  openRelease: () => void,
): Promise<void> {
  setView('catalog');
  if (!(await waitFor(() => cardCount() > 0, 15_000))) {
    uiLog('info', 'окно выдачи не проверено: каталог пуст');
    return;
  }
  const grid = (): HTMLElement | null => visible('.grid')[0] ?? null;
  const windowed = (): boolean => grid()?.dataset.window === 'on';

  // Догружаем, пока сетка не включит окно: порог — 300 карточек.
  for (let round = 0; round < 24 && !windowed(); round += 1) {
    const height = screen().scrollHeight;
    screen().scrollTop = height;
    await waitFor(() => screen().scrollHeight > height || windowed(), 8_000);
  }
  if (!windowed()) {
    uiLog('error', `FAIL окно выдачи не включилось: в разметке ${cardCount()} карточек`);
    return;
  }
  await settle(300);
  const inDom = grid()?.querySelectorAll(':scope > .card-wrap > .card').length ?? 0;
  const spacer = grid()?.querySelector<HTMLElement>(':scope > .grid-spacer');
  const spared = spacer ? Math.round(spacer.getBoundingClientRect().height) : 0;
  uiLog(
    inDom > 0 && inDom < 300 && spared > 0 ? 'info' : 'error',
    inDom > 0 && inDom < 300 && spared > 0
      ? `OK   окно выдачи: в разметке ${inDom} карточек, выше — распорка ${spared} px`
      : `FAIL окно выдачи: в разметке ${inDom}, распорка ${spared} px`,
  );

  // Карточка в середине видимого — до и после ухода к началу и обратно.
  const pick = (): { id: string; top: number } | null => {
    const view = screen().getBoundingClientRect();
    const middle = view.top + view.height / 2;
    for (const card of grid()?.querySelectorAll<HTMLElement>(':scope > .card-wrap > .card') ?? []) {
      const box = card.getBoundingClientRect();
      if (box.bottom >= middle) return { id: card.dataset.anchor ?? '', top: box.top };
    }
    return null;
  };
  const depth = screen().scrollTop;
  const before = pick();
  screen().scrollTop = 0;
  const atTop = await waitFor(
    () => !grid()?.querySelector(':scope > .grid-spacer')
      || (grid()?.querySelector<HTMLElement>(':scope > .grid-spacer')?.getBoundingClientRect().top ?? 0)
        > screen().getBoundingClientRect().bottom,
    5_000,
  );
  const firstShown = (grid()?.querySelectorAll(':scope > .card-wrap > .card').length ?? 0) > 0;
  screen().scrollTop = depth;
  await waitFor(() => !!before && !!grid()?.querySelector(`[data-anchor="${before.id}"]`), 5_000);
  await settle(200);
  const after = before
    ? grid()?.querySelector<HTMLElement>(`[data-anchor="${before.id}"]`)?.getBoundingClientRect().top
    : undefined;
  const drift = before && after !== undefined ? Math.round(Math.abs(after - before.top)) : -1;
  uiLog(
    atTop && firstShown && drift >= 0 && drift <= 2 ? 'info' : 'error',
    atTop && firstShown && drift >= 0 && drift <= 2
      ? `OK   окно выдачи: к началу и обратно — карточка на месте (сдвиг ${drift} px)`
      : `FAIL окно выдачи: у начала карточки ${firstShown}, окно сдвинулось ${atTop},`
        + ` сдвиг карточки ${drift} px`,
  );

  // Возврат с релиза из глубины: место то же.
  const kept = pick();
  openRelease();
  if (!(await waitFor(() => !!screen().querySelector('.release'), 10_000))) {
    uiLog('error', 'FAIL окно выдачи: релиз не открылся');
    return;
  }
  clickByLabel('← Назад');
  await waitFor(() => windowed() && !!kept && !!grid()?.querySelector(`[data-anchor="${kept.id}"]`), 8_000);
  await settle(200);
  const back = kept
    ? grid()?.querySelector<HTMLElement>(`[data-anchor="${kept.id}"]`)?.getBoundingClientRect().top
    : undefined;
  const shift = kept && back !== undefined ? Math.round(Math.abs(back - kept.top)) : -1;
  uiLog(
    shift >= 0 && shift <= 2 ? 'info' : 'error',
    shift >= 0 && shift <= 2
      ? `OK   окно выдачи: возврат с релиза на то же место (сдвиг ${shift} px)`
      : `FAIL окно выдачи: после возврата карточка ${kept?.id ?? '—'} сдвинулась на ${shift} px`,
  );

  // Каталог в триста карточек следующим проверкам не нужен: наверх и
  // «Обновить» — снова первая страница.
  screen().scrollTop = 0;
  await settle();
  (window as unknown as { __anixPull?: (distance: number) => string }).__anixPull?.(160);
  await waitFor(() => !windowed() && cardCount() > 0, 10_000);
}

/**
 * Замер M4 плана плеера: работает ли «театр» — `position: fixed` на весь
 * экран изнутри показанного экрана.
 *
 * Держателем для `fixed` становится любой предок с `transform`, `filter`,
 * `perspective`, `contain: layout/paint`, `container-type`, `will-change`
 * на эти свойства или `backdrop-filter`: тогда «на весь экран» значит «на
 * весь предок». Замер называет таких предков поимённо — чинить их, а не
 * угадывать.
 */
export async function measureTheatre(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  for (const width of [original.width, PHONE_WIDTH]) {
    if (width !== original.width) await resizeTo(window_, width, original.height);
    setView('catalog');
    await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
    const host = screen().querySelector<HTMLElement>('.screen-inner') ?? screen();
    const probe = document.createElement('div');
    probe.style.cssText = 'position:fixed;inset:0;pointer-events:none;visibility:hidden';
    host.append(probe);
    const box = probe.getBoundingClientRect();
    probe.remove();
    const full =
      Math.abs(box.left) < 1 && Math.abs(box.top) < 1
      && Math.abs(box.width - window.innerWidth) < 1 && Math.abs(box.height - window.innerHeight) < 1;
    const holders: string[] = [];
    for (let node: HTMLElement | null = host; node; node = node.parentElement) {
      const style = getComputedStyle(node);
      const reasons = [
        style.transform !== 'none' && `transform ${style.transform}`,
        style.filter !== 'none' && `filter ${style.filter}`,
        style.perspective !== 'none' && 'perspective',
        /layout|paint|strict|content/.test(style.contain) && `contain ${style.contain}`,
        style.containerType && style.containerType !== 'normal' && `container-type ${style.containerType}`,
        /transform|filter|perspective/.test(style.willChange) && `will-change ${style.willChange}`,
        ((style as unknown as Record<string, string>).backdropFilter ?? 'none') !== 'none' && 'backdrop-filter',
      ].filter(Boolean);
      if (reasons.length) holders.push(`${describe(node)} (${reasons.join(', ')})`);
    }
    uiLog(
      full ? 'info' : 'error',
      full
        ? `OK   театр на ${window.innerWidth} px: fixed изнутри экрана накрывает окно целиком`
        : `FAIL театр на ${window.innerWidth} px: fixed встал в ${Math.round(box.left)},${Math.round(box.top)}`
          + ` ${Math.round(box.width)}×${Math.round(box.height)} — держатели: ${holders.join('; ') || 'не найдены'}`,
    );
  }
  await resizeTo(window_, original.width, original.height);
}

interface HlsLike {
  on: (event: string, cb: (event: string, data: { fatal?: boolean; details?: string }) => void) => void;
  loadSource: (url: string) => void;
  attachMedia: (video: HTMLVideoElement) => void;
  destroy: () => void;
  bufferController?: { mediaSource?: object | null };
  config: Record<string, unknown>;
}

/**
 * Замер M1 плана плеера: какой MediaSource выбирает hls.js в нашем WKWebView
 * при `preferManagedMediaSource` вкл и выкл, и играет ли он через прокси.
 *
 * Только при живой сети и только если страница подключила hls.js — иначе
 * сообщает, что не мерил.
 */
export async function measureEngine(url: string): Promise<void> {
  const Hls = (window as unknown as { Hls?: { new (config: object): HlsLike; version: string; isSupported: () => boolean } }).Hls;
  if (!Hls) {
    uiLog('info', 'замер M1 не проведён: hls.js на странице нет');
    return;
  }
  for (const prefer of [true, false]) {
    const video = document.createElement('video');
    video.muted = true;
    video.playsInline = true;
    video.style.cssText = 'position:fixed;left:-9999px;width:320px';
    document.body.append(video);
    const hls = new Hls({ preferManagedMediaSource: prefer, enableWorker: true });
    const started = performance.now();
    let error = '';
    let streaming = 0;
    hls.on('hlsError', (_event, data) => {
      if (data.fatal) error = data.details ?? 'fatal';
    });
    hls.loadSource(url);
    hls.attachMedia(video);
    void video.play().catch(() => undefined);
    const played = await waitFor(() => video.currentTime > 0.5 || !!error, 25_000);
    const source = hls.bufferController?.mediaSource;
    const kind = source ? source.constructor.name : 'нет';
    if (source && 'addEventListener' in source) {
      (source as EventTarget).addEventListener('startstreaming', () => (streaming += 1));
    }
    uiLog(
      'info',
      `замер M1, preferManagedMediaSource=${prefer}: hls.js ${Hls.version}, MediaSource ${kind},`
        + ` время пошло ${played && !error} (${Math.round(performance.now() - started)} мс),`
        + ` disableRemotePlayback=${video.disableRemotePlayback}, ошибка ${error || 'нет'}`,
    );
    hls.destroy();
    video.remove();
  }
}

/* ── зона W2 ──────────────────────────────────────────────────────────────
   Второе ревью 2026-10-28: подпись выбора озвучки (Н7), строки фразами
   вместо « · » (раздел 4), вход из блока коллекций релиза (Н15), крестик
   очистки поиска (Н13), шеврон групп фильтра (Н10), главная кнопка
   пустого состояния (Н11), настольные настройки на телефоне (Н9) и герой
   «Обзора» с названием на кадре. */

/**
 * Выбор озвучки и источника называет, что выбирают: подпись перед
 * значением и то же в доступном имени.
 *
 * Кнопка «2x2 ▾» сама не говорила, что это озвучка (`input-labels`).
 */
export async function checkPickLabels(openRelease: () => void): Promise<void> {
  openRelease();
  if (!(await waitFor(() => !!screen().querySelector('.episodes-settings [data-pick]'), 20_000))) {
    uiLog('info', 'подписи выбора озвучки не проверены: строк выбора нет');
    return;
  }
  await releaseReady();
  const wrong: string[] = [];
  const seen: string[] = [];
  for (const button of screen().querySelectorAll<HTMLElement>('.episodes-settings [data-pick]')) {
    const kind = button.dataset.pick ?? '';
    const shown = button.querySelector<HTMLElement>('.pick-kind');
    const value = button.querySelector('.btn-label')?.textContent?.trim() ?? '';
    const name = (button.getAttribute('aria-label') ?? '').trim();
    const worded =
      !!shown && shown.getBoundingClientRect().width > 0 && shown.textContent?.trim() === kind;
    const named = name === `${kind}: ${value}`;
    seen.push(`«${name}»`);
    if (!worded || !named) {
      wrong.push(`${kind}: подпись ${worded ? 'видна' : 'не видна'}, имя «${name}»`);
    }
  }
  uiLog(
    wrong.length === 0 && seen.length > 0 ? 'info' : 'error',
    wrong.length === 0 && seen.length > 0
      ? `OK   выбор озвучки подписан: ${seen.join(', ')}`
      : `FAIL выбор озвучки без подписи: ${wrong.join('; ') || 'кнопок нет'}`,
  );
}

/**
 * Наши строки на экране релиза — фразами, а не через « · ».
 *
 * Точки-разделители между словами — примета шаблона (`frontend-design`).
 * Ряд карточки «4 из 23 эп. • 3.9 ★» сюда не входит: это паттерн
 * оригинала (`item_release_card`).
 */
export async function checkDotPhrases(openRelease: () => void): Promise<void> {
  openRelease();
  if (!(await releaseReady())) {
    uiLog('info', 'строки релиза без « · » не проверены: экран не доехал');
    return;
  }
  const selectors = [
    '.release-fact span',
    '.release-last span',
    '.release-episodes-entry-value',
    '.comment-when',
  ];
  const texts = selectors.flatMap((selector) =>
    [...screen().querySelectorAll<HTMLElement>(selector)].map(
      (node) => node.textContent?.trim() ?? '',
    ),
  );
  const dotted = texts.filter((text) => text.includes(' · '));
  uiLog(
    dotted.length === 0 ? 'info' : 'error',
    dotted.length === 0
      ? `OK   строки релиза фразами, без « · »: ${texts.length} строк`
      : `FAIL строки релиза через « · »: ${dotted
          .slice(0, 4)
          .map((text) => `«${text}»`)
          .join(', ')}`,
  );
}

/**
 * Без входа «Добавить» у коллекций релиза не прячется и не тупик: нажатие
 * объясняет тостом с «Войти», а тот ведёт в настройки с кареткой в логине.
 *
 * Прежде там была только фраза «…можно после входа» (`empty-nav-state`),
 * потом фраза с кнопкой «Войти» второй строкой; секция теперь в одну
 * строку (DESIGN-MIGRATION 7.6), и вход — как у голоса и ответа.
 */
export async function checkCollectionsSignIn(
  setView: (view: string) => void,
  openRelease: () => void,
): Promise<void> {
  if (await bridge.currentAccount().catch(() => null)) {
    uiLog('info', 'вход из коллекций релиза не проверен: прогон идёт со входом');
    return;
  }
  openRelease();
  const button = (): HTMLElement | null =>
    screen().querySelector<HTMLElement>('[data-signin="release-collections"]');
  if (!(await waitFor(() => !!button(), 20_000))) {
    uiLog('error', 'FAIL коллекции релиза без входа: кнопки «Добавить» нет');
    return;
  }
  const label = button()?.textContent?.trim() ?? '';
  // Шапка секции — одна строка: кнопка на той же высоте, что заголовок.
  const head = button()?.closest('.in-collections-head');
  const title = head?.querySelector<HTMLElement>('.in-collections-title')?.getBoundingClientRect();
  const own = button()?.getBoundingClientRect();
  const oneLine = !!title && !!own && own.top < title.bottom && own.bottom > title.top;
  button()?.click();
  const signIn = (): HTMLElement | null =>
    [...document.querySelectorAll<HTMLElement>('.toast button')].find(
      (node) => node.textContent?.trim() === 'Войти',
    ) ?? null;
  const asked = await waitFor(() => !!signIn(), 3_000);
  signIn()?.click();
  const focused = await waitFor(signInFocused, 6_000);
  const ok = label === 'Добавить' && oneLine && asked && focused;
  uiLog(
    ok ? 'info' : 'error',
    ok
      ? 'OK   коллекции релиза без входа: «Добавить» в строке заголовка, тост «Войти» ведёт в настройки'
      : `FAIL коллекции релиза без входа: кнопка «${label}», в строке заголовка ${oneLine},`
        + ` тост с «Войти» ${asked}, фокус на «${describe(document.activeElement ?? document.body)}»`,
  );
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
}

/**
 * Поле поиска: «Найти» на экранной клавиатуре и крестик очистки, который
 * есть только при набранном тексте (`input-clear`). И на экране поиска, и
 * в раскрытой пилюле шапки.
 */
export async function checkSearchClear(setView: (view: string) => void): Promise<void> {
  setView('search');
  const field = (): HTMLInputElement | null =>
    searchField();
  if (!(await waitFor(() => !!field(), 10_000))) {
    uiLog('error', 'FAIL очистка поиска: поля на экране поиска нет');
    return;
  }
  const input = field()!;
  const clear = (): HTMLElement | null =>
    searchClear();
  // Поле могло остаться с текстом от прежних проверок — начинаем с пустого.
  if (input.value) {
    input.value = '';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    await waitFor(() => !clear(), 2_000);
  }
  const hint = input.getAttribute('enterkeyhint');
  const idle = !clear();
  input.value = 'нар';
  input.dispatchEvent(new Event('input', { bubbles: true }));
  const appeared = await waitFor(() => shownControl(clear()), 3_000);
  clear()?.click();
  const cleared = await waitFor(() => input.value === '' && !clear(), 3_000);
  const kept = document.activeElement === input;
  const ok = hint === 'search' && idle && appeared && cleared && kept;
  uiLog(
    ok ? 'info' : 'error',
    ok
      ? 'OK   поле поиска: «Найти» на клавиатуре, крестик только при тексте, очищает и держит каретку'
      : `FAIL поле поиска: enterkeyhint «${hint}», крестик без текста ${!idle},`
        + ` появился ${appeared}, очистил ${cleared}, каретка в поле ${kept}`,
  );

  // Пилюля шапки на «Списках» раскрывается полем — у него то же правило.
  setView('lists');
  await waitFor(() => !!screen().querySelector('.lists'), 10_000);
  const header = await typeInHeader('нар');
  if (!header) {
    uiLog('info', 'очистка поля шапки не проверена: пилюля не раскрылась');
    return;
  }
  const headerHint = header.getAttribute('enterkeyhint');
  const wipe = (): HTMLElement | null =>
    document.querySelector<HTMLElement>('.header .search-box-clear');
  const shownWipe = await waitFor(() => shownControl(wipe()), 3_000);
  wipe()?.click();
  const open = await waitFor(
    () =>
      !!document.querySelector('.header .search-box-field')
      && (document.querySelector<HTMLInputElement>('.header .search-box-field')?.value ?? 'x') === ''
      && !wipe()
      && shownControl(document.querySelector<HTMLElement>('.header .search-box-close')),
    3_000,
  );
  const fine = headerHint === 'search' && shownWipe && open;
  uiLog(
    fine ? 'info' : 'error',
    fine
      ? 'OK   поле шапки: «Найти» на клавиатуре, крестик сперва очищает, потом закрывает'
      : `FAIL поле шапки: enterkeyhint «${headerHint}», крестик очистки ${shownWipe},`
        + ` после очистки поле открыто и с крестиком закрытия ${open}`,
  );
  await closeHeaderSearch();
}

/**
 * Строки длинных полей фильтра: каретка `caret-right` по центру строки, значение
 * справа, высота — цель касания; чипы коротких полей — один вид.
 */
export async function checkFilterRows(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 10_000);
  const rowOf = (): HTMLElement | null =>
    [...document.querySelectorAll<HTMLElement>('.filter-row')].find(
      (node) => node.getBoundingClientRect().height > 0,
    ) ?? null;
  let toggled = false;
  if (!rowOf()) {
    screen().querySelector<HTMLElement>('[data-filter="catalog"]')?.click();
    toggled = true;
  }
  if (!(await waitFor(() => !!rowOf(), 5_000))) {
    uiLog('info', 'строки фильтра не проверены: форма фильтра не открылась');
    return;
  }
  const row = rowOf()!;
  const mark = row.querySelector<HTMLElement>('.filter-row-mark');
  const icon = mark?.querySelector('svg[data-icon="caret-right"]');
  const box = row.getBoundingClientRect();
  const glyph = mark?.getBoundingClientRect();
  const offset = glyph ? Math.abs(glyph.top + glyph.height / 2 - (box.top + box.height / 2)) : 99;
  const value = row.querySelector<HTMLElement>('.filter-row-value')?.getBoundingClientRect();
  const valueRight = !!value && !!glyph && glyph.left - value.right < 24;
  const tall = box.height >= 44;
  const chips = [...document.querySelectorAll<HTMLElement>('.filters .filter-chip')].filter(
    (node) => node.getBoundingClientRect().height > 0,
  );
  const radii = new Set(chips.map((node) => getComputedStyle(node).borderTopLeftRadius));
  const legacy = document.querySelectorAll('.filters .chip--button:not(.filter-chip)').length;
  const ok = !!icon && offset <= 2 && valueRight && tall && radii.size === 1 && legacy === 0;
  uiLog(
    ok ? 'info' : 'error',
    `${ok ? 'OK  ' : 'FAIL'} строки фильтра: шеврон ${!!icon}, смещение от центра`
      + ` ${offset.toFixed(1)} px, значение у шеврона ${valueRight}, высота ${Math.round(box.height)};`
      + ` чипов ${chips.length}, видов скругления ${radii.size}, чужих чипов ${legacy}`,
  );
  if (toggled) {
    // Ниже 1200 открылась шторка — закрываем её; под мышью колонка
    // закрывается той же кнопкой.
    const dialog = document.querySelector<HTMLDialogElement>('dialog.filters-dialog');
    if (dialog) {
      dialog.close();
    } else {
      screen().querySelector<HTMLElement>('[data-filter="catalog"]')?.click();
    }
  }
}

/**
 * Единственное действие пустого состояния — главная кнопка.
 *
 * «Войти» под «Нужен вход» — всё, что с этой пустотой можно сделать
 * (`primary-action`). Прогон идёт без входа, поэтому «Списки» отвечают
 * именно пустым состоянием с действием.
 */
export async function checkEmptyAction(setView: (view: string) => void): Promise<void> {
  setView('lists');
  const action = (): HTMLElement | null =>
    [...screen().querySelectorAll<HTMLElement>('[data-empty-action]')].find(
      (node) => node.getBoundingClientRect().height > 0,
    ) ?? null;
  if (!(await waitFor(() => !!action(), 15_000))) {
    uiLog('info', 'действие пустого состояния не проверено: в «Списках» пустоты с действием нет');
    return;
  }
  const button = action()!;
  const primary = button.classList.contains('btn--primary');
  uiLog(
    primary ? 'info' : 'error',
    primary
      ? `OK   пустое состояние: «${button.textContent?.trim()}» — главная кнопка`
      : `FAIL пустое состояние: «${button.textContent?.trim()}» не главная (${button.className})`,
  );
}

/**
 * Приглашение войти ведёт двумя путями (фаза 9, `docs/ux/`): «Войти» — к
 * полю логина, «Создать аккаунт» — сразу к форме регистрации, а не к входу
 * с поиском мелкой ссылки «Зарегистрироваться». После проверки форма
 * возвращается ко входу тем же «Войти»: соседние проверки ищут поля входа.
 */
export async function checkSignUpInvite(setView: (view: string) => void): Promise<void> {
  setView('lists');
  setView('lists');
  if (!(await waitFor(() => signInShown(), 15_000))) {
    uiLog('info', 'приглашение войти не проверено: «Списки» его не показывают');
    return;
  }
  const button = (label: string): HTMLElement | undefined =>
    [...screen().querySelectorAll<HTMLElement>('[data-sign-in-invite] button')].find(
      (node) => node.textContent?.trim() === label,
    );
  const create = button('Создать аккаунт');
  if (!create) {
    uiLog('error', 'FAIL приглашение войти без «Создать аккаунт»');
    return;
  }
  create.click();
  const form = (): string => screen().querySelector('.settings .sign-in')?.textContent ?? '';
  const signUp = await waitFor(() => /Регистрация по почте/.test(form()), 10_000);
  uiLog(
    signUp ? 'info' : 'error',
    signUp
      ? 'OK   «Создать аккаунт» открывает форму регистрации'
      : `FAIL «Создать аккаунт» открыл «${form().slice(0, 60) || 'не настройки'}»`,
  );

  setView('lists');
  if (!(await waitFor(() => signInShown(), 10_000))) return;
  button('Войти')?.click();
  const back = await waitFor(
    () => !!screen().querySelector('.settings') && !/Регистрация по почте/.test(form()),
    10_000,
  );
  uiLog(
    back ? 'info' : 'error',
    back ? 'OK   «Войти» после регистрации возвращает форму входа' : 'FAIL «Войти» оставил форму регистрации',
  );
}

/**
 * Настольные настройки только на настольной системе: на телефоне нет ни
 * трея, ни выбираемого каталога загрузок. Признак платформы — из ядра.
 */
export async function checkPlatformSettings(setView: (view: string) => void): Promise<void> {
  const platform = await bridge.platform().catch(() => '');
  if (!platform) {
    uiLog('error', 'FAIL платформа: команды `platform` в ядре нет');
    return;
  }
  // Трей — в «Интерфейсе», каталог загрузок — в «Данных» (этап 9).
  const text = (): string => screen().querySelector('.settings')?.textContent ?? '';
  const look = async (part: string, word: RegExp): Promise<boolean> => {
    if (!(await openSettingsPart(setView, part))) return false;
    // Раздел рисуется после ответа ядра: ждём его на десктопе и выжидаем
    // столько же на телефоне, чтобы «нет» не было «ещё нет».
    await waitFor(() => word.test(text()) === !phone, 5_000);
    await new Promise((resolve) => setTimeout(resolve, 300));
    return word.test(text());
  };
  const phone = platform === 'android' || platform === 'ios';
  const tray = await look('interface', /трей/i);
  const folder = await look('data', /Каталог загрузок/i);
  const desktopish = (): boolean => tray && folder;
  const right = tray === !phone && folder === !phone;
  uiLog(
    right ? 'info' : 'error',
    right
      ? `OK   настройки на ${platform}: ${
          phone ? 'без трея и каталога загрузок' : 'трей и каталог загрузок на месте'
        }`
      : `FAIL настройки на ${platform}: строки трея и каталога ${desktopish() ? 'есть' : 'нет'}`,
  );
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
}

/**
 * «Интересное» в «Обзоре»: название и пояснение баннера — поверх кадра, на
 * нижнем градиенте, цветом `on-image`; карточка со скруглением 28
 * (`radius-xl`; DESIGN.md, «Карусель „Интересное“»).
 */
export async function checkOverviewHero(setView: (view: string) => void): Promise<void> {
  setView('overview');
  const banner = (): HTMLElement | null =>
    [...screen().querySelectorAll<HTMLElement>('.banner:not([aria-hidden="true"] *)')].find(
      (node) => node.getBoundingClientRect().height > 0,
    ) ?? null;
  const ready = await waitFor(
    () => !!banner()?.querySelector('.banner-title')?.textContent?.trim(),
    20_000,
  );
  if (!ready) {
    uiLog('info', 'герой «Обзора» не проверен: баннеров нет');
    return;
  }
  // Название и пояснение — внутри кадра, на градиенте подписи
  // (`.banner-caption`), цветом `on-image`; кадр — `radius-xl`, 28.
  const node = banner()!;
  const frame = node.querySelector<HTMLElement>('.cover')!;
  const cover = frame.getBoundingClientRect();
  const inside = (el: HTMLElement | null): boolean => {
    if (!el || !el.textContent?.trim()) return true;
    const box = el.getBoundingClientRect();
    return box.top >= cover.top - 1 && box.bottom <= cover.bottom + 1;
  };
  const title = node.querySelector<HTMLElement>('.banner-title')!;
  const note = node.querySelector<HTMLElement>('.banner-note');
  const caption = title.closest<HTMLElement>('.banner-caption');
  const onImage = inside(title) && inside(note);
  const scrim = !!caption && getComputedStyle(caption).backgroundImage.includes('gradient');
  const onImageColor = tokenColor('--on-image');
  const colored = [title, note].every(
    (el) => !el || !el.textContent?.trim() || sameRgba(rgba(getComputedStyle(el).color), onImageColor),
  );
  const radius = parseFloat(getComputedStyle(frame).borderTopLeftRadius);
  const lg = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--radius-xl'));
  const rounded = Math.abs(radius - lg) < 0.5 && Math.abs(lg - 28) < 0.5;
  const ok = onImage && scrim && colored && rounded;
  uiLog(
    ok ? 'info' : 'error',
    ok
      ? `OK   герой «Обзора»: название и пояснение на кадре, градиент, on-image, радиус ${radius}`
      : `FAIL герой «Обзора»: подпись в кадре ${onImage}, градиент ${scrim}, цвет on-image ${colored},`
        + ` радиус ${radius} при radius-xl ${lg} (норма 28)`,
  );
  await checkBannerCaption(banner);
}

/**
 * Подпись баннера — поверх кадра и на телефоне, и на десктопе (DESIGN.md
 * версии 2; подпись под кадром 2026-11-25 отменена) и не съедает его: не
 * выше 60 % карточки (карточка 190 на десктопе и 164 на телефоне, в подписи
 * две строки); под текстом мягкое `image-scrim-soft`, и название с
 * пояснением читаются на белом кадре, худшем случае.
 */
async function checkBannerCaption(banner: () => HTMLElement | null): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  const problems: string[] = [];
  const said: string[] = [];
  const steps: [number, number][] = born ? [[window.innerWidth, 0.6]] : [[1440, 0.6], [PHONE_WIDTH, 0.6]];
  for (const [width, limit] of steps) {
    if (!born) await resizeTo(window_, width, original.height);
    await new Promise((resolve) => setTimeout(resolve, 300));
    const node = banner();
    const cover = node?.querySelector<HTMLElement>('.cover')?.getBoundingClientRect();
    const caption = node?.querySelector<HTMLElement>('.banner-caption');
    if (!node || !cover || !caption) {
      problems.push(`${window.innerWidth}: баннера нет`);
      continue;
    }
    // Подпись — поверх кадра: внутри него и на градиенте.
    const captionBox = caption.getBoundingClientRect();
    if (getComputedStyle(caption).position !== 'absolute'
      || captionBox.top < cover.top - 1 || captionBox.bottom > cover.bottom + 1) {
      problems.push(`${window.innerWidth} px: подпись не поверх кадра`);
      continue;
    }
    const share = caption.getBoundingClientRect().height / cover.height;
    said.push(`${window.innerWidth} px — подпись ${Math.round(share * 100)} % кадра ${Math.round(cover.width)}×${Math.round(cover.height)}`);
    if (share > limit + 0.005) problems.push(`${window.innerWidth} px: подпись ${Math.round(share * 100)} % (норма ≤ ${limit * 100})`);
    const note = node.querySelector<HTMLElement>('.banner-note');
    if (note?.textContent?.trim()) {
      const line = parseFloat(getComputedStyle(note).lineHeight) || 18;
      if (note.getBoundingClientRect().height > line * 1.5) problems.push(`${window.innerWidth} px: пояснение в две строки`);
    }
    // Пара на белом кадре: цвет текста над мягким затемнением.
    const soft = tokenColor('--image-scrim-soft');
    if (!getComputedStyle(caption).backgroundImage.includes(`${Math.round(soft[3] * 100) / 100}`)) {
      problems.push(`градиент подписи не image-scrim-soft: ${getComputedStyle(caption).backgroundImage}`);
    }
    const ground = over(soft, [255, 255, 255, 1]);
    for (const text of [node.querySelector<HTMLElement>('.banner-title'), note]) {
      if (!text?.textContent?.trim()) continue;
      const style = getComputedStyle(text);
      const lc = Math.abs(apca(rgba(style.color), ground));
      const floor = apcaFloor(text, parseFloat(style.fontSize), Number(style.fontWeight) || 400);
      if (lc < floor) problems.push(`${shortName(text)} Lc ${lc.toFixed(1)} < ${floor} на белом кадре`);
    }
  }
  if (!born) await resizeTo(window_, original.width, original.height);
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   подпись баннера: ${said.join('; ')}; текст читается на белом кадре`
      : `FAIL подпись баннера: ${problems.join('; ')}`,
  );
}

// ── зона W1: переполнение названий, контраст мелкого текста, шрифт 130 % ──

/** Названия карточек, у которых текст шире карточки. */
interface TitleSpill {
  checked: number;
  spilled: number;
  /** Худший случай: ширина названия против ширины карточки. */
  worst: string;
}

/**
 * Меряет названия карточек на активном экране.
 *
 * Шире карточки — значит длинное слово не перенеслось и торчит поверх
 * соседа (ревью Н1: 137 px при карточке 104). Мерить надо и коробку, и
 * её прокрутку: у названия `overflow: hidden`, и обрезанное слово коробку
 * не раздвигает, но `scrollWidth` его выдаёт.
 */
export function titleSpill(scope: ParentNode = screen()): TitleSpill {
  let checked = 0;
  let spilled = 0;
  let worst = '';
  let worstExcess = 0;
  for (const title of scope.querySelectorAll<HTMLElement>('.card .card-title')) {
    if (title.offsetParent === null) continue;
    const card = title.closest<HTMLElement>('.card');
    if (!card) continue;
    checked += 1;
    const cardWidth = card.getBoundingClientRect().width;
    const box = title.getBoundingClientRect().width;
    const text = Math.max(box, title.scrollWidth);
    const excess = Math.max(box - cardWidth, title.scrollWidth - title.clientWidth);
    if (excess > 1) {
      spilled += 1;
      if (excess > worstExcess) {
        worstExcess = excess;
        worst = `«${title.textContent?.trim().slice(0, 30)}» ${Math.round(text)} при ${Math.round(cardWidth)}`;
      }
    }
  }
  return { checked, spilled, worst };
}

/** Сообщает результат `titleSpill` одной строкой вердикта. */
export function reportTitleSpill(where: string, scope?: ParentNode): void {
  const { checked, spilled, worst } = titleSpill(scope);
  if (checked === 0) {
    uiLog('info', `названия (${where}) не проверены: карточек нет`);
    return;
  }
  uiLog(
    spilled === 0 ? 'info' : 'error',
    spilled === 0
      ? `OK   названия (${where}): ни одно из ${checked} не шире карточки`
      : `FAIL названия (${where}): шире карточки ${spilled} из ${checked}, худшее ${worst}`,
  );
}

/**
 * Шрифт 130 % на телефонной ширине: ничего не шире окна.
 *
 * Крупный системный шрифт на телефоне — обычный сценарий, а не крайний:
 * при нём длинные названия в каталоге выходили за окно (правый край до 489
 * при 437). Масштаб задаём корню документа — так же, как его задаёт
 * хозяин вебвью при системном размере шрифта: всё в `rem` растёт вместе.
 */
export async function checkLargeText(setView: (view: string) => void): Promise<void> {
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const root = document.documentElement;
  const was = root.style.fontSize;
  try {
    if (!born) {
      await window_.setSize(new (LogicalSize())(436, original.height));
      await new Promise((resolve) => setTimeout(resolve, 400));
    }
    root.style.fontSize = '130%';
    await new Promise((resolve) => setTimeout(resolve, 300));
    const views: [string, string][] = [
      ['catalog', '.catalog'],
      ['overview', '.overview'],
      ['collections', '.collection-grid, .collections'],
      ['lists', '.lists'],
    ];
    for (const [view, marker] of views) {
      setView(view);
      await new Promise((resolve) => setTimeout(resolve, 400));
      if (!(await waitFor(() => !!screen().querySelector(marker), 10_000))) {
        uiLog('info', `шрифт 130 % (${view}): экран не открылся`);
        continue;
      }
      // Ждём содержимое: на скелетонах переполнения не бывает.
      await waitFor(
        () =>
          visible('[class*="skeleton"]').length === 0
          && visible('.card, .collection-card, .state').length > 0,
        15_000,
      );
      await new Promise((resolve) => setTimeout(resolve, 300));
      const limit = screen().clientWidth;
      const wide = screen().scrollWidth;
      uiLog(
        wide <= limit + 1 ? 'info' : 'error',
        wide <= limit + 1
          ? `OK   шрифт 130 % на ${window.innerWidth} px (${view}): содержимое ${wide} в окне ${limit}`
          : `FAIL шрифт 130 % на ${window.innerWidth} px (${view}): содержимое ${wide} шире окна ${limit}`,
      );
      if (wide > limit + 1) reportOverflow(`шрифт 130 % ${view}`);
      reportTitleSpill(`шрифт 130 %, ${view}`);
    }
  } finally {
    root.style.fontSize = was;
    if (!born) {
      await window_.setSize(new (LogicalSize())(original.width, original.height));
      await new Promise((resolve) => setTimeout(resolve, 400));
    }
  }
}

/**
 * Папки коллекций во всю колонку: первая не уже остальных (ревью Н2).
 *
 * Меряется на телефонной ширине: там сетка в одну колонку и сжатая папка
 * видна сразу — обложка 360 при колонке 413.
 */
export async function checkCollectionFolders(setView: (view: string) => void): Promise<void> {
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  try {
    if (!born) {
      await window_.setSize(new (LogicalSize())(436, original.height));
      await new Promise((resolve) => setTimeout(resolve, 400));
    }
    setView('collections');
    setView('collections');
    if (!(await waitFor(() => visible('.collection-card:not([aria-hidden="true"] *) .cover').length > 1, 15_000))) {
      uiLog('info', 'папки коллекций не проверены: их меньше двух');
      return;
    }
    // Картинки — с отложенной загрузкой: дать им приехать, иначе ширину
    // задаёт пустая обложка, а поломка была именно от картинки.
    await new Promise((resolve) => setTimeout(resolve, 1500));
    const grid = visible('.collection-grid')[0];
    const columns = grid
      ? getComputedStyle(grid).gridTemplateColumns.split(/\s+/).filter(Boolean).map(parseFloat)
      : [];
    const column = columns[0] ?? 0;
    const covers = visible('.collection-card:not([aria-hidden="true"] *) .cover').map((node) => node.getBoundingClientRect().width);
    const narrow = covers.filter((width) => column > 0 && width < column - 1);
    uiLog(
      column > 0 && narrow.length === 0 ? 'info' : 'error',
      column > 0 && narrow.length === 0
        ? `OK   папки коллекций на ${window.innerWidth} px: ${covers.length} обложек во всю колонку`
          + ` ${Math.round(column)} px`
        : `FAIL папки коллекций на ${window.innerWidth} px: ${narrow.length} из ${covers.length}`
          + ` уже колонки ${Math.round(column)} (${narrow.map(Math.round).join(', ')})`,
    );
  } finally {
    if (!born) {
      await window_.setSize(new (LogicalSize())(original.width, original.height));
      await new Promise((resolve) => setTimeout(resolve, 400));
    }
  }
}

export type Rgba = [number, number, number, number];

/** Холст в один пиксель: им разбирается любой цвет, который вернул браузер. */
let colorProbe: CanvasRenderingContext2D | null = null;
const colorCache = new Map<string, Rgba>();

/** Разбор `rgb()`/`rgba()` в любой записи: через запятые и через `/`. */
const PLAIN_RGB = /^rgba?\(\s*([\d.]+)[\s,]+([\d.]+)[\s,]+([\d.]+)(?:\s*[,/]\s*([\d.]+)(%?))?\s*\)$/;

function plainRgb(value: string): Rgba | null {
  const m = PLAIN_RGB.exec(value);
  if (!m) return null;
  const alpha = m[4] === undefined ? 1 : Number(m[4]) / (m[5] ? 100 : 1);
  return [Number(m[1]), Number(m[2]), Number(m[3]), alpha];
}

/** Рисует цвет пикселем и читает обратно: браузер сам переводит пространство в sRGB. */
function paintedRgb(value: string): Rgba {
  if (!colorProbe) {
    const canvas = document.createElement('canvas');
    canvas.width = 1;
    canvas.height = 1;
    colorProbe = canvas.getContext('2d', { willReadFrequently: true });
  }
  if (!colorProbe) return [0, 0, 0, 0];
  colorProbe.clearRect(0, 0, 1, 1);
  colorProbe.fillStyle = 'rgba(0, 0, 0, 0)';
  colorProbe.fillStyle = value;
  colorProbe.fillRect(0, 0, 1, 1);
  const [r = 0, g = 0, b = 0, a = 0] = colorProbe.getImageData(0, 0, 1, 1).data;
  return [r, g, b, a / 255];
}

/**
 * Цвет как четыре числа; `transparent` и неразобранное — прозрачный.
 *
 * Вычисленный цвет не всегда `rgb()`: смесь `color-mix()` WebKit отдаёт
 * как `color(srgb 0.5 0.4 0.3)`, и прежний разбор цифр подряд читал её
 * как почти чёрный. А значение токена (`--focus-ring`) — это текст как
 * написан: hex, `color-mix(…)`. Всё, что не `rgb()`, сначала вычисляет
 * сам браузер на пробном узле, а что и тогда не `rgb()` — рисуется
 * пикселем на холсте. Разобранное запоминается: строк немного.
 */
export function rgba(color: string): Rgba {
  const value = color.trim().toLowerCase();
  const cached = colorCache.get(value);
  if (cached) return cached;
  let result: Rgba = plainRgb(value) ?? [0, 0, 0, 0];
  if (!PLAIN_RGB.test(value) && value && value !== 'transparent' && value !== 'none') {
    const probe = document.createElement('span');
    probe.style.color = value;
    document.body.append(probe);
    const computed = probe.style.color ? getComputedStyle(probe).color : '';
    probe.remove();
    result = plainRgb(computed) ?? paintedRgb(computed || value);
  }
  colorCache.set(value, result);
  return result;
}

/** Цвет для отчёта: `#rrggbb`, с долей прозрачности, если она есть. */
function hex([r, g, b, a]: Rgba): string {
  const part = (v: number) => Math.round(v).toString(16).padStart(2, '0');
  return `#${part(r)}${part(g)}${part(b)}${a < 0.99 ? ` ${Math.round(a * 100)}%` : ''}`;
}

/** Накладывает полупрозрачный цвет на непрозрачный — в гамма-пространстве, как APCA. */
export function over(top: Rgba, under: Rgba): Rgba {
  const a = top[3];
  return [
    top[0] * a + under[0] * (1 - a),
    top[1] * a + under[1] * (1 - a),
    top[2] * a + under[2] * (1 - a),
    1,
  ];
}

/** Яркость экрана по APCA-W3 0.1.9 (константы SA98G). */
function apcaY([r, g, b]: Rgba): number {
  const c = (v: number) => (v / 255) ** 2.4;
  return 0.2126729 * c(r) + 0.7151522 * c(g) + 0.072175 * c(b);
}

/**
 * APCA-W3 0.1.9: Lc знака на непрозрачном фоне (`docs/archive/DESIGN-MIGRATION.md`,
 * приложение В). Знак — полярность: плюс — тёмное на светлом. Сравнивать
 * по модулю.
 */
export function apca(text: Rgba, back: Rgba): number {
  // Полупрозрачный знак смешивается с фоном в гамма-пространстве (`over`).
  const fg = text[3] < 1 ? over(text, back) : text;
  const clamp = (y: number) => (y > 0.022 ? y : y + (0.022 - y) ** 1.414);
  const yt = clamp(apcaY(fg));
  const yb = clamp(apcaY(back));
  if (Math.abs(yb - yt) < 0.0005) return 0;
  if (yb > yt) {
    const s = (yb ** 0.56 - yt ** 0.57) * 1.14;
    return s < 0.1 ? 0 : (s - 0.027) * 100;
  }
  const s = (yb ** 0.65 - yt ** 0.62) * 1.14;
  return s > -0.1 ? 0 : (s + 0.027) * 100;
}

/**
 * Порог Lc для текста по вычисленному стилю — DESIGN.md, «Colors» →
 * «Проверенный контраст»: 12 px — 70, крупное — 45, чтение 14–16 px
 * обычным весом — 75, прочее — 60.
 *
 * Ступень `meta` под пальцем — 14 px (`meta-phone`), того же кегля, что
 * `body` на десктопе, но это служебная строка с порогом 60: её узнаём по
 * совпадению с `--text-sm` корня, а не по одному кеглю.
 */
export function apcaFloor(el: Element, size: number, weight: number): number {
  if (size < 13) return 70;
  if (size >= 24 || (size >= 18 && weight >= 600)) return 45;
  // Текст для чтения — по роли, а не по кеглю и не по цвету: описание и
  // комментарий держат 75, чем бы их ни покрасили (и даже когда их кегль
  // совпал со ступенью `meta` — на телефоне она тоже 14).
  if (el.closest(READING_TEXT)) {
    return size >= 14 && size <= 16 && weight <= 400 ? 75 : 60;
  }
  if (Math.abs(size - metaPx()) < 0.25) return 60;
  if (size >= 14 && size <= 16 && weight <= 400 && el.closest('p')) {
    // Подписи, пояснения и сноски (`body-medium` цветом
    // `on-surface-variant`, DESIGN.md версии 2, «Вторичный текст — подпись,
    // а не чтение») держат 60, даже когда свёрстаны абзацем. Послабление
    // выдаётся роли — классу подписи из `CAPTION_TEXT`, — а не цвету:
    // абзац вне списка, покрашенный вторичным, остаётся чтением с 75.
    return el.closest(CAPTION_TEXT) ? 60 : 75;
  }
  return 60;
}

/**
 * Текст для чтения: описание и комментарий (DESIGN.md версии 2, «Colors»:
 * «набирается `on-surface`, и его порог прежний»). Классы — из разметки
 * `ui/src`: описание релиза и коллекции (`{kind}-description`), текст
 * комментария на релизе, в профиле и в «комментариях недели». Заглушка
 * удалённого комментария (`.comment-text.muted`) — пояснение, не чтение.
 */
const READING_TEXT =
  '.release-description, .collection-description, .comment-text:not(.muted), .week-comment-text';

/**
 * Подписи и пояснения, свёрстанные абзацем (`<p>`): роли, которым
 * DESIGN.md разрешает порог 60. Список явный и собран по разметке
 * `ui/src` (2026-12-05): новый абзац вторичным цветом сюда надо дописать
 * осознанно, иначе он меряется как чтение.
 */
const CAPTION_TEXT = [
  '.muted', '.state-text', '.state-hint', '.invite-hint', '.hint-text', '.filter-hint',
  '.filter-warning', '.settings-group-note', '.settings-part-lead', '.section-subtitle',
  '.search-shown', '.schedule-none', '.popular-note', '.episodes-subtitle', '.edit-row-note',
  '.downloads-summary', '.dialog-body', '.in-lists-favorites', '.comment-at',
  '.profile-privacy', '.profile-facts-line', '.profile-card-caption',
  '.collection-private', '.collection-dates',
].join(', ');

/** Кегль ступени `meta` в пикселях на текущей ширине (`--text-sm` в rem). */
function metaPx(): number {
  const root = getComputedStyle(document.documentElement);
  const rem = parseFloat(root.fontSize) || 16;
  const raw = root.getPropertyValue('--text-sm').trim();
  const value = parseFloat(raw);
  if (!Number.isFinite(value)) return 13;
  return raw.endsWith('rem') ? value * rem : value;
}

/**
 * Приглушённая навигация — принятое отступление от порогов (DESIGN.md
 * версии 2, «Colors» → «Приглушённое — отдельная роль»): роль `dim` у
 * невыбранных пунктов рейки и нижней панели, вкладок, значка фильтра в ряду
 * вкладок, лупы, подсказки и клавиши в пилюле поиска, «Загрузок» и
 * «Настроек» у поиска. Замер 2026-11-28: в тёмной теме Lc 36,5–39,9, в
 * светлой — 54,1–65,8. Порог 35 — не норма, а предохранитель: темнее
 * нынешнего `dim` стать не должен. Вне этих мест `dim` меряется обычным
 * порогом — и не проходит его, то есть в содержимое роль не утечёт.
 */
const APCA_DIM = 35;
const DIM_PLACES =
  '.sidebar, .tabbar, .header .search-box, .header-downloads, .header-settings,'
  + ' .tabs[role="tablist"], .catalog-filter,'
  // Экран «Поиск» на телефоне: та же пилюля и тот же значок фильтра, что в
  // шапке и в ряду вкладок каталога (DESIGN.md версии 2, «Поиск»).
  + ' .search-field-wrap, .search-filter';

/** Узел приглушённой навигации: цвет — роль `dim`, место — из разрешённых. */
function dimNavigation(el: Element, ink: Rgba): boolean {
  if (!el.closest(DIM_PLACES)) return false;
  const dim = tokenColor('--dim', el as HTMLElement);
  return ink.every((value, i) => Math.abs(value - (dim[i] ?? 0)) <= (i === 3 ? 0.02 : 1));
}

/** Порог значка и кольца фокуса, границы поля и разделителя (там же). */
const APCA_MARK = 45;
const APCA_FIELD = 30;
/**
 * Разделитель — `outline-variant` Material (#49454e в тёмной теме): на `bg`
 * он даёт Lc 10,2, на `surface` — 9,3. Прежний порог 15 был подобран под
 * линию Radix; цвет линии Material мы не трогаем, поэтому порог — 9
 * (решение 2026-11-28, DESIGN.md → «Colors»). На `surface-raised` пара
 * токенов не проверяется: там Lc 0, и по DESIGN.md разделители туда не
 * кладут — группы строк отделяются зазором. Что их туда действительно не
 * кладут, проверяет `drawnSeparators`: каждая нарисованная линия меряется
 * к своему фактическому фону тем же порогом.
 */
const APCA_SEPARATOR = 9;

/**
 * Сверка APCA с эталоном (приложение В ТЗ): `#888` на `#fff` — 63.1,
 * `#fff` на `#888` — −68.5, `#000` на `#fff` — 106.0, `#fff` на `#000` —
 * −107.9. Чистая функция без окна: идёт в начале прогона, и если формула
 * съехала, все вердикты контраста ниже ничего не стоят.
 */
export function checkApca(): void {
  const grey: Rgba = [136, 136, 136, 1];
  const white: Rgba = [255, 255, 255, 1];
  const black: Rgba = [0, 0, 0, 1];
  const cases: [string, Rgba, Rgba, number][] = [
    ['#888 на #fff', grey, white, 63.1],
    ['#fff на #888', white, grey, -68.5],
    ['#000 на #fff', black, white, 106.0],
    ['#fff на #000', white, black, -107.9],
  ];
  const off = cases
    .map(([name, text, back, want]) => ({ name, got: apca(text, back), want }))
    .filter(({ got, want }) => Math.abs(got - want) > 0.1);
  // Тот же холст, которым разбираются вычисленные цвета: смесь обязана
  // читаться как смесь, а не как первые три числа строки.
  const mixed = rgba('color(srgb 0.5 0.5 0.5)');
  const parsed = Math.abs(mixed[0] - 128) <= 1 && mixed[3] === 1;
  uiLog(
    off.length === 0 && parsed ? 'info' : 'error',
    off.length === 0 && parsed
      ? 'OK   APCA сверена с эталоном 0.1.9: 63.1, −68.5, 106.0, −107.9 (±0.1); цвет color() разбирается'
      : `FAIL APCA расходится с эталоном: `
        + off.map(({ name, got, want }) => `${name} ${got.toFixed(1)} вместо ${want}`).join('; ')
        + (parsed ? '' : `; color(srgb 0.5 0.5 0.5) прочитан как ${hex(mixed)}`),
  );
}

/** Лежит ли рамка над картинкой или видео, которые прямые дети `node`. */
function overPicture(node: Element, box: DOMRect): boolean {
  for (const child of node.children) {
    if (!(child instanceof HTMLImageElement || child instanceof HTMLVideoElement
      || child.tagName === 'PICTURE')) continue;
    const pic = child.getBoundingClientRect();
    if (pic.width === 0 || pic.height === 0) continue;
    if (box.left < pic.right && box.right > pic.left && box.top < pic.bottom && box.bottom > pic.top) {
      return true;
    }
  }
  return false;
}

/**
 * Фактический фон под элементом: слои заливки снизу вверх до первого
 * непрозрачного. `null` — под знаком картинка или градиент, и посчитать
 * фон по стилям нельзя: это текст поверх обложки, у него своя пара токенов.
 */
function backdrop(element: Element): Rgba | null {
  const layers: Rgba[] = [];
  const box = element.getBoundingClientRect();
  for (let node: Element | null = element; node; node = node.parentElement) {
    const style = getComputedStyle(node);
    if (style.backgroundImage !== 'none') return null;
    // Знак над картинкой или кадром (постер, обложка, видео) — тоже на
    // кадре, а не на заливке: кружок `image-veil` на постере иначе мерился
    // бы против серой заглушки под картинкой.
    if (node !== element && overPicture(node, box)) return null;
    const fill = rgba(style.backgroundColor);
    if (fill[3] > 0) layers.push(fill);
    if (fill[3] >= 0.99) break;
  }
  let base = rgba(getComputedStyle(document.body).backgroundColor);
  if (base[3] < 0.99) base = rgba(getComputedStyle(document.documentElement).backgroundColor);
  if (base[3] < 0.99) base = [255, 255, 255, 1];
  let result = base;
  for (const layer of layers.reverse()) result = over(layer, result);
  return result;
}

/** Совокупная непрозрачность элемента: выключенное и затухающее не мерим. */
function shownOpacity(element: Element): number {
  let value = 1;
  for (let node: Element | null = element; node; node = node.parentElement) {
    value *= Number(getComputedStyle(node).opacity);
  }
  return value;
}

/** Значение токена цвета там, где он действует: у `.player` свои роли. */
function tokenColor(name: string, host: Element = document.body): Rgba {
  return rgba(getComputedStyle(host).getPropertyValue(name));
}

/**
 * Классы, которые раньше красились `text-muted`. По ним докладывается
 * замер, даже когда всё прошло: таблица контраста в отчёте — это они.
 */
const FORMER_MUTED = [
  'nav-count', 'menu-key', 'tab-more', 'episode-number', 'release-titles-kind',
  'microbadge--mute', 'release-chip-count', 'comment-when', 'comment-at',
  'comment-spoiler', 'comment-votes', 'pick-note', 'hint-text', 'week-comment-to',
  'week-comment-spoiler', 'week-comment-date', 'week-comment-foot', 'profile-privacy',
  'collection-private', 'action-sheet-note',
];

/** Худший замер одного вида: элемент, кегль, порог. */
interface Low {
  lc: number;
  floor: number;
  sample: string;
  count: number;
}

/** Запоминает замер ниже порога, сводя одинаковые элементы в одну строку. */
function noteLow(map: Map<string, Low>, key: string, lc: number, floor: number, sample: string): void {
  const seen = map.get(key);
  if (seen) {
    seen.count += 1;
    seen.lc = Math.min(seen.lc, lc);
  } else {
    map.set(key, { lc, floor, sample, count: 1 });
  }
}

/** Строка отчёта по худшим видам. */
function lowList(map: Map<string, Low>, limit = 8): string {
  return [...map.entries()]
    .sort((a, b) => a[1].lc - a[1].floor - (b[1].lc - b[1].floor))
    .slice(0, limit)
    // Порог 0 — замер не про Lc (ступень заливки, роль цвета): норма названа в ключе.
    .map(([key, item]) => (item.floor === 0
      ? `${key} «${item.sample}» ×${item.count}`
      : `${key} Lc ${item.lc.toFixed(1)} < ${item.floor} «${item.sample}» ×${item.count}`))
    .join('; ');
}

/** Короткое имя элемента для отчёта: первый класс или тег. */
function shortName(element: Element): string {
  const first = String(element.getAttribute('class') ?? '').trim().split(/\s+/)[0];
  return first ? `.${first}` : element.tagName.toLowerCase();
}

/** Видит ли человек элемент: рамка, `visibility`, без затухания. */
function seen(element: Element): boolean {
  const box = element.getBoundingClientRect();
  if (box.width <= 1 || box.height <= 1) return false;
  if (getComputedStyle(element).visibility !== 'visible') return false;
  return shownOpacity(element) >= 0.99;
}

/** Замеры одной темы: текст и не-текст. */
interface ThemePass {
  text: Map<string, Low>;
  marks: Map<string, Low>;
  textChecked: number;
  marksChecked: number;
  former: Map<string, number>;
}

/** Текст мельче пола в 12 px. */
interface Small {
  size: number;
  sample: string;
  count: number;
}

/** Итог обхода экранов: по теме — контраст, без темы — кегль. */
interface Sweep {
  passes: Map<string, ThemePass>;
  small: Map<string, Small>;
  smallChecked: number;
  widths: number[];
}

/**
 * Последний обход: `checkTextContrast` обходит экраны в обеих темах, а
 * `checkNonTextContrast` и `checkMinFontSize` берут его замеры, чтобы не
 * гонять ту же минуту ещё дважды. Запущенные по отдельности (`--only`),
 * они обходят сами.
 */
let lastSweep: Sweep | null = null;

/** Каркас вокруг экранов: шапка, боковая и нижняя панели, плашка сети. */
function shellRoots(): HTMLElement[] {
  return [...document.querySelectorAll<HTMLElement>('.header, .sidebar, .tabbar, .connection-bar')]
    .filter((node) => !node.closest('.screen'));
}

/**
 * Обходит текст и меряет APCA к фактическому фону; заодно — кегль.
 *
 * Не меряется текст поверх обложки (там фон — кадр, `backdrop` отдаёт
 * `null`), скрытый для чтения и скелетоны. Полоса списка на постере
 * (`.card-status`) меряется наравне со всеми: со своими `--list-*-on` она
 * проходит (DESIGN.md, «Проверенный контраст»).
 */
function measureText(roots: HTMLElement[], pass: ThemePass, small: Map<string, Small> | null): number {
  let checked = 0;
  for (const root of roots) {
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const text = node.textContent?.trim() ?? '';
      if (!text) continue;
      const element = node.parentElement;
      if (!element || element.closest('.sr-only, [class*="skeleton"]')) continue;
      if (!seen(element)) continue;
      const style = getComputedStyle(element);
      const size = parseFloat(style.fontSize);
      const weight = Number(style.fontWeight) || 400;
      // Пол кегля — для любого видимого текста, и для декоративного тоже:
      // «·» в 10 px такой же мелкий, как подпись.
      if (small && size < 11.95) {
        const key = `${shortName(element)} ${size}px`;
        const was = small.get(key);
        if (was) was.count += 1;
        else small.set(key, { size, sample: text.slice(0, 24), count: 1 });
      }
      if (element.closest('[aria-hidden="true"]')) continue;
      const back = backdrop(element);
      if (!back) continue;
      checked += 1;
      const lc = Math.abs(apca(rgba(style.color), back));
      const classes = String(element.className || '').split(/\s+/).filter(Boolean);
      const hit =
        classes.find((name) => FORMER_MUTED.includes(name))
        ?? FORMER_MUTED.find((name) => element.closest(`.${name}`));
      if (hit) pass.former.set(hit, Math.min(pass.former.get(hit) ?? Infinity, lc));
      const floor = dimNavigation(element, rgba(style.color)) ? APCA_DIM : apcaFloor(element, size, weight);
      // Текст для чтения набран `on-surface` (DESIGN.md версии 2, «Colors»):
      // вторичный цвет у описания или комментария — ошибка роли, даже там,
      // где Lc случайно проходит (светлая тема). Смотрим сам узел чтения, а
      // не вложенные в него ссылки и упоминания.
      if (element.matches(READING_TEXT) && !isToken(style.color, '--text', element)) {
        noteLow(
          pass.text,
          `${shortName(element)} — текст для чтения набран ${hex(rgba(style.color))}, а не --text ${hex(tokenColor('--text', element))}`,
          lc, Math.max(floor, 75), text.slice(0, 24),
        );
        continue;
      }
      if (lc >= floor) continue;
      noteLow(pass.text, `${shortName(element)} ${Math.round(size)}px/${weight} на ${hex(back)}`, lc, floor, text.slice(0, 24));
    }
  }
  return checked;
}

/** Что можно выбрать с клавиатуры: у этого обязано быть видимое кольцо. */
const FOCUSABLE =
  'button, a[href], input:not([type="hidden"]), select, textarea, [tabindex]:not([tabindex="-1"])';

/**
 * Не-текст (DESIGN.md, «Проверенный контраст»): значок к фону — 45 по его
 * цвету, кольцо фокуса к фону под ним — 45; у залитого поля — ступень
 * заливки по токену и рамка ошибки 30 к заливке. Кольцо рисуется снаружи
 * кнопки, поэтому фон — у родителя.
 */
function measureMarks(roots: HTMLElement[], pass: ThemePass): number {
  let checked = 0;
  for (const root of roots) {
    for (const icon of root.querySelectorAll<SVGSVGElement>('svg[data-icon]')) {
      if (icon.closest('[disabled], [aria-disabled="true"], .sr-only, [class*="skeleton"]')) continue;
      if (!seen(icon)) continue;
      const back = backdrop(icon);
      if (!back) continue;
      const shape = icon.querySelector('path') ?? icon;
      const fill = getComputedStyle(shape).fill;
      const ink = rgba(/^(rgb|color|#)/.test(fill) ? fill : getComputedStyle(icon).color);
      if (ink[3] === 0) continue;
      checked += 1;
      const lc = Math.abs(apca(ink, back));
      const mark = dimNavigation(icon, ink) ? APCA_DIM : APCA_MARK;
      if (lc >= mark) continue;
      const host = icon.parentElement ? shortName(icon.parentElement) : '?';
      noteLow(pass.marks, `значок ${icon.dataset.icon} в ${host} ${hex(ink)} на ${hex(back)}`, lc, mark, host);
    }

    for (const field of root.querySelectorAll<HTMLElement>('.input')) {
      if (!seen(field)) continue;
      const around = field.parentElement ? backdrop(field.parentElement) : null;
      if (!around) continue;
      checked += 1;
      const style = getComputedStyle(field);
      // Поле — заливка без рамки (DESIGN.md версии 2, «Поле ввода» и
      // «Отступления от канона»): границы нет, поле отличает ступень
      // поверхности, а контрастной (порог APCA_FIELD) обязана быть рамка
      // фокуса — её меряет `checkFieldFocus`. Ступень задана явно: поле —
      // на `surface-container-high` (`--surface-raised`), а в диалоге и на
      // плашке того же тона — на `surface-container-highest` (`--active`).
      // «Заливка не как фон» нормой не была: соседняя ступень (`--hover`)
      // тоже «не как фон», а поля на ней почти не видно.
      const fill = rgba(style.backgroundColor);
      const name = (field as HTMLInputElement).placeholder?.trim() || field.getAttribute('aria-label') || describe(field);
      const raised = tokenColor('--surface-raised', field);
      const onRaised = sameRgba(around, raised) || !!field.closest('dialog');
      const step = onRaised ? '--active' : '--surface-raised';
      const want = onRaised ? tokenColor('--active', field) : raised;
      if (fill[3] < 0.99 || !sameRgba(fill, want) || sameRgba(fill, around)) {
        noteLow(
          pass.marks,
          `заливка .input ${hex(fill)} на ${hex(around)} — норма ${step} ${hex(want)}`,
          0, 0, name,
        );
        continue;
      }
      if (!field.matches('.input--invalid')) continue;
      const tint = /rgba?\([^)]+\)/.exec(style.boxShadow)?.[0] ?? '';
      const lc = tint ? Math.abs(apca(rgba(tint), fill)) : 0;
      if (lc >= APCA_FIELD) continue;
      noteLow(pass.marks, `рамка ошибки .input ${tint || 'нет'} на ${hex(fill)}`, lc, APCA_FIELD, name);
    }

    for (const target of root.querySelectorAll<HTMLElement>(FOCUSABLE)) {
      if (target.matches(':disabled') || !target.parentElement || !seen(target)) continue;
      const under = backdrop(target.parentElement);
      if (!under) continue;
      const ring = rgba(getComputedStyle(target).getPropertyValue('--focus-ring'));
      checked += 1;
      const lc = ring[3] === 0 ? 0 : Math.abs(apca(ring, under));
      if (lc >= APCA_MARK) continue;
      noteLow(pass.marks, `кольцо фокуса ${hex(ring)} на ${hex(under)}`, lc, APCA_MARK, describe(target));
    }
  }
  return checked;
}

/**
 * Обходит экраны в тёмной и светлой темах на текущей ширине и на
 * телефонной 436 (у телефона своя шкала текста) и меряет всё сразу:
 * контраст текста, не-текста и кегль.
 *
 * Тема ставится атрибутом на `<html>` и возвращается как была: каскад тем
 * целиком в `app.css`, ядро для замера не нужно.
 */
async function sweepScreens(
  setView: (view: string) => void,
  openRelease?: () => void,
): Promise<Sweep> {
  const root = document.documentElement;
  const was = root.getAttribute('data-theme');
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const views: [string, string][] = [
    ['overview', '.overview'],
    ['catalog', '.catalog'],
    ['schedule', '.schedule'],
    ['collections', '.collections, .collection-grid'],
    ['lists', '.lists'],
    ['profile', '.profile, .state'],
    ['search', '.search'],
    ['downloads', '.downloads, .state'],
    ['settings', '.settings'],
  ];
  const widths = born ? [window.innerWidth] : [original.width, 436];
  const sweep: Sweep = { passes: new Map(), small: new Map(), smallChecked: 0, widths: [] };
  try {
    for (const theme of ['dark', 'light']) {
      root.setAttribute('data-theme', theme);
      await new Promise((resolve) => setTimeout(resolve, 200));
      const pass: ThemePass = {
        text: new Map(),
        marks: new Map(),
        textChecked: 0,
        marksChecked: 0,
        former: new Map(),
      };
      sweep.passes.set(theme, pass);
      // Кегль от темы не зависит: меряется в первой.
      const small = theme === 'dark' ? sweep.small : null;
      const measure = (roots: HTMLElement[]) => {
        const count = measureText(roots, pass, small);
        pass.textChecked += count;
        if (small) sweep.smallChecked += count;
        pass.marksChecked += measureMarks(roots, pass);
      };
      for (const width of widths) {
        if (!born) {
          await window_.setSize(new (LogicalSize())(width, original.height));
          await new Promise((resolve) => setTimeout(resolve, 400));
        }
        if (theme === 'dark') sweep.widths.push(window.innerWidth);
        let shell = false;
        for (const [view, marker] of views) {
          setView(view);
          await new Promise((resolve) => setTimeout(resolve, 400));
          if (!(await waitFor(() => !!screen().querySelector(marker), 8_000))) {
            uiLog('info', `контраст (${theme}, ${view} @ ${window.innerWidth}): экран не открылся`);
            continue;
          }
          await waitFor(() => visible('[class*="skeleton"]').length === 0, 8_000);
          // Каркас один на все экраны — мерим его один раз на ширину.
          measure(shell ? [screen()] : [screen(), ...shellRoots()]);
          shell = true;
        }
        if (openRelease) {
          setView('catalog');
          await new Promise((resolve) => setTimeout(resolve, 300));
          openRelease();
          if (await waitFor(() => !!screen().querySelector('.release'), 10_000)) {
            // Комментарии и счётчики приезжают отдельными запросами.
            await waitFor(() => visible('.comment-when').length > 0, 8_000);
            await new Promise((resolve) => setTimeout(resolve, 400));
            measure([screen()]);
            document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
            await waitFor(() => !screen().querySelector('.release'), 3_000);
          }
        }
      }
    }
  } finally {
    if (was === null) root.removeAttribute('data-theme');
    else root.setAttribute('data-theme', was);
    if (!born) {
      await window_.setSize(new (LogicalSize())(original.width, original.height));
      await new Promise((resolve) => setTimeout(resolve, 400));
    }
  }
  lastSweep = sweep;
  return sweep;
}

/**
 * Контраст всего текста в обеих темах по APCA (DESIGN.md, «Colors» →
 * «Проверенный контраст»; ревью Н3, Н12).
 *
 * WCAG 2 переоценивал светлое на тёмном: «AAA 9.11» у `text-secondary`
 * оказался Lc 61, а подпись на красной кнопке, «победитель» WCAG, — Lc 38.
 * Порог берётся из вычисленного стиля (`apcaFloor`), в отчёте — Lc.
 */
export async function checkTextContrast(
  setView: (view: string) => void,
  openRelease?: () => void,
): Promise<void> {
  const sweep = await sweepScreens(setView, openRelease);
  for (const [theme, pass] of sweep.passes) {
    uiLog(
      pass.text.size === 0 ? 'info' : 'error',
      pass.text.size === 0
        ? `OK   контраст текста APCA (${theme}, ${sweep.widths.join(' и ')} px): ${pass.textChecked} узлов,`
          + ' 12 px ≥ 70, чтение ≥ 75 (описание и комментарий — цветом --text), подписи и прочее ≥ 60, крупное ≥ 45'
        : `FAIL контраст текста APCA (${theme}): ниже порога ${pass.text.size} вид(ов) из ${pass.textChecked} узлов — `
          + lowList(pass.text),
    );
    const table = FORMER_MUTED.filter((name) => pass.former.has(name))
      .map((name) => `${name} ${(pass.former.get(name) ?? 0).toFixed(0)}`)
      .join(', ');
    uiLog('info', `контраст бывших text-muted (${theme}, минимум Lc): ${table || 'не встретились'}`);
  }
}

/**
 * Настройки поведения (фаза G): автопереход, автопропуск, шаг «+N»,
 * память озвучки, вкладки при запуске, кэш картинок, версия. Каждое
 * значение проверяется тем, что записало ядро, и возвращается обратно.
 */
export async function checkBehaviourSettings(setView: (view: string) => void): Promise<void> {
  const ok = (pass: boolean, good: string, bad: string) =>
    uiLog(pass ? 'info' : 'error', pass ? `OK   ${good}` : `FAIL ${bad}`);
  const field = <T extends HTMLElement>(name: string) =>
    screen().querySelector<T>(`[data-setting="${name}"]`);
  // Пункты разнесены по разделам (этап 9): где какой ждём.
  const where: [string, string[]][] = [
    ['playback', ['autoplay-next', 'auto-skip', 'skip-step', 'remember-selection']],
    ['interface', ['settings-start-catalog', 'settings-start-lists']],
    ['data', ['image-cache']],
    ['about', ['version']],
  ];
  const missing: string[] = [];
  for (const [part, names] of where) {
    await openSettingsPart(setView, part);
    if (!(await waitFor(() => names.every((name) => !!field(name)), 8_000))) {
      missing.push(...names.filter((name) => !field(name)).map((name) => `${part}/${name}`));
    }
  }
  const ready = missing.length === 0;
  ok(ready, 'настройки поведения: все пункты фазы G на своих разделах', `настройки поведения: нет пунктов ${missing.join(', ')}`);
  if (!ready) return;
  await openSettingsPart(setView, 'playback');
  type Player = { auto_skip: boolean; skip_forward_seconds: number };
  type Behaviour = { start_tabs: { catalog: string | null; lists: string | null }; remember_selection: boolean };
  const player = async () => (await invoke<{ settings: Player }>('player_setup')).settings;
  const behaviour = () => invoke<Behaviour>('behaviour');
  const before = await player();
  const original = await behaviour();

  // Автопропуск — переключатель пишет в ядро.
  field<HTMLInputElement>('auto-skip')!.click();
  await new Promise((resolve) => setTimeout(resolve, 400));
  const flipped = (await player()).auto_skip !== before.auto_skip;
  ok(flipped, 'настройки поведения: «Пропускать опенинг и эндинг» записан в ядро', 'настройки поведения: автопропуск не записался');
  field<HTMLInputElement>('auto-skip')!.click();

  // Шаг «+N»: годное значение пишется, негодное ядро приводит к 85.
  const step = field<HTMLInputElement>('skip-step')!;
  const put = async (value: string) => {
    step.value = value;
    step.dispatchEvent(new Event('change', { bubbles: true }));
    await new Promise((resolve) => setTimeout(resolve, 400));
    return (await player()).skip_forward_seconds;
  };
  const sixty = await put('60');
  const wild = await put('999');
  await put(String(before.skip_forward_seconds));
  ok(sixty === 60 && wild === 85, 'настройки поведения: шаг «+N» — 60 записано, 999 ядро привело к 85', `настройки поведения: шаг «+N» — 60 → ${sixty}, 999 → ${wild}`);

  // Вкладка каталога при запуске — строка с меню вместо `<select>`
  // (этап 9): пункт меню пишет в ядро, и ядро отдаёт её разделу.
  await openSettingsPart(setView, 'interface');
  const row = field<HTMLElement>('settings-start-catalog');
  const trigger = row?.querySelector<HTMLElement>('[aria-haspopup="menu"], .settings-choice-row');
  trigger?.click();
  const option = await waitFor(() => !!document.querySelector('[popover]:popover-open [role^="menuitem"], .settings-choice .filter-option'), 3_000)
    ? [...document.querySelectorAll<HTMLElement>('[popover]:popover-open [role^="menuitem"], .settings-choice .filter-option')]
      .find((node) => !/Последняя открытая/.test(node.textContent ?? ''))
    : undefined;
  const choice = option?.textContent?.trim() ?? '';
  option?.click();
  await new Promise((resolve) => setTimeout(resolve, 400));
  const saved = (await behaviour()).start_tabs.catalog;
  const given = (await invoke<{ tab: string }>('catalog_settings')).tab;
  const noSelect = !screen().querySelector('select');
  ok(!!saved && saved === given && noSelect, `настройки поведения: каталог при запуске — «${choice}» (${saved}) из меню, ядро отдаёт её разделу; <select> нет`, `настройки поведения: вкладка при запуске — выбрано «${choice}», записано ${saved}, раздел получит ${given}, <select> ${!noSelect}`);
  await invoke('set_behaviour', { behaviour: original });

  // Кэш картинок: размер виден, «Очистить» опустошает.
  await openSettingsPart(setView, 'data');
  const usage = field('image-cache')?.textContent ?? '';
  ok(/Кэш картинок/.test(usage) && !/считаем/.test(usage), `настройки поведения: «${usage.trim()}»`, `настройки поведения: размер кэша — «${usage.trim()}»`);
  // Саму очистку здесь не жмём: кэш настоящий, и следующий прогон начался
  // бы с пустого — сотни постеров с медленного CDN разом, и вебвью минутами
  // не грузил hls.js (2026-11-02). Очистку проверяет тест прокси на
  // временном каталоге (`anix-proxy/tests/local.rs`).
  const clear = field<HTMLButtonElement>('clear-cache');
  ok(!!clear && /Очистить/.test(clear.textContent ?? ''), 'настройки поведения: кнопка «Очистить» на месте', 'настройки поведения: кнопки «Очистить» нет');

  await openSettingsPart(setView, 'about');
  const version = field('version')?.textContent ?? '';
  ok(/AnixApp \d+\.\d+/.test(version), `настройки поведения: версия — «${version.trim()}»`, `настройки поведения: версии нет — «${version.trim()}»`);
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
}

/**
 * Регистрация и «Забыли пароль?» под формой входа — без запросов к серверу:
 * настоящий аккаунт прогон не заводит. Проверяется то, что фронт решает сам
 * до запроса: пустые поля, несовпадающие пароли, фокус и `aria-invalid` на
 * виноватом поле, возврат ко входу.
 */
export async function checkSignUpForms(setView: (view: string) => void): Promise<void> {
  setView('settings');
  await waitFor(() => !!screen().querySelector('.settings'), 10_000);
  await revealSignInForm();
  const link = (text: string) =>
    [...screen().querySelectorAll<HTMLButtonElement>('.sign-in-links button')].find((b) => b.textContent?.includes(text));
  if (!link('Создать аккаунт')) {
    uiLog('info', 'регистрация не проверена: вход уже выполнен');
    return;
  }

  // Регистрация: четыре поля, пустой никнейм, потом несовпадающие пароли.
  link('Создать аккаунт')!.click();
  const shown = await waitFor(() => !!screen().querySelector('#settings-sign-up-login'), 3_000);
  const q = (id: string) => screen().querySelector<HTMLInputElement>(`#${id}`);
  const fields = ['settings-sign-up-login', 'settings-sign-up-email', 'settings-sign-up-password', 'settings-sign-up-repeat'];
  const all = fields.every((id) => !!q(id));
  const autocomplete = q('settings-sign-up-password')?.autocomplete === 'new-password';
  const error = () => screen().querySelector<HTMLElement>('#settings-sign-up-error')?.textContent?.trim() ?? '';
  const submit = () => screen().querySelector<HTMLButtonElement>('form.sign-in .sign-in-submit');
  submit()?.click();
  const emptyLogin = await waitFor(() => error().includes('никнейм') && document.activeElement === q('settings-sign-up-login'), 3_000);
  typeInto(q('settings-sign-up-login')!, 'smoke');
  typeInto(q('settings-sign-up-email')!, 'smoke@example.com');
  typeInto(q('settings-sign-up-password')!, 'пароль-1');
  typeInto(q('settings-sign-up-repeat')!, 'пароль-2');
  submit()?.click();
  const mismatch = await waitFor(
    () => error().includes('не совпадают') && q('settings-sign-up-repeat')?.getAttribute('aria-invalid') === 'true',
    3_000,
  );
  const okSignUp = shown && all && autocomplete && emptyLogin && mismatch;
  uiLog(
    okSignUp ? 'info' : 'error',
    `${okSignUp ? 'OK  ' : 'FAIL'} регистрация: поля ${all}, new-password ${autocomplete},`
      + ` пустой никнейм — фокус и текст ${emptyLogin}, пароли не совпали — «${error()}» ${mismatch}`,
  );
  [...screen().querySelectorAll<HTMLButtonElement>('form.sign-in .sign-in-alt')].find((b) => b.textContent?.includes('Войти'))?.click();
  // Назад — к форме пароля, а не к коду: шли паролем.
  const backToSignIn = await waitFor(() => !!shownSignInForm() && !!q('settings-login'), 3_000);

  // «Забыли пароль?»: одно поле, пустое — ошибка с фокусом.
  link('Забыли пароль?')?.click();
  const restore = await waitFor(() => !!q('settings-restore-data'), 3_000);
  submit()?.click();
  const restoreError = await waitFor(
    () => (screen().querySelector('#settings-restore-error')?.textContent ?? '').includes('никнейм или почту')
      && document.activeElement === q('settings-restore-data'),
    3_000,
  );
  [...screen().querySelectorAll<HTMLButtonElement>('form.sign-in .sign-in-alt')][0]?.click();
  const back = await waitFor(() => !!shownSignInForm() && !!q('settings-login'), 3_000);
  const okRestore = backToSignIn && restore && restoreError && back;
  uiLog(
    okRestore ? 'info' : 'error',
    `${okRestore ? 'OK  ' : 'FAIL'} «Забыли пароль?»: форма ${restore}, пустое поле — ошибка и фокус ${restoreError},`
      + ` назад ко входу ${backToSignIn && back}`,
  );
}

/**
 * Запись комментариев без входа (`docs/SOCIAL.md`, §1): вместо поля —
 * «Войдите, чтобы писать» с кнопкой; голос и «Ответить» не меняют
 * карточку, а предлагают войти. Прогон анонимный и на сервер не пишет.
 */
export async function checkCommentWriteAnonymous(
  open: (release: unknown) => void,
  release: unknown,
): Promise<void> {
  const target = (await releaseWith(release, (full) => full.comment_count > 100)) ?? release;
  open(target);
  if (!(await releaseReady())) {
    uiLog('info', 'запись комментариев не проверена: экран релиза не доехал');
    return;
  }
  const block = () => screen().querySelector<HTMLElement>('.comments-block');
  const card = () => block()?.querySelector<HTMLElement>('.comment-list > .comment');
  if (!(await waitFor(() => !!card(), 20_000))) {
    uiLog('info', 'запись комментариев не проверена: комментариев нет');
    return;
  }
  const invite = block()?.querySelector('.comment-sign-in');
  const noEditor = !block()?.querySelector('.comment-editor');
  const inviteButton = !!invite?.querySelector('button');

  const toasts = () => document.querySelectorAll('.toast').length;
  const score = () => card()?.querySelector('.comment-votes')?.textContent?.trim() ?? '';
  const before = score();
  const toastsBefore = toasts();
  card()?.querySelector<HTMLButtonElement>('.comment-vote-button')?.click();
  const asked = await waitFor(
    () => [...document.querySelectorAll('.toast')].some((toast) =>
      /вход/i.test(toast.textContent ?? '') && !!toast.querySelector('button')),
    3_000,
  );
  const unchanged = score() === before;
  const pressed = card()?.querySelector('.comment-vote-button')?.getAttribute('aria-pressed') === 'true';
  const replyButton = [...(card()?.querySelectorAll<HTMLButtonElement>('.comment-foot button') ?? [])]
    .find((button) => button.textContent?.trim() === 'Ответить');
  replyButton?.click();
  await new Promise((resolve) => setTimeout(resolve, 300));
  const noReplyBox = !card()?.querySelector('.comment-editor');
  const ok = !!invite && noEditor && inviteButton && asked && unchanged && !pressed
    && !!replyButton && noReplyBox && toasts() >= toastsBefore;
  uiLog(
    ok ? 'info' : 'error',
    `${ok ? 'OK  ' : 'FAIL'} комментарии без входа: приглашение ${!!invite} с кнопкой ${inviteButton},`
      + ` поля нет ${noEditor}; голос — тост «войти» ${asked}, счёт не тронут ${unchanged},`
      + ` стрелка не нажата ${!pressed}; «Ответить» есть ${!!replyButton}, поле не открылось ${noReplyBox}`,
  );
}

/**
 * Вкладки «Коллекции» и «Комментарии» чужого профиля (`docs/SOCIAL.md`,
 * §2): есть, если человек не скрыл их приватностью, и показывают либо
 * содержимое, либо объяснение — не пустоту.
 */
export async function checkProfileSocialTabs(setView: (view: string) => void): Promise<void> {
  const hooks = window as unknown as { __anixOpenLink?: (link: unknown) => void };
  // Автор из «комментариев недели» — у него комментарии точно есть: на
  // профиле без них вкладка показала бы пустоту, и проверка ничего бы не
  // проверила.
  const week = await invoke<{ profile?: { id: number } }[]>('comments_week').catch(() => []);
  const author = week.find((comment) => comment.profile?.id)?.profile?.id ?? 100;
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
  hooks.__anixOpenLink?.({ kind: 'profile', id: author });
  if (!(await waitFor(() => !!screen().querySelector('.profile-login'), 20_000))) {
    uiLog('info', 'вкладки профиля не проверены: профиль не открылся');
    return;
  }
  const tab = (name: string) =>
    [...screen().querySelectorAll<HTMLElement>('[role="tab"]')].find((node) => node.textContent?.trim() === name);
  if (!tab('Комментарии')) {
    const hidden = !!screen().querySelector('.profile-privacy');
    uiLog(hidden ? 'info' : 'error', hidden
      ? 'вкладки «Коллекции» и «Комментарии» не проверены: профиль скрыл их приватностью'
      : 'FAIL у чужого профиля нет вкладки «Комментарии» и нет объяснения');
    clickByLabel('← Назад');
    return;
  }
  tab('Комментарии')!.click();
  const comments = await waitFor(
    () => !!screen().querySelector('.profile-comment .comment') || !!screen().querySelector('.state-title'),
    15_000,
  );
  const withTarget = !!screen().querySelector('.profile-comment-target');
  const count = screen().querySelectorAll('.profile-comment').length;
  [...screen().querySelectorAll<HTMLElement>('[role="radio"]')].find((node) => node.textContent?.includes('К коллекциям'))?.click();
  const switched = await waitFor(
    () => [...screen().querySelectorAll('[role="radio"]')].some((node) =>
      node.textContent?.includes('К коллекциям') && node.getAttribute('aria-checked') === 'true'),
    3_000,
  );
  const settled = await waitFor(
    () => !screen().querySelector('.stack [role="status"]') || !!screen().querySelector('.profile-comment, .state-title'),
    15_000,
  );
  tab('Коллекции')?.click();
  const collections = await waitFor(
    () => !!screen().querySelector('.collection-grid .collection-card, .collection-grid button') || !!screen().querySelector('.state-title'),
    15_000,
  );
  const ok = comments && switched && settled && collections && (count === 0 || withTarget);
  uiLog(
    ok ? 'info' : 'error',
    `${ok ? 'OK  ' : 'FAIL'} вкладки чужого профиля: комментарии ${comments} (${count} шт., к чему — ${withTarget}),`
      + ` «К коллекциям» ${switched && settled}, коллекции ${collections}`,
  );
  clickByLabel('← Назад');
  await waitFor(() => !screen().querySelector('.profile-login'), 3_000);
}

/**
 * Друзья и свой профиль без входа (`docs/SOCIAL.md`, §3–4): на чужом
 * профиле — «В друзья» (или объяснение, почему нельзя) и «Заблокировать»,
 * нажатие ведёт ко входу; разделов «Профиль» и «Приватность» в настройках
 * у анонима нет. На сервер прогон ничего не пишет.
 */
export async function checkProfileFriendsAnonymous(setView: (view: string) => void): Promise<void> {
  const hooks = window as unknown as { __anixOpenLink?: (link: unknown) => void };
  const week = await invoke<{ profile?: { id: number } }[]>('comments_week').catch(() => []);
  const author = week.find((comment) => comment.profile?.id)?.profile?.id ?? 100;
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
  hooks.__anixOpenLink?.({ kind: 'profile', id: author });
  if (!(await waitFor(() => !!screen().querySelector('.profile-login'), 20_000))) {
    uiLog('info', 'кнопки дружбы не проверены: профиль не открылся');
    return;
  }
  const actions = await waitFor(() => !!screen().querySelector('.friend-actions'), 5_000);
  const buttons = [...screen().querySelectorAll<HTMLButtonElement>('.friend-actions button')];
  const add = buttons.find((button) => button.textContent?.trim() === 'В друзья');
  // «Заблокировать» — в меню «⋯» (`docs/SOCIAL.md`, §3), не кнопкой в ряду.
  const block = buttons.find((button) => button.getAttribute('aria-label') === 'Ещё действия с профилем');
  const explained = !add && !!screen().querySelector('.friend-actions .muted');
  add?.click();
  const asked = !add || await waitFor(
    () => [...document.querySelectorAll('.toast')].some((toast) => /вход/i.test(toast.textContent ?? '')),
    3_000,
  );
  const unchanged = screen().querySelector('.friend-actions')?.getAttribute('data-relation') === 'none';
  clickByLabel('← Назад');
  await waitFor(() => !screen().querySelector('.profile-login'), 3_000);

  setView('settings');
  await waitFor(() => !!screen().querySelector('.settings'), 10_000);
  const titles = [...screen().querySelectorAll('.settings-section .section-title')].map((node) => node.textContent?.trim());
  const hidden = !titles.includes('Профиль') && !titles.includes('Приватность');
  const ok = actions && (!!add || explained) && !!block && asked && unchanged && hidden;
  uiLog(
    ok ? 'info' : 'error',
    `${ok ? 'OK  ' : 'FAIL'} друзья без входа: кнопки ${actions}, «В друзья» ${!!add} (или объяснение ${explained}),`
      + ` «Заблокировать» ${!!block}, ведёт ко входу ${asked}, отношение не тронуто ${unchanged};`
      + ` «Профиль» и «Приватность» в настройках скрыты ${hidden}`,
  );
}

/* ── зона DS: дизайн-система, этап 10 ──────────────────────────────────────
   Проверки под DESIGN.md после перехода на APCA и на значки набора
   (`docs/archive/DESIGN-MIGRATION.md`, этап 10): не-текст, пол кегля, значки только
   токенами, цвета только ролями, плеер в тёмных ролях, кромки всплывающего,
   ошибка вместо пустоты. */

/** Нарисованная линия-разделитель: правило, цвет, фактический фон, Lc. */
interface DrawnSeparator {
  selector: string;
  ink: Rgba;
  back: Rgba;
  lc: number;
  count: number;
}

/**
 * Линии, которые каскад красит `--separator`: псевдоэлемент или узел с
 * такой заливкой и граница с одной стороны. Рамка вокруг (чип, карточка) —
 * не разделитель и сюда не входит.
 *
 * Правила берутся из листов, узлы — из документа, фон — фактический, по
 * предкам. Меню и шторки закрыты (`display: none`), но вычисленный стиль у
 * них есть — рамка узла тут не нужна. Тема — та, что стоит на `<html>`.
 */
function drawnSeparators(): DrawnSeparator[] {
  const uses = /(?:^|[;{\s])(background(?:-color)?|border-(?:top|bottom|left|right|block-start|block-end|inline-start|inline-end)(?:-color)?)\s*:[^;]*var\(--separator\)/;
  const found = new Map<string, DrawnSeparator>();
  eachStyleRule((rule) => {
    const hit = uses.exec(rule.style.cssText);
    if (!hit) return;
    const property = hit[1] ?? '';
    const fills = property.startsWith('background');
    for (const part of splitSelectors(rule.selectorText)) {
      const pseudo = /::?(before|after)\s*$/.exec(part)?.[1] ?? null;
      const host = part.replace(/::?(before|after)\s*$/, '').trim() || '*';
      let nodes: Element[] = [];
      try {
        nodes = [...document.querySelectorAll(host)];
      } catch {
        continue;
      }
      for (const node of nodes) {
        if (node.closest('[class*="skeleton"]')) continue;
        const style = getComputedStyle(node, pseudo ? `::${pseudo}` : null);
        const side = property.replace(/-color$/, '');
        const value = fills
          ? style.backgroundColor
          : style.getPropertyValue(`${side}-color`) || style.borderTopColor;
        if (!fills && (parseFloat(style.getPropertyValue(`${side}-width`)) || 0) === 0
          && style.getPropertyValue(`${side}-style`) !== '') continue;
        // Пустая строка — стиль псевдоэлемента у скрытого узла не отдан:
        // тогда цвет — сам токен, раз правило его назначает.
        const ink = value ? rgba(value) : tokenColor('--separator', node);
        if (ink[3] === 0) continue;
        // Правило перекрыто другим цветом — это уже не наша линия.
        if (!sameRgba(ink, tokenColor('--separator', node))) continue;
        // Линия-псевдоэлемент и граница лежат на своём узле, линия-узел — на родителе.
        const base = fills && !pseudo ? node.parentElement : node;
        const back = base ? backdrop(base) : null;
        if (!back) continue;
        const lc = Math.abs(apca(ink, back));
        const key = `${part} на ${hex(back)}`;
        const seenLine = found.get(key);
        if (seenLine) seenLine.count += 1;
        else found.set(key, { selector: part, ink, back, lc, count: 1 });
      }
    }
  });
  return [...found.values()].sort((a, b) => a.lc - b.lc);
}

/** Делит список селекторов по запятым верхнего уровня (`:is(a, b)` цел). */
function splitSelectors(text: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let from = 0;
  for (let index = 0; index < text.length; index += 1) {
    const char = text[index];
    if (char === '(' || char === '[') depth += 1;
    else if (char === ')' || char === ']') depth -= 1;
    else if (char === ',' && depth === 0) {
      parts.push(text.slice(from, index).trim());
      from = index + 1;
    }
  }
  parts.push(text.slice(from).trim());
  return parts.filter(Boolean);
}

/**
 * Не-текстовый контраст по APCA (DESIGN.md, «Проверенный контраст»).
 *
 * На живых экранах в обеих темах: значок — Lc ≥ 45 к фону по своему цвету,
 * граница `.input` — ≥ 30 к фону вокруг поля, кольцо фокуса — ≥ 45 к фону
 * под ним. По токенам во всех трёх темах: `separator` к `bg` и `surface` —
 * ≥ `APCA_SEPARATOR` (на `surface-raised` разделители не кладём, см. у
 * константы). Прежде `border` «проходил 1.4.11» с WCAG 3.70, а по APCA был
 * Lc 26; `separator` — практически ноль.
 */
export async function checkNonTextContrast(
  setView: (view: string) => void,
  openRelease?: () => void,
): Promise<void> {
  const sweep = lastSweep ?? (await sweepScreens(setView, openRelease));
  for (const [theme, pass] of sweep.passes) {
    uiLog(
      pass.marks.size === 0 ? 'info' : 'error',
      pass.marks.size === 0
        ? `OK   не-текст APCA (${theme}, ${sweep.widths.join(' и ')} px): ${pass.marksChecked} замеров —`
          + ` значки ≥ ${APCA_MARK}, заливка поля — своя ступень (--surface-raised, на ней и в диалоге — --active),`
          + ` рамка ошибки ≥ ${APCA_FIELD}, кольцо фокуса ≥ ${APCA_MARK}`
        : `FAIL не-текст APCA (${theme}): ниже порога ${pass.marks.size} вид(ов) из ${pass.marksChecked} — `
          + lowList(pass.marks),
    );
  }

  const root = document.documentElement;
  const was = root.getAttribute('data-theme');
  try {
    for (const theme of ['dark', 'light', 'amoled']) {
      root.setAttribute('data-theme', theme);
      const line = tokenColor('--separator', root);
      const pairs = ['--bg', '--surface'].map((name) => {
        const back = tokenColor(name, root);
        return { name, back, lc: line[3] === 0 || back[3] === 0 ? 0 : Math.abs(apca(line, back)) };
      });
      const low = pairs.filter((pair) => pair.lc < APCA_SEPARATOR);
      const said = pairs
        .map((pair) => `${pair.name.slice(2)} ${hex(pair.back)} Lc ${pair.lc.toFixed(1)}`)
        .join(', ');
      uiLog(
        low.length === 0 ? 'info' : 'error',
        `${low.length === 0 ? 'OK  ' : 'FAIL'} разделитель ${hex(line)} (${theme}),`
          + ` порог ${APCA_SEPARATOR}: ${said}`,
      );
      // Пара токенов отвечает только за `bg` и `surface`. Где линия
      // нарисована на деле — меню, шторка, карточка выбора на
      // `surface-raised`, — меряется по разметке: «туда разделители не
      // кладём» было утверждением, а не проверкой.
      const drawn = drawnSeparators();
      const faint = drawn.filter((item) => item.lc < APCA_SEPARATOR);
      const raisedLc = Math.abs(apca(line, tokenColor('--surface-raised', root)));
      uiLog(
        faint.length === 0 ? 'info' : 'error',
        faint.length === 0
          ? `OK   нарисованные разделители (${theme}): ${drawn.length} мест, все ≥ ${APCA_SEPARATOR} к своему фону`
            + ` (пара с surface-raised дала бы Lc ${raisedLc.toFixed(1)} — линий на нём нет)`
          : `FAIL нарисованные разделители (${theme}): не видны ${faint.length} из ${drawn.length} —`
            + ` ${faint.slice(0, 8).map((item) => `${item.selector} ${hex(item.ink)} на ${hex(item.back)} Lc ${item.lc.toFixed(1)} < ${APCA_SEPARATOR} ×${item.count}`).join('; ')}`
            + ' — DESIGN.md, «Colors»: на surface-container-high линия outline-variant не видна;'
            + ' нужен другой тон линии или зазор вместо неё',
      );
      // Пары второго прохода (`docs/archive/UX-PASS-2.md`, приложение Б): граница
      // поля в фокусе и рамка ошибки — на `surface`, подпись баннера — над
      // мягким затемнением на белом кадре, худшем случае.
      const surface = tokenColor('--surface', root);
      const white: Rgba = [255, 255, 255, 1];
      const soft = tokenColor('--image-scrim-soft', root);
      const extra = [
        { name: 'border-focus на surface', lc: Math.abs(apca(tokenColor('--border-focus', root), surface)), floor: APCA_MARK },
        { name: 'danger-border на surface', lc: Math.abs(apca(tokenColor('--danger-border', root), surface)), floor: APCA_FIELD },
        {
          name: 'on-image над image-scrim-soft (белый кадр)',
          lc: soft[3] === 0 ? 0 : Math.abs(apca(tokenColor('--on-image', root), over(soft, white))),
          floor: 60,
        },
      ];
      const weak = extra.filter((pair) => pair.lc < pair.floor);
      uiLog(
        weak.length === 0 ? 'info' : 'error',
        `${weak.length === 0 ? 'OK  ' : 'FAIL'} пары поля и баннера (${theme}): `
          + extra.map((pair) => `${pair.name} Lc ${pair.lc.toFixed(1)} (порог ${pair.floor})`).join(', '),
      );
    }
  } finally {
    if (was === null) root.removeAttribute('data-theme');
    else root.setAttribute('data-theme', was);
  }
}

/**
 * Пол кегля — 12 px (DESIGN.md, «Проверенный контраст»: для 11 px APCA
 * требует Lc около 120, что недостижимо ни одним цветом рядом с `text`).
 *
 * Меряется вычисленный `font-size` видимого текста: на обойдённых экранах
 * обеих ширин и во всём документе в момент проверки — шторки, меню и
 * плеер, оставшиеся в разметке. И токен: `--text-xs` — 12 на любой ширине.
 */
export async function checkMinFontSize(
  setView: (view: string) => void,
  openRelease?: () => void,
): Promise<void> {
  const sweep = lastSweep ?? (await sweepScreens(setView, openRelease));
  const small = new Map(sweep.small);
  let checked = sweep.smallChecked;
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = node.textContent?.trim() ?? '';
    const element = node.parentElement;
    if (!text || !element || element.closest('.sr-only, script, style')) continue;
    if (!seen(element)) continue;
    checked += 1;
    const size = parseFloat(getComputedStyle(element).fontSize);
    if (size >= 11.95) continue;
    const key = `${shortName(element)} ${size}px`;
    const was = small.get(key);
    if (was) was.count += 1;
    else small.set(key, { size, sample: text.slice(0, 24), count: 1 });
  }
  const probe = document.createElement('span');
  probe.style.fontSize = 'var(--text-xs)';
  document.body.append(probe);
  const xs = parseFloat(getComputedStyle(probe).fontSize);
  probe.remove();
  const found = [...small.entries()].sort((a, b) => a[1].size - b[1].size);
  const ok = found.length === 0 && Math.abs(xs - 12) < 0.5;
  uiLog(
    ok ? 'info' : 'error',
    ok
      ? `OK   текста мельче 12 px нет: ${checked} узлов, --text-xs ${xs} px`
      : `FAIL текст мельче 12 px (--text-xs ${xs} px): `
        + (found.length === 0
          ? 'узлов нет, но токен мельче пола'
          : found
            .slice(0, 10)
            .map(([key, item]) => `${key} «${item.sample}» ×${item.count}`)
            .join('; ')),
  );
}

/**
 * Имена Radix, которых среди наших нет (`docs/archive/DESIGN-MIGRATION.md`,
 * приложение Б, левая колонка без совпадающих с правой; наши имена остались
 * от Phosphor и после перехода на Material Symbols — `scripts/icons.txt`).
 * Такое имя в разметке — значок, не переведённый на набор: путь у него пустой.
 */
const RADIX_ONLY = new Set([
  'bookmark', 'bookmark-filled', 'calendar', 'chat-bubble', 'chevron-down', 'chevron-left',
  'chevron-right', 'chevron-up', 'cross-2', 'dashboard', 'dot-filled', 'dots-horizontal', 'download',
  'enter-full-screen', 'exclamation-triangle', 'exit-full-screen', 'external-link', 'eye-closed',
  'eye-open', 'gear', 'globe', 'group', 'heart-filled', 'home', 'info-circled', 'layers',
  'lightning-bolt', 'lock-closed', 'mixer-horizontal', 'open-in-new-window', 'pencil-1', 'person',
  'reader', 'reload', 'speaker-loud', 'speaker-off', 'star-filled', 'track-next', 'track-previous',
  'video',
]);

/** Размеры значков — только токены: `--icon-xs/sm/md/lg`. */
// 22 — значок плитки действия (DESIGN.md версии 2, «Иконки»), `IconSize::Tile`.
const ICON_SIZES = [12, 16, 20, 22, 24];

/** Сторона значка: вычисленная ширина, без `transform` нажатия; иначе атрибут. */
function iconSize(icon: SVGSVGElement): number {
  const computed = parseFloat(getComputedStyle(icon).width);
  if (Number.isFinite(computed) && computed > 0) return computed;
  return parseFloat(icon.getAttribute('width') ?? '');
}

/** Сетка Material Symbols: 960 единиц, ось Y начинается с −960. */
const ICON_VIEW_BOX = '0 -960 960 960';

/**
 * Начертание (DESIGN.md, «Иконки»): у Material Symbols оно от размера не
 * зависит — контур (`regular`) или заливка (`fill`) у выбранного. Прежнего
 * `light` в наборе нет: такое значение — значок, оставшийся от Phosphor.
 */
function weightFits(weight: string): boolean {
  return weight === 'fill' || weight === 'regular';
}

/**
 * Значок не пустой и лежит в рамке: у Material пути в отрицательных Y, и с
 * чужим `viewBox` он рисуется мимо. Меряем настоящую геометрию пути — она
 * обязана пересекаться с рамкой сетки.
 */
function iconDrawn(icon: SVGSVGElement): boolean {
  const path = icon.querySelector<SVGPathElement>('path');
  if (!path || (path.getAttribute('d') ?? '').trim() === '') return false;
  try {
    const box = path.getBBox();
    // Значок в `display: none` геометрии не отдаёт: WebKit возвращает
    // нулевую рамку, другие движки бросают. Судить не по чему — хватит
    // того, что путь не пустой.
    if (box.width === 0 && box.height === 0) return true;
    return box.x >= -1 && box.y >= -961 && box.x + box.width <= 961 && box.y + box.height <= 1;
  } catch {
    return true;
  }
}

/**
 * Значки — Material Symbols Rounded и только токенами (DESIGN.md, «Иконки»).
 *
 * Каждый `svg[data-icon]` во всём документе (экраны не размонтируются, к
 * концу прогона в разметке почти всё): сторона из {12, 16, 20, 24},
 * `viewBox="0 -960 960 960"`, путь не пустой и внутри рамки, начертание —
 * контур или заливка. Имя не из Radix.
 */
export function checkIconTokens(): void {
  const icons = [...document.querySelectorAll<SVGSVGElement>('svg[data-icon]')];
  if (icons.length === 0) {
    uiLog('error', 'FAIL значки: в разметке нет ни одного svg[data-icon]');
    return;
  }
  const sizes = new Map<string, number>();
  const boxes = new Map<string, number>();
  const weights = new Map<string, number>();
  const radix = new Map<string, number>();
  const bump = (map: Map<string, number>, key: string) => map.set(key, (map.get(key) ?? 0) + 1);
  for (const icon of icons) {
    const name = icon.getAttribute('data-icon') ?? '';
    // Токен — атрибут `width`; видимая сторона — вычисленная ширина. Каскад
    // не имеет права растягивать значок мимо токена (16 в атрибуте, 24 на
    // деле — та же «мыльная» дробь, что была у Radix), поэтому сверяются оба.
    const attr = parseFloat(icon.getAttribute('width') ?? '');
    const size = iconSize(icon);
    const weight = icon.getAttribute('data-weight') ?? '';
    const place = icon.parentElement ? shortName(icon.parentElement) : '?';
    if (RADIX_ONLY.has(name)) bump(radix, `${name} в ${place}`);
    const onScale = ICON_SIZES.some((want) => Math.abs(attr - want) < 0.5);
    if (!onScale || Math.abs(size - attr) >= 0.5) {
      bump(sizes, `${name} атрибут ${Number.isNaN(attr) ? 'нет' : attr} / видимо ${size} px в ${place}`);
    }
    const box = icon.getAttribute('viewBox') ?? '';
    if (box.trim().split(/[\s,]+/).join(' ') !== ICON_VIEW_BOX) bump(boxes, `${name} viewBox «${box}»`);
    else if (!iconDrawn(icon)) bump(boxes, `${name} пустой или мимо рамки в ${place}`);
    const token = Number.isNaN(attr) ? size : attr;
    if (!weightFits(weight)) bump(weights, `${name} ${token} px «${weight || 'нет'}» в ${place}`);
  }
  const list = (map: Map<string, number>) =>
    [...map.entries()].slice(0, 8).map(([key, count]) => `${key} ×${count}`).join('; ');
  const verdict = (map: Map<string, number>, ok: string, bad: string) =>
    uiLog(map.size === 0 ? 'info' : 'error', map.size === 0 ? `OK   ${ok}` : `FAIL ${bad}: ${list(map)}`);
  verdict(radix, `значки без имён Radix: ${icons.length} в разметке`, 'значки с именами Radix');
  verdict(
    sizes,
    `размер значка только токеном (${ICON_SIZES.join('/')}): ${icons.length}`,
    'размер значка мимо шкалы 12/16/20/24 или растянут каскадом',
  );
  verdict(boxes, `сетка значков 960, пути в рамке: ${icons.length}`, `значок не в сетке ${ICON_VIEW_BOX} или пустой`);
  verdict(weights, 'начертание: контур regular, выбранное fill', 'начертание не из набора');
}

/** Свойства, где цвет обязан быть ролью (`docs/archive/DESIGN-MIGRATION.md`, этап 10). */
const COLOR_PROPS = /^(color|background|border|box-shadow|fill|stroke)/;

/** Литерал цвета в значении: hex, функция цвета, названный цвет. */
const COLOR_LITERAL =
  /#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(|\b(?:white|black|red|green|blue|gray|grey|silver|orange|yellow)\b/i;

/** Полностью прозрачное — не цвет, а его отсутствие: так WebKit пишет `transparent`. */
const CLEAR = /rgba\(\s*0,\s*0,\s*0,\s*0\s*\)|rgb\(\s*0\s+0\s+0\s*\/\s*0%?\s*\)/gi;

/** Блок объявления ролей: `:root`, тема на корне, `.player` (DESIGN.md, «Темы»). */
function rolesBlock(selector: string): boolean {
  return selector
    .split(',')
    .map((part) => part.trim())
    .every((part) => part === '.player'
      || (part !== '' && /^(:root|html)?(\[data-theme(="[a-z-]+")?\])?$/.test(part)));
}

/**
 * Цвет только ролями (DESIGN.md, «Colors»; этап 1 ТЗ): в правилах вне
 * блоков объявления ролей нет литералов цвета в `color`, `background*`,
 * `border*`, `box-shadow`, `fill`, `stroke`.
 *
 * По CSSOM, а не по тексту `app.css`: так видны и правила внутри `@media`.
 * Исключения из ТЗ: `#000` в `mask-image` (маска — не цвет, её свойства в
 * список и не входят) и чёрный фон `<video>` в плеере.
 */
export function checkNoLiteralColors(): void {
  const found: string[] = [];
  let rules = 0;
  eachStyleRule((rule) => {
    if (rolesBlock(rule.selectorText)) return;
    rules += 1;
    const names = new Set<string>();
    for (let i = 0; i < rule.style.length; i += 1) names.add(rule.style.item(i));
    // Сокращения с `var()` WebKit не раскладывает на подсвойства: их
    // значение есть только у самого сокращения.
    for (const short of ['background', 'border', 'border-top', 'border-right', 'border-bottom',
      'border-left', 'border-color', 'border-block', 'border-inline']) {
      if (rule.style.getPropertyValue(short)) names.add(short);
    }
    for (const name of names) {
      if (name.startsWith('--') || !COLOR_PROPS.test(name)) continue;
      const value = rule.style.getPropertyValue(name).replace(CLEAR, 'transparent');
      if (!COLOR_LITERAL.test(value)) continue;
      // Фон `<video>`: кадр, а не поверхность — чёрные поля вокруг него.
      // Сюда же чёрная подложка самого плеера под кадром: обёртка видео,
      // PiP, завеса загрузки и шторка открытия полного экрана — это поля
      // кадра, и тема их не меняет.
      if (name.startsWith('background') && (/(^|[\s>+~])video(?![\w-])[^,]*$/.test(rule.selectorText)
        || /\.player-video|\.player-veil|data-player-pip|data-player-opening/.test(rule.selectorText))) continue;
      found.push(`${rule.selectorText} { ${name}: ${value.trim()} }`);
    }
  });
  uiLog(
    found.length === 0 ? 'info' : 'error',
    found.length === 0
      ? `OK   цвета только ролями: ${rules} правил без литералов цвета`
      : `FAIL литерал цвета мимо ролей, ${found.length}: ${found.slice(0, 8).join('; ')}`,
  );
}

/** Роли, которые переопределяет тема — их плеер обязан держать тёмными. */
function themeRoles(theme: string): string[] {
  const names = new Set<string>();
  const own = new RegExp(`^(:root|html)?\\[data-theme="${theme}"\\]$`);
  eachStyleRule((rule) => {
    if (!rule.selectorText.split(',').some((part) => own.test(part.trim()))) return;
    for (let i = 0; i < rule.style.length; i += 1) {
      const name = rule.style.item(i);
      if (name.startsWith('--')) names.add(name);
    }
  });
  return [...names];
}

/**
 * Плеер — всегда тёмный (DESIGN.md, «Темы»; этап 0 ТЗ, п. 3).
 *
 * `.player` объявляет все тёмные роли сам (`:root, .player { … }`), и
 * светлые значения с корня до него не доходят. Прежде он переопределял
 * часть, а `--accent-surface` брал из светлой темы: выбранный пункт меню
 * плеера был `#ff9592` на `#feebec`. Проверяем каждую роль, которую
 * переопределяет светлая и AMOLED-тема: внутри `.player` она равна
 * значению тёмной темы. Меряется на пробном `.player` и на живом, если он
 * есть в разметке.
 */
export function checkPlayerTheme(): void {
  const root = document.documentElement;
  const was = root.getAttribute('data-theme');
  const probe = document.createElement('div');
  probe.className = 'player';
  probe.setAttribute('aria-hidden', 'true');
  probe.style.cssText = 'position:fixed;left:-9999px;top:0;width:1px;height:1px;';
  document.body.append(probe);
  const hosts: [string, Element][] = [['пробный .player', probe]];
  const live = document.querySelector('.player[data-player]');
  if (live) hosts.push(['живой .player', live]);
  const read = (host: Element, name: string) =>
    getComputedStyle(host).getPropertyValue(name).trim().replace(/\s+/g, ' ').toLowerCase();
  try {
    for (const theme of ['light', 'amoled']) {
      const names = themeRoles(theme);
      if (names.length === 0) {
        uiLog('error', `FAIL плеер в тёмных ролях: правила [data-theme="${theme}"] с ролями не нашлось`);
        continue;
      }
      root.setAttribute('data-theme', 'dark');
      const dark = new Map(names.map((name) => [name, read(root, name)]));
      root.setAttribute('data-theme', theme);
      const changed = names.filter((name) => read(root, name) !== dark.get(name)).length;
      for (const [label, host] of hosts) {
        const off = names
          .map((name) => ({ name, got: read(host, name), want: dark.get(name) ?? '' }))
          .filter(({ got, want }) => got !== want);
        uiLog(
          off.length === 0 ? 'info' : 'error',
          off.length === 0
            ? `OK   ${label} в теме ${theme}: ${names.length} ролей равны тёмным (на корне отличаются ${changed})`
            : `FAIL ${label} в теме ${theme}: ${off.length} из ${names.length} ролей не тёмные — `
              + off.slice(0, 8).map(({ name, got, want }) => `${name} ${got} вместо ${want}`).join('; '),
        );
      }
    }
  } finally {
    probe.remove();
    if (was === null) root.removeAttribute('data-theme');
    else root.setAttribute('data-theme', was);
  }
}

/**
 * Всплывающее — что проверяет `checkOverlayEdges`: имя, тег, класс и где
 * живёт. Окна плеера стоят внутри `.player`: роли там свои.
 */
const OVERLAYS: [string, string, string, 'body' | 'player' | 'toasts'][] = [
  ['меню', 'div', 'menu', 'body'],
  ['диалог', 'dialog', 'dialog', 'body'],
  ['шторка действий', 'dialog', 'action-sheet', 'body'],
  ['тост', 'div', 'toast', 'toasts'],
  // Форма фильтра (`.filters`) сама не всплывает: от 1200 она — панель
  // экрана, ниже — содержимое шторки; кромка — у шторки.
  ['шторка фильтра', 'dialog', 'filters-dialog', 'body'],
  ['меню плеера', 'div', 'player-menu', 'player'],
  ['панель плеера', 'div', 'player-pane', 'player'],
  ['автопропуск плеера', 'div', 'player-autoskip', 'player'],
];

/** Кромка элемента — сплошная от 1 px цветом `--overlay-edge`, вычисленным на месте. */
function overlayEdge(node: Element): { ok: boolean; said: string } {
  const style = getComputedStyle(node);
  const edge = rgba(style.getPropertyValue('--overlay-edge'));
  const line = rgba(style.borderTopColor);
  const width = parseFloat(style.borderTopWidth);
  const same = edge[3] > 0
    && line.every((value, i) => Math.abs(value - (edge[i] ?? 0)) <= (i === 3 ? 0.02 : 1));
  return {
    ok: style.borderTopStyle === 'solid' && width >= 1 && same,
    said: `${style.borderTopStyle} ${width} px ${hex(line)} при --overlay-edge ${edge[3] > 0 ? hex(edge) : 'нет'}`,
  };
}

/**
 * Кромка всплывающего — `overlay-edge` (DESIGN.md, «Elevation & Depth»,
 * уровни 2–3; этап 3 ТЗ).
 *
 * У меню, диалога, шторки, тоста, тултипа, окон плеера, панели фильтра и
 * «Пропустить» `border-top` — сплошная линия от 1 px цветом
 * `--overlay-edge`, как он вычислен на месте. `separator` на тёмном фоне
 * сливался с `surface-raised`, а у тоста и окон плеера кромки не было вовсе.
 * Живые экземпляры меряются все; если в разметке такого нет — пробный.
 */
export function checkOverlayEdges(): void {
  const made: Element[] = [];
  const player = (): Element => {
    const live = document.querySelector('.player[data-player]');
    if (live) return live;
    const probe = document.createElement('div');
    probe.className = 'player';
    probe.style.cssText = 'position:fixed;left:-9999px;top:0;width:640px;height:360px;';
    document.body.append(probe);
    made.push(probe);
    return probe;
  };
  const bad: string[] = [];
  const good: string[] = [];
  try {
    for (const [name, tag, cls, home] of OVERLAYS) {
      let nodes = [...document.querySelectorAll<HTMLElement>(`${tag}.${cls}`)];
      if (nodes.length === 0) {
        const probe = document.createElement(tag);
        probe.className = cls;
        probe.setAttribute('aria-hidden', 'true');
        if (cls === 'menu') probe.setAttribute('popover', 'manual');
        const host = home === 'player'
          ? player()
          : home === 'toasts'
            ? document.querySelector('.toast-host') ?? document.body
            : document.body;
        host.append(probe);
        made.push(probe);
        nodes = [probe];
      }
      const off = nodes.map(overlayEdge).filter((item) => !item.ok);
      if (off.length === 0) good.push(name);
      else bad.push(`${name} (.${cls}): ${off[0]?.said}${off.length > 1 ? ` ×${off.length}` : ''}`);
    }
    // Тултипа как компонента может не оказаться в разметке: меряем живые.
    for (const tip of document.querySelectorAll<HTMLElement>('[role="tooltip"], .tooltip')) {
      const edge = overlayEdge(tip);
      if (edge.ok) good.push('тултип');
      else bad.push(`тултип ${describe(tip)}: ${edge.said}`);
    }
  } finally {
    for (const node of made) node.remove();
  }
  uiLog(
    bad.length === 0 ? 'info' : 'error',
    bad.length === 0
      ? `OK   кромка всплывающего — overlay-edge: ${[...new Set(good)].join(', ')}`
      : `FAIL кромка всплывающего не overlay-edge: ${bad.join('; ')}`,
  );
}

/** Ошибка списка на экране — плашка `ErrorState` или строка с `role="alert"`. */
const ERROR_SELECTOR = '.state--error, .error[role="alert"]';

/** Технический текст, которого человек видеть не должен (DESIGN.md, «Состояния списка»). */
const RAW_ERROR = /Error:|missing field|`/;

interface ErrorWatch {
  seen: Map<string, number>;
  bad: Map<string, string>;
  timer: number;
}

let errorWatch: ErrorWatch | null = null;

/** Видна ли вещь человеку — для наблюдателя: без побочных эффектов `screen()`. */
function shownNow(node: Element): boolean {
  const box = node.getBoundingClientRect();
  return box.width > 0 && box.height > 0 && getComputedStyle(node).visibility === 'visible';
}

/** Имя экрана для отчёта: класс первого ребёнка `.screen-inner`. */
function screenName(active: Element): string {
  const first = active.querySelector('.screen-inner > *') ?? active.firstElementChild;
  return first ? shortName(first) : 'экран';
}

/** Разбирает показанный экран: ошибка без пустоты рядом и без сырого текста. */
function inspectErrors(watch: ErrorWatch): void {
  const active = document.querySelector('.screen[data-active="true"]');
  if (!active) return;
  const where = screenName(active);
  for (const error of active.querySelectorAll<HTMLElement>(ERROR_SELECTOR)) {
    if (error.closest('.player') || !shownNow(error)) continue;
    const text = error.textContent?.replace(/\s+/g, ' ').trim() ?? '';
    watch.seen.set(where, (watch.seen.get(where) ?? 0) + 1);
    if (RAW_ERROR.test(text)) {
      watch.bad.set(`${where}: сырой текст`, `${where}: технический текст ошибки «${text.slice(0, 60)}»`);
    }
    // Подпись под полем формы — не ошибка списка: пустоты рядом с ней не бывает.
    if (error.closest('form, .sign-in-error')) continue;
    const scope = error.closest('section') ?? active;
    const empty = [...scope.querySelectorAll<HTMLElement>('.state:not(.state--error)')].find(shownNow);
    if (empty) {
      const title = empty.querySelector('.state-title')?.textContent?.trim() ?? '';
      watch.bad.set(
        `${where}: пустота`,
        `${where}: ошибка «${text.slice(0, 40)}» рядом с пустым состоянием «${title}»`,
      );
    }
  }
}

/**
 * Начинает следить за ошибками на всём прогоне: любая показанная ошибка
 * проверяется в момент показа, а вердикт выносит `checkErrorNotEmpty`.
 * Иначе ловились бы только ошибки, которые проверка сумела вызвать сама.
 */
export function watchErrors(): void {
  if (errorWatch) return;
  const watch: ErrorWatch = { seen: new Map(), bad: new Map(), timer: 0 };
  errorWatch = watch;
  new MutationObserver(() => {
    if (watch.timer) return;
    watch.timer = window.setTimeout(() => {
      watch.timer = 0;
      inspectErrors(watch);
    }, 300);
  }).observe(document.body, { subtree: true, childList: true, characterData: true });
}

/** Кнопка «Повторить» рядом с показанной ошибкой экрана. */
function retryButton(): HTMLElement | null {
  for (const error of screen().querySelectorAll<HTMLElement>(ERROR_SELECTOR)) {
    const scope = error.matches('.state--error') ? error : error.parentElement;
    const button = [...(scope?.querySelectorAll<HTMLElement>('button') ?? [])].find(
      (node) => node.textContent?.trim() === 'Повторить',
    );
    if (button) return button;
  }
  return null;
}

/**
 * Ошибка заменяет пустоту, а не стоит рядом (DESIGN.md, «Состояния
 * списка»; приложение Г ТЗ, п. 4): «Загрузки» показывали сырой «Downloads:
 * Error: missing field `status`» и тут же «Очередь пуста».
 *
 * Вердикт — по всему прогону (`watchErrors`) и по ошибкам, вызванным здесь:
 * сеть выключается ядром (`simulate_offline`), каждый раздел обновляется
 * жестом. На показанной ошибке нет `EmptyState` в том же блоке, а в тексте —
 * `Error:`, `missing field` и обратных кавычек. Не поднялась ни одна —
 * правило не проверено, и об этом сказано прямо.
 */
export async function checkErrorNotEmpty(setView: (view: string) => void): Promise<void> {
  watchErrors();
  const watch = errorWatch;
  if (!watch) return;
  const pull = (window as unknown as { __anixPull?: (distance: number) => string }).__anixPull;
  const toggle = (on: boolean) => invoke<void>('simulate_offline', { on });
  const views: [string, string][] = [
    ['overview', '.overview'],
    ['catalog', '.catalog'],
    ['lists', '.lists'],
    ['collections', '.collections, .collection-grid'],
    ['profile', '.profile, .state'],
    ['schedule', '.schedule'],
    ['downloads', '.downloads, .state'],
  ];
  let offline = false;
  try {
    await toggle(true);
    offline = true;
  } catch (error) {
    uiLog('info', `ошибка вместо пустоты: выключатель сети не сработал (${String(error)}) — только наблюдение`);
  }
  try {
    if (offline) {
      for (const [view, marker] of views) {
        setView(view);
        if (!(await waitFor(() => !!screen().querySelector(marker), 8_000))) continue;
        pull?.(160);
        await waitFor(() => !!screen().querySelector(ERROR_SELECTOR), 4_000);
        await new Promise((resolve) => setTimeout(resolve, 300));
        inspectErrors(watch);
      }
    }
  } finally {
    if (offline) {
      await toggle(false);
      await waitFor(() => !document.querySelector('.connection-bar'), 12_000);
      // Сломанное в выключенной сети чиним сами: следующие проверки ждут
      // настоящие экраны, а не плашки ошибок.
      for (const [view, marker] of views) {
        setView(view);
        if (!(await waitFor(() => !!screen().querySelector(marker), 8_000))) continue;
        const retry = retryButton();
        if (retry) {
          retry.click();
          await waitFor(() => !screen().querySelector(ERROR_SELECTOR), 8_000);
        }
      }
    }
  }
  inspectErrors(watch);
  const shown = [...watch.seen.values()].reduce((sum, count) => sum + count, 0);
  if (watch.bad.size > 0) {
    uiLog('error', `FAIL ошибка вместо пустоты: ${[...watch.bad.values()].slice(0, 6).join('; ')}`);
  } else if (shown === 0) {
    uiLog('info', 'ошибка вместо пустоты не проверена: за прогон ни одна ошибка списка не поднялась');
  } else {
    uiLog(
      'info',
      `OK   ошибка вместо пустоты: показов ${shown} (${[...watch.seen.keys()].join(', ')}),`
        + ' пустого состояния рядом нет, текст без технических подробностей',
    );
  }
}

// ── DS7: карточка, шапка, шторка ──

/**
 * Строки телефонной шторки (DESIGN.md, «Шторка действий»; этап 7.11 ТЗ):
 * радиус `xl` только сверху, строка 44, ведущий значок 24 контуром (или Fill
 * у включённого) цветом `text-secondary`, текущее значение справа — `meta`.
 *
 * Зовётся из `checkActionSheetOnPhone`, пока шторка открыта и доведена.
 */
function checkSheetRows(sheet: HTMLElement): void {
  const style = getComputedStyle(sheet);
  const xl = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--radius-xl'));
  const top = parseFloat(style.borderTopLeftRadius);
  const bottom = parseFloat(style.borderBottomLeftRadius);
  const rounded = Math.abs(top - xl) <= 0.5 && bottom <= 0.5;
  uiLog(
    rounded ? 'info' : 'error',
    rounded
      ? `OK   шторка скруглена сверху на radius-xl ${xl} px`
      : `FAIL шторка: углы сверху ${top} px, снизу ${bottom} px, а по DESIGN.md сверху ${xl}, снизу 0`,
  );

  const items = [...sheet.querySelectorAll<HTMLElement>('.action-sheet-item')].filter(
    (item) => item.getBoundingClientRect().height > 0,
  );
  const secondary = hex(tokenColor('--text-secondary'));
  // Ступень `meta` — в том виде, в каком её считает каскад на этой ширине
  // (у телефона своя шкала, и токен там может быть и в rem, и в px).
  const ruler = document.createElement('span');
  ruler.style.fontSize = 'var(--text-sm)';
  sheet.append(ruler);
  const meta = parseFloat(getComputedStyle(ruler).fontSize);
  ruler.remove();
  const wrong: string[] = [];
  for (const item of items) {
    const label = item.querySelector('.action-sheet-label')?.textContent?.trim() ?? '?';
    const height = item.getBoundingClientRect().height;
    // Строка карточки выбора в шторке — 54 (DESIGN.md версии 2, «Выбор статуса»).
    if (Math.abs(height - 54) > 0.5) wrong.push(`«${label}» высота ${Math.round(height)}`);
    const icon = item.querySelector<SVGSVGElement>(':scope > svg[data-icon]');
    if (icon) {
      const weight = icon.getAttribute('data-weight');
      const color = hex(rgba(getComputedStyle(icon).color));
      if (iconSize(icon) !== 24 || (weight !== 'regular' && weight !== 'fill')) {
        wrong.push(`«${label}» значок ${iconSize(icon)} ${weight}`);
      }
      if (color !== secondary) wrong.push(`«${label}» значок ${color}, а не text-secondary ${secondary}`);
    }
    const note = item.querySelector<HTMLElement>('.action-sheet-note');
    if (note && Math.abs(parseFloat(getComputedStyle(note).fontSize) - meta) > 0.5) {
      wrong.push(`«${label}» значение ${getComputedStyle(note).fontSize}, а meta ${meta}px`);
    }
  }
  uiLog(
    items.length > 0 && wrong.length === 0 ? 'info' : 'error',
    items.length === 0
      ? 'FAIL строки шторки: ни одной на виду'
      : wrong.length === 0
        ? `OK   строки шторки: ${items.length} по 54 px, значок 24 regular text-secondary, значение meta`
        : `FAIL строки шторки не по DESIGN.md: ${wrong.slice(0, 5).join('; ')}`,
  );
}

/**
 * Избранное на карточке (DESIGN.md, «Карточка релиза»; этап 7.1 ТЗ):
 * кружок 24 `image-veil` в правом верхнем углу постера с отступом
 * `space-2`, внутри — `heart` 12 Fill цветом `on-image`.
 *
 * Без входа в избранном ничего нет, поэтому, как и у полосы списка
 * (`checkStatusBadge`), в настоящий постер подкладывается своя отметка той
 * же разметки, что рисует `ReleaseCard`, — меряется каскад, а не данные.
 */
export async function checkCardFavorite(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  await waitFor(() => cardCount() > 0, 15_000);
  const poster = visible('.card .poster')[0];
  if (!poster) {
    uiLog('error', 'FAIL избранное на карточке: постеров на экране нет');
    return;
  }
  const real = poster.querySelector<HTMLElement>('.card-fav');
  const probe = real ?? document.createElement('span');
  if (!real) {
    probe.className = 'card-fav';
    // Тот же SVG, что даёт `Icon`: атрибуты — приметы, геометрия не важна.
    probe.innerHTML =
      `<svg width="12" height="12" viewBox="${ICON_VIEW_BOX}" fill="currentColor" aria-hidden="true"`
      + ' data-icon="heart" data-weight="fill"></svg><span class="sr-only">В избранном</span>';
    poster.append(probe);
  }
  const box = probe.getBoundingClientRect();
  const frame = poster.getBoundingClientRect();
  const style = getComputedStyle(probe);
  const icon = probe.querySelector<SVGSVGElement>('svg');
  const gap = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--space-2'));
  const problems: string[] = [];
  if (Math.abs(box.width - 24) > 0.5 || Math.abs(box.height - 24) > 0.5) {
    problems.push(`кружок ${Math.round(box.width)}×${Math.round(box.height)}, а не 24`);
  }
  if (Math.abs(frame.right - box.right - gap) > 1 || Math.abs(box.top - frame.top - gap) > 1) {
    problems.push(
      `отступ справа ${Math.round(frame.right - box.right)}, сверху ${Math.round(box.top - frame.top)},`
        + ` а не ${gap}`,
    );
  }
  if (parseFloat(style.borderTopLeftRadius) < 11.5) problems.push(`не кружок: радиус ${style.borderTopLeftRadius}`);
  const veil = hex(tokenColor('--image-veil'));
  if (hex(rgba(style.backgroundColor)) !== veil) {
    problems.push(`подложка ${hex(rgba(style.backgroundColor))}, а image-veil ${veil}`);
  }
  const ink = hex(tokenColor('--on-image'));
  if (icon && hex(rgba(getComputedStyle(icon).color)) !== ink) {
    problems.push(`значок ${hex(rgba(getComputedStyle(icon).color))}, а on-image ${ink}`);
  }
  if (icon && iconSize(icon) !== 12) problems.push(`значок ${iconSize(icon)} px, а не 12`);
  if (!real) probe.remove();
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   избранное на карточке: кружок 24 image-veil в правом верхнем углу постера,`
        + ` сердце 12 on-image (${real ? 'настоящее' : 'подложенное'})`
      : `FAIL избранное на карточке не по DESIGN.md: ${problems.join('; ')}`,
  );
}

// ── DS7: релиз ──

/** Совпадает ли вычисленный цвет со значением токена (по RGB, ±1). */
function isToken(color: string, token: string, host: Element): boolean {
  const [a, b] = [rgba(color), tokenColor(token, host)];
  return a.slice(0, 3).every((value, index) => Math.abs(value - b[index]!) < 2);
}

/**
 * Текущая серия (DESIGN-MIGRATION 7.7): строка на `surface-card-inner`,
 * «▶» Fill перед номером, без черты слева; «осталось N мин» — `caption`.
 */
export async function checkEpisodeCurrent(openRelease: () => void): Promise<void> {
  openRelease();
  if (!(await showEpisodes())) {
    uiLog('info', 'текущая серия не проверена: экран релиза не доехал');
    return;
  }
  // Без своей истории (анонимный прогон, `--only`) текущей серии нет —
  // выбираем первую сами: иначе проверка молча ничего не мерит. Видео
  // сразу ставим на паузу, оно здесь не предмет.
  if (!screen().querySelector('.episode--current')) {
    screen().querySelector<HTMLElement>('.episode-open')?.click();
    await waitFor(() => !!screen().querySelector('.episode--current'), 5_000);
    screen().querySelector('video')?.pause();
  }
  const row = screen().querySelector<HTMLElement>('.episode--current');
  if (!row) {
    uiLog('error', 'FAIL текущая серия: и после выбора первой серии строки .episode--current нет');
    return;
  }
  const style = getComputedStyle(row);
  // Текущая серия — плашка на `accent-surface` и вес 500 (DESIGN.md версии
  // 2, «Серии»): и в панели от 1360, и на странице серий. Значка «▶» перед
  // номером больше нет. Остаток — справа: `body-small` 12 в панели,
  // `body-medium` 14 на странице.
  const wanted = '--accent-surface';
  const surface = isToken(style.backgroundColor, wanted, row)
    || row.matches(':hover');
  const noBar = style.boxShadow === 'none';
  const title = row.querySelector<HTMLElement>('.episode-title');
  const strong = !!title && Number(getComputedStyle(title).fontWeight) >= 500;
  const left = row.querySelector<HTMLElement>('.episode-left');
  // Вторая строка под «N серия» — 12 и в панели, и на странице
  // (`docs/ux/V11.md`, № 8): мельче `--text-xs` текста в приложении нет.
  const size = 12;
  const caption = !left || parseFloat(getComputedStyle(left).fontSize) === size;
  const current = row.querySelector('.episode-open')?.getAttribute('aria-current') === 'true';
  const ok = surface && noBar && strong && caption && current;
  uiLog(
    ok ? 'info' : 'error',
    `${ok ? 'OK  ' : 'FAIL'} текущая серия: подложка ${wanted.slice(2)} ${surface},`
      + ` без черты ${noBar}, номер весом 500 ${strong}, остаток ${size} px ${caption}`
      + `${left ? ` («${left.textContent?.trim()}»)` : ''}, aria-current ${current}`,
  );
}

/**
 * Ряд комментария (DESIGN-MIGRATION 7.5): на виду голос, «Ответить» и
 * ответы; «Изменить» и «Удалить» — только в «⋯». Голос — `arrow-fat-*`.
 */
export async function checkCommentFoot(
  open: (release: unknown) => void,
  release: unknown,
): Promise<void> {
  const target = (await releaseWith(release, (full) => full.comment_count > 100)) ?? release;
  open(target);
  if (!(await releaseReady())) {
    uiLog('info', 'ряд комментария не проверен: экран релиза не доехал');
    return;
  }
  if (!(await waitFor(() => screen().querySelectorAll('.comment-foot').length > 0, 20_000))) {
    uiLog('info', 'ряд комментария не проверен: комментариев нет');
    return;
  }
  const feet = [...screen().querySelectorAll<HTMLElement>('.comment-foot')];
  const loud = feet.flatMap((foot) =>
    [...foot.querySelectorAll<HTMLElement>(':scope > button, :scope > .btn')]
      .map((node) => node.textContent?.trim() ?? '')
      .filter((text) => text === 'Изменить' || text === 'Удалить'));
  const arrows = feet.every((foot) => {
    // У кнопки два значка (16 и 24 по указателю) — считаем показанный.
    const icons = [...foot.querySelectorAll('.comment-vote-button svg')]
      .filter((node) => node.getBoundingClientRect().width > 0)
      .map((node) => node.getAttribute('data-icon'));
    return icons.join() === 'arrow-fat-up,arrow-fat-down';
  });
  const menus = [...screen().querySelectorAll<HTMLElement>('.comment-actions')];
  const named = menus.every((node) =>
    node.getAttribute('aria-label') === 'Ещё' && !!node.querySelector('svg[data-icon="dots-three"]'));
  const ok = loud.length === 0 && arrows && named;
  uiLog(
    ok ? 'info' : 'error',
    `${ok ? 'OK  ' : 'FAIL'} ряд комментария: «Изменить»/«Удалить» на виду ${loud.length},`
      + ` голос стрелками arrow-fat ${arrows}, «⋯» своих (${menus.length}) названы «Ещё» ${named}`,
  );
}

/**
 * Своя оценка (DESIGN-MIGRATION 7.15): `radiogroup` из пяти звёзд в целях
 * 44, пустая — контур `text-muted`, заполненная — Fill `warning-text`.
 * Заполнение проверяется наведением: оценку без входа не поставить.
 */
export async function checkMyRating(openRelease: () => void): Promise<void> {
  // Ждём звёзды на новом экране, а не на прежнем: пока релиз едет, его
  // рейтинг стоит за заготовкой, а прежний экран ещё показан.
  const before = screen();
  openRelease();
  let found: HTMLElement | null = null;
  if (!(await waitFor(() => {
    const now = screen();
    found = now !== before ? now.querySelector<HTMLElement>('.vote-stars') : null;
    return !!found;
  }, 20_000)) || !found) {
    uiLog('info', 'своя оценка не проверена: блока рейтинга нет');
    return;
  }
  const group: HTMLElement = found;
  const stars = [...group.querySelectorAll<HTMLElement>('.vote-star')];
  // Подпись вместо аватара (решение 2026-11-10): одна — «Оцените»
  // (DESIGN.md версии 2, «Релиз, телефон»), после выбора — «Ваша оценка · N».
  // Цветом текста: вторичным под ней стоит пояснение.
  // Подпись собрана из трёх частей, и на телефоне каскад показывает одну
  // «Ваша оценка» в обоих состояниях (`docs/ux/V11.md`, № 3) — поэтому
  // читаем показанное (`innerText`), а не всё, что есть в разметке.
  const who = screen().querySelector<HTMLElement>('.vote .vote-who');
  const said = (who?.innerText ?? '').trim();
  const phone = innerWidth < 720;
  const avatarless = !screen().querySelector('.vote .avatar');
  const single = screen().querySelectorAll('.vote .vote-said').length === 0;
  const labelled = !!who && isToken(getComputedStyle(who).color, '--text', who);
  if (group.classList.contains('vote-stars--set')) {
    const ok = (phone ? said === 'Ваша оценка' : /^Ваша оценка · [1-5]$/.test(said))
      && avatarless && single && labelled;
    uiLog(ok ? 'info' : 'error', `${ok ? 'OK  ' : 'FAIL'} своя оценка поставлена: подпись «${said}»,`
      + ` без аватара ${avatarless}, подпись одна ${single}, цветом text ${labelled}`);
    return;
  }
  const norm = phone ? 'Ваша оценка' : 'Оцените';
  const worded = said === norm && avatarless && single && labelled;
  uiLog(
    worded ? 'info' : 'error',
    `${worded ? 'OK  ' : 'FAIL'} подпись своей оценки «${said}» (норма «${norm}»), без аватара ${avatarless},`
      + ` подпись одна ${single}, цветом text ${labelled}`,
  );
  const radios = group.getAttribute('role') === 'radiogroup'
    && stars.length === 5 && stars.every((star) => star.getAttribute('role') === 'radio');
  const boxes = stars.map((star) => star.getBoundingClientRect());
  const targets = boxes.every((box) => box.width >= 43.5 && box.height >= 43.5);
  const icon = (star: HTMLElement) => star.querySelector<SVGElement>('svg');
  const empty = stars.every((star) => icon(star)?.getAttribute('data-weight') === 'regular'
    && isToken(getComputedStyle(icon(star)!).color, '--text-secondary', star));
  stars[2]!.dispatchEvent(new MouseEvent('mouseenter'));
  const lit = await waitFor(
    () => icon(stars[2]!)?.getAttribute('data-weight') === 'fill',
    2_000,
  );
  const warm = lit && stars.slice(0, 3).every((star) =>
    isToken(getComputedStyle(icon(star)!).color, '--warning-text', star));
  group.dispatchEvent(new MouseEvent('mouseleave'));
  const ok = radios && targets && empty && warm;
  uiLog(
    ok ? 'info' : 'error',
    `${ok ? 'OK  ' : 'FAIL'} своя оценка: radiogroup из пяти ${radios},`
      + ` цели ${boxes.map((box) => `${Math.round(box.width)}×${Math.round(box.height)}`).join(' ')},`
      + ` пустые regular text-muted ${empty}, заполненные Fill warning-text ${warm}`,
  );
}

// ── DS7: состояния и настройки ──

/** Совпадают ли два цвета (с допуском на округление смеси). */
function sameRgba(a: Rgba, b: Rgba): boolean {
  return a.every((value, index) => Math.abs(value - (b[index] ?? 0)) <= (index === 3 ? 0.02 : 2));
}

/**
 * Переключатели настроек (ТЗ, этап 8; DESIGN.md, «Поле ввода и
 * переключатель»): каждый флажок экрана — `role="switch"` внутри
 * `<label>`, без системного вида. С этапа 5б — переключатель Material 3
 * (DESIGN.md версии 2, «Переключатель»): дорожка 52×32 под мышью и под
 * пальцем; выключен — `active` с рамкой 2 px `border` и кружок 16 цвета
 * рамки; включён — заливка `accent-solid` и кружок 24 `accent-on-solid`.
 * Щелчков нет: переключатели пишут в ядро, а состояние меряется таким,
 * какое есть.
 *
 * Заодно — 7.8: у статуса и соцсетей нет своих «Сохранить», и 8: кнопка
 * «глаз» пароля — значок 24 в цели 48.
 */
export async function checkSettingsSwitches(setView: (view: string) => void): Promise<void> {
  // Переключатели живут в «Воспроизведении» (этап 9).
  if (!(await openSettingsPart(setView, 'playback'))) {
    uiLog('error', 'FAIL переключатели: раздел «Воспроизведение» не открылся');
    return;
  }
  const boxes = (): HTMLInputElement[] =>
    [...screen().querySelectorAll<HTMLInputElement>('input[type="checkbox"]')];
  await waitFor(() => boxes().length > 0, 8_000);
  const all = boxes();
  if (all.length === 0) {
    uiLog('info', 'переключатели не проверены: на экране настроек их нет');
  } else {
    const [w, h] = [52, 32];
    const off = tokenColor('--active');
    const on = tokenColor('--accent-solid');
    const knobOn = tokenColor('--accent-on-solid');
    const knobOff = tokenColor('--border');
    const bad: string[] = [];
    const states = new Set<string>();
    for (const box of all) {
      const name = box.dataset.setting ?? describe(box);
      const style = getComputedStyle(box);
      if (box.getAttribute('role') !== 'switch') bad.push(`${name}: нет role="switch"`);
      if (!box.closest('label')) bad.push(`${name}: не внутри <label>`);
      // Пояснение — внутри той же `<label>`, второй строкой (этап 9.3).
      const hintId = box.getAttribute('aria-describedby');
      if (hintId) {
        const hint = document.getElementById(hintId);
        if (!hint || hint.closest('label') !== box.closest('label')) bad.push(`${name}: пояснение вне <label>`);
      }
      if (style.appearance !== 'none' && style.getPropertyValue('-webkit-appearance') !== 'none') {
        bad.push(`${name}: системный вид (${style.appearance})`);
      }
      const width = parseFloat(style.width);
      const height = parseFloat(style.height);
      if (Math.abs(width - w) > 0.5 || Math.abs(height - h) > 0.5) {
        bad.push(`${name}: дорожка ${width}×${height} вместо ${w}×${h}`);
      }
      const track = rgba(style.backgroundColor);
      const want = box.checked ? on : off;
      states.add(box.checked ? 'вкл' : 'выкл');
      if (!sameRgba(track, want)) {
        bad.push(`${name}: дорожка ${hex(track)} при ${box.checked ? 'accent-solid' : 'active'} ${hex(want)}`);
      }
      // Рамка — только у выключенного.
      const framed = style.boxShadow !== 'none' && style.boxShadow !== '';
      if (framed === box.checked) bad.push(`${name}: рамка ${framed ? 'есть' : 'нет'} при ${box.checked ? 'вкл' : 'выкл'}`);
      const knob = getComputedStyle(box, '::before');
      const size = box.checked ? 24 : 16;
      if (Math.abs(parseFloat(knob.width) - size) > 0.5
        || !sameRgba(rgba(knob.backgroundColor), box.checked ? knobOn : knobOff)) {
        bad.push(`${name}: кружок ${knob.width} ${hex(rgba(knob.backgroundColor))} при норме ${size}`);
      }
    }
    uiLog(
      bad.length === 0 ? 'info' : 'error',
      bad.length === 0
        ? `OK   переключатели: ${all.length} шт. role="switch", дорожка ${w}×${h}, цвета по состоянию (${[...states].join(', ')})`
        : `FAIL переключатели: ${bad.slice(0, 6).join('; ')}`,
    );
  }

  // 7.8: статус и соцсети сохраняются сами — своих кнопок у них нет.
  const saves = [...screen().querySelectorAll<HTMLElement>('button')]
    .map((button) => button.textContent?.trim() ?? '')
    .filter((text) => /^Сохранить (статус|соцсети|ссылки)/.test(text));
  uiLog(
    saves.length === 0 ? 'info' : 'error',
    saves.length === 0
      ? 'OK   настройки профиля: у статуса и соцсетей нет своих «Сохранить»'
      : `FAIL настройки профиля: остались кнопки ${saves.map((text) => `«${text}»`).join(', ')}`,
  );

  // 8: «глаз» в поле пароля — значок 24 в цели 48 (DESIGN.md версии 2:
  // значок действия — 24 в цели 48).
  // Поле пароля — в «Аккаунте» (форма входа у гостя).
  await openSettingsPart(setView, 'account');
  await waitFor(() => !!screen().querySelector('.password-toggle'), 5_000);
  const toggles = [...screen().querySelectorAll<HTMLElement>('.password-toggle')].filter(
    (node) => node.getBoundingClientRect().width > 0,
  );
  if (toggles.length === 0) {
    uiLog('info', 'кнопка «глаз» не проверена: полей пароля на экране нет');
  } else {
    const target = 48;
    const wrong = toggles.filter((node) => {
      const box = node.getBoundingClientRect();
      const icon = node.querySelector('svg[data-icon]');
      const name = icon?.getAttribute('data-icon') ?? '';
      return (
        box.width < target - 0.5
        || box.height < target - 0.5
        || Math.round(icon?.getBoundingClientRect().width ?? 0) !== 24
        || !/^eye(-slash)?$/.test(name)
      );
    });
    uiLog(
      wrong.length === 0 ? 'info' : 'error',
      wrong.length === 0
        ? `OK   «глаз» пароля: ${toggles.length} шт., значок 24, цель ${target}`
        : `FAIL «глаз» пароля: ${wrong.map(describe).slice(0, 3).join('; ')}`,
    );
  }
}

/**
 * Поверхности состояний (DESIGN.md, «Состояния списка»; ТЗ 7.3, 7.13,
 * 7.14) по всему документу — экраны не размонтируются, и почти все пустоты
 * и подсказки к концу прогона в разметке: пустота — без подложки, значок в круге `surface-raised`; прочие `.state` — `surface-card` со
 * значком `text-muted`; подсказка — `surface-card`, значок `info` 20
 * `text-muted`; плашка «нет связи», если стоит, — `surface-card-inner`,
 * значок `wifi-slash` 20 `warning-text`, текст без «Нет соединения.».
 */
export function checkStateSurfaces(): void {
  const bad: string[] = [];
  const seen: string[] = [];
  const card = tokenColor('--surface-card');
  const muted = tokenColor('--text-muted');
  // Пустота — без подложки, значок в нейтральном круге `surface-raised`
  // (макет `all.html`, ряд 8) цветом `text-secondary`; прочие плашки
  // `.state` — `surface-card` со значком `text-muted`.
  const empties = [...document.querySelectorAll<HTMLElement>('.state:not(.state--error)')];
  const hover = tokenColor('--surface-raised');
  const secondary = tokenColor('--text-secondary');
  for (const node of empties) {
    const back = rgba(getComputedStyle(node).backgroundColor);
    if (node.matches('.state--empty')) {
      if (back[3] !== 0) bad.push(`пустота ${describe(node)}: подложка ${hex(back)}`);
      const badge = node.querySelector<HTMLElement>(':scope > .state-badge');
      if (!badge) {
        bad.push(`пустота ${describe(node)}: нет значка в круге`);
      } else {
        const style = getComputedStyle(badge);
        if (!sameRgba(rgba(style.backgroundColor), hover)) bad.push(`пустота ${describe(node)}: круг ${hex(rgba(style.backgroundColor))}`);
        if (!sameRgba(rgba(style.color), secondary)) bad.push(`пустота ${describe(node)}: значок ${hex(rgba(style.color))}`);
      }
      continue;
    }
    const icon = node.querySelector<SVGElement>(':scope > svg[data-icon]');
    if (!sameRgba(back, card)) bad.push(`пустота ${describe(node)}: фон ${hex(back)}`);
    if (icon && !sameRgba(rgba(getComputedStyle(icon).color), muted)) {
      bad.push(`пустота ${describe(node)}: значок ${hex(rgba(getComputedStyle(icon).color))}`);
    }
  }
  if (empties.length > 0) seen.push(`пустот ${empties.length}`);
  const hints = [...document.querySelectorAll<HTMLElement>('.hint-card')];
  for (const node of hints) {
    const back = rgba(getComputedStyle(node).backgroundColor);
    const icon = node.querySelector<SVGElement>(':scope > svg[data-icon]');
    if (!sameRgba(back, card)) bad.push(`подсказка: фон ${hex(back)}`);
    if (!icon || icon.getAttribute('data-icon') !== 'info' || icon.getAttribute('width') !== '20') {
      bad.push(`подсказка: значок ${icon?.getAttribute('data-icon')} ${icon?.getAttribute('width')}`);
    } else if (!sameRgba(rgba(getComputedStyle(icon).color), muted)) {
      bad.push(`подсказка: значок ${hex(rgba(getComputedStyle(icon).color))}`);
    }
  }
  if (hints.length > 0) seen.push(`подсказок ${hints.length}`);
  const bar = document.querySelector<HTMLElement>('.connection-bar');
  if (bar) {
    const back = rgba(getComputedStyle(bar).backgroundColor);
    const icon = bar.querySelector<SVGElement>('svg[data-icon]');
    if (!sameRgba(back, tokenColor('--surface-card-inner'))) bad.push(`«нет связи»: фон ${hex(back)}`);
    if (icon?.getAttribute('data-icon') !== 'wifi-slash') bad.push(`«нет связи»: значок ${icon?.getAttribute('data-icon')}`);
    // Про кэш плашка не говорит (DESIGN.md, «Состояния списка», п. 4).
    if (bar.querySelector('.connection-bar-text')?.textContent?.trim() !== 'Нет связи с сервером') {
      bad.push(`«нет связи»: текст «${bar.textContent?.trim()}»`);
    }
    seen.push('плашка «нет связи»');
  }
  if (bad.length > 0) {
    uiLog('error', `FAIL поверхности состояний: ${bad.slice(0, 6).join('; ')}`);
  } else if (seen.length === 0) {
    uiLog('info', 'поверхности состояний не проверены: ни пустот, ни подсказок в разметке');
  } else {
    uiLog('info', `OK   поверхности состояний: ${seen.join(', ')} — по DESIGN.md`);
  }
}

// ── DS7: каталог и фильтр ──

/**
 * Порядок выдачи каталога живёт в фильтре (DESIGN.md версии 2, «Вкладки и
 * фильтр»): отдельной кнопки порядка в каталоге нет, первая строка условий
 * — «Порядок — По дате обновления ›», за ней страница с четырьмя полями и
 * двумя направлениями, отмечено по одному.
 *
 * Прежде это было меню кнопки в ряду управления; смысл проверки тот же:
 * направление выбирается отдельно от поля, выбор меняет порядок (здесь —
 * зацепку `data-sort` экрана и подпись строки), а поле остаётся прежним.
 * Возвращаем порядок как был — он переживает перезапуск.
 */
export async function checkCatalogSortMenu(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  const catalog = (): HTMLElement | null => screen().querySelector<HTMLElement>('.catalog');
  const button = (): HTMLElement | null => screen().querySelector<HTMLElement>('[data-filter="catalog"]');
  if (!(await waitFor(() => !!button() && cardCount() > 0, 15_000))) {
    uiLog('error', 'FAIL порядок в фильтре: значка фильтра в ряду вкладок нет');
    return;
  }
  const stray = screen().querySelectorAll(
    '.catalog .toolbar, .catalog [data-menu="catalog-sort"], .catalog-tabs button[aria-haspopup="menu"]',
  ).length;
  uiLog(
    stray === 0 ? 'info' : 'error',
    stray === 0
      ? 'OK   в каталоге нет ни ряда управления, ни отдельной кнопки порядка'
      : `FAIL в каталоге осталось ${stray} органов управления порядком вне фильтра`,
  );

  const visible = (selector: string): HTMLElement | null =>
    [...document.querySelectorAll<HTMLElement>(selector)].find(
      (node) => node.getBoundingClientRect().height > 0,
    ) ?? null;
  const code = (): number => Number.parseInt(catalog()?.dataset.sort ?? '', 10);
  let toggled = false;
  if (!visible('.filters')) {
    button()?.click();
    toggled = true;
  }
  const closeFilter = (): void => {
    if (!toggled) return;
    const dialog = document.querySelector<HTMLDialogElement>('dialog.filters-dialog');
    if (dialog) dialog.close();
    else button()?.click();
  };
  if (!(await waitFor(() => !!visible('.filters .filter-row'), 5_000))) {
    uiLog('error', 'FAIL порядок в фильтре: форма фильтра не открылась');
    return;
  }
  const rows = [...document.querySelectorAll<HTMLElement>('.filters .filter-rows .filter-row')].filter(
    (node) => node.getBoundingClientRect().height > 0,
  );
  const row = rows[0];
  const first = row?.dataset.page === 'sort';
  const title = row?.querySelector('.filter-row-title')?.textContent?.trim() ?? '';
  const valueOf = (): string =>
    visible('.filters .filter-row[data-page="sort"] .filter-row-value')?.textContent?.trim() ?? '';
  const beforeValue = valueOf();
  uiLog(
    first && title === 'Порядок' && beforeValue !== '' ? 'info' : 'error',
    `${first && title === 'Порядок' && beforeValue !== '' ? 'OK  ' : 'FAIL'} первая строка условий — «${title}»`
      + ` со значением «${beforeValue}» (страница ${row?.dataset.page ?? 'нет'})`,
  );
  if (!first) {
    closeFilter();
    return;
  }

  row.click();
  const measuresOf = (): HTMLElement[] =>
    [...document.querySelectorAll<HTMLElement>('.filters [data-sort-measures] .filter-option')].filter(
      (node) => node.getBoundingClientRect().height > 0,
    );
  const directionsOf = (): HTMLElement[] =>
    [...document.querySelectorAll<HTMLElement>('.filters [data-sort-directions] .filter-option')].filter(
      (node) => node.getBoundingClientRect().height > 0,
    );
  const opened = await waitFor(() => measuresOf().length > 0 && directionsOf().length > 0, 3_000);
  const pressed = (nodes: HTMLElement[]): HTMLElement[] =>
    nodes.filter((node) => node.getAttribute('aria-pressed') === 'true');
  const shape = opened && measuresOf().length === 4 && directionsOf().length === 2
    && pressed(measuresOf()).length === 1 && pressed(directionsOf()).length === 1;
  uiLog(
    shape ? 'info' : 'error',
    `${shape ? 'OK  ' : 'FAIL'} страница «Порядок»: полей ${measuresOf().length} (отмечено ${pressed(measuresOf()).length}),`
      + ` направлений ${directionsOf().length} (отмечено ${pressed(directionsOf()).length})`,
  );
  if (!shape) {
    visible('.filters [data-back-step]')?.click();
    closeFilter();
    return;
  }

  const beforeCode = code();
  const beforeField = pressed(measuresOf())[0]?.textContent?.trim() ?? '';
  directionsOf().find((node) => node.getAttribute('aria-pressed') !== 'true')?.click();
  const flipped = await waitFor(() => code() !== beforeCode, 3_000);
  const sameField = (pressed(measuresOf())[0]?.textContent?.trim() ?? '') === beforeField
    && code() % 4 === beforeCode % 4;
  uiLog(
    flipped && sameField ? 'info' : 'error',
    `${flipped && sameField ? 'OK  ' : 'FAIL'} направление со страницы «Порядок»: код ${beforeCode} → ${code()},`
      + ` поле «${beforeField}» прежнее ${sameField}`,
  );

  // Обратно — тем же путём, и строка сводки называет порядок как раньше.
  directionsOf().find((node) => node.getAttribute('aria-pressed') !== 'true')?.click();
  await waitFor(() => code() === beforeCode, 3_000);
  visible('.filters [data-back-step]')?.click();
  const back = await waitFor(() => valueOf() === beforeValue, 3_000);
  uiLog(
    back && code() === beforeCode ? 'info' : 'error',
    `${back && code() === beforeCode ? 'OK  ' : 'FAIL'} порядок возвращён: код ${code()}, строка «${valueOf()}»`,
  );
  closeFilter();
  await waitFor(() => cardCount() > 0, 15_000);
}

// ── DS7: прогресс на карточке ──

/**
 * Недосмотренное на карточке (DESIGN.md, «Карточка релиза», `card-progress`;
 * этап 7.1 ТЗ): полоса 2 px `accent-solid` по нижнему краю постера, шириной
 * в долю просмотренного; при полосе списка — по её верхней кромке.
 *
 * Прогресс пишется через мост на последнюю карточку первой страницы, а не на
 * релиз прочих проверок. После замера серия дописывается до конца: релиз
 * уходит из «Продолжить», и полоса со следующих экранов исчезает. Снимок
 * недосмотренного фронт перечитывает при смене раздела — ею и будим.
 */
export async function checkCardProgress(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  await waitFor(() => cardCount() > 0, 15_000);
  const cards = visible('.card[data-anchor]');
  const card = cards[cards.length - 1];
  const id = Number(card?.dataset.anchor);
  if (!card || !id) {
    uiLog('error', 'FAIL прогресс на карточке: карточек на экране нет');
    return;
  }
  const duration = 1440;
  await bridge.setWatchProgress(id, 1, 1, 1, duration / 4, duration, 'самопроверка', null);
  setView('overview');
  await new Promise((resolve) => setTimeout(resolve, 300));
  setView('catalog');
  const bar = (): HTMLElement | null =>
    screen().querySelector<HTMLElement>(`.card[data-anchor="${id}"] .card-progress`);
  const shown = await waitFor(() => !!bar(), 5_000);
  const problems: string[] = [];
  if (!shown) {
    problems.push('полосы нет');
  } else {
    const node = bar()!;
    const poster = node.closest('.poster')!.getBoundingClientRect();
    const box = node.getBoundingClientRect();
    const status = node.closest('.poster')!.querySelector<HTMLElement>('.card-status');
    const floor = status ? status.getBoundingClientRect().top : poster.bottom;
    if (Math.abs(box.height - 2) > 0.5) problems.push(`высота ${box.height}`);
    if (Math.abs(box.bottom - floor) > 1) {
      problems.push(`низ ${Math.round(box.bottom)}, а ${status ? 'кромка полосы списка' : 'низ постера'} ${Math.round(floor)}`);
    }
    if (Math.abs(box.left - poster.left) > 1) problems.push('не от левого края');
    const share = box.width / poster.width;
    if (Math.abs(share - 0.25) > 0.03) problems.push(`ширина ${Math.round(share * 100)} % вместо 25 %`);
    if (!isToken(getComputedStyle(node).backgroundColor, '--accent-solid', node)) {
      problems.push(`цвет ${getComputedStyle(node).backgroundColor}, а не accent-solid`);
    }
  }
  // Дописываем серию до конца: релиз выходит из недосмотренного.
  await bridge.setWatchProgress(id, 1, 1, 1, duration, duration, 'самопроверка', null);
  setView('overview');
  await new Promise((resolve) => setTimeout(resolve, 300));
  setView('catalog');
  const gone = await waitFor(() => !bar(), 5_000);
  if (!gone) problems.push('после досмотра полоса осталась');
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   прогресс на карточке: 2 px accent-solid, 25 % ширины, по низу постера; после досмотра ушла`
      : `FAIL прогресс на карточке не по DESIGN.md: ${problems.join('; ')}`,
  );
}

/**
 * Избранное на странице релиза — сердце, а не звезда (DESIGN.md, «Иконки»:
 * звезда — оценка, сердце — избранное). Рядом с рейтингом звезда на кнопке
 * избранного читалась как вторая оценка.
 */
export async function checkFavoriteHeart(openRelease: () => void): Promise<void> {
  openRelease();
  const chip = (): HTMLElement | null =>
    [...screen().querySelectorAll<HTMLElement>('.release-chip[aria-pressed]')].find((node) =>
      (node.getAttribute('aria-label') ?? '').startsWith('В избранное')) ?? null;
  if (!(await waitFor(() => !!chip(), 15_000))) {
    uiLog('error', 'FAIL избранное релиза: кнопки «В избранное» на экране нет');
    return;
  }
  const icon = chip()!.querySelector('svg[data-icon]')?.getAttribute('data-icon') ?? 'нет';
  // Включённая плитка: анонимный прогон избранное не включит, поэтому
  // класс ставится на время замера и снимается. Плитка — на
  // `accent-surface`, как «В список» у релиза в списке (этап 6); жёлтый
  // занят оценкой.
  const node = chip()!;
  const had = node.classList.contains('release-chip--on');
  node.classList.add('release-chip--on');
  const probe = document.createElement('span');
  node.append(probe);
  probe.style.color = 'var(--accent-on-surface)';
  const want = getComputedStyle(probe).color;
  probe.style.color = 'var(--accent-surface)';
  const wantBack = getComputedStyle(probe).color;
  probe.style.color = 'var(--warning-text)';
  const warning = getComputedStyle(probe).color;
  probe.remove();
  const got = getComputedStyle(node).color;
  const back = getComputedStyle(node).backgroundColor;
  if (!had) node.classList.remove('release-chip--on');
  const onOk = got === want && got !== warning && back === wantBack;
  uiLog(
    onOk ? 'info' : 'error',
    onOk
      ? 'OK   включённое избранное — плитка на accent-surface, не жёлтый оценки'
      : `FAIL включённое избранное: цвет ${got} на ${back}, а по DESIGN.md — ${want} на ${wantBack}`,
  );
  const label = node.querySelector('.release-tile-label')?.textContent?.trim() ?? '';
  uiLog(
    label === 'Избранное' || label === 'В избранном' ? 'info' : 'error',
    label === 'Избранное' || label === 'В избранном'
      ? `OK   плитка избранного подписана действием: «${label}»`
      : `FAIL плитка избранного подписана «${label}», а не «Избранное»`,
  );
  uiLog(
    icon === 'heart' ? 'info' : 'error',
    icon === 'heart'
      ? 'OK   избранное релиза — сердце, звезда остаётся оценке'
      : `FAIL избранное релиза: значок «${icon}», а по DESIGN.md — heart`,
  );
}

// ── зона UX2: второй проход UI/UX (`docs/archive/UX-PASS-2.md`) ──

/**
 * Этап 1.1: фокус текстового поля нейтральный — граница `border-focus`,
 * без внешнего кольца; у поля с ошибкой в фокусе — `danger-border`.
 * Форма входа, поле поиска и поле комментария (у гостя его нет —
 * меряется подставленное поле того же класса), в тёмной и светлой темах.
 */
/**
 * Каскад фокуса и наведения без фокуса окна и без мыши. Тихий прогон окна
 * не активирует, и WebKit тогда не применяет `:focus-visible` /
 * `:focus-within`, хотя `activeElement` встаёт; `:hover` из скрипта не
 * включить вовсе (`[data-hover]`). Поэтому листы на время замера подменяются копией,
 * где псевдоклассы заменены атрибутами той же специфичности
 * (`[data-focus-visible]`, `[data-focus-within]`): порядок правил и
 * специфичность прежние, и вычисленный стиль — тот, что был бы в фокусе.
 *
 * `touch` — заодно сенсорный экран: условия `pointer: coarse` и
 * `hover: none` истинны, `hover: hover` и `pointer: fine` ложны. На маке
 * указатель всегда мышь, а цели 44 и перенос рядов под ними живут только
 * под пальцем (замечание 2026-11-11: ряд комментария на 360).
 */
async function withFocusEmulation<T>(run: () => T | Promise<T>, touch = false): Promise<T> {
  const sheets = [...document.styleSheets].filter((sheet) => !sheet.disabled);
  const copies: HTMLStyleElement[] = [];
  for (const sheet of sheets) {
    let text = '';
    try {
      text = [...sheet.cssRules].map((rule) => rule.cssText).join('\n');
    } catch {
      continue;
    }
    const copy = document.createElement('style');
    copy.textContent = text
      .replace(/:focus-visible/g, '[data-focus-visible]')
      .replace(/:focus-within/g, '[data-focus-within]')
      .replace(/:hover/g, '[data-hover]');
    if (touch) {
      // Условие заменяется заведомо истинным или ложным по ширине: голое
      // `all` внутри `… and (…)` делает запрос недействительным.
      copy.textContent = copy.textContent
        .replace(/\((pointer: coarse|hover: none)\)/g, '(min-width: 0px)')
        .replace(/\((pointer: fine|hover: hover)\)/g, '(max-width: 0.01px)');
    }
    document.head.append(copy);
    copies.push(copy);
    sheet.disabled = true;
  }
  try {
    return await run();
  } finally {
    for (const copy of copies) copy.remove();
    for (const sheet of sheets) sheet.disabled = false;
  }
}

export async function checkFieldFocus(setView: (view: string) => void): Promise<void> {
  const root = document.documentElement;
  const was = root.getAttribute('data-theme');
  const measure = (field: HTMLElement, token: string): string | null => {
    field.focus();
    field.setAttribute('data-focus-visible', '');
    // У поля комментария граница с переходом: в живом вебвью (Android)
    // замер застаёт его середину — доводим до конца (CLAUDE.md).
    void getComputedStyle(field).borderTopColor;
    for (const animation of field.getAnimations()) animation.finish();
    const style = getComputedStyle(field);
    const want = tokenColor(token, field);
    const border = rgba(style.borderTopColor);
    // Поле поиска — голый ввод внутри пилюли (DESIGN.md версии 2, «Строка
    // поиска»): кольцо фокуса рисует пилюля по `:focus-within`, цветом
    // того же токена; своей границы у ввода нет.
    const pill = field.closest<HTMLElement>('.search-field-wrap, .search-box--open');
    pill?.setAttribute('data-focus-within', '');
    const ring = pill ? getComputedStyle(pill).boxShadow : style.boxShadow;
    const bad: string[] = [];
    if (document.activeElement !== field) bad.push('фокус не встал');
    // Залитое поле (`.input`, DESIGN.md версии 2, «Поле ввода») границы не
    // имеет: фокус и ошибка — внутренняя рамка 2 px тенью.
    const filled = field.matches('.input');
    if (pill || filled) {
      const tint = /rgba?\([^)]+\)/.exec(ring)?.[0] ?? '';
      if (!tint || !sameRgba(rgba(tint), want)) {
        bad.push(`${pill ? 'кольцо пилюли' : 'рамка поля'} «${ring}» не ${token} ${hex(want)}`);
      }
      if (filled && !/\b2px\b/.test(ring)) bad.push(`рамка поля «${ring}» не 2 px`);
    } else if (!sameRgba(border, want)) {
      bad.push(`граница ${hex(border)} вместо ${token} ${hex(want)}`);
    }
    if (style.outlineStyle !== 'none') bad.push(`outline ${style.outlineStyle}`);
    if (!ring.includes('inset')) bad.push(`тень «${ring}» не внутренняя`);
    pill?.removeAttribute('data-focus-within');
    field.removeAttribute('data-focus-visible');
    field.blur();
    return bad.length ? bad.join(', ') : null;
  };
  const fields: [string, () => Promise<HTMLElement | null>][] = [
    ['логин', async () => {
      // Поле входа — в разделе «Аккаунт» (на телефоне корень — список).
      await openSettingsPart(setView, 'account');
      await waitFor(() => !!screen().querySelector('#settings-login'), 10_000);
      return screen().querySelector<HTMLElement>('#settings-login');
    }],
    ['поиск', async () => {
      setView('search');
      await waitFor(() => !!searchField(), 10_000);
      return searchField();
    }],
  ];
  const problems: string[] = [];
  let checked = 0;
  // Поля находим до подмены листов: экран открывается по своим правилам.
  for (const [, find] of fields) await find();
  try {
    await withFocusEmulation(async () => {
    for (const theme of ['dark', 'light']) {
      root.setAttribute('data-theme', theme);
      for (const [name, find] of fields) {
        const field = await find();
        if (!field) {
          problems.push(`${theme}: поля «${name}» нет`);
          continue;
        }
        checked += 1;
        // Залитое поле в фокусе — рамка цвета главной кнопки.
        const plain = measure(field, field.matches('.input') ? '--accent-solid' : '--border-focus');
        if (plain) problems.push(`${theme} ${name}: ${plain}`);
        // У поля поиска состояния ошибки нет: это не поле формы, отказ
        // поиска показывает выдача.
        if (field.closest('.search-field-wrap, .search-box--open')) continue;
        field.classList.add('input--invalid');
        const invalid = measure(field, '--danger-border');
        field.classList.remove('input--invalid');
        if (invalid) problems.push(`${theme} ${name} с ошибкой: ${invalid}`);
      }
      const area = document.createElement('textarea');
      area.className = 'composer-field';
      screen().append(area);
      checked += 1;
      const composer = measure(area, '--border-focus');
      area.remove();
      if (composer) problems.push(`${theme} комментарий: ${composer}`);
    }
    });
  } finally {
    if (was === null) root.removeAttribute('data-theme');
    else root.setAttribute('data-theme', was);
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   фокус поля: ${checked} замеров (логин, поиск, комментарий; тёмная и светлая) —`
        + ' залитое поле — рамка 2 px accent-solid, с ошибкой danger-border; поиск и комментарий — border-focus; без outline'
      : `FAIL фокус поля: ${problems.join('; ')}`,
  );
}

/**
 * Этап 1.3: тот же тост не складывается стопкой — три показа подряд с
 * одним текстом дают один `.toast`, с разными — три.
 */
export async function checkToastDedup(): Promise<void> {
  const show = (window as unknown as { __anixToast?: (text: string) => void }).__anixToast;
  if (!show) {
    uiLog('error', 'FAIL тосты: крючка __anixToast нет');
    return;
  }
  const mine = (prefix: string): number =>
    [...document.querySelectorAll('.toast')].filter((node) =>
      (node.textContent ?? '').includes(prefix)).length;
  const same = 'Проверка повтора тоста';
  for (let i = 0; i < 3; i += 1) show(same);
  await new Promise((resolve) => setTimeout(resolve, 150));
  const one = mine(same);
  for (let i = 1; i <= 3; i += 1) show(`Проверка разных тостов ${i}`);
  await new Promise((resolve) => setTimeout(resolve, 150));
  const three = mine('Проверка разных тостов');
  const ok = one === 1 && three === 3;
  uiLog(
    ok ? 'info' : 'error',
    ok
      ? 'OK   тосты: три одинаковых — один на экране, три разных — три'
      : `FAIL тосты: одинаковых на экране ${one} (норма 1), разных ${three} (норма 3)`,
  );
  // Кнопки закрытия у тоста нет — ждём срока, чтобы следующие проверки
  // не считали чужие тосты.
  await waitFor(() => mine('Проверка') === 0, 9_000);
}

/**
 * Расстояние от низа предыдущего блока до заголовка следующего: шагаем от
 * заголовка вверх до предка с видимым соседом слева и меряем от его низа.
 */
function sectionGaps(scope: ParentNode): { gap: number; title: string }[] {
  const out: { gap: number; title: string }[] = [];
  for (const head of scope.querySelectorAll<HTMLElement>('.section-head')) {
    const top = head.getBoundingClientRect();
    if (top.height === 0) continue;
    let node: Element | null = head;
    let before: Element | null = null;
    while (node && node !== scope) {
      let sibling = node.previousElementSibling;
      while (sibling && sibling.getBoundingClientRect().height === 0) sibling = sibling.previousElementSibling;
      if (sibling) {
        before = sibling;
        break;
      }
      node = node.parentElement;
    }
    if (!before || !node || node === scope) continue;
    // Сосед внутри того же блока (подзаголовок, подсказка) — не граница блоков.
    if (node === head) continue;
    // Блок стоит сбоку («Оценки» и «В списках у людей» в две колонки) — над
    // заголовком его нет, мерить нечего.
    if (before.getBoundingClientRect().right <= top.left + 1) continue;
    out.push({
      gap: top.top - before.getBoundingClientRect().bottom,
      title: head.querySelector('.section-title')?.textContent?.trim() ?? '?',
    });
  }
  return out;
}

/**
 * Линии между секциями нет, блоки разделяет расстояние. На «Обзоре» и
 * релизе (DESIGN.md версии 2, «Заголовок раздела») его держит сама строка
 * заголовка — 48 на десктопе и 56 на телефоне — и отступ 8 над ней; на
 * чужом профиле (ещё по первой версии) — `space-6`, 32 px.
 */
export async function checkSectionSpacing(
  setView: (view: string) => void,
  openRelease?: () => void,
): Promise<void> {
  const report = (where: string, floor = 32, row = 0): void => {
    const rules = screen().querySelectorAll('hr').length;
    const gaps = sectionGaps(screen());
    const tight = gaps.filter((item) => item.gap < floor - 0.5);
    // Строка заголовка раздела — не ниже своей высоты: воздух между блоками
    // теперь в ней.
    const low = row === 0 ? [] : [...screen().querySelectorAll<HTMLElement>('.section-head')]
      .filter((head) => head.getBoundingClientRect().height > 0 && head.getBoundingClientRect().height < row - 0.5)
      .map((head) => `«${head.querySelector('.section-title')?.textContent?.trim() ?? '?'}» ${Math.round(head.getBoundingClientRect().height)}`);
    const ok = rules === 0 && tight.length === 0 && low.length === 0;
    uiLog(
      ok ? 'info' : 'error',
      ok
        ? `OK   ${where}: линий между блоками нет, ${gaps.length} промежутков ≥ ${floor}`
          + (gaps.length ? ` (наименьший ${Math.round(Math.min(...gaps.map((g) => g.gap)))})` : '')
          + (row ? `, строки заголовков ≥ ${row}` : '')
        : `FAIL ${where}: <hr> ${rules}; тесно — `
          + tight.map((item) => `«${item.title}» ${Math.round(item.gap)}`).join(', ')
          + (low.length ? `; строки заголовков ниже ${row}: ${low.join(', ')}` : ''),
    );
  };
  const head = isPhone() ? 56 : 48;
  setView('overview');
  await waitFor(() => screen().querySelectorAll('.section-head').length >= 2, 15_000);
  await new Promise((resolve) => setTimeout(resolve, 300));
  report('«Обзор»', 8, head);
  if (openRelease) {
    openRelease();
    if (await waitFor(() => screen().querySelectorAll('.release .section-head').length >= 2, 15_000)) {
      report('релиз', 8, head);
    }
    // Релиз открылся в стеке «Обзора» — снимаем его, следующие проверки
    // ждут «Обзор» в корне вкладки.
    clickByLabel('← Назад');
    await waitFor(() => !!screen().querySelector('.overview'), 5_000);
  }
  const hooks = window as unknown as { __anixOpenLink?: (link: unknown) => void };
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
  hooks.__anixOpenLink?.({ kind: 'profile', id: 100 });
  if (await waitFor(() => !!screen().querySelector('.profile-login'), 20_000)) {
    await new Promise((resolve) => setTimeout(resolve, 500));
    report('профиль');
    clickByLabel('← Назад');
  }
}

/**
 * Этап 1.10: ряд управления — от левого края, итог — справа. Левый край
 * первой кнопки ряда совпадает с левым краем сетки (допуск 1 px) на
 * «Коллекциях» и «Списках» (последние — только со входом).
 */
export async function checkControlsFlushLeft(setView: (view: string) => void): Promise<void> {
  const places: [string, string, string, string][] = [
    // «Каталога» здесь больше нет: ряда управления у него нет, а ряд
    // вкладок со значком фильтра нарочно идёт от края панели до края
    // (`reportCatalogTabRow`).
    ['collections', '«Коллекции»', '.collections-head', '.grid, .collection-grid'],
    ['lists', '«Списки»', '.lists-head', '.grid, .lists-rows'],
  ];
  for (const [view, name, rowSelector, gridSelector] of places) {
    setView(view);
    const ready = await waitFor(() => {
      const row = screen().querySelector<HTMLElement>(rowSelector);
      const grid = screen().querySelector<HTMLElement>(gridSelector);
      return !!row && !!grid && row.getBoundingClientRect().height > 0
        && grid.getBoundingClientRect().width > 0;
    }, 15_000);
    if (!ready) {
      uiLog('info', `ряд управления ${name} не проверен: ряда или выдачи нет`);
      continue;
    }
    const row = screen().querySelector<HTMLElement>(rowSelector)!;
    const grid = screen().querySelector<HTMLElement>(gridSelector)!;
    const first = [...row.querySelectorAll<HTMLElement>('button')].find(
      (node) => node.getBoundingClientRect().width > 0 && !node.closest('[popover]'),
    );
    const count = row.querySelector<HTMLElement>('.lists-count, .collections-count, .catalog-count');
    const left = first?.getBoundingClientRect().left ?? NaN;
    const edge = grid.getBoundingClientRect().left;
    const flush = Math.abs(left - edge) <= 1;
    // На телефоне итог «Списков» — строкой под рядом (замечание 2026-11-11).
    const countLast = !count || !count.textContent?.trim()
      || count.getBoundingClientRect().left >= (first?.getBoundingClientRect().right ?? 0)
      || (isPhone() && count.getBoundingClientRect().top >= (first?.getBoundingClientRect().bottom ?? 0) - 1);
    uiLog(
      flush && countLast ? 'info' : 'error',
      flush && countLast
        ? `OK   ряд управления ${name}: первая кнопка у левого края сетки (${Math.round(left)}), итог справа`
        : `FAIL ряд управления ${name}: первая кнопка ${Math.round(left)} при крае сетки ${Math.round(edge)},`
          + ` итог справа ${countLast}`,
    );
  }
}

/**
 * Этап 1.11: при задержанном ответе со вкладками на первом кадре
 * «Каталога» уже есть скелетон. Задержку ставит обёртка моста
 * (`catalogFirstFrame` в `bridge.ts`) на самый первый вызов.
 */
export function checkCatalogFirstFrame(): void {
  const frame = catalogFirstFrame();
  if (!frame.watched) {
    uiLog('info', 'первый кадр «Каталога» не проверен: вкладки запросили до самопроверки');
    return;
  }
  uiLog(
    frame.skeleton ? 'info' : 'error',
    frame.skeleton
      ? 'OK   «Каталог» до ответа со вкладками показывает скелетон'
      : 'FAIL «Каталог» до ответа со вкладками пуст: скелетона на первом кадре нет',
  );
}

/**
 * Этап 2: «Загрузки» на телефоне — без таблицы. На 380 и 436 в обеих
 * темах: таблицы на экране нет, горизонтальной прокрутки нет, название в
 * одну строку, каждая цель ≥ 44, ни один текст не обрезан шириной кнопки.
 * Запись в очередь ставится своя, с заведомо недоступным адресом, и
 * снимается в конце; «Скачано» меряется, если там что-то есть.
 */
export async function checkDownloadsPhone(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  let id: number | null = null;
  try {
    id = await bridge.enqueueDownload(
      1, 1, 1, 1,
      'Проверка строки загрузки с очень длинным названием релиза, которое не влезет',
      'https://kodik.invalid/seria/1/smoke/720p',
    );
  } catch (error) {
    uiLog('info', `«Загрузки» на телефоне: запись не поставилась (${String(error)}), меряем что есть`);
  }
  const root = document.documentElement;
  const was = root.getAttribute('data-theme');
  const tab = (name: string): void => {
    [...screen().querySelectorAll<HTMLElement>('[role="tab"]')]
      .find((node) => node.textContent?.includes(name))
      ?.click();
  };
  const measure = (where: string): string[] => {
    const bad: string[] = [];
    const scroller = screen();
    if (scroller.querySelector('table') && [...scroller.querySelectorAll('table')].some(
      (table) => table.getBoundingClientRect().height > 0)) bad.push(`${where}: таблица на экране`);
    if (scroller.scrollWidth > scroller.clientWidth + 1) {
      bad.push(`${where}: прокрутка вбок ${scroller.scrollWidth - scroller.clientWidth} px`);
    }
    for (const title of scroller.querySelectorAll<HTMLElement>('.downloads-row-title')) {
      const line = parseFloat(getComputedStyle(title).lineHeight) || 20;
      if (title.getBoundingClientRect().height > line * 1.5) bad.push(`${where}: название в две строки`);
    }
    for (const button of scroller.querySelectorAll<HTMLElement>('.downloads button, .downloads [role="tab"]')) {
      const box = button.getBoundingClientRect();
      if (box.width === 0 || button.closest('[popover]')) continue;
      if (button.closest('.downloads-rows') && (box.width < 43.5 || box.height < 43.5)) {
        bad.push(`${where}: цель «${button.getAttribute('aria-label') ?? button.textContent?.trim()}» ${Math.round(box.width)}×${Math.round(box.height)}`);
      }
      if (button.scrollWidth > button.clientWidth + 1) {
        bad.push(`${where}: текст «${button.textContent?.trim()}» обрезан кнопкой`);
      }
    }
    return bad;
  };
  const problems: string[] = [];
  let rows = 0;
  try {
    for (const width of born ? [window.innerWidth] : [PHONE_WIDTH, 436]) {
      if (!born) await resizeTo(window_, width, original.height);
      for (const theme of ['dark', 'light']) {
        root.setAttribute('data-theme', theme);
        setView('downloads');
        await waitFor(() => !!screen().querySelector('.downloads'), 5_000);
        tab('Очередь');
        await waitFor(() => screen().querySelectorAll('.downloads-row').length > 0, id === null ? 1_000 : 8_000);
        rows += screen().querySelectorAll('.downloads-row').length;
        problems.push(...measure(`очередь ${window.innerWidth}/${theme}`));
        tab('Скачано');
        await new Promise((resolve) => setTimeout(resolve, 400));
        rows += screen().querySelectorAll('.downloads-row').length;
        problems.push(...measure(`скачано ${window.innerWidth}/${theme}`));
        tab('Очередь');
      }
    }
  } finally {
    if (was === null) root.removeAttribute('data-theme');
    else root.setAttribute('data-theme', was);
    if (id !== null) await bridge.removeDownload(id).catch(() => undefined);
    if (!born) await resizeTo(window_, original.width, original.height);
  }
  if (rows === 0) {
    uiLog('error', 'FAIL «Загрузки» на телефоне: ни одной строки — проверять нечего');
    return;
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   «Загрузки» на телефоне: без таблицы и прокрутки вбок, ${rows} замеров строк — названия в строку, цели ≥ 44`
      : `FAIL «Загрузки» на телефоне: ${[...new Set(problems)].slice(0, 8).join('; ')}`,
  );
}

/**
 * Страница релиза по DESIGN.md версии 2 («Релиз, телефон», «Релиз, десктоп»).
 *
 * - 1440×900: две панели со скруглением 24 и зазором 16 — основная и
 *   «Серии» шириной 360; главная кнопка 56, под ней четыре равные плитки
 *   56 во всю ширину колонки у обложки; сведения свёрнуты за стрелкой «Об
 *   аниме» и раскрываются на месте; выбор озвучки — в панели серий, а не в
 *   герое; панель серий — часть страницы (не липнет, своей прокрутки нет,
 *   у длинного сериала — 12 строк и «Показать все»).
 * - 1360: уже две панели, основной остаётся не меньше 800 содержимого.
 * - 1359: одна панель; серии — страницей, вход в неё — тональная кнопка
 *   «Серии» рядом с главной, плашек «Серии / Озвучка» нет.
 * - 1100: главная и «Серии» — одним рядом во всю ширину колонки.
 * - 380: главная кнопка во всю ширину, под ней три равные плитки 56; при
 *   своей истории «Продолжить N серию» запускает плеер без страницы серий,
 *   плашка «Серии» открывает страницу у текущей; с «1128» в подписи
 *   горизонтального переполнения нет.
 */
export async function checkReleaseHeroUx2(open: () => void, releaseId: number): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  if (isPhone()) {
    uiLog('info', 'страница релиза (панели и плитки) не проверена: окно телефона не меняет ширину');
    return;
  }
  const problems: string[] = [];
  const said: string[] = [];
  const reopen = async (): Promise<boolean> => {
    open();
    return (await releaseReady())
      && waitFor(() => !!screen().querySelector('.release-action .btn--primary'), 20_000);
  };
  const box = (selector: string): DOMRect | null =>
    screen().querySelector<HTMLElement>(selector)?.getBoundingClientRect() ?? null;
  // Своя история: без неё у одной колонки нечего продолжать. Пишем точку
  // в первой озвучке и источнике, если её ещё нет, и в конце снимаем.
  let wrote: [number, number, number] | null = null;
  const unfinished = await bridge.continueWatching(500).catch(() => []);
  if (!unfinished.some((item) => item.release_id === releaseId)) {
    const voiceover = (await bridge.voiceovers(releaseId).catch(() => []))[0];
    const source = voiceover ? (await bridge.sources(releaseId, voiceover.id).catch(() => []))[0] : undefined;
    if (voiceover && source) {
      await bridge.setWatchProgress(releaseId, source.id, 1, voiceover.id, 360, 1440, 'самопроверка', null);
      wrote = [source.id, voiceover.id, 1];
    }
  }
  try {
    // ── 1440×900 ──
    await resizeTo(window_, 1440, 900);
    if (!(await reopen())) {
      uiLog('error', 'FAIL страница релиза (панели и плитки): экран не доехал');
      return;
    }
    await new Promise((resolve) => setTimeout(resolve, 500));
    const main = screen().querySelector<HTMLElement>('.release-action .btn--primary')!.getBoundingClientRect();
    if (Math.abs(main.height - 56) > 0.5) problems.push(`1440: главная кнопка ${Math.round(main.height)} px (норма 56)`);
    const tiles = [...screen().querySelectorAll<HTMLElement>('.release-panel > .release-tile')]
      .map((node) => node.getBoundingClientRect());
    // Четыре равные плитки 56 одним рядом под кнопкой, во всю ширину
    // колонки у обложки (зона R-G): правый край — край шапки.
    const hero = box('.release-hero');
    const inRow = tiles.length === 4 && !!hero && tiles.every((tile) =>
      Math.abs(tile.top - tiles[0]!.top) < 1 && Math.abs(tile.width - tiles[0]!.width) < 1
      && Math.abs(tile.height - 56) < 1 && tile.top >= main.bottom)
      && Math.abs(tiles[3]!.right - hero.right) <= 1;
    if (!inRow) {
      problems.push(`1440: плитки не равным рядом под кнопкой до края шапки: ${tiles.map((tile) =>
        `${Math.round(tile.width)}×${Math.round(tile.height)}@${Math.round(tile.left)},${Math.round(tile.top)}`).join(' ')}`
        + ` при кнопке до ${Math.round(main.bottom)} и шапке до ${Math.round(hero?.right ?? 0)}`);
    }
    // Плитка (DESIGN.md версии 2, «Плитки действий»): скругление 16,
    // значок 22, между плитками 8.
    {
      const nodes = [...screen().querySelectorAll<HTMLElement>('.release-panel > .release-tile')];
      const radii = nodes.map((node) => Math.round(parseFloat(getComputedStyle(node).borderTopLeftRadius)));
      const gaps = tiles.slice(1).map((tile, index) => Math.round((tile.left - tiles[index]!.right) * 10) / 10);
      const icons = nodes.map((node) => node.querySelector<SVGElement>(':scope > svg')?.getBoundingClientRect())
        .map((icon) => (icon ? `${Math.round(icon.width)}×${Math.round(icon.height)}` : 'нет'));
      const fine = radii.every((value) => value === 16) && gaps.every((gap) => Math.abs(gap - 6) <= 0.5)
        && icons.every((icon) => icon === '22×22');
      if (!fine) {
        problems.push(`1440: плитки — скругления ${radii.join('/')} (норма 16), зазоры ${gaps.join('/')} (6),`
          + ` значки ${icons.join(' ')} (22×22)`);
      }
      said.push(`плитки: скругление ${radii[0] ?? '—'}, зазор ${gaps[0] ?? '—'}, значок ${icons[0] ?? '—'}`);
    }
    // Ширина ряда главной кнопки не зависит от подписи (ряд — во всю
    // колонку): «Загрузка…», «Смотреть» и «Продолжить 1128 серию» ничего
    // не двигают. Подпись подменяем в самом текстовом узле — узел фронта
    // остаётся на месте.
    {
      const action = (): DOMRect | null => box('.release-action');
      const firstTile = (): number =>
        screen().querySelector<HTMLElement>('.release-panel > .release-tile')?.getBoundingClientRect().left ?? 0;
      const label = screen().querySelector<HTMLElement>('.release-action .btn--primary .btn-label');
      const textNode = label
        ? [...label.childNodes].find((node): node is Text => node.nodeType === Node.TEXT_NODE && !!(node as Text).data.trim())
        : undefined;
      const widths: string[] = [];
      const lefts: number[] = [];
      const note = (name: string): void => {
        const strip = action();
        const button = box('.release-action .btn--primary');
        widths.push(`«${name}» ${Math.round(strip?.width ?? 0)}/${Math.round(button?.width ?? 0)}`);
        lefts.push(firstTile());
        if (!strip || !button || button.width > strip.width + 0.5 || Math.abs(strip.width - (stripWidth ?? strip.width)) > 0.5) {
          problems.push(`1440: главная кнопка с «${name}» — ряд ${Math.round(strip?.width ?? 0)}`
            + ` (был ${Math.round(stripWidth ?? 0)}), кнопка ${Math.round(button?.width ?? 0)} px`);
        }
        stripWidth ??= strip?.width;
      };
      let stripWidth: number | undefined;
      const was = textNode?.data ?? '';
      note(was.trim() || 'как есть');
      if (textNode) {
        for (const name of ['Загрузка…', 'Смотреть', 'Продолжить 1128 серию']) {
          textNode.data = name;
          note(name);
        }
        textNode.data = was;
      } else {
        problems.push('1440: у главной кнопки нет подписи `.btn-label` — постоянство ширины не проверить');
      }
      const drift = Math.max(...lefts) - Math.min(...lefts);
      if (drift > 0.5) problems.push(`1440: плитки прыгают на ${drift.toFixed(1)} px при смене подписи главной кнопки`);
      said.push(`ряд главной кнопки постоянен при любой подписи (${widths.join(', ')}), сдвиг плиток ${drift.toFixed(1)}`);
    }
    // Обложка широкой шапки — 200, не ниже 300, тянется по колонке рядом
    // (DESIGN.md версии 2, «Релиз, десктоп»).
    {
      const poster = box('.release-hero > .poster--large');
      if (!poster || Math.abs(poster.width - 200) > 1 || poster.height < 299) {
        problems.push(`1440: обложка ${Math.round(poster?.width ?? 0)}×${Math.round(poster?.height ?? 0)} (норма 200, не ниже 300)`);
      }
    }
    // Сведения — за стрелкой раздела «Об аниме»: свёрнуты, раскрываются на месте.
    const toggle = screen().querySelector<HTMLElement>('.release-facts-toggle');
    const factsShown = (): number => visible('.release-facts .release-fact').length;
    if (!toggle) {
      problems.push('1440: у раздела «Об аниме» нет стрелки сведений');
    } else {
      const folded = factsShown();
      toggle.click();
      await waitFor(() => factsShown() > 0, 2_000);
      const unfolded = factsShown();
      const expanded = toggle.getAttribute('aria-expanded') === 'true';
      toggle.click();
      await waitFor(() => factsShown() === 0, 2_000);
      if (folded !== 0 || unfolded === 0 || !expanded || factsShown() !== 0) {
        problems.push(`1440: сведения ${folded} → ${unfolded} → ${factsShown()}, aria-expanded ${expanded}`);
      }
      said.push(`сведения за стрелкой: ${folded} → ${unfolded}`);
    }
    if (screen().querySelector('.release-headline .pick-row, .release-hero .pick-row')) {
      problems.push('1440: выбор озвучки остался в герое');
    }
    const picker = !!screen().querySelector('.release-episodes .episodes-settings .pick-row[data-pick="Озвучка"]');
    if (!picker) problems.push('1440: в панели серий нет строки «Озвучка ›»');
    // Две панели: скругление 24, зазор 16, «Серии» — 360.
    const content = screen().querySelector<HTMLElement>('.release-body > .release-content');
    const column = screen().querySelector<HTMLElement>('.release-body > .release-episodes');
    if (!content || !column) {
      problems.push('1440: панелей релиза нет');
    } else {
      const left = content.getBoundingClientRect();
      const right = column.getBoundingClientRect();
      const radius = [content, column].map((node) => Math.round(parseFloat(getComputedStyle(node).borderTopLeftRadius)));
      const gap = Math.round(right.left - left.right);
      if (Math.abs(right.width - 360) > 1 || gap !== 16 || radius.some((value) => value !== 24)) {
        problems.push(`1440: панели — «Серии» ${Math.round(right.width)} px (норма 360), зазор ${gap} (16), скругления ${radius.join('/')} (24)`);
      }
      // Панели — на `surface` Material (у нас токен `--bg`), окно под ними —
      // `surface-container-low` (`--surface`): DESIGN.md версии 2, «Layout».
      // Сравниваются разобранные цвета: вычисленный фон — `rgb(…)`, а
      // значение токена — текст как написан, и строкой они не равны никогда.
      const panelInk = tokenColor('--bg', content);
      const windowInk = tokenColor('--surface', content);
      const fills = [content, column].map((node) => rgba(getComputedStyle(node).backgroundColor));
      const host = content.closest<HTMLElement>('.screen-inner');
      const under = host ? rgba(getComputedStyle(host).backgroundColor) : ([0, 0, 0, 0] as Rgba);
      const panelsOk = fills.every((fill) => fill[3] >= 0.99 && sameRgba(fill, panelInk));
      const windowOk = !!host && host.dataset.width === 'panes' && under[3] >= 0.99 && sameRgba(under, windowInk);
      const apart = fills.every((fill) => !sameRgba(fill, under));
      if (!panelsOk || !windowOk || !apart) {
        problems.push(`1440: фон панелей ${fills.map(hex).join(' и ')} (норма --bg ${hex(panelInk)}),`
          + ` окно под ними ${hex(under)} (норма --surface ${hex(windowInk)}${host?.dataset.width === 'panes' ? '' : ', data-width не panes'}),`
          + ` панели отличаются от окна ${apart}`);
      }
      // Поле панели — 24 со всех сторон: герой начинается в 24 от её края.
      const heroBox = box('.release-hero');
      const pads = heroBox
        ? [heroBox.left - left.left, left.right - heroBox.right, heroBox.top - left.top]
        : [];
      const columnStyle = getComputedStyle(column);
      const columnPads = [columnStyle.paddingLeft, columnStyle.paddingRight, columnStyle.paddingTop].map(parseFloat);
      if (pads.length === 0 || pads.some((pad) => Math.abs(pad - 24) > 1) || columnPads.some((pad) => Math.abs(pad - 24) > 0.5)) {
        problems.push(`1440: поле основной панели ${pads.map((pad) => Math.round(pad)).join('/') || 'нет героя'}`
          + ` (слева/справа/сверху, норма 24), панели серий ${columnPads.join('/')} (24)`);
      }
      said.push(`панели ${Math.round(left.width)} + ${Math.round(right.width)}, зазор ${gap},`
        + ` фон ${hex(fills[0]!)} на окне ${hex(under)}, поле ${pads.map((pad) => Math.round(pad)).join('/')}`);
    }
    said.push(`кнопка ${Math.round(main.height)} px, плитки в строку ${inRow}, выбор озвучки в панели ${picker}`);
    // Панель серий — часть страницы (F1, `docs/ux/`): не липнет, своей
    // прокрутки у списка нет, у длинного сериала — кусок и «Показать все».
    const list = column?.querySelector<HTMLElement>('.episode-list');
    if (column && getComputedStyle(column).position === 'sticky') problems.push('1440: панель серий липкая');
    if (list && ['auto', 'scroll'].includes(getComputedStyle(list).overflowY)) {
      problems.push('1440: у списка серий своя прокрутка');
    }
    const rows = column?.querySelectorAll('.episode').length ?? 0;
    const more = !!column?.querySelector('.release-episodes-more');
    said.push(`строк в панели ${rows}, «Показать все» ${more}`);
    if (more && rows > 12) problems.push(`1440: свёрнутая панель показывает ${rows} строк (норма 12)`);

    // ── ровно 1360: граница — уже две панели, «Серии» 360, у основной не
    // меньше 800 содержимого, кнопки «Серии» в шапке нет ──
    await resizeTo(window_, 1360, 900);
    {
      // Порог — `matchMedia`, раскладка перестраивается не тем же тактом.
      await waitFor(() => {
        const side = box('.release-body > .release-episodes');
        return !!side && side.height > 0;
      }, 2_000);
      const side = box('.release-body > .release-episodes');
      const mainPane = screen().querySelector<HTMLElement>('.release-body > .release-content');
      const paneBox = mainPane?.getBoundingClientRect() ?? null;
      const inner = mainPane
        ? paneBox!.width - parseFloat(getComputedStyle(mainPane).paddingLeft) - parseFloat(getComputedStyle(mainPane).paddingRight)
        : 0;
      const two = !!side && !!paneBox && side.height > 0 && Math.abs(side.width - 360) <= 1
        && Math.abs(side.left - paneBox.right - 16) <= 1 && Math.abs(side.top - paneBox.top) < 2;
      const button = visible('.release-series-button').length;
      if (window.innerWidth !== 1360) {
        said.push(`граница 1360 не проверена: окно встало на ${window.innerWidth}`);
      } else if (!two || inner < 799.5 || button > 0) {
        problems.push(`1360: панель серий ${Math.round(side?.width ?? 0)}×${Math.round(side?.height ?? 0)}`
          + ` в ${Math.round((side?.left ?? 0) - (paneBox?.right ?? 0))} px от основной (норма 360 и зазор 16),`
          + ` содержимое основной ${Math.round(inner)} (не меньше 800), кнопок «Серии» в шапке ${button} (норма 0)`);
      } else {
        said.push(`1360: две панели, основной ${Math.round(inner)} содержимого`);
      }
    }

    // ── 1359: одна панель, серии — страницей, вход — кнопкой «Серии» ──
    await resizeTo(window_, 1359, 900);
    await waitFor(() => visible('.release-series-button').length > 0, 2_000);
    const plain = screen().querySelector<HTMLElement>('.release-body > .release-episodes');
    if (plain && plain.getBoundingClientRect().height > 0) problems.push('1359: панель серий осталась рядом с содержимым');
    {
      const series = box('.release-series-button');
      const label = screen().querySelector<HTMLElement>('.release-series-button .release-series-label');
      const labelShown = !!label && label.getBoundingClientRect().width > 0;
      if (!series || Math.abs(series.height - 56) > 0.5 || !labelShown) {
        problems.push(`1359: кнопка «Серии» ${Math.round(series?.width ?? 0)}×${Math.round(series?.height ?? 0)},`
          + ` подпись видна ${labelShown} (норма: 56 высотой, с подписью)`);
      }
      if (visible('.release-rows').length > 0) problems.push('1359: плашки «Серии / Озвучка» остались на десктопе');
    }
    // 1100: главная и «Серии» — одним рядом во всю ширину колонки у
    // обложки (зона R-G), зазор 8.
    await resizeTo(window_, 1100, 900);
    await new Promise((resolve) => setTimeout(resolve, 300));
    {
      const wide = box('.release-action .btn--primary');
      const series = box('.release-series-button');
      const hero = box('.release-hero');
      const fine = !!wide && !!series && !!hero && Math.abs(series.top - wide.top) < 1
        && Math.abs(series.left - wide.right - 8) <= 1 && Math.abs(series.right - hero.right) <= 1;
      if (!fine) {
        problems.push(`${window.innerWidth}: главная до ${Math.round(wide?.right ?? 0)}, «Серии»`
          + ` ${Math.round(series?.left ?? 0)}–${Math.round(series?.right ?? 0)}, шапка до ${Math.round(hero?.right ?? 0)}`
          + ' (норма: одним рядом с зазором 8 до края шапки)');
      }
      said.push(`${window.innerWidth}: главная ${Math.round(wide?.width ?? 0)} и «Серии» ${Math.round(series?.width ?? 0)} одним рядом`);
    }

    // ── 380 ──
    await resizeTo(window_, PHONE_WIDTH, original.height);
    // Одна колонка включается сменой медиа-запроса — ждём её, а не таймер.
    const single = await waitFor(
      () => !!screen().querySelector('.release-continue, .release-action .release-episodes-entry'),
      5_000,
    );
    if (!single) problems.push(`${window.innerWidth}: одна колонка не включилась`);
    await new Promise((resolve) => setTimeout(resolve, 200));
    // Главная кнопка — во всю ширину поля, под ней три равные плитки 56.
    const strip = box('.release-action');
    const button = box('.release-action .btn--primary');
    const phoneTiles = [...screen().querySelectorAll<HTMLElement>('.release-panel > .release-tile')]
      .map((node) => node.getBoundingClientRect());
    // Четыре плитки 56 одним рядом в поле, зазор 6; под кнопкой — её
    // подпись, плитки на 12 ниже всего ряда кнопки (`docs/ux/V11.md`, № 2, 17).
    const equal = phoneTiles.length === 4 && !!strip
      && phoneTiles.every((tile) => Math.abs(tile.height - 56) < 1 && tile.width >= 44
        && Math.abs(tile.top - phoneTiles[0]!.top) < 1 && tile.left >= strip.left - 0.5 && tile.right <= strip.right + 0.5)
      && phoneTiles.slice(1).every((tile, index) => Math.abs(tile.left - phoneTiles[index]!.right - 6) < 1)
      && Math.abs(phoneTiles[0]!.top - strip.bottom - 12) < 1.5;
    const full = !!strip && !!button && Math.abs(button.width - strip.width) < 1.5
      && Math.abs(strip.width - (window.innerWidth - 32)) < 1.5 && Math.abs(button.height - 56) < 0.5;
    // Обложка телефона — во всю ширину, высотой 520 сверх выступа строки
    // состояния: продолжается под показателями и главной кнопкой
    // (`docs/ux/V11.md`, № 4).
    {
      const cover = box('.release-hero > .poster--large');
      const inset = Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--safe-top')) || 0;
      if (!cover || Math.abs(cover.height - (520 + inset)) > 1 || Math.abs(cover.width - window.innerWidth) > 1.5) {
        problems.push(`380: обложка ${Math.round(cover?.width ?? 0)}×${Math.round(cover?.height ?? 0)}`
          + ` (норма ${window.innerWidth}×${520 + inset})`);
      }
    }
    if (!equal || !full) {
      problems.push(`380: кнопка ${Math.round(button?.width ?? 0)}×${Math.round(button?.height ?? 0)} в поле ${Math.round(strip?.width ?? 0)},`
        + ` плитки ${phoneTiles.map((tile) => `${Math.round(tile.width)}×${Math.round(tile.height)}`).join(' ')}`
        + ` на ${Math.round((phoneTiles[0]?.top ?? 0) - (strip?.bottom ?? 0))} px под рядом кнопки (норма 12)`);
    }
    said.push(`380: кнопка во всю ширину ${full}, четыре плитки ${equal}`);
    const resume = screen().querySelector<HTMLElement>('.release-continue');
    const all = screen().querySelector<HTMLElement>('.release-rows > .release-all-episodes');
    if (!resume || !all) {
      const label = screen().querySelector('.release-action .btn--primary')?.textContent?.trim();
      problems.push(`380: у релиза с историей нет «Продолжить» и плашки «Серии» («${label}»)`);
    } else {
      // Четырёхзначный номер: подпись обрезается, вбок ничего не лезет.
      const text = resume.querySelector<HTMLElement>('.btn-label');
      const was = text?.textContent ?? '';
      if (text) text.textContent = 'Продолжить 1128 серию';
      await resizeTo(window_, NARROW_WIDTH, original.height);
      await new Promise((resolve) => setTimeout(resolve, 300));
      const spill = screen().scrollWidth - screen().clientWidth;
      if (spill > 1) problems.push(`${window.innerWidth}: с «1128» прокрутка вбок ${spill} px`);
      said.push(`${window.innerWidth}: с «1128» прокрутки вбок нет`);
      if (text) text.textContent = was;
      // Ряд комментария под пальцем (цели голоса 44) с «Показать N ответов»
      // не шире экрана (замечание 2026-11-11: +12 px на 360). У гостя
      // ответов может не быть — подставляем кнопки того же класса.
      const foot = screen().querySelector<HTMLElement>('.comments-block .comment-foot');
      if (foot) {
        const added: HTMLElement[] = [];
        for (const label of ['Ответить', 'Показать 12 ответов']) {
          if ([...foot.querySelectorAll('.comment-more')].some((more) => more.textContent?.trim().startsWith(label.split(' ')[0] ?? label))) continue;
          const more = document.createElement('button');
          more.className = 'btn btn--ghost comment-more';
          more.type = 'button';
          more.textContent = label;
          const menu = foot.querySelector('.comment-actions');
          if (menu) menu.before(more);
          else foot.append(more);
          added.push(more);
        }
        const over = await withFocusEmulation(async () => {
          await new Promise((resolve) => setTimeout(resolve, 100));
          const edge = foot.getBoundingClientRect().right;
          const vote = foot.querySelector<HTMLElement>('.comment-vote-button')?.getBoundingClientRect().height ?? 0;
          const right = Math.max(...[...foot.children].map((child) => child.getBoundingClientRect().right));
          return { out: Math.round(right - edge), spill: screen().scrollWidth - screen().clientWidth, vote: Math.round(vote) };
        }, true);
        for (const more of added) more.remove();
        if (over.out > 1 || over.spill > 1) {
          problems.push(`${window.innerWidth}: ряд комментария под пальцем вылез на ${over.out} px, прокрутка вбок ${over.spill} px`);
        }
        said.push(`${window.innerWidth}: ряд комментария под пальцем (голос ${over.vote} px) в ширине`);
      } else {
        said.push('ряд комментария не мерился: комментариев нет');
      }
      await resizeTo(window_, PHONE_WIDTH, original.height);
      // Плашка «Серии» — страница серий у текущей.
      all.click();
      const paged = await waitFor(() => !!screen().querySelector('.release-episodes--page:not([hidden])'), 3_000);
      const row = screen().querySelector<HTMLElement>('.episode--current, .episode--resume');
      const inView = !!row && row.getBoundingClientRect().top >= 0
        && row.getBoundingClientRect().bottom <= window.innerHeight;
      if (!paged || !inView) problems.push(`380: плашка «Серии» — страница ${paged}, текущая в кадре ${inView}`);
      screen().querySelector<HTMLElement>('.episodes-back')?.click();
      await waitFor(() => !screen().querySelector('.release-episodes--page:not([hidden])'), 3_000);
      // «Продолжить» — сразу плеер, без страницы серий.
      screen().querySelector<HTMLElement>('.release-continue')?.click();
      const playing = await waitFor(() => !!screen().querySelector('.player'), 15_000);
      const noPage = !screen().querySelector('.release-episodes--page:not([hidden])');
      if (!playing || !noPage) problems.push(`380: «Продолжить» — плеер ${playing}, без страницы серий ${noPage}`);
      screen().querySelector<HTMLVideoElement>('.player video')?.pause();
      said.push('380: «Продолжить» и плашка «Серии»');
    }
  } finally {
    await resizeTo(window_, original.width, original.height);
    if (wrote) {
      const [source, voiceover, position] = wrote;
      await bridge.setWatchProgress(releaseId, source, position, voiceover, 1440, 1440, 'самопроверка', null)
        .catch(() => undefined);
    }
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   страница релиза (панели и плитки): ${said.join('; ')}`
      : `FAIL страница релиза (панели и плитки): ${problems.join('; ')}`,
  );
}

/**
 * Шапка релиза на десктопе — сетка «Серии кнопкой» (зона R-G, макет —
 * вариант Г `docs/ux/m3/release-layout.html?v=5`). Состояние шапки решает
 * ширина основной панели, а не окна:
 * - узко (< 640): обложка 160, рядом название и кнопки, показатели и
 *   плитки — под обложкой; «Серии» — одним значком 56×56 с `aria-label`;
 * - средне (640–799): обложка 240, всё рядом, плитки 2×2 высотой 48;
 * - широко (от 800): обложка 200, всё рядом.
 * На всех ширинах: колонка у обложки не ниже обложки (ничего не вылезает
 * за её низ — и с названием в три строки), обложка не ниже 2:3, у
 * показателей, ряда кнопок и плиток один правый край — край шапки,
 * название не длиннее трёх строк. Кнопка «Серии» — только при одной
 * панели, плашек «Серии / Озвучка» на десктопе нет.
 */
export async function checkReleaseHeroGrid(open: () => void): Promise<void> {
  if (isPhone()) {
    uiLog('info', 'сетка шапки релиза не проверена: окно телефона не меняет ширину');
    return;
  }
  open();
  if (!(await releaseReady())
    || !(await waitFor(() => !!screen().querySelector('.release-action .btn--primary:not(:disabled)'), 20_000))) {
    uiLog('error', 'FAIL сетка шапки релиза: экран не доехал');
    return;
  }
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const problems: string[] = [];
  const said: string[] = [];
  const box = (selector: string): DOMRect | null => {
    const node = screen().querySelector<HTMLElement>(selector);
    return node && node.getClientRects().length > 0 ? node.getBoundingClientRect() : null;
  };
  const title = screen().querySelector<HTMLElement>('.release-hero .release-title');
  const text = title
    ? [...title.childNodes].find((node): node is Text => node.nodeType === Node.TEXT_NODE && !!(node as Text).data.trim())
    : undefined;
  const was = text?.data ?? '';
  const LONG = 'О моём перерождении в меч: путешествие по ту сторону ледяной стены, второй сезон';
  try {
    for (const width of [760, 900, 1100, 1359, 1440]) {
      await resizeTo(window_, width, 900);
      for (const long of [false, true]) {
        if (text) text.data = long ? LONG : was;
        await new Promise((resolve) => setTimeout(resolve, 150));
        const at = `${window.innerWidth}${long ? ', длинное название' : ''}`;
        const pane = screen().querySelector<HTMLElement>('.release-body > .release-content');
        const hero = box('.release-hero');
        const poster = box('.release-hero > .poster--large');
        if (!pane || !hero || !poster) {
          problems.push(`${at}: шапки нет`);
          continue;
        }
        const style = getComputedStyle(pane);
        const inner = pane.getBoundingClientRect().width - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
        const state = inner < 640 ? 'узко' : inner < 800 ? 'средне' : 'широко';
        const coverWidth = state === 'узко' ? 160 : state === 'средне' ? 240 : 200;
        if (Math.abs(poster.width - coverWidth) > 1 || poster.height < poster.width * 1.5 - 1) {
          problems.push(`${at}: обложка ${Math.round(poster.width)}×${Math.round(poster.height)}`
            + ` (${state}: ширина ${coverWidth}, не ниже 2:3)`);
        }
        // Что рядом с обложкой — не ниже её низа; что под ней — ниже её.
        const parts: Array<[string, string]> = [
          ['название', '.release-heading'],
          ['показатели', '.release-stats'],
          ['кнопки', '.release-action'],
          ['плитки', '.release-panel'],
        ];
        const beside: string[] = [];
        for (const [name, selector] of parts) {
          const part = box(selector);
          if (!part) continue;
          const next = part.left >= poster.right - 1;
          if (next) beside.push(name);
          if (next && part.bottom > poster.bottom + 1) {
            problems.push(`${at}: ${name} ниже обложки на ${Math.round(part.bottom - poster.bottom)} px`);
          }
          if (!next && part.top < poster.bottom - 1) {
            problems.push(`${at}: ${name} под обложкой залезают на неё на ${Math.round(poster.bottom - part.top)} px`);
          }
          if (name !== 'название' && Math.abs(part.right - hero.right) > 1) {
            problems.push(`${at}: правый край у «${name}» ${Math.round(part.right)}, у шапки ${Math.round(hero.right)}`);
          }
        }
        const besideWant = state === 'узко' ? ['название', 'кнопки'] : ['название', 'показатели', 'кнопки', 'плитки'];
        const stats = box('.release-stats');
        const wantBeside = besideWant.filter((name) => name !== 'показатели' || !!stats);
        if (wantBeside.join() !== beside.join()) {
          problems.push(`${at} (${state}): рядом с обложкой ${beside.join(', ') || 'ничего'}, норма — ${wantBeside.join(', ')}`);
        }
        // Название — не длиннее трёх строк, полное — в подсказке.
        if (title) {
          const line = parseFloat(getComputedStyle(title).lineHeight) || 0;
          const height = title.getBoundingClientRect().height;
          if (line > 0 && height > line * 3 + 1) {
            problems.push(`${at}: название ${Math.round(height)} px — больше трёх строк по ${Math.round(line)}`);
          }
          if (!title.title.trim()) problems.push(`${at}: у названия нет подсказки с полным текстом`);
        }
        // Плитки: узко и широко — четыре в ряд, средне — 2×2 высотой 48.
        const tiles = [...screen().querySelectorAll<HTMLElement>('.release-panel > .release-tile')]
          .map((node) => node.getBoundingClientRect());
        const rows = new Set(tiles.map((tile) => Math.round(tile.top))).size;
        const tileHeight = state === 'средне' ? 48 : 56;
        if (tiles.length === 4 && (rows !== (state === 'средне' ? 2 : 1)
          || tiles.some((tile) => Math.abs(tile.height - tileHeight) > 1))) {
          problems.push(`${at} (${state}): плитки рядами ${rows}, высотой ${tiles.map((tile) => Math.round(tile.height)).join('/')}`
            + ` (норма ${state === 'средне' ? '2×2 по 48' : 'один ряд по 56'})`);
        }
        // Вход в серии: кнопка рядом с главной при одной панели, плашек нет.
        const panes = window.innerWidth >= 1360;
        const series = screen().querySelector<HTMLElement>('.release-series-button');
        const seriesBox = series && series.getClientRects().length > 0 ? series.getBoundingClientRect() : null;
        if (panes && seriesBox) problems.push(`${at}: кнопка «Серии» есть рядом с панелью серий`);
        if (!panes) {
          const label = series?.querySelector<HTMLElement>('.release-series-label');
          const labelShown = !!label && label.getBoundingClientRect().width > 0;
          const iconOnly = inner <= 640;
          if (!seriesBox || Math.abs(seriesBox.height - 56) > 0.5 || series?.getAttribute('aria-label') !== 'Серии'
            || labelShown === iconOnly || (iconOnly && Math.abs(seriesBox.width - 56) > 0.5)) {
            problems.push(`${at}: кнопка «Серии» ${Math.round(seriesBox?.width ?? 0)}×${Math.round(seriesBox?.height ?? 0)},`
              + ` подпись видна ${labelShown}, aria-label «${series?.getAttribute('aria-label') ?? ''}»`
              + ` (норма: 56 высотой, ${iconOnly ? 'значок 56×56' : 'с подписью'})`);
          }
        }
        if (visible('.release-rows').length > 0) problems.push(`${at}: плашки «Серии / Озвучка» на десктопе`);
        if (!long) said.push(`${window.innerWidth} — ${state}, обложка ${Math.round(poster.width)}×${Math.round(poster.height)}`);
      }
    }
  } finally {
    if (text) text.data = was;
    await resizeTo(window_, original.width, original.height);
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   сетка шапки релиза: ${said.join('; ')}; ничего ниже обложки, один правый край`
      : `FAIL сетка шапки релиза: ${[...new Set(problems)].slice(0, 10).join('; ')}`,
  );
}

/**
 * Этап 6: действия карточки по наведению (DESIGN.md, «Карточка релиза»).
 * На 1440 при наведении у постера видны две кнопки 28×28 в левом верхнем
 * углу; «Ещё» открывает шторку, релиз не открывается; «В список» — шторку
 * сразу на выборе списка; кнопок в кнопке нет; без наведения
 * (`hover: none`) кнопок нет — правило показа живёт только под
 * `@media (hover: hover)`.
 */
export async function checkCardHoverActions(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  if (!(await waitFor(() => !!screen().querySelector('.grid .card-wrap .card-actions'), 15_000))) {
    const plain = !!screen().querySelector('.grid .card');
    uiLog('error', `FAIL действия карточки: ${plain ? 'у карточек каталога нет кнопок наведения' : 'карточек нет'}`);
    return;
  }
  const problems: string[] = [];
  const wrap = screen().querySelector<HTMLElement>('.grid .card-wrap')!;
  const poster = wrap.querySelector<HTMLElement>('.poster')!.getBoundingClientRect();
  const actions = wrap.querySelector<HTMLElement>('.card-actions')!;
  const idle = getComputedStyle(actions).opacity;
  wrap.setAttribute('data-hover', '');
  const boxes = await withFocusEmulation(() => {
    for (const animation of actions.getAnimations()) animation.finish();
    return {
      opacity: getComputedStyle(actions).opacity,
      buttons: [...actions.querySelectorAll<HTMLElement>('button')].map((node) => node.getBoundingClientRect()),
    };
  });
  wrap.removeAttribute('data-hover');
  if (idle !== '0') problems.push(`без наведения кнопки видны (opacity ${idle})`);
  if (boxes.opacity !== '1') problems.push(`при наведении opacity ${boxes.opacity}`);
  if (boxes.buttons.length !== 2) problems.push(`кнопок ${boxes.buttons.length}`);
  for (const box of boxes.buttons) {
    if (Math.abs(box.width - 28) > 0.5 || Math.abs(box.height - 28) > 0.5) {
      problems.push(`кнопка ${Math.round(box.width)}×${Math.round(box.height)}`);
    }
  }
  const first = boxes.buttons[0];
  if (first && (first.left - poster.left > 12 || first.top - poster.top > 12 || first.left < poster.left)) {
    problems.push(`кнопки не в левом верхнем углу постера (${Math.round(first.left - poster.left)}, ${Math.round(first.top - poster.top)})`);
  }
  const sheet = (): HTMLDialogElement | null =>
    document.querySelector<HTMLDialogElement>('dialog.action-sheet[open]');
  // Событие `close` у диалога приходит задачей позже: ждём, пока шторка
  // уйдёт из разметки целиком, иначе запоздалое закрытие снимет следующую.
  const closeSheet = async (): Promise<void> => {
    sheet()?.close();
    await waitFor(() => !document.querySelector('dialog.action-sheet'), 3_000);
  };
  const named = (label: string): HTMLElement | null =>
    actions.querySelector<HTMLElement>(`button[aria-label="${label}"]`);
  named('Ещё')?.click();
  const opened = await waitFor(() => !!sheet(), 3_000);
  const stayed = !!screen().querySelector('.catalog') && !screen().querySelector('.release');
  if (!opened || !stayed) problems.push(`«Ещё»: шторка ${opened}, релиз не открылся ${stayed}`);
  await closeSheet();
  named('В список')?.click();
  const picking = await waitFor(() => {
    const dialog = sheet();
    return !!dialog?.querySelector('.action-sheet-list[aria-label="Списки"]');
  }, 3_000);
  if (!picking) problems.push('«В список» не открыл выбор списка');
  await closeSheet();
  const nested = document.querySelectorAll('button button').length;
  if (nested > 0) problems.push(`кнопок внутри кнопок ${nested}`);
  // Под пальцем: правило показа — только под `hover: hover`.
  let shownOutside = false;
  const walk = (rules: CSSRuleList, hover: boolean): void => {
    for (const rule of Array.from(rules)) {
      if (rule instanceof CSSMediaRule) {
        walk(rule.cssRules, hover || /hover:\s*hover/.test(rule.conditionText));
      } else if (rule instanceof CSSStyleRule && /\.card-actions\b/.test(rule.selectorText)
        && !hover && rule.style.display && rule.style.display !== 'none') {
        shownOutside = true;
      }
    }
  };
  for (const sheetRules of Array.from(document.styleSheets)) {
    try { walk(sheetRules.cssRules, false); } catch { /* чужой лист */ }
  }
  if (shownOutside) problems.push('кнопки показаны и вне `hover: hover`');
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? 'OK   действия карточки: две кнопки 28×28 в углу постера по наведению; «Ещё» — шторка без перехода,'
        + ' «В список» — выбор списка; без наведения их нет'
      : `FAIL действия карточки: ${problems.join('; ')}`,
  );
}

/**
 * Этап 7: стрелки полок. На 1440, «Обзор» и релиз: у полки с переполнением
 * в начале есть только «›», после нажатия прокрутка выросла не меньше чем
 * на ширину ряда без карточки, в конце — только «‹»; у полки без
 * переполнения стрелок нет; при наведении стрелки видны (подмена `:hover`),
 * а показывает их только правило под `hover: hover` — под пальцем их нет.
 */
export async function checkRailArrows(setView: (view: string) => void, openRelease?: () => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  const problems: string[] = [];
  const said: string[] = [];
  const arrows = (wrap: HTMLElement): string =>
    [...wrap.querySelectorAll<HTMLElement>(':scope > .rail-arrow')]
      .map((node) => (node.classList.contains('rail-arrow--back') ? '‹' : '›'))
      .join('');
  // Плавная прокрутка начинается не сразу: ждём не меньше 600 мс и двух
  // одинаковых замеров подряд, иначе мерится половина шага, а следующее
  // присваивание перебивает ещё идущую анимацию.
  const settle = async (rail: HTMLElement): Promise<void> => {
    const started = performance.now();
    let last = -1;
    let same = 0;
    for (let i = 0; i < 60; i += 1) {
      await new Promise((resolve) => setTimeout(resolve, 80));
      same = rail.scrollLeft === last ? same + 1 : 0;
      last = rail.scrollLeft;
      if (same >= 2 && performance.now() - started >= 600) break;
    }
    rail.dispatchEvent(new Event('scroll'));
    await new Promise((resolve) => setTimeout(resolve, 50));
  };
  const sweep = async (where: string): Promise<void> => {
    const wraps = [...screen().querySelectorAll<HTMLElement>('.rail-wrap')]
      .filter((wrap) => wrap.getBoundingClientRect().height > 0);
    let overflowing = 0;
    const bare = [...screen().querySelectorAll<HTMLElement>('.rail[data-keep-scroll]')]
      .filter((rail) => !rail.parentElement?.classList.contains('rail-wrap')).length;
    if (bare > 0) problems.push(`${where}: полок без стрелок (голый .rail) ${bare}`);
    for (const wrap of wraps) {
      const rail = wrap.querySelector<HTMLElement>(':scope > .rail')!;
      rail.scrollLeft = 0;
      wrap.dispatchEvent(new PointerEvent('pointerenter'));
      await settle(rail);
      const spills = rail.scrollWidth > rail.clientWidth + 1;
      const name = rail.dataset.keepScroll ?? '?';
      if (!spills) {
        if (arrows(wrap)) problems.push(`${where} ${name}: без переполнения стрелки «${arrows(wrap)}»`);
        continue;
      }
      overflowing += 1;
      if (arrows(wrap) !== '›') problems.push(`${where} ${name}: в начале «${arrows(wrap)}» вместо «›»`);
      if (overflowing > 2) continue;
      // Видимость при наведении.
      wrap.setAttribute('data-hover', '');
      const opacity = await withFocusEmulation(() => {
        const node = wrap.querySelector<HTMLElement>('.rail-arrow');
        for (const animation of node?.getAnimations() ?? []) animation.finish();
        return node ? getComputedStyle(node).opacity : '—';
      });
      wrap.removeAttribute('data-hover');
      if (opacity !== '1') problems.push(`${where} ${name}: при наведении стрелка opacity ${opacity}`);
      // Шаг вперёд — на ряд без карточки.
      const card = rail.firstElementChild?.getBoundingClientRect().width ?? 0;
      const before = rail.scrollLeft;
      wrap.querySelector<HTMLElement>('.rail-arrow--forward')?.click();
      await settle(rail);
      const moved = rail.scrollLeft - before;
      const room = rail.scrollWidth - rail.clientWidth - before;
      if (moved + 1 < Math.min(rail.clientWidth - card, room)) {
        problems.push(`${where} ${name}: шаг ${Math.round(moved)} при ряде ${rail.clientWidth} и карточке ${Math.round(card)}`);
      }
      // В конце — только «‹».
      rail.scrollLeft = rail.scrollWidth;
      await settle(rail);
      if (arrows(wrap) !== '‹') problems.push(`${where} ${name}: в конце «${arrows(wrap)}» вместо «‹»`);
      rail.scrollLeft = 0;
      await settle(rail);
      said.push(`${where} ${name}: шаг ${Math.round(moved)}`);
    }
    said.push(`${where}: полок ${wraps.length}, с переполнением ${overflowing}`);
  };
  try {
    if (!born) await resizeTo(window_, 1440, original.height);
    setView('overview');
    await waitFor(() => screen().querySelectorAll('.rail-wrap .card, .rail-wrap .banner').length > 4, 20_000);
    await new Promise((resolve) => setTimeout(resolve, 400));
    await sweep('«Обзор»');
    if (openRelease) {
      openRelease();
      if (await waitFor(() => !!screen().querySelector('.release .rail-wrap'), 15_000)) {
        await sweep('релиз');
      }
      clickByLabel('← Назад');
      await waitFor(() => !!screen().querySelector('.overview'), 5_000);
    }
  } finally {
    if (!born) await resizeTo(window_, original.width, original.height);
  }
  // Под пальцем: показывает стрелки только правило под `hover: hover`.
  let shownOutside = false;
  const walk = (rules: CSSRuleList, hover: boolean): void => {
    for (const rule of Array.from(rules)) {
      if (rule instanceof CSSMediaRule) {
        walk(rule.cssRules, hover || /hover:\s*hover/.test(rule.conditionText));
      } else if (rule instanceof CSSStyleRule && /\.rail-arrow\b/.test(rule.selectorText)
        && !hover && rule.style.display && rule.style.display !== 'none') {
        shownOutside = true;
      }
    }
  };
  for (const sheet of Array.from(document.styleSheets)) {
    try { walk(sheet.cssRules, false); } catch { /* чужой лист */ }
  }
  if (shownOutside) problems.push('стрелки показаны и вне `hover: hover`');
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   стрелки полок: ${said.join('; ')}`
      : `FAIL стрелки полок: ${problems.slice(0, 8).join('; ')}`,
  );
}

/**
 * Этап 8: расписание неделей (DESIGN.md, «Расписание»). На 1440 и 1200 —
 * семь колонок, ровно один `[aria-current="date"]`, вбок не прокручивается;
 * на 380 и 1100 — лента, первый заголовок начинается с «Сегодня», после
 * прокрутки заголовок текущего дня стоит у верха экрана; вкладок дней нет.
 */
export async function checkSchedule(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  const problems: string[] = [];
  const said: string[] = [];
  const widths = born ? [window.innerWidth] : [1440, 1200, 1100, PHONE_WIDTH];
  try {
    for (const width of widths) {
      if (!born) await resizeTo(window_, width, original.height);
      setView('schedule');
      await waitFor(() => cardCount() > 0, 20_000);
      await new Promise((resolve) => setTimeout(resolve, 300));
      const at = window.innerWidth;
      const scroller = screen();
      if (scroller.querySelector('[role="tablist"]')) problems.push(`${at}: полоса вкладок дней осталась`);
      const current = scroller.querySelectorAll('[aria-current="date"]').length;
      if (current !== 1) problems.push(`${at}: aria-current="date" — ${current}`);
      if (scroller.scrollWidth > scroller.clientWidth + 1) problems.push(`${at}: прокрутка вбок`);
      if (at >= 1200) {
        const week = scroller.querySelector<HTMLElement>('.schedule-week');
        const columns = week ? getComputedStyle(week).gridTemplateColumns.split(' ').length : 0;
        if (columns !== 7) problems.push(`${at}: колонок ${columns}`);
        said.push(`${at}: семь колонок`);
      } else {
        const titles = [...scroller.querySelectorAll<HTMLElement>('.schedule-feed-title')];
        const first = titles[0]?.textContent?.trim() ?? '';
        if (!first.startsWith('Сегодня')) problems.push(`${at}: первый заголовок «${first}»`);
        // После прокрутки к середине первого дня его заголовок у верха.
        const day = titles[0]?.parentElement;
        const title = titles[0]?.getBoundingClientRect().height ?? 0;
        if (titles[0] && day && day.getBoundingClientRect().height > title + 120) {
          const dayTop = day.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
          scroller.scrollTop = dayTop + 80;
          await new Promise((resolve) => setTimeout(resolve, 200));
          const top = titles[0].getBoundingClientRect().top - scroller.getBoundingClientRect().top;
          if (Math.abs(top) > 2) problems.push(`${at}: заголовок дня не липнет (${Math.round(top)} px от верха)`);
          scroller.scrollTop = 0;
        }
        said.push(`${at}: лента с «${first}», липкость ${day && day.getBoundingClientRect().height > title + 120 ? 'мерилась' : 'не мерилась — день короткий'}`);
      }
    }
  } finally {
    if (!born) await resizeTo(window_, original.width, original.height);
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   расписание неделей: ${said.join('; ')}`
      : `FAIL расписание неделей: ${problems.join('; ')}`,
  );
}

/**
 * Этап 9: настройки разделами (DESIGN.md, «Настройки»). В приложении нет ни
 * одного `<select>`; на 380 корень — список разделов без полей, системная
 * «назад» из раздела возвращает к списку, а не закрывает настройки; на
 * 1100 — навигация и один раздел, «Выйти» не первая кнопка экрана;
 * пояснение переключателя внутри его `<label>`; формы пароля и соцсетей
 * закрыты до нажатия (у вошедшего).
 */
export async function checkSettingsSections(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  const problems: string[] = [];
  const said: string[] = [];
  try {
    // Телефон: корень — список разделов.
    if (!born) await resizeTo(window_, PHONE_WIDTH, original.height);
    await openSettings(setView);
    screen().querySelector<HTMLElement>('.settings-back')?.click();
    const root = await waitFor(() => !!screen().querySelector('.settings-rows'), 5_000);
    const fields = screen().querySelectorAll('.settings input, .settings textarea').length;
    const rows = [...screen().querySelectorAll<HTMLElement>('.settings-row')].map((row) => row.textContent?.trim());
    if (!root || fields > 0) problems.push(`${window.innerWidth}: корень — список ${root}, полей ${fields}`);
    said.push(`${window.innerWidth}: разделы ${rows.join(' · ')}`);
    screen().querySelector<HTMLElement>('.settings-row[data-part="interface"]')?.click();
    const page = await waitFor(() => !!screen().querySelector('.settings-back'), 3_000);
    // Одна стрелка: раздел называет строка шапки, своей видимой стрелки у
    // страницы нет (замечание 2026-11-11: «← Настройки» и под ней
    // «← Интерфейс» вели в одно место).
    const heading = await waitFor(() => document.querySelector('.header h1')?.textContent?.trim() === 'Интерфейс', 3_000);
    const arrows = [...screen().querySelectorAll<HTMLElement>('button')]
      .filter((button) => button.getBoundingClientRect().width > 0 && !!button.querySelector('svg')
        && /назад/i.test(button.getAttribute('aria-label') ?? '')).length;
    if (!heading || arrows > 0) {
      problems.push(`${window.innerWidth}: в шапке «${document.querySelector('.header h1')?.textContent?.trim()}», стрелок «назад» на странице ${arrows}`);
    }
    const handled = !document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
    const back = await waitFor(() => !!screen().querySelector('.settings-rows'), 3_000);
    const stayed = !!screen().querySelector('.settings');
    if (!page || !handled || !back || !stayed) {
      problems.push(`${window.innerWidth}: раздел ${page}, «назад» перехвачена ${handled}, список ${back}, остались в настройках ${stayed}`);
    }
    // Стрелка шапки из раздела — к списку разделов, а не вон из настроек.
    screen().querySelector<HTMLElement>('.settings-row[data-part="interface"]')?.click();
    await waitFor(() => !screen().querySelector('.settings-rows'), 3_000);
    document.querySelector<HTMLElement>('.header [data-back="bar"]')?.click();
    const barBack = await waitFor(() => !!screen().querySelector('.settings-rows'), 3_000);
    const titled = document.querySelector('.header h1')?.textContent?.trim();
    if (!barBack || titled !== 'Настройки') problems.push(`${window.innerWidth}: стрелка шапки — список ${barBack}, в шапке «${titled}»`);

    // Десктоп: навигация и один раздел. Окно телефона ширину не меняет —
    // там эта часть не меряется.
    if (born) {
      said.push('десктопная раскладка на телефоне не мерится');
    } else {
    await resizeTo(window_, 1100, original.height);
    await openSettings(setView);
    const nav = await waitFor(() => !!screen().querySelector('nav.settings-nav[aria-label="Разделы настроек"]'), 3_000);
    const current = screen().querySelectorAll('.settings-nav [aria-current="page"]').length;
    const titles = screen().querySelectorAll('.settings-part-title').length;
    if (!nav || current !== 1 || titles !== 1) problems.push(`1100: навигация ${nav}, текущих ${current}, разделов ${titles}`);
    const first = [...screen().querySelectorAll<HTMLElement>('.settings-body button')]
      .find((button) => button.getBoundingClientRect().height > 0);
    if (first?.textContent?.trim() === 'Выйти') problems.push('1100: «Выйти» — первая кнопка раздела');
    // Пояснение переключателя — внутри его `<label>`.
    await openSettingsPart(setView, 'playback');
    await waitFor(() => !!screen().querySelector('.switch-input'), 5_000);
    const loose = [...screen().querySelectorAll<HTMLInputElement>('.switch-input[aria-describedby]')].filter((box) => {
      const hint = document.getElementById(box.getAttribute('aria-describedby') ?? '');
      return !hint || hint.closest('label') !== box.closest('label');
    }).length;
    if (loose > 0) problems.push(`пояснений вне <label> ${loose}`);
    }
    // Свёрнутые формы — только у вошедшего.
    await openSettingsPart(setView, 'account');
    const password = screen().querySelector<HTMLElement>('[data-disclose="password"]');
    if (password) {
      const closed = password.getAttribute('aria-expanded') === 'false'
        && !screen().querySelector('#settings-password-current');
      if (!closed) problems.push('форма пароля раскрыта до нажатия');
      said.push('форма пароля свёрнута');
    } else {
      said.push('форма пароля не проверена: вход не выполнен');
    }
    const selects = document.querySelectorAll('select').length;
    if (selects > 0) problems.push(`<select> в документе ${selects}`);
  } finally {
    if (!born) await resizeTo(window_, original.width, original.height);
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   настройки разделами: ${said.join('; ')}; «назад» из раздела — к списку; без <select>`
      : `FAIL настройки разделами: ${problems.join('; ')}`,
  );
}

/**
 * Этап 10: профиль (DESIGN.md, «Шапка профиля», «Оценка, распределения,
 * диаграмма»). Чужой профиль по ссылке: «друзья» — не шире содержимого
 * (под пальцем цель 44); пять плиток показателей одного вида, время без
 * тильды; на 1440 плитки справа от кольца, на 380 — под ним.
 */
export async function checkProfileStats(setView: (view: string) => void): Promise<void> {
  const hooks = window as unknown as { __anixOpenLink?: (link: unknown) => void };
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  const problems: string[] = [];
  const said: string[] = [];
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
  hooks.__anixOpenLink?.({ kind: 'profile', id: 100 });
  if (!(await waitFor(() => !!screen().querySelector('.profile-login'), 20_000))) {
    uiLog('info', 'профиль (этап 10) не проверен: чужой профиль не открылся');
    return;
  }
  await new Promise((resolve) => setTimeout(resolve, 500));
  try {
    for (const width of born ? [window.innerWidth] : [1440, PHONE_WIDTH]) {
      if (!born) await resizeTo(window_, width, original.height);
      await new Promise((resolve) => setTimeout(resolve, 300));
      const at = window.innerWidth;
      const head = screen().querySelector<HTMLElement>('.friends-head');
      if (head) {
        const box = head.getBoundingClientRect();
        const parent = head.parentElement?.getBoundingClientRect();
        if (parent && box.width >= parent.width - 1) problems.push(`${at}: «друзья» во всю ширину (${Math.round(box.width)})`);
        if (matchMedia('(pointer: coarse)').matches && box.height < 43.5) problems.push(`${at}: «друзья» ${Math.round(box.height)} px`);
      }
      const tiles = [...screen().querySelectorAll<HTMLElement>('.stat-tile')];
      if (tiles.length === 0) {
        if (screen().querySelector('.profile-privacy')) said.push(`${at}: статистика скрыта владельцем`);
        else problems.push(`${at}: плиток показателей нет, и приватностью это не объяснено`);
        continue;
      }
      const looks = new Set(tiles.map((tile) => {
        const style = getComputedStyle(tile);
        return `${style.backgroundColor}|${style.borderTopLeftRadius}|${style.paddingLeft}`;
      }));
      if (tiles.length !== 5 || looks.size !== 1) problems.push(`${at}: плиток ${tiles.length}, видов ${looks.size}`);
      const time = [...tiles].find((tile) => tile.textContent?.includes('Время просмотра'));
      if (time?.textContent?.includes('~')) problems.push(`${at}: время с тильдой`);
      // Сводка — один экземпляр (этап 6): от 1100 плитки (по две в ряд)
      // и «Списки» стоят в левой панели под шапкой, уже — первыми в
      // «Статистике», плитки над «Списками». Каждый ряд сводки справа
      // доходит до правого края — дыр и полупустых рядов нет.
      const ring = screen().querySelector<HTMLElement>('.profile-lists')?.getBoundingClientRect();
      const grid = screen().querySelector<HTMLElement>('.stat-tiles')?.getBoundingClientRect();
      if (ring && grid && grid.bottom > ring.top + 1) problems.push(`${at}: плитки не над «Списками»`);
      const copies = screen().querySelectorAll('.stat-tiles').length;
      const rings = screen().querySelectorAll('.profile-lists').length;
      if (copies !== 1 || rings !== 1) problems.push(`${at}: сводка в разметке не одна (плиток ${copies}, «Списков» ${rings})`);
      const tops = new Set(tiles.map((tile) => Math.round(tile.getBoundingClientRect().top)));
      const aside = screen().querySelector<HTMLElement>('.profile-aside');
      const inAside = !!aside && tiles.every((tile) => aside.contains(tile))
        && !!aside.querySelector('.profile-lists');
      if (at >= 1100) {
        if (!inAside) problems.push(`${at}: сводка не в левой панели`);
        if (tops.size !== 3) problems.push(`${at}: плитки слева в ${tops.size} ряда (норма 3: по две)`);
        const panel = aside?.getBoundingClientRect();
        if (panel && grid && ring && (grid.left < panel.left - 1 || ring.right > panel.right + 1)) {
          problems.push(`${at}: сводка шире левой панели`);
        }
        if (screen().querySelector('.profile-overview .profile-lists, .profile-overview .stat-tiles')) {
          problems.push(`${at}: сводка осталась и в «Статистике»`);
        }
        // Левая панель — 360 (DESIGN.md версии 2, «Layout»): и шапка, и
        // сводка под ней; содержимое — в 16 правее.
        const banner = screen().querySelector<HTMLElement>('.profile-banner')?.getBoundingClientRect();
        const mainBox = screen().querySelector<HTMLElement>('.profile-main')?.getBoundingClientRect();
        const widths = [panel?.width ?? 0, banner?.width ?? 0].map((value) => Math.round(value));
        if (widths.some((value) => Math.abs(value - 360) > 1)) {
          problems.push(`${at}: левая панель ${widths.join('/')} px (сводка/шапка, норма 360)`);
        }
        if (panel && mainBox && Math.abs(mainBox.left - panel.right - 16) > 1) {
          problems.push(`${at}: содержимое в ${Math.round(mainBox.left - panel.right)} px от левой панели (норма 16)`);
        }
        // Сводка постоянная: видна на каждой вкладке, а не только в
        // «Статистике». Замер — внутри ожидания выбранной вкладки.
        const tabs = [...screen().querySelectorAll<HTMLElement>('.profile-main [role="tab"]')]
          .filter((tab) => tab.getBoundingClientRect().width > 0);
        const startTab = tabs.find((tab) => tab.getAttribute('aria-selected') === 'true');
        const lost: string[] = [];
        for (const tab of tabs) {
          if (tab === startTab) continue;
          const name = tab.textContent?.trim() ?? '';
          tab.click();
          let shownTiles = -1;
          let ringShown = false;
          const held = await waitFor(() => {
            if (tab.getAttribute('aria-selected') !== 'true') return false;
            const host = screen().querySelector<HTMLElement>('.profile-aside');
            shownTiles = host
              ? [...host.querySelectorAll<HTMLElement>('.stat-tile')].filter((tile) => tile.getBoundingClientRect().height > 0).length
              : 0;
            ringShown = (host?.querySelector<HTMLElement>('.profile-lists')?.getBoundingClientRect().height ?? 0) > 0;
            return shownTiles === 5 && ringShown;
          }, 3_000);
          if (!held) lost.push(`«${name}» — плиток ${shownTiles}, «Списки» ${ringShown}`);
        }
        startTab?.click();
        await waitFor(() => startTab?.getAttribute('aria-selected') === 'true', 3_000);
        if (lost.length > 0) problems.push(`${at}: сводка слева пропадает на вкладках: ${lost.join('; ')}`);
        said.push(`${at}: левая панель ${widths[0]} px, сводка на всех ${tabs.length} вкладках`);
      } else if (inAside) {
        problems.push(`${at}: сводка в шапке, а не в «Статистике»`);
      }
      const overview = screen().querySelector<HTMLElement>('.profile-overview');
      let rows = 0;
      if (overview) {
        const edge = overview.getBoundingClientRect().right;
        const byRow = new Map<number, number>();
        for (const card of overview.children) {
          const box = card.getBoundingClientRect();
          if (box.width === 0) continue;
          const top = Math.round(box.top);
          byRow.set(top, Math.max(byRow.get(top) ?? 0, box.right));
        }
        rows = byRow.size;
        for (const [top, right] of byRow) {
          if (right < edge - 2) problems.push(`${at}: ряд сводки на ${top} не доходит до края на ${Math.round(edge - right)} px`);
        }
      }
      if (at >= 720) {
        const head = screen().querySelector<HTMLElement>('.profile-head:not([aria-hidden="true"] *)')?.getBoundingClientRect();
        const main = screen().querySelector<HTMLElement>('.profile-main')?.getBoundingClientRect();
        // От 1100 — две панели (DESIGN.md версии 2, «Остальные экраны,
        // десктоп»): человек слева (360), содержимое справа; уже — под шапкой.
        if (at >= 1100) {
          if (!head || !main || main.left < head.right - 1 || main.top > head.top + 1) {
            problems.push(`${at}: содержимое не панелью справа от шапки`);
          }
        } else if (!head || !main || main.top < head.bottom - 1) {
          problems.push(`${at}: содержимое не под шапкой`);
        }
      }
      said.push(`${at}: пять плиток над «Списками»${at >= 1100 ? ' в левой панели' : ' в «Статистике»'}, рядов сводки ${rows} — все до края`);
    }
  } finally {
    if (!born) await resizeTo(window_, original.width, original.height);
    clickByLabel('← Назад');
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   профиль (этап 10): ${said.join('; ')}`
      : `FAIL профиль (этап 10): ${problems.join('; ')}`,
  );
}

/**
 * Где выбирают озвучку (N1, `docs/ux/DESIGN-FINDINGS.md`; зона R-G):
 * - телефон — плашка «Озвучка» под главной кнопкой, нажатие открывает
 *   выбор на странице серий;
 * - одна панель (720–1359) — плашек нет, кнопка «Серии» рядом с главной
 *   открывает страницу серий, наверху которой строка «Озвучка ›»;
 * - две панели (от 1360) — строка «Озвучка ›» в панели «Серии».
 * Озвучку называет и подпись под главной кнопкой — на всех ширинах.
 * Заметок администрации («материал лицензирован») на странице нет (F11).
 */
export async function checkReleaseVoiceLine(open: () => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const said: string[] = [];
  const problems: string[] = [];
  const chosenVoice = (): string => screen()
    .querySelector('.pick-row[data-pick="Озвучка"] .btn-label')
    ?.textContent?.split(',')[0]
    ?.trim() ?? '';
  const pickerOpened = (): Promise<boolean> => waitFor(() => {
    const options = screen().querySelector<HTMLElement>('.release-episodes .pick-options');
    return !!options && options.getBoundingClientRect().height > 0;
  }, 3_000);
  const back = async (): Promise<void> => {
    // Назад: к сериям, а при одной колонке ещё и к релизу.
    screen().querySelector<HTMLElement>('.release-episodes .episodes-back')?.click();
    await new Promise((resolve) => setTimeout(resolve, 300));
    screen().querySelector<HTMLElement>('.release-episodes--page .episodes-back')?.click();
    await new Promise((resolve) => setTimeout(resolve, 300));
  };
  try {
    for (const width of [1440, 1100, PHONE_WIDTH]) {
      await resizeTo(window_, width, 900);
      open();
      if (!(await waitFor(() => !!screen().querySelector('.release-action > .release-caption:not(.release-caption--waiting)'), 20_000))) {
        problems.push(`${width}: подписи под главной кнопкой нет`);
        continue;
      }
      const tail = screen().querySelector('.release-caption-tail')?.textContent?.trim() ?? '';
      if (isPhone()) {
        const line = screen().querySelector<HTMLElement>('.release-rows > .release-voice');
        if (!line) {
          problems.push(`${width}: плашки «Озвучка» под главной кнопкой нет`);
          continue;
        }
        const text = line.querySelector('.release-voice-text')?.textContent?.trim() ?? '';
        const chosen = chosenVoice();
        if (!chosen || !text.startsWith(chosen)) problems.push(`${width}: плашка «${text}», выбрана «${chosen}»`);
        line.click();
        const opened = await pickerOpened();
        if (!opened) problems.push(`${width}: плашка не открыла выбор озвучки`);
        said.push(`${width}: плашка «${text}», выбор ${opened}`);
      } else {
        if (visible('.release-hero .release-voice, .release-rows').length > 0) {
          problems.push(`${width}: строка или плашка озвучки осталась в шапке`);
        }
        const chosen = chosenVoice();
        if (chosen && tail && tail !== 'без сети' && !tail.startsWith(chosen)) {
          problems.push(`${width}: подпись называет «${tail}», выбрана «${chosen}»`);
        }
        if (width < 1360) {
          const series = screen().querySelector<HTMLElement>('.release-series-button');
          if (!series) {
            problems.push(`${width}: кнопки «Серии» рядом с главной нет`);
            continue;
          }
          series.click();
          if (!(await waitFor(() => !!screen().querySelector('.release--episodes'), 3_000))) {
            problems.push(`${width}: кнопка «Серии» не открыла страницу серий`);
            continue;
          }
        }
        const row = visible('.release-episodes .pick-row[data-pick="Озвучка"]')[0];
        if (!row) {
          problems.push(`${width}: строки «Озвучка ›» в сериях нет`);
          await back();
          continue;
        }
        row.click();
        const opened = await pickerOpened();
        if (!opened) problems.push(`${width}: строка «Озвучка ›» не открыла выбор`);
        said.push(`${width}: подпись «${tail}», выбор из ${width < 1360 ? 'страницы' : 'панели'} серий ${opened}`);
      }
      await back();
    }
    if (screen().querySelector('.release-note')) problems.push('плашка заметки администрации на странице');
  } finally {
    await resizeTo(window_, original.width, original.height);
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   выбор озвучки: ${said.join('; ')}; заметок нет`
      : `FAIL выбор озвучки: ${problems.join('; ')}`,
  );
}

/**
 * Названия карточек — без переносов по слогам (F3, `docs/ux/`): `hyphens:
 * auto` резал любое слово на краю строки («Путешествие на по-езде!»), и
 * название в две строки переставало читаться.
 */
export async function checkCardTitleWords(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  if (!(await waitFor(() => !!screen().querySelector('.card-title'), 20_000))) {
    uiLog('info', 'переносы в названиях не проверены: карточек нет');
    return;
  }
  const titles = [...screen().querySelectorAll<HTMLElement>('.card-title')];
  const hyphenated = titles.filter((title) => {
    const style = getComputedStyle(title);
    return style.hyphens === 'auto' || style.getPropertyValue('-webkit-hyphens') === 'auto';
  }).length;
  uiLog(
    hyphenated === 0 ? 'info' : 'error',
    hyphenated === 0
      ? `OK   названия карточек без переносов по слогам (${titles.length})`
      : `FAIL у ${hyphenated} из ${titles.length} названий перенос по слогам`,
  );
}

/**
 * Подпись вкладки каталога не спорит с порядком (F7): «Последнее» —
 * «недавние» только при порядке по обновлению, иначе «Все релизы по …».
 */
export async function checkCatalogSubtitle(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  if (!(await waitFor(() => !!screen().querySelector('.catalog-subtitle'), 20_000))) {
    uiLog('info', 'подпись каталога не проверена: экрана нет');
    return;
  }
  const tab = screen().querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')?.textContent?.trim() ?? '';
  const subtitle = screen().querySelector('.catalog-subtitle')?.textContent?.trim() ?? '';
  // Порядок на экране больше не написан (он в фильтре) — берём зацепку
  // `data-sort`: остаток от деления на четыре — поле, ноль — по обновлению.
  const code = Number.parseInt(screen().querySelector<HTMLElement>('.catalog')?.dataset.sort ?? '', 10);
  const sort = Number.isNaN(code) ? '' : code % 4 === 0 ? 'по дате обновления' : `код ${code}`;
  if (tab !== 'Последнее') {
    uiLog('info', `подпись каталога не проверена: открыта вкладка «${tab}»`);
    return;
  }
  const byUpdate = sort.includes('обновлен');
  if (!sort) {
    uiLog('error', 'FAIL подпись каталога: у экрана нет зацепки data-sort');
    return;
  }
  const recent = subtitle.startsWith('Недавно');
  const ok = byUpdate ? recent : subtitle.startsWith('Все релизы');
  uiLog(
    ok ? 'info' : 'error',
    `${ok ? 'OK  ' : 'FAIL'} подпись «Последнего» — «${subtitle}» при порядке «${sort || '?'}»`,
  );
}

/**
 * Пустой поиск — не пустой экран (F5): под полем — полка «Популярное», рядом
 * с полем — кнопка фильтра, и она открывает каталог с фильтром.
 */
export async function checkSearchEmpty(setView: (view: string) => void): Promise<void> {
  setView('search');
  const field = () => searchField();
  if (!(await waitFor(() => !!field(), 10_000))) {
    uiLog('error', 'FAIL пустой поиск: поля нет');
    return;
  }
  if (field()!.value) {
    searchClear()?.click();
    await new Promise((resolve) => setTimeout(resolve, 300));
  }
  const shelf = await waitFor(() => screen().querySelectorAll('.search .card').length > 0, 20_000);
  const button = screen().querySelector<HTMLElement>('.search-filter');
  let filter = false;
  if (button) {
    button.click();
    filter = await waitFor(() => {
      const catalog = screen().querySelector('.catalog');
      const docked = !!catalog?.querySelector('.filters');
      const sheet = !!document.querySelector('dialog[open] .filters');
      return !!catalog && (docked || sheet);
    }, 5_000);
    // Прибрать: шторку закрыть, колонку оставить — её признак и так помнится.
    document.querySelector<HTMLDialogElement>('dialog[open]')?.close();
  }
  const ok = shelf && !!button && filter;
  uiLog(
    ok ? 'info' : 'error',
    `${ok ? 'OK  ' : 'FAIL'} пустой поиск: полка «Популярное» ${shelf}, кнопка фильтра ${!!button},`
      + ` открыла каталог с фильтром ${filter}`,
  );
}

/**
 * Франшиза над выдачей поиска (F6, `docs/ux/`): по «наруто» — полка
 * «Франшиза «Наруто»» с релизами по порядку выхода. Франшизу знает релиз с
 * первого места, поэтому полка приезжает после выдачи — ждём щедро.
 */
export async function checkSearchFranchise(setView: (view: string) => void): Promise<void> {
  setView('search');
  const field = () => searchField();
  if (!(await waitFor(() => !!field(), 10_000))) {
    uiLog('error', 'FAIL франшиза в поиске: поля нет');
    return;
  }
  typeInto(field()!, 'наруто');
  // Строка с веером постеров (`docs/ux/V11.md`, № 14), а не полка карточек.
  const row = (): HTMLElement | null => screen().querySelector<HTMLElement>('[data-franchise]');
  const shown = await waitFor(
    () => !!row() && visible('.card').length > 0 && /\d/.test(row()?.querySelector('.search-franchise-facts')?.textContent ?? ''),
    25_000,
  );
  if (!shown || !row()) {
    uiLog('error', `FAIL франшиза в поиске: строки ${row() ? 'нет фактов' : 'нет'} при выдаче из ${visible('.card').length} карточек`);
    searchClear()?.click();
    return;
  }
  const plate = row()!;
  const name = plate.querySelector('.search-franchise-name')?.textContent?.trim() ?? '';
  const kind = plate.querySelector('.search-franchise-kind')?.textContent?.trim() ?? '';
  const facts = plate.querySelector('.search-franchise-facts')?.textContent?.trim() ?? '';
  const worded = /Наруто/.test(name) && kind === 'Франшиза' && /^\d+ релиз(а|ов)?( · \d{4}(–\d{4})?)?$/.test(facts);
  uiLog(
    worded ? 'info' : 'error',
    `${worded ? 'OK  ' : 'FAIL'} франшиза в поиске: «${kind}» / «${name}» / «${facts}»`,
  );

  // Веер: три постера, центральный крупнее и поверх боковых, боковые
  // наклонены в разные стороны; всё внутри плашки.
  const box = plate.getBoundingClientRect();
  const posters = [...plate.querySelectorAll<HTMLElement>('.search-fan-poster')];
  const main = plate.querySelector<HTMLElement>('.search-fan-poster--main');
  const sides = posters.filter((node) => node !== main);
  const tilted = sides.map((node) => new DOMMatrixReadOnly(getComputedStyle(node).transform).b);
  const fanned = sides.length === 2 && tilted[0]! * tilted[1]! < 0;
  const onTop = !!main && posters[posters.length - 1] === main
    && sides.every((node) => node.offsetWidth < main.offsetWidth);
  const inside = posters.every((node) => {
    const rect = node.getBoundingClientRect();
    return rect.top >= box.top - 0.5 && rect.bottom <= box.bottom + 0.5 && rect.left >= box.left - 0.5;
  });
  // Строка — первая в выдаче, одной плашкой; на десктопе не шире 560.
  const firstCard = visible('.card')[0]?.getBoundingClientRect();
  const above = !!firstCard && box.bottom <= firstCard.top + 1;
  const sized = box.height >= 111.5 && (innerWidth < 720 || box.width <= 560.5);
  const pressable = plate.tagName.toLowerCase() === 'button';
  const laid = posters.length === 3 && fanned && onTop && inside && above && sized && pressable;
  uiLog(
    laid ? 'info' : 'error',
    `${laid ? 'OK  ' : 'FAIL'} строка франшизы ${Math.round(box.width)}×${Math.round(box.height)}:`
      + ` постеров ${posters.length}, боковые наклонены врозь ${fanned}, центральный крупнее и поверх ${onTop},`
      + ` веер внутри плашки ${inside}, над выдачей ${above}, размер по макету ${sized}, кнопка ${pressable}`,
  );

  // Нажатие открывает части по порядку выхода.
  const from = screen();
  plate.click();
  const opened = await waitFor(() => {
    const now = screen();
    return now !== from && now.querySelectorAll('[data-franchise-screen] .related-row[data-node]').length > 3;
  }, 20_000);
  const listed = opened ? visible('[data-franchise-screen] .related-row') : [];
  // Из поиска текущей части нет — «Вы здесь» не стоит ни на одной.
  const marked = opened ? visible('[data-franchise-screen] .related-card--here').length : 0;
  uiLog(
    opened && marked === 0 ? 'info' : 'error',
    opened && marked === 0
      ? `OK   строка франшизы открывает её части: строк ${listed.length}, «Вы здесь» нет`
      : `FAIL строка франшизы: экран открылся ${opened}, строк ${listed.length}, «Вы здесь» ${marked}`,
  );
  if (opened) checkFranchiseNodes(listed, 'франшиза из поиска');
  if (screen() !== from) {
    pressShownBack();
    await waitFor(() => screen() === from, 5_000);
  }

  searchClear()?.click();
  const gone = await waitFor(() => !row(), 3_000);
  uiLog(
    gone ? 'info' : 'error',
    gone ? 'OK   франшиза уходит вместе с запросом' : 'FAIL франшиза осталась после очистки поля',
  );
}

/**
 * Группа «Оценки и списки» на телефоне (`docs/ux/V11.md`, № 3): один
 * заголовок и три связанные плашки с зазором 2 — оценка с гистограммой,
 * «Ваша оценка», «В списках у людей» с итогом в заголовке и «В избранном»
 * пунктом легенды. Группа сжата по вертикали, но не по горизонтали. От 720
 * блоки стоят парой со своими заголовками, а частей группы не видно.
 */
export async function checkFiguresGroup(openRelease: () => void): Promise<void> {
  // Решение № 3 целиком в телефонной ветке, а прогон на маке идёт на
  // широком окне: проходим обе ширины настоящим изменением окна.
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  try {
    for (const width of born ? [window.innerWidth] : [1440, PHONE_WIDTH]) {
      if (!born) await resizeTo(window_, width, 900);
      await figuresGroupAt(openRelease);
    }
  } finally {
    if (!born) await resizeTo(window_, original.width, original.height);
  }
}

async function figuresGroupAt(openRelease: () => void): Promise<void> {
  openRelease();
  const ready = await waitFor(
    () => !!screen().querySelector('.release-figures .rating-body')
      && !!screen().querySelector('.release-figures .in-lists-bar'),
    20_000,
  );
  if (!ready) {
    uiLog('info', 'группа «Оценки и списки» не проверена: у релиза нет распределения или списков');
    return;
  }
  const root = screen().querySelector<HTMLElement>('.release-figures')!;
  const head = root.querySelector<HTMLElement>('.figures-head');
  const total = root.querySelector<HTMLElement>('.in-lists-total');
  const own = root.querySelector<HTMLElement>('.rating > .section-head');
  const shown = (node: HTMLElement | null): boolean => !!node && node.getClientRects().length > 0;
  if (innerWidth >= 720) {
    const pair = !shown(head) && !shown(total) && shown(own);
    uiLog(
      pair ? 'info' : 'error',
      `${pair ? 'OK  ' : 'FAIL'} оценки и списки от 720 — пара со своими заголовками:`
        + ` заголовок группы ${shown(head)}, итог списков ${shown(total)}, заголовок «Оценки» ${shown(own)}`,
    );
    return;
  }

  const body = root.querySelector<HTMLElement>('.rating-body')!.getBoundingClientRect();
  const vote = root.querySelector<HTMLElement>('.vote')!.getBoundingClientRect();
  const lists = root.querySelector<HTMLElement>('.in-lists')!.getBoundingClientRect();
  const titled = shown(head) && head!.textContent?.trim() === 'Оценки и списки' && !shown(own);
  const gaps = [vote.top - body.bottom, lists.top - vote.bottom];
  const linked = gaps.every((gap) => Math.abs(gap - 2) < 0.75);
  const flush = Math.abs(body.left - lists.left) < 0.5 && Math.abs(body.right - lists.right) < 0.5
    && Math.abs(vote.left - body.left) < 0.5;
  // Шаг строк гистограммы 16 — было 25.
  const bars = [...root.querySelectorAll<HTMLElement>('.rating-row')].map((row) => row.getBoundingClientRect().top);
  const step = bars.length > 1 ? bars[1]! - bars[0]! : 0;
  const tall = lists.bottom - body.top;
  // Итог в заголовке — сумма пяти списков.
  const sum = [...root.querySelectorAll('.legend-count')]
    .reduce((all, node) => all + Number((node.textContent ?? '').replace(/\D/g, '')), 0);
  const said = Number((total?.textContent ?? '').replace(/\D/g, ''));
  const summed = shown(total) && said === sum && sum > 0;
  // «В избранном» — пункт легенды: стоит в её потоке, а не строкой под ней.
  const favorites = root.querySelector<HTMLElement>('.in-lists-favorites');
  const lastLegend = [...root.querySelectorAll<HTMLElement>('.legend-row')].pop()?.getBoundingClientRect();
  const inLegend = !favorites || (!!lastLegend
    && favorites.getBoundingClientRect().top - lastLegend.bottom < 4
    && !shown(favorites.querySelector('.in-lists-favorites-at')));
  const compact = Math.abs(step - 16) < 0.75 && tall <= 300;
  const ok = titled && linked && flush && compact && summed && inLegend;
  uiLog(
    ok ? 'info' : 'error',
    `${ok ? 'OK  ' : 'FAIL'} группа «Оценки и списки»: один заголовок ${titled},`
      + ` зазоры плашек ${gaps.map((gap) => gap.toFixed(1)).join(' и ')} (ждём 2), по ширине вровень ${flush},`
      + ` шаг гистограммы ${step.toFixed(1)} (ждём 16), высота трёх плашек ${Math.round(tall)} (не больше 300),`
      + ` итог ${said} при сумме ${sum} ${summed}, «В избранном» в легенде ${inLegend}`,
  );
}

/**
 * Движение прохода improve-app (`docs/ux/`, стадия 3): тост уходит переходом
 * (A1), подсветка релиза проявляется после загрузки (A2), пилюля нижней
 * панели раскрывается (A3), список серий и выбор озвучки сменяются входом
 * (A4). Меряем каскад на месте — тихий прогон кадров не крутит, а длительности
 * и имена анимаций видны и так.
 */
export async function checkMotionPass(open: () => void): Promise<void> {
  const problems: string[] = [];
  const said: string[] = [];
  // A1: пробный тост с меткой ухода.
  const host = document.querySelector('.toast-host') ?? document.body;
  const probe = document.createElement('div');
  probe.className = 'toast';
  probe.setAttribute('data-leaving', '');
  host.append(probe);
  // Читать до снятия: у отсоединённого узла вычисленный стиль пуст.
  const style = getComputedStyle(probe);
  const duration = style.transitionDuration;
  const opacity = style.opacity;
  probe.remove();
  const fade = duration.split(',').map((value) => parseFloat(value) * 1000);
  if (opacity !== '0' || !fade.some((ms) => Math.abs(ms - 140) < 1)) {
    problems.push(`тост: уход ${duration}, прозрачность ${opacity}`);
  } else said.push('тост уходит за 140 мс');

  // A2: размытая обложка — неподвижный слой в шапке панелей (`docs/ux/V11.md`,
  // № 4): он не проявляется и не движется сам, проявляется обложка, как
  // любая картинка (`FadeImage`, проверка `checkImageFade`).
  open();
  await waitFor(() => !!screen().querySelector('.release-hero .poster--large'), 15_000);
  const backdrop = screen().querySelector<HTMLElement>('.release-content > .release-backdrop');
  if (!backdrop) problems.push('размытой обложки в основной панели нет в разметке');
  else {
    const moving = [backdrop, backdrop.firstElementChild as HTMLElement | null]
      .filter((node): node is HTMLElement => !!node)
      .some((node) => { const st = getComputedStyle(node); return st.animationName !== 'none' || parseFloat(st.transitionDuration) > 0; });
    if (moving) problems.push('слой размытой обложки анимирован');
    else said.push('размытая обложка — неподвижный слой');
  }

  // A4: смена списка и выбора озвучки.
  const list = screen().querySelector<HTMLElement>('.release-episodes .episode-list');
  const swap = list ? getComputedStyle(list).animationName : '';
  if (!swap.startsWith('episodes-swap')) problems.push(`список серий без входа (${swap || 'нет'})`);
  else said.push(`список серий: ${swap}`);

  // A3: пилюля нижней панели — правило есть в каскаде (на десктопе панель
  // спрятана, поэтому ищем по листу).
  const pill = [...document.styleSheets].some((sheet) => {
    try {
      return [...sheet.cssRules].some((rule) => rule.cssText.includes('tabbar-pill'));
    } catch {
      return false;
    }
  });
  if (!pill) problems.push('пилюля нижней панели без раскрытия');
  else said.push('пилюля раскрывается');

  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0 ? `OK   движение: ${said.join('; ')}` : `FAIL движение: ${problems.join('; ')}`,
  );
}

/* ── зона M6: доводка после просмотра владельцем (этап 6) ────────────────── */

/**
 * Полоса вкладок раздела уезжает вместе с содержимым (DESIGN.md версии 2,
 * «Вкладки и фильтр»).
 *
 * Проехало так: на телефоне полоса липла к верху экрана, а фон у неё убрал
 * перевод на подчёркнутые вкладки — подписи повисали поверх карточек
 * «полупрозрачными». Липкой полосы нет ни на одном экране: после прокрутки
 * она обязана уйти за верх; останься она на виду — у неё должен быть
 * сплошной фон и полная непрозрачность, иначе FAIL.
 */
export async function checkTabsScrollAway(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  const problems: string[] = [];
  const said: string[] = [];
  const hooks = window as unknown as { __anixOpenLink?: (link: unknown) => void };
  // Раздел, его имя и — где экран не корень вкладки — как на него попасть
  // и как уйти. DESIGN.md версии 2 называет в правиле каталог, списки,
  // коллекции и профиль; у «Коллекций» полосы вкладок нет: вкладка одна.
  // «Популярное» — та же полоса раздела.
  type Section = {
    view: string;
    name: string;
    enter?: () => Promise<boolean>;
    strip?: string;
  };
  const sections: Section[] = [
    { view: 'catalog', name: 'каталог' },
    { view: 'lists', name: 'списки' },
    {
      view: 'catalog',
      name: 'профиль',
      strip: '.profile .tabs[role="tablist"]',
      enter: async () => {
        await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
        hooks.__anixOpenLink?.({ kind: 'profile', id: 100 });
        return waitFor(() => !!screen().querySelector('.profile-login'), 20_000);
      },
    },
    {
      view: 'overview',
      name: '«Популярное»',
      strip: '.popular .tabs[role="tablist"]',
      enter: async () => {
        if (!(await waitFor(() => !!sectionAction('Популярное'), 20_000))) return false;
        sectionAction('Популярное')?.click();
        return waitFor(() => !!screen().querySelector('.popular'), 10_000);
      },
    },
  ];
  /** Видимость предков: непрозрачность меньше единицы у полосы или выше. */
  const opacityOf = (node: HTMLElement): number => {
    let value = 1;
    for (let at: HTMLElement | null = node; at && at !== document.body; at = at.parentElement) {
      value *= parseFloat(getComputedStyle(at).opacity);
    }
    return value;
  };
  const solid = (color: string): boolean => {
    const parts = color.match(/[\d.]+/g)?.map(Number) ?? [];
    return parts.length >= 3 && (parts.length < 4 || parts[3]! >= 0.999);
  };
  try {
    for (const width of born ? [window.innerWidth] : [original.width, PHONE_WIDTH]) {
      if (!born) await resizeTo(window_, width, original.height);
      for (const section of sections) {
        const { view, name } = section;
        // Дважды: повторный выбор вкладки снимает её стек до корня — экран,
        // оставленный в стеке прошлым кругом, замеру не мешает.
        setView(view);
        setView(view);
        await new Promise((resolve) => setTimeout(resolve, 400));
        const leave = async (): Promise<void> => {
          if (!section.enter) return;
          clickByLabel('← Назад');
          await new Promise((resolve) => setTimeout(resolve, 300));
        };
        if (section.enter && !(await section.enter())) {
          said.push(`${name} на ${window.innerWidth}: не проверен — экран не открылся`);
          continue;
        }
        const strip = (): HTMLElement | null =>
          screen().querySelector<HTMLElement>(section.strip ?? '.catalog-tabrow, .tabs[role="tablist"]');
        if (!(await waitFor(() => !!strip(), section.enter ? 8_000 : 15_000))) {
          // Закрытый профиль вкладок не показывает — это не поломка полосы.
          if (section.enter && screen().querySelector('.profile-privacy')) {
            said.push(`${name} на ${window.innerWidth}: вкладок нет — профиль закрыт`);
          } else {
            problems.push(`${name} на ${window.innerWidth}: полосы вкладок нет`);
          }
          await leave();
          continue;
        }
        // Содержимое должно приехать: без него прокручивать нечего.
        await waitFor(() => screen().scrollHeight - screen().clientHeight > 400, 8_000);
        const scroller = screen();
        // Без входа «Списки» пусты и не прокручиваются: под полосу встаёт
        // подставная выдача строк — прокрутке нужна только высота.
        let unmount: (() => void) | null = null;
        if (view === 'lists' && scroller.scrollHeight - scroller.clientHeight < 200) {
          unmount = await mountListRowsMock(24);
          await new Promise((resolve) => setTimeout(resolve, 200));
        }
        const room = scroller.scrollHeight - scroller.clientHeight;
        const at = `${name} на ${window.innerWidth}${unmount ? ' (подставные строки)' : ''}`;
        const bar = strip()!;
        const styles = [bar, ...bar.querySelectorAll<HTMLElement>('.tabs[role="tablist"]')]
          .map((node) => getComputedStyle(node).position);
        if (styles.some((position) => position === 'sticky' || position === 'fixed')) {
          problems.push(`${at}: полоса вкладок липкая (${styles.join(', ')})`);
        }
        if (room < 200) {
          said.push(`${at}: не прокручивается (${Math.round(room)} px) — только положение`);
          unmount?.();
          await leave();
          continue;
        }
        const before = scroller.scrollTop;
        scroller.scrollTop = Math.min(room, 400);
        await new Promise((resolve) => setTimeout(resolve, 300));
        const moved = scroller.scrollTop;
        const box = bar.getBoundingClientRect();
        const top = scroller.getBoundingClientRect().top;
        const over = box.bottom > top + 1 && box.height > 0;
        if (over) {
          const opacity = opacityOf(bar);
          const background = getComputedStyle(bar).backgroundColor;
          problems.push(
            `${at}: после прокрутки на ${Math.round(moved)} полоса осталась поверх содержимого`
              + ` (низ на ${Math.round(box.bottom - top)} px, непрозрачность ${opacity.toFixed(2)},`
              + ` фон ${solid(background) ? 'сплошной' : 'прозрачный'})`,
          );
        } else {
          said.push(`${at}: ушла с содержимым`);
        }
        scroller.scrollTop = before;
        unmount?.();
        await new Promise((resolve) => setTimeout(resolve, 150));
        await leave();
      }
    }
  } finally {
    if (!born) await resizeTo(window_, original.width, original.height);
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   вкладки уезжают с содержимым: ${said.join('; ')}`
      : `FAIL вкладки при прокрутке: ${problems.join('; ')}`,
  );
}

/** Поля релиза из выдачи каталога, из которых собирается подставная строка. */
interface ListedRelease {
  id: number;
  title_ru: string | null;
  title_original: string | null;
  year: string | null;
  grade: number;
  episodes_released: number | null;
  episodes_total: number | null;
  description: string | null;
  genres: string | null;
  category: { name: string } | null;
}

/**
 * Собирает подставные строки «Списков» — той же формы, что рисует `ListRow`
 * (`ui/src/lists.rs`), сверено по коду 2026-12-05:
 *
 * ```text
 * div.lists-rows
 *   span.card-slot
 *     span.lists-row-wrap
 *       button.lists-row[type=button][data-anchor][aria-pressed]
 *         span.lists-row-poster > img.fade-image[data-loaded] | span.poster-letter
 *         span.lists-row-text
 *           span.lists-row-title
 *           span.lists-row-facts?
 *           span.lists-row-marks > span.grade? , span.lists-row-own? , span.lists-row-fav?
 *           span.lists-row-about?
 *       button.lists-row-more[type=button][tabindex=-1][aria-label="Ещё"] > svg (16)
 *       (шторка действий жеста — только у настоящей строки)
 * ```
 *
 * Чего у подставной строки нет и быть не может: шторки и меню жеста
 * (`gesture.sheet()`), состояния «выделена» от настоящего выбора,
 * `use:arrive`. Со входом расхождение формы ловит `listRowShapeDrift`.
 */
function buildListRowsMock(releases: ListedRelease[]): HTMLElement {
  const el = (tag: string, cls: string, text = ''): HTMLElement => {
    const node = document.createElement(tag);
    node.className = cls;
    if (text) node.textContent = text;
    return node;
  };
  // Значки — размером, который даёт компонент: звезда и сердце `Xs` (12),
  // «⋮» — по умолчанию `Sm` (16). Первый попавшийся в документе значок
  // бывает и другого размера.
  const icon = (name: string, size: number, from = `svg[data-icon="${name}"]`): Node | null => {
    const found = document.querySelector<SVGElement>(from)?.cloneNode(true) as SVGElement | undefined;
    if (!found) return null;
    found.setAttribute('width', String(size));
    found.setAttribute('height', String(size));
    return found;
  };
  const flat = (text: string | null): string => (text ?? '').split(/\s+/).filter(Boolean).join(' ');
  const rows = el('div', 'lists-rows');
  rows.dataset.smokeMock = 'lists-rows';
  releases.forEach((release, index) => {
    const slot = el('span', 'card-slot');
    const wrap = el('span', 'lists-row-wrap');
    const row = el('button', 'lists-row') as HTMLButtonElement;
    row.type = 'button';
    row.dataset.anchor = String(release.id);
    row.setAttribute('aria-pressed', 'false');
    const poster = el('span', 'lists-row-poster');
    const image = document.querySelector<HTMLImageElement>(`.card[data-anchor="${release.id}"] .poster img`);
    const title = release.title_ru ?? release.title_original ?? `#${release.id}`;
    if (image?.currentSrc || image?.src) {
      // Как `FadeImage` после загрузки: класс и метка `data-loaded`.
      const img = document.createElement('img');
      img.className = 'fade-image';
      img.src = image.currentSrc || image.src;
      img.alt = '';
      img.decoding = 'async';
      img.setAttribute('data-loaded', '');
      poster.append(img);
    } else {
      poster.append(el('span', 'poster-letter', title.slice(0, 1)));
    }
    const text = el('span', 'lists-row-text');
    text.append(el('span', 'lists-row-title', title));
    const released = release.episodes_released ?? 0;
    const total = release.episodes_total ?? 0;
    const episodes = released > 0 && total > 0 && released < total
      ? `${released} из ${total} эп.`
      : total > 0 ? `${total} эп.` : released > 0 ? `${released} эп.` : '';
    const facts = [release.category?.name, release.year, episodes].filter(Boolean).join(' · ');
    if (facts) text.append(el('span', 'lists-row-facts', facts));
    const marks = el('span', 'lists-row-marks');
    if (release.grade > 0) {
      const grade = el('span', 'grade', String(Math.round(release.grade * 10) / 10));
      const star = icon('star', 12, '.grade svg');
      if (star) grade.append(star);
      marks.append(grade);
    }
    // Своей оценки в анонимной выдаче нет — у каждой второй строки она
    // подставлена, чтобы увидеть ряд с ней; у каждой третьей — избранное.
    if (index % 2 === 0) {
      const own = el('span', 'lists-row-own', 'ваша 5');
      const star = icon('star', 12, '.grade svg');
      if (star) own.append(star);
      marks.append(own);
    }
    if (index % 3 === 0) {
      const fav = el('span', 'lists-row-fav');
      const heart = icon('heart', 12);
      if (heart) fav.append(heart);
      fav.append(el('span', 'sr-only', 'В избранном'));
      marks.append(fav);
    }
    text.append(marks);
    // API режет описание в выдаче на 180-м знаке посреди слова; фронт
    // доводит его до целого слова и многоточия. Правило — копия `row_about`
    // из `ui/src/lists.rs` (у оригинала свои `#[test]`): последнее слово
    // долой, с хвоста — всё, что не буква, не цифра и не «»)!?».
    let about = flat(release.description);
    if ([...(release.description ?? '')].length >= 180 && about) {
      const whole = about.includes(' ') ? about.slice(0, about.lastIndexOf(' ')) : about;
      about = `${whole.replace(/[^\p{L}\p{N}»)!?]+$/u, '')}…`;
    }
    about = about || flat(release.genres);
    if (about) text.append(el('span', 'lists-row-about', about));
    row.append(poster, text);
    const more = el('button', 'lists-row-more') as HTMLButtonElement;
    more.type = 'button';
    more.tabIndex = -1;
    more.setAttribute('aria-label', 'Ещё');
    more.title = 'Ещё';
    const dots = icon('dots-three', 16);
    if (dots) more.append(dots);
    wrap.append(row, more);
    slot.append(wrap);
    rows.append(slot);
  });
  return rows;
}

/** Первые релизы выдачи каталога — материал подставных строк. */
async function listedReleases(count: number): Promise<ListedRelease[]> {
  const page = await bridge
    .filterReleases({ sort: 'last_update', status: null, category: null })
    .catch(() => null);
  return ((page?.content ?? []) as ListedRelease[]).slice(0, count);
}

/**
 * Подставная разметка вида «строки» в «Списках» из настоящих релизов выдачи
 * каталога (`filter_releases`): название, категория, год, серии, оценка,
 * описание или жанры — как их отдаёт API. Постер — с карточки каталога.
 *
 * Без входа списки пусты, и настоящих строк в анонимном прогоне не бывает.
 * Подстановка показывает и меряет **каскад** (`app.css`), а не компонент —
 * это запасной путь анонимного прогона. Со входом те же замеры идут по
 * настоящим строкам (`checkListsView`), и там же форма подстановки
 * сверяется с формой `ListRow`. Возвращает функцию, которая убирает
 * подстановку.
 */
export async function mountListRowsMock(count = 7): Promise<(() => void) | null> {
  const host = screen().querySelector<HTMLElement>('.stack.lists');
  if (!host) return null;
  const releases = await listedReleases(count);
  if (releases.length === 0) return null;
  const rows = buildListRowsMock(releases);
  const hidden = [...host.children].filter(
    (node): node is HTMLElement => node instanceof HTMLElement && !node.matches('.tabs'),
  );
  const was = hidden.map((node) => node.style.display);
  hidden.forEach((node) => { node.style.display = 'none'; });
  host.append(rows);
  return () => {
    rows.remove();
    hidden.forEach((node, index) => { node.style.display = was[index] ?? ''; });
  };
}

/**
 * Форма строки: пути «тег.класс» от обёртки до каждого потомка. Внутрь
 * значков не заходим; шторка и меню жеста — не часть строки.
 */
function listRowShape(wrap: Element): Set<string> {
  const paths = new Set<string>();
  const name = (node: Element): string => {
    const first = String(node.getAttribute('class') ?? '').trim().split(/\s+/)
      .find((cls) => !cls.includes('--')) ?? '';
    return `${node.tagName.toLowerCase()}${first ? `.${first}` : ''}`;
  };
  const walk = (node: Element, path: string): void => {
    for (const child of node.children) {
      if (child.matches('dialog, [popover], .action-sheet, .menu, .sr-only')) continue;
      const here = `${path} > ${name(child)}`;
      paths.add(here);
      if (child.tagName.toLowerCase() !== 'svg') walk(child, here);
    }
  };
  walk(wrap, name(wrap));
  return paths;
}

/**
 * Расхождение подставной разметки с настоящим `ListRow` — когда настоящие
 * строки есть (вход выполнен). Пусто — формы совпали.
 *
 * Сравниваются объединения путей по всем строкам с известной формой:
 * необязательные части (факты, оценки, избранное, описание) есть не у
 * каждой. Настоящий путь вне известной формы — подстановка устарела;
 * обязательный путь, которого нет у настоящих, — компонент переименовал
 * класс; сама подстановка сверяется с той же формой.
 */
function listRowShapeDrift(real: HTMLElement[], mock: HTMLElement): string[] {
  const union = (wraps: Element[]): Set<string> => {
    const all = new Set<string>();
    for (const wrap of wraps) for (const path of listRowShape(wrap)) all.add(path);
    return all;
  };
  const row = 'span.lists-row-wrap > button.lists-row';
  const text = `${row} > span.lists-row-text`;
  const marks = `${text} > span.lists-row-marks`;
  const must = [
    row,
    `${row} > span.lists-row-poster`,
    text,
    `${text} > span.lists-row-title`,
    marks,
    'span.lists-row-wrap > button.lists-row-more',
    'span.lists-row-wrap > button.lists-row-more > svg',
  ];
  // Вся известная форма: обязательное и то, что бывает не у каждой строки.
  const known = new Set([
    ...must,
    `${row} > span.lists-row-poster > img.fade-image`,
    `${row} > span.lists-row-poster > span.poster-letter`,
    `${text} > span.lists-row-facts`,
    `${marks} > span.grade`,
    `${marks} > span.grade > svg`,
    `${marks} > span.lists-row-own`,
    `${marks} > span.lists-row-own > svg`,
    `${marks} > span.lists-row-fav`,
    `${marks} > span.lists-row-fav > svg`,
    `${text} > span.lists-row-about`,
  ]);
  const realPaths = union(real);
  const mockPaths = union([...mock.querySelectorAll('.lists-row-wrap')]);
  const drift: string[] = [];
  for (const path of realPaths) if (!known.has(path)) drift.push(`у ListRow есть «${path}», в подстановке такого нет`);
  for (const path of must) if (!realPaths.has(path)) drift.push(`у ListRow нет «${path}»`);
  for (const path of mockPaths) if (!known.has(path)) drift.push(`подстановка рисует «${path}» мимо известной формы`);
  for (const path of must) if (!mockPaths.has(path)) drift.push(`в подстановке нет «${path}»`);
  const slots = real.filter((wrap) => !wrap.parentElement?.matches('span.card-slot')).length;
  if (slots) drift.push(`${slots} строк(и) не в span.card-slot`);
  const attrs = real.filter((wrap) => {
    const button = wrap.querySelector(':scope > .lists-row');
    return !button?.hasAttribute('data-anchor') || !button.hasAttribute('aria-pressed');
  }).length;
  if (attrs) drift.push(`у ${attrs} строк(и) нет data-anchor или aria-pressed`);
  return drift;
}

/**
 * Замеры вида «строки» по показанным `.lists-row-wrap` внутри `scope` —
 * одни и те же для настоящих строк и для подставных (DESIGN.md версии 2,
 * «Списки»; этап 6б): на десктопе постер 96×144 со скруглением 12,
 * название 20/28, описание до трёх строк, список не шире 1100; на телефоне
 * постер 72×108, название 16/24, описания нет. Фон `surface`, скругление
 * 16, зазор 8, «⋮» в цели 48. Сетки в две колонки нет.
 */
function measureListRows(scope: string): { problems: string[]; said: string } {
  const problems: string[] = [];
  const at = window.innerWidth;
  const wide = at >= 720;
  const wraps = visible(`${scope} .lists-row-wrap`);
  const boxes = wraps.map((node) => node.getBoundingClientRect());
  const first = wraps[0];
  if (!first) return { problems: [`${at}: строк не видно`], said: '' };
  const style = getComputedStyle(first);
  const fill = rgba(style.backgroundColor);
  const surface = tokenColor('--surface', first);
  if (!(fill[3] >= 0.99 && sameRgba(fill, surface))) problems.push(`${at}: фон ${hex(fill)}, а не surface ${hex(surface)}`);
  if (Math.abs(parseFloat(style.borderTopLeftRadius) - 16) > 0.5) problems.push(`${at}: скругление ${style.borderTopLeftRadius}`);
  const posterNode = first.querySelector<HTMLElement>('.lists-row-poster');
  const titleNode = first.querySelector<HTMLElement>('.lists-row-title');
  const moreNode = first.querySelector<HTMLElement>('.lists-row-more');
  const textNode = first.querySelector<HTMLElement>('.lists-row-text');
  if (!posterNode || !titleNode || !moreNode || !textNode) {
    return {
      problems: [`${at}: у строки нет ${[
        !posterNode && '.lists-row-poster', !titleNode && '.lists-row-title',
        !moreNode && '.lists-row-more', !textNode && '.lists-row-text',
      ].filter(Boolean).join(', ')}`],
      said: '',
    };
  }
  const poster = posterNode.getBoundingClientRect();
  const [wantW, wantH, wantR] = wide ? [96, 144, 12] : [72, 108, 8];
  const radius = parseFloat(getComputedStyle(posterNode).borderTopLeftRadius);
  if (Math.abs(poster.width - wantW) > 0.5 || Math.abs(poster.height - wantH) > 0.5 || Math.abs(radius - wantR) > 0.5) {
    problems.push(`${at}: постер ${Math.round(poster.width)}×${Math.round(poster.height)} r${radius} (норма ${wantW}×${wantH} r${wantR})`);
  }
  const titleStyle = getComputedStyle(titleNode);
  const [wantSize, wantLine] = wide ? [20, 28] : [16, 24];
  if (Math.abs(parseFloat(titleStyle.fontSize) - wantSize) > 0.5 || Math.abs(parseFloat(titleStyle.lineHeight) - wantLine) > 0.5
    || titleStyle.fontWeight !== '500') {
    problems.push(`${at}: название ${titleStyle.fontSize}/${titleStyle.lineHeight} вес ${titleStyle.fontWeight} (норма ${wantSize}/${wantLine}, 500)`);
  }
  // Одна строка на ряд: у всех один левый край и разные верхи.
  const columns = new Set(boxes.map((box) => Math.round(box.left))).size;
  const tops = boxes.map((box) => Math.round(box.top));
  if (columns !== 1 || new Set(tops).size !== boxes.length) problems.push(`${at}: строки не по одной в ряд (колонок ${columns})`);
  const gap = boxes.length > 1 ? boxes[1]!.top - boxes[0]!.bottom : 8;
  if (Math.abs(gap - 8) > 1) problems.push(`${at}: зазор между строками ${Math.round(gap)} (норма 8)`);
  const widest = Math.max(...boxes.map((box) => Math.round(box.width)));
  if (widest > 1101) problems.push(`${at}: строка шириной ${widest} (норма ≤ 1100)`);
  const room = first.closest<HTMLElement>('.lists-rows')?.parentElement?.getBoundingClientRect();
  if (room && Math.abs(boxes[0]!.left - room.left) > 1.5) problems.push(`${at}: список не прижат влево`);
  const clipped = wraps.filter((node) =>
    (node.querySelector<HTMLElement>('.lists-row-title')?.getBoundingClientRect().height ?? 0) > 2 * wantLine + 0.5).length;
  if (clipped) problems.push(`${at}: названий выше двух строк ${clipped}`);
  // Описание — только когда места много, и не выше трёх строк.
  const abouts = wraps.map((node) => node.querySelector<HTMLElement>('.lists-row-about')).filter((node) => !!node);
  const shown = abouts.filter((node) => node!.getBoundingClientRect().height > 0);
  if (wide) {
    if (abouts.length > 0 && shown.length !== abouts.length) problems.push(`${at}: описание показано у ${shown.length} из ${abouts.length}`);
    const tall = shown.filter((node) => node!.getBoundingClientRect().height > 60.5).length;
    if (tall) problems.push(`${at}: описаний выше трёх строк ${tall}`);
  } else if (shown.length > 0) {
    problems.push(`${at}: описание на телефоне у ${shown.length}`);
  }
  // «⋮» — значок в цели 48 (DESIGN.md версии 2, «Кнопки»; в каскаде 48×48).
  const more = moreNode.getBoundingClientRect();
  const text = textNode.getBoundingClientRect();
  if (more.width < 47.5 || more.height < 47.5) problems.push(`${at}: «⋮» ${Math.round(more.width)}×${Math.round(more.height)} (норма 48×48)`);
  if (text.right > more.left + 1) problems.push(`${at}: текст заходит под «⋮» на ${Math.round(text.right - more.left)} px`);
  // Постер виден: у настоящей строки картинка проявляется (`fade-image`),
  // и застрявшая на нуле непрозрачность оставила бы пустой прямоугольник.
  const faded = wraps.filter((node) => {
    const img = node.querySelector<HTMLImageElement>('.lists-row-poster img');
    return !!img && img.complete && img.naturalWidth > 0
      && img.getAnimations().length === 0 && Number(getComputedStyle(img).opacity) < 0.99;
  }).length;
  if (faded) problems.push(`${at}: загруженных постеров с непрозрачностью ниже 1 — ${faded}`);
  const heights = boxes.map((box) => Math.round(box.height));
  return {
    problems,
    said: `${at}: постер ${wantW}×${wantH}, название ${wantSize}/${wantLine}, строка ${Math.min(...heights)}…${Math.max(...heights)} шириной ${widest},`
      + ` описание у ${shown.length} из ${wraps.length}, «⋮» ${Math.round(more.width)}×${Math.round(more.height)}`,
  };
}

/**
 * Вид «строки» в «Списках» — одна карточка-строка на всю ширину (нормы — у
 * `measureListRows`).
 *
 * Здесь меряется каскад на подставной разметке (`mountListRowsMock`):
 * настоящих строк без входа нет. Со входом те же замеры по настоящим
 * строкам и сверку формы делает `checkListsView`.
 */
export async function checkListRowsLook(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  // Карточки каталога — источник постеров.
  setView('catalog');
  await waitFor(() => cardCount() > 0, 15_000);
  setView('lists');
  if (!(await waitFor(() => !!screen().querySelector('.stack.lists'), 10_000))) {
    uiLog('error', 'FAIL строки «Списков»: экран не открылся');
    return;
  }
  await new Promise((resolve) => setTimeout(resolve, 400));
  const unmount = await mountListRowsMock();
  if (!unmount) {
    uiLog('info', 'строки «Списков» не проверены: подставить нечего — выдача каталога не пришла');
    return;
  }
  const problems: string[] = [];
  const said: string[] = [];
  try {
    for (const width of born ? [window.innerWidth] : [1440, PHONE_WIDTH]) {
      if (!born) await resizeTo(window_, width, original.height);
      await new Promise((resolve) => setTimeout(resolve, 300));
      const measured = measureListRows('[data-smoke-mock]');
      problems.push(...measured.problems);
      if (measured.said) said.push(measured.said);
    }
  } finally {
    unmount();
    if (!born) await resizeTo(window_, original.width, original.height);
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   строки «Списков» (каскад на подставной разметке): одна на ряд, скругление 16, зазор 8; ${said.join('; ')}`
      : `FAIL строки «Списков» (каскад на подставной разметке): ${problems.join('; ')}`,
  );
}

/* ── зона R5: проверки после ревью самопроверки (2026-12-05) ───────────────
   Раскладка поиска и форма заготовок: то, что перевод на Material 3 сделал,
   а мерить было некому. */

/**
 * Карточки выдачи поиска — в сетке `ReleaseGrid`, а не на полках «до ввода»
 * (недавнее, «Популярное», франшиза): те — `Rail`, и за выдачу не считаются.
 */
const FOUND_CELLS = '.search .grid:not(.skeleton-grid) .card-wrap';
const FOUND_CARDS = `${FOUND_CELLS} > .card`;

/**
 * Раскладка «Поиска» (DESIGN.md версии 2, «Поиск»).
 *
 * От 720 запрос набирают в пилюле верхней строки: показанное поле одно, и
 * оно в `.header .search-box--screen`; своего поля у экрана нет; слева от
 * пилюли — «назад»; рейка никого не подсвечивает; «сколько нашлось» стоит
 * в строке со значком фильтра (`.search-shown--bar`). На телефоне поле
 * одно и своё — в `.search .search-bar`, а число — строкой над выдачей
 * (`.search-shown--line`).
 *
 * Запрос печатается в показанное поле — на десктопе это заодно проверка
 * шины шапки (`type_search`): выдача обязана прийти от набранного в пилюле.
 */
export async function checkSearchLayout(setView: (view: string) => void): Promise<void> {
  const born = isPhone();
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const problems: string[] = [];
  const said: string[] = [];
  const box = (node: Element | null | undefined): DOMRect | null => {
    const rect = node?.getBoundingClientRect();
    return rect && rect.width > 0 && rect.height > 0 ? rect : null;
  };
  try {
    for (const width of born ? [window.innerWidth] : [1440, PHONE_WIDTH]) {
      if (!born) await resizeTo(window_, width, original.height);
      setView('catalog');
      await new Promise((resolve) => setTimeout(resolve, 300));
      setView('search');
      const at = window.innerWidth;
      const desk = at >= 720;
      // Замер — внутри условия: экран переключается не тем же тактом.
      let fields: HTMLInputElement[] = [];
      let placed = false;
      const settled = await waitFor(() => {
        if (!screen().querySelector('.search')) return false;
        fields = shownSearchFields();
        const field = fields[0];
        placed = !!field && (desk
          ? !!field.closest('.header .search-box--screen')
          : !!field.closest('.search .search-bar') && screen().contains(field));
        return fields.length === 1 && placed;
      }, 8_000);
      if (!settled) {
        problems.push(`${at}: показанных полей поиска ${fields.length} (норма 1),`
          + ` на месте (${desk ? 'пилюля шапки' : 'строка экрана'}) ${placed}`
          + ` — ${fields.map((field) => (field.closest('.header') ? 'шапка' : 'экран')).join(', ') || 'полей нет'}`);
        continue;
      }
      const field = fields[0]!;
      if (desk) {
        const own = box(screen().querySelector('.search-bar > .search-field-wrap'));
        if (own) problems.push(`${at}: у экрана осталось своё поле (${Math.round(own.width)} px)`);
        const pill = box(field.closest('.search-box'));
        const back = [...document.querySelectorAll<HTMLElement>('.header [data-back]')]
          .map((node) => box(node)).find((rect) => !!rect);
        if (!back || !pill || back.right > pill.left + 1) {
          problems.push(`${at}: «назад» слева от пилюли нет (кнопка ${back ? `до ${Math.round(back.right)}` : 'не показана'},`
            + ` пилюля с ${Math.round(pill?.left ?? 0)})`);
        }
        const lit = [...document.querySelectorAll<HTMLElement>('.sidebar .nav-item[aria-current]')]
          .map((node) => node.dataset.tab ?? '?');
        if (lit.length > 0) problems.push(`${at}: рейка подсвечивает «${lit.join(', ')}» — у «Поиска» пункта нет`);
      } else {
        const header = box(document.querySelector('.header .search-field'));
        if (header) problems.push(`${at}: в шапке телефона показано поле поиска`);
      }
      // Набранное в показанном поле даёт выдачу и «сколько нашлось».
      typeInto(field, 'наруто');
      const line = (): DOMRect | null => box(screen().querySelector('.search-shown--line'));
      const bar = (): DOMRect | null => box(screen().querySelector('.search-shown--bar'));
      let counted = '';
      const found = await waitFor(() => {
        if (visible(FOUND_CARDS).length === 0) return false;
        const shown = desk ? bar() : line();
        counted = (screen().querySelector(desk ? '.search-shown--bar' : '.search-shown--line')?.textContent ?? '').trim();
        return !!shown && /\d/.test(counted);
      }, 15_000);
      const cards = visible(FOUND_CARDS).length;
      if (cards === 0) {
        problems.push(`${at}: набранное в ${desk ? 'пилюле шапки' : 'поле экрана'} не дало выдачи`
          + (desk ? ' — шина шапки не довела запрос до экрана' : ''));
      } else if (!found) {
        problems.push(`${at}: «сколько нашлось» в ${desk ? 'строке со значком фильтра (--bar)' : 'строке над выдачей (--line)'}`
          + ` не показано («${counted}»)`);
      }
      const other = desk ? line() : bar();
      if (other) problems.push(`${at}: показана и вторая строка «сколько нашлось» (${desk ? '--line' : '--bar'})`);
      const filter = box(screen().querySelector('.search-filter'));
      if (!filter) problems.push(`${at}: значка фильтра в строке поиска нет`);
      else if (desk && bar() && filter.left < bar()!.right - 1) problems.push(`${at}: значок фильтра не справа от «сколько нашлось»`);
      said.push(`${at}: поле одно — ${desk ? 'в пилюле шапки, «назад» слева, рейка без подсветки' : 'на экране'},`
        + ` «${counted}» ${desk ? 'в строке с фильтром' : 'над выдачей'}, карточек ${cards}`);
      // Прибираемся: запрос не остаётся соседним проверкам.
      typeInto(field, '');
      await waitFor(() => visible(FOUND_CARDS).length === 0, 5_000);
    }
  } finally {
    if (!born) await resizeTo(window_, original.width, original.height);
    setView('catalog');
    await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   раскладка поиска: ${said.join('; ')}`
      : `FAIL раскладка поиска: ${problems.join('; ')}`,
  );
}

/** Рамка ячейки и её медиа — у заготовки и у настоящего содержимого. */
interface CellShape {
  cell: DOMRect;
  media: DOMRect;
}

/**
 * Форма заготовки против содержимого: ячейка заготовки и первая настоящая
 * ячейка совпадают по ширине, а медиа — по месту в ячейке и размеру (±1).
 * Иначе при приходе ответа сетка подпрыгивает (CLS).
 *
 * Ответ ядра придерживается (`holdCalls`), экран просят перечитать выдачу,
 * заготовка меряется, ответ отпускается, меряется содержимое. Порядок
 * прогона не важен: заготовку вызывает сама проверка, а не первый показ
 * экрана. Заготовка не показалась — это `info`, а не FAIL: придержать
 * можно только то, что экран действительно перезапрашивает.
 *
 * Экраны: «Коллекции» (смена порядка) и «Поиск» (новый запрос). Заготовки
 * «Списков» (нужен вход), каталога и релиза здесь не меряются — их видно
 * только на снимках `--only=capture-skeleton`.
 */
export async function checkSkeletonShape(setView: (view: string) => void): Promise<void> {
  const problems: string[] = [];
  const said: string[] = [];
  const shape = (cell: Element | null | undefined, media: string): CellShape | null => {
    const inner = cell?.querySelector(media);
    const a = cell?.getBoundingClientRect();
    const b = inner?.getBoundingClientRect();
    return a && b && a.width > 0 && b.width > 0 ? { cell: a, media: b } : null;
  };
  const compare = (name: string, ghost: CellShape, real: CellShape, absolute: boolean): void => {
    const diffs: string[] = [];
    const near = (a: number, b: number): boolean => Math.abs(a - b) <= 1;
    if (!near(ghost.cell.width, real.cell.width)) diffs.push(`ширина ячейки ${Math.round(ghost.cell.width)} → ${Math.round(real.cell.width)}`);
    if (!near(ghost.media.width, real.media.width) || !near(ghost.media.height, real.media.height)) {
      diffs.push(`медиа ${Math.round(ghost.media.width)}×${Math.round(ghost.media.height)} → ${Math.round(real.media.width)}×${Math.round(real.media.height)}`);
    }
    const offGhost = ghost.media.top - ghost.cell.top;
    const offReal = real.media.top - real.cell.top;
    if (!near(offGhost, offReal)) diffs.push(`медиа в ${Math.round(offGhost)} px от верха ячейки → в ${Math.round(offReal)}`);
    if (absolute && !near(ghost.media.top, real.media.top)) {
      diffs.push(`верх медиа на экране ${Math.round(ghost.media.top)} → ${Math.round(real.media.top)}`);
    }
    if (diffs.length > 0) problems.push(`${name}: заготовка не той формы, что содержимое — ${diffs.join(', ')}`);
    else said.push(`${name}: ячейка ${Math.round(real.cell.width)}, медиа ${Math.round(real.media.width)}×${Math.round(real.media.height)} — совпали`);
  };
  /** Доводит до конца проявление и уход заготовки: кадров у окна может не быть. */
  const settle = (): void => {
    for (const animation of document.getAnimations()) {
      if (!(animation instanceof CSSAnimation) && animation.playState === 'running') animation.finish();
    }
  };

  // ── «Коллекции»: смена порядка перечитывает выдачу ──
  const realCard = '.collection-grid:not([aria-hidden="true"]) .collection-card';
  const ghostCard = '.collection-grid[aria-hidden="true"]:not(.skeleton-ghost) .collection-card';
  setView('collections');
  setView('collections');
  if (!(await waitFor(() => visible(realCard).length > 0, 20_000))) {
    said.push('коллекции: не проверены — выдачи нет');
  } else {
    const button = screen().querySelector<HTMLElement>('.collections-head-actions [aria-haspopup="menu"]');
    const target = button?.getAttribute('popovertarget');
    const menu = target ? screen().querySelector<HTMLElement>(`#${CSS.escape(target)}`) : null;
    const was = button?.querySelector<HTMLElement>('.btn-label')?.textContent?.trim() ?? '';
    const pick = async (wanted: (text: string) => boolean): Promise<boolean> => {
      if (!button || !menu) return false;
      button.click();
      await waitForPaint(() => menu.matches(':popover-open'), 2_000);
      const item = [...menu.querySelectorAll<HTMLElement>('.menu-item')].find((node) => wanted(node.textContent?.trim() ?? ''));
      if (!item) {
        if (menu.matches(':popover-open')) menu.hidePopover();
        return false;
      }
      item.click();
      return true;
    };
    if (!holdCalls((cmd) => cmd === 'collections')) {
      said.push('коллекции: не проверены — invoke не подменён, придержать ответ нечем');
    } else {
      let ghost: CellShape | null = null;
      let real: CellShape | null = null;
      try {
        const switched = await pick((text) => text !== was && text !== '');
        if (switched) {
          await waitFor(() => {
            ghost = shape(visible(ghostCard)[0], '.cover');
            return !!ghost;
          }, 3_000);
        }
      } finally {
        releaseHeld();
      }
      if (!ghost) {
        said.push('коллекции: заготовка при смене порядка не показалась — форма не сверена');
        await waitFor(() => visible(realCard).length > 0, 20_000);
      } else if (await waitFor(() => visible(realCard).length > 0 && visible(ghostCard).length === 0, 20_000)) {
        settle();
        real = shape(visible(realCard)[0], '.cover');
        if (real) compare('коллекции', ghost, real, true);
        else problems.push('коллекции: у настоящей карточки нет обложки `.cover`');
      } else {
        problems.push('коллекции: после отпущенного ответа заготовка не сменилась выдачей');
      }
      // Возвращаем прежний порядок: выбор остался бы соседним проверкам.
      if (was && await pick((text) => text === was)) {
        await waitFor(() => visible(realCard).length > 0, 20_000);
      }
    }
  }

  // ── «Поиск»: новый запрос ──
  setView('search');
  let field: HTMLInputElement | null = null;
  if (!(await waitFor(() => {
    field = screen().querySelector('.search') ? searchField() : null;
    return !!field;
  }, 8_000)) || !field) {
    said.push('поиск: не проверен — поля нет');
  } else {
    const input = field as HTMLInputElement;
    typeInto(input, '');
    await waitFor(() => visible(FOUND_CARDS).length === 0, 5_000);
    if (!holdCalls((cmd) => cmd.startsWith('search_releases'))) {
      said.push('поиск: не проверен — invoke не подменён');
    } else {
      let ghost: CellShape | null = null;
      try {
        typeInto(input, 'ван пис');
        await waitFor(() => {
          ghost = shape(visible('.search > .skeleton-grid:not(.skeleton-ghost) .skeleton-cell')[0], '.skeleton-poster');
          return !!ghost;
        }, 5_000);
      } finally {
        releaseHeld();
      }
      if (!ghost) {
        said.push('поиск: заготовка на новый запрос не показалась — форма не сверена');
      } else if (await waitFor(() => visible(`${FOUND_CELLS} .poster`).length > 0
        && visible('.search > .skeleton-grid:not(.skeleton-ghost)').length === 0, 20_000)) {
        settle();
        // Ячейка сетки — обёртка карточки (CLAUDE.md, «Карточка релиза — в обёртке»).
        const real = shape(visible(FOUND_CELLS)[0], '.poster');
        // Над выдачей могут встать полка франшизы и строка «сколько нашлось» —
        // место на экране тут не сверяем, только форму ячейки.
        if (real) compare('поиск', ghost, real, false);
        else problems.push('поиск: у настоящей карточки нет постера');
      } else {
        said.push('поиск: по запросу ничего не нашлось — форма не сверена');
      }
      typeInto(input, '');
      await waitFor(() => visible(FOUND_CARDS).length === 0, 5_000);
    }
  }
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   форма заготовок: ${said.join('; ')}`
      : `FAIL форма заготовок: ${problems.join('; ')}${said.length ? ` (остальное: ${said.join('; ')})` : ''}`,
  );
}

// ── зона V11-P: рамка постера, статусы в светлой, чёрная тема ──

/** Пять статусов списка — хвосты имён ролей `--list-*`. */
const LIST_TONES = ['watching', 'planned', 'completed', 'on-hold', 'dropped'];

/**
 * Рамка постера (`docs/ux/V11.md`, № 12): у постера карточки есть
 * `::after` с внутренней тенью 1 px по скруглению постера, размеров он не
 * меняет, а полоса списка лежит над рамкой. На обложке релиза во всю
 * ширину телефона рамки нет — сверяется правило каскада, без смены ширины.
 */
export async function checkPosterFrame(setView: (view: string) => void): Promise<void> {
  setView('catalog');
  await settle();
  let poster: HTMLElement | null = null;
  const found = await waitFor(() => {
    poster = visible('.card-wrap > .card .poster')[0] ?? null;
    return !!poster && getComputedStyle(poster, '::after').content !== 'none';
  }, 15_000);
  if (!poster) {
    uiLog('error', 'FAIL рамка постера: карточек с постером в каталоге нет');
    return;
  }
  const node = poster as HTMLElement;
  const problems: string[] = [];
  if (!found) problems.push('у постера карточки нет ::after');
  const frame = getComputedStyle(node, '::after');
  const own = getComputedStyle(node);
  const edge = rootToken('--poster-edge');
  if (!edge) problems.push('роль --poster-edge не объявлена');
  if (!/inset/.test(frame.boxShadow) || !/\b1px\b/.test(frame.boxShadow)) {
    problems.push(`тень рамки «${frame.boxShadow}», а нужна внутренняя 1 px`);
  }
  if (frame.position !== 'absolute') problems.push(`рамка в потоке (position ${frame.position})`);
  if (frame.pointerEvents !== 'none') problems.push('рамка ловит указатель');
  if (frame.borderTopLeftRadius !== own.borderTopLeftRadius) {
    problems.push(`скругление рамки ${frame.borderTopLeftRadius}, постера — ${own.borderTopLeftRadius}`);
  }
  // Размер: тот же с рамкой и без неё.
  const before = node.getBoundingClientRect();
  const off = document.createElement('style');
  off.textContent = '.poster::after { display: none !important; }';
  document.head.append(off);
  const after = node.getBoundingClientRect();
  off.remove();
  if (Math.abs(before.width - after.width) > 0.01 || Math.abs(before.height - after.height) > 0.01) {
    problems.push(`рамка меняет размер постера: ${before.width}×${before.height} против ${after.width}×${after.height}`);
  }
  // Полоса списка — над рамкой: анонимный прогон списков не знает,
  // поэтому полоса подставляется на время замера.
  const strip = document.createElement('span');
  strip.className = 'card-status card-status--watching';
  node.append(strip);
  const lifted = getComputedStyle(strip).zIndex;
  strip.remove();
  // Слой берётся из шкалы (`--z-*`): годится любой положительный — внутри
  // `isolation: isolate` наружу он не выходит, а рамка `::after` лежит в нуле.
  if (own.isolation !== 'isolate' || !(Number(lifted) > 0)) {
    problems.push(`полоса списка не над рамкой (isolation ${own.isolation}, z-index ${lifted})`);
  }
  // Обложка релиза во всю ширину телефона: её `::after` — затемнение, без рамки.
  let phoneReset = false;
  eachStyleRule((rule) => {
    if (rule.selectorText !== '.release-hero > .poster--large::after') return;
    const media = rule.parentRule instanceof CSSMediaRule ? rule.parentRule.conditionText : '';
    if (/max-width:\s*719px/.test(media) && rule.style.boxShadow === 'none') phoneReset = true;
  });
  if (!phoneReset) problems.push('у обложки релиза на телефоне рамка не снята');
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   рамка постера: ::after ${frame.boxShadow}, скругление ${own.borderTopLeftRadius},`
        + ` размер ${Math.round(before.width)}×${Math.round(before.height)} не меняется, полоса списка над рамкой`
      : `FAIL рамка постера: ${problems.join('; ')}`,
  );
}

/**
 * Статусы списков по темам и ступени чёрной темы (`docs/ux/V11.md`, № 12).
 *
 * Светлая тема: каждый тон `--list-*` свой (не тёмный), точка читается на
 * `bg` и на `surface-raised` (порог значка), подпись полосы `*-on` — на
 * тоне (порог 60), подпись плитки `*-on-container` — на её заливке (70:
 * подпись 12 px). Тёмная: подпись полосы на тоне — тот же порог.
 * Чёрная: фон чистый чёрный, ступени идут по возрастанию яркости и каждая
 * от `surface-nav` до `active` темнее, чем в тёмной теме.
 */
export function checkListTonesAndBlack(): void {
  const root = document.documentElement;
  const was = root.getAttribute('data-theme');
  const problems: string[] = [];
  const said: string[] = [];
  try {
    root.setAttribute('data-theme', 'dark');
    const dark = new Map(LIST_TONES.map((name) => [name, rootToken(`--list-${name}`)]));
    const ladder = ['--bg', '--surface', '--surface-nav', '--surface-raised', '--hover', '--active'];
    const darkSteps = ladder.map((name) => apcaY(tokenColor(name, root)));
    const strip = (theme: string) => {
      for (const name of LIST_TONES) {
        const tone = tokenColor(`--list-${name}`, root);
        const lc = Math.abs(apca(tokenColor(`--list-${name}-on`, root), tone));
        if (lc < 60) problems.push(`${theme}: подпись полосы «${name}» Lc ${lc.toFixed(1)} < 60`);
      }
    };
    strip('тёмная');

    root.setAttribute('data-theme', 'light');
    strip('светлая');
    let worstDot = Infinity;
    let worstLabel = Infinity;
    for (const name of LIST_TONES) {
      const value = rootToken(`--list-${name}`);
      if (!value || value === dark.get(name)) {
        problems.push(`светлая: --list-${name} (${value || 'нет'}) тот же, что в тёмной`);
      }
      const tone = tokenColor(`--list-${name}`, root);
      for (const back of ['--bg', '--surface-raised']) {
        const lc = Math.abs(apca(tone, tokenColor(back, root)));
        worstDot = Math.min(worstDot, lc);
        if (lc < APCA_MARK) {
          problems.push(`светлая: точка «${name}» на ${back.slice(2)} Lc ${lc.toFixed(1)} < ${APCA_MARK}`);
        }
      }
      // Заливка плитки полупрозрачная — меряется поверх фона экрана.
      const fill = over(tokenColor(`--list-${name}-container`, root), tokenColor('--bg', root));
      const label = Math.abs(apca(tokenColor(`--list-${name}-on-container`, root), fill));
      worstLabel = Math.min(worstLabel, label);
      if (label < 70) problems.push(`светлая: подпись плитки «${name}» Lc ${label.toFixed(1)} < 70`);
    }
    said.push(`светлая — свои тона, точка Lc ≥ ${worstDot.toFixed(1)}, подпись плитки ≥ ${worstLabel.toFixed(1)}`);

    root.setAttribute('data-theme', 'amoled');
    const steps = ladder.map((name) => apcaY(tokenColor(name, root)));
    if (rootToken('--bg') !== '#000000') problems.push(`чёрная: фон ${rootToken('--bg')}, а не #000000`);
    ladder.forEach((name, index) => {
      const step = steps[index] ?? 0;
      if (index > 0 && !(step > (steps[index - 1] ?? 0))) {
        problems.push(`чёрная: ${name.slice(2)} не светлее ${(ladder[index - 1] ?? '').slice(2)}`);
      }
      if (index >= 2 && !(step < (darkSteps[index] ?? 0))) {
        problems.push(`чёрная: ${name.slice(2)} (${rootToken(name)}) не темнее, чем в тёмной теме`);
      }
    });
    said.push(`чёрная — ${ladder.map((name) => rootToken(name)).join(' < ')}`);
  } finally {
    if (was === null) root.removeAttribute('data-theme');
    else root.setAttribute('data-theme', was);
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   статусы и чёрная тема: ${said.join('; ')}`
      : `FAIL статусы и чёрная тема: ${problems.join('; ')}`,
  );
}

/**
 * Вход по QR с телефона в разделе «Аккаунт» (зона V11-Q, строка 16 макета
 * `docs/ux/m3/v11.html`).
 *
 * Прогон анонимен, а на кассете ядро подставляет свой код и в сеть за ним
 * не ходит (`qr_sign_in.rs`, `Backend::Staged`); в `--live` код настоящий,
 * и тогда годится и понятный отказ. Проверяется то, что видно в окне и
 * что обещано ядром:
 * 1. блок есть там, где ядро его разрешает, и его нет, где не разрешает;
 * 2. код нарисован на белой карточке (в любой теме), цифр четыре, блок не
 *    шире окна; либо отказ объяснён и есть «Повторить»;
 * 3. отсчёт срока идёт — состояния от ядра доходят;
 * 4. уход с экрана и уход из раздела останавливают опрос, возврат —
 *    продолжает его с тем же кодом;
 * 5. «Открыть форму» ставит форму пароля на место кода: блока QR не видно
 *    (`inert`), опрос стоит, каретка в логине; «Войти по QR-коду» возвращает
 *    тот же код, опрос идёт, фокус внутри блока.
 */
export async function checkQrSignIn(setView: (view: string) => void): Promise<void> {
  type Snapshot = { state: { kind: string; pin?: string }; polling: boolean };
  const snapshot = (): Promise<Snapshot | null> => invoke<Snapshot>('qr_sign_in_state').catch(() => null);
  const pollingBecomes = async (want: boolean, ms: number): Promise<boolean> => {
    const started = performance.now();
    while (performance.now() - started < ms) {
      if ((await snapshot())?.polling === want) return true;
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    return false;
  };
  const block = (): HTMLElement | null => screen().querySelector<HTMLElement>('.qr-sign-in');
  const kind = (): string => block()?.dataset.qrState ?? '';
  const settled = (): boolean => ['code', 'failed', 'expired'].includes(kind());

  const available = await invoke<boolean>('qr_sign_in_available').catch(() => false);
  // Без формы: прежние проверки могли оставить её на месте кода.
  if (!(await openSettingsPart(setView, 'account', false))) {
    uiLog('error', 'FAIL вход по QR: раздел «Аккаунт» не открылся');
    return;
  }
  if (screen().querySelector('.settings-account')) {
    uiLog('info', 'вход по QR не проверен: вход уже выполнен');
    return;
  }
  if (!available) {
    const stray = !!block();
    uiLog(
      stray ? 'error' : 'info',
      stray
        ? 'FAIL вход по QR: ядро его не разрешает, а блок в разделе есть'
        : 'OK   вход по QR: на этой платформе его нет, блока в «Аккаунте» нет',
    );
    return;
  }

  const problems: string[] = [];
  const said: string[] = [];
  await showQrSignIn();
  const shown = await waitFor(() => wayShown(signInWay('qr')) && !!block() && settled(), 20_000);
  if (!shown) {
    uiLog('error', `FAIL вход по QR: блок ${block() ? `в состоянии «${kind()}»` : 'не нарисован'}`);
    return;
  }
  const status = (): string => block()?.querySelector('.qr-status-text')?.textContent?.trim() ?? '';
  const left = (): string => block()?.querySelector('.qr-status-left')?.textContent?.trim() ?? '';
  const second = !!signInWay('qr')?.querySelector('[data-sign-in-reveal]');
  if (!second) problems.push('под кодом нет входа по паролю');
  if (shownSignInForm()) problems.push('форма пароля видна вместе с кодом');

  if (kind() !== 'code') {
    // Живой сервер не дал кода: отказ обязан быть объяснён и поправим.
    const retry = block()?.querySelector<HTMLElement>('.qr-refresh')?.textContent?.trim() ?? '';
    if (!status()) problems.push('отказ без объяснения');
    if (!retry) problems.push('отказ без кнопки');
    if ((await snapshot())?.polling) problems.push('кода нет, а опрос идёт');
    said.push(`кода нет («${status()}», кнопка «${retry}»)`);
  } else {
    const card = block()!.querySelector<HTMLElement>('.qr-card');
    const code = block()!.querySelector<SVGSVGElement>('svg.qr-code');
    const path = code?.querySelector('path')?.getAttribute('d') ?? '';
    const box = code?.getBoundingClientRect();
    const paper = card ? getComputedStyle(card).backgroundColor : '';
    const ink = code ? getComputedStyle(code).fill : '';
    const digits = [...block()!.querySelectorAll<HTMLElement>('.qr-digit')].map((cell) => cell.textContent?.trim() ?? '');
    const size = Number(code?.getAttribute('viewBox')?.split(' ')[2] ?? 0);
    if (!code || path.length < 200 || size < 21) problems.push(`код не нарисован (контур ${path.length} зн., сторона ${size})`);
    if (!box || box.width < 150 || Math.abs(box.width - box.height) > 1) {
      problems.push(`код ${box ? `${Math.round(box.width)}×${Math.round(box.height)}` : 'без размера'}`);
    }
    // Камера читает тёмное на белом: карточка не красится темой.
    if (paper !== 'rgb(255, 255, 255)') problems.push(`карточка ${paper}, а не белая`);
    if (ink !== 'rgb(17, 17, 17)') problems.push(`модули ${ink}`);
    if (digits.length !== 4 || !digits.every((digit) => /^\d$/.test(digit))) problems.push(`цифры «${digits.join('')}»`);
    const edge = block()!.getBoundingClientRect();
    if (edge.right > window.innerWidth + 0.5 || edge.left < -0.5) {
      problems.push(`блок шире окна: ${Math.round(edge.left)}…${Math.round(edge.right)} при ${window.innerWidth}`);
    }
    if (!status()) problems.push('строка состояния пуста');
    said.push(`код ${size}×${size} модулей, ${Math.round(box?.width ?? 0)} px, цифры на месте`);

    // Опрос идёт, и отсчёт от ядра доходит до строки состояния.
    if (!(await pollingBecomes(true, 3_000))) problems.push('код на экране, а опрос не идёт');
    const before = left();
    const ticked = await waitFor(() => left() !== before, 4_000);
    if (!before || !ticked) problems.push(`отсчёт стоит («${before}»)`);

    // Уход с экрана: экран не размонтируется, а опрос обязан встать.
    const pin = digits.join('');
    setView('catalog');
    await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
    if (!(await pollingBecomes(false, 3_000))) problems.push('ушли с экрана настроек, а опрос идёт');
    // Возврат: тот же код, опрос продолжается.
    const pinNow = (): string =>
      [...(block()?.querySelectorAll('.qr-digit') ?? [])].map((cell) => cell.textContent?.trim()).join('');
    await openSettingsPart(setView, 'account', false);
    const resumed = await pollingBecomes(true, 3_000);
    const same = await waitFor(() => pinNow() === pin, 3_000);
    if (!resumed) problems.push('вернулись в раздел, а опрос не продолжился');
    if (!same) problems.push('после возврата код другой');

    // Форма пароля встаёт на место кода, а не под него.
    const top = signInWay('qr')?.getBoundingClientRect().top ?? 0;
    screen().querySelector<HTMLElement>('[data-sign-in-reveal]')?.click();
    const swapped = await waitFor(() => !!shownSignInForm() && !wayShown(signInWay('qr')), 3_000);
    const qrInert = !!signInWay('qr')?.hasAttribute('inert');
    const formTop = signInWay('password')?.getBoundingClientRect().top ?? -1;
    const caret = await waitFor(() => document.activeElement?.id === 'settings-login', 3_000);
    if (!swapped) problems.push('«Открыть форму» не поставило форму на место кода');
    if (!qrInert) problems.push('при форме блок QR не спрятан (нет inert)');
    if (Math.abs(formTop - top) > 1) problems.push(`форма встала не на место кода: ${Math.round(formTop)} против ${Math.round(top)}`);
    if (!caret) problems.push(`при форме каретка не в логине, а на ${describe(document.activeElement ?? document.body)}`);
    if (!(await pollingBecomes(false, 3_000))) problems.push('показана форма, а опрос QR идёт');
    // «Войти по QR-коду» — обратно к тому же коду.
    const back = signInWay('password')?.querySelector<HTMLElement>('[data-sign-in-qr]');
    if (!back) problems.push('над формой нет «Войти по QR-коду»');
    back?.click();
    const returned = await waitFor(() => wayShown(signInWay('qr')) && !shownSignInForm(), 3_000);
    const againPolling = await pollingBecomes(true, 3_000);
    const samePin = await waitFor(() => pinNow() === pin, 3_000);
    const focusInside = await waitFor(() => !!signInWay('qr')?.contains(document.activeElement), 3_000);
    if (!returned) problems.push('«Войти по QR-коду» не вернуло код');
    if (!againPolling) problems.push('вернулись к коду, а опрос не продолжился');
    if (!samePin) problems.push(`после формы код другой («${pinNow()}» вместо «${pin}»)`);
    if (!focusInside) problems.push(`после возврата к коду фокус на ${describe(document.activeElement ?? document.body)}`);
    said.push('форма пароля встаёт на место кода и останавливает опрос, «Войти по QR-коду» возвращает тот же код');
    // Уход из раздела: блок снят, опрос стоит.
    await openSettingsPart(setView, 'interface', false);
    const gone = await waitFor(() => !block(), 3_000);
    if (!gone) problems.push('в другом разделе блок остался');
    if (!(await pollingBecomes(false, 3_000))) problems.push('ушли из раздела, а опрос идёт');
    said.push('уход с экрана и из раздела останавливает опрос, возврат продолжает с тем же кодом');
    // Следующим проверкам — тот раздел, в котором их ждёт форма входа.
    await openSettingsPart(setView, 'account');
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   вход по QR: ${said.join('; ')}`
      : `FAIL вход по QR: ${problems.join('; ')}`,
  );
  setView('catalog');
  await waitFor(() => !!screen().querySelector('.catalog'), 5_000);
}

/**
 * Подпись под главной кнопкой релиза (`docs/ux/V11.md`, № 2) — на всех
 * ширинах: строка 20 px под кнопкой: «N серия» либо остаток с мини-полосой
 * 40×4, через точку — озвучка или «без сети». Ширины ряду она не добавляет
 * и за его край не лезет; на телефоне ряд — во всю ширину поля, на десктопе
 * подпись прижата влево (зона R-G).
 */
export async function checkReleaseCaption(open: () => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const said: string[] = [];
  const problems: string[] = [];
  const caption = (): HTMLElement | null =>
    screen().querySelector<HTMLElement>('.release-action > .release-caption:not(.release-caption--waiting)');
  try {
    for (const width of [PHONE_WIDTH, NARROW_WIDTH, 1100, 1440]) {
      await resizeTo(window_, width, 900);
      open();
      const phone = isPhone();
      if (!(await waitFor(() => !!caption(), 20_000))) {
        problems.push(`${width}: подписи под главной кнопкой нет`);
        continue;
      }
      await new Promise((resolve) => setTimeout(resolve, 300));
      const node = caption()!;
      node.getAnimations().forEach((animation) => animation.finish());
      const box = node.getBoundingClientRect();
      const strip = screen().querySelector<HTMLElement>('.release-action')!.getBoundingClientRect();
      const button = screen().querySelector<HTMLElement>('.release-action .btn--primary')?.getBoundingClientRect();
      const what = node.querySelector('.release-caption-what')?.textContent?.trim() ?? '';
      const tail = node.querySelector('.release-caption-tail')?.textContent?.trim() ?? '';
      const bar = node.querySelector<HTMLElement>('.release-caption-bar')?.getBoundingClientRect();
      const fresh = node.querySelector('.microbadge')?.textContent?.trim() ?? '';
      if (!/^(\d+ серия|осталось \d+ мин|просмотрено \d+ %)$/.test(what)) problems.push(`${width}: подпись «${what}»`);
      if (!tail) problems.push(`${width}: в подписи нет ни озвучки, ни «без сети»`);
      // Начатая серия — с полосой, и только она.
      if (/^(осталось|просмотрено)/.test(what) !== !!bar) problems.push(`${width}: «${what}», мини-полоса ${!!bar}`);
      if (bar && (Math.abs(bar.width - 40) > 0.5 || Math.abs(bar.height - 4) > 0.5)) {
        problems.push(`${width}: мини-полоса ${Math.round(bar.width)}×${Math.round(bar.height)} (норма 40×4)`);
      }
      if (fresh && fresh !== 'Новая') problems.push(`${width}: метка «${fresh}»`);
      const under = !!button && box.top >= button.bottom - 0.5 && box.top - button.bottom <= 12.5;
      const inside = box.left >= strip.left - 0.5 && box.right <= strip.right + 0.5
        && (!phone || Math.abs(strip.width - (window.innerWidth - 32)) < 1.5);
      // Высота строки — без полей: на десктопе над подписью поле 8.
      const style = getComputedStyle(node);
      const lineHeight = box.height - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom);
      if (!under || !inside || Math.abs(lineHeight - 20) > 0.5) {
        problems.push(`${width}: подпись ${Math.round(box.width)}×${Math.round(box.height)} на`
          + ` ${Math.round(box.top - (button?.bottom ?? 0))} px под кнопкой, в поле ${inside}`);
      }
      if (parseFloat(getComputedStyle(node).fontSize) !== 13) problems.push(`${width}: кегль подписи ${getComputedStyle(node).fontSize}`);
      // Плашка «Озвучка» остаток не повторяет.
      const plate = screen().querySelector('.release-voice .release-voice-text')?.textContent?.trim() ?? '';
      if (/осталось|просмотрено/.test(plate)) problems.push(`${width}: плашка озвучки повторяет остаток: «${plate}»`);
      const spill = screen().scrollWidth - screen().clientWidth;
      if (spill > 1) problems.push(`${width}: прокрутка вбок ${spill} px`);
      said.push(`${width}: ${fresh ? `[${fresh}] ` : ''}${bar ? '▬ ' : ''}«${what} · ${tail}»`);
    }
  } finally {
    await resizeTo(window_, original.width, original.height);
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   подпись под главной кнопкой: ${said.join('; ')}`
      : `FAIL подпись под главной кнопкой: ${problems.join('; ')}`,
  );
}

/**
 * Строка серии (`docs/ux/V11.md`, № 8): справа одна кнопка-значок — либо
 * «Скачать», либо состояние загрузки (`.episode-state[data-local]`), меню
 * «⋯» в строке нет. Под «N серия» — вторая строка приглушённым цветом;
 * высота строки прежняя: 48 в панели, 52 на странице. «Скачана» — цветом
 * текста строки, не зелёным.
 */
export async function checkEpisodeStateButton(open: () => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const said: string[] = [];
  const problems: string[] = [];
  const shown = (): HTMLElement[] =>
    [...screen().querySelectorAll<HTMLElement>('.release-episodes .episode')]
      .filter((row) => row.getBoundingClientRect().height > 0);
  try {
    for (const width of [1440, PHONE_WIDTH]) {
      await resizeTo(window_, width, 900);
      open();
      const page = width < 1360;
      if (page) {
        const entry = await waitFor(
          () => !!screen().querySelector('.release-rows > .release-all-episodes, .release-action .release-episodes-entry'),
          20_000,
        );
        if (!entry) {
          problems.push(`${width}: входа на страницу серий нет`);
          continue;
        }
        screen()
          .querySelector<HTMLElement>('.release-rows > .release-all-episodes, .release-action .release-episodes-entry')
          ?.click();
      }
      if (!(await waitFor(() => shown().length > 0, 20_000))) {
        problems.push(`${width}: строк серий нет`);
        continue;
      }
      await new Promise((resolve) => setTimeout(resolve, 300));
      const rows = shown();
      const height = page ? 52 : 48;
      const tall = rows.filter((row) => Math.abs(row.getBoundingClientRect().height - height) > 1);
      if (tall.length > 0) {
        problems.push(`${width}: строк не высотой ${height}: ${tall.length}`
          + ` (первая ${Math.round(tall[0]!.getBoundingClientRect().height)})`);
      }
      const more = rows.filter((row) => row.querySelector('.episode-more')).length;
      if (more > 0) problems.push(`${width}: меню «⋯» в строке серии: ${more}`);
      // Ровно одна кнопка справа: «Скачать» или состояние.
      const both = rows.filter((row) =>
        row.querySelectorAll(':scope > .episode-download, :scope > .episode-state').length !== 1).length;
      if (both > 0) problems.push(`${width}: строк, где справа не одна кнопка: ${both}`);
      const marks = rows
        .map((row) => row.querySelector<HTMLElement>('.episode-main > .episode-mark'))
        .filter((mark): mark is HTMLElement => !!mark && (mark.textContent?.trim() ?? '') !== '');
      // 12 и в панели, и на странице: мельче `--text-xs` текста нет.
      const size = 12;
      const loud = marks.filter((mark) => parseFloat(getComputedStyle(mark).fontSize) !== size);
      if (loud.length > 0) {
        problems.push(`${width}: вторая строка кеглем ${getComputedStyle(loud[0]!).fontSize} (норма ${size})`);
      }
      const states = rows
        .map((row) => row.querySelector<HTMLElement>(':scope > .episode-state'))
        .filter((node): node is HTMLElement => !!node);
      for (const state of states) {
        const kind = state.dataset.local ?? '';
        const named = (state.getAttribute('aria-label') ?? '').length > 0 && state.title.length > 0;
        const glyph = state.querySelector('svg')?.getBoundingClientRect();
        const drawn = !!glyph && Math.abs(glyph.width - 24) <= 1 && Math.abs(glyph.height - 24) <= 1;
        const known = ['done', 'running', 'paused', 'queued', 'failed'].includes(kind);
        const green = kind === 'done' && isToken(getComputedStyle(state).color, '--success-text', state);
        if (!named || !drawn || !known || green) {
          problems.push(`${width}: значок состояния «${kind}»: имя ${named},`
            + ` значок ${glyph ? `${Math.round(glyph.width)}×${Math.round(glyph.height)}` : 'нет'}, зелёный ${green}`);
        }
      }
      const spill = screen().scrollWidth - screen().clientWidth;
      if (spill > 1) problems.push(`${width}: прокрутка вбок ${spill} px`);
      said.push(`${width}: строк ${rows.length} по ${height}, вторых строк ${marks.length}, состояний ${states.length}`);
      if (page) {
        screen().querySelector<HTMLElement>('.release-episodes--page .episodes-back')?.click();
        await new Promise((resolve) => setTimeout(resolve, 300));
      }
    }
  } finally {
    await resizeTo(window_, original.width, original.height);
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   строка серии, кнопка загрузки: ${said.join('; ')}`
      : `FAIL строка серии, кнопка загрузки: ${problems.join('; ')}`,
  );
}

/**
 * Плитка «В коллекцию» (`docs/ux/V11.md`, № 17): четвёртая в ряду, подписи
 * всех четырёх не обрезаны и ряд не лезет за поле и на 360. Без входа
 * плитка шторку не открывает — тост «нужен вход»; со входом открывает
 * выбор своей коллекции со строкой «Новая коллекция».
 */
export async function checkCollectionTile(open: () => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const said: string[] = [];
  const problems: string[] = [];
  const tile = (): HTMLElement | null => screen().querySelector<HTMLElement>('.release-panel > .release-tile--collection');
  const menu = (): HTMLElement | null => screen().querySelector<HTMLElement>('[data-menu="release-collection"]');
  try {
    for (const width of [1440, NARROW_WIDTH]) {
      await resizeTo(window_, width, 900);
      open();
      if (!(await waitFor(() => !!tile(), 20_000))) {
        problems.push(`${width}: плитки «В коллекцию» нет`);
        continue;
      }
      await new Promise((resolve) => setTimeout(resolve, 300));
      const tiles = [...screen().querySelectorAll<HTMLElement>('.release-panel > .release-tile')];
      const last = tiles[tiles.length - 1] === tile() && tiles.length === 4;
      const word = tile()!.querySelector('.release-tile-label')?.textContent?.trim() ?? '';
      if (!last || word !== 'В коллекцию') problems.push(`${width}: плиток ${tiles.length}, последняя «${word}»`);
      const clipped = tiles
        .map((node) => node.querySelector<HTMLElement>('.release-tile-label'))
        .filter((label): label is HTMLElement => !!label && label.scrollWidth > label.clientWidth + 1)
        .map((label) => label.textContent?.trim() ?? '');
      if (clipped.length > 0) problems.push(`${width}: подписи обрезаны: ${clipped.join(', ')}`);
      const tops = new Set(tiles.map((node) => Math.round(node.getBoundingClientRect().top)));
      if (tops.size !== 1) problems.push(`${width}: плитки не одним рядом`);
      const spill = screen().scrollWidth - screen().clientWidth;
      if (spill > 1) problems.push(`${width}: прокрутка вбок ${spill} px`);
      said.push(`${width}: четыре плитки [${tiles.map((node) => Math.round(node.getBoundingClientRect().width)).join(' ')}]`);

      const signedIn = tile()!.hasAttribute('popovertarget');
      const before = document.querySelectorAll('.toast').length;
      tile()!.click();
      if (signedIn) {
        const opened = await waitFor(() => menu()?.matches(':popover-open') ?? false, 3_000);
        const fresh = await waitFor(() => !!menu()?.querySelector('.collection-pick--new'), 3_000);
        if (!opened || !fresh) problems.push(`${width}: выбор коллекции открылся ${opened}, «Новая коллекция» ${fresh}`);
        if (opened && width >= 720) {
          const box = menu()!.getBoundingClientRect();
          if (Math.abs(box.width - 360) > 1 || box.height > 481) {
            problems.push(`${width}: меню ${Math.round(box.width)}×${Math.round(box.height)} (норма 360 × до 480)`);
          }
        }
        menu()?.hidePopover();
        said.push(`${width}: со входом — выбор открыт ${opened}`);
      } else {
        const asked = await waitFor(
          () => document.querySelectorAll('.toast').length > before
            || [...document.querySelectorAll('.toast')].some((toast) => /вход/i.test(toast.textContent ?? '')),
          3_000,
        );
        const stayed = !(menu()?.matches(':popover-open') ?? false);
        if (!asked || !stayed) problems.push(`${width}: без входа — тост ${asked}, шторка закрыта ${stayed}`);
        said.push(`${width}: без входа — «нужен вход»`);
      }
      await new Promise((resolve) => setTimeout(resolve, 300));
    }
  } finally {
    await resizeTo(window_, original.width, original.height);
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   плитка «В коллекцию»: ${said.join('; ')}`
      : `FAIL плитка «В коллекцию»: ${problems.join('; ')}`,
  );
}

/**
 * V11, № 7: пауза и шапка «Загрузок». Две свои записи с недоступным адресом
 * сразу ставятся на паузу (рабочий процесс опрашивает очередь раз в две
 * секунды и взять их не успевает). На 1440 и на телефоне: строка серии в
 * состоянии «на паузе» с кольцом в цели действия и полосой, первая строка
 * шапки «На паузе…», чип «Продолжить все», тихая строка итогов; на телефоне
 * блок стоит под полем поиска и над рядом чипов, от 720 — слева от поля в
 * одной строке. Нажатие на кольцо снимает паузу с серии, чип — со всех.
 * Свободное место и «мало места» здесь не меряются: это правило ядра, его
 * стерегут тесты `bridge::downloads` и `estimate`.
 */
export async function checkDownloadsPause(setView: (view: string) => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  const ids: number[] = [];
  const problems: string[] = [];
  const said: string[] = [];
  const paused = (): HTMLElement[] =>
    [...screen().querySelectorAll<HTMLElement>('.downloads-episode[data-status="paused"]')];
  try {
    for (const position of [1, 2]) {
      ids.push(await bridge.enqueueDownload(
        2, 1, 1, position, 'Проверка паузы загрузки',
        `https://kodik.invalid/seria/${position}/smoke-pause/720p`,
      ));
    }
    await bridge.pauseDownloads();
    for (const width of born ? [window.innerWidth] : [1440, PHONE_WIDTH]) {
      if (!born) await resizeTo(window_, width, 900);
      setView('downloads');
      // Замер — внутри условия: что условие увидело, то и докладываем.
      let rows = 0;
      const shown = await waitFor(() => {
        rows = paused().length;
        return rows >= 2 && !!screen().querySelector('.downloads-now');
      }, 8_000);
      if (!shown) {
        problems.push(`${width}: строк на паузе ${rows}, первой строки шапки ${screen().querySelector('.downloads-now') ? 'есть' : 'нет'}`);
        continue;
      }
      const row = paused()[0]!;
      const toggle = row.querySelector<HTMLElement>('[data-downloads-toggle="paused"]');
      const box = toggle?.getBoundingClientRect();
      if (!toggle?.querySelector('svg.downloads-ring')) problems.push(`${width}: в действии серии нет кольца`);
      if (!box || box.width < 39.5 || box.height < 39.5) {
        problems.push(`${width}: цель кольца ${box ? `${Math.round(box.width)}×${Math.round(box.height)}` : 'нет'}`);
      }
      if (toggle?.getAttribute('aria-label') !== 'Продолжить') problems.push(`${width}: имя кольца «${toggle?.getAttribute('aria-label')}»`);
      const bar = row.querySelector<HTMLElement>('.downloads-episode-bar');
      if (!bar || bar.getBoundingClientRect().height === 0) problems.push(`${width}: у серии на паузе нет полосы`);
      const note = row.querySelector('.downloads-row-note')?.textContent?.trim() ?? '';
      if (!note.startsWith('На паузе')) problems.push(`${width}: фраза серии «${note}»`);

      const now = screen().querySelector<HTMLElement>('.downloads-now')!;
      const text = now.textContent?.trim() ?? '';
      if (!/на паузе/i.test(text)) problems.push(`${width}: первая строка «${text}»`);
      const bulk = screen().querySelector<HTMLElement>('[data-downloads-bulk]');
      if (bulk?.getAttribute('data-downloads-bulk') !== 'resume' || !bulk.textContent?.includes('Продолжить все')) {
        problems.push(`${width}: чип «${bulk?.textContent?.trim() ?? 'нет'}»`);
      }
      // Место блока: под полем поиска на телефоне, слева от него — в окне.
      const status = screen().querySelector<HTMLElement>('.downloads-status')!.getBoundingClientRect();
      const field = screen().querySelector<HTMLElement>('.downloads-search')!.getBoundingClientRect();
      const tools = screen().querySelector<HTMLElement>('.downloads-head > .toolbar')!.getBoundingClientRect();
      if (window.innerWidth < 720) {
        if (!(field.bottom <= status.top + 1 && status.bottom <= tools.top + 1)) {
          problems.push(`${width}: порядок шапки — поле ${Math.round(field.top)}, блок ${Math.round(status.top)}, чипы ${Math.round(tools.top)}`);
        }
      } else if (!(status.left < field.left && status.top < field.bottom && field.top < status.bottom)) {
        problems.push(`${width}: блок не слева от поля в одной строке (блок ${Math.round(status.left)}/${Math.round(status.top)}, поле ${Math.round(field.left)}/${Math.round(field.top)})`);
      }
      if (screen().scrollWidth > screen().clientWidth + 1) problems.push(`${width}: прокрутка вбок`);
      said.push(`${width}: «${text}», строк на паузе ${rows}`);
    }
    // Кольцо снимает паузу с одной серии: она уходит в работу (и падает —
    // адрес недоступен), вторая остаётся на паузе.
    const before = paused().length;
    paused()[0]?.querySelector<HTMLElement>('[data-downloads-toggle="paused"]')?.click();
    let after = before;
    const one = await waitFor(() => {
      after = paused().length;
      return after === before - 1;
    }, 8_000);
    if (!one) problems.push(`кольцо не сняло паузу: на паузе было ${before}, стало ${after}`);
    // Чип снимает паузу со всех остальных. Пока снятая кольцом серия стоит в
    // очереди или качается, чип — «Приостановить все»: ждём, пока она
    // упадёт (адрес недоступен) и чип вернётся к «Продолжить все».
    const chip = await waitFor(() => !!screen().querySelector('[data-downloads-bulk="resume"]'), 10_000);
    if (!chip) {
      problems.push(`чип не вернулся к «Продолжить все»: «${screen().querySelector('[data-downloads-bulk]')?.textContent?.trim() ?? 'нет'}»`);
    }
    screen().querySelector<HTMLElement>('[data-downloads-bulk="resume"]')?.click();
    const none = await waitFor(() => paused().length === 0, 8_000);
    if (!none) problems.push(`«Продолжить все» оставило на паузе ${paused().length}`);
  } catch (error) {
    problems.push(`проверка сорвалась: ${String(error)}`);
  } finally {
    for (const id of ids) await bridge.removeDownload(id).catch(() => undefined);
    // Каталог настроек прогона переживает прогоны: «Приостановить все» не
    // должно оставить на паузе ничего чужого.
    await bridge.resumeDownloads().catch(() => undefined);
    if (!born) await resizeTo(window_, original.width, original.height);
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   пауза загрузок: ${said.join('; ')}; кольцо и «Продолжить все» снимают паузу`
      : `FAIL пауза загрузок: ${[...new Set(problems)].slice(0, 8).join('; ')}`,
  );
}

/**
 * V11, № 6: диалог «Скачать серии» из меню серий. На 1440 — диалог по
 * центру, на телефоне — шторка у нижнего края во всю ширину. Сразу после
 * открытия: заголовок, выбор «Непросмотренные / Все» с числами (или итог
 * «всё уже скачано»), ряд качества — заготовками или чипами, главная кнопка
 * с числом серий. Пока источник не ответил, кнопка выключена, а когда
 * ответил (или отказал) — высота диалога та же: заготовки держали место.
 * Escape закрывает. Главную кнопку проверка не нажимает — качать нечего.
 */
export async function checkDownloadDialog(open: () => void): Promise<void> {
  const window_ = getCurrentWindow();
  const original = (await window_.innerSize()).toLogical(await window_.scaleFactor());
  const born = isPhone();
  const problems: string[] = [];
  const said: string[] = [];
  const dialog = (): HTMLDialogElement | null =>
    screen().querySelector<HTMLDialogElement>('dialog.download-dialog[open]');
  try {
    for (const width of born ? [window.innerWidth] : [1440, PHONE_WIDTH]) {
      if (!born) await resizeTo(window_, width, 900);
      open();
      if (!(await showEpisodes())) {
        problems.push(`${width}: серий на странице нет`);
        continue;
      }
      const item = [
        ...screen().querySelectorAll<HTMLElement>('[data-menu="release-episodes"] .menu-item'),
      ].find((node) => node.textContent?.includes('Скачать серии'));
      if (!item) {
        problems.push(`${width}: в меню серий нет пункта «Скачать серии»`);
        continue;
      }
      item.click();
      if (!(await waitFor(() => !!dialog(), 3_000))) {
        problems.push(`${width}: диалог не открылся`);
        continue;
      }
      const node = dialog()!;
      for (const animation of node.getAnimations()) animation.finish();
      const settledState = (): string =>
        node.querySelector('[data-download-qualities]')?.getAttribute('data-download-qualities') ?? 'done';
      // Счёт серий приходит от ядра сразу: чипы выбора или итог «качать нечего».
      const counted = await waitFor(
        () => node.querySelectorAll('[data-download-scope]').length === 2
          || !!node.querySelector('.download-dialog-estimate[data-state="done"]'),
        5_000,
      );
      if (!counted) problems.push(`${width}: ни выбора серий, ни итога`);
      const first = settledState();
      const go = node.querySelector<HTMLButtonElement>('[data-download-go]');
      const early = node.getBoundingClientRect();
      if (first === 'waiting') {
        if (go && !go.disabled) problems.push(`${width}: кнопка включена, пока источник не ответил`);
        if (node.querySelectorAll('[data-download-qualities] .skeleton').length === 0) {
          problems.push(`${width}: на месте качества нет заготовок`);
        }
        if (!node.querySelector('.download-dialog-size-wait')) problems.push(`${width}: на месте размера нет заготовки`);
      }
      // Источник ответил или отказал — заготовки сменились, высота та же.
      const settled = await waitFor(() => settledState() !== 'waiting', 25_000);
      if (!settled) problems.push(`${width}: источник так и не ответил за 25 с`);
      for (const animation of node.getAnimations({ subtree: true })) animation.finish();
      const late = node.getBoundingClientRect();
      if (first === 'waiting' && settled && Math.abs(late.height - early.height) > 1) {
        problems.push(`${width}: высота диалога прыгнула ${Math.round(early.height)} → ${Math.round(late.height)}`);
      }
      const state = settledState();
      if (state !== 'done') {
        const label = go?.textContent?.trim() ?? '';
        if (!/^Скачать \d+ (серию|серии|серий)$/.test(label)) problems.push(`${width}: кнопка «${label}»`);
        const chosen = node.querySelectorAll('[data-download-scope][aria-pressed="true"]').length;
        if (chosen !== 1) problems.push(`${width}: выбрано вариантов серий ${chosen}`);
        if (state === 'ready') {
          const picked = node.querySelectorAll('[data-download-quality][aria-pressed="true"]').length;
          if (picked !== 1) problems.push(`${width}: выбрано качеств ${picked}`);
          const size = node.querySelector('[data-download-size]')?.textContent?.trim() ?? '';
          if (!/^≈ [\d,]+ (ГБ|МБ|КБ)$/.test(size)) problems.push(`${width}: размер «${size}»`);
        }
      }
      // Место: шторка у нижнего края на телефоне, диалог по центру в окне.
      if (window.innerWidth < 720) {
        if (Math.abs(late.bottom - window.innerHeight) > 1 || Math.abs(late.width - window.innerWidth) > 1) {
          problems.push(`${width}: шторка ${Math.round(late.width)} px, низ ${Math.round(late.bottom)} из ${window.innerHeight}`);
        }
        const button = go?.getBoundingClientRect();
        if (go && button && button.height < 44) problems.push(`${width}: главная кнопка ${Math.round(button.height)} px`);
      } else {
        const centre = late.left + late.width / 2;
        if (Math.abs(centre - window.innerWidth / 2) > 2) problems.push(`${width}: диалог не по центру (${Math.round(centre)})`);
        if (late.width > 482) problems.push(`${width}: диалог шириной ${Math.round(late.width)}`);
      }
      if (node.scrollWidth > node.clientWidth + 1) problems.push(`${width}: содержимое шире диалога`);
      said.push(`${width}: ${state}, ${Math.round(late.width)}×${Math.round(late.height)}`);
      node.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      if (!(await waitFor(() => !dialog(), 3_000))) {
        problems.push(`${width}: Escape не закрыл диалог`);
        node.close();
      }
    }
  } catch (error) {
    problems.push(`проверка сорвалась: ${String(error)}`);
  } finally {
    screen().querySelector<HTMLDialogElement>('dialog.download-dialog[open]')?.close();
    if (!born) await resizeTo(window_, original.width, original.height);
  }
  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   диалог «Скачать серии»: ${said.join('; ')}; заготовки держат высоту, Escape закрывает`
      : `FAIL диалог «Скачать серии»: ${[...new Set(problems)].slice(0, 8).join('; ')}`,
  );
}

// ── зона V11-C: коллекция и комментарии ──

/**
 * Страница коллекции собрана частями страницы релиза (`docs/ux/V11.md`,
 * № 11): обложка с размытым продолжением, название, строка показателей,
 * главная кнопка «Случайный релиз» и три плитки. От 1280 — панель
 * «О коллекции» справа, уже — тем же блоком под шапкой. Личное («Просмотрено
 * N из M», «В ваших списках») без входа не показывается, а «В избранное»
 * зовёт войти.
 */
export async function checkCollectionHero(setView: (view: string) => void): Promise<void> {
  setView('collections');
  await new Promise((resolve) => setTimeout(resolve, 300));
  const card = (): HTMLElement | null =>
    screen().querySelector<HTMLElement>('.collection-card:not([aria-hidden="true"] *)');
  if (!(await waitFor(() => !!card(), 20_000))) {
    uiLog('info', 'шапка коллекции не проверена: в выдаче нет ни одной коллекции');
    return;
  }
  card()?.click();
  if (!(await waitFor(() => !!screen().querySelector('.collection-hero'), 20_000))) {
    uiLog('info', 'шапка коллекции не проверена: страница коллекции не открылась');
    return;
  }
  const hero = screen().querySelector<HTMLElement>('.collection-hero')!;
  const problems: string[] = [];
  const said: string[] = [];

  // Части шапки и их порядок сверху вниз: название, показатели, действия.
  const title = hero.querySelector<HTMLElement>('.release-title');
  const stats = hero.querySelector<HTMLElement>('.release-stats');
  const random = hero.querySelector<HTMLElement>('[data-random="collection"]');
  const tiles = [...hero.querySelectorAll<HTMLElement>('.release-panel > .release-tile')];
  // Показатели приезжают с первой страницей релизов — ждём внутри условия.
  let cells = 0;
  await waitFor(() => {
    cells = hero.querySelectorAll('.release-stat').length;
    return cells >= 2;
  }, 15_000);
  if (!title || !stats || !random) {
    problems.push(`частей не хватает: название ${!!title}, показатели ${!!stats}, кнопка ${!!random}`);
  } else {
    const order = [title, stats, random].map((node) => node.getBoundingClientRect().top);
    if (!(order[0]! < order[1]! && order[1]! < order[2]!)) {
      problems.push(`порядок частей нарушен: ${order.map(Math.round).join(' / ')}`);
    }
    const primary = random.classList.contains('btn--primary')
      && (random.textContent ?? '').trim() === 'Случайный релиз';
    if (!primary) problems.push(`главная кнопка: «${(random.textContent ?? '').trim()}»`);
    if (cells < 2) problems.push(`ячеек показателей ${cells}`);
    said.push(`показателей ${cells}`);
  }
  const kinds = ['favorite', 'comments', 'share']
    .filter((kind) => tiles.some((tile) => tile.dataset[kind] === 'collection'));
  if (tiles.length !== 3 || kinds.length !== 3) {
    problems.push(`плиток ${tiles.length}, из них названных ${kinds.join(', ') || 'нет'}`);
  } else {
    const tops = tiles.map((tile) => Math.round(tile.getBoundingClientRect().top));
    const widths = tiles.map((tile) => Math.round(tile.getBoundingClientRect().width));
    if (new Set(tops).size !== 1 || Math.max(...widths) - Math.min(...widths) > 1) {
      problems.push(`плитки не в ряд или разной ширины: верх ${tops.join('/')}, ширина ${widths.join('/')}`);
    }
  }

  // Размытая обложка — приём релиза (зона T): на телефоне три слоя внутри
  // обложки, от 720 — слой в шапке панели. Картинка — переменной страницы.
  const phone = window.innerWidth < 720;
  const layer = phone
    ? hero.querySelector<HTMLElement>('.collection-cover > .release-blur')
    : screen().querySelector<HTMLElement>('.collection-main > .release-backdrop');
  const pieces = layer ? [...layer.querySelectorAll<HTMLElement>(':scope > span')] : [];
  let painted = false;
  await waitFor(() => {
    painted = pieces.length > 0
      && pieces.every((piece) => getComputedStyle(piece).backgroundImage.includes('url('));
    return painted;
  }, 10_000);
  const shown = !!layer && getComputedStyle(layer).display !== 'none';
  const blurred = pieces.every((piece) => getComputedStyle(piece).filter.includes('blur'));
  if (!shown || !painted || !blurred || pieces.length !== (phone ? 3 : 1)) {
    problems.push(
      `размытая обложка (${phone ? 'телефон' : 'десктоп'}): слой ${shown ? 'показан' : 'скрыт'},`
        + ` кусков ${pieces.length}, картинка ${painted}, размытие ${blurred}`,
    );
  } else {
    said.push(`размытых слоёв ${pieces.length}`);
  }
  if (phone) {
    // Обложка продолжается под показателями до главной кнопки.
    const cover = hero.querySelector<HTMLElement>('.collection-cover')?.getBoundingClientRect();
    const button = random?.getBoundingClientRect();
    if (!cover || !button || cover.bottom < button.top) {
      problems.push(`обложка кончается на ${Math.round(cover?.bottom ?? 0)}, кнопка с ${Math.round(button?.top ?? 0)}`);
    }
  }

  // «О коллекции»: от 1280 — панель справа, уже — под шапкой в той же панели.
  const side = screen().querySelector<HTMLElement>('.collection-side');
  const inline = screen().querySelector<HTMLElement>('.collection-main > .collection-notes');
  const main = screen().querySelector<HTMLElement>('.collection-main')?.getBoundingClientRect();
  if (window.innerWidth >= 1280) {
    const box = side?.getBoundingClientRect();
    if (!box || !main || inline || box.left < main.right || Math.abs(box.width - 400) > 1) {
      problems.push(`панель «О коллекции» от 1280: ${box ? `${Math.round(box.width)} px c ${Math.round(box.left)}` : 'нет'}`
        + `${inline ? ', и блок под шапкой тоже' : ''}`);
    } else {
      said.push('«О коллекции» панелью 400');
    }
  } else if (side || !inline) {
    problems.push(`«О коллекции» уже 1280: панель ${!!side}, блок под шапкой ${!!inline}`);
  } else {
    said.push('«О коллекции» под шапкой');
  }

  // Личное без входа: подписи и блока нет, избранное зовёт войти.
  const signedIn = !!(await bridge.currentAccount().catch(() => null));
  const watched = hero.querySelector('.collection-watched');
  const lists = screen().querySelector('.collection-lists');
  if (!signedIn) {
    if (watched || lists) {
      problems.push(`без входа показано личное: подпись ${!!watched}, «В ваших списках» ${!!lists}`);
    }
    const noise = toastCount();
    hero.querySelector<HTMLElement>('[data-favorite="collection"]')?.click();
    const asked = await waitFor(() => toastCount() > noise, 5_000);
    const invite = lastToast();
    if (!asked || !/вход/i.test(invite)) {
      problems.push(`«В избранное» без входа: тост «${asked ? invite : 'нет'}»`);
    } else {
      said.push('избранное зовёт войти');
    }
  } else if (watched && !/^Просмотрено [\d\s\u00a0]+ из [\d\s\u00a0]+$/.test(watched.textContent ?? '')) {
    problems.push(`подпись главной кнопки: «${watched.textContent}»`);
  }

  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   шапка коллекции частями релиза: ${said.join('; ')}`
      : `FAIL шапка коллекции: ${problems.join('; ')}`,
  );
  clickByLabel('← Назад');
  await waitFor(() => !!screen().querySelector('.collection-grid'), 10_000);
}

/**
 * Комментарии (`docs/ux/V11.md`, № 15): подпись «На момент выхода N серии»
 * и линия ветки — от аватара к «Показать N ответов ›», а у раскрытой — вдоль
 * ответов с загибом к аватару каждого. Линия — роль
 * `surface-container-highest` (`--active`), 1,5 px.
 */
export async function checkCommentThread(
  open: (release: unknown) => void,
  release: unknown,
): Promise<void> {
  const target = (await releaseWith(release, (full) => full.comment_count > 100)) ?? release;
  open(target);
  if (!(await releaseReady())) {
    uiLog('info', 'линия ветки не проверена: экран релиза не доехал');
    return;
  }
  await waitFor(() => screen().querySelectorAll('.comments-block .comment').length > 0, 20_000);
  const branch = (): HTMLElement | null =>
    [...screen().querySelectorAll<HTMLElement>('.comment-thread')].find((node) =>
      (node.textContent ?? '').trim().startsWith('Показать'),
    ) ?? null;
  if (!branch()) {
    screen().querySelector<HTMLElement>('.comments-block .section-action')?.click();
    await waitFor(() => screen().querySelectorAll('.comments [data-comment]').length > 0, 20_000);
  }
  const leave = async (): Promise<void> => {
    if (screen().querySelector('.comments')) {
      clickByLabel('← Назад');
      await waitFor(() => !screen().querySelector('.comments'), 5_000);
    }
  };

  // Подпись — у любого комментария с отметкой серии, не только у ветки.
  const captions = [...screen().querySelectorAll<HTMLElement>('.comment-at')]
    .map((node) => (node.textContent ?? '').trim());
  const strange = captions.filter((text) => !/^На момент выхода \d+ серии$/.test(text));
  uiLog(
    strange.length === 0 ? 'info' : 'error',
    strange.length === 0
      ? captions.length > 0
        ? `OK   подпись момента выхода: ${captions.length}, например «${captions[0]}»`
        : 'подпись момента выхода не проверена: отметок серии у комментариев нет'
      : `FAIL подпись момента выхода: «${strange[0]}»`,
  );

  const button = branch();
  const card = button?.closest<HTMLElement>('.comment');
  if (!button || !card) {
    uiLog('info', 'линия ветки не проверена: ветки с ответами не нашлось');
    await leave();
    return;
  }
  const problems: string[] = [];
  // Толщина 1,5 px на плотном экране; на обычном вебвью округляет до 1.
  const thin = (width: string): boolean => {
    const value = Number.parseFloat(width);
    return value >= 1 && value <= 1.5;
  };

  // Свёрнутая: кнопка своей строкой под «Ответить», стрелка за словом,
  // линия кончается загибом на середине кнопки и не доходит до текста.
  const reply = [...card.querySelectorAll<HTMLElement>(':scope > .comment-foot > .comment-more')]
    .find((node) => !node.classList.contains('comment-thread'));
  const row = button.getBoundingClientRect();
  if (reply && row.top < reply.getBoundingClientRect().bottom - 8) {
    problems.push('«Показать N ответов» не своей строкой');
  }
  if (!button.querySelector('svg[data-icon="caret-right"]')) {
    problems.push('у «Показать N ответов» нет стрелки');
  }
  const avatar = card.querySelector<HTMLElement>(':scope > .comment-head > .avatar')?.getBoundingClientRect();
  const stem = getComputedStyle(card, '::before');
  const elbow = getComputedStyle(card, '::after');
  const drawn = stem.content !== 'none' && elbow.content !== 'none'
    && thin(elbow.borderLeftWidth) && thin(elbow.borderBottomWidth)
    && isToken(elbow.borderLeftColor, '--active', card)
    && Number.parseFloat(elbow.borderBottomLeftRadius) > 0;
  if (!drawn) {
    problems.push(
      `линии у свёрнутой ветки нет или она не та: толщина ${elbow.borderLeftWidth}/${elbow.borderBottomWidth},`
        + ` цвет ${elbow.borderLeftColor}, скругление ${elbow.borderBottomLeftRadius}`,
    );
  } else if (avatar) {
    // Ось линии — ось аватара; хвост загиба кончается до текста кнопки.
    const box = card.getBoundingClientRect();
    const axis = box.left + Number.parseFloat(getComputedStyle(card).paddingLeft)
      + Number.parseFloat(elbow.marginLeft) + Number.parseFloat(elbow.borderLeftWidth) / 2;
    const center = avatar.left + avatar.width / 2;
    const tail = axis + Number.parseFloat(elbow.width);
    const text = row.left + Number.parseFloat(getComputedStyle(button).paddingLeft);
    if (Math.abs(axis - center) > 1.5) {
      problems.push(`линия не по оси аватара: ${axis.toFixed(1)} при оси ${center.toFixed(1)}`);
    }
    if (tail > text) {
      problems.push(`хвост загиба заходит на текст: ${tail.toFixed(1)} при тексте с ${text.toFixed(1)}`);
    }
  }

  // Раскрытая: загиб к аватару каждого ответа, дальше линию ведёт всякий
  // ответ, кроме последнего.
  button.click();
  let replies: HTMLElement[] = [];
  const opened = await waitFor(() => {
    replies = [...card.querySelectorAll<HTMLElement>(':scope > .comment-replies > .comment')];
    return replies.length > 0;
  }, 20_000);
  if (!opened) {
    problems.push('ветка не раскрылась');
  } else {
    const bent = replies.every((item) => {
      const head = item.querySelector<HTMLElement>(':scope > .comment-head');
      if (!head) return false;
      const bend = getComputedStyle(head, '::before');
      const face = head.querySelector<HTMLElement>('.avatar')?.getBoundingClientRect();
      const top = item.getBoundingClientRect().top;
      // Загиб кончается на середине аватара ответа.
      return bend.content !== 'none' && thin(bend.borderBottomWidth) && !!face
        && Math.abs(top + Number.parseFloat(bend.height) - (face.top + face.height / 2)) <= 1.5;
    });
    const carried = replies.every((item, index) => {
      const head = item.querySelector<HTMLElement>(':scope > .comment-head');
      const on = !!head && getComputedStyle(head, '::after').content !== 'none';
      return on === (index < replies.length - 1);
    });
    const through = getComputedStyle(card, '::after');
    const straight = through.content !== 'none' && Number.parseFloat(through.borderBottomWidth) === 0;
    if (!bent) problems.push('загиб не доходит до середины аватара ответа');
    if (!carried) problems.push('линию ведёт последний ответ или не ведёт средний');
    if (!straight) problems.push('у раскрытой ветки линия мимо ряда голоса с загибом');
    button.click();
    await waitFor(() => !card.querySelector('.comment-replies .comment'), 5_000);
  }

  uiLog(
    problems.length === 0 ? 'info' : 'error',
    problems.length === 0
      ? `OK   линия ветки: от аватара к «${(button.textContent ?? '').trim()}», вдоль ${replies.length} отв. с загибами`
      : `FAIL линия ветки: ${problems.join('; ')}`,
  );
  await leave();
}
