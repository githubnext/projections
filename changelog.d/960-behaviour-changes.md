---
section: behaviour-changes
---

- **`ValueChange` shows long values whole by default** (#960). Its `limit` default changed from 48 characters to `false`: a changed value longer than 48 characters now wraps between its words, its card or row growing to hold it, instead of ending in an ellipsis. Where two values differ only inside one word longer than 48 characters, both show from just before the difference. To keep the old cut in a row held to one line, pass `limit={valueChangeLimit}`.
