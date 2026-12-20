# Flow-based Walkthrough (walk the flow first, then look at screens) — the main engine

> **The lesson, learned the hard way: a static screen-by-screen review misses the failures that
> live *inside* a flow and *between* branches.** The string of problems a client finds by clicking
> around for two minutes — the break between creating a project, creating a workflow and placing
> the first card; whether placing a card and then invoking the AI silently overwrites it; an
> "Updated" toast for something already visible on screen; a top bar full of duplicate entry
> points — **a screen-by-screen review cannot point at a single one of them**, because those
> failures only exist **between steps** and **between paths**.
> So: **walk the real user flow first (cognitive walkthrough), then do the per-screen visual and
> heuristic pass.**

## 0 · Order: shell → flow → detail (three passes, coarse to fine)
This is how users consume a product — the shell first, then the hierarchy, then the content — so
review it in the same order:

1. **Pass 1 · Application shell and navigation model.** What are the top-level divisions? Is the
   navigation model (project → workspace → artifact) legible? Is it consistent across areas (menu
   order, icons, layout, modals)? **Squint test**: defocus and check whether the intended hierarchy
   survives on contrast, size and grouping alone. **Shell problems recur on every screen**, so
   fixing them first pays the most.
2. **Pass 2 · The flows (cognitive walkthrough, §1–3).** This has to come **after** the shell
   judgement — a great many "the user wouldn't notice that action" step failures are actually shell
   failures.
3. **Pass 3 · Per-screen detail.** Heuristics and the visual layer (see
   [heuristic-benchmark.md](heuristic-benchmark.md) / [visual-audit.md](visual-audit.md)) across
   the screens the flows didn't reach. **The classic screen-by-screen review belongs here — last,
   not first.**

## 1 · Cognitive walkthrough (the core method)
An expert plays a new user, moves through a **task flow** one step at a time, and asks a fixed set
of questions at each step, looking for places where the user is trying to get something done and
the interface is in the way. Three to five people walking independently and averaging is the most
reliable form.

**Step 0 · Preparation (skip this and the rest is just opinion):**
1. **Define the target user / persona** — what they already know, what they've used. Learnability
   is always relative to a specific user.
2. **Define representative tasks**, written as the user's **goal**, not as a feature name ("get my
   first workflow built", not "use the editor").
3. **Write the correct action sequence** — the happy path as the designer intended it, step by
   step. This is the answer key; failures are measured against it.
4. Note what is on screen at the start of each step.

