//! The dialogs that open in windows of their own (RC-080-15, RC-080-23): each kind with whether
//! it locks the main window, whether the main window owns it, where its place is kept and its
//! sizes. Their books are `book.rs`.

use iced::Size;

use super::questions::Question;

/// A dialog that opens in a window of its own (RC-080-15): the settings, the queue when
/// `queue.window_own` is on (RC-010-14), and while `appearance.dialog_windows` is on the large
/// dialogs - the connection manager, find files, multi-rename, compare/synchronize (the diff
/// window over the synchronize dialog, in one window), the checksum results, the login-script
/// editor and the standalone dialogs as Total Commander has them (RC-080-23): the database dialog, the properties, the quick connection,
/// the network drive dialogs, packing and unpacking, the checksum forms, the hotlist dialog and
/// "Run command" -, and the file operations' dialogs (stage 2): copy and move (F5, F6, Shift+F5),
/// a new folder or text file (F7, Shift+F4), delete (F8, Shift+F8), a job's conflict and error
/// questions and its progress window - and the small questions, one at a time (`questions.rs`) -
/// and the workspaces window (RC-100-68), the tree dialog (Alt+F10, RC-100-88), the own
/// commands' window (RC-100-86), "Select duplicate files" and the disk-usage window (RC-100-98),
/// the button bars' window (RC-100-87) - and the internal associations' window (RC-100-91),
/// the internal command selector (Execute Internal Command).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogWindow {
    Settings,
    Queue,
    Connections,
    Search,
    MultiRename,
    Compare,
    Checksum,
    LoginScripts,
    Properties,
    QuickConnect,
    Network,
    Archive,
    Extract,
    ChecksumForm,
    Hotlist,
    SshExec,
    Transfer,
    NewItem,
    Delete,
    Conflict,
    JobError,
    Progress(rc_engine::JobId),
    Question(Question),
    /// The workspaces window (RC-100-68).
    Workspaces,
    /// The tree dialog (Alt+F10, RC-100-88).
    Tree,
    /// The own commands' window, with the Start menu's tab (RC-100-86).
    Commands,
    /// The internal associations' window (RC-100-91).
    Associations,
    /// "Select duplicate files" (Num+ over a duplicate result, RC-100-98).
    SelectDuplicates,
    /// The disk-usage window (Ctrl+Shift+L, RC-100-98).
    DiskUsage,
    /// The button bars' window (RC-100-87).
    ButtonBar,
    /// The internal command selector window (Execute Internal Command).
    InternalCommand,
}

impl DialogWindow {
    /// Every kept place once; progress uses a representative ID for its shared geometry key.
    pub const ALL: [Self; 40] = [
        Self::Settings,
        Self::Queue,
        Self::Connections,
        Self::Search,
        Self::MultiRename,
        Self::Compare,
        Self::Checksum,
        Self::LoginScripts,
        Self::Properties,
        Self::QuickConnect,
        Self::Network,
        Self::Archive,
        Self::Extract,
        Self::ChecksumForm,
        Self::Hotlist,
        Self::SshExec,
        Self::Transfer,
        Self::NewItem,
        Self::Delete,
        Self::Conflict,
        Self::JobError,
        Self::Progress(0),
        Self::Question(Question::HostKey),
        Self::Question(Question::Certificate),
        Self::Question(Question::VaultOffer),
        Self::Question(Question::Quit),
        Self::Question(Question::RemoteEdit),
        Self::Question(Question::Unlock),
        Self::Question(Question::ArchivePassword),
        Self::Question(Question::LargeFetch),
        Self::Question(Question::SyncConfirm),
        Self::Workspaces,
        Self::Tree,
        Self::Question(Question::AskParams),
        Self::Commands,
        Self::Associations,
        Self::SelectDuplicates,
        Self::DiskUsage,
        Self::ButtonBar,
        Self::InternalCommand,
    ];

