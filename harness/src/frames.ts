/**
 * Замер плавности — только по явному `--only=capture-frames`. Вердиктов нет:
 * это прибор для разбора подёргиваний на экране 120 Гц (`refresh.rs`).
 *
 * Меряет интервалы `requestAnimationFrame` во время действия: прокрутки,
 * смены вкладки, входа в релиз и возврата, открытия меню. Интервал — это
 * главный поток: пропущенный кадр значит, что раскладка, стили или wasm не
 * уложились в 8,3 мс. Заодно называет анимации, шедшие во время действия,
 * и свойства, которые они ведут: всё, кроме `transform` и `opacity`,
 * рисуется главным потоком.
 */
import { getCurrentWindow, uiLog } from './bridge';
import { resizeTo } from './diagnose';

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const screen = (): HTMLElement =>
  document.querySelector<HTMLElement>('.screen[data-active="true"]') ?? document.documentElement;

async function waitFor(check: () => boolean, ms: number): Promise<boolean> {
  const until = performance.now() + ms;
  while (performance.now() < until) {
    if (check()) return true;
    await sleep(100);
  }
  return check();
}

interface Sample {
  deltas: number[];
  animations: Set<string>;
}

/** Пишет интервалы кадров `ms` миллисекунд; `each` зовётся на каждом кадре. */
function record(ms: number, each?: (frame: number) => void): Promise<Sample> {
  return new Promise((resolve) => {
    const deltas: number[] = [];
    const animations = new Set<string>();
    let last = 0;
    let first = 0;
    let frame = 0;
    const step = (now: number): void => {
      if (!first) first = now;
      if (last) deltas.push(now - last);
      last = now;
      each?.(frame);
      frame += 1;
      if (frame % 4 === 0) {
        for (const animation of document.getAnimations()) {
          if (animation.playState !== 'running') continue;
          const effect = animation.effect as KeyframeEffect | null;
          const target = effect?.target as Element | null;
          const props = new Set<string>();
          for (const keyframe of effect?.getKeyframes() ?? []) {
            for (const key of Object.keys(keyframe)) {
              if (!['offset', 'easing', 'composite', 'computedOffset'].includes(key)) props.add(key);
            }
          }
          const name = target
            ? `${target.tagName.toLowerCase()}.${[...target.classList].slice(0, 2).join('.')}`
            : '?';
          animations.add(`${name} {${[...props].join(',')}}`);
        }
      }
      if (now - first < ms) requestAnimationFrame(step);
      else resolve({ deltas, animations });
    };
    requestAnimationFrame(step);
  });
}

function report(name: string, sample: Sample): void {
  const sorted = [...sample.deltas].sort((a, b) => a - b);
  if (sorted.length === 0) {
    uiLog('info', `кадры: ${name}: кадров нет`);
    return;
  }
  const total = sorted.reduce((sum, value) => sum + value, 0);
  const at = (share: number): number => sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))] ?? 0;
  const missed = sorted.filter((value) => value > 12.5).length;
  const long = sorted.filter((value) => value > 25).length;
  const worst = sample.deltas
    .map((value, index) => ({ value, index }))
    .filter((entry) => entry.value > 12.5)
    .slice(0, 8)
    .map((entry) => `#${entry.index}:${entry.value.toFixed(0)}`)
    .join(' ');
  uiLog(
    'info',
    `кадры: ${name}: ${(1000 / (total / sorted.length)).toFixed(0)} к/с, кадров ${sorted.length},`
      + ` медиана ${at(0.5).toFixed(1)} мс, p95 ${at(0.95).toFixed(1)}, худший ${at(1).toFixed(1)};`
      + ` пропусков (>12,5) ${missed}, долгих (>25) ${long}${worst ? ` [${worst}]` : ''}`
      + `${sample.animations.size ? ` | анимации: ${[...sample.animations].slice(0, 8).join('; ')}` : ''}`,
  );
}

