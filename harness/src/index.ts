/**
 * Точка входа самопроверки.
 *
 * Страница фронта подключает `probe.js` только в проверочной сборке. Код
 * ничего не знает о том, кто отрисовал разметку: он ищет в DOM зацепки
 * (`.screen`, `[data-anchor]`, `[role="tab"]`) и зовёт команды моста.
 */
import { runManualPanel, runManualPlayer } from './manual';
import { runSmokeAndClose } from './smoke';
import { countCalls, uiLog } from './bridge';

// Ошибка в компоненте иначе видна только в консоли вебвью, куда не заглянуть.
window.addEventListener('error', (event) => {
  // Стек — первыми строками: по одному сообщению не понять, чьё замыкание.
  const stack = String((event.error as Error | undefined)?.stack ?? '')
    .split('\n').slice(0, 6).join(' | ');
  uiLog('error', `FAIL ошибка вебвью: ${event.message} (${event.filename}:${event.lineno})${stack ? ` стек: ${stack}` : ''}`);
});
window.addEventListener('unhandledrejection', (event) =>
  uiLog('error', `FAIL необработанный отказ: ${String(event.reason)}`),
);

// Сообщаем о себе всегда: молчание не отличить от «файл не подключился».
const wanted = location.search.includes('smoke') || location.hash.includes('smoke');
uiLog('info', `самопроверка загружена, адрес ${location.href}, запуск: ${wanted}`);

// Запускается только по требованию: обычный запуск приложения не должен
// писать прогресс просмотра и ставить загрузки в очередь.
// Ручной стенд плеера вместо прогона: `scripts/smoke.sh --manual=player`.
const manual = new URLSearchParams(location.search).get('manual');

if (wanted && manual === 'player') {
  void runManualPlayer();
} else if (wanted && manual === 'panel') {
  // Проход по своей панели: список паритета (`docs/PLAYER-MANUAL.md`).
  void runManualPanel();
} else if (wanted) {
  // Считать вызовы моста надо до того, как фронт сделает первый.
  if (!countCalls()) {
    uiLog('warn', 'счётчик вызовов моста не встал: цена открытия экрана не измерится');
  }
  void runSmokeAndClose();
}
