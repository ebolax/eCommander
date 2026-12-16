//! Fit native forms to their measured contents. Editors and result lists keep their viewport.
use super::{DialogWindow, DialogWindowMsg, questions::Question};
use crate::app::{App, Message, archive_ops::ArchiveDialog};
use iced::{
    Element, Length,
    widget::{scrollable, sensor},
};

impl DialogWindow {
    /// Former defaults and minimums that would otherwise look like manual resizes.
    pub(super) fn former_heights(self) -> &'static [f32] {
        match self {
            Self::SshExec => &[640.0, 440.0],
            Self::Properties => &[600.0, 380.0],
            Self::QuickConnect => &[540.0, 440.0],
            Self::Network => &[320.0, 260.0],
            Self::Archive => &[560.0, 400.0],
            Self::Extract => &[300.0],
            Self::ChecksumForm => &[460.0, 320.0],
            Self::Transfer => &[480.0, 440.0],
            Self::NewItem => &[230.0, 200.0],
            Self::Conflict => &[460.0, 420.0],
            Self::Question(Question::HostKey) => &[460.0, 340.0],
            Self::Question(Question::Certificate) => &[520.0, 380.0],
            Self::Question(Question::VaultOffer) => &[200.0, 170.0],
            Self::Question(Question::Quit) => &[180.0, 150.0],
            Self::Question(Question::RemoteEdit) => &[220.0, 180.0],
            Self::Question(Question::Unlock) => &[300.0, 240.0],
            Self::Question(Question::ArchivePassword) => &[280.0, 220.0],
            Self::Question(Question::LargeFetch) => &[220.0, 180.0],
            Self::Question(Question::SyncConfirm) => &[320.0, 240.0],
            Self::Question(Question::AskParams) => &[220.0, 180.0],
            Self::Delete => &[240.0],
            Self::JobError => &[220.0, 260.0],
            Self::Progress(_) => &[280.0],
            _ => &[],
        }
    }
}

impl App {
    pub(super) fn compact_body<'a>(
        &self,
        kind: DialogWindow,
        body: Element<'a, Message>,
    ) -> Element<'a, Message> {
        // Wait for the actual form before fitting. The attribute list owns its scroll
        // area and keeps the form's window size while the user browses it.
        if kind == DialogWindow::Properties
            && self.properties.as_ref().is_some_and(|dialog| {
                dialog.showing_xattrs()
                    || matches!(dialog.phase, crate::app::properties::Phase::Loading)
            })
        {
            return body;
        }
        // Packing measures the fields inside its own scroll area, above the fixed buttons.
        let fit = match kind {
            DialogWindow::Properties
            | DialogWindow::QuickConnect
            | DialogWindow::Network
            | DialogWindow::Extract
            | DialogWindow::ChecksumForm
            | DialogWindow::SshExec
            | DialogWindow::Transfer
            | DialogWindow::NewItem
            | DialogWindow::Delete
            | DialogWindow::Conflict
            | DialogWindow::Question(_) => true,
            DialogWindow::Archive => matches!(self.archive, Some(ArchiveDialog::Delete(_))),
            _ => false,
        };
        if !fit {
            return body;
        }
        let Some(id) = self.dialog_windows.id_of(kind) else {
            return body;
        };
        // Measure inside the viewport so long text can grow the window and still scroll at the cap.
        scrollable(sensor(body).on_resize(move |size| {
            Message::DialogWindow(DialogWindowMsg::ContentHeight(id, size.height))
        }))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}
