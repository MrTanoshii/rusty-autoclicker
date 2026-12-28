//! Checks that the Markdown docs still match the repo:
//!
//! - Relative links and `#anchors` resolve.
//! - Pointers written `` `file.md` → "Heading" `` name a file and a heading that exist.
//! - Repo paths in backticks exist, in `CLAUDE.md` and `.claude/rules/`.
//! - Every plan in `docs/plans/` has a status line that `.claude/rules/docs.md` lists.
//!
//! The checks read a [`Repo`] held in memory, so the tests can prove that each one catches a problem
//! by giving it small broken docs as text. Paths are compared with the names on disk, not looked
//! up: GitHub tells `README.md` from `readme.md`, while macOS and Windows don't.
//!
//! Not covered: links to other sites, and headings underlined with `===` or `---`.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    ops::Range,
    path::Path,
};

/// Folders never looked into: git's own, build output, and other sessions' checkouts
const SKIPPED: [&str; 3] = [".git", "target", ".claude/worktrees"];

/// Names in backticks that look like repo paths but may be missing
const MAY_BE_MISSING: [&str; 2] = [
    "docs/plans", // created with the first plan
    "origin/main",
];

/// A name in backticks that ends like this is a file, even without a folder in front
const FILE_ENDINGS: [&str; 8] = [
    ".ico", ".json", ".lock", ".md", ".png", ".rs", ".toml", ".yml",
];

/// Where the status lines a plan may have are written down: the file, and the heading
const STATUS_RULE: (&str, &str) = (".claude/rules/docs.md", "Plans");

#[test]
fn docs_match_the_repo() {
    let repo = Repo::read(Path::new(env!("CARGO_MANIFEST_DIR")));
    let mut problems = repo.problems();
    if repo.statuses().is_empty() {
        let (file, heading) = STATUS_RULE;
        problems.push(format!("{file}: no plan statuses under \"{heading}\""));
    }
    assert!(
        problems.is_empty(),
        "{} problem(s) in the docs:\n{}",
        problems.len(),
        problems.join("\n")
    );
}

/// The paths in a repo, and the text of its Markdown files. Paths start at the root and use `/` on
/// every system.
#[derive(Default)]
struct Repo {
    paths: BTreeSet<String>,
    docs: BTreeMap<String, String>,
}

impl Repo {
    fn read(root: &Path) -> Self {
        let mut repo = Self::default();
        repo.read_folder(root, root);
        repo
    }

    fn read_folder(&mut self, root: &Path, folder: &Path) {
        for entry in fs::read_dir(folder).expect("folder should be readable") {
            let entry = entry.expect("folder entry should be readable");
            let path = repo_path(root, &entry.path());
            if is_skipped(&path) {
                continue;
            }
            if entry
                .file_type()
                .expect("entry should have a type")
                .is_dir()
            {
                self.read_folder(root, &entry.path());
            } else if path.ends_with(".md") {
                let text = fs::read_to_string(entry.path()).expect("doc should be UTF-8");
                self.docs.insert(path.clone(), text);
            }
            self.paths.insert(path);
        }
    }

