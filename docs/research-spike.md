# ByteBroom research spike

December 22, 2026. Research only: no product code was written, and nothing on the test PC was cleaned up.

Two AI models (Claude Opus 5.6 and GPT 6.3 Astra) challenged the idea separately. They read the source of 14 related cleanup tools and of T3 Code, Codex, and OpenCode, and measured one heavy user's Windows 11 PC. "Measured" means on that PC, "tested" means on throwaway folders, and sizes are in GB as Windows shows them.

## Verdict

**Build it, but smaller and simpler than the original idea.**

- The original idea was a cleaner for stale AI chats, worktrees, and branches, with merge detection, backup refs, a deletion mode setting, and an adapter for each app.
- The better idea is one list that answers two questions: **what can I clean up right now, and what would I lose?**
- None of the tools reviewed covers T3 Code, Codex, Claude Code, and plain Git repositories on Windows. T3 Code's own worktree cleanup was fully on, and 24.5 GB of its worktrees remained.

## What the evidence changed

| The brief assumed | What we found |
|---|---|
| Old chats are the main waste | Packages and build files are: about 42 GB, against about 6 GB of Claude Code and Codex chats older than 30 days. |
| Age decides what is stale | Space piles up in days. AI folders still held 7.8 GB created on a single day, and about 2 GB per day on average. Age is a filter, never a limit. |
| Safe removal needs merge, squash, and pull request checks | Not if the branch stays. Then the only current work at risk is what Git does not have. |
| Removing a worktree breaks its chat | T3 Code recreates a missing worktree from the chat's branch (read in its source). |
| When unsure, protect it | The strictest rules allowed **0** of 74 worktrees to be removed. The rules below allow 41. |
| Read each app's database | T3 Code added 193 database migrations in 12 months. The first release reads no app database. |
| `git worktree remove` is safe without `--force` | Tested: it deleted an ignored `.env` file, a hidden edit, a nested project, and the only link to a commit, all without a warning. |
| Rust is needed for speed | Listing 1.25 million files took about 1.5 s in Rust and 2.6 to 5 s in Node. Speed is not the reason to choose Rust. |

## The product

One window in two halves. The left half never changes: how much can go, how old it has to be, what kinds there are, and one button at the bottom. The right half shows one thing at a time: a group, a search, the review, where the space went, programs, or settings. No dashboard. Programs left running have their own page, because memory is not disk space. So does "Where the space went", because it only shows.

```text
B ByteBroom                             | [ Find a project, copy, or branch ]    Scan again  (gear)  _ [] X
You can free up 6.2 GB                  | Extra project copies
(o) Over 30 days old             6.2 GB | Second copies of your projects (worktrees), mostly made by AI apps.
( ) Over 7 days old               21 GB | They go to the Recycle Bin   Their packages are deleted for good
( ) Any age                       58 GB | ---------------------------------------------------------------
[x] Packages and build files     3.7 GB | v [ ] paper-lantern      2 to look at first, 115 MB       1.4 GB
    Gone for good                       |     [ ] new-icons                                         287 MB
    3 not included, look first          |         161 MB of it is packages   Made by Claude Code
[ ] Extra project copies         2.4 GB |     [ ] export-pdf   Look first                           246 MB
    Recycle Bin, packages for good      |         2 new files were never saved in Git.
[ ] Temporary files              1.0 GB | > [ ] mossgarden                                          265 MB
[ ] Finished branches             13 kB | >     orbit-notes        Everything here has to stay
[ ] Downloads of your tools      7.8 GB |
    Gone for good                       |
[ ] Downloads                    1.9 GB |
    Recycle Bin                         |
[ ] Recycle Bin                  7.0 GB |
    Gone for good                       |
    Chats                       11.2 GB |
    ----------------------------------- |
    Where the space went     38 GB new  |
    Programs left running    8 programs |
Nothing is deleted until you confirm.   |
[ Review                       3.7 GB ] |
```

