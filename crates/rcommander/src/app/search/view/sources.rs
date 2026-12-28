//! Where the dialog looks besides the folders (RC-100-93): "Search archives", off with a tooltip
//! where the panel is no local file system.

use iced::{
    Alignment, Element,
    widget::{row, text_input},
};

use super::{Field, field, theme, wrap};
use crate::{
    app::{
        Message,
        search::{Flag, SearchDialog, SearchMsg},
    },
    i18n::t,
    theme::{Tokens, fit, layout},
};

/// Keep the typed folders intact while the selection overrides them.
pub(super) fn start(dialog: &SearchDialog) -> Element<'_, Message> {
    let path = &dialog.form.start;
    let input = if dialog.selected_only {
        // field-label: the Search in caption beside this row in view::general
        text_input("", path)
            .style(theme::text_field)
            .font(theme::UI_FONT)
            .size(theme::TEXT_SIZE)
            .padding([5, 8])
            .into()
    } else {
        field(path, Field::Start, "", t!("search.start"))
    };
    let selected = layout::check(
        t!("search.selected_only"),
        dialog.selected_only,
        dialog.selection.is_some(),
        |on| wrap(SearchMsg::SelectedOnly(on)),
    );
    row![input, selected]
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
}

/// The row of the boxes on the first tab.
pub(super) fn sources<'a>(
    dialog: &'a SearchDialog,
    tokens: &'static Tokens,
) -> Element<'a, Message> {
    let form = &dialog.form;
    let archives = boxed(
        t!("search.archives"),
        form.archives,
        Flag::Archives,
        (!dialog.local).then(|| t!("search.archives_local_only")),
        tokens,
    );
    row![archives].into()
}

/// A box for `flag`; with a reason it is off, unticked, the reason in its tooltip.
fn boxed<'a>(
    label: &'static str,
    on: bool,
    flag: Flag,
    off: Option<&'static str>,
    tokens: &'static Tokens,
) -> Element<'a, Message> {
    let check = layout::check(label, on && off.is_none(), off.is_none(), move |on| {
        wrap(SearchMsg::Flag(flag, on))
    });
    match off {
        Some(reason) => fit::tip(check, reason.to_owned(), tokens),
        None => check,
    }
}
