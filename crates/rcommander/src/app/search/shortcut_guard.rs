//! Claim Cmd+Enter and assigned Feed shortcuts before a focused field handles them.
//!
//! The event subscription still delivers the captured chord to `find_key`.
//! No action is published here, so one physical press runs the action only once.

use iced::{
    Element, Length, Rectangle, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer,
        widget::{Operation, Tree},
    },
    event::Event,
    keyboard,
};
use rc_engine::{Command, Keymap, PanelView};

pub(super) struct Guard<'a, Message> {
    content: Element<'a, Message>,
    keymap: &'a Keymap,
}

impl<'a, Message> Guard<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>, keymap: &'a Keymap) -> Self {
        Self {
            content: content.into(),
            keymap,
        }
    }

    fn claims(&self, event: &Event) -> bool {
        let Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            modifiers,
            ..
        }) = event
        else {
            return false;
        };
        // Plain and Option characters belong to the focused field, including composed input.
        (modifiers.logo() || modifiers.control())
            && crate::keymap::pressed(key, modified_key, *physical_key, *modifiers).is_some_and(
                |chord| {
                    super::is_go_to_shortcut(&chord)
                        || matches!(
                            self.keymap.lookup(&chord, PanelView::Files),
                            Some(Command::FeedSearchResults {})
                        )
                },
            )
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for Guard<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if self.claims(event) {
            shell.capture_event();
            return;
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Guard<'a, Message>> for Element<'a, Message> {
    fn from(guard: Guard<'a, Message>) -> Self {
        Element::new(guard)
    }
}

#[cfg(test)]
#[path = "shortcut_guard_tests.rs"]
mod tests;
