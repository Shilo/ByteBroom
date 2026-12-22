<h1 align="center">ByteBroom</h1>

<p align="center"><strong>Sweep away dev trash and turn wasted bytes into free space.</strong></p>

Find, review, and remove stale AI conversations, Git branches, worktrees, caches, and leftover files across your
development environment.

> [!NOTE]
> ByteBroom is in early development. The current version scans and shows what it finds. It has no delete button yet,
> and there is no installer. You can [build it yourself](#try-the-scan) on Windows 11.

AI coding tools leave a lot behind. Each session can add a worktree, a branch, a transcript, and caches, often in
folders you never open. ByteBroom brings those leftovers into one place, so you can see what is using your disk and
decide what goes.

## What it cleans up

| Leftover             | Examples                                                         |
| -------------------- | ---------------------------------------------------------------- |
| **AI conversations** | Old sessions, threads, and transcripts                           |
| **Git worktrees**    | Extra checkouts left after an agent finishes                     |
| **Git branches**     | Branches whose work is already merged                            |
| **Caches and files** | App caches, logs, temporary files, and other leftovers           |

Planned sources are Claude Code, Claude Desktop, Codex CLI and Desktop, T3 Code, and OpenCode, plus any Git repository.
Windows 11 comes first.

The interface is planned in 10 languages: English, Spanish, Simplified Chinese, Brazilian Portuguese, Japanese,
German, French, Korean, Turkish, and Indonesian.

## How it works

1. **Scan.** ByteBroom looks for leftovers without changing anything.
2. **Review.** See each item's size and why it looks stale.
3. **Confirm.** Choose what to remove. You can ask for an optional AI review first.
4. **Sweep.** ByteBroom checks each item again, then removes only what you confirmed.

Steps 3 and 4 are planned.

## Try the scan

You need [Git](https://git-scm.com), [Node.js](https://nodejs.org) 22.12 or newer, and [Rust](https://rustup.rs).

```sh
npm ci
npm run tauri -- build --no-bundle
```

Then open `target/release/bytebroom.exe`. It only reads your files. A scan takes from half a minute to a few minutes,
depending on how many folders you have and how busy your PC is.

## Built to protect your work

- **You decide.** Nothing is deleted without your confirmation.
- **Unsaved work stays safe.** Uncommitted changes, unpushed commits, private files such as `.env`, and items in use
  are protected.
- **When in doubt, keep it.** If ByteBroom is unsure about an item, it keeps it and tells you why.
- **AI only advises.** An AI review can never delete anything.

## Contributing

Read [AGENTS.md](AGENTS.md) for the project's principles, safety rules, and commit style.

## License

ByteBroom is [MIT-licensed](LICENSE).
