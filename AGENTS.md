# ByteBroom

Sweep away dev trash and turn wasted bytes into free space.

ByteBroom finds, reviews, and removes stale AI conversations, Git branches, worktrees, processes, caches, and leftover files across your development environment. It is a standalone, lightweight cleanup tool, Windows 11 first, that works with any repository and is not tied to one AI app. Planned sources include Claude Code, Claude Desktop, Codex CLI and Desktop, T3 Code, and OpenCode.
AI-assisted development leaves data behind: every agent session can create a worktree, a branch, a transcript, and caches, spread across app folders and repositories. ByteBroom brings them into one place, shows how much space each item uses and why it looks stale, and lets the user decide. The main goal is free disk space; a shorter list of threads and branches is secondary.
The flow is scan, review, confirm, delete. Scanning is read-only and nothing is deleted without the user's confirmation. An optional AI review can give a second opinion on selected items, but it only advises.
Quality bar: extremely safe, stable, and easy for someone who is not a Git expert, with strong defaults and few settings. Losing a user's work is the worst possible failure, so when ByteBroom is unsure, it keeps the item and says why.

Status: scans and cleans packages, project copies, temporary files, finished branches, downloads of tools, Downloads, and the Recycle Bin, shows where the space went, and stops test browsers and servers left running; chats are only shown. Debug builds clean only the folder in `BYTEBROOM_ONLY` and stop only programs of `cargo run --example leftovers`. Stack, UI, deletion rules, and scope are decided in docs/research-spike.md; ask before changing them.

## Read when needed

- Product overview: README.md
- Logos, social preview, and product copy: docs/brand.md
- What to build next, in order: TODO.md (keep it current in the same change)
- Decisions and evidence, before any design or code: docs/research-spike.md
- Before changing how programs are found or stopped: docs/system-cleanup-research.md

## Principles

- Simplicity first: strong defaults, few settings, plain words.
- MVP: build the smallest version that safely frees real space.
- KISS and YAGNI: no feature, option, dependency, or abstraction without a current need.
- DRY: search before writing a helper; extract on the second use.
- Fix root causes, not symptoms.
- Stay in scope; mention unrelated issues instead of fixing them.
- State assumptions; ask only when a wrong guess is costly.

## Safety

- Scans never write, and never run `git gc` or prune commands.
- Recheck each item immediately before deleting it.
- Protect uncommitted, unpushed, ignored (such as `.env`), and in-use work.
- Never follow junctions or symlinks out of the target folder.
- Prefer an app's supported delete command over removing its files.
- Open app databases read-only when scanning; unknown formats are view-only.
- Never log or send secrets or transcript text.
- Test deletion only on disposable fixtures, never on real user data.
- Stop only programs that the test started itself, never by name.

## Code

- Surface errors; no silent fallbacks.
- Delete dead code; comments explain why.
- Reproduce a bug with a failing test before fixing it.
- Never weaken a test to make it pass.
- Report what you verified, what failed, and what you skipped.

## Localization

- User-facing text comes from `src/locales/en.json` (whisper-i18n); never hard-code it.
- After changing it, update the other languages listed in `src/locales/TRANSLATING.md` with `node_modules/whisper-i18n/skills/whisper-translate/SKILL.md`; `npm run check:locales` must pass.

## Site

- `site/` is the showcase page, apart from the app. `npm run site` shows it at http://localhost:4172, and `npm run site:build` makes `site/dist`, which works in any folder.
- Its texts are in `site/locales`, and terms of the app come from `src/locales`. Everything under Localization holds for both.
- Sizes on the page come only from `site/src/leftovers.json`. `node site/measure.mjs` measures the project copy it runs in; look at the heap afterwards, because it changes with the sizes.
- The preview of the window runs `src/` with `src/sample.ts`. `site/window.config.ts` swaps only `backend.ts` and `i18n.ts`.
- The Site workflow publishes the page. Run it only when the owner asks.

## Git

- Use Conventional Commits: `type(scope): imperative summary`.
- One logical change per commit; explain why in the body if it is not obvious.
- Review the diff and stage only your own files.
- Never commit secrets, or revert or stash others' changes.
- Ask before force-pushing or rewriting shared history.
- Release only with the Release workflow on GitHub, and only when the owner asks; it raises the version in `package.json`, the only place that counts.

## Writing

- Use American English and no em dashes.
- Keep this file short: one line per rule, details in linked docs.
