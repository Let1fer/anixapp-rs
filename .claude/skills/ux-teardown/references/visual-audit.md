# Visual / Design-System Audit (the UI layer)

The companion to [heuristic-benchmark.md](heuristic-benchmark.md): that one covers the
**functional and interaction layer**, this one covers **visuals and the design system.**
A functional review asks "is it usable?" A visual review asks "**does it look right · is it
consistent · is it accessible · is it a system · is it this brand?**"

> Four ideas that run through the whole page:
> ① **Hierarchy is never one lever.** Use at least two of size, weight and colour — never size alone.
> ② **To de-emphasise, move toward the background colour, not toward grey.**
> ③ **Semantic colour always ships with a second encoding** — icon or text (WCAG 1.4.1). "Synced /
>    fresh" is a positive state → green or blue, **not amber.**
> ④ **Most colour, type and spacing debt is really "a hard-coded value where a token belongs."**
>    Prove it by counting.

---

## 0 · Method: borrow the mechanism of heuristic evaluation, swap in visual dimensions

- The mechanism is the same as **heuristic evaluation**: `inspect → log → rate → prioritise`.
  **Three to five independent reviewers averaged** is the reliable form (one reviewer is not
  reliable — NN/g). Let the AI do the first multimodal sweep; **a human sets severity.**
- Every finding is an **atomic finding card** (see §1). A finding with no "change it to *this*
  value" is not finished; **at severity ≥ 2 it also needs a NOW→PROPOSED wireframe**, see
  [fix-as-design.md](fix-as-design.md).
- **Severity 0–4 (NN/g) = frequency × impact × persistence.** Persistence is the one people
  forget: a token-level drift that recurs on every screen rates a 3 even when it "looks small."
  | Score | Meaning |
  |---|---|
  | 0 | Not a problem |
  | 1 | Purely cosmetic, fix if there's time |
  | 2 | Minor, low priority |
  | 3 | Important, must fix (site-wide hard-coded colour; semantic colour collision on a headline metric) |
  | 4 | Catastrophe, must fix before release (body contrast < 4.5:1; focus not visible; meaning carried by colour alone) |

### 0.0 · Pin the business context before anything else (the clarification gate)
**A visual review with no business context is generic slop.** Before you start, nail the context
with three structured questions (make them multiple-choice if it helps force a decision), then open
the review:
1. **Product goal** — what business outcome is this page or product meant to produce?
2. **User goal** — what does the user most want to achieve when they arrive here?
3. **The page's core task** — what is the single most critical step they have to complete?

→ From then on, every visual finding is tested against those three: does it **help or hinder the
core task**, rather than an opinion about attractiveness detached from the business.
Order: §0.0 pin the context → §0.3 characterise the visual DNA → §3 audit dimension by dimension.

### 0.1 · Anti-slop guardrails (attach these to the human gate)
These suppress the AI's tendency to flatter and generalise — which is exactly the judgement layer
a self-serve tool can't supply and you can charge for:
- **Anchor an expert role**: review explicitly as a named senior role (a Principal Product Designer
  or Design System Lead at an Apple- or Airbnb-calibre team), not a generic "assistant" voice.
  The baseline rises immediately.
- **Anti-sycophancy rule**: require "name the N biggest holes, give evidence for each, and do not
  only say nice things." A critique **balances criticism with rationale**; it is not a compliment.
- **Every finding carries its source**: name the problem *and* give the fix plus the authority
  (WCAG, a platform spec, a stated principle). A judgement with no source is demoted to 🟡 unverified.
- **Close the loop**: after the fixes, re-run the affected dimensions and track the finding count down.

### 0.2 · Review modes (choose what you're auditing; you don't always need all twelve)
Run all 12 dimensions, or focus on one. Ask "what are we auditing this time?" before attaching
dimensions — it avoids both scattershot and missed layers:
`visual spec (hierarchy / type / colour)` · `semantic colour` · `accessibility` ·
`design-system debt (tokens / consistency)` · `brand & design-language consistency` ·
`states & edge cases` · `UX copy`.

