# Heuristic Scorecard + Quantifiable Benchmark · scoring the product

Upgrades "it feels hard to use" into a standardised score plus numbers. The client's product and
the competitor get measured **with the same ruler**, or they can't be put side by side.

## 1 · The Nielsen heuristic scorecard

**Don't score the whole product — score 4–6 core task flows.** (Example, a process-modelling SaaS:
create a model / AI-assisted event storming / generate code / invite a collaborator.)

**Nielsen's ten heuristics:**
1. Visibility of system status
2. Match between system and the real world
3. User control and freedom
4. Consistency and standards
5. Error prevention
6. Recognition rather than recall
7. Flexibility and efficiency of use
8. Aesthetic and minimalist design
9. Help users recognise, diagnose and recover from errors
10. Help and documentation

**Severity 0–4** (Nielsen): 0 not a problem · 1 cosmetic · 2 minor · 3 major · 4 catastrophe.

**Process:**
1. Walk each task flow, **capturing every screen** (into `/tmp/`, reused by the report and Figma).
2. Rate severity per heuristic, with **a specific observation and a capture number**.
3. Walk the same flow in the competitor → comparative scorecard.
4. 🔵 **Two evaluators score independently, then reconcile** (this is what cuts single-reviewer
   bias). Working alone: **use the AI as your second evaluator for the first sweep, then reconcile
   and set severity yourself.**

**Scorecard template:**
```
| Heuristic                    | Flow A | Flow B | … | Competitor, same flow | Note + capture # |
|------------------------------|--------|--------|---|-----------------------|------------------|
| 1 Visibility of system status |   1    |   3    |   |          0            | AI generation gives no progress #4 |
| … (10 rows)                   |        |        |   |                       |                  |
| Severity total (lower is better) | 8   |  14    |   |          5            |                  |
```

**AI prompt (multimodal first sweep):**
> You are a usability expert doing a heuristic evaluation. Here are screenshots of the
> [task flow] in [product]. For EACH of Nielsen's 10 heuristics, list any violations you
> see, with the screen # and a one-line observation. Do NOT assign final severity — flag
> candidates only; I'll rate severity. Be specific; if a heuristic isn't violated, say "OK".

🔵 **The judgement you keep**: the severity rating, and whether this is genuinely a problem *for
this user's JTBD*. Models are weak at fine-grained and abstract judgement. Don't outsource it.

## 2 · Quantifiable benchmarks

**(a) You have real users (a later-stage client):** same set of tasks, client vs competitor →
- Task success rate · time on task · error rate
- **SUS** (10 items → 0–100, **68 is the pass mark**) · **SEQ** (one 1–7 item after each task)

**(b) No users / early-stage startup → expert-measurable proxy metrics** (one person walking the
flow can produce all of these):
- **Interaction cost**: **clicks / steps / screens** to complete the core task (walk both products
  and count; no users required)
- **Steps-to-first-value**: from opening the product to the first genuinely useful result
- **New-concept load**: how many new concepts must be understood to finish the core flow; how many
  fields per screen
- **Severity total** from the scorecard above — already a quantitative comparison
- **A cheap real signal**: an unmoderated guerrilla test at n=5 (Maze, Lyssna) for SUS and SEQ.
  n=5 gives direction, not precision.

**Benchmark template (same core task, side by side):**
```
| Metric                        | Client | Competitor | Gap  |
|-------------------------------|--------|------------|------|
| Clicks to complete core task  |   14   |     6      | 🔴 +8 |
| Steps-to-first-value          |    9   |     4      | 🔴   |
| Heuristic severity total      |   38   |    22      | 🔴   |
| SUS (n=5 guerrilla)           |   61   |    74      | 🔴 <68 |
```

> When you present it, **nail the judgement to a number**: "your core task takes 14 steps, theirs
> takes 6; your SUS is 61 against a 68 pass mark." That sentence is what lifts you from the
> execution layer to the advisory one.

## 3 · Quantitative behavioural data (when the client already has it — first-class evidence)

Section 2 measures what **you** counted walking the flow (proxy metrics). This section is what
**real user behaviour** measured — and clients usually already have it, so use it. They are
complementary: proxy metrics say "this flow is heavy", behavioural data says "users actually get
stuck right here."

**Rule: when you have the data, every finding must be anchored to a specific data point. Anything
that can't be anchored is demoted to a "hypothesis to test" and does not enter the findings.**
This is the hardest single gate against inventing problems that don't exist — more effective than
any amount of prompt wording.