**Step 1 · Walk it, and at every step ask the four questions (NN/g's modern wording):**
> ① Will the user **try to achieve the right result**?
> ② Will the user **notice that the correct action is available**?
> ③ Will the user **associate that action with the result they want**?
> ④ After the action, will the user **see feedback that they are making progress**?

**Any "no" means that step failed.** The fast version (Spencer 2000, two questions): ① does the
user know what to do at this step? ② having done it, do they know they did the right thing and are
making progress? (Four questions for a deep review, two for a fast sweep. **Don't discuss design
during the walk** — log the problems first.)

**Step 2 · Record each step as a pass/fail "failure story":** which question failed, **why** (what
cue or knowledge is missing), and which step of which flow. **A finding is anchored to a position
in a flow** ("build first workflow, step 4: the user won't notice X because it's buried in the …
menu"), not to a screen.

**Step 3 · Repeat per flow, then cluster** the recurring root causes (unclear labels,
discoverability, missing feedback).

> **CW vs heuristic evaluation**: CW takes a new user's point of view and targets **learnability
> for a specific task flow**; HE takes an expert's point of view, casts wide, and works at screen
> level. Use CW for complex or unfamiliar flows and HE for breadth. **They are complementary** —
> walk the flow (CW), then sweep the screens (HE).

## 2 · Which flows to walk (red routes)
Pick by **red route** (Travis): the critical journeys used by the most people, most often. Plot
candidate tasks on a **frequency × number of users** matrix — top right goes first — then overlay
**criticality** (rare but business-critical still counts).
Terminology (NN/g): a *user journey* is the macro scenario across channels and over time; a *user
flow* is the micro interaction of completing one common task inside one product. **A walkthrough
walks user flows.**

**The flow set every teardown must walk:**
1. ⭐ **First cold start** (new account → create a project → create a workspace → produce the first
   artifact with any value). Empty states and onboarding both live here, and CW's new-user lens is
   at its strongest.
2. **The core value loop** — the red route the product exists for — walked all the way through,
   including saving, feedback and coming back.
3. ⭐ **Every branch variant of the core flow** — walk each entry point to the same goal (manual /
   AI-generated / import / template) separately, **plus the "crossed" states** (start down one path
   and switch to another midway — see §3).
4. **The return-and-resume flow** (log back in → find yesterday's work → carry on).

## 3 · Branch / interruption / conflict checklist (what a screen review misses)
**Branch points (several paths to one goal):**
- [ ] Enumerate **every entry point** to the goal and walk each one. **The same action must have
      the same name, the same position and the same result model on every path** (consistency,
      heuristic #4).
- [ ] After completing any path, **the artifact states must be equivalent** — a user should not get
      a *different kind* of artifact because they came in through a different door.
- [ ] A small amount of redundancy in *navigation* paths is legitimate (it prevents dead ends), but
      **two identical action triggers on one screen** add decision and memory cost, and users
      assume by default that they do the same thing — see §5.

**⭐ Mid-flow mode switches and destructive transitions (the overwrite states):**
- [ ] Find every point where triggering feature B (auto-generate / import / apply template / sync)
      destroys work in progress from feature A. Each one needs exactly one of three things:
      **a warning naming the specific consequence** / **a merge** / **an undo**.
- [ ] Confirm that dialogs are **reserved for irreversible, serious consequences**. **Undo beats
      confirmation** — routine confirmations get dismissed reflexively. When you do need one: say
      **what will be lost** ("Replace the 12 nodes you placed by hand?", not "Are you sure?"), use
      concrete verbs on the buttons ("Overwrite draft" / "Keep my work", not Yes/No), and give the
      destructive action no default.
- [ ] Error-prevention framing: "if the design makes it easy to make a mistake, that's the
      designer's fault" — constraints, safe defaults, forgiveness. **Trying something should never
      cost the user their work.**

**Interruption / resume / state coverage:**
- [ ] For every **step** (not every screen), check the state matrix: **loading / empty / error /
      partially complete / recovered after interruption.** An empty state must do three things:
      report the state, give a learning cue, and offer a direct path to the key task. **It cannot
      be a blank slate.**
- [ ] Waits over 10s: show what's done and what's left; run long jobs in the background with a
      prominent completion dialog carrying context (what was built, skipped, or failed).
- [ ] Resuming: a recents list on return, last state restored; navigating away, closing the
      browser, or a session timeout **must not silently discard work** (autosave, or block
      explicitly).
- [ ] Flexible paths: skipping a step, looping back, and re-entering midway should all be possible
      without penalty.

## 4 · Top bar / IA reduction rules
- **Visibility is bought with frequency**: the toolbar carries the commands the primary task uses
  most. Don't overstuff it — overflow goes into a "more" menu, grouped by subtask or function
  (Apple HIG). Material: at most ~3 high-frequency actions in the top bar, the rest into overflow.
- **Progressive disclosure is the mechanism**: common things up front, advanced or rare things one
  level down. Task analysis plus frequency data decides what's primary.
- ⭐ **Contextual vs global placement — an action lives where the situation needs it.** An action
  operating on level N of the object hierarchy belongs at level N. **"New project" belongs to the
  home / project level and has no business inside the workflow editor**; the editor's toolbar
  should only carry actions that operate on the artifact being edited. Put dangerous things
  spatially far from safe ones.
- **7±2 is a myth for menus and toolbars.** Miller's limit is about **recall**, not recognition;
  options that stay visible are fine past seven **as long as they are meaningfully grouped.** The
  real cost is decision time when many **unstructured** options share a screen (Hick). So review
  **grouping quality and frequency order**, not the item count.
- ⭐ **Duplicate entry points**: two triggers for the same function on one screen is a flag. Better
  to make **one** trigger prominent in the expected place than to duplicate it. (Legitimate
  redundancy is limited to a few cross-links in *navigation*.) Two visible buttons that look the
  same but behave differently is a defect.

## 5 · Toast / feedback noise rules
- **Match the channel to the information type and its urgency** (indicator / validation /
  notification are not interchangeable).
- ⭐ **Don't toast a self-evident direct manipulation.** Visibility of system status means the user
  can **see** the state; the result of a direct manipulation is already on screen (the card you
  dragged has moved, the text you edited in place has changed), so an "Updated" toast on top of it
  is pure noise. Before adding an indicator, ask how much this information matters to the user.
  **Rule: toast only when the result is not visible at the point of action** — a background job
  finishing, an effect elsewhere in the system, an undo for a destructive action.
- **Never toast something the user has to act on.** Toasts disappear; NN/g has documented users
  waiting five minutes because the error was a bottom-of-screen toast that vanished in five
  seconds. Errors and decisions that need an answer must be persistent or modal.

## 6 · Finding format (anchored to a position in a flow)
`flow name · step N · which question failed (①/②/③/④) · what happens and why (which cue is
missing) · severity 0–4 · fix (value → value) · which pattern it should use`.
Attach the **capture of that step** (see [capture-visuals.md](capture-visuals.md)); at
**severity ≥ 2, attach a NOW→PROPOSED wireframe too** (see [fix-as-design.md](fix-as-design.md)) —
the capture says *what is wrong now*, the wireframe says *what to change it to*.
In the deliverable, lead with a **flow-level pass/fail map** (every step of every flow in red /
amber / green), then the individual findings.

## Sources (by authority)
**Method canon** · Wharton, Rieman, Lewis & Polson 1994, *The Cognitive Walkthrough Method: A
Practitioner's Guide* (in Nielsen & Mack, *Usability Inspection Methods*) · Spencer 2000,
*Streamlined Cognitive Walkthrough*, CHI
**NN/g** · [Cognitive Walkthroughs](https://www.nngroup.com/articles/cognitive-walkthroughs/) · [Task Analysis](https://www.nngroup.com/articles/task-analysis/) · [User Journeys vs User Flows](https://www.nngroup.com/articles/user-journeys-vs-user-flows/) · [Confirmation Dialogs](https://www.nngroup.com/articles/confirmation-dialog/) · [Preventing Slips](https://www.nngroup.com/articles/slips/) · [Empty States](https://www.nngroup.com/articles/empty-state-interface-design/) · [Waits & Interruptions](https://www.nngroup.com/articles/designing-for-waits-and-interruptions/) · [8 Guidelines for Complex Apps](https://www.nngroup.com/articles/complex-application-design/) · [Consistency & Standards](https://www.nngroup.com/articles/consistency-and-standards/) · [Visibility of System Status](https://www.nngroup.com/articles/visibility-system-status/) · [Indicators/Validations/Notifications](https://www.nngroup.com/articles/indicators-validations-notifications/) · [Duplicate Links](https://www.nngroup.com/articles/duplicate-links/) · [Contextual Menus Guidelines](https://www.nngroup.com/articles/contextual-menus-guidelines/) · [Visual Hierarchy](https://www.nngroup.com/articles/visual-hierarchy-ux-definition/)
**Platform** · [Apple HIG Toolbars](https://developer.apple.com/design/human-interface-guidelines/toolbars) · [Material App Bars](https://m3.material.io/components/app-bars/guidelines)
**Practitioners** · [MeasuringU: HE vs CW](https://measuringu.com/he-cw/) · [Userfocus: Red Routes](https://www.userfocus.co.uk/articles/redroutes.html) · [UX Myths #23 (7±2)](https://uxmyths.com/post/931925744/myth-23-choices-should-always-be-limited-to-seven)
