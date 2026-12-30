---
section: kit
---

- **`:kit:list` says code and joins paths, and messages carry code** (#1903). `:kit:list` takes `item=code`, which says each item as code, and `separator=|…|`, which joins the items with that literal instead of the language's words, as a path does (`{$path :kit:list item=code separator=| → |}`). `{#code}…{/code}` markup in a message, and each item of an `item=code` list, is a `code` piece in `formatMessageParts`, and `formatMessage` with `{code: 'markdown'}` says it as a Markdown code span. Without the option, `formatMessage` says code as its text, as before.