### 3.1 Ask for it at intake (add to the [intake.md](intake.md) checklist)
| Data | Usual source | What it answers |
|---|---|---|
| Page/event reports, funnels, path analysis | GA4 / Mixpanel / Amplitude | Which step loses people; real paths vs designed paths |
| **Click heatmaps** | Clarity / Hotjar | What users clicked, and **what they clicked that isn't clickable** |
| **Attention maps / area dwell** | Clarity | Which regions were actually looked at |
| **Scroll maps** | Clarity / Hotjar | Whether key content sits where most people can see it |
| **Rage clicks / dead clicks** | Clarity (auto-flagged) | Frustration and broken interactions — **the best signal-to-noise of the lot** |
| Session recordings | Clarity / Hotjar / FullStory | Qualitative corroboration; the "why" |
| Site search terms | Search logs | What users can't find — direct evidence of IA defects |
| Support tickets / NPS verbatims | Zendesk / Intercom | Real language, plus the high-frequency pains |

Clarity is free and unsampled. If the client hasn't installed it, **suggest they do and review two
weeks later** — that on its own can become a small paid engagement up front.

### 3.2 Data → heuristic mapping (how a heatmap becomes a finding)
| Signal | Usual heuristic | How to read it |
|---|---|---|
| Dead click (on a non-interactive element) | #4 consistency / #6 recognition | The user thought it was clickable = **the affordance is lying** |
| Rage click (rapid repeats) | #1 visibility of status / #9 error recovery | No feedback, so the user assumes nothing happened |
| Scroll map puts the key CTA below the 30% reach line | #7 flexibility and efficiency | Not "the CTA is ugly" — **it's in the wrong place** |
| Attention concentrated on decoration, low dwell on body copy | #8 aesthetic and minimalist | The visual hierarchy is pulling attention off target |
| Big funnel drop at a step + high rage clicks at that step | Review that step in detail | The drop is the **symptom**, the heatmap gives the **cause** |
| A frequent search term that *does* have a nav item | #6 recognition rather than recall | It exists and users can't find it = IA / naming problem |
| Path reports showing heavy back-tracking | #3 user control and freedom | People go the wrong way and have to come back |

### 3.3 Three ways data can overturn expert intuition 🔵
1. **You called it severe; the data shows almost nobody reaches it** (very low scroll or funnel
   reach) → **lower** the severity, or re-label it "low reach, don't invest yet."
2. **You called it fine, and there's a dense cluster of rage/dead clicks** → **raise** it, and go
   back and re-walk that step.
3. **You said "users wouldn't do that", and the path report shows a great many users doing exactly
   that** → your mental model is wrong, not the users'.

> These three are the one thing this data does that nothing else can: **it can correct you.
> Proxy metrics only ever agree with you.**

### 3.4 Heatmap traps ⚠️
- **Aggregation hides segments** — new vs returning, mobile vs desktop; averaged into one map they
  frequently cancel out. **Segment first, then look.**
- **Scroll depth ≠ seen.** Scrolling past is not reading. Read it alongside the attention map.
- **Click density ≠ good.** Heavy clicking can mean "it took several tries." **Always read it next
  to dead/rage clicks, or you will read frustration as engagement.**
- **Sample size and window** — fewer than a few hundred sessions, or a window covering only one
  promotion or release, supports no conclusion. **State the date range and N.**
- **Dynamic content misaligns.** When element positions change with content, heatmap coordinates
  distort.
- **Correlation ≠ causation.** The data gives you *where*; the walkthrough gives you *why*.
  **Never skip the walkthrough and write recommendations straight off a chart.**

### 3.5 A finding card with a data anchor (two extra lines on the standard card)
```
[Finding #12] Nobody uses the filters on the results page
· Heuristic: #6 recognition rather than recall    · Severity: 3 (major)
· Observation: filters collapsed behind an icon top-right, no count shown  [capture #12]
· 📊 Data anchor: Clarity attention map <1% dwell on that region; GA results→detail
                  conversion 12%; site search "price low to high" 340 times
                  (1–30 June, N = 4,120 sessions)
· 🔎 Disconfirmation check: is this only mobile? → segmented, desktop is also <1%; ruled out
· Prescription: filters expanded by default, showing the count of available options
```
**Both `📊 Data anchor` and `🔎 Disconfirmation check` are required**: the first proves the problem
exists, the second proves you tried to knock it down.

### 3.6 How to use it in the deliverable
- Put the data anchor in the body, **and the raw reports in an appendix** — the client is buying
  judgement, not screenshots of dashboards.
- Prioritise by `severity × reach` (how many users actually hit it) rather than severity alone.
  Reach comes straight out of the funnel and scroll data.
- 🔵 **You still set severity.** The data is evidence, not the judge. It can correct your judgement;
  it cannot replace it.

## 4 · Back into the main pipeline
- Severity totals plus interaction-cost numbers feed the **Impact** column in
  [gap-matrix.md](gap-matrix.md), so priority has a quantitative basis.
- **When behavioural data exists, make the Impact column `severity × reach`.** It is far more
  persuasive than severity alone when the client is deciding what to fund.
- The review captures become the "before" material for a Figma concept.
