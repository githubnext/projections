---
section: behaviour-changes
---

- **`rust-public-api` names the implementing type in the ID of an implementation for a reference, a `Box`, a `Pin` or a foreign type** (#972). `impl IntoIterator for &Limiter` was `rust:throttle::Limiter: IntoIterator`, the same ID as an `impl IntoIterator for Limiter`, so one of the two was lost; it is now `rust:throttle::Limiter: IntoIterator for &'a Limiter`, and `impl From<Limiter> for String` is `rust:throttle::Limiter: From<Limiter> for String`. Implementations by the type itself keep their IDs. Re-extract both sides of a comparison with this version; comparing against an extraction from an earlier version shows those implementations as removed and re-added.
