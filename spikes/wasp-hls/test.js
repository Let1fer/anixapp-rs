// Спайк: играет ли wasp-hls наш настоящий поток и чем платит.
//
// Берёт ссылку тем же путём, что приложение: озвучки → источники → серии →
// prepare_playback, то есть через наш прокси с подменой Referer. Потом играет
// её обоими плеерами и меряет время до первого кадра.
//
// Вердикты идут в лог процесса командой ui_log — смотреть глазами на окно
// ненадёжно (см. CLAUDE.md).

const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
const out = document.getElementById('log');
const lines = [];

function say(message) {
  lines.push(message);
  out.textContent = lines.join('\n');
  void invoke('ui_log', { level: 'info', message: `[wasp] ${message}` }).catch(() => {});
}

function fail(message) {
  lines.push(`ОШИБКА: ${message}`);
  out.textContent = lines.join('\n');
  void invoke('ui_log', { level: 'error', message: `[wasp] ${message}` }).catch(() => {});
}

/** Считает застревания и следит, что время идёт. */
function watchPlayback(video, seconds) {
  return new Promise((resolve) => {
    let stalls = 0;
    const onWaiting = () => (stalls += 1);
    video.addEventListener('waiting', onWaiting);
    const from = video.currentTime;
    setTimeout(() => {
      video.removeEventListener('waiting', onWaiting);
      resolve({ stalls, advanced: Math.round((video.currentTime - from) * 10) / 10 });
    }, seconds * 1000);
  });
}

/** Перемотка: сколько ждать картинки после прыжка. */
function seekTo(video, target, timeoutMs = 20000) {
  return new Promise((resolve) => {
    const started = performance.now();
    const timer = setTimeout(() => resolve({ ok: false, ms: timeoutMs, at: video.currentTime }), timeoutMs);
    const onSeeked = () => {
      const check = () => {
        if (video.readyState >= 3 && Math.abs(video.currentTime - target) < 15) {
          clearTimeout(timer);
          video.removeEventListener('seeked', onSeeked);
          resolve({ ok: true, ms: Math.round(performance.now() - started), at: Math.round(video.currentTime) });
        } else {
          setTimeout(check, 100);
        }
      };
      check();
    };
    video.addEventListener('seeked', onSeeked);
    video.currentTime = target;
  });
}

/** Ждёт первого реально отрисованного кадра: `playing` срабатывает раньше. */
function firstFrame(video, timeoutMs = 30000) {
  return new Promise((resolve) => {
    const started = performance.now();
    const timer = setTimeout(() => resolve({ ok: false, ms: timeoutMs }), timeoutMs);
    video.addEventListener(
      'timeupdate',
      function onTime() {
        if (video.currentTime <= 0) return;
        clearTimeout(timer);
        video.removeEventListener('timeupdate', onTime);
        resolve({ ok: true, ms: Math.round(performance.now() - started) });
      },
      { passive: true },
    );
  });
}

async function realPlaybackUrl() {
  // Тот же релиз, что в самопроверке: у него заведомо есть Kodik.
  const page = await invoke('search_releases', { query: 'наруто', page: 0 });
  const release = page.content[0];
  const voiceovers = await invoke('voiceovers', { releaseId: release.id });
  for (const voiceover of voiceovers) {
    const sources = await invoke('sources', { releaseId: release.id, voiceoverId: voiceover.id });
    const kodik = sources.find((s) => s.name.toLowerCase() === 'kodik');
    if (!kodik) continue;
    const episodes = await invoke('episodes', {
      releaseId: release.id,
      voiceoverId: voiceover.id,
      sourceId: kodik.id,
    });
    const embed = episodes[0]?.url;
    if (!embed) continue;
    const playback = await invoke('prepare_playback', { embedUrl: embed, maxQuality: null });
    return { playback, title: release.title_ru };
  }
  throw new Error('не нашлось серии с Kodik');
}