export async function measureFrames(
  setView: (view: string) => void,
  open?: () => unknown,
): Promise<void> {
  const window_ = getCurrentWindow();
  await resizeTo(window_, 1440, 900);
  uiLog('info', `кадры: сборка ${document.querySelector('script[type="module"]') ? 'модуль' : '—'}, dpr ${window.devicePixelRatio}`);

  setView('catalog');
  await waitFor(() => screen().querySelectorAll('.card').length > 10, 15_000);
  await sleep(2_000);
  report('покой (каталог)', await record(1_000));

  // Прокрутка каталога: шаг на каждом кадре — так главный поток обязан
  // успеть к каждому кадру, как при прокрутке колесом.
  for (let pass = 1; pass <= 2; pass += 1) {
    const scroller = screen();
    scroller.scrollTop = 0;
    await sleep(300);
    report(`прокрутка каталога вниз, проход ${pass} (${screen().querySelectorAll('.card').length} карточек)`,
      await record(2_500, () => { scroller.scrollTop += 14; }));
    report(`прокрутка каталога вверх, проход ${pass}`, await record(1_500, () => { scroller.scrollTop -= 24; }));
  }
  screen().scrollTop = 0;

  // Родная плавная прокрутка: ведёт её вебвью, мы только слушаем кадры.
  screen().scrollTo({ top: 3000, behavior: 'smooth' });
  report('плавная прокрутка каталога (scrollTo smooth)', await record(1_200));
  screen().scrollTop = 0;
  await sleep(300);

  // Смена вкладок.
  for (const view of ['overview', 'catalog', 'schedule', 'collections', 'catalog', 'overview']) {
    const recording = record(600);
    setView(view);
    report(`вкладка → ${view}`, await recording);
    await sleep(900);
  }

  // Прокрутка «Обзора»: полки, баннер.
  {
    const scroller = screen();
    scroller.scrollTop = 0;
    await sleep(300);
    report('прокрутка «Обзора» вниз', await record(2_000, () => { scroller.scrollTop += 14; }));
    scroller.scrollTop = 0;
  }

  // Вход в релиз и возврат.
  if (open) {
    setView('catalog');
    await sleep(900);
    for (let pass = 1; pass <= 2; pass += 1) {
      const entering = record(900);
      open();
      report(`вход в релиз, проход ${pass}`, await entering);
      await waitFor(() => !!screen().querySelector('.release'), 10_000);
      await sleep(1_500);
      {
        const scroller = screen();
        report(`прокрутка релиза вниз, проход ${pass}`, await record(1_500, () => { scroller.scrollTop += 14; }));
      }
      const leaving = record(700);
      document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }));
      report(`назад из релиза, проход ${pass}`, await leaving);
      await sleep(900);
    }
  }

  // ── опыты ──────────────────────────────────────────────────────────────
  // 1. Цена обработчиков прокрутки: событие синхронно будит эффекты фронта.
  setView('catalog');
  await sleep(900);
  {
    const scroller = screen();
    const started = performance.now();
    for (let index = 0; index < 300; index += 1) {
      scroller.scrollTop = 200 + (index % 2);
      scroller.dispatchEvent(new Event('scroll'));
    }
    const spent = performance.now() - started;
    uiLog('info', `кадры: опыт 1 — обработчик прокрутки каталога: ${(spent / 300).toFixed(2)} мс на событие (300 событий, ${screen().querySelectorAll('.card').length} карточек)`);
    scroller.scrollTop = 0;
  }

  // 2. Смена вкладки по частям: эффекты фронта, стили и раскладка, кадр.
  for (const view of ['overview', 'catalog', 'overview', 'catalog']) {
    await sleep(900);
    const t0 = performance.now();
    setView(view);
    const t1 = performance.now();
    await Promise.resolve();
    await Promise.resolve();
    const t2 = performance.now();
    void document.documentElement.offsetHeight;
    void screen().getBoundingClientRect();
    const t3 = performance.now();
    const t4 = await new Promise<number>((resolve) => requestAnimationFrame(resolve));
    const t5 = await new Promise<number>((resolve) => requestAnimationFrame(resolve));
    uiLog('info', `кадры: опыт 2 — вкладка → ${view}: setView ${(t1 - t0).toFixed(0)} мс, микрозадачи ${(t2 - t1).toFixed(0)}, стили и раскладка ${(t3 - t2).toFixed(0)}, до кадра ${(t4 - t3).toFixed(0)}, следующий кадр ${(t5 - t4).toFixed(0)}; узлов на экране ${screen().querySelectorAll('*').length}, во всём документе ${document.querySelectorAll('*').length}`);
  }

  // 2б. Кто читает раскладку во время смены вкладки: считаем вызовы и
  // время в свойствах, которые заставляют вебвью пересчитать её на месте.
  {
    const spent = new Map<string, { calls: number; ms: number }>();
    const restore: (() => void)[] = [];
    const wrap = (proto: object, name: string, kind: 'get' | 'value'): void => {
      const descriptor = Object.getOwnPropertyDescriptor(proto, name);
      if (!descriptor) return;
      const original = (kind === 'get' ? descriptor.get : descriptor.value) as ((...args: unknown[]) => unknown) | undefined;
      if (!original) return;
      const timed = function (this: unknown, ...args: unknown[]): unknown {
        const started = performance.now();
        const result = original.apply(this, args);
        const entry = spent.get(name) ?? { calls: 0, ms: 0 };
        entry.calls += 1;
        entry.ms += performance.now() - started;
        spent.set(name, entry);
        return result;
      };
      Object.defineProperty(proto, name, kind === 'get' ? { ...descriptor, get: timed } : { ...descriptor, value: timed });
      restore.push(() => Object.defineProperty(proto, name, descriptor));
    };
    for (const name of ['scrollWidth', 'scrollHeight', 'scrollTop', 'scrollLeft', 'clientWidth', 'clientHeight']) wrap(Element.prototype, name, 'get');
    for (const name of ['offsetWidth', 'offsetHeight', 'offsetTop', 'offsetLeft', 'offsetParent']) wrap(HTMLElement.prototype, name, 'get');
    wrap(Element.prototype, 'getBoundingClientRect', 'value');
    wrap(Element.prototype, 'scrollIntoView', 'value');
    wrap(Element.prototype, 'setAttribute', 'value');
    wrap(Element.prototype, 'removeAttribute', 'value');
    wrap(Element.prototype, 'querySelector', 'value');
    wrap(Element.prototype, 'querySelectorAll', 'value');
    wrap(window, 'getComputedStyle', 'value');
    wrap(window, 'matchMedia', 'value');
    for (const view of ['overview', 'catalog', 'overview']) {
      await sleep(900);
      spent.clear();
      const t0 = performance.now();
      setView(view);
      await Promise.resolve();
      await Promise.resolve();
      const t1 = performance.now();
      const parts = [...spent.entries()]
        .sort((a, b) => b[1].ms - a[1].ms)
        .map(([name, entry]) => `${name} ×${entry.calls} ${entry.ms.toFixed(1)} мс`)
        .join(', ');
      uiLog('info', `кадры: опыт 2б — вкладка → ${view}: всего ${(t1 - t0).toFixed(0)} мс; ${parts || 'ничего из списка'}`);
    }
    for (const undo of restore) undo();
  }

  // 2в. Та же смена вкладки с честной отрисовкой карточек.
  {
    const style = document.createElement('style');
    style.textContent = '.card{content-visibility:visible!important}';
    document.head.append(style);
    for (const view of ['catalog', 'overview', 'catalog', 'overview']) {
      await sleep(900);
      const t0 = performance.now();
      setView(view);
      await Promise.resolve();
      await Promise.resolve();
      const t1 = performance.now();
      const t2 = await new Promise<number>((resolve) => requestAnimationFrame(resolve));
      const t3 = await new Promise<number>((resolve) => requestAnimationFrame(resolve));
      uiLog('info', `кадры: опыт 2в — вкладка → ${view}, content-visibility: visible: эффекты ${(t1 - t0).toFixed(0)} мс, до кадра ${(t2 - t1).toFixed(0)}, следующий кадр ${(t3 - t2).toFixed(0)}`);
    }
    style.remove();
  }

  // 2г, 2д. Смена вкладки при другом способе прятать экран и без картинок.
  for (const [label, css] of [
    ['2г — скрытый экран content-visibility: hidden вместо display: none', '.screen[hidden]{display:block!important;content-visibility:hidden;visibility:hidden;pointer-events:none}'],
    ['2д — скрытый экран visibility: hidden (раскладка и слои живут)', '.screen[hidden]{display:block!important;visibility:hidden;pointer-events:none}'],
  ] as const) {
    const style = document.createElement('style');
    style.textContent = css;
    document.head.append(style);
    await sleep(1_500);
    const lines: string[] = [];
    for (const view of ['catalog', 'overview', 'catalog', 'overview']) {
      await sleep(900);
      const t0 = performance.now();
      setView(view);
      await Promise.resolve();
      await Promise.resolve();
      const t1 = performance.now();
      const t2 = await new Promise<number>((resolve) => requestAnimationFrame(resolve));
      const t3 = await new Promise<number>((resolve) => requestAnimationFrame(resolve));
      const t4 = await new Promise<number>((resolve) => requestAnimationFrame(resolve));
      lines.push(`${view}: эффекты ${(t1 - t0).toFixed(0)}, до кадра ${(t2 - t1).toFixed(0)}, 2-й кадр ${(t3 - t2).toFixed(0)}, 3-й ${(t4 - t3).toFixed(0)}`);
    }
    uiLog('info', `кадры: опыт ${label}: ${lines.join(' | ')}`);
    style.remove();
    await sleep(500);
  }

  // 2ж. Цена пересчёта стилей: меняем по одному атрибуту и заставляем
  // вебвью досчитать стили и раскладку на месте.
  {
    await sleep(900);
    const force = (): void => {
      void getComputedStyle(screen()).opacity;
      void document.documentElement.offsetHeight;
    };
    const time = (name: string, change: () => void): string => {
      force();
      const started = performance.now();
      change();
      force();
      return `${name} ${(performance.now() - started).toFixed(1)} мс`;
    };
    const screens = document.querySelector<HTMLElement>('.screens');
    const lines: string[] = [];
    for (let pass = 0; pass < 2; pass += 1) {
      if (screens) {
        const before = screens.getAttribute('data-motion') ?? '';
        lines.push(time('data-motion у .screens', () => screens.setAttribute('data-motion', 'fade')));
        lines.push(time('data-motion обратно', () => screens.setAttribute('data-motion', before)));
      }
      lines.push(time('пустой атрибут у <html>', () => document.documentElement.toggleAttribute('data-probe')));
      lines.push(time('пустой атрибут у активного экрана', () => screen().toggleAttribute('data-probe')));
      lines.push(time('пустой атрибут у карточки', () => screen().querySelector('.card')?.toggleAttribute('data-probe')));
      const idle = [...document.querySelectorAll<HTMLElement>('.screen[hidden]')][0];
      if (idle) {
        lines.push(time('снять hidden у скрытого экрана', () => idle.removeAttribute('hidden')));
        lines.push(time('вернуть hidden', () => idle.setAttribute('hidden', '')));
      }
    }
    uiLog('info', `кадры: опыт 2ж — пересчёт стилей: ${lines.join('; ')}`);
  }

  // 2з. Какие атрибуты пишет фронт при смене вкладки и сколько это стоит.
  {
    const descriptor = Object.getOwnPropertyDescriptor(Element.prototype, 'setAttribute');
    const original = descriptor?.value as ((this: Element, name: string, value: string) => void) | undefined;
    const seen: string[] = [];
    if (descriptor && original) {
      Object.defineProperty(Element.prototype, 'setAttribute', {
        ...descriptor,
        value(this: Element, name: string, value: string): void {
          const started = performance.now();
          original.call(this, name, value);
          const spent = performance.now() - started;
          seen.push(`${this.tagName.toLowerCase()}.${[...this.classList].slice(0, 1).join('')}[${name}=${String(value).slice(0, 12)}] ${spent.toFixed(1)}`);
        },
      });
      await sleep(900);
      setView('overview');
      await Promise.resolve();
      await Promise.resolve();
      uiLog('info', `кадры: опыт 2з — setAttribute при смене вкладки: ${seen.join('; ')}`);
      Object.defineProperty(Element.prototype, 'setAttribute', descriptor);
      await sleep(900);
      setView('catalog');
    }
  }

  // 3. Новые ряды каталога: как есть и с честной отрисовкой карточек.
  setView('catalog');
  await sleep(900);
  {
    const scroller = screen();
    scroller.scrollTop = scroller.scrollHeight;
    await sleep(2_500);
    const from = scroller.scrollTop;
    report(`опыт 3а — новые ряды, как есть (с ${Math.round(from)})`, await record(2_500, () => { scroller.scrollTop += 14; }));
    await sleep(2_500);
    const style = document.createElement('style');
    style.textContent = '.card{content-visibility:visible!important}';
    document.head.append(style);
    scroller.scrollTop = scroller.scrollHeight;
    await sleep(2_500);
    report(`опыт 3б — новые ряды, content-visibility: visible (с ${Math.round(scroller.scrollTop)})`, await record(2_500, () => { scroller.scrollTop += 14; }));
    await sleep(2_000);
    const noFade = document.createElement('style');
    noFade.textContent = '.fade-image{animation:none!important;transition:none!important;opacity:1!important}';
    document.head.append(noFade);
    scroller.scrollTop = scroller.scrollHeight;
    await sleep(2_500);
    report(`опыт 3в — то же и без проявления картинок (с ${Math.round(scroller.scrollTop)})`, await record(2_500, () => { scroller.scrollTop += 14; }));
    style.remove();
    noFade.remove();
    scroller.scrollTop = 0;
  }

  // Меню порядка в каталоге.
  setView('catalog');
  await sleep(900);
  const menu = screen().querySelector<HTMLElement>('[data-menu] > button, button[popovertarget]');
  if (menu) {
    const opening = record(400);
    menu.click();
    report('открытие меню', await opening);
    const closing = record(400);
    menu.click();
    report('закрытие меню', await closing);
  }
  await resizeTo(window_, 1280, 800);
  uiLog('info', 'кадры: замер закончен');
}
