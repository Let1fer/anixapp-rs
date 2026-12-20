# Evidence Log — Competitive Teardown
**Template v1 · agency reusable asset**

The evidence log is the physical proof of the "trustworthy" wedge. Every claim in a
teardown, Gap Matrix, report, or Figma decision must trace back to a row here. This is
the thing a client cannot get by prompting AI themselves: sourced, human-verified,
signed-off findings.

Two jobs, one artifact:
1. **Block the AI-slop failure modes** — hallucinated citations, unsourced conclusions,
   treating a vendor's marketing claim as fact.
2. **Feed the Gap Matrix** — columns 10–11 hand off directly to prioritisation, so
   nothing gets redesigned on taste alone.

---

## Field structure

| # | Field | What goes in it | Why it exists |
|---|---|---|---|
| 1 | **ID** | E001, E002… | Anchor for traceability. Gap Matrix rows, report claims, and Figma decisions all cite this ID. |
| 2 | **Surface** | Which product area (e.g. Ontology Builder / Workshop / Pipeline Builder) | Keeps findings comparable across the teardown. |
| 3 | **Finding** | One-sentence conclusion, plain language | The claim itself. Must be falsifiable, not vague ("navigation breaks past ~50 nodes", not "it's complex"). |
| 4 | **Type** | pain point / strength / pattern / AI-feature | Lets you cluster later by JTBD and by AI-opportunity. |
| 5 | **Source** | Exact URL or locator (doc page, G2 review link, Reddit thread) | Citation auditing. No locator = the row is not evidence yet. |
| 6 | **Source type** | official material / analyst (G2·Gartner) / first-hand user (Reddit·HN·review) / your inference | Weighting. Vendor/marketing = weak signal; repeated first-hand user reports = strong. Your own inference must be labelled as inference, never laundered into fact. |
| 7 | **Verbatim** | The source's own words, ≤15 words | Anti-hallucination guard. Forces you to separate "what they said" from "what I concluded". If you can't quote it short, you're paraphrasing into risk. |
| 8 | **Verdict** | confirmed / unverified / disproven / needs 2nd check | The human review gate. This is where the 1:4 review ratio lands. Nothing ships as "confirmed" without it. |
| 9 | **Confidence** | high (≥2 independent sources) / medium (1 source) / low (single unreplicated complaint) | Repetition across independent threads = trust. One-off opinions get discounted, not deleted. |
| 10 | **Severity for client** | high / medium / low — strategic weight for the client | Drives Gap Matrix priority. A real pain that doesn't matter to the client's wedge is still low. |
| 11 | **Implication** | have / lack / borrowable + one line | Direct hand-off to the Gap Matrix. "[Competitor] does X; client lacks it; borrowable via Y." |
| 12 | **Reviewer / date** | initials + date | Sign-off. This is what "we stand behind every claim" means in practice. |

---

## Filled example row (format demo)

> The source below is a placeholder. Never invent a citation to fill a row — an
> unsourced row stays `unverified` until a real locator is added. That discipline *is*
> the product.

| Field | Value |
|---|---|
| ID | E001 |
| Surface | Ontology Builder |
| Finding | New users can't map object relationships without a vendor-led onboarding session |
| Type | pain point |
| Source | *[example — replace with verified G2/Gartner/community locator]* |
| Source type | first-hand user |
| Verbatim | *[≤15-word quote from the actual source once located]* |
| Verdict | needs 2nd check |
| Confidence | low (single source so far) |
| Severity for client | high — steep-learning-curve is the adoption battleground |
| Implication | [Competitor]: heavy setup. Client could win on AI-assisted model bootstrapping. Borrowable → guided / AI-suggested first model. |
| Reviewer / date | <initials> / <date> |

---

## Review checklist (the 1:4 pass — what the human actually checks)

Run this on every row before it flips to `confirmed`:

- **Locator resolves.** The URL/page actually exists and actually says this. No locator → stays `unverified`.
- **Quote is real and short.** Verbatim ≤15 words, matches the source. If you rewrote it, it's inference — move it to a labelled inference row.
- **Source type is honest.** A vendor blog is not a user report. An analyst summary is not first-hand.
- **Confidence matches source count.** Don't mark `high` off one enthusiastic Reddit comment.
- **Inference is labelled.** Anything you concluded (vs. what a source stated) is tagged as your inference in column 6.
- **Severity is client-relative.** Scored against the client's wedge, not "is this generally annoying".

---

## How this becomes a deliverable (the sellable part)

- **Evidence appendix.** The confirmed log ships *with* the report as an appendix — not
  hidden in the back office. It's the visible difference between your work and AI slop.
- **Traceability spine.** Every Gap Matrix priority and every Figma concept cites an
  E-ID. A client (or their investors) can pull any design decision back to sourced,
  signed-off evidence. That's evidence-to-interface, made auditable.
- **Reuse.** Columns 1–9 are client-agnostic. Only 10–11 are re-scored per client.
  Second engagement onward, you're filling a proven structure, not inventing one.

---

*v1 — expand in use, don't pre-build. Next companion asset: the Gap Matrix scoring
rubric (how column 10 severity + AI-opportunity get scored consistently).*
