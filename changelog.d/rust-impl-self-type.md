---
section: fixes
---

- **`rust-public-api` lists a trait implementation once, under the type that implements it** (#PR). rustdoc lists an implementation under every crate type among its trait's arguments as well as under its implementing type, and the extractor attributed each copy to the type it was listed under: `impl<S> From<Router<S>> for Nested<S>` also appeared as `Router: From<Router<S>>`, as if `Router` implemented it, and a crate's own blanket implementation such as `impl<T: Clone> Mount<Router> for T` appeared as `Router: Mount<Router>`. Each implementation now appears once, under its implementing type, and blanket implementations are left out as documented. See [Rust public API](docs/builtins/extractors/rust-public-api.md).
