use super::*;
use objc2::{ClassType, sel};

#[test]
fn preview_responder_registers_control_and_selection_callbacks() {
    let class = PreviewResponder::class();
    for selector in [
        sel!(acceptsFirstResponder),
        sel!(acceptsPreviewPanelControl:),
        sel!(beginPreviewPanelControl:),
        sel!(endPreviewPanelControl:),
        sel!(numberOfPreviewItemsInPreviewPanel:),
        sel!(previewPanel:previewItemAtIndex:),
    ] {
        assert!(class.instance_method(selector).is_some(), "{selector:?}");
    }
}
