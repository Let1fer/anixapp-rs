# The deliverable · a single-file scrolling deck (brand-agnostic)

The deliverable is not a long document. It is **one HTML file**: full-screen pages, a floating
table of contents, captures that open on click, zero external links. You send it as an attachment
or a link, and it works on a phone.

> **Start here: clone [deck-template.html](deck-template.html)** — the blank starter that ships
> with this skill. The four hard rules, the capture component with its lightbox, and the
> fix-as-design strip CSS are already wired in; fill in what's marked `<!-- EDIT -->`.
> What follows is why it is built that way, and the three places you will get stuck.
>
> The sand / black / amber tokens in the template are **neutral** and belong to no company.
> Replace them with yours.
> ⚠️ Don't package an employer's brand assets (logo, typefaces, company name) into a skill you
> intend to share.

## Page model

```html
<div id="deck">            <!-- the scroll-snap container; the only thing that scrolls -->
  <section class="pg" id="cover">…</section>
  <section class="pg" id="…">…</section>
</div>
#deck{height:100dvh;overflow-y:auto;scroll-snap-type:y mandatory}
.pg {min-height:100dvh;scroll-snap-align:start;display:flex;flex-direction:column}
```

- `scroll-snap-type: y mandatory` is required. Without it the thing degrades into a long web page
  and the sense of turning pages is gone.
- Each page carries an `eyebrow` (chapter · page number · context), an `h2` that is **one
  judgement** (not a section name), the content, and a `foot`.
- **Progressive enhancement**: everything is visible by default and only hidden once `html.js` is
  set. Otherwise `qlmanage` previews and JS-less environments render a blank page.

## Four hard rules

### 1 · A floating TOC that overlays the content
A persistent pill (`#tocpill`), a contents card that opens on hover or click (`#toc`), and a
progress bar (`#prog`). `position: fixed`, high `z-index`, and **no reserved right-hand gutter** —
the content runs full width and the rail floats above it.

At rest the TOC collapses to the pill and only covers content when opened; otherwise it sits
permanently on top of the right-hand column of every two-column page. Make it pinnable.

Read the TOC data out of the page itself rather than maintaining a second copy: each page's
`eyebrow` gives the short label, its `h2` gives the title.

### 2 · Content runs the full width
`.pg` gets a single uniform side padding (one variable), not a narrow `max-width` column.
A small capture is no capture — on a per-screen review page the image takes **60–70%** of the width.

### 3 · Captures open on click (lightbox)
Mandatory. A capture in a deck is necessarily compressed, and the client has to be able to open it
and see the thing you boxed.

⚠️ **Two traps that will stop you:**
- **CSS `max-width` + `max-height` collapses the cloned node to 0×0.** Compute the enlarged width
  in JS from the source image's natural aspect ratio and write it as a pixel value:
  ```js
  const ar = (img.naturalWidth && img.naturalHeight) ? img.naturalWidth/img.naturalHeight : 2;
  const w  = Math.min(1500, innerWidth*0.94, (innerHeight-210)*ar);
  clone.style.width = Math.max(280, Math.round(w)) + 'px';
  ```
- **Clone the whole annotation wrapper, not just the `<img>`** — otherwise every callout box
  disappears from the enlarged view, because the boxes are percentage-positioned siblings.

### 4 · Every numbered finding carries a product capture
A finding without an image is half as persuasive. Where you don't have the capture, **leave a named
empty slot that says what's missing and who can take it.** Never substitute a drawing for a
screenshot, and never delete a finding because you couldn't photograph it.

## The callout coordinate system

```html
<div class="mkw">            <!-- establishes the percentage coordinate space -->
  <img src="…">
  <div class="mk" style="left:12%;top:31%;width:26%;height:9%"><i>1</i></div>
</div>
```
- Position every `.mk` in **percentages** so it scales with the image; size the badge in container
  units (`cqw`).
- **Convention: a solid finding number means this capture carries a box for it; a hollow number
  means it doesn't.** Never draw a box that isn't really there — that is fabricating evidence.

## Normalising page height
Captures come in wildly different aspect ratios, and dropping them in raw makes the deck lurch.
At build time read the PNG's IHDR and work out the width at which it renders about 300px tall, and
write that per image as `--capw`:

```python
def png_size(path):                      # no image library needed
    with open(path, "rb") as fh: head = fh.read(24)
    return int.from_bytes(head[16:20], "big"), int.from_bytes(head[20:24], "big")
```
Give empty slots a fixed `--capw` so they line up with real captures instead of collapsing.

## Deep links (`#page-id`)
⚠️ **Smooth scrolling makes the landing check impossible to satisfy.** Turn it off for the jump:
```js
const prev = deck.style.scrollBehavior;
deck.style.scrollBehavior = 'auto';
deck.scrollTop = want;
deck.style.scrollBehavior = prev;
return Math.abs(deck.scrollTop - want) < 4;
```
Pair it with `history.scrollRestoration='manual'`, plus rAF and 150/600ms retries — a large
base64 file loads slowly and scroll restoration will overwrite you.
Include `window.innerHeight > 0` in the landing test: when the preview pane is collapsed, vh is 0
and every measurement is fiction.

## Chapter order (tested)

```
cover → contents → review method (how you look at things) → business context
     → scope and corrections → TL;DR
     → the review itself, per screen or per flow (evidence page + what-to-change page, in pairs)
     → cross-surface themes → scorecard / debt count → strategic implications → next steps
```
- **The "scope and corrections" page has to contain real corrections**: the conclusions you
  overturned on yourself during the research, stated up front. Once a client sees you publicly
  revise your own work, every conclusion after it carries more weight.
- Every finding at severity ≥ 2 gets its what-to-change page per
  [fix-as-design.md](fix-as-design.md).

## Pre-send checklist

```
[ ] remaining relative references = 0 (all images base64-embedded)
[ ] qlmanage -t produces a thumbnail you've looked at and it isn't blank
    (= progressive enhancement is wired correctly)
[ ] per-page overflow test: pages whose content is taller than the viewport = 0
[ ] every numbered finding: has an image, or an explicitly named empty slot
[ ] TOC entries = section count
[ ] no horizontal scroll at phone width (~400px)
```
