# Jobs-to-be-Done · extraction prompt

Pull out what users are actually **trying to get done** — not a feature list. This is the jump
from "what the competitor has" to "what the user wants", and the matrix is worthless without it.

## Prompt (paste into Claude with the synthesis notes)
```
From the synthesized UX notes below, extract the core Jobs-to-be-Done for users of
this category (people who'd use either [Competitor] or [Client product]).

For each job use the format:
  "When I [situation], I want to [motivation], so I can [expected outcome]."

For each JTBD also give:
- Which user (role) has this job most
- How well [Competitor] serves it today (1–5) + why
- Where the friction / unmet need is
- Emotional stakes (what they fear / what relief looks like)

Then rank the JTBDs by: (frequency × pain). Output the top 6.
Notes: [PASTE synthesis]
```

## 🔵 Human checkpoint
- A JTBD is a **task and a motivation, never a feature**. If the AI writes "users want a
  dashboard" — send it back. That is a solution. The job is "see where things stand fast enough
  to decide."
- Map each job back onto **the client's own users**: same job — in what situation do *their*
  users hit it?
- Pick the **2–3 JTBDs closest to the north-star question**. Those become the yardstick the Gap
  Matrix is judged against.

## Output
A ranked JTBD list (with today's service level and the unmet part), which is what makes
"should we borrow this?" answerable in [gap-matrix.md](gap-matrix.md).