    /// Whether the main window takes no input while it is open: the settings, as Total
    /// Commander's configuration, multi-rename, whose run renames the panel's files under it
    /// (owner, 2026-10-18), and the standalone dialogs, modal in Total Commander too; a restore
    /// or an import rewrites the database the panels read (RC-080-23), and the file operations'
    /// input dialogs. Job questions block the other application windows until answered;
    /// progress, the queue and ordinary result windows are otherwise modeless.
    pub fn modal(self) -> bool {
        match self {
            Self::Settings
            | Self::MultiRename
            | Self::Properties
            | Self::QuickConnect
            | Self::Network
            | Self::Archive
            | Self::Extract
            | Self::ChecksumForm
            | Self::Hotlist
            | Self::SshExec
            | Self::Transfer
            | Self::NewItem
            | Self::Delete
            | Self::Conflict
            | Self::JobError
            | Self::Tree
            | Self::SelectDuplicates => true,
            Self::Progress(_)
            | Self::Queue
            | Self::Connections
            | Self::Search
            | Self::Compare
            | Self::Checksum
            | Self::LoginScripts
            | Self::Workspaces
            | Self::Commands
            | Self::Associations
            | Self::DiskUsage
            | Self::ButtonBar
            | Self::InternalCommand => false,
            Self::Question(question) => question.modal(),
        }
    }

    /// Whether it is a small question's window (`questions.rs`), not a dialog's.
    pub fn is_question(self) -> bool {
        matches!(self, Self::Question(_))
    }

    /// Trust questions move an answer cursor synchronously instead of walking widget focus.
    pub fn has_answer_cursor(self) -> bool {
        matches!(
            self,
            Self::Question(Question::HostKey | Question::Certificate)
        )
    }

    /// Whether the small questions (an MCP call, a host key, a certificate, the vault, quitting)
    /// draw in it while it has the keyboard: every dialog's window but the queue's, whose keys
    /// are its own before any question's (`queue_window/own.rs`).
    pub fn takes_questions(self) -> bool {
        self != Self::Queue
    }

    /// Whether it is a file operation's: its keys come before the other dialogs' while none of
    /// those has the keyboard (`dialog_windows/file_ops.rs`).
    pub fn file_ops(self) -> bool {
        matches!(
            self,
            Self::Transfer
                | Self::NewItem
                | Self::Delete
                | Self::Conflict
                | Self::JobError
                | Self::Progress(_)
        )
    }

    /// Whether it is a job's question, the window on top of the file operations' others.
    pub fn asks(self) -> bool {
        matches!(self, Self::Conflict | Self::JobError)
    }

    /// Whether its window is hidden when it closes and shown again at the next opening, so a
    /// dialog asked for again and again (F7, F8, a conflict per file) opens without a window
    /// to make (RC-080-23). Not the progress window: the time its window takes to be made keeps
    /// a job of a moment from flashing one.
    pub fn reused(self) -> bool {
        self.file_ops() && !matches!(self, Self::Progress(_))
    }

    /// Unique widget scope per window, independent of the shared persisted geometry key.
    pub fn focus_id(self) -> iced::widget::Id {
        match self {
            Self::Progress(job) => iced::widget::Id::from(format!("window.progress.{job}")),
            _ => iced::widget::Id::new(self.key()),
        }
    }

