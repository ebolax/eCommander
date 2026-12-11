use super::*;
fn key(path: &str, subtree: bool) -> Key {
    Key {
        backend: BackendId::Memory(1),
        parts: crate::queue::fold(&normalized(Path::new(path)), true),
        subtree,
    }
}
#[test]
fn fifo_only_blocks_overlapping_destinations_and_drop_releases_every_ticket() {
    let writes = Arc::new(TargetWrites::default());
    let first = writes.register(key("/out/a", false), Control::default(), None);
    assert!(first.try_enter());
    let second = writes.register(key("/out/a", false), Control::default(), None);
    let third = writes.register(key("/out/a", false), Control::default(), None);
    assert!(!second.try_enter());
    assert!(!third.try_enter());
    let independent = writes.register(key("/out/b", false), Control::default(), None);
    assert!(independent.try_enter());
    drop(first);
    assert!(!third.try_enter());
    assert!(second.try_enter());
    drop(second);
    assert!(third.try_enter());
    drop(third);
    drop(independent);
    let held = writes.held.lock_or_recover("test");
    assert!(held.active.is_empty() && held.waiting.is_empty());
}
#[test]
fn paused_or_cancelled_waiters_do_not_hold_up_later_writers() {
    for cancel in [false, true] {
        let writes = Arc::new(TargetWrites::default());
        let control = Control::default();
        let older = writes.register(key("/out/a", false), control.clone(), None);
        if cancel {
            control.cancel();
        } else {
            control.pause();
        }
        assert!(!older.try_enter());
        let later = writes.register(key("/out/a", false), Control::default(), None);
        assert!(later.try_enter());
    }
}
#[test]
fn subtree_leases_protect_descendants_but_not_siblings_or_other_backends() {
    let writes = Arc::new(TargetWrites::default());
    let tree = writes.register(key("/out/tree", true), Control::default(), None);
    assert!(tree.try_enter());
    let child = writes.register(
        key("/out/tree/./sub/../file", false),
        Control::default(),
        None,
    );
    assert!(!child.try_enter());
    let sibling = writes.register(key("/out/trees/file", false), Control::default(), None);
    assert!(sibling.try_enter());
    let mut remote = key("/out/tree/file", false);
    remote.backend = BackendId::Memory(2);
    assert!(
        writes
            .register(remote, Control::default(), None)
            .try_enter()
    );
    drop(tree);
    assert!(child.try_enter());
}

#[test]
fn nested_rename_can_finish_before_a_subtree_waiting_on_its_original_file() {
    let writes = Arc::new(TargetWrites::default());
    let original = writes.register(key("/out/a", false), Control::default(), Some(1));
    assert!(original.try_enter());
    let subtree = writes.register(key("/out", true), Control::default(), Some(2));
    assert!(!subtree.try_enter());
    let aside = writes.register(key("/out/a (2)", false), Control::default(), Some(1));
    assert!(
        aside.try_enter(),
        "subtree must not block the writer that holds it back"
    );
    assert!(!subtree.try_enter());
    drop(aside);
    drop(original);
    assert!(subtree.try_enter());
}
