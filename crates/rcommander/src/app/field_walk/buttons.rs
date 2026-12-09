//! Arrow navigation through question buttons, leaving text editing to the focused field.
use std::any::Any;

use super::*;
use crate::theme::focus::{Kind, State};

pub(in crate::app) fn arrow_key(chord: &Chord, scope: Option<Id>) -> Option<Vec<Effect>> {
    if !chord.is_plain() {
        return None;
    }
    let direction = match chord.key.as_str() {
        "ArrowLeft" => Direction::Left,
        "ArrowUp" => Direction::Up,
        "ArrowRight" => Direction::Right,
        "ArrowDown" => Direction::Down,
        _ => return None,
    };
    let survey = Buttons::new(direction);
    let task = match scope {
        Some(id) => operate(operation::scope(id, survey)).discard(),
        None => operate(survey).discard(),
    };
    Some(vec![Effect::Task(task)])
}

pub(super) struct Buttons {
    survey: Survey,
    direction: Direction,
    /// Focusable indices and actual layout bounds of enabled buttons in each card.
    buttons: Vec<Vec<(usize, Rectangle)>>,
}

#[derive(Clone, Copy)]
pub(super) enum Direction {
    Left,
    Right,
    Up,
    Down,
}

impl Direction {
    fn previous(self) -> bool {
        matches!(self, Self::Left | Self::Up)
    }

    /// Prefer buttons aligned with the current row/column, then the closest button in the
    /// requested direction. Do not wrap to the opposite edge of the dialog.
    fn target(self, buttons: &[(usize, Rectangle)], current: usize) -> Option<usize> {
        let from = buttons[current].1;
        buttons
            .iter()
            .enumerate()
            .filter_map(|(index, (_, to))| {
                let dx = to.center_x() - from.center_x();
                let dy = to.center_y() - from.center_y();
                let (forward, overlap, offset) = match self {
                    Self::Left | Self::Right => (
                        if matches!(self, Self::Left) {
                            from.x - (to.x + to.width)
                        } else {
                            to.x - (from.x + from.width)
                        },
                        from.y < to.y + to.height && to.y < from.y + from.height,
                        dy.abs(),
                    ),
                    Self::Up | Self::Down => (
                        if matches!(self, Self::Up) {
                            from.y - (to.y + to.height)
                        } else {
                            to.y - (from.y + from.height)
                        },
                        from.x < to.x + to.width && to.x < from.x + from.width,
                        dx.abs(),
                    ),
                };
                (index != current && forward >= -0.5).then_some((
                    index,
                    !overlap,
                    dx * dx + dy * dy,
                    offset,
                ))
            })
            .min_by(|a, b| {
                a.1.cmp(&b.1)
                    .then_with(|| a.2.total_cmp(&b.2))
                    .then_with(|| a.3.total_cmp(&b.3))
            })
            .map(|(index, ..)| index)
    }
}

impl Buttons {
    pub(super) fn new(direction: Direction) -> Self {
        Self {
            survey: Survey {
                back: false,
                cards: Cards::default(),
                fields: Vec::new(),
                focused: None,
            },
            direction,
            buttons: Vec::new(),
        }
    }
}

impl Operation for Buttons {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let (outer, card) = self.survey.cards.enter();
        if card {
            self.survey.fields.push(0);
            self.buttons.push(Vec::new());
        }
        operate(self);
        self.survey.cards.inside = outer;
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        self.survey.container(id, bounds);
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        self.survey.focusable(id, bounds, state);
    }

    fn custom(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
        if let Some(state) = state.downcast_ref::<State>()
            && state.kind() == Kind::Button
            && let Some(card) = self.survey.cards.inside
            && let Some(index) = self.survey.fields[card - 1].checked_sub(1)
        {
            // Stop reports its focusable immediately before its custom state.
            self.buttons[card - 1].push((index, bounds));
        }
    }

    fn finish(&self) -> Outcome<()> {
        let card = self.buttons.len();
        let Some(buttons) = self.buttons.last() else {
            return Outcome::None;
        };
        let focused = self.survey.focused.filter(|(at, _)| *at == card);
        let selected = focused.and_then(|(_, index)| buttons.iter().position(|b| b.0 == index));
        if focused.is_some() && selected.is_none() {
            return Outcome::None;
        }
        let target = match selected {
            Some(current) => self.direction.target(buttons, current),
            None => next(buttons.len(), None, self.direction.previous()),
        };
        match target {
            Some(to) => Outcome::Chain(Box::new(Move {
                cards: Cards::default(),
                card,
                to: buttons[to].0,
                seen: 0,
            })),
            None => Outcome::None,
        }
    }
}