    /// Every problem in every doc
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for (file, text) in &self.docs {
            let doc = Doc::parse(text);
            self.check_links(file, &doc, &mut problems);
            self.check_pointers(file, &doc, &mut problems);
            if file == "CLAUDE.md" || file.starts_with(".claude/rules/") {
                self.check_paths(file, &doc, &mut problems);
            }
            if file.starts_with("docs/plans/") {
                self.check_status(file, text, &mut problems);
            }
        }
        problems
    }

    fn check_links(&self, file: &str, doc: &Doc, problems: &mut Vec<String>) {
        for (line, link) in doc.links() {
            if link.starts_with("//") || has_scheme(&link) {
                continue;
            }
            let (path, anchor) = link.split_once('#').unwrap_or((&link, ""));
            let path = percent_decode(path.split('?').next().unwrap_or_default());
            let target = match path.as_str() {
                "" => Some(file.to_string()),
                path => resolve(file, path).filter(|to| to.is_empty() || self.paths.contains(to)),
            };
            let Some(target) = target else {
                problems.push(format!("{file}:{line}: link to missing file `{link}`"));
                continue;
            };
            // `#` alone is the top of the page, and in source files an anchor is a line number
            if let Some(text) = self.docs.get(&target)
                && !anchor.is_empty()
                && !Doc::parse(text).anchors().contains(&percent_decode(anchor))
            {
                problems.push(format!("{file}:{line}: link to missing heading `{link}`"));
            }
        }
    }

    fn check_pointers(&self, file: &str, doc: &Doc, problems: &mut Vec<String>) {
        for span in doc.code_spans() {
            let Some(heading) = span.pointer_heading() else {
                continue;
            };
            let (line, target) = (span.line, span.text);
            let Some(text) = self.docs.get(target) else {
                problems.push(format!("{file}:{line}: pointer to missing file `{target}`"));
                continue;
            };
            let mut titles = Doc::parse(text).headings().into_iter().map(|h| h.title);
            if !titles.any(|title| title == without_marks(heading)) {
                problems.push(format!(
                    "{file}:{line}: pointer to missing heading `{target}` → \"{heading}\""
                ));
            }
        }
    }

    fn check_paths(&self, file: &str, doc: &Doc, problems: &mut Vec<String>) {
        for span in doc.code_spans() {
            // A pointer reports its own missing file
            if span.pointer_heading().is_none()
                && let Some(path) = as_repo_path(span.text)
                && !is_skipped(path)
                && !MAY_BE_MISSING.contains(&path)
                && !self.has(path)
            {
                problems.push(format!("{file}:{}: missing path `{path}`", span.line));
            }
        }
    }

    /// Whether this path exists. A name without a folder, such as `release.yml`, may be anywhere.
    fn has(&self, path: &str) -> bool {
        let is_named = |known: &String| known.rsplit('/').next() == Some(path);
        self.paths.contains(path) || self.paths.iter().any(is_named)
    }

    fn check_status(&self, file: &str, text: &str, problems: &mut Vec<String>) {
        let mut lines = (1..).zip(text.lines()).filter(|(_, line)| !line.is_empty());
        let title = lines.find(|(_, line)| line.starts_with("# "));
        let Some((line, status)) = title.and_then(|_| lines.next()) else {
            problems.push(format!("{file}:1: plan without a title and a status line"));
            return;
        };
        if !self.statuses().iter().any(|form| has_form(status, form)) {
            let (rule, heading) = STATUS_RULE;
            problems.push(format!(
                "{file}:{line}: status line isn't one of those in `{rule}` → \"{heading}\""
            ));
        }
    }

    /// The status lines a plan may have, read from the rule itself
    fn statuses(&self) -> Vec<String> {
        let (file, heading) = STATUS_RULE;
        let doc = Doc::parse(self.docs.get(file).map_or("", String::as_str));
        let headings = doc.headings();
        let mut lines = headings.iter().skip_while(|h| h.title != heading);
        let start = lines.next().map_or(usize::MAX, |h| h.line);
        let end = lines.next().map_or(usize::MAX, |h| h.line);
        let spans = doc.code_spans().into_iter();
        spans
            .filter(|span| (start..end).contains(&span.line) && span.text.starts_with("**Status:"))
            .map(|span| span.text.to_string())
            .collect()
    }
}

/// A Markdown file with its front matter and fenced code blanked, as they hold no links or headings.
/// The lines stay, so that line numbers are right.
struct Doc {
    text: String,
}

struct Heading {
    line: usize,
    /// The words a pointer uses, without the "back to top" link
    title: String,
    anchor: String,
}

/// Text in backticks
struct CodeSpan<'a> {
    line: usize,
    text: &'a str,
    /// Where it is in the doc, with its backticks
    range: Range<usize>,
    /// The doc from the closing backtick on
    after: &'a str,
}

impl CodeSpan<'_> {
    /// The heading, if this is the file of a pointer: `` `file.md` → "Heading" ``
    fn pointer_heading(&self) -> Option<&str> {
        let quoted = self.after.trim_start().strip_prefix('→')?.trim_start();
        let (heading, _) = quoted.strip_prefix('"')?.split_once('"')?;
        self.text.ends_with(".md").then_some(heading)
    }
}

