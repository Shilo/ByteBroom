# Translating ByteBroom

`en.json` is the source. After changing it: `npx whisper-i18n todo`, translate what it lists, `npx whisper-i18n apply <file>`. The steps and rules are in `node_modules/whisper-i18n/skills/whisper-translate/SKILL.md`.

## Audience and tone

Developers who use AI coding tools, including people who are not Git experts. Calm, short, and plain. Text about deletion must be exact: never make it sound safer or more reversible than the source does.

## What stays unchanged

ByteBroom, Git, AI app names, file names such as `.env`, and units such as GB. "AI" follows the language's usual form (IA in Spanish, Portuguese, and French; KI in German).

## Terms

| Concept      | es             | zh-Hans | pt-BR     | ja           | de             | fr            | ko       | tr         | id         |
| ------------ | -------------- | ------- | --------- | ------------ | -------------- | ------------- | -------- | ---------- | ---------- |
| worktree     | worktree       | 工作树  | worktree  | ワークツリー | Worktree       | worktree      | 워크트리 | worktree   | worktree   |
| branch       | rama           | 分支    | branch    | ブランチ     | Branch         | branche       | 브랜치   | dal        | branch     |
| conversation | conversación   | 对话    | conversa  | 会話         | Unterhaltung   | conversation  | 대화     | konuşma    | percakapan |
| cache        | caché          | 缓存    | cache     | キャッシュ   | Cache          | cache         | 캐시     | önbellek   | cache      |
| item         | elemento       | 项      | item      | 件 (counter) | Element        | élément       | 항목     | öğe        | item       |
| delete       | eliminar       | 删除    | excluir   | 削除         | löschen        | supprimer     | 삭제     | silmek     | hapus      |

## Languages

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
