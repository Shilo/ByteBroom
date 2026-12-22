# Cleaning up more than files

December 22, 2026. The question: what else does AI development leave behind that wastes memory, processor time, or anything else, and should ByteBroom clean it?

Several AI agents (Claude Opus 5.6) researched this separately: two online, three with read-only measurements on one heavy user's Windows 11 PC and its log of 9 weeks, one in the source of Codex, OpenCode, T3 Code, VS Code, and test tools. Others attacked each plan and the finished code. Only programs that the tests started were ever stopped.

**P** = proven: measured, tested, or read in the source. **R** = reported by users, not repeated here. **G** = our guess.

## Answer

**Build it, but small.** ByteBroom can stop exactly two kinds of programs, and only when a person ticks them: **hidden test browsers** and **servers** that a finished chat left running. It shows everything else that is large and says what to do.

- The impression is right: `node` and browser programs do pile up. On the worst day, 60 hidden browsers held 8 GB, and 47 others had held 10 GB that morning. (P)
- It is rare. The log has about 4 such days in 9 weeks. On the day of this research there was almost nothing: 70 MB. (P)
- **Most of the memory belongs to apps that are still open**, not to leftovers. In one Codex report, 835 of 838 extra programs still had a living owner. (R) Stopping those breaks chats, or the app starts them all again. Only quitting the app helps, so ByteBroom says that.
- It frees memory. It does not make the PC faster unless memory was full, so ByteBroom never promises speed.

## What is left behind, and who should clean it

Ranked by how often it happens and how much it wastes.

| # | What | Waste | Why it stays | ByteBroom |
|---|---|---|---|---|
| 1 | Extra helper programs of open apps (Codex, Claude Desktop, VS Code): `node`, `python`, `claude` | 3 to 29 GB (R), 6 GB here once (P) | The app keeps a full set for each chat | **Shows** memory for each open app and says to quit it and open it again |
| 2 | Hidden test browsers | 8 to 10 GB here (P), up to 10 processor cores (R) | Only the script that started them ends them, and it was stopped first. See "One cause to report" | **Stops** |
| 3 | Servers that an agent started, such as Vite | 1 to 2 GB each, 2.4 to 8.9 GB on a bad day (P) | The chat ends, the server does not. Codex does this on purpose | **Stops** after 8 quiet hours |
| 4 | Data of test browsers in TEMP | 11.5 GB once, 0.2 GB now (P) | The browser was stopped before it could delete its data | **Cleans**, as temporary files |
| 5 | Half-finished Git files | 1.8 GB here (P), up to 800 GB (R) | An app stops Git after a time limit, again and again | Later, see below |
| 6 | Folders that game engines can make again (Unity `Library`, Godot `.godot`) | 13.3 GB here (P) | Same as `node_modules` | Later, same rules as packages |
| 7 | Watchers in Git Bash (`tail`, `grep`, `sleep`) | Many, but a few MB each (P) | Git Bash hides them from Windows | Leaves out: no safe sign, little to win |
| 8 | Frozen `git` programs | Mostly invisible, one report of 81 GB (R) | A time limit stops only the starter | Leaves out: needs more proof |
| 9 | Memory that Windows itself holds after thousands of short programs | 11 to 53 GB (R), none here (P) | Errors in Windows | Leaves out: only a restart helps |
| 10 | Virtual disks of Docker, WSL, and Claude Cowork | Tens of GB (R) | They never shrink by themselves | Leaves out: their own tools do it, often with administrator rights |

Windows or the tools already handle these well, so ByteBroom leaves them alone: build helpers such as Gradle and MSBuild (they end by themselves), old Playwright browsers, search index, page file, startup apps, graphics memory, "free RAM" buttons. Mole, the best known cleaner, built four features like these and took them back or cut them down after harm or complaints. (R)

## How it knows that something is not needed

No single sign is enough. A program is offered only if **all** of its signs agree.

| Sign | When it is wrong |
|---|---|
| The program that started it is gone | Very often. 35 of 226 programs in use looked like this. (P) Git Bash and Edge do it from birth |
| It has the mark of a chat, which Claude Code, T3 Code, Codex, and OpenCode put on what they start | Also on programs that a chat opened for a person. So only two exact kinds count, and nothing with a window |
| Its chat was quiet for 8 hours | People went on with 2% of 1,974 chats after 8 quiet hours, and with 6% after one hour (P) |
| Nobody is connected to it, now or in the last 2 minutes | Blind for a script that ends abruptly: Windows forgets it at once (P) |
| It does nothing: under 5% of a processor core, almost no writing | Idle Vite, Next.js, and Astro write nothing, Storybook a little (P) |
| No other chat works in the same folder or in the same Claude Code | Other apps do not say which chats are open |