impl Doc {
    fn parse(text: &str) -> Self {
        let mut kept = String::with_capacity(text.len());
        // The marks that end the block we are in: front matter's `---`, or a fence
        let mut end: Option<String> = None;
        for (index, line) in text.lines().enumerate() {
            let line_marks = line.trim();
            match &end {
                Some(marks) => {
                    if line_marks.starts_with(marks)
                        && line_marks.chars().all(|c| marks.contains(c))
                    {
                        end = None;
                    }
                }
                None if index == 0 && line == "---" => end = Some(line.into()),
                None => {
                    end = opening_fence(line_marks);
                    if end.is_none() {
                        kept.push_str(line);
                    }
                }
            }
            kept.push('\n');
        }
        Self { text: kept }
    }

    /// A code span closes with as many backticks as it opened with, in the same paragraph
    fn code_spans(&self) -> Vec<CodeSpan<'_>> {
        let text = self.text.as_str();
        let run_at = |from: usize, to: usize| {
            let start = from + text[from..to].find('`')?;
            let length = text[start..].bytes().take_while(|b| *b == b'`').count();
            Some(start..start + length)
        };
        let mut spans = Vec::new();
        let mut from = 0;
        while let Some(open) = run_at(from, text.len()) {
            let paragraph = text[open.end..].find("\n\n").map(|n| open.end + n);
            let paragraph = paragraph.unwrap_or(text.len());
            let mut close = run_at(open.end, paragraph);
            while let Some(run) = &close
                && run.len() != open.len()
            {
                close = run_at(run.end.min(paragraph), paragraph);
            }
            from = open.end;
            if let Some(close) = close {
                from = close.end;
                spans.push(CodeSpan {
                    line: text[..open.start].matches('\n').count() + 1,
                    text: text[open.end..close.start].trim(),
                    range: open.start..close.end,
                    after: &text[close.end..],
                });
            }
        }
        spans
    }

    /// The target of every link and image, with its line. A link shown as code isn't one.
    fn links(&self) -> Vec<(usize, String)> {
        let mut text = self.text.clone();
        for span in self.code_spans() {
            let blank = |b: u8| if b == b'\n' { '\n' } else { ' ' };
            let blanks: String = self.text[span.range.clone()].bytes().map(blank).collect();
            text.replace_range(span.range, &blanks);
        }

        let mut links = Vec::new();
        for (number, line) in (1..).zip(text.lines()) {
            // `[text](target "title")`
            let inline = line.split("](").skip(1).map(link_target);
            links.extend(inline.map(|link| (number, link)));
            // `[name]: target`
            let named = line.trim_start().strip_prefix('[');
            if let Some((_, target)) = named.and_then(|rest| rest.split_once("]: ")) {
                links.push((number, link_target(target)));
            }
            // `<a href="target">` and `<img src="target">`
            for attribute in ["href=\"", "src=\""] {
                let values = line.split(attribute).skip(1);
                let values = values.filter_map(|rest| rest.split_once('"'));
                links.extend(values.map(|(link, _)| (number, link.to_string())));
            }
        }
        links
    }

    fn headings(&self) -> Vec<Heading> {
        let mut repeats: HashMap<String, usize> = HashMap::new();
        let mut headings = Vec::new();
        for (number, line) in (1..).zip(self.text.lines()) {
            let text = line.trim_start_matches('#');
            if !(1..=6).contains(&(line.len() - text.len())) || !text.starts_with(' ') {
                continue;
            }
            let text = text.trim().trim_end_matches('#');
            // GitHub numbers a repeated heading: `#build`, `#build-1`, `#build-2`
            let mut anchor = anchor(&with_link_text(text, |_| true));
            let repeat = repeats.entry(anchor.clone()).or_default();
            if *repeat > 0 {
                anchor = format!("{anchor}-{repeat}");
            }
            *repeat += 1;
            headings.push(Heading {
                line: number,
                title: without_marks(&with_link_text(text, |label| !is_emoji_code(label))),
                anchor,
            });
        }
        headings
    }

    fn anchors(&self) -> BTreeSet<String> {
        self.headings().into_iter().map(|h| h.anchor).collect()
    }
}

/// The path from the root, with `/` between its parts whatever the system uses
fn repo_path(root: &Path, path: &Path) -> String {
    let path = path.strip_prefix(root).expect("path should be in the repo");
    let parts = path
        .components()
        .map(|part| part.as_os_str().to_string_lossy());
    parts.collect::<Vec<_>>().join("/")
}