1. **Scan** starts on launch and only reads. The window says which folders were checked and which were skipped.
2. **Choose.** Nothing is ticked in advance. Tick a whole group, or open it and pick by project, largest first. The list filters by last change and starts with the safest choice: over 30 days old (default), over 7 days old, or any age. Each choice says how much it would free. Downloads and the Recycle Bin are listed too, but no number at the top counts them, because nobody can say that they are leftovers. Nor does it count downloads of tools, because that space fills up again, and they show at every age, because a tool in daily use keeps them new. Packages count as changed when anything in their project did, other packages and build files included, because they keep their old dates while somebody works in it or runs it every day.
3. **Review** lists every item, separates "freed now" from "freed when you empty the Recycle Bin", and says what happens. For example: "Delete these files for good? 12 projects will need to install or build again before they run. That usually needs internet. Anything you changed or added inside these folders is lost." No button has the focus when it opens, so a second Enter deletes nothing. Another tick or another age closes the review, so "Delete" only ever removes what the review showed.
4. **Done** shows free space before and after, and everything that was kept, with the reason.

The left half and the review say in words what a delete does to each kind. What a tick on a group left out is said right there, because it needs a look first. The whole row is the button. A double click counts once and selects no text, but dragging over text selects it. The size on a row is what a tick on it chooses. A search only finds: it changes no tick, and the button at the bottom says how many chosen items it hides. When nothing matches exactly it shows similar names, and those are ticked one by one.

Above the button is the free space of each built-in drive, as it is right now, with a thin bar for how full it is. The end of the full part has the accent color: that much can go there at the chosen age, and the size beside that age has the same color. The window asks every 2 seconds, but not while it is minimized. A disk that sleeps, as far as Windows tells, is not asked and keeps its last number. A drive with less than 10% and less than 50 GB free is called almost full.

The window draws its own title bar, so that search, settings, and the window buttons share one line, as in other Windows 11 apps. A narrow window shows one half at a time.

**Where the space went** answers what the groups cannot: why the drive fills up. It lists the places with the most new files of the last 7 days and the biggest places, at most 10 of each and none below 1 GB. A place is a project, an app, or a folder that a person knows. No file is in two of them. A row opens to show its biggest parts, how much of it can go, and a search for that at any age. New means that the file arrived in these days and is still there, so the page never says that the drive grew by that much, or that something new is not needed. It ignores the age that is chosen, ticks nothing, and keeps no history. The disks of Docker, of Linux in Windows, and the phones of the Android emulator say how to make them smaller in their own app, and have no button that opens their folder, because deleting them there loses everything.

**Scratch folders**, under **Where the space went**, checks one local folder at a time after the person enters its path. It shows the total and immediate subfolders with their size, last change, and Git markers. It reads file details, skips links, and shows when it could not count everything. Git markers show where Git data might be. They do not mean that work is saved elsewhere. These rows never enter the cleanup list, its totals, or AI review.

Use everyday words. Say "project copy" and name "worktrees" in the row of that group, because people look for that word. The search knows it too. Never say stale, orphan, prune, or detached.

## Deletion rules

There is no deletion mode setting. The kind of item decides.

