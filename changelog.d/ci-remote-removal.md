---
section: behaviour-changes
---

- **Removed the deprecated `--ci` flag and `"ci"` user-configuration key.** Use `--remote` and `"remote"` instead. Existing configuration files that still set `"ci"` now fail with a message naming `"remote"`.
