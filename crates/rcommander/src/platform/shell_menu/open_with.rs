//! Launch Services supplies applications that can open every selected file; it owns launching.

#![allow(
    unsafe_code,
    reason = "NSWorkspace completion borrows an NSError for the callback only"
)]

use std::{collections::BTreeMap, sync::Mutex};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSArray, NSURL};
use tokio::sync::oneshot;

use super::ShellOutcome;
use crate::recover::LockOrRecover as _;

pub(super) fn applications(urls: &[Retained<NSURL>]) -> Vec<(String, Retained<NSURL>)> {
    let Some(first) = urls.first() else {
        return Vec::new();
    };
    let workspace = NSWorkspace::sharedWorkspace();
    let mut common: BTreeMap<String, Retained<NSURL>> = workspace
        .URLsForApplicationsToOpenURL(first)
        .iter()
        .filter_map(|url| Some((url.absoluteString()?.to_string(), url)))
        .collect();
    for url in &urls[1..] {
        let supported = workspace.URLsForApplicationsToOpenURL(url);
        common.retain(|_, app| supported.iter().any(|candidate| candidate == *app));
        if common.is_empty() {
            break;
        }
    }
    let mut apps: Vec<_> = common
        .into_values()
        .filter_map(|url| {
            let label = url.lastPathComponent()?.to_string();
            Some((label.trim_end_matches(".app").to_owned(), url))
        })
        .collect();
    apps.sort_by_cached_key(|(label, _)| label.to_lowercase());
    apps
}

pub(super) fn launch(
    urls: &[Retained<NSURL>],
    application: &NSURL,
) -> oneshot::Receiver<ShellOutcome> {
    let (sender, receiver) = oneshot::channel();
    let sender = Mutex::new(Some(sender));
    let completion = RcBlock::new(move |_application, error: *mut objc2_foundation::NSError| {
        // SAFETY: NSWorkspace keeps its error object valid for this completion callback.
        let outcome = match unsafe { error.as_ref() } {
            Some(error) => ShellOutcome::ActionFailed(error.localizedDescription().to_string()),
            None => ShellOutcome::Invoked,
        };
        if let Some(sender) = sender.lock_or_recover("shell_menu.open_with").take() {
            let _ = sender.send(outcome);
        }
    });
    NSWorkspace::sharedWorkspace().openURLs_withApplicationAtURL_configuration_completionHandler(
        &NSArray::from_retained_slice(urls),
        application,
        &NSWorkspaceOpenConfiguration::configuration(),
        Some(&completion),
    );
    receiver
}
