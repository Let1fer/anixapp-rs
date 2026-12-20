# Product Access & Live Walkthrough · how to actually inspect the product

**A web page you can review from a URL. A SaaS product starts behind a login, and that is where
the product is.** Static screenshots show layout but **not interaction** — what a button does when
pressed, empty / loading / error states, how flows connect, where they break.
**Interaction-level findings are exactly what a self-serve tool cannot produce, and exactly what
you charge for.**

## Three ways to get evidence = three tiers of the business

| Method | How | What it catches | What it misses | Tier |
|---|---|---|---|---|
| **(b) Client screenshots** (lightest) | Client captures the core pages plus a few states (empty / loading / error / full) and sends them; read with vision | Layout, information hierarchy, copy, visual consistency | Interaction, flow transitions, where it stalls | 🆓 **Free / lead-gen** (self-serve quick diagnosis) |
| **(a) Test account + a browser you drive** (most realistic) | Client provides a test account; you walk the core flows screen by screen: signup → dashboard → core task → settings | **Interaction feedback, empty / error states, flow breaks, dead ends, recovery paths** | The user's real intent (why they clicked that) | 💰 **The paid core** |
| **(c) Client screen recording** (richest) | Client records login → one core task, narrating what they're trying to do. You go through it frame by frame | Interaction **plus real intent** — where they hesitate, misclick, give up | Nothing, but it costs both of you time | 💎 **Top tier** (complex products, deep engagements) |

> **Funnel**: free self-serve screenshot diagnosis brings them in → the paid walkthrough and
> annotated report converts → the recorded session is for clients who want to go deep.

## Method (a): the standard SaaS walkthrough

The browser tool namespace in Claude Code is **`mcp__claude-in-chrome__*`** (all lowercase,
hyphens). The ones you'll use:
`navigate` · `computer` (screenshot / click / type — a screenshot is
`computer{action:"screenshot"}`; there is no standalone screenshot tool) ·
`read_page` (accessibility tree, returns `ref_N` — better than a screenshot for verifying text and
structure) · `find` · `form_input` · `get_page_text` · `javascript_tool` (measure sizes, read state) ·
`gif_creator` (**the only channel that writes to disk** — see capture-visuals) ·
`tabs_context_mcp` / `tabs_create_mcp` / `tabs_close_mcp` · `browser_batch` (several steps in one
round trip).

> If those tools are **deferred**, load everything you need in **one** ToolSearch call. Don't load
> them one at a time.

The client provides the test account. **Their credentials solve the login step, so you never have
to automate one.**

**Walk each core flow, checking these, and capture every state:**

1. **Signup / onboarding** — does a first-time user know what to do? Is there an empty-state
   guide? Which step loses people?
2. **Dashboard / home** — is the core information visible at a glance? Is system status
   (loading, syncing) reported at all?
3. **The core task** (the one thing the product is for) — how many steps? Where does it demand
   recall instead of recognition? Any dead ends or breaks?
4. **Settings / collaboration / invites** — are permissions clear? Can a mistake be undone?
5. **Errors and edges** — deliberately fill it in wrong, leave it blank, hit cancel.
   **Is the error message comprehensible? Can you recover?** This is the part self-serve tools
   never see, and the most valuable.

**For every screen, ask the four states**: empty / loading / error / full.
**80% of a SaaS product's real experience lives in the non-ideal states.**

**Output**: each problem = capture + Nielsen heuristic + severity 0–4 + a one-line fix, which
feeds straight into the scorecard in [heuristic-benchmark.md](heuristic-benchmark.md).

## ⛔ Boundaries when you're driving a client's real account

What you have been handed is **a session that can change the client's data and spend their money.**
You are there to observe, not to use.

- **Don't touch destructive controls.** Delete / Clear all / Remove workspace — walk up to it,
  capture it, measure it, write the finding, **don't press it.** Questions like "does it ask for
  confirmation?" get **asked**, not tested on their data. Say plainly in the report that it wasn't
  tested.
- **Don't spend their credits.** Generating, building, running an AI task — many products meter
  these or eat a trial allowance. When you need that capture, **ask the account holder first**
  ("this step will spend N credits — go ahead?"). Don't ask forgiveness.
- **Don't send messages, change settings, or accept terms on their behalf.**
- **Leave the state as you found it.** Either remove the test objects you created (if removing them
  isn't itself destructive) or list them in the report for the client to clear.

## Field notes: five things that will ruin a walkthrough

1. **The session expires mid-walk.** On a long pass the login lapses — and some products render
   **the sign-in form in place, inside the app shell**. You think it's a modal; in fact everything
   behind it is dead. **Screenshot the full window periodically to confirm you're still signed in.**
   If it lapsed, re-check every capture taken after that point.
2. **A trial ends while you're halfway through.** On day one, record the expiry date and any grace
   period from the banner into your status file, and order the walkthrough accordingly: **run the
   flows that need a login first**, leave public pages for later.
3. **An exported "transcript" or log is not a verbatim record.** A saved session can contain an
   **unlabelled machine summary**, system-injected messages, or user turns you never typed. Before
   coding anything, reconcile it line by line against what you recorded live. **Do not trust the
   file.** (This has overturned a mechanism conclusion that had already been written into a report.)
4. **Check the frame is clean before capturing** — popovers, hover states, a toast left over from
   the last step. `location.reload()` to reset when in doubt.
5. **Make navigation deterministic.** Prefer URLs, or `find` by text and click the returned ref.
   Coordinate clicks drift.

## Login blockers (OAuth / 2FA / captcha)
- Ask for a **plain username-and-password test account** that bypasses OAuth/SSO.
- Or **work side by side**: the client logs in, you drive the review.
- When 2FA blocks you: a one-time session from the client, or fall back to method (c).

## 🔵 Human checkpoint
- A browser agent can walk and look, but **whether a given stall is a real problem for this user's
  JTBD, and how severe, is your call.**
- Interaction-level findings need **annotated captures** in the deliverable or the client won't
  perceive the depth. That perception is the difference between a paid report and a free diagnosis.

## AI vs human: who does what
The realistic split when you can't get an enterprise test account. **AI collects and structures
from public material; the human does anything requiring real interaction, real judgement, or an
account.**

| Task | AI does | You do | Why split there |
|---|---|---|---|
| **Falsifying a load-bearing assumption** (e.g. "that AI can only query, it can't generate") ⭐ highest priority | Dig through docs, release notes, demos for "generate / suggest / auto-build" capability, plus first-hand user comments | Get on a demo or trial and try it: ask it to *build a model from nothing* and watch whether it refuses (query-only) or actually generates | Official docs are weak evidence. Only hands-on falsifies — and this kind of assumption often holds up an entire positioning |
| **Interaction-level walkthrough** (empty / loading / error, flow breaks) | Collect hands-on demos and community screenshots so you don't have to hunt | Watch the recording, or drive the account, and log interaction-level problems | Snippets and models can't see real interaction |
| **Hardening friction evidence** | One ≤15-word first-hand quote per recurring friction, tagged with source type | Judge true/false, set confidence, cut the unverified | AI extracts, human adjudicates (the 1:4 ratio) |
| **Single-source claims** (e.g. "visualisation is weak", from one review) | Find a second independent source | If there isn't one, mark it low and don't lean on it | A single source doesn't ship |

**Order: falsify the load-bearing assumption first.** Until it survives hands-on testing, it goes
**nowhere near** anything the client sees.
