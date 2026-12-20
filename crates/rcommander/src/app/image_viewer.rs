//! One modeless image window. Its input never reaches panel or command-line bindings.
use std::sync::Arc;

use iced::{
    Element, Event, Fill, Point, Rectangle, Size, Task, Vector, keyboard, mouse,
    widget::{canvas, column, container, image::Handle, row, text},
    window,
};
use rc_engine::{Engine, Entry, PanelId, VfsPath, file_content::sniff};

use super::{App, Effect, Message, thumbnails::picture};
use crate::{
    i18n::{self, t},
    recover::LogPanic as _,
    theme::layout,
};

#[derive(Default)]
pub(super) struct Viewer {
    current: Option<Window>,
}

impl Viewer {
    pub fn id(&self) -> Option<window::Id> {
        self.current.as_ref().map(|w| w.id)
    }

    pub fn window(&self, id: window::Id) -> Option<&Window> {
        self.current.as_ref().filter(|w| w.id == id)
    }
}

pub(super) struct Window {
    id: window::Id,
    pub title: String,
    folder: VfsPath,
    entries: Arc<[Entry]>,
    previous: Option<usize>,
    next: Option<usize>,
    request: u64,
    content: Option<Result<Photo, &'static str>>,
    zoom: f32,
    offset: Vector,
    pending: Option<iced::task::Handle>,
}

#[derive(Debug, Clone)]
pub struct Photo {
    handle: Handle,
    size: Size,
}

#[derive(Debug, Clone)]
pub enum Action {
    Loaded(u64, Result<Photo, &'static str>),
    Folder(Arc<[Entry]>),
    Previous,
    Next,
    Zoom(f32),
    Pan(Vector, Size),
    Tab(bool),
    Fit,
    Close,
}

const STEP: f32 = 1.25;

pub(super) fn input(id: window::Id, event: Event) -> Option<Message> {
    use keyboard::{Key, key::Named};
    let action = match event {
        Event::Window(window::Event::CloseRequested) => Action::Close,
        Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key,
            modifiers,
            ..
        }) if !modifiers.alt() && !modifiers.control() => match modified_key.as_ref() {
            Key::Named(Named::Tab) => Action::Tab(modifiers.shift()),
            Key::Named(Named::PageUp | Named::ArrowUp) => Action::Previous,
            Key::Named(Named::PageDown | Named::ArrowDown) => Action::Next,
            Key::Named(Named::Escape) => Action::Close,
            Key::Character("+" | "=") => Action::Zoom(STEP),
            Key::Character("-") => Action::Zoom(STEP.recip()),
            Key::Character("0") => Action::Fit,
            _ => return None,
        },
        _ => return None,
    };
    Some(Message::ImageViewer(id, action))
}

impl App {
    pub(super) fn open_current_image(&mut self) -> Vec<Effect> {
        let pane = self.pane(self.active);
        let Some(entry) = pane
            .state
            .cursor_entry()
            .filter(|e| !pane.on_parent() && sniff::is_picture(e))
        else {
            self.show_info(t!("image_viewer.unsupported").to_owned());
            return Vec::new();
        };
        self.show_image(self.active, pane.state.path.join(&entry.name))
    }

    pub(super) fn show_image(&mut self, panel: PanelId, path: VfsPath) -> Vec<Effect> {
        let Some(folder) = path.parent() else {
            return Vec::new();
        };
        let title = path.file_name().unwrap_or_default();
        let source = &self.pane(panel).state;
        let (id, open) = crate::platform::native_window::open(window::Settings {
            size: Size::new(960., 700.),
            min_size: Some(Size::new(420., 240.)),
            position: window::Position::Centered,
            exit_on_close_request: false,
            ..Default::default()
        });
        // Retain the opening order even if the user navigates elsewhere in the main window.
        let mut viewer = Window {
            id,
            title,
            folder,
            entries: Arc::from([]),
            previous: None,
            next: None,
            request: 0,
            content: None,
            zoom: 1.,
            offset: Vector::ZERO,
            pending: None,
        };
        let listing = if source.path == viewer.folder
            && source.flat.is_none()
            && source.listing.is_none()
        {
            viewer.set_entries(source.listed());
            Task::none()
        } else {
            let engine = self.engine.clone();
            let dir = viewer.folder.clone();
            let (sort, hidden) = (source.sort, source.show_hidden);
            Task::perform(
                async move {
                    engine
                        .image_folder(&dir, sort, hidden)
                        .await
                        .inspect_err(|error| tracing::debug!(%error, "cannot list image folder"))
                        .unwrap_or_default()
                },
                move |entries| Message::ImageViewer(id, Action::Folder(entries.into())),
            )
        };
        let load = viewer.load_image(self.engine.clone(), path);
        let previous = self
            .image_viewer
            .id()
            .map_or_else(Task::none, window::close);
        self.image_viewer.current = Some(viewer);
        vec![Effect::Task(Task::batch([
            previous,
            open.discard(),
            load,
            listing,
        ]))]
    }

