# Research Synthesis · turning raw material into structured notes

A pile of raw sources (demo transcripts, G2 reviews, Reddit, docs) → **structured UX notes**,
organised by the competitor's functional layers. AI drafts; you check whether it's true.

## Prompt (paste into Claude with the raw material)
```
You are a senior product/UX researcher. I'm doing a competitive UX teardown of
[Competitor] for a client building [Client product] for [target users].
North-star question we're answering: [the one decision].

Below are raw sources: demo transcripts, G2/Capterra reviews, Reddit threads,
docs excerpts, screenshot notes. [PASTE ALL]

Synthesize into structured notes, organized by the competitor's functional layers
([Layer A] / [Layer B] / [Layer C]). For EACH layer give me:
- UX patterns: how it actually works (interaction, navigation, density, defaults)
- User pains: concrete complaints, quoted where possible, with source tag
- "Aha" moments: where users say it clicks / delivers value
- Relevance to our north-star question (high/med/low)

Rules:
- Cite the source type for every pain/aha (e.g. [G2], [demo], [reddit]).
- Separate FACT (observed/quoted) from INFERENCE (your read) — label inferences.
- Be concrete, no generic UX platitudes. If evidence is thin on a point, say so.
- End with: "Top 5 signals most relevant to the north-star question."
```

## Tool choice (practitioner experience)
- A general LLM is **weaker at theme detection** than a purpose-built research-synthesis tool
  (Dovetail, Great Question). At volume, or when themes are fine-grained, cluster in the
  specialist tool and use Claude for querying and drafting.
- 71% of practitioners run a **coordinated stack of 3–5 tools**, not one platform. Transcribe with
  a specialist (higher accuracy); wire the pipeline with n8n/Make.

## 🔵 Human checkpoint
- Spot-check the quotes: does the review or the transcript actually say that? Cut anything the AI
  filled in. **Every line must trace to a source** — budget roughly 1:4 (AI synthesises for an
  hour, you audit the sources for fifteen minutes).
- Add your own first-hand observations from **using the competitor**. The AI has never used the
  product; this is your increment.
- Confirm the functional layering is right. **Wrong layers, skewed matrix.**

## Evidence Log (12 fields) · the traceability spine
Every **claim** in the synthesis notes gets a row. This is the part a client cannot get by
prompting an AI themselves: sourcing, human review, and a name against it. Columns 10–11 feed
straight into the Gap Matrix.

`ID (E001…) | Surface | Finding (one falsifiable sentence) | Type (pain/strength/pattern/AI-feature) | Source (URL or locator — no locator, not evidence) | Source type (official / analyst / first-hand / your inference) | Verbatim (≤15 words) | Verdict (confirmed / unverified / disproven / needs 2nd check) | Confidence (high ≥2 independent sources / med 1 source / low single unreproduced) | Severity for client (H/M/L, relative to the client's wedge) | Implication (have / lack / borrowable + one line) | Reviewer + date`

**The 1:4 audit, before any row flips to `confirmed`:** the locator really resolves · the verbatim
is real and short (paraphrase = inference, move it to an inference row) · the source type is
honest (a vendor blog is not a user report) · confidence matches the number of sources ·
inferences are labelled · severity is judged against *the client's wedge*, not general annoyance.

**Never invent a quote to fill a row.** A row with no source stays `unverified` forever.
That discipline **is the product**.
> Condensed for runtime; the full 12-field spec with worked examples is in
> [evidence-log-template-v1.md](evidence-log-template-v1.md) (ships with this skill).

## Output
Layered UX notes (facts + pains + ahas + relevance) plus the **evidence log** → on to
[jtbd.md](jtbd.md) and [gap-matrix.md](gap-matrix.md). Ship the confirmed log as an **evidence
appendix** with the report: it is the visible difference between this and AI slop.
