use std::fmt;

use iced::{Element, widget::pick_list};

use super::{Message, SearchMsg, focus, layout, t, theme, wrap};
use crate::format;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Depth(Option<u32>);

impl fmt::Display for Depth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            None => f.write_str(t!("search.depth_all")),
            Some(0) => f.write_str(t!("search.depth_current")),
            Some(n) => f.write_str(&t!(
                "search.depth_levels",
                count = format::count(u64::from(n))
            )),
        }
    }
}

fn options() -> [Depth; 52] {
    std::array::from_fn(|i| Depth((i as u32).checked_sub(1)))
}

pub(super) fn picker<'a>(depth: Option<u32>) -> Element<'a, Message> {
    let label = t!("search.depth");
    let options = options();
    let selected = Depth(depth);
    let choose = |value: Depth| wrap(SearchMsg::Depth(value.0));
    let list = pick_list(options, Some(selected), choose)
        .text_size(theme::TEXT_SIZE)
        .width(190);
    layout::keyed(
        focus::Stop::pick(
            list,
            label,
            focus::moves(&options, Some(&selected), &choose),
        ),
        label,
    )
}

#[cfg(test)]
#[path = "depth_tests.rs"]
mod tests;
