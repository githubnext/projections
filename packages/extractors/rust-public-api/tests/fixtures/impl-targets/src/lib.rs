//! Trait implementations between crate types, a blanket implementation and
//! implementations for foreign types, each naming `Router`. rustdoc lists each
//! under every crate type among its trait's arguments, as well as under the type
//! that implements it.

pub struct Router<S> {
    state: S,
}

pub struct Nested<S> {
    router: Router<S>,
}

impl<S> Router<S> {
    pub fn new(state: S) -> Self {
        Router { state }
    }
}

/// Implemented by `Nested`, not by `Router`.
impl<S> From<Router<S>> for Nested<S> {
    fn from(router: Router<S>) -> Self {
        Nested { router }
    }
}

pub trait Mount<T> {
    fn mount(&self, target: &T) -> bool;
}

/// A blanket implementation: every cloneable type mounts on a router.
impl<T: Clone, S> Mount<Router<S>> for T {
    fn mount(&self, target: &Router<S>) -> bool {
        let _ = &target.state;
        true
    }
}

/// Implemented by the foreign `String`.
impl<S> From<Router<S>> for String {
    fn from(_: Router<S>) -> Self {
        String::from("router")
    }
}

/// Implemented by a reference to `Router`.
impl<'a, S> IntoIterator for &'a Router<S> {
    type Item = &'a S;
    type IntoIter = std::option::IntoIter<&'a S>;

    fn into_iter(self) -> Self::IntoIter {
        Some(&self.state).into_iter()
    }
}

/// Implemented by `Box<Router>`, which is `Router`'s as `&Router` is.
impl<S> Mount<Nested<S>> for Box<Router<S>> {
    fn mount(&self, target: &Nested<S>) -> bool {
        let _ = (&self.state, &target.router.state);
        false
    }
}

impl<S> Nested<S> {
    pub fn router(&self) -> &Router<S> {
        &self.router
    }
}
