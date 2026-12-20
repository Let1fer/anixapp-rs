# Capture pipeline · go and get the images, don't wait to be asked

> **Rule: if the deliverable needs images, fetch them automatically.** A finding without a capture
> is half as persuasive; "where exactly is the problem" has to be pointable.
> Every image does three things: ① its source is traceable (first-hand ✅ / vendor material 🟡 /
> redrawn, and say so) ② it is embedded so the file stands alone ③ it has been rendered and
> looked at before it ships.

## Source priority (best first)

### 1 · First-hand product captures
**The trap: a browser `screenshot` does not write a file** — not even with `save_to_disk:true`.
The image reaches the conversation and nowhere else, so it can't be embedded in a deliverable.
macOS `screencapture` won't reach it either: `-l <windowID>` across Spaces has been blocked since
Sonoma, and System Events / CGWindowList return zero windows for extension-driven ones.

**Try the simple thing first: gif_creator export with download**
```
1) gif_creator start_recording (tabId)
2) computer hover  (a side-effect-free action that produces one frame;
                    don't click — it changes page state)
3) gif_creator export { download:true, filename:"NN-name.gif",
     options:{ showClickIndicators:false, showDragPaths:false, showActionLabels:false,
               showProgressBar:false, showWatermark:false, quality:1 } }
   → expected to land in ~/Downloads/
```
⚠️ **This often doesn't land** — the extension runs in its own browser context and you don't
control where its downloads go. **Don't retry this in a loop.** `ls ~/Downloads`; if it isn't
there, switch immediately to the fallback, which is reliable.

**Fallback (reliably writes to disk) = export to a page element + a local HTTP sink**
1. `gif_creator export` **into an element on the page** (you get base64 in the DOM) instead of a download;
2. Run a tiny HTTP server bound to `127.0.0.1` with an endpoint that writes a POST body into the
   deliverable's `shots/` directory;
3. `javascript_tool` in the page `fetch(POST)`s that base64 to the sink.

Why this one works: **a request the browser itself makes always gets out.** No download directory,
no extension file permissions.

⛔ **Dead ends — all tested, don't spend time on them:**
- browser `screenshot` with `save_to_disk:true` → **writes nothing**;
- `screencapture -l <windowID>` → blocked across Spaces on Sonoma+;
- searching the whole volume with `find` → the file was never created.

**GIF → PNG**: use PIL if you have it; if not, macOS ships Quartz / CoreGraphics
(`CGImageSourceCreateWithURL` for frame 0 → `CGImageDestination` to write PNG; cropping the same
way), so **no third-party library is required.** One frame is plenty — 256 colours is lossless on
flat UI and text stays crisp.

- **Make navigation deterministic**: prefer a URL hash, or `find` by text and click the ref.
  Coordinate clicks drift. Take a normal screenshot first to confirm the frame is right, *then*
  run the capture pipeline.
- **Popover and panel states**: confirm the frame is clean first (`location.reload()` to reset).

### 2 · Detail crops (show exactly where)
Crop the problem area and **draw a box on it**. Composite several into one sheet and render it
once to check the box positions.
```python
d = ImageDraw.Draw(im)
for i in range(3):
    d.rectangle([x1-i, y1-i, x2+i, y2+i], outline=(217, 48, 37))
```
- **A detail crop can overturn your first read.** Real case: zoomed in, a bulk-delete button turned
  out to **have** the danger red stroke after all, killing a finding that said it didn't. **Capture
  before concluding.**
- Side-by-side comparisons (across an app seam): two crops joined left/right with a label strip on
  top. Use plain ASCII labels so fonts can't fail on you.

### 3 · Competitor / vendor material (when you have no test account)
- `curl` the **docs pages** and grep for `<img src=` — documentation screenshots are usually
  directly fetchable and the highest quality available.
- One step down: the page's `og:image` (often a brand or concept image, not product UI); press kits.
- **Always name the source** (e.g. "docs.vendor.com") and tag it 🟡. Slim large images down with
  `im.quantize(256)` or a thumbnail.

### 4 · Logos / favicons (product identity)
`https://www.google.com/s2/favicons?domain=<domain>&sz=64` — stable, no login. Use for the product
identity chip on a slide, or a pill on a decision card.

### 5 · Last resort: SVG diagrams / annotated redraws
If you can't get an image, hand-write the SVG (architecture stack, loop, axis chart, decision
tree). **A diagram is often more efficient than a screenshot for a concept.** When you redraw UI,
label it as a redraw, not a capture.

## Embedding
- **Base64 everything into one file** (`re.sub` the relative `src`s). Zero external links means the
  file can't break when you send it. Count the remaining relative references before sending: it
  should be 0.
- **Render and verify**: `qlmanage -t` for a thumbnail you actually look at. (QuickLook doesn't run
  JS, so reveal animations must be **progressive enhancement** — visible by default, hidden only
  once `html.js` is set.) Or pull one page out and render it alone.
- Every caption does three jobs: **what this is + which finding it evidences + source and evidence
  tier.**

## Layout notes
- On a per-screen review page, **the image takes 60–70% of the width.** A small capture is no capture.
- Add a **product identity chip** (favicon + name) to each product slide, so a reader comparing two
  products never loses track of which is which.
