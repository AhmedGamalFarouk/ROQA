# Module deep-dive brief (shared by all 14 module workers)

Read AGENTS.md first. Then read your module's section in `reports/ROQA-product-audit.md` (the "How to slice the product" table names the 14 modules).

Role: research and plan only. Do not edit `src/`, do not build, do not commit. Write exactly one file: `reports/modules/<NN>-<slug>.md` (your number and slug are in your prompt).

## Method (gstack suite, non-interactive)
The owner does not answer questions mid-run. Where a skill asks the user, take its recommended option and log the decision in your file.
1. `$gstack-plan-ceo-review` on the module: is the audit's ranking right, what is missing, what should be cut. Challenge assumptions; the owner asked for fresh eyes.
2. Check the audit's "Today" claims against the real code (graft cards `graft/src/<file>.md`, then grep the symbol and read spans; never read big files whole). Mark each claim VERIFIED, WRONG or UNVERIFIED with `file:line`.
3. Market research: 2 to 4 comparable products for this module's job (web search). Note how they solve it and where ROQA can be different. Cite links.
4. `$gstack-plan-eng-review` on your top proposals: which code it touches, performance cost against AGENTS.md priority 1 (single UI thread, no idle timers, frames only while animating), rough exe size impact, risks. Use the rust-best-practices skill (`.agents/skills/rust-best-practices`) for feasibility notes.
5. For proposals that add or reshape UI, run `$gstack-plan-design-review` against `cook/brand/BRAND.md` and say what a designer must decide.

## Rules for this phase
- The owner set aside prior rules for exploration, so you may propose things that reopen an AGENTS.md hard rule, but tag each one `Reopens: <rule>` and list it under Owner decisions. Never quietly assume a rule is gone.
- Smallest complete change first. Reuse what exists.

## File format (`reports/modules/<NN>-<slug>.md`, at most ~250 lines)
1. Verdict (3 lines): the one change that matters most and why.
2. Audit claims checked (table).
3. Market notes (short, linked).
4. Ranked proposals: for each, impact (H/M/L), effort (S/M/L), UI or non-UI, files touched, perf note, size guess, `Reopens:` if any.
5. First slice: the smallest shippable change, with checkable done criteria.
6. Design handoff: for each UI proposal, what the Opus designer must produce (`cook/design/<name>.md` spec plus mock stills).
7. Owner decisions: plain-language questions, each with your recommendation.
8. Decision log (auto-decided skill questions).

## Final message (AGENTS.md report format, nothing else)
RESULT / CHANGED (your file) / VERIFY: not run (no code) / EVIDENCE / OPEN / settle: Chief settles.
