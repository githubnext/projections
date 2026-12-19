---
section: security
---

- **The CLI's headless browser sends no WebRTC traffic** (#NEW). No content security policy directive governs WebRTC, so a renderer drawing images or running `check` could send a STUN request from its frame. The CLI now starts Chrome with `--webrtc-ip-handling-policy=disable_non_proxied_udp`; it uses no proxy, so nothing is sent.