async function playWithWasp(url) {
  const video = document.getElementById('wasp');
  const player = new window.WaspHlsPlayer(video);
  const errors = [];
  player.addEventListener('error', (error) => errors.push(String(error?.message ?? error)));

  const startedInit = performance.now();
  await player.initialize({
    workerUrl: '/vendor/worker.js',
    wasmUrl: '/vendor/wasp_hls_bg.wasm',
  });
  const initMs = Math.round(performance.now() - startedInit);
  say(`wasp-hls: инициализация (worker + wasm) — ${initMs} мс`);

  player.load(url);
  void video.play().catch(() => {});
  const frame = await firstFrame(video);
  return { frame, initMs, errors };
}

async function playWithHls(url) {
  const video = document.getElementById('hls');
  const errors = [];
  const hls = new window.Hls({ enableWorker: true });
  hls.on(window.Hls.Events.ERROR, (_e, data) => {
    if (data.fatal) errors.push(`${data.type}/${data.details}`);
  });
  hls.loadSource(url);
  hls.attachMedia(video);
  void video.play().catch(() => {});
  const frame = await firstFrame(video);
  return { frame, initMs: 0, errors };
}

(async () => {
  try {
    say('беру ссылку через мост, как это делает приложение…');
    const { playback, title } = await realPlaybackUrl();
    say(`релиз «${title}», качество ${playback.quality}p, ссылка через прокси: ${playback.url.slice(0, 60)}…`);

    const wasp = await playWithWasp(playback.url);
    if (wasp.frame.ok) {
      say(`wasp-hls: первый кадр за ${wasp.frame.ms} мс`);
    } else {
      fail(`wasp-hls: кадра нет за ${wasp.frame.ms} мс`);
    }
    if (wasp.errors.length) fail(`wasp-hls сообщил об ошибках: ${wasp.errors.join('; ')}`);

    // Перемотка и устойчивость — то, на что уходит весь код нашего плеера.
    const waspVideo = document.getElementById('wasp');
    const waspSeek = await seekTo(waspVideo, 600);
    say(
      waspSeek.ok
        ? `wasp-hls: перемотка на 10:00 — картинка через ${waspSeek.ms} мс, встали на ${waspSeek.at} с`
        : `wasp-hls: перемотка не доехала за ${waspSeek.ms} мс (сейчас ${Math.round(waspSeek.at)} с)`,
    );
    void waspVideo.play().catch(() => {});
    say(`wasp-hls: после перемотки paused=${waspVideo.paused}, readyState=${waspVideo.readyState}`);
    const waspRun = await watchPlayback(waspVideo, 20);
    say(`wasp-hls: за 20 с проигралось ${waspRun.advanced} с, застреваний ${waspRun.stalls}`);
    waspVideo.pause();

    const hls = await playWithHls(playback.url);
    if (hls.frame.ok) {
      say(`hls.js: первый кадр за ${hls.frame.ms} мс`);
    } else {
      fail(`hls.js: кадра нет за ${hls.frame.ms} мс`);
    }
    if (hls.errors.length) fail(`hls.js сообщил об ошибках: ${hls.errors.join('; ')}`);

    const hlsVideo = document.getElementById('hls');
    const hlsSeek = await seekTo(hlsVideo, 600);
    say(
      hlsSeek.ok
        ? `hls.js: перемотка на 10:00 — картинка через ${hlsSeek.ms} мс, встали на ${hlsSeek.at} с`
        : `hls.js: перемотка не доехала за ${hlsSeek.ms} мс (сейчас ${Math.round(hlsSeek.at)} с)`,
    );
    void hlsVideo.play().catch(() => {});
    say(`hls.js: после перемотки paused=${hlsVideo.paused}, readyState=${hlsVideo.readyState}`);
    const hlsRun = await watchPlayback(hlsVideo, 20);
    say(`hls.js: за 20 с проигралось ${hlsRun.advanced} с, застреваний ${hlsRun.stalls}`);
    hlsVideo.pause();

    say(
      `итог: wasp ${wasp.frame.ok ? wasp.frame.ms + ' мс' : 'не играет'} ` +
        `(плюс ${wasp.initMs} мс инициализации), hls.js ${hls.frame.ok ? hls.frame.ms + ' мс' : 'не играет'}`,
    );
    say('--- спайк завершён ---');
  } catch (error) {
    fail(`${error}`);
    say('--- спайк завершён ---');
  }
})();
