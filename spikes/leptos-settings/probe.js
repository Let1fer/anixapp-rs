// Самопроверка спайка: работает ли прежний способ измерений поверх Leptos.
const log = (level, message) => window.__TAURI__?.core?.invoke('ui_log', { level, message });

const waitFor = async (check, timeoutMs = 10000) => {
  const deadline = performance.now() + timeoutMs;
  while (performance.now() < deadline) {
    if (check()) return true;
    await new Promise((r) => setTimeout(r, 50));
  }
  return false;
};

log('info', '[спайк] probe.js загрузился');

(async () => {
  const appeared = await waitFor(() => document.querySelector('.screen[data-active="true"]'));
  const started = Math.round(performance.now() - window.__spikeStart);
  log('info', `[спайк] экран найден: ${appeared}, до отрисовки ${started} мс`);

  const screen = document.querySelector('.screen[data-active="true"]');
  if (!screen) return;
  // Те же зацепки, на которых стоит diagnose.ts.
  const rows = screen.querySelectorAll('[data-anchor]').length;
  const tabs = screen.querySelectorAll('[role="tab"]').length;
  const overflow = screen.scrollWidth > screen.clientWidth;
  log('info', `[спайк] зацепок data-anchor: ${rows}, вкладок role=tab: ${tabs}, переполнение: ${overflow}`);

  // Проверяем, что клик из JS доходит до Leptos-обработчика.
  const before = screen.querySelector('[data-anchor="theme"] [aria-current="true"]')?.textContent?.trim();
  const other = [...screen.querySelectorAll('[data-anchor="theme"] button')]
    .find((b) => b.getAttribute('aria-current') !== 'true');
  other?.click();
  const changed = await waitFor(
    () => screen.querySelector('[data-anchor="theme"] [aria-current="true"]')?.textContent?.trim() !== before,
    3000,
  );
  log(changed ? 'info' : 'error',
    changed ? `[спайк] клик из JS дошёл: «${before}» → «${screen.querySelector('[data-anchor="theme"] [aria-current="true"]')?.textContent?.trim()}»`
            : '[спайк] клик из JS не изменил состояние');
})();
