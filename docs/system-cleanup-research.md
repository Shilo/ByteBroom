# Cleaning up more than files

December 22, 2026. The question: what else does AI development leave behind that wastes memory, processor time, or anything else, and should ByteBroom clean it?

Several AI agents (Claude Opus 5.6) researched this separately: two online, three with read-only measurements on one heavy user's Windows 11 PC and its log of 9 weeks, one in the source of Codex, OpenCode, T3 Code, VS Code, and test tools. Others attacked each plan and the finished code. Only programs that the tests started were ever stopped.

**P** = proven: measured, tested, or read in the source. **R** = reported by users, not repeated here. **G** = our guess.

## Answer

**Build it, but small.** ByteBroom can stop exactly two kinds of programs, and only when a person presses "Stop": **test browsers**, and **servers** of a chat that has been quiet for 8 hours. It also shows how much memory each open AI app holds, and says what to do about it.

- The impression is right: `node` and browser programs do pile up. On the worst day 60 hidden browsers held 8 GB, at least 39 of them left over, and 47 others had held 10 GB that morning. (P)
- It comes in bursts. The log, written only when the PC was slow, has 4 such days in 9 weeks. On the day of this research 70 MB were left over, none of it of these two kinds. (P)
- **Most of the memory belongs to apps that are still open**, not to leftovers. In one Codex report, [835 of 838 extra programs](https://github.com/openai/codex/issues/28361) still had a living owner. (R) Stopping those breaks chats, or the app [starts them all again](https://github.com/openai/codex/issues/34614). (R) Only quitting the app helps, so ByteBroom says that.
- It frees memory. It makes the PC faster only if memory was full or a left browser was still drawing, so ByteBroom promises no speed.
- It does not help against test runs that are still working. They caused the longest freezes in the log. (P)

## What is left behind, and who should clean it

Ranked by how often it happens and how much it wastes.

| # | What | Waste | Why it stays | ByteBroom |
|---|---|---|---|---|
| 1 | Extra helper programs of open apps (Codex, Claude Desktop, VS Code): `node`, `python`, `claude` | 3 to 29 GB (R), 6 GB here once. Each open Claude chat holds 0.2 to 0.3 GB, used or not (P) | The app keeps a full set for each chat (R) | **Shows** the memory of Claude, Codex, OpenCode, and T3 Code, and says to quit the app and open it again. Does not show VS Code |
| 2 | Hidden test browsers | 8 to 10 GB here (P), up to 10 processor cores (R) | Their script ends the wrong program, or is stopped before it can end the browser. See "One cause to report" (P) | **Stops** after 15 minutes, and since December 26 also [those that are not hidden](#test-browsers-that-are-not-hidden-december-26-2026) |
| 3 | Servers that an agent started, such as Vite | 0.4 to 1.9 GB each, 6.5 and 2.4 GB on two bad days (P) | The chat ends, the server does not. Codex does this [on purpose](https://github.com/openai/codex/blob/main/codex-rs/utils/pty/src/pipe.rs) (P) | **Stops** those of Claude Code chats after 8 quiet hours |
| 4 | Data of test browsers in TEMP | 11.5 GB once, 0.2 GB now (P) | The browser was stopped before it could delete its data (P) | **Cleans**, as temporary files |
| 5 | Half-finished Git files | 1.8 GB here (P), up to 800 GB (R) | An app stops Git after a time limit, again and again (R) | Later, see [TODO.md](../TODO.md) |
| 6 | Folders of game engines (Unity `Library`, Godot `.godot`) | 13.7 GB here, at least 1 GB of it in caches that Git ignores (P) | The engine keeps them for speed | **Cleans** `Library` as a build folder, and leaves out `.godot`, see [below](#looked-at-again-december-25-2026) |
| 7 | Watchers in Git Bash (`tail`, `grep`, `sleep`) | Many, but a few MB each (P) | Git Bash hides them from Windows | Leaves out: no safe sign, little to win |
| 8 | Frozen `git` programs | Mostly invisible, 40 to 50 a day on one PC (R) | A time limit stops only the starter (R) | Leaves out: needs more proof |
| 9 | Memory that Windows itself holds after thousands of short programs | 11 to 53 GB (R), none here (P) | Errors in Windows (R) | Leaves out: only a restart helps |
| 10 | Memory of the Linux of Docker and WSL | 7 to 12 GB here (P) | Linux keeps what it once had | Leaves out: stopping it ends work. A limit in `.wslconfig` helps |
| 11 | Virtual disks of Docker, WSL, and Claude Cowork | 40 GB here (P), 11 to 15 GB for Cowork (R) | They rarely shrink by themselves | Leaves out: their own tools do it |
| 12 | Windows Defender checks everything that agents write | A fifth of all processor time here (P) | Unknown | Leaves out: exceptions make the PC less safe and need administrator rights |

Windows or the tools already handle these well, so ByteBroom leaves them alone: build helpers such as Gradle and MSBuild (they end by themselves), old Playwright browsers, search index, startup apps, graphics memory. (G) The page file grows when memory is full and shrinks again after it. We also looked at scheduled tasks, services, firewall rules, PATH, certificates, local AI models, tunnels, databases, and emulators, and found nothing that wastes much. (P) Mole, a well-known cleaner that began on the Mac, built four features like these and took them back or cut them down, three of them after harm or complaints. (R)

## How it knows that something is not needed

No single sign is enough. A program is offered only if **all** signs for its kind agree.

| Sign | When it is wrong |
|---|---|
| The program that started it is gone | Often. 35 of 226 programs in use looked like this. (P) Git Bash does it from birth, and so did Edge below T3 Code before its [fix](https://github.com/pingdotgg/t3code/pull/63293) |
| It has the mark of a chat, which [Claude Code](https://code.claude.com/docs/en/env-vars), T3 Code, Codex, and OpenCode put on what they start | Also on programs that a chat opened for a person. So only two exact kinds count, and with a window only a test browser, after a look |
| Servers, and the last 5 browsers of a chat: the chat was quiet for 8 hours | People went on with 2% of 1,974 chats after 8 quiet hours, and with 6% after one hour (P) |
| Nobody is connected to it, now or in the last 2 minutes | Blind for a script that ends abruptly: Windows forgets it at once (P) |
| Servers: it does nothing, so it uses under 5% of a processor core, writes almost nothing, and has no connection to another computer | Idle Vite, Next.js, and Astro write nothing in tiny projects, Storybook a little (P) |
| Servers: no other chat works in the same folder, in the same Claude Code, or below the server | Other apps do not say which chats are open |

**Hidden test browser:** Chrome, Edge, or the headless browser of Playwright and Puppeteer, started hidden and with its data in TEMP or in a build folder, such as `target` beside a `Cargo.toml`. It is ready for commands from a script, nobody is connected, and it has run for 15 minutes or longer. Its chat may still be in use, because the worst day came from a chat at work. The last 5 browsers of a chat stay until that chat was quiet for 8 hours: an agent can come back to its last one, and helpers of one chat can each have their own. (G)

**Server:** `node` or `bun` with an address on this PC, with no debugger and no process manager. If one server, script (`node`, `bun`, `deno`, `python`), or tunnel of a chat has to stay, all of its servers stay. A chat that waits for a permission is in use, however long it waits.

Both can be below the shells that started them and wait (Git Bash, PowerShell, `cmd`), but not below one that looks like a person types in it. What Codex or OpenCode started below a Claude chat has the marks of both, so it is treated like the rest of Codex or OpenCode.

Everything that ByteBroom cannot read or does not know stays, and mostly is not listed at all. If Claude Code's list of open chats is missing or lacks a chat that runs, all of its servers and its last 5 browsers stay. Codex, OpenCode, and T3 Code do not say when a chat was used, so with only their marks no server is offered, and the last 5 browsers of a chat always stay.

## What could go wrong, and what prevents it

| Harm | Prevention |
|---|---|
| Stopping the wrong program because Windows gave its number to another one. In one log, [159 of 556 numbers](https://github.com/anthropics/claude-code/issues/96394) already belonged to another program (R) | Number and start time are compared, and the program is held open while it is stopped. No `taskkill`, never by name |
| Breaking a running agent | The signs above. All are checked again after 2 more seconds of watching, right before stopping. A server stays if a program is below it that the person did not see |
| Stopping a database, an editor, or a person's own browser | Only the two kinds. One unknown program in the family, and all of it stays. So does one with a window, except for a test browser with data of its own. "Stop all" leaves that out |
| Losing what a server kept only in memory | Cannot be prevented, so the page says it above the buttons |
| Stopping only a part, or an app that starts everything again | Parents end first and all at once. Then it looks for what is left and says so |
| Showing a password | Command lines are read only in memory. The window gets a tool or file name, never an argument |
| Harming Windows | No administrator rights, no services, no programs of other users |
| A mistake during development | Development builds and tests can stop only programs in one Windows job that the test made. The code for the whole PC does not exist in development builds |

## How it looks

| Design | For | Against |
|---|---|---|
| A. One more group in the list | One list, one button | People add up memory and disk space. The age filter does not fit. One press would delete and stop |
| **B. A line above the files that opens its own page** | Costs one small link on a normal day. Memory and disk space never mix. Looks again when it opens | A second page with its own ticks |
| C. Everything by project or chat | Shows the cause best | One tick would mean stop, bin, and delete at once. A new list |

**B is built.** The page has three parts: what can stop, what has to stay and why, and what each open AI app holds. Pressing "Stop" on a row, or "Stop all", is the confirmation. There is nothing to tick, because ticks belong to what gets deleted.

## What this changes in docs/research-spike.md

| Decision | Now | Why |
|---|---|---|
| Stale processes come in release 3, after chats | Brought forward | It can stop work at once: closing 39 leftovers brought memory from 97% to 75% on the worst day (P). Test runs at work took as much |
| First a read-only test on real workdays | Replaced by the 9-week log and by running the rules on a busy PC without stopping anything | The log has the real bad days. **The final rules have watched a busy PC for only 10 minutes, and earlier versions of them for some hours. They offered nothing that was in use, but no real leftover has passed them yet.** Only programs made for the tests have, among them real Vite, npm, and Edge started through Git Bash, `cmd`, and PowerShell |
| "Processes linked to a project or an AI app" | Only two exact kinds | Such a link does not show that something is unneeded |
| One window and one list | One window in two halves, with its own page for programs | See the designs |
| Never general CPU, GPU, or RAM optimizing | Kept | Nothing we found supports it |

## Where the agents disagreed

- **Offer anything of a chat that is still open?** One reviewer said never, one said that this hides the worst days. Decision: its test browsers except for the last 5 yes, everything else only after 8 quiet hours.
- **Allow shells in a server's family?** The first plan said no. A reviewer started servers in six ordinary ways and showed that this hides most of them. Decision: yes, if each shell has only one child.
- **One quiet hour for a chat that has ended?** Rejected: apps end the program of a quiet chat and go on with it later.
- **How old must a hidden browser be?** We first chose an hour. An examiner showed from the log that this hides most of the worst day, because 60 browsers came within 20 minutes. Another one showed that 15 minutes can hit two helpers that work side by side. Decision: 15 minutes, and the last 5 browsers of a chat stay.
- **Is it worth building?** On a normal day no, on the bad days yes. The strongest argument against it: the largest pile probably had one cause, which T3 Code fixed on December 22, 2026, newer versions of Claude Code and T3 Code already leave fewer servers, and the log has no new case since December 6. For it: a wrong stop costs a restart and not a file, [people ask for it](https://github.com/openai/codex/issues/42244), and it costs one line in the window. If a few months bring no leftover, take it out again.

## One cause, reported and fixed

The two worst piles very likely had one cause. (G) Windows puts the setting `__COMPAT_LAYER=DetectorsAppHealth` on some apps, and T3 Code passed it on to what it started. With it, a hidden Edge restarts itself, and its script ends the wrong program. (P, 3 tries with it, 1 without) Orca had the same and [fixed it](https://github.com/stablyai/orca/issues/58145) by not passing it on. T3 Code did the same after [our report](https://github.com/pingdotgg/t3code/issues/63251), in [a change](https://github.com/pingdotgg/t3code/pull/63293) from December 22, 2026. Its makers saw 15 or 16 Edge programs left before it and none after it, on Windows Server with OpenCode. (R) We have not tried it on Windows 11 with Claude Code yet. ByteBroom needs no change: its rule asks whether the program that started a browser is gone, and that is true for a left browser with or without the restart. Older versions of T3 Code and other causes can still leave browsers.

## Looked at again, December 25, 2026

Two ideas were checked with measurements, and GPT 6.3 Astra challenged both twice. ByteBroom does neither, except for `Library`: later that day the owner approved it, for [these reasons](research-spike.md#where-the-space-goes-december-25-2026).

**Folders of game engines.** `.godot` cannot be cleaned whole like `node_modules`:

- **Godot:** 566 `.godot` folders held 4 GB. 48 of them hold `export_credentials.cfg` (P), where Godot keeps [passwords and keys for exports](https://docs.godotengine.org/en/stable/tutorials/export/exporting_projects.html). 7 hold names that are not on our list of what Godot makes. In one copy that Codex made, these are 0.4 GB of tests, pictures, and whole projects. (P)
- Without `.godot/imported`, a small test project did not load its pictures until Godot 4.7.2 imported them again. Then files with the same names were back, and its import settings had not changed. Deleting all of `.godot` also lost the credentials. (P)
- **Unity:** 7 `Library` folders held 9.6 GB. (P) In the three largest ones that Git ignores, 3.5 GB is `PackageCache`. (P) It can hold packages that somebody edited. (G) Unity is not installed on this PC, so nothing was tested.
- Only `imported` and `shader_cache` of Godot and `Bee` and `ShaderCache` of Unity look safe. (G) In the 34 folders that Git surely ignores they hold 1 GB, and in the smaller ones that were not checked at most 0.5 GB more. (P) Another 1.2 GB is in folders for which Git gave no answer (P), and there nothing shows what may go. That is too little for new rules.

**Jobs of closed chats.** On December 23 the processor was at 100%, because agents of one project ran many simulations at once. The idea was to show scripts that still work after their chat was closed. It was built with tests and deleted again before any release:

- It leaves out the work of open chats on purpose, and that caused December 23.
- 11 looks at a busy PC found no such job, but 8 of them came within a minute. (P) It also misses many small jobs of different chats.
- It could call an open chat closed and show a wrong time for a closed one. (P) It could also name a private file as the program, and two chats of one project looked the same. (P)
- **Never** offer to stop such a job, also if the list comes back: an unfinished job can lose its result.
- A limit for heavy jobs belongs in the rules and tools that start them, not in ByteBroom.

## Test browsers that are not hidden, December 26, 2026

On the test PC, tests opened Edge with a normal window and with its data in `target`. ByteBroom missed it for both reasons. The owner approved two changes:

- **Data in a build folder counts like data in TEMP.** It is the same rule that lets ByteBroom delete that folder as a build file. Any other folder still rules the browser out: tools for agents keep logins in `AppData` and in `.cache`, and a bot can keep one in its project.
- **A browser that was not started hidden counts too.** An agent can have opened it for a person, and nobody is connected to it then. So its chat has to be quiet for 8 hours, however many browsers came after it. Codex, OpenCode, and T3 Code do not say that, so with only their marks it stays.

With a window on the screen, it is marked "Look first", and "Stop all" leaves it out. Tests also start Edge on a desktop that nobody sees. ByteBroom cannot see a window there and treats it like a hidden one.

ByteBroom first asks a window to close, as a click on the X does, and stops the browser after 3 seconds. Another chat found 1,591 entries of closed browser tabs in Alt+Tab, probably from tests that ended Edge by force. (G) Only a restart of Explorer removed them. ByteBroom does not look for those: no program is left to stop, and that restart closes open folders.

## Known risks

- An agent can have opened a test browser for a person who still uses it after 8 hours without a word to the chat. That is why it needs a look first.

- An agent can use more than 5 hidden browsers in turn, with short scripts and pauses. If a person stops an older one in between, that test has to run again.
- A hidden browser that works by itself for a long time, such as a long game test, looks left over.
- A server can be used by something that connects rarely, such as a phone or another project. The page shows its address.
- `node` can also run a bot or a small database that looks idle, for example a bot that reaches the internet only through another program on this PC. The page says that what is only in memory is gone.
- A shell can run a loop beside the server that it started. Windows does not show that. (P)
- If a chat opened a Git Bash window or an editor for a person, and the person starts a server there, it looks like one of the chat. (P)
- One `node` or `python` program that ByteBroom cannot read, such as a 32-bit one, keeps the servers of all chats while it runs.
- A person can keep a browser profile in TEMP on purpose. It goes to the Recycle Bin like other temporary files.
- Claude Code before 2.1.214 does not say which program it is, so none of its servers are offered.
- No app promises to keep the marks or the list of open chats. If they change, ByteBroom should offer less, not more. (G)
