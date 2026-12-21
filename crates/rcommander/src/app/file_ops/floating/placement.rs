//! Prefer free space for the first pair. In a short window keep title bars accessible.
use iced::{Point, Rectangle, Size, advanced::layout::Node};

use super::{EDGE, HEAD, STEP, State, TOP};

impl State {
    pub(super) fn place(&mut self, size: Size, nodes: &mut [Node]) {
        let mut occupied = Vec::with_capacity(self.slots.len());
        for slot in &mut self.slots {
            let node = &mut nodes[slot.index];
            let card = node.size();
            let start = slot
                .position
                .unwrap_or_else(|| initial(size, card, &occupied));
            let position = clamp(start, size, card);
            slot.position = Some(position);
            node.move_to_mut(position);
            occupied.push(node.bounds());
        }
    }
}

fn clamp(p: Point, size: Size, card: Size) -> Point {
    Point::new(
        p.x.clamp(EDGE, (size.width - card.width - EDGE).max(EDGE)),
        p.y.clamp(TOP, (size.height - card.height - EDGE).max(TOP)),
    )
}

fn initial(size: Size, card: Size, occupied: &[Rectangle]) -> Point {
    let space = size.height - TOP - EDGE;
    let x = (size.width - card.width) / 2.0;
    let y = TOP + (space - card.height) / 2.0;
    let gap = 12.0;
    let origin = if space >= card.height * 2.0 + gap {
        Point::new(x - STEP / 2.0, y - (card.height + gap) / 2.0)
    } else if size.width >= card.width * 2.0 + gap + 2.0 * EDGE {
        Point::new(x - (card.width + gap) / 2.0, y)
    } else {
        Point::new(x, y)
    };
    for candidate in [
        origin,
        Point::new(origin.x + STEP, origin.y + card.height + gap),
        Point::new(origin.x + card.width + gap, origin.y),
        Point::new(EDGE, TOP),
        Point::new(size.width, TOP),
        Point::new(EDGE, size.height),
        Point::new(size.width, size.height),
    ] {
        let p = clamp(candidate, size, card);
        if occupied
            .iter()
            .all(|other| !other.intersects(&Rectangle::new(p, card)))
        {
            return p;
        }
    }
    let mut p = origin;
    for _ in 0..occupied.len() {
        let here = clamp(p, size, card);
        if occupied
            .iter()
            .all(|q| (q.x - here.x).abs() >= HEAD || (q.y - here.y).abs() >= HEAD)
        {
            return here;
        }
        p.y += STEP;
        if p.y + card.height > size.height - EDGE {
            p.y = TOP;
            p.x += STEP;
        }
    }
    p
}
