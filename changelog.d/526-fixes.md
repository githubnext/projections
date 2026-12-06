---
section: fixes
---

- **`npm run tools` errors print their hint** (#526). An error that stopped a `tools` command printed only its code, message and whether it can be retried, so the fix it carried never reached the person: `tools install --project` stopping at a renderer still on the SDK's former name named the rename but not the one-line `npm pkg delete` fix or the import rewrite. Every `tools` command's errors now print their hint, as `Hint:` in text and as `hint` in JSON, through the command line framework it is built on, incur, updated to 0.11.