### 0.3 · Characterise the "visual DNA" first (describe before you critique)
**Don't open with criticism.** Describe the product's current visual language neutrally first; it
becomes the baseline every later finding is measured against. Every "inconsistency" finding across
apps, screens or competitors is produced by comparing two of these:
| Dimension | What to capture |
|---|---|
| Colour | Primary / secondary / accent hex plus the neutral ramp; warm or cool temperature |
| Typography | Families (serif / sans / rounded), weight pairings, type scale |
| **Shape & material** | Rounded vs square; flat vs frosted glass vs neumorphic; stroke vs shadow |
| **Imagery / illustration** | Photography vs illustration vs 3D; the mood |
| Motion character & tone of voice | Fast and springy vs slow and steady; formal vs playful |
→ Produce one sentence: "this product's design language ≈ ___".
**Across apps or competitors, characterise each separately, then compare** — that comparison feeds
the design-language break test in §2.4 directly.

**Four questions per capture** (apply to each screen for fast triage): ① is the information
architecture clear enough, and why ② which action does the visual hierarchy actually emphasise
③ which micro-interactions are worth borrowing ④ as a user, where would you be confused.

---

## 1 · The finding card (the atomic unit)

```
F-NN · [dimension] · severity 0–4
[capture, with the problem boxed]
What's wrong:  one specific observation (not "the typography feels messy")
Where:         screen / component + how many places it recurs (the persistence signal)
Why:           the principle or spec violated — cite it (WCAG 1.4.3 / Material state spec /
               8pt grid / token drift)
Severity basis: frequency × impact × persistence → score
Fix:           exactly what changes (value → value)
Should use:    the correct token / spec / component
Effort:        S / M / L (feeds the priority matrix)
```

**Worked example**
> **F-014 · Semantic colour · severity 3**
> *What's wrong:* the success toast and the destructive-delete button use the same `#E5484D` red.
> *Where:* the toast system plus 3 CTAs — recurs site-wide (high persistence).
> *Why:* it breaks colour-as-meaning; success reads as danger. Violates the intent of semantic
> tokens (Frost) and standard state-colour convention.
> *Fix:* map success to `color.feedback.success` (green family); reserve red for
> destructive/error.
> *Should use:* `color.feedback.success` / `color.feedback.danger` alias tokens. *Effort:* S.

---

## 2 · The prescriptions (rules you can check against directly)

### 2.1 Visual encoding of hierarchy
Three frameworks saying the same thing: **Refactoring UI's "emphasise by de-emphasising" ·
Erik Kennedy's "up-pop / down-pop + the squint test" · NN/g's "scanning patterns + Gestalt
grouping."**

- **A level of hierarchy uses ≥2 levers** (size / weight / colour contrast). **Never size alone** —
  that is the beginner's tell.
- **Three text tiers on a light ground**: primary = dark but **not pure black**; secondary = mid
  grey; tertiary = light grey. Three is usually enough.
- **Only two UI weights**: body 400–500, emphasis 600–700. **Never below 400 for small UI text**
  (large display headings only).
- **Only the single most important element on the screen** (page title, or the one headline number)
  gets full up-pop — largest, heaviest, highest contrast. Everything else mixes up and down. A big
  number can be "large but *lighter* in weight."
- ⭐ **De-emphasis — this is where most of the damage is:**
  - **Light grey text is not a universal de-emphasis tool.** What you want is *lower contrast*.
    Grey happens to achieve that on a white ground and **falls apart the moment the ground is
    coloured.**
  - **On a coloured ground, de-emphasise toward the background colour**: either lower the opacity
    of white text so the ground comes through, or pick a colour of the same hue with adjusted
    saturation/lightness. **Not by adding grey.**
  - **Turn the surroundings down before turning the subject up.** If the subject doesn't stand out,
    first cut the contrast and weight of what's around it.
  - **Label small and grey, value large and dark.** Never give a label the same weight as its value.
- **Group with space, not lines and boxes** (Gestalt proximity): elements in a group must be
  visibly closer to each other than to the next group. A label floating midway between two values
  is grouping ambiguity and fails. Common region (a card, a tinted ground) binds things into a unit
  — use it deliberately, not decoratively. Similarity: same role, same treatment. Figure/ground: a
  foreground layer (modal, toast) should read as *figure* floating over a quiet *ground*.
- **Scanning patterns**: headings must be prominent enough to support layer-cake scanning (the eye
  hopping between headings). Not prominent enough and it degrades into inefficient F-shaped
  reading — a hierarchy-failure signal. Put the signature information top-left, with a strong
  anchor (hero or KPI).
- ✅ **Run a squint test on every screen.** Defocus: the first thing you see must be the thing that
  matters most. If the sidebar or an ad grabs first, the hierarchy is inverted.

