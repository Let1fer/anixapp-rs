#!/usr/bin/env node
// Генератор `ui/src/icon_paths.rs` из Material Symbols Rounded (Apache 2.0).
//
// CSP приложения запрещает внешние ресурсы, поэтому геометрия значков
// вшивается в код фронта (DESIGN.md → «Иконки»). Пакет — devDependency в
// `scripts/package.json` с точной версией; сеть нужна только для установки,
// сам генератор работает с диска:
//
//   pnpm --dir scripts install
//   node scripts/gen-icons.mjs
//
// Список — `scripts/icons.txt`: «наше имя → имя в Material Symbols». Для
// каждого значка берутся два начертания: контур (`имя.svg`) и заливка
// (`имя-fill.svg`). Нет хотя бы одного файла — ошибка, а не молча пустой
// значок: опечатка в списке должна ломать генерацию.
//
// Почему пакет `svg-600`, а не `svg-400`. Пакеты `@material-symbols/svg-*`
// нарисованы в оптическом размере 48: у начертания 400 линия — 60 единиц
// сетки 960, то есть 1,5 px при значке 24. Оригинал и макеты
// (`docs/ux/m3/`) — это 400 в оптическом размере 24: линия 80 единиц, 2 px
// при 24. В оптическом размере 48 ту же линию (79 единиц) даёт начертание
// 600. Сменить — одна константа `PACKAGE`.

import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const PACKAGE = '@material-symbols/svg-600';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');
const pkg = join(here, 'node_modules', ...PACKAGE.split('/'));
const assets = join(pkg, 'rounded');
const version = JSON.parse(readFileSync(join(pkg, 'package.json'), 'utf8')).version;

// Пары «наше имя, имя Material».
const pairs = readFileSync(join(here, 'icons.txt'), 'utf8')
  .split('\n')
  .map((line) => line.replace(/#.*/, '').trim())
  .filter(Boolean)
  .map((line) => {
    const parts = line.split(/\s+/);
    if (parts.length !== 2) throw new Error(`в icons.txt ждали «наше-имя имя_material»: «${line}»`);
    return parts;
  });
const names = pairs.map(([ours]) => ours);

const dupes = names.filter((n, i) => names.indexOf(n) !== i);
if (dupes.length) {
  throw new Error(`повторы в icons.txt: ${dupes.join(', ')}`);
}

// Начертание → суффикс файла в пакете.
const weights = [
  ['Regular', ''],
  ['Fill', '-fill'],
];

// Сетка Material Symbols: 960 единиц, ось Y начинается с −960. Пути берём
// как есть — тот же `viewBox` стоит у `<svg>` в `ui/src/icon.rs`.
const VIEW_BOX = '0 -960 960 960';
const prefix = `<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="${VIEW_BOX}">`;

function inner(file) {
  const svg = readFileSync(file, 'utf8').trim();
  if (!svg.startsWith(prefix) || !svg.endsWith('</svg>')) {
    throw new Error(`неожиданная обёртка в ${file}`);
  }
  return svg.slice(prefix.length, -'</svg>'.length);
}

function raw(s) {
  // Сырая строка Rust: подбираем число решёток, которого нет в тексте.
  let hashes = '#';
  while (s.includes(`"${hashes}`)) hashes += '#';
  return `r${hashes}"${s}"${hashes}`;
}

let arms = '';
for (const [ours, material] of pairs) {
  for (const [variant, suffix] of weights) {
    const body = inner(join(assets, `${material}${suffix}.svg`));
    arms += `        ("${ours}", Weight::${variant}) => ${raw(body)},\n`;
  }
}

const out = `// сгенерировано scripts/gen-icons.mjs — не править руками.
// Источник: Material Symbols Rounded, ${PACKAGE} ${version}
// (Apache 2.0, ui/public/vendor/material-symbols.LICENSE).
// Список имён — scripts/icons.txt.

//! Геометрия значков Material Symbols Rounded: внутренность
//! \`<svg viewBox="${VIEW_BOX}">\`.

/// Сетка значка: 960 единиц, ось Y начинается с −960.
pub const VIEW_BOX: &str = "${VIEW_BOX}";

/// Начертание значка (DESIGN.md → «Иконки»): контур или заливка.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Fill,
}

impl Weight {
    /// Имя для \`data-weight\`: по нему самопроверка сверяет начертание.
    pub fn as_str(self) -> &'static str {
        match self {
            Weight::Regular => "regular",
            Weight::Fill => "fill",
        }
    }
}

/// Все имена, которые знает генератор: по ним тест сверяет, что у каждого
/// значка есть оба начертания.
#[cfg(test)]
pub const NAMES: &[&str] = &[
${names.map((n) => `    "${n}",`).join('\n')}
];

/// Геометрия значка. Неизвестное имя рисует пустоту, а не падает: значок —
/// украшение, из-за него экран не должен исчезать.
pub fn path(name: &str, weight: Weight) -> &'static str {
    match (name, weight) {
${arms}        _ => "",
    }
}
`;

writeFileSync(join(root, 'ui', 'src', 'icon_paths.rs'), out);
writeFileSync(
  join(root, 'ui', 'public', 'vendor', 'material-symbols.LICENSE'),
  `Material Symbols Rounded — https://github.com/google/material-design-icons\n` +
    `SVG из ${PACKAGE} ${version} — https://github.com/marella/material-symbols\n\n` +
    readFileSync(join(pkg, 'LICENSE'), 'utf8'),
);
console.log(`ui/src/icon_paths.rs: ${names.length} значков × ${weights.length} начертания`);
