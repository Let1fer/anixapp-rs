/**
 * Ручные замеры плана плеера — M2 и M3 из `docs/PLAYER.md`.
 *
 * Полный экран своего контейнера и PiP из своей кнопки требуют настоящего
 * щелчка: синтетический `click` активации пользователя не даёт, и
 * самопроверка их честно проверить не может. Поэтому здесь не проверка, а
 * стенд: играющая серия в контейнере, кнопки по шагам и кнопки «да / нет»
 * для того, что видит только человек. Всё нажатое пишется в лог процесса
 * строками «ручной замер:», а `scripts/smoke.sh --manual=player` печатает
 * их сводкой.
 *
 * Запуск: `scripts/smoke.sh --manual=player`. Окно закрывает кнопка «Готово».
 */
import { bridge, closeWindow, invoke, uiLog } from './bridge';

/** Вендорный hls.js (план плеера, этап 1); страница его сама не грузит. */
const HLS_URL = '/vendor/hls-1.7.4.min.js';

interface HlsInstance {
  loadSource: (url: string) => void;
  attachMedia: (video: HTMLVideoElement) => void;
  destroy: () => void;
  on: (event: string, cb: (event: string, data: { fatal?: boolean; details?: string }) => void) => void;
  bufferController?: { mediaSource?: object | null };
}

type HlsConstructor = { new (config?: object): HlsInstance; version: string };

type Engine = 'mms' | 'mse' | 'native';

const ENGINES: [Engine, string][] = [
  ['mms', 'hls.js + ManagedMediaSource (как будет по умолчанию)'],
  ['mse', 'hls.js + обычный MediaSource'],
  ['native', 'родной HLS (video.src)'],
];

function loadHls(): Promise<HlsConstructor | null> {
  const ready = (window as unknown as { Hls?: HlsConstructor }).Hls;
  if (ready) return Promise.resolve(ready);
  return new Promise((resolve) => {
    const script = document.createElement('script');
    script.src = HLS_URL;
    script.onload = () => resolve((window as unknown as { Hls?: HlsConstructor }).Hls ?? null);
    script.onerror = () => resolve(null);
    document.head.append(script);
  });
}

/** Серия kodik через наш прокси — тот же путь, что у самопроверки. */
async function stream(): Promise<string> {
  const page = await bridge.searchReleases('наруто');
  const release = page.content[0];
  if (!release) throw new Error('поиск пуст');
  for (const voiceover of await bridge.voiceovers(release.id)) {
    const kodik = (await bridge.sources(release.id, voiceover.id)).find(
      (source) => source.name.toLowerCase() === 'kodik',
    );
    if (!kodik) continue;
    const episodes = await bridge.episodes(release.id, voiceover.id, kodik.id);
    const embed = episodes[0]?.url;
    if (!embed) continue;
    return (await bridge.preparePlayback(embed)).url;
  }
  throw new Error('ни у одной озвучки нет Kodik');
}

