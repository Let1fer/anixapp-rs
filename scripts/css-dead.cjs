// Мёртвые объявления в CSS: свойство, которое ниже по файлу перекрывает
// тот же селектор в том же контексте (@media/@supports/@container), —
// дописанные в конец зоны `app.css` (CLAUDE.md, «Слияние веток…») этим и
// оставляют хвосты. Запасное значение старому вебвью не считается мёртвым:
// если новое значение использует свежий синтаксис (dvh, lh, cqi, color-mix…),
// прежнее остаётся. `--apply` — удалить найденное.
//   pnpm --dir scripts css-dead            # показать
//   pnpm --dir scripts css-dead -- --apply # удалить
const fs = require('fs');
const pc = require('postcss');
const file = process.argv.slice(2).find((a) => !a.startsWith('--')) || '../ui/styles/app.css';
const apply = process.argv.includes('--apply');
const root = pc.parse(fs.readFileSync(file, 'utf8'), { from: file });
const modern = /(dvh|svh|lvh|dvw|\dlh\b|\blh\b|cq[iwbh]|cqmin|cqmax|color-mix|anchor|light-dark|oklch|round\(|calc-size|-webkit-)/;
const ctx = (n) => { const p = []; let x = n.parent; while (x && x.type !== 'root') { p.push(x.type === 'atrule' ? '@' + x.name + ' ' + x.params : x.selector); x = x.parent; } return p.join(' | '); };
const seen = new Map(); const dead = [];
root.walkRules((r) => {
  if (r.parent.type === 'atrule' && /keyframes/.test(r.parent.name)) return;
  const key = ctx(r) + ' :: ' + r.selector.replace(/\s+/g, ' ').trim();
  const list = seen.get(key) || []; list.push(r); seen.set(key, list);
});
for (const [key, rules] of seen) {
  if (rules.length < 2) continue;
  for (let i = 0; i < rules.length - 1; i++) {
    rules[i].each((d) => {
      if (d.type !== 'decl') return;
      for (let j = i + 1; j < rules.length; j++) {
        const later = rules[j].nodes.filter((n) => n.type === 'decl' && n.prop === d.prop);
        if (!later.length) continue;
        const l = later[later.length - 1];
        if (d.important && !l.important) break;
        if (l.value !== d.value && modern.test(l.value)) break; // запасное значение старому вебвью
        dead.push({ line: d.source.start.line, sel: key.slice(0, 90), decl: `${d.prop}: ${d.value}`, by: l.source.start.line, node: d });
        break;
      }
    });
  }
}
for (const x of dead) console.log(`${x.line}\t${x.decl}\t← ${x.by}\t${x.sel}`);
console.error(`мёртвых объявлений: ${dead.length}`);
if (dead.length && !apply) process.exitCode = 1;
if (apply) {
  for (const x of dead) { const r = x.node.parent; x.node.remove(); if (!r.nodes.some((n) => n.type === 'decl' || n.type === 'rule' || n.type === 'atrule')) { const c = r.nodes.filter(n=>n.type==='comment'); r.remove(); } }
  fs.writeFileSync(file, root.toString());
}
