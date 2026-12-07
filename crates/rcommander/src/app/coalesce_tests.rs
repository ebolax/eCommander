use super::*;

fn job(commands: Vec<Command>) -> Job {
    Job {
        panel: PanelId::Left,
        commands,
    }
}
fn refresh(panel: PanelId) -> Command {
    Command::Refresh { panel: Some(panel) }
}

#[test]
fn adjacent_refresh_jobs_read_each_explicit_panel_once() {
    let mut waiting = VecDeque::new();
    push(
        &mut waiting,
        job(vec![refresh(PanelId::Left), refresh(PanelId::Right)]),
    );
    push(
        &mut waiting,
        job(vec![refresh(PanelId::Left), refresh(PanelId::Right)]),
    );
    assert_eq!(waiting.len(), 1);
    assert_eq!(
        waiting[0].commands,
        vec![refresh(PanelId::Left), refresh(PanelId::Right)]
    );
}

#[test]
fn refreshes_do_not_merge_across_navigation_or_cursor_placement() {
    for command in [
        Command::Navigate {
            panel: Some(PanelId::Left),
            path: "sub".into(),
        },
        Command::SetCursor {
            panel: Some(PanelId::Left),
            target: rc_engine::CursorTarget::Index(0),
        },
    ] {
        let mut waiting = VecDeque::new();
        push(&mut waiting, job(vec![refresh(PanelId::Left)]));
        push(&mut waiting, job(vec![command]));
        push(&mut waiting, job(vec![refresh(PanelId::Left)]));
        assert_eq!(waiting.len(), 3);
    }
}

#[test]
fn refresh_with_cursor_followup_and_dynamic_panel_keep_their_order() {
    let mut waiting = VecDeque::new();
    push(
        &mut waiting,
        job(vec![
            refresh(PanelId::Left),
            Command::SetCursor {
                panel: Some(PanelId::Left),
                target: rc_engine::CursorTarget::Index(0),
            },
        ]),
    );
    push(&mut waiting, job(vec![refresh(PanelId::Left)]));
    push(&mut waiting, job(vec![Command::Refresh { panel: None }]));
    assert_eq!(waiting.len(), 3);
}
