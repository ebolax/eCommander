//! File-operation consent on AppKit's event-loop thread. The native authorization
//! dialog is subsequently owned by macOS; its credentials never enter the application.
use crate::i18n::t;
use iced::{Task, window};
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn};
use objc2_foundation::{MainThreadMarker, NSString};
use rc_vfs::privileged::{Action, Prompt};

pub fn confirm(prompt: Prompt) -> Task<()> {
    if !prompt.pending() {
        return Task::done(());
    }
    window::oldest().then(move |id| {
        let Some(id) = id else {
            prompt.answer(false, false);
            return Task::done(());
        };
        let prompt = prompt.clone();
        window::run(id, move |_| {
            if !prompt.pending() {
                return;
            }
            let Some(mtm) = MainThreadMarker::new() else {
                prompt.answer(false, false);
                return;
            };
            let alert = NSAlert::new(mtm);
            alert.setMessageText(&NSString::from_str(t!("admin.title")));
            alert.setInformativeText(&NSString::from_str(&format!(
                "{}\n\n{}",
                action_text(prompt.action),
                prompt.path.display()
            )));
            alert.addButtonWithTitle(&NSString::from_str(t!("settings.ok")));
            let cancel = alert.addButtonWithTitle(&NSString::from_str(t!("settings.cancel")));
            cancel.setKeyEquivalent(&NSString::from_str("\u{1b}"));
            alert.setShowsSuppressionButton(true);
            if let Some(button) = alert.suppressionButton() {
                button.setTitle(&NSString::from_str(t!("admin.all")));
                button.setState(1);
            }
            let yes = alert.runModal() == NSAlertFirstButtonReturn;
            let all = alert
                .suppressionButton()
                .is_some_and(|button| button.state() == 1);
            prompt.answer(yes, all);
        })
    })
}

fn action_text(action: Action) -> &'static str {
    match action {
        Action::Read => t!("admin.read"),
        Action::Write => t!("admin.write"),
        Action::MakeDirectory => t!("admin.mkdir"),
        Action::Move => t!("admin.move"),
        Action::Delete => t!("admin.delete"),
        Action::Trash => t!("admin.trash"),
        Action::Link => t!("admin.link"),
        Action::Metadata => t!("admin.attributes"),
    }
}