**Hidden test browser:** Chrome, Edge, or the Playwright browser, started hidden, with its data in TEMP, ready for commands from a script, with nobody connected, and running for an hour or longer. Its chat may still be in use, because the worst day came from a chat at work. Only the last browser that a chat started stays until the chat was quiet for 8 hours: if an agent comes back to one, it comes back to that. (G)

**Server:** `node` or `bun` with an address on this PC, alone or below the shells that started it, with no debugger and no process manager. All servers of one chat go or stay together with its other scripts.

Everything that ByteBroom cannot read or does not know stays. Codex, OpenCode, and T3 Code do not say when a chat was used, so with only their marks no server is offered, and the last browser of a chat always stays.

## What could go wrong, and what prevents it

| Harm | Prevention |
|---|---|
| Stopping the wrong program because Windows gave its number to another one. In one log this happened in 159 of 556 cases (R) | Number and start time are compared, and the program is held open while it is stopped. No `taskkill`, never by name |
| Breaking a running agent | The signs above. All are checked again after 2 more seconds of watching, right before stopping |
| Stopping a database, an editor, or a person's own browser | Only the two kinds. One unknown program in the family, or one window, and all of it stays |
| Losing what a server kept only in memory | Cannot be prevented, so the page says it, and nothing is ticked in advance |
| Stopping only a part, or an app that starts everything again | Parents end first and all at once. Then it looks for what is left and says so |
| Showing a password | Command lines are read only in memory. The window gets a tool or file name, never an argument |
| Harming Windows | No administrator rights, no services, no programs of other users |
| A mistake during development | Development builds and tests can stop only programs in one Windows job that the test made. The code for the whole PC does not exist in them |

## How it looks

| Design | For | Against |
|---|---|---|
| A. One more group in the list | One list, one button | People add up memory and disk space. The age filter does not fit. One press would delete and stop |
| **B. A line above the files that opens an own page** | Costs one small link on a normal day. Memory and disk space never mix. Looks again when it opens | A second page with its own ticks |
| C. Everything by project or chat | Shows the cause best | One tick would mean stop, bin, and delete at once. A new list |

**B is built.** The page has three parts: what can stop, what has to stay and why, and what each open AI app holds. Ticking rows and pressing "Stop 3 programs" is the confirmation.

## What this changes in docs/research-spike.md

| Decision | Now | Why |
|---|---|---|
| Stale processes come in release 3, after chats | Brought forward | It is the only leftover that can stop work at once: memory was 97% full on the worst day (P) |
| First a read-only test on real workdays | Replaced by the 9-week log and by running the rules on a busy PC without stopping anything | The log has the real bad days. **The rules themselves have watched only hours, not days** |
| "Processes linked to a project or an AI app" | Only two exact kinds | Such a link does not show that something is unneeded |
| One window and one list | One window, with an own page for programs | See the designs |
| Never general CPU, GPU, or RAM optimizing | Kept | Nothing we found supports it |

## Where the agents disagreed

- **Offer anything of a chat that is still open?** One reviewer said never, one said that this hides the worst days. Decision: its older test browsers yes, everything else only after 8 quiet hours.
- **Allow shells in a server's family?** The first plan said no. A reviewer started servers in six ordinary ways and showed that this hides most of them. Decision: yes, if each shell has only one child.
- **One quiet hour for a chat that has ended?** Rejected: apps end the program of a quiet chat and go on with it later.
- **Is it worth building?** On a normal day no, on four days in nine weeks clearly. It costs one line in the window.

## One cause to report

The two worst piles had one cause. (P) T3 Code hands the setting `__COMPAT_LAYER=DetectorsAppHealth` to what it starts. With it, a hidden Edge restarts itself, and the script that started it waits for or ends the wrong program. Without the setting, Edge ends with its script. A fix there would remove the largest case at its source.

## Later, not built

1. Unity `Library` and Godot `.godot` as build files. Test first what is lost.
2. Half-finished Git files. They need an own rule, because Git may still be writing them.
3. When a folder stays because a program uses it, name the leftover program.

## Known risks

- An agent can use several hidden browsers in turn, with short scripts and pauses of more than an hour. If a person stops an older one in between, that test has to run again.
- A server can be used by something that connects rarely, such as a phone or another project. The page shows its address.
- `node` can also run a bot or a small database that looks idle. The page says that what is only in memory is gone.
- Claude Code before 2.1.214 marks nothing, so nothing of it is offered.
- The marks and Claude Code's list of open chats are not promised by any app. If they change, ByteBroom offers less, not more. (G)
