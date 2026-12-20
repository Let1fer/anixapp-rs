// @ts-check
/**
 * Прослойка к движку видео (ADR-017, `docs/PLAYER.md` §4.2).
 *
 * Единственный JS плеера, кроме вендорного hls.js. Ничего не знает про
 * `invoke`, `__TAURI__` и про то, кто её вызвал: загружает источник,
 * ставит позицию, отдаёт события. Решения — восстанавливаться ли, что
 * разматывать — принимает `engine.rs` и ядро.
 *
 * hls.js грузится динамическим `import()` при первом открытии плеера, а
 * не со страницей: 370 КБ, которые нужны только тому, кто смотрит.
 */

/** Вендорная сборка с версией в имени: обновление — осознанное. */
const HLS_URL = '/vendor/hls.light-1.7.4.min.mjs';
/** Воркер перепаковки TS → fMP4. ESM-сборка встроенного воркера не несёт. */
const WORKER_URL = '/vendor/hls.worker-1.7.4.js';

/** @type {Promise<any> | null} */
let hlsModule = null;
/** Живых экземпляров hls.js — самопроверка следит, что плеер их отпускает. */
let alive = 0;

function loadHls() {
  if (!hlsModule) {
    hlsModule = import(/* @vite-ignore */ HLS_URL)
      .then((module) => module.default)
      .catch((error) => {
        hlsModule = null;
        throw error;
      });
  }
  return hlsModule;
}

/** Сколько экземпляров hls.js сейчас живы — во всём приложении. */
export function liveEngines() {
  return alive;
}

// Самопроверка смотрит снаружи, через DOM и окно (ADR-012): так она видит,
// что плеер, закрытый вместе с экраном, отпустил hls.js.
/** @type {any} */ (globalThis).__anixPlayerEngines = liveEngines;

/**
 * Сводит ошибку hls.js к виду, который понимает `recovery.rs`.
 * @param {any} data
 */
function hlsFault(data) {
  const status = data?.response?.code ?? data?.networkDetails?.status ?? 0;
  let kind = 'other';
  if (data?.type === 'networkError') kind = 'network';
  else if (data?.type === 'mediaError') kind = 'media';
  return { type: 'error', fatal: !!data?.fatal, kind, details: String(data?.details ?? ''), status };
}

/**
 * Ошибка голого `<video>` (родной HLS): своих повторов у него нет, любая — фатальна.
 * @param {HTMLVideoElement} video
 */
function nativeFault(video) {
  const code = video.error?.code ?? 0;
  // 2 — сеть, 3 — декодер, 4 — источник не поддержан.
  const kind = code === 2 ? 'network' : code === 3 ? 'media' : 'other';
  return { type: 'error', fatal: true, kind, details: `MEDIA_ERR ${code}: ${video.error?.message ?? ''}`, status: 0 };
}

/**
 * Движок одного `<video>`. Видео живёт всё время жизни плеера; смена серии,
 * качества и движка меняет источник.
 * @param {HTMLVideoElement} video
 * @param {(event: object) => void} emit
 */
