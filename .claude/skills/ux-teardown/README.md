# ux-teardown

A [Claude Code](https://claude.com/claude-code) skill that runs a **competitive UX teardown** or a
**single-product expert review** as a repeatable four-stage pipeline:
**Intake → Discovery → Analysis → Deliverable.**

Each new engagement swaps three inputs — the client's product, the benchmark competitor, the
target user — and the process stays put.

It is not a prompt collection. It specifies the order evidence is gathered in, how evidence is
tiered, how severity is judged, how to get screenshots onto disk, the layout of the deliverable
deck, and **which steps a human has to decide.**

---

## Install

A skill is just a folder. Put it where Claude Code looks and it will invoke itself when the work
matches its description.

```bash
git clone https://github.com/antxiaoxiao/ux-teardown.git ~/.claude/skills/ux-teardown
```

Or scope it to one project instead of your whole machine:

```bash
git clone https://github.com/antxiaoxiao/ux-teardown.git .claude/skills/ux-teardown
```

Then open a new Claude Code session and either type `/ux-teardown`, or just say
*"walk this SaaS product's UX for me"* — it reads the relevant reference itself.

---

## What's in it

| Stage | File | |
|---|---|---|
| **Entry** | `SKILL.md` | The pipeline. Four stages, a seven-step quickstart, the human checkpoints, the AI-trap checklist |
| **0 Intake** | `references/intake.md` | Interview checklist and a one-page scoping doc template |
| **1 Discovery** | `references/sources.md` | Where competitor UX evidence comes from, ranked by authority |
| | `references/synthesis.md` | Raw material → structured notes; the 12-field evidence log |
| | `references/evidence-log-template-v1.md` | The full evidence log spec, with a worked row |
| **2 Analysis** | `references/product-access.md` | How to actually walk a SaaS product — plus the boundaries when it's a client's real account, and five things that ruin a walkthrough |
| | `references/flow-walkthrough.md` | Walk the flow first, then look at screens. Cognitive walkthrough, branch and interruption checklist, IA and toast rules |
| | `references/heuristic-benchmark.md` | Nielsen scorecard, severity 0–4, proxy metrics, and how to anchor findings to behavioural data |
| | `references/visual-audit.md` | The 12-dimension visual and design-system rubric, with prescriptions and a debt count |
| | `references/capture-visuals.md` | The capture pipeline, and three tested dead ends |
| | `references/jtbd.md` | Jobs-to-be-Done extraction |
| | `references/gap-matrix.md` | The Gap Matrix and its S/L/AI/E scoring |
| | `references/gap-matrix-scoring-rubric-v1.md` | The full scoring rubric, cell by cell |
| **3 Deliverable** | `references/fix-as-design.md` | Every finding at severity ≥ 2 gets a NOW → PROPOSED wireframe |
| | `references/deliverable-deck.md` | The single-file scrolling deck: four hard rules and three traps |
| | `references/deck-template.html` | A blank, unbranded deck to clone |

---

## The three rules it actually enforces

**Walk the flow, then look at the screens.** A static screen-by-screen review misses every failure
that lives *between* steps and *between* branches. Findings are anchored to a position in a flow —
which flow, which step, which of the four cognitive-walkthrough questions failed — not to a screen.

**Evidence is tiered, and 🟡 never gets promoted to ✅ quietly.** Every claim carries its source and
its tier: not done / synthesised, unverified / confirmed first-hand. Conclusions you overturned on
yourself during the research go in the first chapter of the deliverable, stated plainly.

**A finding at severity ≥ 2 must carry a wireframe.** A written fix alone isn't finished: the
client reads it and is still imagining something, and an imagined thing can be neither rejected nor
scheduled.

Severity uses Nielsen's 0–4 definitions rather than "it feels worse than product X" — with no
competitor as a reference point, that is the only thing stopping severity from drifting.

---

## Requirements

Claude Code, and a browser the agent can drive for the walkthrough step. Nothing else — every file
is plain text and there are no dependencies.

The methodology sources are cited at the foot of each reference (Nielsen Norman Group, Apple HIG,
Material, IBM Carbon, W3C WCAG and DTCG, the original Wharton cognitive-walkthrough paper, Brad
Frost, Alla Kholmatova, and others).

The pricing section gives structure and proportions only — put your own numbers in.

## Licence

MIT. See [LICENSE](LICENSE).
