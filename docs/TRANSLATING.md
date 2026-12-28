# Languages

The mod has 13 language tables. English is used unless you choose another language. Choosing a language has not been tried on a PS5.

To choose one, add a line to `/data/pandamart/phonemod.ini` on the console and start the mod again:

```ini
LARP_PANDAMART_LANG=es-MX
```

The tags are `de-DE`, `en-US`, `es-ES`, `es-MX`, `fr-FR`, `it-IT`, `ko-KR`, `pl-PL`, `pt-BR`, `pt-PT`, `ru-RU`, `zh-CN` and `zh-TW`. A tag the mod does not know gives English. `PHONEMOD_LANG` and `LARP_GAME_LANGUAGE` are read too; the first one set in the order `LARP_PANDAMART_LANG`, `PHONEMOD_LANG`, `LARP_GAME_LANGUAGE` counts.

Some lines stay in English, also in the PS5's menu. Whether the game's font can show letters outside plain English in the menu is not tested.

The log `/data/pandamart/ps5-panda-store.log` has a `phonemod: language` line that names the table in use.

## Translating a line

The built-in tables are in [crates/larp-i18n/lang](../crates/larp-i18n/lang). To change a few lines without a build, create `lang/<tag>.tsv` in the mod's folder (`/data/pandamart/lang/`), with the exact tag. This is not tried on a PS5 either. Save it as UTF-8, one English key and its translation on each line, separated by one tab. A line in `lang/es-MX.tsv` could be

```text
Buy	Comprar
```

- Keep numbered placeholders such as `{0}` and `{1}` as often as the original has them, in any order.
- Keep plural forms separated by `|`.
- A line that begins with `#` is a comment.
- Write `\n` for a line break.
- Files larger than 1 MiB and broken lines are ignored. If a key is there twice, the last good line wins.

The English text is the key: the mod translates it only when it shows it, so sorting, purchase checks and saved IDs do not change.
