# Translating ByteBroom

`en.json` is the source. After changing it: `npx whisper-i18n todo`, translate what it lists, `npx whisper-i18n apply <file>`. The steps and rules are in `node_modules/whisper-i18n/skills/whisper-translate/SKILL.md`.

## Audience and tone

Developers who use AI coding tools, including people who are not Git experts. Calm, short, and plain. Text about deletion must be exact: never make it sound safer or more reversible than the source does.

## What stays unchanged

ByteBroom, Git, AI app names, file names such as `.env`, and units such as GB. "AI" follows the language's usual form (IA in Spanish, Portuguese, and French; KI in German).

## Languages

Release 1 is English only. Create the other files with `apply` when languages are added.

| File           | Language              | Notes |
| -------------- | --------------------- | ----- |
| `en.json`      | English (source)      |       |
| `es.json`      | Spanish               |       |
| `zh-Hans.json` | Chinese, Simplified   |       |
| `pt-BR.json`   | Portuguese, Brazil    |       |
| `ja.json`      | Japanese              |       |
| `de.json`      | German                |       |
| `fr.json`      | French                |       |
| `ko.json`      | Korean                |       |
| `tr.json`      | Turkish               |       |
| `id.json`      | Indonesian            |       |