export async function runManualPlayer(): Promise<void> {
  uiLog('info', 'ручной замер: стенд открыт');
  const panel = document.createElement('section');
  panel.setAttribute('aria-label', 'Ручной замер плеера');
  panel.style.cssText =
    'position:fixed;inset:16px;z-index:2147483647;overflow:auto;padding:16px;border-radius:12px;'
    + 'background:#111;color:#eee;font:14px/1.45 system-ui;box-shadow:0 8px 40px #000a';
  panel.innerHTML = `
    <h2 style="margin:0 0 4px;font-size:18px">Ручной замер плеера — M2 и M3</h2>
    <p style="margin:0 0 12px;color:#aaa">Нажимайте по шагам. Всё нажатое пишется в лог; в конце — «Готово».</p>
    <div data-stage style="position:relative;width:min(640px,100%);aspect-ratio:16/9;background:#000;border-radius:8px;overflow:hidden">
      <video data-video muted playsinline style="width:100%;height:100%;display:block"></video>
      <div style="position:absolute;top:12px;left:12px;padding:4px 10px;border-radius:6px;background:#e5484d;color:#fff;font-weight:600">
        НАДСТРОЙКА — эту плашку видно?
      </div>
      <button data-exit style="position:absolute;bottom:12px;right:12px;padding:8px 14px;border:0;border-radius:6px;background:#fff;color:#111;font:inherit;cursor:pointer">
        Выйти из полного экрана
      </button>
      <div data-keys style="position:absolute;bottom:12px;left:12px;padding:4px 10px;border-radius:6px;background:#000a;color:#fff">клавиши: —</div>
    </div>
    <p data-status style="margin:8px 0;color:#aaa">Загрузка серии…</p>
    <fieldset style="border:1px solid #333;border-radius:8px;margin:12px 0;padding:8px 12px">
      <legend>Движок</legend>
      <div data-engines></div>
    </fieldset>
    <ol style="padding-left:20px;margin:0">
      <li style="margin:8px 0">
        <button data-step="fullscreen">Полный экран контейнера</button>
        — в полном экране нажмите F, J, K, L и пробел (счётчик внизу слева), затем «Выйти из полного экрана».
        <div>Красную плашку и кнопку «Выйти» было видно в полном экране?
          <button data-answer="M2 надстройка видна в полном экране: да">Да</button>
          <button data-answer="M2 надстройка видна в полном экране: нет">Нет</button></div>
      </li>
      <li style="margin:8px 0">
        <button data-step="pip">Картинка в картинке (PiP)</button>
        — повторите для каждого движка выше.
        <div>Видео вышло в отдельное окно и играет в нём?
          <button data-answer="M3 PiP: окно появилось и играет">Да, играет</button>
          <button data-answer="M3 PiP: окно появилось, но не играет">Окно есть, не играет</button>
          <button data-answer="M3 PiP: окна нет">Окна нет</button></div>
      </li>
    </ol>
    <ul data-log style="margin:12px 0;padding-left:20px;color:#9fd"></ul>
    <button data-done style="padding:10px 18px;border:0;border-radius:8px;background:#e5484d;color:#fff;font:inherit;font-weight:600;cursor:pointer">Готово — закрыть</button>
  `;
  document.body.append(panel);
  const pick = <T extends HTMLElement>(selector: string): T => panel.querySelector<T>(selector)!;
  const stage = pick<HTMLDivElement>('[data-stage]');
  const video = pick<HTMLVideoElement>('[data-video]');
  const status = pick<HTMLParagraphElement>('[data-status]');
  const list = pick<HTMLUListElement>('[data-log]');
  const keys = pick<HTMLDivElement>('[data-keys]');

  let engine: Engine = 'mms';
  const note = (line: string): void => {
    uiLog('info', `ручной замер: ${line}`);
    const item = document.createElement('li');
    item.textContent = line;
    list.append(item);
  };

  for (const [id, label] of ENGINES) {
    const row = document.createElement('label');
    row.style.cssText = 'display:block;margin:4px 0';
    row.innerHTML = `<input type="radio" name="engine" value="${id}" ${id === engine ? 'checked' : ''}> ${label}`;
    pick<HTMLDivElement>('[data-engines]').append(row);
  }

  let url = '';
  let hls: HlsInstance | null = null;
  const Hls = await loadHls();
  const attach = async (): Promise<void> => {
    hls?.destroy();
    hls = null;
    video.removeAttribute('src');
    video.load();
    if (engine === 'native') {
      video.src = url;
    } else if (Hls) {
      hls = new Hls({ preferManagedMediaSource: engine === 'mms' });
      hls.on('hlsError', (_event, data) => {
        if (data.fatal) note(`движок ${engine}: ошибка ${data.details ?? ''}`);
      });
      hls.loadSource(url);
      hls.attachMedia(video);
    } else {
      note('hls.js не загрузился — доступен только родной HLS');
    }
    await video.play().catch(() => undefined);
    const kind = hls?.bufferController?.mediaSource?.constructor.name ?? 'src';
    status.textContent = `Движок: ${engine} (${kind}), hls.js ${Hls?.version ?? 'нет'}`;
  };

  try {
    url = await stream();
    await attach();
    note(`серия играет, движок ${engine}`);
  } catch (error) {
    status.textContent = `Серия не загрузилась: ${String(error)}`;
    note(`серия не загрузилась: ${String(error)}`);
  }

  panel.addEventListener('change', (event) => {
    const input = event.target as HTMLInputElement;
    if (input.name !== 'engine') return;
    engine = input.value as Engine;
    void attach().then(() => note(`движок переключён: ${engine}`));
  });

  // Клавиши в полном экране: доходят ли они до страницы.
  let pressed: string[] = [];
  document.addEventListener('keydown', (event) => {
    if (!document.fullscreenElement) return;
    pressed.push(event.key === ' ' ? 'пробел' : event.key);
    keys.textContent = `клавиши: ${pressed.join(' ')}`;
  });
  document.addEventListener('fullscreenchange', () => {
    const element = document.fullscreenElement;
    if (element) {
      pressed = [];
      note(`полный экран: включён у ${element === stage ? 'контейнера' : element.tagName.toLowerCase()}`
        + ` ${Math.round(element.getBoundingClientRect().width)}×${Math.round(element.getBoundingClientRect().height)}`);
    } else {
      note(`полный экран: выключен; клавиши в нём — ${pressed.join(' ') || 'ни одной'}`);
    }
  });
  video.addEventListener('enterpictureinpicture', () => note(`PiP (${engine}): событие enterpictureinpicture`));
  video.addEventListener('leavepictureinpicture', () => note(`PiP (${engine}): событие leavepictureinpicture`));
  video.addEventListener('webkitpresentationmodechanged', () =>
    note(`PiP (${engine}): режим ${(video as unknown as { webkitPresentationMode?: string }).webkitPresentationMode}`));

  panel.addEventListener('click', (event) => {
    const target = (event.target as HTMLElement).closest<HTMLElement>('button');
    if (!target) return;
    if (target.dataset.answer) {
      note(`ответ (${engine}): ${target.dataset.answer}`);
      return;
    }
    if (target.hasAttribute('data-exit')) {
      void document.exitFullscreen?.().catch(() => undefined);
      return;
    }
    if (target.hasAttribute('data-done')) {
      note('стенд закрыт');
      setTimeout(() => void closeWindow(), 300);
      return;
    }
    // Оба шага зовутся прямо из обработчика щелчка: активация пользователя
    // живёт только в нём, и ради неё стенд и нужен.
    if (target.dataset.step === 'fullscreen') {
      stage.requestFullscreen().then(
        () => note('полный экран: requestFullscreen выполнен'),
        (error: unknown) => note(`полный экран: отказ — ${String(error)}`),
      );
    }
    if (target.dataset.step === 'pip') {
      const element = video as HTMLVideoElement & {
        webkitSupportsPresentationMode?: (mode: string) => boolean;
        webkitSetPresentationMode?: (mode: string) => void;
      };
      if (typeof element.requestPictureInPicture === 'function') {
        element.requestPictureInPicture().then(
          () => note(`PiP (${engine}): requestPictureInPicture выполнен`),
          (error: unknown) => {
            note(`PiP (${engine}): requestPictureInPicture отказ — ${String(error)}`);
            if (element.webkitSetPresentationMode) {
              element.webkitSetPresentationMode('picture-in-picture');
              note(`PiP (${engine}): пробую webkitSetPresentationMode,`
                + ` поддержка ${element.webkitSupportsPresentationMode?.('picture-in-picture')}`);
            }
          },
        );
      } else {
        note(`PiP (${engine}): requestPictureInPicture нет`);
      }
    }
  });

  // Для проверки самого стенда без человека: `&closeAfter=секунды`.
  const after = Number(new URLSearchParams(location.search).get('closeAfter'));
  if (after > 0) setTimeout(() => void closeWindow(), after * 1000);
}

