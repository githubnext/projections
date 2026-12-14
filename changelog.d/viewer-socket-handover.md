---
section: security
---

- **A viewer replaced with `--trust` keeps its port bound throughout** (#1040): when `projections view --trust` (or `projections view show --trust`) replaces a viewer running without trust, that viewer now hands its listening socket to the new one before it stops. Its port is never free, so no other local user can take it and catch the link's token from a tab that reloads or is restored meanwhile. Open pages keep their link, as before. If the handover fails, the old viewer is stopped and the new one starts at its port with a new token, so open pages need the new link (`projections view current`).
