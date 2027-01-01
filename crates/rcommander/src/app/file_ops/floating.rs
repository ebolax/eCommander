//! Modeless progress cards inside the main window. A batch keeps its widget state and
//! position as it advances through sources. Raising a card changes only the paint order.
mod placement;

#[cfg(test)]
#[path = "floating_tests.rs"]
mod tests;

use std::time::Instant;

use iced::{
    Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget, layout as geometry, overlay, renderer,
        widget::{Operation, Tree, tree},
    },
    keyboard, mouse,
    widget::{column, container, row, rule, stack},
};
use rc_engine::JobId;

use super::{App, Effect, FileOpsMsg, Message, view::progress_card, wrap};
use crate::{
    app::{dialog_windows::DialogWindow, field_walk},
    theme::{self, Tokens, fit, layout},
};

const HEAD: f32 = 36.0;
const EDGE: f32 = 8.0;
const TOP: f32 = 34.0;
const STEP: f32 = 42.0;

pub(super) fn walk(id: JobId, back: bool) -> Vec<Effect> {
    vec![Effect::Task(field_walk::walk(
        back,
        Some(DialogWindow::Progress(id).focus_id()),
    ))]
}

impl App {
    pub(in crate::app) fn floating_progress<'a>(
        &'a self,
        base: Element<'a, Message>,
        tokens: &'static Tokens,
    ) -> Element<'a, Message> {
        if self.dialog_windows.own {
            return base;
        }
        let jobs = &self.file_ops.jobs;
        let now = Instant::now();
        let cards = jobs
            .foreground_jobs()
            .map(|job| {
                let id = job.progress_id;
                let (title, body) = progress_card(
                    job,
                    (jobs.totals(job.id()), jobs.timing(job.id(), now)),
                    tokens,
                );
                let close = wrap(FileOpsMsg::Background(job.id()));
                let title = row![
                    title,
                    fit::line(format!("#{id}")).color(tokens.text_secondary)
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center);
                let head = container(layout::Head::new(title, close).view(tokens))
                    .padding([0, 12])
                    .center_y(HEAD);
                let content = container(column![
                    head,
                    rule::horizontal(1),
                    container(body).padding(12)
                ])
                .id(DialogWindow::Progress(id).focus_id())
                .width(Length::Fill)
                .max_width(560)
                .style(move |_| theme::dialog(tokens));
                Card {
                    id,
                    job: job.id(),
                    content: content.into(),
                }
            })
            .collect();
        let layer = Element::new(Floating {
            cards,
            blocked: self.dialog_open(),
            accent: tokens.accent,
        });
        stack![base, layer].into()
    }
}

struct Card<'a> {
    id: JobId,
    job: JobId,
    content: Element<'a, Message>,
}

struct Floating<'a> {
    cards: Vec<Card<'a>>,
    blocked: bool,
    accent: iced::Color,
}

#[derive(Debug)]
struct Slot {
    id: JobId,
    index: usize,
    position: Option<Point>,
}

#[derive(Default)]
struct State {
    // Back to front. Each index addresses the stable order in the widget tree.
    slots: Vec<Slot>,
    drag: Option<(JobId, Vector)>,
    focused: Option<JobId>,
}

impl State {
    fn sync(&mut self, ids: &[JobId]) {
        self.slots.retain_mut(|slot| {
            let Some(index) = ids.iter().position(|id| *id == slot.id) else {
                return false;
            };
            slot.index = index;
            true
        });
        for (index, &id) in ids.iter().enumerate() {
            if !self.slots.iter().any(|s| s.id == id) {
                self.slots.push(Slot {
                    id,
                    index,
                    position: None,
                });
            }
        }
        if self.focused.is_some_and(|id| !ids.contains(&id)) {
            self.blur();
        }
    }

    fn blur(&mut self) {
        self.drag = None;
        self.focused = None;
    }

    fn raise(&mut self, index: usize) {
        let at = self.slots.iter().position(|s| s.index == index).unwrap();
        let slot = self.slots.remove(at);
        self.focused = Some(slot.id);
        self.slots.push(slot);
    }

