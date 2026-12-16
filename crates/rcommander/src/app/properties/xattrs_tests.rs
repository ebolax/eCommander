use super::*;

#[test]
fn xattrs_ignore_old_dialog_and_unconfirmed_deletes() {
    let mut state = Section {
        visible: true,
        path: PathBuf::new(),
        request: Arc::new(()),
        snapshot: None,
        pending: None,
        busy: true,
        error: None,
    };
    state.update(Action::Finished(Arc::new(()), Err("old".into())));
    assert!(state.busy && state.error.is_none());
    state.update(Action::Finished(
        state.request.clone(),
        Err("current".into()),
    ));
    assert!(!state.busy);
    assert_eq!(state.error.as_deref(), Some("current"));
    assert!(state.update(Action::Delete(0)).is_none());
    state.pending = Some(1);
    assert!(state.update(Action::Delete(0)).is_none());
    state.update(Action::Back);
    assert!(!state.visible);
    assert_eq!(state.pending, None);
    assert!(state.update(Action::Open).is_some());
    assert!(state.visible && state.busy);
    assert!(state.error.is_none());
    state.update(Action::Back);
    assert!(!state.visible);
    assert_eq!(state.pending, None);
}
