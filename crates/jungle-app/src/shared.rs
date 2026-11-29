//! A shared value for the views.
//!
//! The views receive the game's state on every update. Most of the time nothing they
//! care about has changed, so state is handed out behind a pointer that is compared by
//! address: equal while the state is the same, different once it has been replaced.
use std::fmt;
use std::ops::Deref;
use std::rc::Rc;

pub struct Shared<T>(Rc<T>);

// Written out rather than derived, so that sharing needs nothing of the value inside.
impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}
impl<T> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl<T: fmt::Debug> fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl<T> Deref for Shared<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}
impl<T> Shared<T> {
    pub fn new(value: T) -> Self {
        Self(Rc::new(value))
    }
}
