---
paths:
  - "**/*.md"
  - ".claude/**"
  - "Cargo.toml"
  - "rust-toolchain.toml"
  - ".cargo/**"
  - ".github/**"
  - "build.rs"
  - "src/**"
  - "tests/**"
  - "assets/**"
  - "packaging/**"
  - "screenshots/**"
---

# Docs

1. Docs describe the project as it is now. A change that makes a doc false fixes that doc in the same commit.
2. Each rule or fact has one home; everywhere else points to it by file and heading. A rule states the constraint, plus one clause of why when that changes how it's applied.
3. Each kind of reader has a place:

   | Where | For |
   |---|---|
   | `CLAUDE.md` | what every session needs; its "Where things are" table is the index of the code |
   | `.claude/rules/` | rules for one area |
   | a module's `//!` header | how that part works, and its design decisions. `src/humanlike.rs` is the model |
   | `README.md` | users; promises only what has shipped. Unbuilt features stay unticked in "Features & Roadmap" |
   | `CONTRIBUTING.md` | outside contributors |

4. A consequential decision goes under a "Design decisions" heading in the `//!` header of the module it affects, or in this folder's file for a workflow decision: what was chosen, why, and what was rejected. No separate decisions folder or numbered records: they drift from the docs they explain, and parallel branches claim the same number.

## Plans

Work that isn't built, and is too big for one session, lives in `docs/plans/<topic>.md` and is never described as built. Create the folder with the first plan. The line under the title is one of these, which `cargo test` reads from here:

- `**Status: proposed (YYYY-MM-DD).**`
- `**Status: approved.**`
- `**Status: in progress (phase N).**`

When it's built, move what was built and why into the module's header, repoint the links, then delete the plan.

## You changed X, re-check Y

| You changed | Re-check |
|---|---|
| `rust-version` in `Cargo.toml` | `channel` in `rust-toolchain.toml` · `toolchain:` in `.github/workflows/rust_check.yml`, `build.yml` and `build_artifacts.yml` · the version badge in `README.md` |
| a dependency that needs a system library | the `apt-get` lists in the same three workflows · `README.md` → "OS specific requirements" |
| an artifact's name or packing in `build_artifacts.yml` or `packaging/` | the `macos-universal` job · the `files:` pattern in `release.yml` · the download commands in `README.md` → "Installation" |
| a CI check in `rust_check.yml` | `CLAUDE.md` → "Checks" · `CONTRIBUTING.md` → "Code Contribution Guidelines" |
| anything visible in the window | `.claude/rules/visual-changes.md` → "Capture steps" · whether the `README.md` screenshots still match (tell the user; don't replace them unasked) |
| an icon in a label, or anything in `assets/icon-fonts/` | `ICON_FONTS` in `src/defines.rs` · the table in `assets/icon-fonts/README.md` · the credits in `README.md` → "Acknowledgements" |
| a feature, finished or removed | the checklist in `README.md` → "Features & Roadmap" |
| a hotkey in `src/defines.rs`, or what START, HOLD or a hotkey does | `CLAUDE.md` → "It controls the real mouse and keyboard" · `.claude/rules/visual-changes.md` → "Capture steps" |
| a function that sends input | the list in `CLAUDE.md` → "It controls the real mouse and keyboard" |
| an OS permission the app needs | `README.md` → "Installation" · `.claude/rules/visual-changes.md` → "Capture steps" |
| a source file added, moved or removed | `CLAUDE.md` → "Where things are" · the `paths:` lists in `.claude/rules/` |
| the movement or hold-time maths, or a constant it uses | the `//!` header of `src/humanlike.rs` · the source credited in `README.md` → "Acknowledgements" |
| a command rule in `CLAUDE.md`, or `.claude/settings.json` | the other one · `.claude/rules/guidance.md` → "Permission rules" |
| a heading in any doc | every pointer to it: search for `→ "Old heading"` and for its `#anchor` |

`cargo test` checks links, pointers, plan statuses, and the paths in `CLAUDE.md` and this folder (`tests/docs.rs`). No check covers this table, so go through the matching rows by hand.