fn is_skipped(path: &str) -> bool {
    let is_in = |folder: &str| {
        path.strip_prefix(folder)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    SKIPPED.into_iter().any(is_in)
}

/// The backticks or tildes a line opens a code block with
fn opening_fence(line: &str) -> Option<String> {
    let mark = line.chars().next().filter(|c| "`~".contains(*c))?;
    let rest = line.trim_start_matches(mark);
    let marks = &line[..line.len() - rest.len()];
    // "```text```" on one line is a code span
    (marks.len() >= 3 && !(mark == '`' && rest.contains('`'))).then(|| marks.to_string())
}

/// The target at the start of what follows `](`
fn link_target(rest: &str) -> String {
    let rest = rest.trim_start();
    if let Some((target, _)) = rest.strip_prefix('<').and_then(|rest| rest.split_once('>')) {
        return target.to_string();
    }
    let mut depth = 0;
    let is_target = |c: &char| {
        depth += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        depth >= 0 && !c.is_whitespace()
    };
    rest.chars().take_while(is_target).collect()
}

/// `https:`, `mailto:` and so on
fn has_scheme(link: &str) -> bool {
    let is_scheme = |name: &str| name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    link.split_once(':')
        .is_some_and(|(name, _)| is_scheme(name))
}

/// The path a link leads to, or nothing if it leaves the repo. A leading `/` is the repo's root.
fn resolve(file: &str, link: &str) -> Option<String> {
    let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
    let start = if link.starts_with('/') { "" } else { folder };
    let mut parts: Vec<&str> = start.split('/').filter(|part| !part.is_empty()).collect();
    for part in link.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// `%20` to a space, and so on
fn percent_decode(text: &str) -> String {
    let mut decoded = Vec::with_capacity(text.len());
    let mut at = 0;
    while let Some(&byte) = text.as_bytes().get(at) {
        let code = text.get(at + 1..at + 3).filter(|_| byte == b'%');
        let code = code.and_then(|hex| u8::from_str_radix(hex, 16).ok());
        decoded.push(code.unwrap_or(byte));
        at += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// A heading with each link replaced by its text, or by nothing if `keep` refuses the text. Images
/// have no text.
fn with_link_text(text: &str, keep: impl Fn(&str) -> bool) -> String {
    let mut text = text.to_string();
    while let Some(middle) = text.find("](")
        && let Some(open) = text[..middle].rfind('[')
        && let Some(length) = text[middle..].find(')')
    {
        let label = text[open + 1..middle].to_string();
        let is_image = text[..open].ends_with('!');
        let shown = if is_image || !keep(&label) {
            ""
        } else {
            &label
        };
        text.replace_range(open - usize::from(is_image)..=middle + length, shown);
    }
    text
}

/// `:top:` and the like, which GitHub shows as a picture
fn is_emoji_code(text: &str) -> bool {
    text.len() > 2 && text.starts_with(':') && text.ends_with(':') && !text.contains(' ')
}

/// The words of a heading, without the marks for code and bold
fn without_marks(text: &str) -> String {
    text.replace(['`', '*'], "").trim().to_string()
}

/// GitHub's anchor for a heading: lower case, spaces as `-`, and no other punctuation
fn anchor(heading: &str) -> String {
    let kept = |c: &char| c.is_alphanumeric() || " -_".contains(*c);
    let text: String = heading.trim().to_lowercase().chars().filter(kept).collect();
    text.replace(' ', "-")
}

/// The path, if text in backticks is one: not a command, a pattern such as `*.rs.bk`, or a template
/// such as `docs/plans/<topic>.md`
fn as_repo_path(text: &str) -> Option<&str> {
    // `src/app.rs:42` names a line
    let path = match text.rsplit_once(':') {
        Some((path, line)) if line.parse::<u32>().is_ok() => path,
        _ => text,
    };
    let is_file = |ending: &str| path.len() > ending.len() && path.ends_with(ending);
    let is_path = path.contains('/') || FILE_ENDINGS.into_iter().any(is_file);
    let is_plain = path
        .chars()
        .all(|c| c.is_alphanumeric() || "./_-".contains(c));
    let path = path
        .strip_prefix("./")
        .unwrap_or(path)
        .trim_end_matches('/');
    (is_path && is_plain && !path.is_empty() && !path.starts_with('/')).then_some(path)
}

/// Whether a line has this form, where `YYYY-MM-DD` stands for a date and `N` for a number
fn has_form(line: &str, form: &str) -> bool {
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let is_date = |text: &str| {
        let parts: Vec<_> = text.split('-').collect();
        let in_range = |part: &str, max| part.parse().is_ok_and(|n: u32| (1..=max).contains(&n));
        parts.iter().all(|part| is_number(part))
            && parts.iter().map(|part| part.len()).eq([4, 2, 2])
            && in_range(parts[1], 12)
            && in_range(parts[2], 31)
    };
    let between = |(start, end): (&str, &str)| line.strip_prefix(start)?.strip_suffix(end);
    if let Some(around) = form.split_once("YYYY-MM-DD") {
        between(around).is_some_and(is_date)
    } else if let Some(around) = form.split_once('N') {
        between(around).is_some_and(is_number)
    } else {
        line == form
    }
}

/// Proof that each check catches a problem, on small broken docs
mod catches {
    use super::*;

    /// The problems in a repo made of these files
    fn problems(files: &[(&str, &str)]) -> Vec<String> {
        let mut repo = Repo::default();
        for (path, text) in files {
            let folders = path
                .match_indices('/')
                .map(|(end, _)| path[..end].to_string());
            repo.paths.extend(folders);
            repo.paths.insert(path.to_string());
            if path.ends_with(".md") {
                repo.docs.insert(path.to_string(), text.to_string());
            }
        }
        repo.problems()
    }

    #[test]
    fn links_to_missing_files() {
        let docs = "[gone](gone.md)\n\n\
            ![](/pictures/Main.png?raw=true) ![](/pictures/main.png?raw=true \"Main\")\n\
            [![](pictures/gone.png)](#)\n\
            [out](../other/README.md) [here](docs/guide.md) [folder](docs/) [root](/)\n\
            [named]: gone.toml\n\
            <img src=\"gone.png\"> <a href=\"docs/guide.md\">here</a>\n\
            [site](https://example.com/gone.md) [mail](mailto:a@example.com)\n";
        let guide = "[up](../README.md) [wrong](README.md) [space](my%20notes.md)\n";
        assert_eq!(
            problems(&[
                ("README.md", docs),
                ("docs/guide.md", guide),
                ("docs/my notes.md", ""),
                ("pictures/main.png", ""),
            ]),
            [
                "README.md:1: link to missing file `gone.md`",
                "README.md:3: link to missing file `/pictures/Main.png?raw=true`",
                "README.md:4: link to missing file `pictures/gone.png`",
                "README.md:5: link to missing file `../other/README.md`",
                "README.md:6: link to missing file `gone.toml`",
                "README.md:7: link to missing file `gone.png`",
                "docs/guide.md:1: link to missing file `README.md`",
            ]
        );
    }

    #[test]
    fn links_to_missing_headings() {
        let docs = "# Title\n\
            [top](#) [a](#build-top) [b](#features--roadmap-top) [c](#build) [d](#build-top-1)\n\
            [e](guide.md#set-up) [f](guide.md#setup) [g](main.rs#L10)\n\
            ## Build [:top:](#title)\n\
            ## Features & Roadmap [:top:](#title)\n\
            ## Build [:top:](#title)\n";
        assert_eq!(
            problems(&[
                ("README.md", docs),
                ("guide.md", "# Set up\n"),
                ("main.rs", "")
            ]),
            [
                "README.md:2: link to missing heading `#build`",
                "README.md:3: link to missing heading `guide.md#setup`",
            ]
        );
    }

    #[test]
    fn pointers_to_missing_files_and_headings() {
        let docs = "`README.md` → \"Build\", `README.md` →\n\"Building\", `gone.md` → \"Build\"\n\n\
            Search for `→ \"Old heading\"`.\n";
        assert_eq!(
            problems(&[
                ("CLAUDE.md", docs),
                ("README.md", "## Build [:top:](#build-top)\n")
            ]),
            [
                "CLAUDE.md:1: pointer to missing heading `README.md` → \"Building\"",
                "CLAUDE.md:2: pointer to missing file `gone.md`",
            ]
        );
    }

    #[test]
    fn missing_paths_in_the_guidance() {
        let docs = "`src/gone.rs` `src/main.rs` `src/main.rs:7` `./src/` `gone.yml` `main.rs`\n\
            `assets/` `target/` `target/debug/app` `.git/index.lock` `docs/plans/` `origin/main`\n\
            `cat src/gone.rs` `*.rs.bk` `docs/plans/<topic>.md` `//!` `.md` `1.101`\n";
        let expected = |file: &str| {
            [
                format!("{file}:1: missing path `src/gone.rs`"),
                format!("{file}:1: missing path `gone.yml`"),
                format!("{file}:2: missing path `assets`"),
            ]
        };
        for file in ["CLAUDE.md", ".claude/rules/docs.md"] {
            let found = problems(&[(file, docs), ("src/main.rs", "")]);
            assert_eq!(found, expected(file));
        }
        // Other docs name files that aren't in the repo, such as a download
        assert!(problems(&[("README.md", docs), ("src/main.rs", "")]).is_empty());
    }

    #[test]
    fn plans_with_a_wrong_status() {
        let rule = "## Plans\n- `**Status: proposed (YYYY-MM-DD).**`\n- `**Status: approved.**`\n\
            - `**Status: in progress (phase N).**`\n## Other\n`**Status: done.**`\n";
        let status = |status: &str| {
            let plan = format!("# Plan\n\n{status}\n");
            problems(&[
                (".claude/rules/docs.md", rule),
                ("docs/plans/a.md", plan.as_str()),
            ])
        };
        for right in [
            "**Status: proposed (2026-12-28).**",
            "**Status: approved.**",
            "**Status: in progress (phase 12).**",
        ] {
            assert!(status(right).is_empty(), "{right}");
        }
        for wrong in [
            "**Status: proposed (YYYY-MM-DD).**",
            "**Status: proposed (2026-13-28).**",
            "**Status: in progress (phase two).**",
            "**Status: done.**",
            "Status: approved.",
            "Some text",
        ] {
            let problem = "docs/plans/a.md:3: status line isn't one of those in \
                `.claude/rules/docs.md` → \"Plans\"";
            assert_eq!(status(wrong), [problem], "{wrong}");
        }
        assert_eq!(
            problems(&[("docs/plans/a.md", "**Status: approved.**\n")]),
            ["docs/plans/a.md:1: plan without a title and a status line"]
        );
    }

    #[test]
    fn nothing_in_code_or_front_matter() {
        let docs = "---\npaths: [\"gone.md\"](gone.md)\n---\n\n\
            ```shell\n# not a heading\n[a](gone.md)\n```\n\
            - Item\n\n  ~~~~\n  ~~~\n  [b](gone.md)\n  ~~~~\n\
            `[c](gone.md)` ``[d](gone.md) ` ``\n[e](gone.md)\n[f](#not-a-heading)\n";
        assert_eq!(
            problems(&[("README.md", docs)]),
            [
                "README.md:16: link to missing file `gone.md`",
                "README.md:17: link to missing heading `#not-a-heading`",
            ]
        );
    }
}

#[test]
fn anchors_follow_githubs_rules() {
    for (heading, expected) in [
        ("Table of Content", "table-of-content"),
        ("Features & Roadmap", "features--roadmap"),
        ("macOS (manual download)", "macos-manual-download"),
        ("You changed X, re-check Y", "you-changed-x-re-check-y"),
        ("`rust_check.yml` & more", "rust_checkyml--more"),
        ("😆 Été", "-été"),
    ] {
        assert_eq!(anchor(heading), expected);
    }
}

#[test]
fn paths_use_forward_slashes_on_every_system() {
    let root = Path::new("repo");
    assert_eq!(
        repo_path(root, &root.join("docs").join("plans")),
        "docs/plans"
    );
}

#[test]
fn only_build_output_and_other_checkouts_are_skipped() {
    for path in [
        "target",
        "target/debug",
        ".claude/worktrees/a/README.md",
        ".git",
    ] {
        assert!(is_skipped(path), "{path}");
    }
    for path in [
        "docs/target",
        "targets.md",
        ".claude/rules",
        ".github",
        ".gitignore",
    ] {
        assert!(!is_skipped(path), "{path}");
    }
}
