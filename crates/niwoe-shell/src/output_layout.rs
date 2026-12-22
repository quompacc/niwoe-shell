//! Where the monitors stand next to each other, in niri's logical pixels.
//!
//! niri takes any position, but the pointer only crosses where two monitors
//! touch, and a monitor that overlaps another is placed somewhere else. So
//! every arrangement made here has no overlap and no gap, and its top left
//! corner is 0, 0.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
    Above,
    Below,
}

impl Side {
    pub(crate) const ALL: [Side; 4] = [Side::Left, Side::Right, Side::Above, Side::Below];
}

impl Place {
    fn right(&self) -> i32 {
        self.x + self.width
    }

    fn bottom(&self) -> i32 {
        self.y + self.height
    }

    /// Shared length on both axes; negative is the distance between them.
    fn shared(&self, other: &Place) -> (i32, i32) {
        (
            self.right().min(other.right()) - self.x.max(other.x),
            self.bottom().min(other.bottom()) - self.y.max(other.y),
        )
    }

    fn overlaps(&self, other: &Place) -> bool {
        let (x, y) = self.shared(other);
        x > 0 && y > 0
    }

    fn touches(&self, other: &Place) -> bool {
        let (x, y) = self.shared(other);
        (x == 0 && y > 0) || (y == 0 && x > 0)
    }

    /// Next to `other` on `side`, on the other axis as near to `wanted`
    /// (this place's own top left) as they still share a quarter of the
    /// smaller edge. Close to equal edges or centres it snaps to them.
    fn next_to(&self, other: &Place, side: Side) -> Place {
        let along = |own: i32, length: i32, start: i32, other_length: i32| {
            let small = length.min(other_length);
            let share = (small / 4).max(1);
            let free = own.clamp(start - length + share, start + other_length - share);
            [0, (other_length - length) / 2, other_length - length]
                .into_iter()
                .map(|offset| start + offset)
                .filter(|edge| (edge - free).abs() <= small / 8)
                .min_by_key(|edge| (edge - free).abs())
                .unwrap_or(free)
        };
        let mut place = *self;
        match side {
            Side::Left | Side::Right => {
                place.x = if side == Side::Left {
                    other.x - self.width
                } else {
                    other.right()
                };
                place.y = along(self.y, self.height, other.y, other.height);
            }
            Side::Above | Side::Below => {
                place.y = if side == Side::Above {
                    other.y - self.height
                } else {
                    other.bottom()
                };
                place.x = along(self.x, self.width, other.x, other.width);
            }
        }
        place
    }
}

/// No overlap, and every monitor can be reached from every other.
fn sound(places: &[Place]) -> bool {
    let overlap = places
        .iter()
        .enumerate()
        .any(|(i, a)| places[i + 1..].iter().any(|b| a.overlaps(b)));
    if overlap || places.is_empty() {
        return !overlap;
    }
    let mut reached = vec![0];
    let mut next = 0;
    while let Some(&from) = reached.get(next) {
        for (i, place) in places.iter().enumerate() {
            if !reached.contains(&i) && places[from].touches(place) {
                reached.push(i);
            }
        }
        next += 1;
    }
    reached.len() == places.len()
}

/// Falls back to one row when `places` is not sound; moves it to 0, 0.
fn settled(mut places: Vec<Place>) -> Vec<Place> {
    if !sound(&places) {
        let mut order: Vec<usize> = (0..places.len()).collect();
        order.sort_by_key(|&i| (places[i].x, places[i].y));
        let mut x = 0;
        for i in order {
            places[i].x = x;
            places[i].y = 0;
            x = places[i].right();
        }
    }
    let left = places.iter().map(|p| p.x).min().unwrap_or(0);
    let top = places.iter().map(|p| p.y).min().unwrap_or(0);
    for place in &mut places {
        place.x -= left;
        place.y -= top;
    }
    places
}

/// Everything right of (or below) `index` moves by `dx` (`dy`).
fn shifted(places: &[Place], index: usize, dx: i32, dy: i32) -> Vec<Place> {
    let old = places[index];
    let mut places = places.to_vec();
    for (i, place) in places.iter_mut().enumerate() {
        if i != index && place.x >= old.right() {
            place.x += dx;
        }
        if i != index && place.y >= old.bottom() {
            place.y += dy;
        }
    }
    places
}

