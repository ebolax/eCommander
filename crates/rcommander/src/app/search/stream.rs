//! A search of the dialog as an iced task: started off the window's thread, its events handed
//! to the dialog in batches of what is ready, so a fast search costs few redraws. A search whose
//! events end without its `Finished` - its task died - is closed here with one, as stopped, so
//! the dialog does not wait on it for good (RC-110-29).

use iced::{
    Task,
    futures::{StreamExt, stream},
};
use rc_engine::{Engine, PanelId, SearchEvent, SearchHandle, SearchQuery, SearchStats};

use super::{SearchMsg, Update};
use crate::app::Message;

/// Events handed over in one message at most.
const BATCH: usize = 512;

pub(super) enum Scope {
    Folders(PanelId, Vec<String>),
    Selected(rc_engine::VfsPath, rc_engine::Selection),
}

impl Scope {
    pub(super) async fn start(
        &self,
        engine: &Engine,
        query: &SearchQuery,
    ) -> Result<SearchHandle, rc_engine::EngineError> {
        match self {
            Self::Folders(panel, paths) => engine.start_search(Some(*panel), paths, query).await,
            Self::Selected(folder, selection) => {
                engine.start_selected_search(folder, selection, query).await
            }
        }
    }
}

enum Step {
    Start {
        engine: Engine,
        scope: Scope,
        query: Box<SearchQuery>,
    },
    /// The search and the counts of its last progress.
    Running(SearchHandle, SearchStats),
    Done,
}

/// What the dialog hears after the search said `event` - nothing more (`None`): its task ended
/// without a `Finished` - at the counts `stats`, and the counts the search goes on with, `None`
/// once this was its last word.
fn heard(event: Option<SearchEvent>, stats: SearchStats) -> (SearchEvent, Option<SearchStats>) {
    match event {
        None => {
            let cancelled = true;
            (SearchEvent::Finished { stats, cancelled }, None)
        }
        Some(event) => {
            let goes_on = match &event {
                SearchEvent::Finished { .. } => None,
                SearchEvent::Progress { stats, .. } => Some(*stats),
                _ => Some(stats),
            };
            (event, goes_on)
        }
    }
}

/// Searches `scope` for `query`; every batch carries
/// `generation`. The search stops when the dialog cancels it or the task is dropped.
pub(super) fn search(
    engine: Engine,
    scope: Scope,
    query: SearchQuery,
    generation: u64,
) -> Task<Message> {
    let start = Step::Start {
        engine,
        scope,
        query: Box::new(query),
    };
    let updates = stream::unfold(start, |step| async move {
        match step {
            Step::Start {
                engine,
                scope,
                query,
            } => match scope.start(&engine, &query).await {
                Ok(handle) => {
                    let started = Update::Started(handle.canceller());
                    Some((started, Step::Running(handle, SearchStats::default())))
                }
                Err(error) => Some((Update::Failed(error.code()), Step::Done)),
            },
            Step::Running(mut handle, stats) => {
                let (event, goes_on) = heard(handle.next().await, stats);
                let step = goes_on.map_or(Step::Done, |stats| Step::Running(handle, stats));
                Some((Update::Event(Box::new(event)), step))
            }
            Step::Done => None,
        }
    });
    Task::run(updates.ready_chunks(BATCH), move |batch| {
        Message::Search(SearchMsg::Updates(generation, batch))
    })
}