    pub(super) fn update_image(&mut self, id: window::Id, action: Action) -> Vec<Effect> {
        // A decode may have completed just before the previous window closed.
        let Some(w) = self.image_viewer.current.as_mut().filter(|w| w.id == id) else {
            return Vec::new();
        };
        match action {
            Action::Tab(back) => {
                return vec![Effect::Task(super::field_walk::walk(
                    back,
                    Some(iced::widget::Id::new("image_viewer.controls")),
                ))];
            }
            Action::Close => {
                self.image_viewer.current = None;
                return vec![Effect::Task(window::close(id))];
            }
            Action::Loaded(request, content) => {
                if request == w.request {
                    w.content = Some(content);
                }
            }
            Action::Folder(entries) => w.set_entries(entries),
            Action::Previous | Action::Next => {
                let target = if matches!(action, Action::Next) {
                    w.next
                } else {
                    w.previous
                };
                let Some(index) = target else {
                    return Vec::new();
                };
                w.update_neighbors(index);
                w.title = w.entries[index].name.clone();
                let path = w.folder.join(&w.title);
                return vec![Effect::Task(w.load_image(self.engine.clone(), path))];
            }
            Action::Fit => {
                w.zoom = 1.;
                w.offset = Vector::ZERO;
            }
            Action::Zoom(factor) => {
                let next = (w.zoom * factor).clamp(0.1, 32.);
                w.offset = if next <= 1. {
                    Vector::ZERO
                } else {
                    w.offset * (next / w.zoom)
                };
                w.zoom = next;
            }
            Action::Pan(delta, viewport) => {
                if let Some(Ok(photo)) = &w.content {
                    let (_, offset) = placement(photo.size, viewport, w.zoom, w.offset + delta);
                    w.offset = offset;
                }
            }
        }
        Vec::new()
    }
}

async fn load(engine: Engine, path: VfsPath) -> Result<Photo, &'static str> {
    // A blocking decode can outlive its cancelled task. Holding a key must not queue
    // a full-size pixel buffer for each intermediate image.
    static SLOT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
    let permit = SLOT.acquire().await.map_err(|_| "image_broken")?;
    let file = engine.open_file_window(&path).await.map_err(|e| e.code())?;
    if file.size() > picture::MAX_FILE_BYTES {
        return Err("image_too_large");
    }
    let bytes = file
        .read_uncached(0, file.size() as usize)
        .await
        .map_err(|e| e.code())?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        decode(&bytes)
    })
    .await
    .log_panic("app.image_viewer")
    .map_err(|_| "image_broken")?
}

fn decode(bytes: &[u8]) -> Result<Photo, &'static str> {
    let format = sniff::sniff_image(bytes).ok_or("image_broken")?;
    // Bound the resident RGBA buffer to 128 MiB, including for very large photos.
    const DISPLAY_PIXELS: u64 = 32 * 1024 * 1024;
    let pixels = picture::decode(bytes, format, DISPLAY_PIXELS)?;
    let (width, height) = (pixels.shown_width, pixels.shown_height);
    Ok(Photo {
        handle: Handle::from_rgba(width, height, pixels.rgba),
        size: Size::new(width as f32, height as f32),
    })
}

impl Window {
    fn set_entries(&mut self, entries: Arc<[Entry]>) {
        self.entries = entries;
        if let Some(index) = self.entries.iter().position(|e| e.name == self.title) {
            self.update_neighbors(index);
        }
    }

    // Do not rescan long stretches of non-image files on every redraw.
    fn update_neighbors(&mut self, index: usize) {
        self.previous = self.entries[..index].iter().rposition(sniff::is_picture);
        self.next = self.entries[index + 1..]
            .iter()
            .position(sniff::is_picture)
            .map(|offset| index + 1 + offset);
    }

