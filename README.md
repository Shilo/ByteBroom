<h1 align="center">
  <a href="https://github.com/Shilo/ByteBroom/releases/latest">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="public/brand/stacked.svg">
      <img src="public/brand/stacked-light.svg" width="224" alt="ByteBroom">
    </picture>
  </a>
</h1>

**Sweep away dev trash and turn wasted bytes into free space.** Find, review, and remove stale AI conversations, Git branches, worktrees, processes, caches, and leftover files across your development environment.

**[Download for Windows](https://github.com/Shilo/ByteBroom/releases/latest)** · [What it cleans up](#what-it-cleans-up) · [How it works](#how-it-works) · [Build it yourself](#try-it) · [Safety](#built-to-protect-your-work) · [Brand assets](docs/brand.md)

AI coding tools leave a lot behind. Each session can add a worktree, a branch, a transcript, and caches, often in
folders you never open. ByteBroom brings those leftovers into one place, so you can see what is using your disk and
decide what goes.

## What it cleans up

| Leftover             | Examples                                                         |
| -------------------- | ---------------------------------------------------------------- |
| **Packages**         | Installed packages and build files your tools can make again     |
| **Git worktrees**    | Extra project copies left after an agent finishes                |
| **Git branches**     | Branches whose work is already merged                            |
| **Temporary files**  | Scratch folders, screenshots, logs, and what programs leave in Temp |
| **Tool downloads**   | What npm, Gradle, and NuGet keep and can download again          |
| **Downloads**        | Old installers, archives, and other files you downloaded         |
| **Recycle Bin**      | What was deleted before and still takes up space                 |
| **Programs**         | Test browsers and servers that a chat left running               |
| **AI conversations** | Old sessions, threads, and transcripts (planned)                 |

Planned sources are Claude Code, Claude Desktop, Codex CLI and Desktop, T3 Code, and OpenCode, plus any Git repository.
Windows 11 comes first.

The interface speaks 10 languages: English, Spanish, Simplified Chinese, Brazilian Portuguese, Japanese,
German, French, Korean, Turkish, and Indonesian.

## How it works

1. **Scan.** ByteBroom looks for leftovers without changing anything.
2. **Choose.** Start with what nobody touched for 30 days, or search for a project. See how much space each item uses and
   tick what can go. Not sure? Copy a question about it for your AI.
3. **Confirm.** See what will be deleted for good and what will go to the Recycle Bin. If you like, ask an AI for
   a second opinion first: Claude Code, Codex, or Claude, OpenAI, or DeepSeek with your own API key.
4. **Sweep.** ByteBroom checks each item again, then removes only what you confirmed.

**Where the space went** shows the biggest places on your drives, and what is new there from the last 7 days. It never deletes
anything, and says how to make the disks of Docker, Linux, and the Android emulator smaller in their own app.

Open **Scratch folders** on that page and enter a local folder path to see its size, recent activity, and Git markers.
Use it for agent test copies and other temporary work you keep outside the system Temp folder.

Programs left running have their own page. Stopping them frees memory, not disk space.

## Try it

You need [Git](https://git-scm.com), [Node.js](https://nodejs.org) 22.12 or newer, and [Rust](https://rustup.rs).

```sh
npm ci
npm run tauri -- build --no-bundle
```

Then open `target/release/bytebroom.exe`. It deletes and stops nothing until you confirm. A scan takes
from half a minute to a few minutes, depending on how many folders you have and how busy your PC is.

## Built to protect your work

- **You decide.** Nothing is deleted or stopped without your confirmation.
- **Unsaved work stays safe.** Uncommitted changes, unpushed commits, and items in use are protected. Private files such
  as `.env` go to the Recycle Bin with their copy, so you can get them back.
- **When in doubt, keep it.** If ByteBroom is unsure about an item, it keeps it and tells you why.
- **Personal files are your call.** Downloads only go to the Recycle Bin. ByteBroom never counts them, or what is in the
  bin, as space you can free, and never tells an AI about them.
- **AI only advises.** A second opinion is optional and can never delete anything. A quick review sends only names,
  sizes, and dates. If you choose a full review, the AI also reads the files that would be lost. ByteBroom leaves out
  files that seem to hold passwords or keys, but it can miss one.
- **It rarely goes online.** When it starts, and at most once a day, ByteBroom asks GitHub for the number of the newest
  version, and shows a dot on the settings button if yours is older. Without an answer, it tries again at the next start. It sends nothing
  about you, your PC, or your files, but GitHub sees your IP address, as every website does. It never downloads or
  installs anything by itself. Otherwise it goes online only when you ask an AI or open a web page.

## Contributing

Read [AGENTS.md](AGENTS.md) for the project's principles, safety rules, and commit style.

## License

[MIT](LICENSE) · [Terms & privacy](https://github.com/Shilo/Shilo/blob/main/TERMS.md)
