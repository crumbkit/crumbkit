//! Test hook stub.

use std::path::Path;

#[cfg(test)]
thread_local! {
    static HOOK: std::cell::RefCell<Option<Box<dyn FnMut(&Path)>>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn interrupt(hook: impl FnMut(&Path) + 'static) {
    HOOK.with(|slot| *slot.borrow_mut() = Some(Box::new(hook)));
}

pub(crate) fn before_write(_path: &Path) {
    #[cfg(test)]
    HOOK.with(|slot| {
        if let Some(hook) = slot.borrow_mut().as_mut() {
            hook(_path);
        }
    });
}