/// Monitor `index` has a new size (mode, scale, rotation).
pub(crate) fn resized(places: &[Place], index: usize, width: i32, height: i32) -> Vec<Place> {
    let Some(old) = places.get(index).copied() else {
        return places.to_vec();
    };
    let mut new = shifted(places, index, width - old.width, height - old.height);
    new[index].width = width;
    new[index].height = height;
    settled(new)
}

/// All monitors but `index`, without the gap it leaves.
fn without(places: &[Place], index: usize) -> Vec<Place> {
    let old = places[index];
    let drop = |mut all: Vec<Place>| {
        all.remove(index);
        all
    };
    [(0, 0), (-old.width, 0), (0, -old.height)]
        .into_iter()
        .map(|(dx, dy)| drop(shifted(places, index, dx, dy)))
        .find(|rest| sound(rest))
        .unwrap_or_else(|| settled(drop(places.to_vec())))
}

fn with(mut rest: Vec<Place>, index: usize, place: Place) -> Vec<Place> {
    rest.insert(index, place);
    settled(rest)
}

/// Monitor `index` stands outermost on `side`, centred to its neighbour.
pub(crate) fn beside(places: &[Place], index: usize, side: Side) -> Vec<Place> {
    if places.len() < 2 || index >= places.len() {
        return places.to_vec();
    }
    let rest = without(places, index);
    let neighbour = match side {
        Side::Left => rest.iter().min_by_key(|p| p.x),
        Side::Right => rest.iter().max_by_key(|p| p.right()),
        Side::Above => rest.iter().min_by_key(|p| p.y),
        Side::Below => rest.iter().max_by_key(|p| p.bottom()),
    };
    let Some(neighbour) = neighbour.copied() else {
        return places.to_vec();
    };
    let mut place = places[index];
    place.x = neighbour.x + (neighbour.width - place.width) / 2;
    place.y = neighbour.y + (neighbour.height - place.height) / 2;
    let place = place.next_to(&neighbour, side);
    with(rest, index, place)
}

/// Monitor `index` was dropped with its top left at `x`, `y`: it goes to the
/// nearest free place that touches another one. Dropped onto another, it
/// goes past it in the direction it was moved: that is how two are swapped.
pub(crate) fn dropped(places: &[Place], index: usize, x: i32, y: i32) -> Vec<Place> {
    if places.len() < 2 || index >= places.len() {
        return places.to_vec();
    }
    let rest = without(places, index);
    let wanted = Place {
        x,
        y,
        ..places[index]
    };
    let (dx, dy) = (x - places[index].x, y - places[index].y);
    let ahead = match (dx.abs() >= dy.abs(), dx > 0, dy > 0) {
        (true, true, _) => Side::Right,
        (true, false, _) => Side::Left,
        (false, _, true) => Side::Below,
        (false, _, false) => Side::Above,
    };
    let (middle_x, middle_y) = (x + wanted.width / 2, y + wanted.height / 2);
    let onto = rest
        .iter()
        .find(|p| (p.x..p.right()).contains(&middle_x) && (p.y..p.bottom()).contains(&middle_y))
        .map(|other| wanted.next_to(other, ahead));
    let free = |place: &Place| !rest.iter().any(|other| other.overlaps(place));
    if let Some(place) = onto.filter(free) {
        return with(rest, index, place);
    }
    let nearest = rest
        .iter()
        .flat_map(|other| Side::ALL.map(|side| wanted.next_to(other, side)))
        .filter(free)
        .min_by_key(|place| {
            let (dx, dy) = (i64::from(place.x - x), i64::from(place.y - y));
            dx * dx + dy * dy
        });
    match nearest {
        Some(place) => with(rest, index, place),
        None => places.to_vec(),
    }
}

/// The side on which monitor `index` stands beyond all others.
pub(crate) fn side_of(places: &[Place], index: usize) -> Option<Side> {
    let own = places.get(index)?;
    if places.len() < 2 {
        return None;
    }
    let beyond = |test: &dyn Fn(&Place) -> bool| {
        places
            .iter()
            .enumerate()
            .all(|(i, place)| i == index || test(place))
    };
    Side::ALL.into_iter().find(|side| match side {
        Side::Left => beyond(&|p| own.right() <= p.x),
        Side::Right => beyond(&|p| own.x >= p.right()),
        Side::Above => beyond(&|p| own.bottom() <= p.y),
        Side::Below => beyond(&|p| own.y >= p.bottom()),
    })
}

#[cfg(test)]
#[path = "output_layout_tests.rs"]
mod tests;
