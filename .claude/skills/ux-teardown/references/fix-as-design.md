# Fix-as-Design · every finding gets a NOW → PROPOSED wireframe

> **Rule: a finding at severity ≥ 2 must carry a lo-fi wireframe that draws the change.
> A written fix alone means the finding isn't finished.**

## Why this one is non-negotiable

A written fix ("pin the tab row") leaves the client **imagining something**, and an imagined thing
**cannot be rejected and cannot be scheduled.** A wireframe turns the fix into **an object someone
can point at and say "no, because…"**. That is the moment you cross from *reviewing* to
*designing* — and it is also the step that moves the fee up a bracket.

Three side effects, all of them wanted:
1. **It exposes your own errors.** Drawing the NOW side means measuring against the real capture,
   and measuring routinely knocks down a first read (see the detail-crop note in
   [capture-visuals.md](capture-visuals.md)).
2. **It forces the trade-off.** Prose can hedge with "optimise the layout"; a wireframe has to
   decide what gives way to what.
3. **It leaves the client a veto.** The proposal is one drawn option, not a verdict — which is the
   division of labour this whole pipeline runs on.

## Format: two pages per finding

| | Content |
|---|---|
| **1/2 · Evidence** | The real capture + callout boxes + what happens + severity + which step of which flow, and which of the four questions failed |
| **2/2 · What to change** | An `h2` that is **one design principle**, then a NOW→PROPOSED strip with a caption |

Write the `h2` as a principle, so that when the deck turns the page the client catches the
judgement first and then reads the drawing as evidence for it:
- ✅ "Let space follow the **task**, not the layout."
- ✅ "One token source, **one login**."
- ❌ "Recommended fix 3 for Flow D"

Severity 0–1, or a fix that is pure copy editing: **don't draw it.** Collect those on a single
quick-wins page.
Evidence that only reaches "Reported — the client told you, you never reproduced it": **either
don't draw it, or tag the caption 🟡 unverified.** Never draw an unconfirmed thing as though it
were finished.

## Anatomy of the strip

An inline SVG with `viewBox="0 0 1120 ~180"`, split in half:

```
NOW (red label)                          PROPOSED (green label)
┌──────────────────┐          ┌──────────────────────┐
│ the current       │   ──▶    │ same skeleton, only   │
│ skeleton + the    │          │ the proven change,    │
│ measured numbers  │          │ highlighted in amber  │
└──────────────────┘          └──────────────────────┘
Caption: <b>one sentence of mechanism.</b> Then why it answers the evidence page.
```

**Only three colours carry meaning. No others:**
- `#C0392B` red = the bad number as measured today (**NOW side only**)
- `#FFA600` amber = the change (a stroke or an underline on the **PROPOSED side only**)
- `#3E8E5A` green = the result claim, bottom-right of the PROPOSED side
- Everything unchanged is drawn in greys: `#EFEAE0 / #E2DDD3 / #8A857C`

**Grey bars instead of real content**: `<rect height="6~8" rx="2" fill="#EFEAE0"/>` for text lines.
The point of lo-fi is to force people to look at structure; put real copy in and the review will be
about the copy.
**The only text allowed**: measured numbers, genuine labels (tab names, button names), and the
single result claim.

## Three common skeletons

| Type | NOW shows | PROPOSED shows | Example |
|---|---|---|---|
| **A · Space reallocation** | Blocks drawn to real proportion, red text reading "~2 visible rows / 7 tabs share this" | Same blocks, new proportions, amber stroke on whatever got pinned | A canvas eating 55% of the height → let the page scroll, pin the tab row |
| **B · Reroute a flow** | Two boxes with a break or red cross between them, labelled "second login" | One connected path, green "session carried across" | A seam between two apps |
| **C · Silent → vetoable** | What the system quietly did, red "0 flagged" | A decision card with two options | An AI silently changing the data model |

## Honesty guardrails — break any of these and the drawing is lying

1. **Draw only the change the evidence supports.** Redesigning the whole screen while you're in
   there smuggles unverified preference into something the client sees.
