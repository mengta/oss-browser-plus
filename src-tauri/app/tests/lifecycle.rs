use std::cell::RefCell;

use app::lifecycle::{focus, FocusTarget};

struct FakeTarget {
    calls: RefCell<Vec<&'static str>>,
    fail_at: Option<&'static str>,
}

impl FakeTarget {
    fn new(fail_at: Option<&'static str>) -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            fail_at,
        }
    }

    fn record(&self, step: &'static str) -> bool {
        self.calls.borrow_mut().push(step);
        self.fail_at != Some(step)
    }
}

impl FocusTarget for FakeTarget {
    fn unminimize(&self) -> bool {
        self.record("unminimize")
    }

    fn show(&self) -> bool {
        self.record("show")
    }

    fn set_focus(&self) -> bool {
        self.record("set_focus")
    }
}

#[test]
fn second_instance_restores_and_focuses_window() {
    let target = FakeTarget::new(None);
    assert!(focus(&target));
    assert_eq!(
        *target.calls.borrow(),
        vec!["unminimize", "show", "set_focus"]
    );
}

#[test]
fn second_instance_reports_failure_without_skipping_steps() {
    let hidden = FakeTarget::new(Some("show"));
    assert!(!focus(&hidden));
    assert_eq!(*hidden.calls.borrow(), vec!["unminimize", "show"]);

    let unfocused = FakeTarget::new(Some("set_focus"));
    assert!(!focus(&unfocused));
    assert_eq!(
        *unfocused.calls.borrow(),
        vec!["unminimize", "show", "set_focus"]
    );
}
