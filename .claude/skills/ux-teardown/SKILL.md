---
name: ux-teardown
disable-model-invocation: true
description: >
  A standardised, AI-assisted delivery pipeline for competitive UX teardowns and single-product
  expert reviews. Use when running a competitive UX research / teardown / gap-matrix engagement,
  a Jobs-to-be-Done analysis, or an expert review of a B2B or dev-tool product — or when the
  user says "tear down this product's UX", "do a competitive UX study", "build me a gap matrix",
  "benchmark our experience against X", "review our search / results / detail page", or
  "productise my UX research". Runs a research project as a repeatable four-stage pipeline:
  Intake → Discovery → Analysis → Deliverable.
---

# UX Teardown · a competitive UX research pipeline

Turns a "Competitive UX Teardown & Gap Matrix" engagement into a **repeatable, AI-assisted
pipeline.** Every new client swaps three inputs — **their product, the benchmark competitor, the
target user** — and the process doesn't move.

## Start here (if this is your first run)

**The shortest path — a client hands you a SaaS test account and wants a UX review:**

1. Work through the checklist in [references/intake.md](references/intake.md) and lock down
   **4–6 core task flows**. Don't review "the whole product."
2. Read the **walkthrough boundaries** in
   [references/product-access.md](references/product-access.md) (⛔ don't press destructive
   controls, don't spend the client's credits) **before** you open the browser.
3. Follow [references/flow-walkthrough.md](references/flow-walkthrough.md): **walk the flow first,
   then look at screens.** Four questions at every step; a finding is anchored to
   "flow N, step M, question ③."
4. Capture every finding as you go — the pipeline is in
   [references/capture-visuals.md](references/capture-visuals.md).
   (⚠️ **A browser screenshot does not write a file.** Use the channel documented there.)
5. Set severity 0–4 with [references/heuristic-benchmark.md](references/heuristic-benchmark.md),
   and run the 12 visual dimensions in [references/visual-audit.md](references/visual-audit.md).
6. **Every finding at severity ≥ 2 gets a NOW→PROPOSED wireframe** —
   [references/fix-as-design.md](references/fix-as-design.md). **This step is not optional.**
   Skip it and all you've done is point at problems.
7. **Clone [references/deck-template.html](references/deck-template.html)** for the single-file
   HTML deck — a blank starter with the four hard rules, the capture lightbox and the wireframe
   strip already wired in. The mechanics and the traps are in
   [references/deliverable-deck.md](references/deliverable-deck.md); run its checklist before you send.

**With a benchmark competitor**, add the evidence-gathering step before 3
([references/sources.md](references/sources.md) → [references/synthesis.md](references/synthesis.md))
and finish with [references/gap-matrix.md](references/gap-matrix.md).
**Without one**, take the single-product expert-review variant in §2.

## The core principle: separate judgement from execution (augment, don't rebuild)

> **AI does the outsourceable execution layer** — collecting, transcribing, first drafts,
> typesetting. **You keep the judgement layer** — positioning, priority, strategic recommendations.

Every stage has a **human checkpoint 🔵**. The one that matters most:
- **Priority in the Gap Matrix, and whether a capability is worth adding at all, is decided by a
  human. Never hand it to the AI.** That judgement is what the client is paying for; outsource it
  and you fall back to the execution layer, where the rate is lower.
- The AI produces drafts, raw material and structure. You cut, order, judge, and set the tone.
- **Traceability rule (the anti-hallucination gate)**: every pain point and quote the AI extracts
  **carries its source** (which review, which transcript, which screen). Budget a **~1:4 review
  ratio** — the AI synthesises for an hour, you audit the sources for fifteen minutes. The research
  is blunt about why: AI literature synthesis has been measured with hallucination rates as high as
  91%, and models are weak at fine-grained and abstract judgement. **It is strong at collecting;
  you are strong at deciding.**

## The AI-trap checklist (run it at the human gate)
Before any conclusion ships, walk these:
1. **Similar ≠ the same.** Don't extrapolate "similar paradigm or feature set" into "same market,
   buyers choose between them." A heavyweight reference point is not a real alternative.
