# Discovery Sources · where competitor UX evidence comes from

Goal: collect the **evidence** for a competitor's UX instead of working from memory or guesswork.
Four angles: **what the vendor says / what real users complain about / how it's actually operated
in demos / how experts have already pulled it apart.**

## 1 · Official (how the product presents itself)
- Product pages, pricing page, docs / help centre, changelog and release notes.
- `mcporter call 'exa.web_search_exa(query: "[Competitor] product docs [feature]", numResults: 6)'`
- Or `curl -s "https://r.jina.ai/<docs-url>"` to read a docs page as markdown.

## 2 · Real user pain (the gold seam)
- **G2 / Capterra / TrustRadius** — especially 1–3 star reviews and the "what do you dislike" field.
  - `WebSearch("[Competitor] G2 reviews what do you dislike")`
- **Reddit**: `rdt search "[Competitor] ux OR confusing OR onboarding" --limit 15` → `rdt read POST_ID`
- **Hacker News / forums**: `WebSearch("[Competitor] site:news.ycombinator.com")`

## 3 · Real operating flow in demos (interaction density, navigation)
- Official and third-party demos, tutorials, "[Competitor] walkthrough 2026".
- Pull the subtitles (agent-reach / yt-dlp):
  ```
  yt-dlp --write-sub --write-auto-sub --sub-lang "en" --convert-subs vtt --skip-download -o "/tmp/%(id)s" "<youtube-url>"
  ```
- Grab the key screens (pause the video, or from the client) into `/tmp/` for the teardown.

## 4 · Existing teardowns (stand on other people's shoulders)
- `WebSearch("[Competitor] UX teardown OR design critique")`, Medium, design blogs, the
  competitor's own design-team posts.

## 🔵 The judgement this step needs from you
- Keep only evidence **relevant to the north-star question**. Volume is not coverage.
- File it by the competitor's **functional layers** (e.g. a data platform: ontology / workspace /
  pipeline). The teardown and the Gap Matrix both run on that spine — **get the layering wrong and
  everything downstream is skewed.**
- Add your own first-hand observations of **the client's product**. Use it yourself; screenshot it.

## Output
All raw material (subtitle text, reviews, screenshot notes) into one folder or one paste, then on
to [synthesis.md](synthesis.md).
