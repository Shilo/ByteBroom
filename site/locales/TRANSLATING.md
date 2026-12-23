# Translating the showcase page

`en.json` is the source. After changing it: `npx whisper-i18n todo`, translate what it lists, `npx whisper-i18n apply <file>`. The steps and rules are in `node_modules/whisper-i18n/skills/whisper-translate/SKILL.md`.

## Audience and tone

Developers who use AI coding tools and meet ByteBroom for the first time. Calm, short, plain, with a little humor. Text about deletion must be exact: never make it sound safer or more reversible than the source does.

## What stays unchanged

ByteBroom, Git, GitHub, Windows, folder names such as `node_modules` and `.venv`. "AI" follows the language's usual form (IA in Spanish, Portuguese, and French; KI in German).

## Terms

Use the app's words for the same things. They are in `src/locales`: project copy, packages, Recycle Bin, "Gone for good", "Any age", "Look first".

`start.title` is the catchphrase. Translate its meaning: rubbish goes, space comes back.

The heap is a pile that a broom sweeps. `{page}`, `{folder}`, `{packages}`, `{copy}`, and `{block}` are sizes such as "85 MB".
