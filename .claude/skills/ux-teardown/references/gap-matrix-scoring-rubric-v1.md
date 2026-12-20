# Gap Matrix — Scoring Rubric
**Template v1 · agency reusable asset · companion to Evidence Log v1**

The Gap Matrix is the hinge: research decides what matters, design acts on it. This
rubric exists so priority is **explainable, repeatable, and human-owned** — not a
black-box number and not taste.

Rule that never bends: **AI drafts the scores, the human sets the priority.** Prioritisation
is the thing the client is paying for. The rubric makes the judgment consistent; it does
not replace it.

Every Gap Matrix row starts from a `confirmed` Evidence Log ID. No E-ID → not on the
matrix yet. That keeps the whole thing traceable back to sourced, signed-off evidence.

---

## The three scoring dimensions

Score each gap on three axes. Each score must cite a criterion below — a score with no
stated reason is invalid (scoring is auditable too).

### S — Strategic Severity (weight to the client's wedge)
Not "how good the competitor is at this" — "how much does this matter to *the client's* fight".

| Score | Criterion |
|---|---|
| **High** | Hits the wedge directly (e.g. for a product whose wedge is adoption / ease-of-use) **or** is a table stake — miss it and you're out of consideration. |
| **Med** | Hurts experience but isn't decisive; a clear improvement, not a dealbreaker. |
| **Low** | Nice-to-have / edge case. Candidate to **park** (see output buckets). |

### L — Adoption Leverage (does fixing it move "will the team actually use it")
Adoption is where tools in this space live or die. This axis keeps that front and centre.

| Score | Criterion |
|---|---|
| **High** | Fixing it directly removes a reason teams abandon the tool (onboarding, first-model friction, cognitive load). |
| **Med** | Helps stickiness but isn't the make-or-break moment. |
| **Low** | Little effect on whether the tool gets adopted. |

### AI — AI Opportunity (can AI give the client an *unfair* advantage here)
The differentiation the proposal promised. Anchored to the research spine:

> Worked example: the incumbents in this category use AI mainly to **query** an existing
> complex model; the client's opening is AI that **generates or simplifies** it.

| Score | Criterion |
|---|---|
| **High** | AI lets the client do something the rivals can't — **generate or simplify** ("here are the 3 core domains you need", "this is over-engineered"). The rivals only query. |
| **Med** | AI reduces cognitive load but isn't exclusive to the client. |
| **Low** | AI adds little; this is a pure-UX problem. Solve it with UX, not AI. |

### E — UX Effort (rough, for sequencing only)
`quick / medium / heavy`. Coarse on purpose — you're a UX consultant, not the eng team.
Flag build-heavy items; don't pretend to estimate engineering precisely.

---

## Output buckets (the explainable priority label)

Scores map to one of four buckets. This is what the client reads — a defensible label,
not a raw number. (First three mirror the field-standard Quick Win / Strategic Bet /
Table Stake split; the fourth makes "what we deliberately skip" explicit — positioning
is also about what you refuse.)

| Bucket | Trigger | Meaning |
|---|---|---|
| **Quick Win** | High L + `quick` E | High adoption payoff, low effort. Do first. |
| **Strategic Bet** | High S + High AI + `medium/heavy` E | Attacks a rival weakness where AI gives an edge. This is where the moat gets built. |
| **Table Stake** | High S + Low AI | Must-have parity. You're catching up, not winning — but skipping it loses deals. |
| **Park / Skip** | Low S | Named and set aside on purpose, with a one-line reason. Protects focus. |

---

## Human-in-the-loop (non-negotiable)

1. **AI drafts** — from the Evidence Log, AI proposes S / L / AI / E scores + a bucket +
   a one-line rationale per score.
2. **Human overrides** — you re-rank, overrule any score, and make the final call. The
   matrix carries a `Human override + reason` column so every change is visible.
3. **Disagreement is kept, not erased** — if your call differs from the AI draft, the
   reason is logged. That trail is part of "trustworthy".

---

## Filled example (continues Evidence Log E001)

| Column | Value |
|---|---|
| E-ID | E001 |
| Gap (from evidence) | New users can't map object relationships without vendor-led onboarding |
| Implication | have/lack/borrowable → **borrowable**: guided / AI-suggested first model |
| S — Severity | **High** — steep learning curve is the adoption battleground |
| L — Adoption leverage | **High** — first-model friction is a top abandonment point |
| AI — Opportunity | **High** — AI can *generate* a starter model; the incumbents only let you query one |
| E — Effort | Medium |
| **Bucket** | **Strategic Bet** — high severity + high AI edge, attacks the incumbent's core weakness |
| Human override + reason | *(you confirm or overrule — final priority is the human call)* |

Trace it end to end: **E001 (sourced) → Strategic Bet → a Figma concept for an
AI-suggested first model.** Evidence to interface, every step citable.

---

## Gap Matrix column set (what a finished row carries)

`E-ID | Surface | Gap | Implication | S | L | AI | E | Bucket | Rationale | Human override | Linked Figma`

Columns `S / L / AI / E / Bucket` are this rubric. `Linked Figma` is the interface end of
the spine — filled in Track B.

---

*v1 — expand in use. This rubric + the Evidence Log are the two assets that make the
"trustworthy research → design" wedge real and reusable across clients.*
