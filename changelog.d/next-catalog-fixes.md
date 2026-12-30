---
section: fixes
---

- **Definition catalogs: locale names and in-place edits** (#1903). A catalog may be named by a locale tag with an extension or a private use (`messages/ar-u-nu-latn.json`), as `Intl.Locale` takes it; one named by a deprecated language code (`iw.json`, `in.json`, `art-lojban.json`) makes the definition invalid with the tag to use instead (`he.json`), so it never silently merges with its twin; a repeated variant (`en-1996-1996`) is refused by the schema as by the CLI; a symlinked catalog Git lists as a special entry, as on Windows, is reported as invalid rather than left unread; and a host that edits a definition's catalogs in place and updates sees the new words in the frame and the summary bar.