    /// The setting its position and size are kept under, as JSON like `window.geometry`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Settings => "window.dialog.settings",
            Self::Queue => "window.dialog.queue",
            Self::Connections => "window.dialog.connections",
            Self::Search => "window.dialog.search",
            Self::MultiRename => "window.dialog.multi_rename",
            Self::Compare => "window.dialog.compare",
            Self::Checksum => "window.dialog.checksum",
            Self::LoginScripts => "window.dialog.login_scripts",
            Self::Properties => "window.dialog.properties",
            Self::QuickConnect => "window.dialog.quick_connect",
            Self::Network => "window.dialog.network_drive",
            Self::Archive => "window.dialog.archive",
            Self::Extract => "window.dialog.extract",
            Self::ChecksumForm => "window.dialog.checksum_form",
            Self::Hotlist => "window.dialog.hotlist",
            Self::SshExec => "window.dialog.ssh_exec",
            Self::Transfer => "window.dialog.transfer",
            Self::NewItem => "window.dialog.new_item",
            Self::Delete => "window.dialog.delete",
            Self::Conflict => "window.dialog.conflict",
            Self::JobError => "window.dialog.job_error",
            Self::Progress(_) => "window.dialog.progress",
            Self::Question(question) => question.key(),
            Self::Workspaces => "window.dialog.workspaces",
            Self::Tree => "window.dialog.tree",
            Self::Commands => "window.dialog.user_commands",
            Self::Associations => "window.dialog.associations",
            Self::SelectDuplicates => "window.dialog.select_duplicates",
            Self::DiskUsage => "window.dialog.disk_usage",
            Self::ButtonBar => "window.dialog.button_bar",
            Self::InternalCommand => "window.dialog.internal_command",
        }
    }

    /// Its size at its first opening.
    pub fn default_size(self) -> Size {
        match self {
            Self::Settings => Size::new(900.0, 640.0),
            Self::Queue => Size::new(960.0, 520.0),
            Self::Connections => Size::new(1000.0, 680.0),
            Self::Search => Size::new(860.0, 640.0),
            Self::MultiRename => Size::new(980.0, 720.0),
            Self::Compare => Size::new(1100.0, 720.0),
            Self::Checksum => Size::new(760.0, 560.0),
            Self::LoginScripts => Size::new(1000.0, 700.0),
            Self::Properties => Size::new(720.0, 440.0),
            Self::QuickConnect => Size::new(720.0, 360.0),
            Self::Network => Size::new(520.0, 180.0),
            Self::Archive => Size::new(720.0, 390.0),
            Self::Extract => Size::new(720.0, 300.0),
            Self::ChecksumForm => Size::new(720.0, 260.0),
            Self::Hotlist => Size::new(760.0, 520.0),
            Self::SshExec => Size::new(760.0, 175.0),
            Self::Transfer => Size::new(720.0, 340.0),
            Self::NewItem => Size::new(520.0, 158.0),
            Self::Delete => Size::new(720.0, 180.0),
            Self::Conflict => Size::new(720.0, 340.0),
            Self::JobError => Size::new(720.0, 140.0),
            Self::Progress(_) => Size::new(720.0, 240.0),
            Self::Question(question) => question.default_size(),
            Self::Workspaces => Size::new(1000.0, 680.0),
            Self::Tree => Size::new(560.0, 560.0),
            Self::Commands => Size::new(1000.0, 680.0),
            Self::Associations => Size::new(1000.0, 680.0),
            Self::SelectDuplicates => Size::new(680.0, 600.0),
            Self::DiskUsage => Size::new(900.0, 640.0),
            Self::ButtonBar => Size::new(1000.0, 680.0),
            Self::InternalCommand => Size::new(700.0, 500.0),
        }
    }

    /// The smallest it can be made: its pages and its buttons still fit.
    pub fn min_size(self) -> Size {
        match self {
            Self::Settings => Size::new(640.0, 440.0),
            Self::Queue => Size::new(640.0, 320.0),
            Self::Connections => Size::new(720.0, 480.0),
            Self::Search => Size::new(620.0, 460.0),
            Self::MultiRename => Size::new(760.0, 560.0),
            Self::Compare => Size::new(720.0, 440.0),
            Self::Checksum => Size::new(520.0, 360.0),
            Self::LoginScripts => Size::new(760.0, 520.0),
            Self::Properties => Size::new(520.0, 140.0),
            Self::QuickConnect => Size::new(520.0, 180.0),
            Self::Network => Size::new(420.0, 120.0),
            Self::Archive => Size::new(520.0, 130.0),
            Self::Extract => Size::new(520.0, 160.0),
            Self::ChecksumForm => Size::new(520.0, 150.0),
            Self::Hotlist => Size::new(600.0, 380.0),
            Self::SshExec => Size::new(560.0, 135.0),
            Self::Transfer => Size::new(520.0, 135.0),
            Self::NewItem => Size::new(420.0, 120.0),
            Self::Delete => Size::new(480.0, 160.0),
            Self::Conflict => Size::new(600.0, 180.0),
            Self::JobError => Size::new(520.0, 128.0),
            Self::Progress(_) => Size::new(520.0, 220.0),
            Self::Question(question) => question.min_size(),
            Self::Workspaces => Size::new(760.0, 480.0),
            Self::Tree => Size::new(400.0, 360.0),
            Self::Commands => Size::new(760.0, 480.0),
            Self::Associations => Size::new(760.0, 480.0),
            Self::SelectDuplicates => Size::new(560.0, 480.0),
            Self::DiskUsage => Size::new(620.0, 420.0),
            Self::ButtonBar => Size::new(760.0, 480.0),
            Self::InternalCommand => Size::new(560.0, 400.0),
        }
    }
}