2. **The marketing layer ≠ the capability layer.** What the site says is not what the product does.
   **The gap between them is a gold seam** — but it isn't a conclusion until you've walked the
   product and confirmed it.
3. **Aggregator sites lag the product.** G2 and review sites trail the current release. Trust
   **recent, first-hand** evidence.
4. **Capability difference vs usage difference.** Before you write "product X can't / doesn't /
   only does Y", go back to the source and check whether you're looking at a limit of the product
   or a limit of how one person used it. This is where false dichotomies get manufactured.

## The four stages

### 0 · Intake / scoping (half a day — and chargeable on its own)
- Read [references/intake.md](references/intake.md): a fixed question set, then lock the scope.
- 🟠 AI: call notes → scoping doc + proposal draft.
- 🔵 You: ask the three questions that matter, confirm the benchmark, and extract **the one
  decision the client is stuck on.**
- Output: a locked scope and a benchmark list.

### 1 · Discovery / evidence
- **Read what they already have first**: existing user feedback, usability data, support tickets.
  Don't start from zero.
- **Benchmark 2–3 competitors** (one direct, dug into deeply; 1–2 indirect) rather than one — it
  also makes the "deliberately don't copy this" argument (Avoid) much easier to support.
- Read [references/sources.md](references/sources.md) and work the source checklist.
- 🟠 AI tooling:
  - `yt-dlp` for subtitles from competitor demos and tutorials; a Reddit CLI for complaints.
  - Web search for G2 / Capterra reviews, official docs, changelogs, existing teardowns.
  - You or the client capture the key screens (or pull them from video).
- 🟠 AI: use the prompt in [references/synthesis.md](references/synthesis.md) to turn raw
  transcripts and reviews into **structured UX notes**, organised by functional area (patterns,
  pains, aha moments).
- 🔵 You: check what's true, and add your own observations of the client's product.

### 2 · Analysis (where your value sits)

> **⚡ Variant: a single-product expert review, with no competitor**
> When the client says "review our search / results / detail page" and has no benchmarking need,
> **don't force the competitive pipeline onto it.** Run the short version:
> - **Skip**: competitor evidence gathering, and [gap-matrix.md](references/gap-matrix.md) —
>   with no "they have it, you don't", a Gap Matrix is meaningless.
> - **Keep everything else**: flow-walkthrough (walk the flow first) → the two-lens per-screen
>   review → the Nielsen scorecard and proxy metrics in
>   [heuristic-benchmark.md](references/heuristic-benchmark.md) → the 12-dimension rubric in
>   visual-audit.
> - **Shift the weight**: onto the client's own **quantitative behavioural data** (analytics,
>   heatmaps, attention and scroll maps, rage and dead clicks). With no competitor as a reference
>   point, **real user behaviour is the only external reference you have** — see
>   heuristic-benchmark §3.
> - **Swap the deliverable**: Gap Matrix → **a list of finding cards plus an Impact × Effort
>   matrix**, each card carrying a 📊 data anchor and a 🔎 disconfirmation check. The deck
>   structure is unchanged; move "cross-surface themes" and the scorecard earlier.
> - **Price it a bracket below** the full competitive study (no competitor evidence work). It
>   works well as a lead-in or a follow-on — a review naturally raises "shall we benchmark this
>   against someone now?"
> - ⚠️ The biggest risk in a single-product review is **severity drift, because there's no
>   reference point.** Hedge it: use Nielsen's 0–4 definitions strictly, plus reach from the
>   behavioural data. Never "I think it's worse than product X."

- **How to access and walk the product**: read
  [references/product-access.md](references/product-access.md) — a web page needs only a URL;
  **a SaaS product starts behind a login and that's where the product is.** A test account plus a
  browser you drive, walking the core flows screen by screen, is what catches
  **interaction-level problems** (empty / loading / error states, flow breaks, dead ends,
  recovery). That is what a self-serve screenshot tool cannot see, and what you charge for.
  Lighter tier: client screenshots. Top tier: a client screen recording.