export function createEngine(video, emit) {
  // События уходят микрозадачей, а не изнутри вызова. Иначе родной путь
  // прислал бы `ready` прямо из `load`, а `load` зовут из обработчика
  // события — и замыкание Rust вошло бы само в себя («closure invoked
  // recursively»).
  // Событие прежней загрузки или уничтоженного движка не доставляется:
  // замыкание Rust к тому моменту может быть уже отпущено.
  const post = (/** @type {object} */ event) => {
    const mine = generation;
    queueMicrotask(() => {
      if (!destroyed && mine === generation) emit(event);
    });
  };
  let destroyed = false;
  /** @type {any} */
  let hls = null;
  let kind = 'none';
  let version = '';
  let generation = 0;

  const onNativeError = () => {
    if (kind === 'native') post(nativeFault(video));
  };
  video.addEventListener('error', onNativeError);

  // ManagedMediaSource (macOS) событием `endstreaming` ставит загрузку
  // hls.js на паузу (`pauseBuffering`), а снимает её только `startstreaming`
  // или перемотка. В PiP окно приложения скрыто, и WebKit присылает
  // `startstreaming` лишь когда окно снова в фокусе: пауза и пуск из окна
  // PiP — видео стоит, пока не щёлкнешь по приложению. Видео хочет играть
  // (`play`) или ждёт данных (`waiting`) — загрузка возобновляется сама.
  const onWantsData = () => {
    if (kind !== 'hls' || !hls || hls.bufferingEnabled !== false) return;
    hls.resumeBuffering();
    post({ type: 'resumed' });
  };
  video.addEventListener('play', onWantsData);
  video.addEventListener('waiting', onWantsData);

  function release() {
    if (hls) {
      hls.destroy();
      hls = null;
      alive -= 1;
    }
  }

  return {
    /**
     * Загружает источник. Позиция ставится до первого кадра — без рывка с нуля.
     * @param {string} url
     * @param {string} engine `hls` или `native`
     * @param {number} start секунда, с которой начать
     * @param {object} options конфигурация hls.js от плеера
     * @param {{quality: number, auto: boolean} | null} level уровень мастер-плейлиста:
     *   высота кадра и «Авто»; `null` — источник с одним качеством
     */
    async load(url, engine, start, options, level) {
      try {
        await this.loadInner(url, engine, start, options, level);
      } catch (error) {
        post({ type: 'error', fatal: true, kind: 'other', details: `движок не поднялся: ${error}`, status: 0 });
      }
    },

    /**
     * @param {string} url
     * @param {string} engine
     * @param {number} start
     * @param {object} options
     * @param {{quality: number, auto: boolean} | null} level
     */
    async loadInner(url, engine, start, options, level) {
      generation += 1;
      const mine = generation;
      release();
      video.removeAttribute('src');
      video.load();
      if (engine === 'native') {
        kind = 'native';
        video.src = url;
        if (start > 0) {
          video.addEventListener('loadedmetadata', () => {
            if (mine === generation) video.currentTime = start;
          }, { once: true });
        }
        post({ type: 'ready', engine: 'native', version: '', worker: false, mediaSource: 'src' });
        return;
      }
      /** @type {any} */
      let Hls;
      try {
        Hls = await loadHls();
      } catch (error) {
        if (mine === generation) {
          post({ type: 'error', fatal: true, kind: 'other', details: `hls.js не загрузился: ${error}`, status: 0 });
        }
        return;
      }
      // Пока грузился модуль, плеер мог попросить другое.
      if (mine !== generation) return;
      if (!Hls.isSupported()) {
        post({ type: 'error', fatal: true, kind: 'other', details: 'hls.js не поддержан в этом вебвью', status: 0 });
        return;
      }
      kind = 'hls';
      version = Hls.version;
      const instance = new Hls({
        workerPath: WORKER_URL,
        startPosition: start > 0 ? start : -1,
        ...options,
      });
      hls = instance;
      alive += 1;
      instance.on(Hls.Events.ERROR, (/** @type {string} */ _event, /** @type {any} */ data) => {
        if (mine === generation) post(hlsFault(data));
      });
      instance.on(Hls.Events.MANIFEST_PARSED, (/** @type {string} */ _event, /** @type {any} */ data) => {
        if (mine !== generation) return;
        // Уровни hls.js сортирует сам — ищем нужный по высоте кадра, её
        // ядро записало в мастер-плейлист.
        if (level) {
          const index = (data?.levels ?? []).findIndex((/** @type {any} */ l) => l.height === level.quality);
          if (index >= 0) {
            if (level.auto) instance.startLevel = index;
            else instance.loadLevel = index;
          }
        }
        post({
          type: 'ready',
          engine: 'hls',
          version,
          worker: false,
          mediaSource: instance.bufferController?.mediaSource?.constructor?.name ?? '',
          levels: (data?.levels ?? []).length,
        });
      });
      // Уровень сменился на деле — с этого фрагмента играет он.
      instance.on(Hls.Events.LEVEL_SWITCHED, (/** @type {string} */ _event, /** @type {any} */ data) => {
        if (mine !== generation) return;
        const height = instance.levels?.[data?.level]?.height ?? 0;
        post({ type: 'level', quality: height, auto: !!instance.autoLevelEnabled });
      });
      // Воркер перепаковки поднимается к первому фрагменту. Если файл
      // воркера не загрузился, hls.js молча перепаковывает в главном потоке —
      // поэтому сообщаем, что вышло на самом деле.
      instance.once(Hls.Events.FRAG_BUFFERED, () => {
        if (mine !== generation) return;
        const worker = !!instance.streamController?.transmuxer?.workerContext;
        post({ type: 'worker', engine: 'hls', version, worker });
      });
      instance.loadSource(url);
      instance.attachMedia(video);
    },

    /**
     * Сменить уровень мастер-плейлиста без перезагрузки: `nextLevel`
     * сбрасывает буфер впереди и качает дальше новым качеством, текущий
     * кадр и пауза не трогаются.
     * @param {number} quality высота кадра
     * @param {boolean} auto «Авто» — уровень выбирает hls.js по каналу
     * @returns {boolean} получилось ли (есть ли такой уровень)
     */
    setLevel(quality, auto) {
      if (!hls) return false;
      if (auto) {
        hls.nextLevel = -1;
        return true;
      }
      const index = (hls.levels ?? []).findIndex((/** @type {any} */ l) => l.height === quality);
      if (index < 0) return false;
      hls.nextLevel = index;
      return true;
    },

    /** `recoverMediaError` — пересобрать буфер без новой ссылки. */
    recoverMedia() {
      hls?.recoverMediaError();
    },

    /** Дозапросить с секунды — лекарство от застревания. */
    nudge(/** @type {number} */ position) {
      if (hls) {
        hls.stopLoad();
        hls.startLoad(position);
      } else if (kind === 'native') {
        video.currentTime = position;
      }
    },

    /** Что сейчас работает — для разметки и лога. */
    info() {
      return {
        engine: kind,
        version,
        mediaSource: hls?.bufferController?.mediaSource?.constructor?.name ?? (kind === 'native' ? 'src' : ''),
        worker: !!hls?.transmuxer?.workerContext,
        alive,
      };
    },

    /** Отпустить движок и источник. Видео остаётся, слушатели снимаются. */
    destroy() {
      destroyed = true;
      generation += 1;
      release();
      kind = 'none';
      video.removeEventListener('error', onNativeError);
      video.removeEventListener('play', onWantsData);
      video.removeEventListener('waiting', onWantsData);
      video.srcObject = null;
      video.removeAttribute('src');
      video.load();
    },

    /** Отпустить движок, но остаться готовым к следующей загрузке. */
    unload() {
      generation += 1;
      release();
      kind = 'none';
      // ManagedMediaSource подключается через `srcObject`, и снятие `src`
      // его не отпускает.
      video.srcObject = null;
      video.removeAttribute('src');
      video.load();
    },
  };
}
