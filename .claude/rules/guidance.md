---
paths:
  - "CLAUDE.md"
  - ".claude/**"
---

# Guidance and permission rules

## Permission rules

`.claude/settings.json` backs up the rules in `CLAUDE.md`. Its rules match text, so a wrapped command can get past them: the written rule is the real one. Change both together.

- Deny beats ask, and ask beats allow, whatever the order or detail. So a routine command never goes under ask, and an exception to a deny can't be written as an allow.
- Write each rule for `Bash(…)` and `PowerShell(…)`: the project is worked on from macOS and Windows. PowerShell rules ignore case, so `-d` and `-D` are one rule there.
- `git -* push*` covers every prefixed form (`git -C`, `git -c`, `git --no-pager`) with one rule. `git * push*` would also match the word "push" in a commit message.
- An allow rule has no `*` before the subcommand: that would approve any option placed there.
- `git config` is denied as soon as anything follows the setting's name, because that is how a value is written. Read one setting with `git config --get <name>` and nothing after it.
- `git commit` without `-- <paths>` isn't allowed automatically, on purpose.
- Test a rule only by comparing sample commands with the patterns as text. Never run a destructive command to test one.

## Workflow standard

Version 3 (2026-12-24), applied 2026-12-28. This section records what is deliberately different here; anything else that differs is drift.

**Left out, because the project has nothing they apply to**

- Database migrations, schema changes, seeding and the throwaway dev stack.
- Checking which services the local settings reach: there is no `.env`, and no command here contacts a service except git and cargo.
- Docker volumes, save files, secrets, and test accounts.
- Listing the rules that no check catches: meant for larger apps.

**Different here**

- Subsystem files are the modules' `//!` headers, and the index is the "Where things are" table in `CLAUDE.md`. At about 4,700 lines of code, a separate docs folder would only repeat them.
- `docs/plans/` doesn't exist until there is a plan to put in it.
- The check for doc links, paths and plan statuses is a Rust test, `tests/docs.rs`, so `cargo test` and CI run it without another tool.
- Screenshots are drawn by an ignored test, `src/gui/screenshots.rs`, not captured from the screen: macOS asks for permissions that the user doesn't want to grant.

**Added here**

- No session triggers clicking, and no test sends input: the app acts on the real mouse and keyboard.
- Starting the app asks first, for the same reason.
- Never turn commit signing off.
- No branch switching in the shared checkout: it moves every other session.
- Ignored `*.rs.bk` files are protected: git can't restore them.
- Publishing a crate or a release is denied.
