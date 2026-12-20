# UX Gap Matrix · the core deliverable

The centre of the project. AI drafts it; **you decide the priority order and whether something is
worth borrowing.** That judgement is what the client is paying for — never hand it to the AI.

## Structure

| # | Competitor UX pattern | JTBD it serves | Client: Has / Partial / Missing | Borrow? (Adopt / Adapt / Avoid) | Impact on north-star (H/M/L) | Effort (H/M/L) | Recommendation | Priority |
|---|---|---|---|---|---|---|---|---|

- **Three borrow verdicts**: **Adopt** (take it) / **Adapt** (rework it) / **Avoid** (deliberately
  don't — a differentiation decision, routinely skipped, and often the most valuable row on the sheet).
- **Priority is a judgement informed by Impact ÷ Effort** — but **you set the final order**. It is
  not the output of a formula.

## Scoring rubric (S / L / AI / E → four buckets) · every score carries a reason
Finer than a single Impact column: three axes plus a coarse effort estimate, mapped to bucket
labels a client can read. **AI scores, human orders.** Every row starts from a `confirmed`
evidence-log **E-ID**; no E-ID, no row.
- **S · Strategic severity** — weight against *the client's wedge*, not how well the competitor
  does it. High = hits the wedge or is a table stake; Med = hurts experience, not fatal;
  Low = parkable.
- **L · Adoption leverage** — would fixing it actually make the team use the thing? High = removes
  a stated reason for abandonment (onboarding, first-model friction, cognitive load); Med = helps
  retention, not decisive; Low = little effect on adoption.
- **AI · AI opportunity** — can AI give the client something the competitor can't match? High = AI
  lets the client do what the competitor cannot (**generate or simplify**, not merely query);
  Med = reduces effort but isn't exclusive; Low = **it's a UX problem, solve it with UX** — don't
  bolt AI onto it.
- **E · UX effort** — quick / medium / heavy. Deliberately coarse; it only has to sort.

**The four buckets (clients read the bucket, not the raw scores):**
| Bucket | Trigger | Meaning |
|---|---|---|
| **Quick Win** | High L + quick E | High adoption return, low cost → do first |
| **Strategic Bet** | High S + High AI + medium/heavy E | Attacks a competitor weakness where AI gives an edge → the moat gets built here |
| **Table Stake** | High S + Low AI | Parity. Matching it doesn't win; missing it loses the deal |
| **Park / Skip** | Low S | Named and set aside on purpose, with a one-line reason. Protects focus |

**Human in the loop (not optional):** AI produces S/L/AI/E, the bucket, and one line of reasoning
per score from the evidence log → you reorder or overrule. The matrix carries a
`Human override + reason` column so disagreement leaves a trace. That trace is part of what makes
it credible.

**Enriched column set:**
`E-ID | Surface | Gap | JTBD | Has/Partial/Missing | Borrow | S | L | AI | E | Bucket | Recommendation | Human override | Linked Figma`
> Condensed for runtime; the full rubric with cell-by-cell examples is in
> [gap-matrix-scoring-rubric-v1.md](gap-matrix-scoring-rubric-v1.md) (ships with this skill).

## Prompt (generate the draft)
```
Build a UX Gap Matrix draft from the synthesis notes + JTBD list below.
Columns: Competitor pattern | JTBD served | Client has/partial/missing |
Borrow (Adopt/Adapt/Avoid) | Impact on north-star (H/M/L) | Effort (H/M/L) | Recommendation.
For each row:
- Recommendation must be specific and actionable (not "improve usability").
- Include at least 2 "Avoid" rows where copying the competitor would hurt the client's
  differentiation — argue why.
- Do NOT assign final priority order; leave Priority blank for me to set.
North-star: [...]  Synthesis: [PASTE]  JTBD: [PASTE]
```

## 🔵 Human checkpoint (where your value actually sits)
1. **Reorder the priorities.** The AI gives H/M/L; you give the final 1→N, against the client's
   resources, stage and strategy.
2. **Pick the one gap to do first.** That is what the Figma concept — and the next engagement —
   is about.
3. **Write 2–3 Strategic Perspective lines** for the front of the report:
   - A framing observation ("this is a positioning problem first and a UX problem second")
   - **One hypothesis still to be tested.** Show the angle; keep the conclusion inside the paid
     deliverable. Don't give it away.
4. **Confirm the Avoid rows.** Where you deliberately don't copy the competitor is usually where
   the differentiation lives.

## Assembly
Final Gap Matrix + Strategic Perspective + priority order + next design steps → into the report
template. The top-priority gap is the natural hook for a Figma concept.