    fn load_image(&mut self, engine: Engine, path: VfsPath) -> Task<Message> {
        self.content = None;
        self.zoom = 1.;
        self.offset = Vector::ZERO;
        // Cancellation alone cannot remove a result already queued for this same window.
        self.request += 1;
        let (id, request) = (self.id, self.request);
        let (task, cancel) = Task::perform(load(engine, path), move |result| {
            Message::ImageViewer(id, Action::Loaded(request, result))
        })
        .abortable();
        self.pending = Some(cancel.abort_on_drop());
        task
    }

    pub fn view(&self) -> Element<'_, Message> {
        let send = |action| Message::ImageViewer(self.id, action);
        let content: Element<'_, Message> = match &self.content {
            Some(Ok(photo)) => canvas(Surface(self, photo)).width(Fill).height(Fill).into(),
            Some(Err(code)) => text(i18n::error_text(code)).into(),
            None => text(t!("image_viewer.loading")).into(),
        };
        let ready = matches!(self.content, Some(Ok(_)));
        let navigation = row![
            layout::secondary_button(
                t!("image_viewer.previous"),
                self.previous.map(|_| send(Action::Previous))
            ),
            layout::secondary_button(
                t!("image_viewer.next"),
                self.next.map(|_| send(Action::Next))
            ),
        ]
        .spacing(8);
        let zoom = row![
            layout::secondary_button(
                t!("image_viewer.zoom_out"),
                ready.then(|| send(Action::Zoom(STEP.recip())))
            ),
            text(format!("{:.0}%", self.zoom * 100.)),
            layout::secondary_button(
                t!("image_viewer.zoom_in"),
                ready.then(|| send(Action::Zoom(STEP)))
            ),
            layout::secondary_button(t!("image_viewer.fit"), ready.then(|| send(Action::Fit))),
        ]
        .spacing(8)
        .align_y(iced::Center);
        let controls = row![
            row![navigation, zoom]
                .spacing(12)
                .width(Fill)
                .wrap()
                .vertical_spacing(8),
            layout::primary_button(t!("image_viewer.close"), Some(send(Action::Close))),
        ]
        .padding(8)
        .spacing(8)
        .align_y(iced::Center);
        column![
            container(content).center(Fill).clip(true),
            container(controls).id("image_viewer.controls").width(Fill)
        ]
        .into()
    }
}

fn placement(size: Size, viewport: Size, zoom: f32, offset: Vector) -> (Rectangle, Vector) {
    let scale = (viewport.width / size.width)
        .min(viewport.height / size.height)
        .min(1.)
        * zoom;
    let scaled = Size::new(size.width * scale, size.height * scale);
    let x = (viewport.width - scaled.width) / 2.;
    let y = (viewport.height - scaled.height) / 2.;
    let offset = Vector::new(
        offset.x.clamp(x.min(0.), (-x).max(0.)),
        offset.y.clamp(y.min(0.), (-y).max(0.)),
    );
    (Rectangle::new(Point::new(x, y) + offset, scaled), offset)
}

struct Surface<'a>(&'a Window, &'a Photo);

impl canvas::Program<Message> for Surface<'_> {
    type State = Option<Point>;

    fn draw(
        &self,
        _: &Self::State,
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (rect, _) = placement(self.1.size, bounds.size(), self.0.zoom, self.0.offset);
        frame.draw_image(rect, &self.1.handle);
        vec![frame.into_geometry()]
    }

    fn update(
        &self,
        drag: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        use mouse::{Button, Event as Mouse, ScrollDelta};
        let action = match event {
            Event::Mouse(Mouse::ButtonPressed(Button::Left)) => {
                *drag = cursor.position_over(bounds);
                return None;
            }
            Event::Mouse(Mouse::ButtonReleased(Button::Left))
            | Event::Window(window::Event::Unfocused) => {
                *drag = None;
                return None;
            }
            Event::Mouse(Mouse::CursorMoved { position }) if drag.is_some() => {
                Action::Pan(*position - drag.replace(*position)?, bounds.size())
            }
            Event::Mouse(Mouse::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                let steps = match delta {
                    ScrollDelta::Lines { y, .. } => *y,
                    ScrollDelta::Pixels { y, .. } => y / 80.,
                };
                Action::Zoom(STEP.powf(steps.clamp(-4., 4.)))
            }
            _ => return None,
        };
        Some(canvas::Action::publish(Message::ImageViewer(self.0.id, action)).and_capture())
    }
}

#[cfg(test)]
#[path = "image_viewer_tests.rs"]
mod tests;
