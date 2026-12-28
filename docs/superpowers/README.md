# Work files

This folder holds the work files of what is under way: specs (`specs/`), plans (`plans/`), audits
(`audits/`), notes (`notes/`) and bug notes (`bugs/`). They record how a piece of work is designed
and carried out. They are never a statement of how alpheus works today: `docs/decisions.md`,
`docs/features/` and the code are.

- A checkbox in a plan is not status: read the code, the changelog and `git log` to know what is done.
- Code never cites these files (a comment points at `docs/decisions.md` or a feature page instead),
  and no current document treats one as binding: a rule that outlives its work goes into
  `CONTRIBUTING.md`, `docs/ARCHITECTURE.md` or `docs/decisions.md`.
- When the work is merged or set aside, its spec, notes and audits move to
  [`docs/history/superpowers/`](../history/superpowers/), under the same subfolder, and the
  citations follow them. Its plan is deleted when the spec, `docs/decisions.md` and git hold all it
  decided; a plan that records decisions or the owner's notes found nowhere else moves with its spec.
- Archived files keep the paths and wording of their day: they describe the code as it was then.

What stays here between pieces of work: the leads (`notes/2026-12-06-feature-leads.md`), the trial
statuses (`notes/2026-12-06-trial-statuses.md`), and the owner's to-dos outside this repository
(the `*-wiring.md` notes and `notes/2026-12-23-voice-removed.md`).
