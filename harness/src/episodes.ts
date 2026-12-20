/**
 * Серии на странице релиза.
 *
 * Там, где у релиза одна колонка (до 1359 px: телефон и узкое окно), списка
 * серий на странице нет — в герое вход «Серии» (плашка на телефоне, кнопка
 * рядом с главной от 720), за ним страница со
 * списком (`ui/src/release.rs`, `Episodes`). Проверкам, которым нужна
 * строка серии, всё равно, где она живёт: этот помощник открывает страницу,
 * если списка не видно.
 */
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

function shown(): HTMLElement {
  return document.querySelector<HTMLElement>('.screen:not([hidden])') ?? document.body;
}

/** Видимая строка серии: скрытый список лежит в разметке под `[hidden]`. */
function visibleRow(root: HTMLElement): boolean {
  const row = root.querySelector<HTMLElement>('.episode-open');
  return !!row && row.getBoundingClientRect().height > 0;
}

/** Ждёт строки серий; при одной колонке сперва открывает страницу серий. */
export async function showEpisodes(timeout = 20_000): Promise<boolean> {
  const until = Date.now() + timeout;
  while (Date.now() < until) {
    const root = shown();
    if (visibleRow(root)) return true;
    // «Смотреть» при одной колонке рисуется, только когда серии уже есть.
    // У релиза со своей историей вместо неё «Продолжить N серию», и на
    // страницу ведёт вход «Серии»: плашка (телефон) или кнопка (от 720).
    const entry = root.querySelector<HTMLElement>(
      '.release-episodes-entry, .release-all-episodes, .release-series-button',
    );
    if (entry) {
      entry.click();
      await sleep(200);
      continue;
    }
    await sleep(150);
  }
  return visibleRow(shown());
}