    fn hit(&self, layouts: &[Layout<'_>], cursor: mouse::Cursor) -> Option<usize> {
        self.slots
            .iter()
            .rev()
            .map(|slot| slot.index)
            .find(|&i| cursor.is_over(layouts[i].bounds()))
    }
}

fn handle(bounds: Rectangle, cursor: mouse::Cursor) -> bool {
    cursor.is_over(Rectangle {
        width: (bounds.width - HEAD - 4.0).max(0.0),
        height: HEAD,
        ..bounds
    })
}

impl Widget<Message, Theme, Renderer> for Floating<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        let mut state = State::default();
        state.sync(&self.cards.iter().map(|c| c.id).collect::<Vec<_>>());
        tree::State::new(state)
    }
    fn children(&self) -> Vec<Tree> {
        self.cards.iter().map(|c| Tree::new(&c.content)).collect()
    }
    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        let ids: Vec<_> = self.cards.iter().map(|c| c.id).collect();
        if ids.len() != state.slots.len() || state.slots.iter().any(|s| ids[s.index] != s.id) {
            let mut previous = std::mem::take(&mut tree.children);
            tree.children = self
                .cards
                .iter()
                .map(|c| match state.slots.iter().find(|s| s.id == c.id) {
                    Some(s) => std::mem::replace(&mut previous[s.index], Tree::empty()),
                    None => Tree::new(&c.content),
                })
                .collect();
            state.sync(&ids);
        }
        if self.blocked {
            state.blur();
        }
        for (child, card) in tree.children.iter_mut().zip(&self.cards) {
            child.diff(&card.content);
        }
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &geometry::Limits,
    ) -> geometry::Node {
        let size = limits.max();
        let room = geometry::Limits::new(
            Size::ZERO,
            Size::new(
                (size.width - 2.0 * EDGE).max(0.0),
                (size.height - TOP - EDGE).max(0.0),
            ),
        );
        let mut nodes: Vec<_> = self
            .cards
            .iter_mut()
            .zip(&mut tree.children)
            .map(|(card, child)| card.content.as_widget_mut().layout(child, renderer, &room))
            .collect();
        tree.state.downcast_mut::<State>().place(size, &mut nodes);
        geometry::Node::with_children(size, nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if self.blocked {
            return;
        }
        operation.container(None, layout.bounds());
        operation.traverse(&mut |op| {
            for ((card, child), place) in self
                .cards
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                card.content
                    .as_widget_mut()
                    .operate(child, place, renderer, op);
            }
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if self.blocked || self.cards.is_empty() {
            return;
        }
        let state = tree.state.downcast_mut::<State>();
        let layouts: Vec<_> = layout.children().collect();
        let hit = state.hit(&layouts, cursor);
        if matches!(event, Event::Window(iced::window::Event::Unfocused)) {
            state.blur();
        }
        if let Some((id, offset)) = state.drag {
            match event {
                Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    if let Some(slot) = state.slots.iter_mut().find(|s| s.id == id) {
                        slot.position = Some(
                            (*position - offset)
                                - Vector::new(layout.bounds().x, layout.bounds().y),
                        );
                        shell.invalidate_layout();
                        shell.request_redraw();
                    }
                    shell.capture_event();
                    return;
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    state.drag = None;
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
                Event::Mouse(mouse::Event::CursorLeft) => state.drag = None,
                _ => {}
            }
        }
        if matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
        ) {
            state.blur();
            if let Some(i) = hit {
                state.raise(i);
                let bounds = layouts[i].bounds();
                if handle(bounds, cursor) {
                    state.drag = cursor
                        .position()
                        .map(|p| (self.cards[i].id, p - bounds.position()));
                }
                shell.request_redraw();
            }
        }
        if let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event
            && let Some(card) = self.cards.iter().find(|c| Some(c.id) == state.focused)
        {
            use keyboard::{Key, key::Named};
            let action = match key {
                Key::Named(Named::Escape) if modifiers.is_empty() => {
                    Some(FileOpsMsg::EscapeProgress(card.job))
                }
                Key::Named(Named::F2) if modifiers.is_empty() => {
                    Some(FileOpsMsg::Background(card.job))
                }
                Key::Named(Named::Tab) if (*modifiers - keyboard::Modifiers::SHIFT).is_empty() => {
                    Some(FileOpsMsg::WalkProgress(card.id, modifiers.shift()))
                }
                _ => None,
            };
            if let Some(action) = action {
                shell.publish(wrap(action));
                shell.capture_event();
                return;
            }
        }
        for slot in state.slots.iter().rev() {
            let i = slot.index;
            if matches!(event, Event::Keyboard(_)) && state.focused != Some(slot.id) {
                continue;
            }
            let pointer = if hit == Some(i) {
                cursor
            } else {
                mouse::Cursor::Unavailable
            };
            self.cards[i].content.as_widget_mut().update(
                &mut tree.children[i],
                event,
                layouts[i],
                pointer,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if shell.is_event_captured() {
                break;
            }
        }
        // Let the stack send a levitating cursor to the panels so stale hover is cleared.
        if hit.is_some()
            && matches!(
                event,
                Event::Mouse(
                    mouse::Event::ButtonPressed(_)
                        | mouse::Event::ButtonReleased(_)
                        | mouse::Event::WheelScrolled { .. }
                )
            )
        {
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.blocked || self.cards.is_empty() {
            return mouse::Interaction::None;
        }
        let state = tree.state.downcast_ref::<State>();
        if state.drag.is_some() {
            return mouse::Interaction::Grabbing;
        }
        let layouts: Vec<_> = layout.children().collect();
        let Some(i) = state.hit(&layouts, cursor) else {
            return mouse::Interaction::None;
        };
        if handle(layouts[i].bounds(), cursor) {
            return mouse::Interaction::Grab;
        }
        match self.cards[i].content.as_widget().mouse_interaction(
            &tree.children[i],
            layouts[i],
            cursor,
            viewport,
            renderer,
        ) {
            mouse::Interaction::None => mouse::Interaction::Idle,
            other => other,
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        if self.cards.is_empty() {
            return;
        }
        let state = tree.state.downcast_ref::<State>();
        let layouts: Vec<_> = layout.children().collect();
        let hit = state.hit(&layouts, cursor);
        for slot in &state.slots {
            let i = slot.index;
            let pointer = if !self.blocked && hit == Some(i) {
                cursor
            } else {
                mouse::Cursor::Unavailable
            };
            renderer.with_layer(*viewport, |renderer| {
                self.cards[i].content.as_widget().draw(
                    &tree.children[i],
                    renderer,
                    theme,
                    style,
                    layouts[i],
                    pointer,
                    viewport,
                );
                if state.focused == Some(slot.id) {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: layouts[i].bounds().expand(1.0),
                            border: iced::Border::default()
                                .rounded(9.0)
                                .color(self.accent)
                                .width(1.5),
                            ..renderer::Quad::default()
                        },
                        iced::Color::TRANSPARENT,
                    );
                }
            });
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        if self.blocked {
            return None;
        }
        let i = tree.state.downcast_ref::<State>().slots.last()?.index;
        self.cards[i].content.as_widget_mut().overlay(
            &mut tree.children[i],
            layout.children().nth(i)?,
            renderer,
            viewport,
            translation,
        )
    }
}