/**
 * Ручной проход по своей панели плеера — список паритета (`docs/PLAYER.md`
 * §2, `docs/PLAYER-MANUAL.md`). Открывает релиз на фикстуре видео и
 * показывает в углу окна шаги с кнопками «да / нет». Всё, что можно
 * увидеть из скрипта — полный экран элемента, PiP, — пишется само.
 *
 * Запуск: `scripts/smoke.sh --manual=panel`.
 */
export async function runManualPanel(): Promise<void> {
  uiLog('info', 'ручной замер: проход по панели открыт');
  const hooks = window as unknown as {
    __anixSetView?: (view: string) => void;
    __anixOpenRelease?: (release: unknown) => void;
  };
  const deadline = Date.now() + 20_000;
  while (!hooks.__anixOpenRelease && Date.now() < deadline) {
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  await invoke('player_fixture', { order: { on: true } }).catch((error: unknown) =>
    uiLog('info', `ручной замер: фикстуры нет — ${String(error)}`),
  );
  const release = await bridge.release(20247).catch(() => null);
  if (release) hooks.__anixOpenRelease?.(release);

  const note = (line: string): void => uiLog('info', `ручной замер: ${line}`);
  document.addEventListener('fullscreenchange', () => {
    const element = document.fullscreenElement as HTMLElement | null;
    note(element
      ? `полный экран у ${element.matches('.player') ? 'контейнера плеера' : element.tagName.toLowerCase()}`
        + ` ${Math.round(element.getBoundingClientRect().width)}×${Math.round(element.getBoundingClientRect().height)}`
      : 'полный экран: выход');
  });
  document.addEventListener('enterpictureinpicture', () => note('PiP: окно открылось'), true);
  document.addEventListener('leavepictureinpicture', () => note('PiP: окно закрылось'), true);

  const steps: [string, string][] = [
    ['play', 'Нажмите серию 1 в списке. Видео играет, внизу своя панель (не родная)?'],
    ['fullscreen', 'Кнопка полного экрана (справа внизу): весь плеер на экране, панель и кнопки видны?'],
    ['keys', 'В полном экране: пробел, J, L, F работают (в том числе в русской раскладке)?'],
    ['esc', 'Esc выводит из полного экрана, фокус остаётся на кнопке полного экрана?'],
    ['dblclick', 'Двойной щелчок по видео: полный экран всего плеера (с панелью), а не голого видео?'],
    ['context', 'Правый щелчок по видео: родного меню видео нет?'],
    ['pip', 'Кнопка «Картинка в картинке»: видео в отдельном окне и играет? Верните окно назад.'],
    ['seek', 'Перемотка мышью по шкале, превью времени, громкость ползунком, скорость в ⚙ — всё работает?'],
    ['skip', 'Перемотайте на 0:06: «Пропустить опенинг» видна и переносит на 0:20?'],
    // Замер M5 (этап 4d): медиаклавиши нажимает только человек.
    ['media-keys', 'Пусть видео играет. Клавиша ⏯ (F8) ставит паузу и пускает, ⏭ (F9) — следующая серия? В логе «Media Session: …»'],
    ['now-playing', 'Пункт управления → «Сейчас играет»: там «N серия» и название релиза?'],
  ];
  const box = document.createElement('section');
  box.setAttribute('aria-label', 'Ручной проход по панели');
  box.style.cssText = 'position:fixed;left:12px;bottom:12px;z-index:2147483647;width:340px;max-height:60vh;overflow:auto;'
    + 'padding:12px;border-radius:10px;background:#111e;color:#eee;font:13px/1.4 system-ui;box-shadow:0 6px 30px #000a';
  box.innerHTML = '<b>Проход по панели плеера</b><p style="margin:4px 0 8px;color:#aaa">Отвечайте по шагам. В конце — «Готово».</p>';
  for (const [id, text] of steps) {
    const row = document.createElement('div');
    row.style.cssText = 'margin:6px 0';
    row.innerHTML = `<div>${text}</div>`;
    for (const answer of ['да', 'нет']) {
      const button = document.createElement('button');
      button.textContent = answer === 'да' ? 'Да' : 'Нет';
      button.style.cssText = 'margin:4px 6px 0 0';
      button.addEventListener('click', () => {
        note(`ответ ${id}: ${answer}`);
        row.style.opacity = '0.5';
      });
      row.append(button);
    }
    box.append(row);
  }
  const done = document.createElement('button');
  done.textContent = 'Готово — закрыть';
  done.style.cssText = 'margin-top:8px';
  done.addEventListener('click', () => {
    note('проход закрыт');
    setTimeout(() => void closeWindow(), 300);
  });
  box.append(done);
  document.body.append(box);

  // Для проверки самого стенда без человека: `&closeAfter=секунды`.
  const after = Number(new URLSearchParams(location.search).get('closeAfter'));
  if (after > 0) {
    setTimeout(() => {
      const state = document.querySelector<HTMLElement>('.player[data-player]')?.dataset.playerState ?? 'плеера нет';
      note(`стенд проверен без человека: релиз ${release ? 'открыт' : 'не открыт'}, плеер «${state}»`);
      void closeWindow();
    }, after * 1000);
  }
}