| Item | It can be cleaned when | What happens |
|---|---|---|
| **Packages and build files** | Git ignores the folder, no file in it is tracked, its name is well known (`node_modules`, `target`, and for Flutter `build` and `.dart_tool`), its project file is beside it (`package.json`, `Cargo.toml`, `pubspec.yaml`), or it is the `Library` of a Unity project (`Assets` and `ProjectSettings` are beside it, and Unity's `ArtifactDB` is in it), it is no .NET `bin` folder, because programs keep their data there, it is no part of a finished program (inside another `node_modules`, or inside `resources/app` of an Electron app), which would stop working, it contains no Git project, and no link from elsewhere leads into it or to a folder around it, such as the whole project | Deleted for good. The Recycle Bin would free no space. A build folder with finished releases (installers such as `.msi`, `.apk`, and `.aab` that are no debug builds, `outputs/mapping`, also in the `Library` of Unity, `runner/Release`, `release/bundle`) or with the database of a Flutter app in development, or a Python environment with something in it that no Python tool put there, waits under "Look first" and is ticked one by one. |
| **Project copy** | No uncommitted or hidden edits, no commit that is on no branch (also none that only the copy's own history log remembers), no paused merge or rebase, no submodule or nested project, not locked, not the main folder | Its packages are deleted for good. The rest moves to the Recycle Bin whole, with extra files such as `.env`. Git only forgets the copy afterwards, with `git worktree remove` and never with `--force`. The branch stays. A copy with new files that were never added to Git, or with packages to look at first, waits under "Look first" and is ticked one by one. |
| **Temporary file** | It is in a known AI app temp folder, neither is inside nor contains a Git project, and the chat it belongs to wrote nothing in the last 10 minutes | Moved to the Recycle Bin |
| **Left in TEMP by other programs** | It is directly in the TEMP folder, which is called `Temp` or `tmp`, nothing in it changed or arrived for 2 days, no installer waits for it (Windows lists what it moves at the next start), and it neither is inside nor contains a Git project | Moved to the Recycle Bin. Copies of the Visual Studio installer and what Flutter and Microsoft Edge leave can be ticked together. What nobody knows is listed from 100 MB on, waits under "Look first", and is ticked one by one. |
| **Download of a tool** | It is npm's `_cacache`, a `caches\<version>` or `gradle-<version>` of Gradle, or a package that NuGet says it got from nuget.org, in the folder where the tool puts it by default, under the exact name and with the parts that the tool gives it, no Git project is in it (npm's own clones in `tmp\git-clone*` do not count), no link from elsewhere leads into it, and nothing in it changed in the last 10 minutes. Not a program that a project got through NuGet, because only `dotnet tool restore` gets it again | Deleted for good, after it got another name, so that no tool finds a half of it |
| **Finished branch** | All its commits are in the main branch, no project copy uses it, and it is not called `main`, `master`, `develop`, or `trunk` | `git branch -d`. If Git refuses, it stays. |
| **Data of a test browser** | It is in the TEMP folder, has the name that test tools give it or the shape of browser data, no program uses it, and nothing in it changed in the last 10 minutes | Moved to the Recycle Bin, as a temporary file |
| **Download** | It is directly in the person's Downloads folder, takes space, and neither is inside nor contains a Git project (one that is the whole home folder does not count). Not if that folder is on another computer, in OneDrive, on a whole drive, or around the home folder. Links, hidden files, and files that are only online are not listed, and a folder with such a file in it stays | Moved to the Recycle Bin, under its own name. Only installers and programs can be ticked together, because they can usually be downloaded again. Everything else, archives too, waits under "Look first" and is ticked one by one. |
| **In the Recycle Bin** | Windows shows it in the bin of this person, on a built-in drive, and its note is complete. Its age counts from the day it was deleted | Deleted for good, both the thing and the note that Windows keeps about it. What holds a Git project waits under "Look first" and is ticked one by one, also copies that ByteBroom itself moved there. |
| **Program left running** | It is a test browser or a server that a chat started, and nobody uses it by every sign we have. The chat of a server, or of a browser that was not started hidden, was quiet for 8 hours. A browser with an open window waits under "Look first". The rules are in [system-cleanup-research.md](system-cleanup-research.md) | Stopped. No file is deleted. |
| **Chat** | See release 2 | The app's own delete command, or the Recycle Bin |

For every item, right before deleting:

- Check it again. Skip it if anything changed since the scan (not for downloads of tools, which change all day), or if a file in it (for packages: anywhere in their project) changed in the last few minutes, because an agent may be working there.
- A file is as new as the later of two dates: when it last changed, and when it arrived in its folder. Copied and unzipped files keep an old date. Windows does not tell when a file was moved from another folder of the same drive, so a moved one can look older than it should.
- Never follow links.
- Look for a program or library that runs from the folder (`.exe`, `.dll`, `.node`, `.pyd`). Windows renames the folder of a running program without a word.
- Never contact another computer, also during a scan. A project whose Git files, settings, or links lead to one, or whose settings include other files, counts as not checked and stays.
- Names from the disk are never trusted: hidden characters show as a mark, and no name can start a program or add a line to the question for AI.
- Rename the folder. Tested: Windows refuses while a program has a file open inside. Without this check, Git deleted half of a busy copy and then forgot it existed. Only downloads keep their name all the time, so that Windows can restore them as they were. Windows does not recycle one that is open, unless the program that has it open allows that.
- Measure it again under its new name, where no program expects it. Packages keep their name, because Git ignores them only under that name.
- Check that the Recycle Bin has room. When it is full, Windows deletes the oldest things in it for good. What was chosen in the bin goes first, because that makes room. Something that is too big even for an empty bin stays, and nobody is told to make room for it.
- If something cannot be checked, keep it and show why.

A copy that has to stay can still have its packages and build files cleaned. That is where most of its size is.

## Scope

| Release | Contents |
|---|---|
| **1** | Scan, packages and build files, project copies, temporary files, finished branches, downloads of tools, Downloads, the Recycle Bin, a page that shows where the space went, and programs left running: test browsers and servers that a chat started, never system programs or normal apps. Any Git repository plus the T3 Code, Codex, and Claude Code folders. A "Copy question for AI" button and a second opinion from an AI app. Windows, in 10 languages. |
| **2** | Chats by project, at any age: Claude Code files and `codex delete`. T3 Code and OpenCode chats show their size and open the app, because deleting a chat does not shrink their databases. |
| **3, if wanted** | macOS and Linux. |

Chats wait for release 2 for one reason: T3 Code started 69% of the Claude Code chats and 34% of the Codex chats on this PC. Deleting one may stop its T3 Code chat from continuing, and that must be tested first.

What is still to build, in order, is in [TODO.md](../TODO.md).

Downloads is the only personal folder that ByteBroom lists, and it stays the only one.

Programs left running came forward from release 3, because they can stop work at once. Release 1 finds two exact kinds, not everything "linked to a project or an AI app": such a link does not show that something is unneeded. A log of 9 weeks and a look at a busy PC replaced the planned read-only test on real workdays. The reasons are in [system-cleanup-research.md](system-cleanup-research.md).

**Never:** general CPU, GPU, or RAM optimizing, automatic cleaning, editing app databases, forced removal, squash or pull request detection, backup refs, quarantine folders, treemaps, plugins, accounts, telemetry.

## Technical stack

**Recommendation: Tauri 2, with a small Rust core and a plain TypeScript and HTML interface.** Both models support this.

- **A web page alone cannot do it.** Browsers cannot find app folders by themselves, run Git, or use the Recycle Bin.
- **Why Tauri:** one codebase for Windows, macOS, and Linux, a small installer, an app you double-click, and `whisper-i18n` works as it is.
- **Why not the others:** Electron ships a whole browser. Avalonia and Flutter would not reuse the web interface or the translation setup. A Node program with a local web page is the runner-up: quicker to build and nothing to sign, but it needs Node and opens a local server that can delete files.
- **Dependencies:** `tauri`, `serde`, `windows` (the version Tauri already brings), and the Git already installed. No database, Git, or scanning library.
- **Cost to plan for:** unsigned Windows apps show a warning on first run. Signing costs about $10 a month, and Apple charges $99 a year.

## AI

- **AI never decides what is safe and never deletes.** Fixed rules do that better, faster, and for free.
- **AI is useful for one question:** "What is this unfinished work, and do I still need it?" Someone who is not a Git expert cannot answer that from a file list.
- **Simplest version, in release 1:** kept copies get a "Copy question for AI" button. It copies a ready-made, read-only question with the folder path, to paste into any AI app. It copies no file contents and needs no key or sign-in. It works with any AI that can open folders on the PC, such as Claude Code, Codex, or T3 Code.
- **A second opinion before deleting,** because the owner wants that comfort. The review offers it with one small button, but nobody has to use it, and what will be deleted stays in view. "Ask Claude Code" or "Ask Codex" runs that app, with the person's own plan, over the chosen items. It answers with items to look at again, to keep one by one or all at once. It can never add an item or delete one. While the person reads further down, a link beside "Delete" says that an answer came. Going back does not lose it, a new scan does.
  - **Quick review,** the default: it gets names, sizes, dates, and up to 20 file names per item. Never a path or what is in a file.
  - **Full review,** which a person has to choose each time ByteBroom runs, because the owner wants a review that understands the files. It also gets what a delete would lose: for project copies the files that are not in Git and how they differ from the main project, the last commit messages, and the names of the files these changed; for Claude Code's scratch folders the files in them. Up to 30 files per item, notes first, and the first 4,000 characters of each. It gives a reason for every copy and temporary item, also for those that can go.
  - What a full review leaves out: files that may hold a password or key, by their name or by what is in them, chats and folders of AI apps, logs of T3 Code, and data of browsers. The check knows how people write passwords in notes, settings, and code in all 10 languages. It would rather hold back a harmless file (17 of 600 ordinary ones in a test), but it can miss one, and the page says so. A file that is left out counts as a reason to look again. Files that the main project has too are only counted, because nothing of them is lost.
  - What is listed under Downloads and the Recycle Bin is never sent, not even its name, because it can be anything that a person has. The page says so.
  - Both reviews take the name of the person out of names and paths, and a name that looks like a key is not sent.
  - A list of more than 300,000 characters is asked about in parts. The page says before the button is pressed what gets sent and that it goes online, and afterwards how many files were read and how many were not. The texts of all parts together stay near 900,000 characters: with more items, less of each is read. Thousands of items can take more, because each is at least named. If a part fails, the others still count, and the page says that not everything was looked at.
  - It runs without tools, because a folder name can hold orders for an AI. Claude Code has a switch for that. Codex keeps the names of a few tools, so what runs them is switched off, and ByteBroom ends it at the first step that is not talk. Tested: both could not read a file when told to, and both ignored a text file that told them to call everything fine.
  - It leaves no chat on the disk, ends with ByteBroom, and has 3 minutes, or 6 for a full review. An app that does not know a switch stops with an error instead of getting more rights.
  - **API keys,** for people without one of the two apps, and because the owner asked for them: Claude, OpenAI, and DeepSeek. Same question, same answer, billed by the service. A request has no tools, so there is nothing to switch off.
    - Windows keeps the keys in its Credential Manager, encrypted for this person. A key never gets into a file, a log, a command line, or back to the window. Debug builds keep theirs apart.
    - The `curl.exe` of Windows sends the request, with everything on its input. So ByteBroom needs no network library, and stopping works as with the apps. It follows no redirect.
    - The models are fixed: Claude Opus 5.6, GPT-6.2 Sol, and DeepSeek Flash. A choice of models would be a setting that most people cannot judge.

## New versions

ByteBroom deletes files, so people must hear about a version that fixes a safety bug. When it starts, it asks GitHub for the newest version, and a dot on the settings button says so if there is one.

- **It only tells.** The settings page names the version, and its button opens the download page in the browser. Updates that install themselves would need a secret signing key and much more trust.
- **No setting.** It asks at most once a day and remembers the answer, so a second start still shows the dot. Without any answer, the next start tries again.
- **It sends nothing** about the person, the PC, or the files, not even its own version. GitHub sees the IP address, as every website does.
- **The answer is not trusted.** Only three plain numbers count, and the page that opens is fixed. An error is only logged.
- **It never gets in the way.** Nothing moves when the dot appears. A screen reader says it after the result of the scan and does not interrupt.
- It uses the same `curl.exe` as the AI review. The window itself still cannot go online.

## Where the reviewers disagreed

| Question | Positions | Decision |
|---|---|---|
| Is the plan safe? | GPT rejected the first draft, then approved this version with small changes, which are included. | Deletion rules rewritten and tested on throwaway folders. |
| Build at all? | One said use the apps' own cleanup first. One said run a 10-person read-only trial first. | Build release 1. The worktree cleanup was already on and left most of the space. |
| Tick safe items in advance? | Claude: yes. GPT: no. | No. The biggest win is one click anyway. |
| Can packages and build files be deleted? | GPT: only with proof that each folder can be rebuilt. | Yes, with the checks above. That proof is not practical, and it would leave nothing to clean. None of the 1,772 such folders measured contained a `.git` folder. |
| Copies with extra files? | GPT: always keep. | Let the user decide after seeing the files, which go to the Recycle Bin. 36 of the 41 removable copies have some. |
| Deletion engine? | GPT: first a journal and holding folder, later no renaming at all. | Check again, test by renaming, delete. |

## Known risks

- A package edited by hand, a script saved deeper inside a Python environment, or a file saved by hand inside a build folder, would be lost. The review step says so.
- A program could start using a folder in the moment between the last check and the delete.
- If something runs `git worktree prune` in the second in which a copy is set aside, and the copy then has to stay, Git no longer knows the copy. No file is lost.
- If the PC turns off while a `Library` of Unity goes, Unity can find a half of it. Deleting the rest in a new scan helps.
- A company can run its own server for Gradle that uses the same names. A version from there looks like any other, and can be gone if that server is.
- Links between projects are only looked for by a walk over all drives: in a scan, and before a cleanup when the scan is older than 30 minutes. A link made after that can break when its packages go, and installing again fixes that.
- Commits a user undid, which only Git's own history log remembers, can disappear when a finished branch is deleted.
- Commits that a rebase itself made and then replaced do not keep a copy. The commits they were made from do, unless a branch or its log has them. If somebody solved a conflict and then gave up that rebase, that solution is lost.
- The Recycle Bin has a size limit, and its files still use space until it is emptied. ByteBroom must never fall back to deleting for good.
- What is deleted from the Recycle Bin cannot come back, and ByteBroom cannot know what a photo or letter in it is worth. A person ticks it, and the review names it with its old place.
- Only OneDrive is known as a cloud folder. If Downloads is kept in Dropbox, iCloud, or Google Drive, a move to the Recycle Bin also removes the file from other devices.
- The notes in the Recycle Bin are not documented. A new version of Windows could write them in another way, and then ByteBroom lists nothing there.
- **Test before building release 2:** deleting a chat that T3 Code started.
- Stop or shrink the project if T3 Code and Codex start cleaning build files themselves.

## Owner decisions, December 22, 2026

1. **Scope:** clean normal projects as well as copies made by AI apps. A person approves every cleanup, with no exceptions, not even for caches.
2. **Stack:** Tauri 2, as recommended.
3. **Deletion:** the kind of item decides, with no setting, as recommended.
4. **Screen:** first a single list, then the two halves above. The owner found the single page too much like a website, with its language, terms, and version at the end. Three AI models drew mock-ups in eight rounds, and the owner chose the one with the review as a page, the button at the bottom left, and "Nothing is deleted until you confirm." above it. The violet of the logo stayed.
5. **Stale processes:** added as release 3, after chats. Nothing is ticked in advance, and each one is checked again before it is stopped. The same day the owner opened this decision again, and the research moved it into release 1.

## What building the scan changed

December 22, 2026. The scan-only version follows the plan above, with these differences:

- **The headline leaves out chats.** Nothing can make them again, so their size is shown beside it. On the test PC: 57 GB, and 16 GB of chats.
- **A project copy also stays when another folder links into it.** Removing one would have broken its main project.
- **Copies are named after their branch**, because apps give the folders random names.
- **Sizes can be about 2% too high.** Some files have two names on disk and count twice. Checking for that would mean opening about a million files.
- **New files are the owner's own choice.** 19 of 41 removable copies hold new files that nobody ever added to Git, 1,034 in total. The reviewers wanted to keep such copies always. The owner wants to decide, so they wait under "Look first", no group or project box ticks them, and the review names them again.

## What building the cleaning changed

- **Git never deletes a copy.** It deleted a `.env` that appeared after the check, without a warning. So the whole folder goes to the Recycle Bin, and Git only forgets it.
- **ByteBroom asks Windows to recycle and nothing else.** The usual way of deleting on Windows removes files for good when they do not fit in the bin, and the `trash` library does not check the bin's size.
- **A folder in the Recycle Bin is called `name (ByteBroom)`.** Restoring it puts it beside the old place, so it can never replace something newer. Git no longer knows a restored copy, but all its files are there.
- **A project is judged once, and each of its package folders is checked again right before it goes.** That check measures the folder and asks Git whether it is still ignored. Judging the whole project for every folder took half a second, or 15 minutes for 1,700 folders.
- **A copy never takes packages along that nobody chose.** Packages are items of their own. If new ones appear after the scan, the copy stays.
- **A list never expires.** Before, one older than 30 minutes could not be cleaned, and a person who came back after hours lost what they had ticked. Now the window says how old the list is, and a cleanup looks for new links between projects by itself before it deletes packages or copies. Everything else is checked right before each item goes anyway. Packages stay when anything in their project changed after the scan. Ticks do not survive a new scan, because they could then stand for something that nobody saw.

## What the second round of reviews changed

December 22, 2026. Four reviewers attacked the finished cleaning (lost work, security, accessibility, everyday use), three designs competed, and a second model challenged every result. What held up was reproduced with a test first.

- **The safest age comes first.** All three choices show their size at once, so nobody takes the 30-day number for everything there is.
- **Some build folders hold more than build files.** Finished installers, a mapping file that a published app needs, a script inside a Python environment. They wait under "Look first". On the test PC that is 25 GB, most of it in a few `target` folders.
- **A running program does not stop Windows from renaming its folder.** ByteBroom now looks for programs that run from it.
- **A new file can carry an old date.** The later of its two dates counts.
- **A project folder can point to another computer.** Git would follow that during a scan, so such projects are left alone.
- **A path with a comma could make "Open folder" start a program.** It is quoted now, and Git is only started from its full path.
- **Not taken:** keeping whole `target` folders because of one installer, a tree or grid for screen readers (rows there may not hold a checkbox and buttons), and showing the biggest project under each group.
- **Later:** old Gradle versions, and the npm, NuGet, and pnpm caches. All but pnpm came on [December 25](#where-the-space-goes-december-25-2026).

## Owner decisions, December 25, 2026

The owner asked for two more places, and for two AI models (Claude Opus 5.6 and GPT 6.3 Astra) to challenge both ideas before they were built.

1. **The Recycle Bin is one more group in the list.** The first idea was a page of its own in the left half. A group needs no new screen and gets ages, search, ticks, and the review for free.
   - It lists single things with their old names and places, not one button for the whole bin. A person who empties all of it at once cannot see what else is in there.
   - ByteBroom reads the notes of Windows itself and shows what Windows shows, except deleted links, which take no space. On the test PC, 746 of 750 notes had nothing left to them. It also found about 0.9 GB in the bin's folder that Windows does not list, and leaves that alone.
   - After each cleanup the group is read again, so what just went there can go for good without a new scan.
2. **Downloads is a group of its own,** not a part of the temporary files. No AI app made those files, and nothing shows that they are not needed any more.
   - They only go to the Recycle Bin, never away for good.
   - One reviewer wanted three headings that can be ticked, the other wanted every file ticked one by one. The result: installers and programs can be ticked together, everything else needs a look first. Archives were in the first part too, until the review of the finished code: a zip with photos or tax papers can be the only copy, and a month later one tick on the Recycle Bin would have deleted it for good.
3. **Neither counts in the headline,** and no AI hears of what is in them.

## Where the space goes, December 25, 2026

The owner's drive kept filling up although the list was clean. A look at the whole PC found most of it in places that ByteBroom did not show. The owner approved four additions. Claude Opus 5.6 and GPT 6.3 Astra challenged them before and after they were built.

1. **"Where the space went" is a page of its own** and not a group, because nothing on it can be ticked. The scan reads every folder anyway, so it costs no second walk. On the test PC: 152 GB of new files in 7 days, most of it build files, test copies, and TEMP.
   - Counting by the date when a file arrived needs no history, and works at the first scan. Saved sizes of earlier scans would tell real growth, but that is a file that has to be kept, and it says nothing for a week.
   - Treemaps stay out. A list of 10 names says the same in less space.
   - No advice names a command, a reset, or a way to shrink a virtual disk. Those can delete databases.
2. **Downloads of tools are deleted directly and not with the tool's command.** The command of npm (`npm cache clean --force`) removes the same folder without asking whether something uses it, and Gradle has none.
   - NuGet's own files say where a package came from. Only nuget.org counts, because nothing is ever deleted there. A package from a company or a folder can be the only copy.
   - **Left out:** browsers of Playwright (their folder also holds browser profiles with sign-ins, and a new version removes old ones), npm's `_npx` (programs run from it), Gradle's `modules-2` (a server it came from can be gone), everything else in `.gradle` (settings there can hold passwords), and Cargo (small).
   - **Later:** uv and pnpm. Projects share their files, so deleting the folder frees little, and only their own command knows what is not needed.
3. **More of TEMP.** The largest known part on the test PC was 25 copies of the Visual Studio installer. A task of Windows starts it every 3 hours, and each time it leaves 177 MB. Windows deletes what is a week old by itself, but not all of it.
4. **`Library` of Unity,** which stayed out until then because its `PackageCache` could hold a package that somebody edited. Unity [makes the folder again](https://docs.unity3d.com/Manual/default-directories.html), and [does not support edits in that cache](https://docs.unity3d.com/6000.2/Documentation/Manual/upm-embed.html). So the risk is the same as with `node_modules`, and the review names it. Projects of Unity 4 lose work without that folder, but they have no `ArtifactDB`. Godot's `.godot` stays out, because it holds passwords for exports.

No AI hears of downloads of tools, because there is nothing to say about them.

## Main sources

- T3 Code: [cleanup rules](https://github.com/pingdotgg/t3code/blob/main/apps/server/src/storageCleanup.ts), [worktree recovery](https://github.com/pingdotgg/t3code/blob/main/apps/server/src/workspace/restoreMissingWorktree.ts)
- Codex: [chat deletion](https://github.com/openai/codex/blob/main/codex-rs/thread-store/src/local/delete_thread.rs), [worktrees](https://learn.chatgpt.com/docs/environments/git-worktrees)
- Claude Code: [what it stores and for how long](https://code.claude.com/docs/en/claude-directory)
- Closest tools: [Yardmaster](https://github.com/bartan34/yardmaster), [Sweepy](https://github.com/ankit-aglawe/sweepy), [Who Ate My Disk](https://github.com/HydrogenB/who-ate-my-disk), [CleanerX](https://github.com/BeaCox/CleanerX), [lopper](https://github.com/shinokamix/lopper)
- Lessons from other cleaners: [npkill followed links and deleted source code](https://github.com/voidcosmos/npkill/issues/81), [users asked Mole for an undo](https://github.com/tw93/Mole/issues/723)
- User demand: [140 GB of Cursor worktrees](https://forum.cursor.com/t/windows-request-to-disable-automatic-worktree-creation-critical-disk-space-issue/146189), [large T3 Code databases](https://github.com/pingdotgg/t3code/issues/28903)
- Downloads of tools: [npm cache](https://github.com/npm/cli/blob/latest/lib/commands/cache.js), [Gradle folders](https://docs.gradle.org/current/userguide/directory_layout.html), [NuGet folders](https://learn.microsoft.com/en-us/nuget/consume-packages/managing-the-global-packages-and-cache-folders), [what nuget.org deletes](https://learn.microsoft.com/en-us/nuget/nuget-org/policies/deleting-packages), [uv cache](https://docs.astral.sh/uv/concepts/cache/), [pnpm store](https://pnpm.io/cli/store)
- Browser limits: [directory picker](https://developer.mozilla.org/en-US/docs/Web/API/Window/showDirectoryPicker). Signing: [Azure](https://learn.microsoft.com/en-us/azure/artifact-signing/how-to-change-sku), [Apple](https://developer.apple.com/programs/whats-included/)

Limits: one PC, one user. Closed-source apps (Claude Desktop, Codex Desktop, Cursor) were checked through documentation and folder sizes only. Reading a live app database can update small helper files beside it even in read-only mode, which is one more reason release 1 avoids them.
