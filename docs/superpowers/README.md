# Work files

This folder holds the work files of plans and specs, finished or ongoing: specs (`specs/`), plans
(`plans/`), audits (`audits/`), notes (`notes/`) and bug notes (`bugs/`, with `bugs/resolved/` for
those fixed). They record how a piece of work was designed and carried out. They are never a
statement of how alpheus works today: `docs/decisions.md`, `docs/features/` and the code are.

- A checkbox in a plan is not status. Many plans of shipped work still show unticked boxes; read the
  code, the changelog and `git log` to know what is done.
- Code never cites these files (a comment points at `docs/decisions.md` or a feature page instead).
- Files are not deleted when the work ends: the flow writes here, and history is cheap on disk.