2. **The NOW side must match the real measurements** — px, %, step counts, visible rows. Copy the
   numbers from the evidence page. Never exaggerate the current state to make the comparison land.
3. **End every caption with the same tag**: `Lo-fi decision sketch, not a spec.` It stops the
   client taking it to engineering as a specification.
4. **When a proposal is overturned, leave the trace. Don't quietly swap the image.** Say so in the
   caption: `Revised 2026-08-07: supersedes "collapse the canvas to a strip."` That is a trust
   asset, not an embarrassment.
5. **Don't propose a fix that contradicts your own evidence.** If the evidence is "users can't find
   the entry point" and the fix is "add a second entry point", go back and read the duplicate-entry
   rule in [flow-walkthrough.md](flow-walkthrough.md).
6. **No walkthrough, no wireframe.** Second-hand reviews and marketing screenshots cannot support
   "change it to this."

## Layout note

A strip is a fixed aspect ratio and will not fill a page. **Sit it directly under the headline and
let the slack fall below it** — don't centre it with `margin: auto`, or the reader's first
impression of the page is a slab of nothing between the title and the drawing. On a page with a
single strip, add a row of 2–3 sequenced steps underneath (reuse the deck's existing three-column
component) and the gap is spent usefully.

## CSS you can copy

```css
.fixviz{margin-top:clamp(8px,1.2vh,14px);background:#fff;border:1px solid var(--line);
        border-radius:8px;padding:clamp(8px,1vw,13px) clamp(10px,1.2vw,16px)}
.fixviz svg{display:block;width:100%;height:auto}
.fixviz .fvcap{font-size:clamp(10px,.84vw,12px);color:var(--grey);line-height:1.45;margin-top:7px}
.fixviz .fvcap b{color:var(--black)}
```

SVG skeleton (type A — change the coordinates and you have a new drawing):

```html
<div class="fixviz"><svg viewBox="0 0 1120 182" xmlns="http://www.w3.org/2000/svg" role="img">
  <text x="0"   y="11" font-size="9.5" font-weight="700" letter-spacing="1.4" fill="#C0392B">NOW</text>
  <text x="600" y="11" font-size="9.5" font-weight="700" letter-spacing="1.4" fill="#3E8E5A">PROPOSED</text>
  <rect x="0"   y="22" width="540" height="150" rx="4" fill="#FDFCFA" stroke="#E2DDD3"/>
  <!-- … the NOW skeleton + the measured numbers in red … -->
  <path d="M566 96 l14 0 m-4 -4 l4 4 l-4 4" stroke="#8A857C" stroke-width="1.4" fill="none"/>
  <rect x="580" y="22" width="540" height="150" rx="4" fill="#FDFCFA" stroke="#E2DDD3"/>
  <!-- … the same skeleton, the change stroked in #FFA600 … -->
  <text x="1100" y="167" font-size="9" font-weight="700" fill="#3E8E5A" text-anchor="end">result claim</text>
</svg>
<div class="fvcap"><b>One sentence of mechanism.</b> Why it answers the evidence page.
<i>Lo-fi decision sketch, not a spec.</i></div></div>
```

Inline SVG means no external assets, it renders in `qlmanage`, it stays sharp when enlarged, and
editing the drawing is editing coordinates. **Don't go to Figma for this** — at lo-fi the round
trip costs more than it returns. Figma is for hi-fi, after the client has nodded, and that is a
separate line on the invoice.

## 🔵 Human checkpoint
- **You decide the proposal, not the AI.** The AI can draw the skeleton, align the coordinates and
  reproduce the current state; **"should it change this way" is what the client is paying for.**
- Check every PROPOSED once more: does this change create a new problem somewhere else? (Against
  the prescriptive rules in [visual-audit.md](visual-audit.md) and the IA rules in
  [flow-walkthrough.md](flow-walkthrough.md).)
- **One finding, one proposal.** Don't hand the client three options to choose from — choosing is
  your job.