### 2.2 Semantic / state colour
- **Name semantic colours by meaning, not hue**: the token is `color-success`, never
  `sierra-green` — decoupled from the brand, survives a rebrand or a theme.
- **Standard mapping (with rationale and boundaries):**
  | Meaning | Colour | Note |
  |---|---|---|
  | success / normal / valid / **added** | **Green** | "go" |
  | error / danger / destructive / **deleted** | **Red** | grabs attention immediately |
  | warning / pending / **changed** | **Amber / yellow** | Carbon splits it: orange = serious warning, yellow = general |
  | info / in progress / passive | **Blue** | neutral supplementary information |
  | neutral / draft / not started | **Grey** | |
  | anomaly / undefined outlier | Purple | Carbon's boundary convention — don't press it into service as a second success |
- **Brand colour ≠ semantic colour. Don't reuse it.** Even if the brand colour is green, don't make
  it success: users can't separate "on-brand" from "it worked", and a rebrand then pollutes every
  state. Derive from the brand if you like, but it must be **its own token.**
- **Diff semantics** (the git/IDE convention): added = green, deleted = red, modified = amber,
  **moved = a fourth, distinct treatment** (don't let "it moved" read as "deleted and added").
- ⭐ **The test that separates a positive state from a warning:**
  - "Synced / fresh / new data available" is **positive information → green or blue, not amber.**
    Amber means "needs attention / something is off"; using it for a healthy state manufactures a
    false alarm.
  - Amber is reserved for states the user **should notice or act on** (data is stale, approaching a
    limit, a non-blocking problem). Red is reserved for blocking errors, destruction and failure.
  - **The test, in one line**: *does this state require the user to worry or to act?* Yes → warning
    (amber) or error (red). No, it's just healthy or neutral news → success (green) or info (blue).
- **WCAG double encoding and contrast (hard lines):**
  - **1.4.1 (A): colour cannot be the only signal.** Every state colour gets an icon, shape, text
    or texture alongside it (Carbon pairs an icon with every state). Required field = red text
    **and an icon**; error = red border **and an error icon and a message**; link = colour **and an
    underline.**
  - **1.4.3 (AA): body text ≥ 4.5:1; large text (≥24px, or ≥18.66px bold) ≥ 3:1.**
  - **1.4.11 (AA): non-text (button and input borders, switches, focus rings, meaningful icons,
    chart lines and fills) ≥ 3:1.**

### 2.3 Prescriptive rules for component use
**Three levels of button emphasis (the main rule):** visual weight maps to **how important the
action is within the task**, not to its semantics.
| Emphasis | Material 3 | Carbon | Apple HIG | When |
|---|---|---|---|---|
| High (primary) | Filled | Primary | Filled | The single most important, completing or unblocking action on screen: Save / Pay / Submit |
| Medium | Tonal / Outlined | Secondary | Tinted / Bordered | Important but not primary; often sits beside the primary |
| Low | Text / Elevated | Tertiary / Ghost | Plain | Dense UI (toolbars, lists, cards); Cancel |

- ⭐ **At most one primary per screen or per context** (Carbon's "single high-emphasis button";
  Refactoring UI's "one primary per view"; Material's "the one thing you most want them to do").
  Independent regions — several dashboard cards, say — may each have a primary, but only one each.
  **Several equally weighted filled buttons colliding in one decision context is a flag.**
- **Destructive actions**: ① **never the default or the primary** (Apple HIG: people routinely
  click without reading); ② not automatically large / red / loud — it is its own semantic variant
  (Carbon has primary, tertiary and ghost danger; pick by importance); ③ red, with a concrete verb
  as the label ("Delete account", not "OK"); ④ irreversible things get a confirmation whose title
  is a question, with **Cancel as the safe default focus** — and an undo beats a confirmation;
  ⑤ when the user initiated it deliberately (Empty Trash), the confirm button need not use the
  danger style.
- **Button vs link (the URL test)**: changes the URL / navigates → link (activated by Enter).
  Triggers an action or changes state on the current page → button (Space/Enter). Use the real
  semantic element (`<a>` / `<button>`); a `div`/`span` with an `onclick` is not a control (no
  focus, no role, invisible to assistive tech).
- **Badge / tag / chip / label**: a badge is system state or a count (not removable); a tag or
  input chip is user-editable metadata; a filter chip filters content (don't make a chip your
  persistent primary CTA — use a button); a label is a static description. **Don't build a state as
  a removable tag, and don't build a persistent primary action as a chip.**
- **Modal**: the most interruptive thing you have. Reserve it for irreversible confirmations,
  information genuinely required to continue, and splitting a complex flow. **Not for optional
  promotions, not mid-checkout, not for routine errors** (use inline or a banner).
- **Toast/snackbar vs inline vs banner**: **errors do not go in toasts** — they vanish and can't be
  re-read. Toast = transient success or info; field-level validation errors go **inline, next to
  the field**; persistent page- or system-level errors go in a **banner**. Match interruption level
  to severity.
- **Inputs**: **every input needs a persistent visible label outside the field. A placeholder is
  never the only label** — it disappears on focus, assistive tech may not read it, and grey
  placeholder text looks like a pre-filled value. Placeholders are for supplementary examples only
  ("MM/YY").
- **Card**: a scannable snapshot of a single object's key points, and interactive. **Not a
  decorative rectangle.** **One primary action per card.** A box with no object identity and no
  action or decision is a decorative box, not a card — flag it.
- **Tooltip vs inline help**: **information required to complete the task never goes in a tooltip**
  (hover-dependent, frequently unreachable by touch and keyboard). Tooltips carry supplementary,
  non-critical context only; anything longer than a sentence doesn't belong in one.

### 2.4 Design language and branding — how to audit it
- **A design language is the sum of a product's perceptual patterns, held consistent**
  (Kholmatova): tone, typography, colour, iconography, shape, spacing, texture, motion, sound. Two
  products with identical *functional* patterns (button, field — the nouns and verbs) are
  **distinguishable only through perceptual patterns.**
- **Brand traits → the direction of each perceptual dial.** Fix 3–7 personality adjectives plus
  the traits to avoid, then check against them:
  | Trait | Colour | Type | Shape / radius | Spacing | Motion | Voice |
  |---|---|---|---|---|---|---|
  | Trustworthy / steady / safe | Low saturation, blue or neutral anchor | Restrained, high x-height sans or an authoritative serif | Medium radius | **Generous whitespace** | Slow, small, sparing | Plain, reassuring |
  | Bold / lively / energetic | High contrast, multi-colour | Large display type, heavy weights, rounded | **Large radius** | Tight, dense | Fast, springy, exaggerated | Playful, informal |
  | Premium / minimal | Extremely limited palette, mostly neutrals | One refined family, tight tracking | Small or zero radius, sharp edges | Very large, airy | Minimal, precise | Sparse, assured |
- **How to ask the audit question**: not "is it attractive?" but "**what brand personality has been
  declared (or implied), and does every dial point the same way?**" A fintech claiming "steady and
  trustworthy" that ships neon colours, cramped spacing and bouncy motion is a language/brand
  mismatch — flag it.
- **Signals that the language has broken:** ① more than one "visual voice" inside one product (two
  screens that look like two different companies); ② **the seam between two apps or two domains** —
  shared chrome on palette A, an embedded second app on palette B; the radius language changes, the
  type scale resets, the motion character changes, the tone drifts. **One language should survive a
  domain boundary.** (← use this whenever a product is made of two apps: run the perceptual
  checklist on each and mark the mismatches item by item.) ③ Distinguish a **deliberate deviation
  (which has a rule) from accidental drift** (Frost).

### 2.5 Design system and tokens — layers plus a debt count
- **Three token layers** (referenced upward; the higher layer aliases the lower):
  1. **Primitive / global**: raw values. `blue-500=#3B82F6` · `space-2x=32px`
  2. **Semantic / alias**: by intent. `color-action-primary→blue-500` ·
     `color-feedback-error→red-600`
  3. **Component**: `button-background→color-action-primary`
  Curtis (EightShapes) chains it further:
  `#F1F1F1 → gray-100 → color-primary → button-primary-color-background-hover`.
  Governance rule: **local first, promote later** — start inside the component, promote to global
  only once 3+ components share it. Don't globalise early; alias, never copy values.
- The W3C **DTCG** format (first stable version, October 2025) is vendor-neutral JSON: a token
  needs at minimum `$value` and `$type`, with `{group.token}` alias syntax. Material
  (reference → system → component) and Carbon (core → semantic → component) are isomorphic to it,
  so three layers is the industry standard rather than one vendor's opinion.
- **Atomic Design (Frost)**: atoms → molecules → organisms → templates → pages, used here as the
  ladder for taking inventory (is every screen bespoke, or are there reusable atoms and molecules?).
- **Build order from scratch**: ① type scale (~5–8 steps) ② spacing (a 4 or 8pt grid) ③ colour
  (primitive → semantic → component, including light and dark) ④ elevation/shadow (~5–6 levels)
  ⑤ radius (~3–5) ⑥ then components, bound to tokens.
- ⭐ **Auditing "is there a system" = Interface Inventory + counting.** (Frost: screenshot every
  unique treatment of every UI pattern and place them side by side; the redundancy announces
  itself.) **Numbers beat adjectives:**

  | Signal | Bloated (from real audits) | Healthy target |
  |---|---|---|
  | Colours in use / greys among them | 101 colours + 115 background colours (the spec allowed 68); 116 colour variables, 62 greys | Matches the documented palette; **greys ≤ ~6–10** |
  | Font sizes | "too many" | **~5–8** |
  | Families / weights | Out of control | **1–2 families / 2–4 weights** |
  | Button styles | **47 variants** | A small named set (~3–5 intents × states) |
  | Radius values | Ad hoc per component | **~3–5** |
  | Shadow / elevation | One-offs everywhere | **~5–6 levels** |
  | Spacing values | Arbitrary px (7, 13) | **On the 4/8pt grid** |
  | Hard-coded hex / magic numbers where a token exists | Everywhere | **~0** |
  | z-index | Scattered magic numbers | A small named scale |
  | Do tokens exist, and are they layered? | None, or flat | primitive → semantic → component |
  | **Does the documented system equal what's compiled?** | Large divergence (the Gusto case) | Measure the delta; flag it if it's big |
  > How to read it: low counts + layered tokens + docs matching the build → **there is a system**.
  > High counts + hard-coding + docs diverging from the build → **there is no system, and the debt
  > is compounding.** Use the numbers above to prove it — the number *is* the persuasion. Tools
  > like CSS Stats give you core vital signs but miss things (cascade pollution, the docs-to-build
  > delta), so count both ways.

---

## 3 · The 12-dimension rubric (per dimension: what to check · pass · debt signal · severity)
> To tighten it to 10: fold "semantic colour" into "colour system" and treat "brand" as the shell.

| # | Dimension | What to check | Pass | Debt signal | Severity guide |
|---|---|---|---|---|---|
| 1 | **Visual hierarchy** | Does the main element win attention? Squint and greyscale tests; the ordering of size / weight / colour / position | One focus per screen; scan order = task priority | Competing focal points; size used as the only lever | Blurred CTA in a core flow = 3; weak hierarchy on a secondary page = 2 |
| 2 | **Typography / type scale** | A finite set of sizes; line height, measure (45–75ch), weight contrast, number of families | All text maps to a scale token | Arbitrary one-off sizes; size as the only lever; >2 families | Body text too cramped or too long to read = 3; a single off-scale heading = 1 |
| 3 | **Colour system** | A complete palette with tints and shades; greyscale first; accents used sparingly and on purpose | Every colour resolves to a token; the neutral ramp is consistent | Near-duplicate hard-coded hex; accent overuse | Palette chaos across the product = 3; one stray hex = 1 |
| 4 | **Semantic / state colour** | success / warning / error / info consistent in meaning and **mutually distinct**; never the sole signal | Semantic tokens by intent; colour + icon or text | Two meanings sharing a hue; success ≈ danger; colour alone | Meaning collision, or state by colour alone = 3–4 (accessibility and trust) |
| 5 | **Spacing & grid (4/8pt)** | Margins, padding and gaps are multiples of the base; consistent rhythm | Snapped to scale tokens; whitespace sufficient and even | Off-grid values (7, 13); cramped or uneven | Site-wide off-grid drift = 3; one cramped card = 1–2 |
| 6 | **Layout & alignment** | Shared edges and baselines; column grid; optical alignment of mixed elements | Aligned to the grid, no ragged edges | Label/input misalignment; broken columns | Layout break on a core screen = 3; small misalignment = 1 |
| 7 | **Component consistency** | The same component looks and behaves the same everywhere; screenshot the variants side by side (Interface Inventory) | One source of truth per pattern | Three buttons doing one job; snowflake components | A primary component forked across the product = 3 |
| 8 | **Design tokens** | Values reference global → alias → component, named by intent; no hard-coded literals | High token coverage, semantic naming | Hard-coded hex/px where a token exists; naming by appearance (`color.green`) | Systemic hard-coding = 3 (the root cause of most debt) |
| 9 | **Icons** | One icon family; consistent grid, stroke, radius and optical size; clear metaphors | A unified set, optically aligned | Mixed styles (line + filled + third-party); inconsistent stroke | Mixed styles in one toolbar = 2; one odd icon = 1 |
| 10 | **States** | Every interactive component defines hover / focus / active / disabled; every data view defines empty / loading (skeleton) / error | Full state coverage; focus always visible | Missing hover or active; no empty or loading state | **Missing focus = 4 (accessibility)**; missing empty state = 2–3 |
| 11 | **Accessibility (WCAG 2.2 AA)** | Text ≥ 4.5:1 (large text and UI components ≥ 3:1); **focus visible** (≥3:1, ≥2px); **touch targets ≥ 24×24px**; meaning never carried by colour alone | AA met in every state | Borderline contrast; small targets | Body contrast failing, or focus invisible = 4; marginally small targets = 2 |
| 12 | **Brand / design language** | Perceptual patterns (colour, type, shape, motion, tone) express one brand; consistent across screens and apps | Consistent and on-brand | Generic or off-brand screens; a seam between apps | Off-brand on a key screen = 2–3; small deviation = 1 |

> **+ lens · Content and microcopy (where visual meets UX)**: are error, empty and onboarding
> messages **clear, human, action-oriented and consistent in voice**? Label vs placeholder (never
> the placeholder as the only label). Deep UX-writing work belongs in
> [heuristic-benchmark.md](heuristic-benchmark.md); at the visual layer, look at copy *as a visual
> element* — legibility and consistency. Blunt or blaming error copy ("Payment failed. Please try
> again.") = severity 2–3; supply an empathetic, action-oriented alternative.

> **+ lens · Responsive / multi-breakpoint**: at mobile, tablet and desktop breakpoints — **does
> the layout hold, is the hierarchy preserved, are touch targets big enough, is anything truncated
> or overflowing?** Is the degradation of navigation, tables and multi-column KPIs *systematic*
> rather than hand-patched per screen? A missing breakpoint, or a desktop layout crammed onto a
> phone, = severity 3 in a core flow. Interaction degradation belongs in heuristic-benchmark; here,
> look at whether the *layout system* is consistent and complete across breakpoints.

---

## 4 · Deliverable structure (prescriptive, and readable by an executive)
1. **Executive summary** (3–5 sentences): overall visual health, 2–3 systemic root causes (usually
   token drift plus incomplete states), and the headline number ("41 findings; 6 at severity 4").
2. **Per-dimension health scorecard**: each of the 12 rated **✅ Pass / 🟡 Debt / 🔴 Fail** with one
   line of verdict. This is the part executives scan.
   - ✅ Pass: systematic and correct, nothing above severity 1 · 🟡 Debt: works but inconsistent or
     off-system, severity 2–3 · 🔴 Fail: broken or blocking, at least one severity 4 or widespread 3s.
3. **Debt count table**: findings counted in a dimension × severity matrix — it shows *where* the
   rot concentrates.
4. **Prioritisation**: an Impact × Effort matrix — Quick Wins (do now) / Big Bets (plan) / Fill-ins
   (when there's time) / Money Pits (drop). Ship roughly 20–30% quick wins first.
5. **Finding detail**: descending by severity, then grouped by dimension. **Severity 4 is never
   buried.**
6. **Review readout** (optional, for talking through in a review meeting): alongside the scorecard,
   present in five buckets — **what's working / what's broken / suggested improvements / quick wins
   / strategic improvements** (the design-critique convention: it softens delivery without blunting
   the critique).

---

## 5 · Handing off to the Gap Matrix
Visual findings go into the evidence log and feed [gap-matrix.md](gap-matrix.md): consistency,
semantic colour and contrast all work as client-vs-competitor comparison dimensions, or as the
client's own design priorities. 🔵 Human review: **which visual debt is a real problem for *this*
product's users and brand, and how it ranks, is a human call.** The AI sweeps, classifies, cites
and drafts the fix.

---

## Sources (grouped by authority)
**Practitioner canon** · Refactoring UI (Wathan/Schoger): [7 tips](https://medium.com/refactoring-ui/7-practical-tips-for-cheating-at-design-40c736799886) · [colour palettes](https://refactoringui.com/previews/building-your-color-palette) · Erik Kennedy (Learn UI Design): [7 Rules](https://www.learnui.design/blog/7-rules-for-creating-gorgeous-ui-part-1.html) · [Squint Test](https://www.learnui.design/blog/squint-test-ui-design-case-study.html)
**Research authority** · NN/g: [Layer-cake scanning](https://www.nngroup.com/articles/layer-cake-pattern-scanning/) · [F-shaped pattern](https://www.nngroup.com/articles/f-shaped-pattern-reading-web-content/) · [Gestalt proximity](https://www.nngroup.com/articles/gestalt-proximity/) · [Rating severity](https://www.nngroup.com/articles/how-to-rate-the-severity-of-usability-problems/) · [Buttons vs links](https://www.nngroup.com/videos/buttons-vs-links/) · [Modal vs non-modal](https://www.nngroup.com/articles/modal-nonmodal-dialog/) · [Placeholders are harmful](https://www.nngroup.com/articles/form-design-placeholders/) · [Tooltips](https://www.nngroup.com/articles/tooltip-guidelines/) · [Prioritisation methods](https://www.nngroup.com/articles/prioritization-methods/) · [Design critique](https://www.uxtigers.com/post/design-crit)
**Design-system standards** · Material 3: [colour roles](https://m3.material.io/styles/color/roles) · [all buttons](https://m3.material.io/components/all-buttons) · [states](https://m3.material.io/foundations/interaction/states) · IBM Carbon: [notification](https://carbondesignsystem.com/components/notification/usage/) · [status pattern](https://v10.carbondesignsystem.com/patterns/status-indicator-pattern/) · [button usage](https://carbondesignsystem.com/components/button/usage/) · Apple HIG: [buttons](https://developer.apple.com/design/human-interface-guidelines/buttons) · Polaris: [badge](https://polaris-react.shopify.com/components/feedback-indicators/badge) / [tag](https://polaris-react.shopify.com/components/selection-and-input/tag)
**Tokens / systems** · Nathan Curtis, EightShapes: [naming tokens](https://medium.com/eightshapes-llc/naming-tokens-in-design-systems-9e86c7444676) · [cards & composability](https://medium.com/eightshapes-llc/cards-and-composability-in-design-systems-8845ecbee50e) · W3C DTCG: [format](https://www.designtokens.org/tr/drafts/format/) · [first stable version](https://www.w3.org/community/design-tokens/2025/10/28/design-tokens-specification-reaches-first-stable-version/) · Brad Frost: [Interface Inventory](https://bradfrost.com/blog/post/interface-inventory/) · [Atomic Design ch.2](https://atomicdesign.bradfrost.com/chapter-2/) · Robin Rendle: [A CSS audit](https://css-tricks.com/a-quick-css-audit-and-general-notes-about-design-systems/) · Audit debt numbers: [Sparkbox](https://sparkbox.com/foundry/design_audit_for_design_system_planning)
**Design language** · Alla Kholmatova, *Design Systems* (functional vs perceptual patterns; design persona): [book](https://www.smashingmagazine.com/printed-books/design-systems/)
**Accessibility (W3C / WebAIM)** · [WCAG 2.2](https://www.w3.org/TR/WCAG22/) · [1.4.1 Use of colour](https://www.w3.org/WAI/WCAG22/Understanding/use-of-color.html) · [1.4.3 Contrast](https://www.w3.org/WAI/WCAG21/Understanding/contrast-minimum.html) · [1.4.11 Non-text contrast](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html) · [WebAIM checklist](https://webaim.org/standards/wcag/checklist)
**Diff semantics** · [git --color-moved](https://medium.com/pragmatic-programmers/git-config-diff-colormoved-8e2f24af6645)

> The clarification gate, guardrails, review modes, visual DNA and per-screen four questions in
> §0.0–0.3, plus the microcopy and responsive lenses, are distilled from practitioner write-ups
> (2025–26) and cross-checked — but every one of them lands back on a primary source already cited
> on this page (Nielsen's critical review and ten heuristics, Kholmatova's perceptual patterns, the
> design-critique convention, WCAG). ⚠️ Many of those write-ups are marketing for AI review tools.
> Their *productised taxonomies* are usable as raw material for method, **adopt them only after
> human review**, and don't treat them as academically established frameworks.