- **The capture pipeline — proactive, don't wait to be asked**: read
  [references/capture-visuals.md](references/capture-visuals.md). **Rule: if the deliverable needs
  images, go and get them.** First-hand captures (⚠️ a browser `screenshot` **doesn't write a
  file**, and gif_creator's download frequently doesn't land either — the fallback is
  **export to a page element plus a local HTTP sink**; three tested dead ends are documented so you
  don't repeat them), detail crops with boxes (which can overturn a first read), vendor docs
  imagery (tagged 🟡 with its source), favicons, and SVG diagrams as a last resort. Everything
  base64-embedded, rendered and checked, with source and evidence tier in the caption.
- ⭐ **Walk the flow, then look at the screens (the main engine)**: read
  [references/flow-walkthrough.md](references/flow-walkthrough.md). **A static screen-by-screen
  review misses the failures that live inside a flow and between branches.** Order =
  **application shell → cognitive walkthrough along a real user flow (four questions per step:
  will they try / will they notice / will they connect it / will they see progress) → per-screen
  detail.** The flows you must walk: ① first cold start ② the core value loop ③ every branch
  variant **plus the crossed states** (switch modes midway; check for warnings, merges, undo)
  ④ return and resume. Findings are anchored to **a position in a flow**, not to a screen.
  Includes the **top-bar and IA reduction rules** (an action lives at its object's level;
  "new project" doesn't belong in the editor; duplicate entry points are a flag; the 7±2 myth)
  and the **toast noise rules** (don't toast a self-evident direct manipulation).
- **The two-lens per-screen review (= pass 3 above)**: once the flows are walked, run every main
  screen through a **UX lens** (usability, journey, edge states, copy, discoverability) and a
  **UI lens** (hierarchy and attention, semantic colour, type and spacing, component tokens,
  accessibility, design language). Per screen: **capture + one sentence naming the core task +
  ✓/✗/⚠ findings from both lenses + severity.**
- **Functional / interaction scoring**: read
  [references/heuristic-benchmark.md](references/heuristic-benchmark.md) — run the client's and
  the competitor's 4–6 core task flows through **Nielsen's ten heuristics with severity 0–4**,
  plus **quantifiable benchmarks** (interaction cost, step count, SUS, SEQ). The AI does the first
  multimodal sweep; **you set severity.** With no users yet, use expert-measurable proxy metrics
  (clicks, steps-to-value).
- **Visual / design-system audit**: read [references/visual-audit.md](references/visual-audit.md) —
  a complete, sourced, executable visual review method. It borrows the heuristic-evaluation
  mechanism (inspect → log → rate → prioritise), defines **severity 0–4 = frequency × impact ×
  persistence**, and runs a **12-dimension rubric** (hierarchy / typography / colour / semantic
  colour / spacing grid / layout / component consistency / tokens / icons / states / accessibility
  / design language), each with "what to check · pass · debt signal · prescription · severity."
  It carries **prescriptive rules** (primary vs ghost buttons, at most one primary per screen,
  destructive-action rules, button vs link, when to use a badge / modal / toast), **semantic colour
  decisions** (positive states are green or blue, warnings are amber, always double-encoded per
  WCAG 1.4.1), **de-emphasise toward the background colour, not toward grey**, **three token layers
  plus a debt count** (Interface Inventory: count the greys, the font sizes, the button styles),
  and **brand-to-perceptual-dial alignment.** Every finding is an **atomic finding card**; the
  deliverable carries a per-dimension Pass/Debt/Fail scorecard and an Impact × Effort priority.
  It also includes **anti-slop guardrails** (anchor a named senior role; an anti-sycophancy rule —
  "name the N biggest holes, no flattery"; a source on every finding), a **clarification gate**
  that pins the business context before you start, the **visual DNA** characterisation, four
  questions per screen, review modes, and lenses for microcopy and responsive behaviour.
- ⭐ **Draw the fix; don't just write it**: read
  [references/fix-as-design.md](references/fix-as-design.md) — **rule: every finding at severity
  ≥ 2 gets a NOW → PROPOSED lo-fi wireframe** (evidence page and what-to-change page, in pairs).
  A written fix leaves the client imagining something, and an imagined thing **cannot be rejected
  and cannot be scheduled.** A wireframe turns "change it to what" into an object someone can point
  at and veto. **This is the step where reviewing becomes designing** — and the step where the fee
  moves up a bracket. Includes three skeletons (space reallocation / reroute a flow / silent →
  vetoable), the three-colour semantic, copyable CSS and SVG, and **six honesty guardrails** (draw
  only the change the evidence supports · the NOW side must match the real measurements · tag it
  "lo-fi decision sketch, not a spec" · leave a trace when a proposal is overturned · never draw a
  product you haven't walked).
- 🟠 AI: extract Jobs-to-be-Done with [references/jtbd.md](references/jtbd.md); draft the **Gap
  Matrix** with [references/gap-matrix.md](references/gap-matrix.md) (competitor pattern → client
  has/lacks → how borrowable → design recommendation). Feed severity totals and interaction-cost
  numbers into the Impact column so priority has a quantitative basis.
- 🔵 You: **reorder the priorities, make the strategic call, and write the hypotheses still to be
  tested.**
- Output: a final Gap Matrix plus three strategic observations.

### 3 · Deliverable
- 🟠 AI: draft the report's sections from the matrix; if there's a Figma concept, scaffold it with
  a Figma MCP.
- 🔵 You: rewrite it in your own voice, control the tone, set the final recommendation.
- Structure (a standard consulting proposal): background and comparison → **Strategic
  Perspective** (a frame plus the hypotheses still to test — don't give the conclusion away) →
  scope → Gap Matrix and design recommendations → (optional) Figma concept → timeline and
  investment.
- **Delivery format (a tested production line): a single-file HTML slide deck** — clone
  [references/deck-template.html](references/deck-template.html) (the blank starter that ships with
  this skill, with neutral tokens); the mechanics and traps are in
  [references/deliverable-deck.md](references/deliverable-deck.md).
  Order: cover → contents → **the review method first** (so the client knows how you look at
  things) → business context → **scope and corrections** (publicly list the conclusions you
  overturned on yourself) → TL;DR → the per-screen or per-flow review (**evidence page and
  what-to-change wireframe page in pairs**, image at 60–70% width, plus a product identity chip)
  → cross-surface themes → scorecard and debt count → strategic implications → next steps.
  Four hard rules: **a floating TOC that overlays the content · content runs full width ·
  captures open on click · every numbered finding carries a product capture** (where you can't get
  one, leave a named empty slot — never substitute a drawing).
  Technical notes: `scroll-snap-type:y mandatory` plus keyboard paging; **progressive enhancement**
  (readable without JS); every image base64 in one file; render-verify before sending.
  deliverable-deck.md documents the three traps that will stop you: the lightbox has to compute its
  size in JS, smooth scrolling makes a deep-link landing check impossible to satisfy, and page
  heights need normalising from each PNG's real dimensions.

## Pricing structure (fill in your own numbers)
- **Charge a scoping fee before you start.** Half a day of intake is a deliverable in itself, and
  it filters out clients who aren't serious.
- Price the core research (report + JTBD + Gap Matrix) as a **fixed fee, not by the hour.** You're
  selling judgement, not hours.
- Price the add-ons separately: a Figma concept · a workshop · a second competitor.
- Rough proportions: scoping ≈ 10% of the core research; a Figma concept ≈ 60%; a workshop ≈ 30%.

## Business model: free at the top, paid depth below
- 🆓 **Lead-in**: the client uploads screenshots → a fast self-serve diagnosis. Lowest barrier.
- 💰 **The paid core**: the client gives you a test account → **you walk the interactions
  yourself** and deliver an annotated report. The interaction problems a self-serve tool can't find
  are the thing you're charging for.
- 💎 **Top tier**: the client records their own session → the deepest report, because it contains
  their real intent. For complex products and deep engagements.

## Reuse
- For each new client: copy the process and swap three variables — **client product / benchmark
  competitor / target user.**
- Turn each engagement into a case study.
- The process itself also packages as a **workshop or training course.**
