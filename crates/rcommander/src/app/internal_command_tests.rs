use iced::{
    Element, Font, Pixels, Size,
    advanced::{layout, renderer::Headless, widget::Tree},
};

use super::{FilteredCommand, command_line};
use crate::{app::Message, theme};

#[tokio::test]
async fn columns_align_for_different_text_lengths_and_widths() {
    let renderer =
        <iced::Renderer as Headless>::new(Font::DEFAULT, Pixels(13.0), Some("tiny-skia"))
            .await
            .expect("software renderer");
    let tokens = theme::tokens(true);
    let commands = [
        FilteredCommand {
            tc_name: "cm_copy",
            row: "copy",
            description: "Copy files".to_owned(),
        },
        FilteredCommand {
            tc_name: "cm_addpathandfilenametocmdline",
            row: "compare.select_differences",
            description: "A substantially longer command description".to_owned(),
        },
    ];

    for width in [350.0, 660.0, 1000.0] {
        let positions: Vec<_> = commands
            .iter()
            .map(|cmd| {
                let mut element: Element<'_, Message> = command_line(cmd, tokens).into();
                let mut tree = Tree::new(element.as_widget());
                let limits = layout::Limits::new(Size::ZERO, Size::new(width, 100.0));
                let node = element
                    .as_widget_mut()
                    .layout(&mut tree, &renderer, &limits);
                node.children()
                    .iter()
                    .map(|child| child.bounds())
                    .collect::<Vec<_>>()
            })
            .collect();

        assert_eq!(positions[0], positions[1], "column layout at width {width}");
        assert_eq!(positions[0].len(), 3);
        for pair in positions[0].windows(2) {
            assert!(pair[0].x + pair[0].width <= pair[1].x);
        }
        assert!(positions[0][2].x + positions[0][2].width <= width);
    }
}
