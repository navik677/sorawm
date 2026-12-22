//! Dwindle tiling layout engine.
//!
//! Pure logic, no compositor dependencies: a binary tree of splits whose
//! leaves carry stable window ids. The compositor maps its windows to ids
//! and assigns geometry via [`Layout::for_each_window`].

use smithay::utils::{Logical, Point, Rectangle, Size};

/// Stable identifier of a tiled window.
pub type WindowId = u64;

/// Available tiling layout algorithms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LayoutMode {
    /// Spiral dwindle tree (the original Hyprland-style layout).
    #[default]
    Spiral,
    /// One master window on the left, remaining windows stacked on the right.
    Master,
    /// Uniform grid of windows.
    Grid,
}

impl LayoutMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Spiral => "spiral",
            Self::Master => "master",
            Self::Grid => "grid",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.to_lowercase().as_str() {
            "spiral" | "dwindle" => Some(Self::Spiral),
            "master" => Some(Self::Master),
            "grid" => Some(Self::Grid),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Spiral => Self::Master,
            Self::Master => Self::Grid,
            Self::Grid => Self::Spiral,
        }
    }
}

/// Direction in which a split container divides its area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// Children are placed side by side (left/right).
    Horizontal,
    /// Children are stacked (top/bottom).
    Vertical,
}

/// Direction of a focus/swap request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// Finds the window next to `from` in `direction`: the closest one beyond
/// that edge, preferring windows that share the perpendicular span. Windows
/// overlapping `from` (floating ones) count when nothing lies beyond it.
pub fn neighbour(
    rects: &[(WindowId, Rectangle<i32, Logical>)],
    from: WindowId,
    direction: Direction,
) -> Option<WindowId> {
    let origin = rects.iter().find(|(id, _)| *id == from)?.1;
    // (start, end) along the direction, growing away from the origin, and
    // (start, end) across it.
    let spans = |r: Rectangle<i32, Logical>| {
        let (x0, y0) = (r.loc.x, r.loc.y);
        let (x1, y1) = (x0 + r.size.w, y0 + r.size.h);
        match direction {
            Direction::Left => ((-x1, -x0), (y0, y1)),
            Direction::Right => ((x0, x1), (y0, y1)),
            Direction::Up => ((-y1, -y0), (x0, x1)),
            Direction::Down => ((y0, y1), (x0, x1)),
        }
    };
    let (along, across) = spans(origin);
    let score = |rect: Rectangle<i32, Logical>| {
        let (a, c) = spans(rect);
        let apart = (c.0 - across.1).max(across.0 - c.1).max(-1) >= 0;
        let offset = ((c.0 + c.1) - (across.0 + across.1)).abs();
        (apart, a.0 - along.1, offset)
    };
    let others = || rects.iter().filter(|(id, _)| *id != from);
    others()
        .filter(|(_, rect)| spans(*rect).0.0 >= along.1)
        .min_by_key(|(_, rect)| score(*rect))
        .or_else(|| {
            others()
                .filter(|(_, rect)| {
                    let a = spans(*rect).0;
                    rect.overlaps(origin) && a.0 + a.1 > along.0 + along.1
                })
                .min_by_key(|(_, rect)| {
                    let a = spans(*rect).0;
                    a.0 + a.1
                })
        })
        .map(|(id, _)| *id)
}

/// A node of the layout tree.
#[derive(Debug, Clone)]
pub enum Node {
    /// A tiled window.
    Leaf(WindowId),
    /// Two children dividing an area by `ratio`.
    Split(Split),
}

/// A split container: `first` gets `ratio` of the area, `second` the rest.
#[derive(Debug, Clone)]
pub struct Split {
    pub orientation: Orientation,
    pub first: Box<Node>,
    pub second: Box<Node>,
    /// Fraction of the divided axis given to `first`, clamped to 0.1..=0.9.
    pub ratio: f32,
}

impl Split {
    fn new(orientation: Orientation, first: Node, second: Node) -> Self {
        Self {
            orientation,
            first: Box::new(first),
            second: Box::new(second),
            ratio: 0.5,
        }
    }
}

/// The dwindle layout of one workspace.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    root: Option<Node>,
    focus: Option<WindowId>,
    /// Gap between adjacent leaves in logical pixels; every leaf rect is
    /// inset by `gap_inner / 2` on each side.
    gap_inner: i32,
    /// Extra margin around the whole tiling area, in logical pixels.
    gap_outer: i32,
    /// Active tiling mode for this workspace.
    mode: LayoutMode,
}

impl Layout {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mode(&self) -> LayoutMode {
        self.mode
    }

    /// Changes the tiling algorithm; geometry is recomputed on the next
    /// layout pass.
    pub fn set_mode(&mut self, mode: LayoutMode) {
        self.mode = mode;
    }

    /// Legacy single-gap setter: `gap` between windows plus a `gap / 2`
    /// border around the zone (same as before the appearance split).
    #[allow(dead_code)]
    pub fn set_gap(&mut self, gap: i32) {
        self.gap_inner = gap.max(0);
        self.gap_outer = 0;
    }

    /// Sets independent inner (between windows) and outer (around the
    /// tiling area) gaps.
    pub fn set_gaps(&mut self, gaps_in: i32, gaps_out: i32) {
        self.gap_inner = gaps_in.max(0);
        self.gap_outer = gaps_out.max(0);
    }

    /// Whether the tree contains `window`.
    pub fn contains(&self, window: WindowId) -> bool {
        self.root
            .as_ref()
            .is_some_and(|root| node_contains(root, window))
    }

    /// The currently focused window, if any.
    pub fn focus(&self) -> Option<WindowId> {
        self.focus
    }

    /// Sets the focused window without restructuring the tree.
    pub fn set_focus(&mut self, window: WindowId) {
        if self.contains(window) {
            self.focus = Some(window);
        }
    }

    /// Inserts `window` next to the focused one (dwindle behavior).
    ///
    /// Without a focus (or with a stale one) the window is appended as the
    /// second child of the root. The inserted window becomes focused.
    pub fn insert(&mut self, window: WindowId, focus: Option<WindowId>, orientation: Orientation) {
        let mut wrapped = false;
        if let (Some(root), Some(f)) = (&mut self.root, focus)
            && node_contains(root, f)
        {
            wrapped = insert_at(root, window, f, orientation);
        }
        if !wrapped {
            let leaf = Node::Leaf(window);
            self.root = Some(match self.root.take() {
                Some(root) => Node::Split(Split::new(orientation, root, leaf)),
                None => leaf,
            });
        }
        self.focus = Some(window);
    }

    /// Removes `window` from the tree, collapsing the split that held it.
    ///
    /// Returns whether the window was present.
    pub fn remove(&mut self, window: WindowId) -> bool {
        let removed = match &mut self.root {
            Some(Node::Leaf(id)) if *id == window => {
                self.root = None;
                true
            }
            Some(root) => remove_at(root, window),
            None => false,
        };
        if self.focus == Some(window) {
            self.focus = None;
        }
        removed
    }

    /// Exchanges the positions of two windows, keeping the tree structure.
    ///
    /// Returns whether both windows were present.
    pub fn swap(&mut self, a: WindowId, b: WindowId) -> bool {
        if a == b {
            return false;
        }
        let mut hit = [false, false];
        if let Some(root) = &mut self.root {
            swap_ids(root, a, b, &mut hit);
        }
        hit[0] && hit[1]
    }

    /// Tile nearest to `pos` and the side of it that `pos` is on: where a
    /// window dropped there belongs.
    pub fn drop_target(
        &self,
        area: Rectangle<i32, Logical>,
        pos: Point<f64, Logical>,
    ) -> Option<(WindowId, Direction)> {
        let mut nearest: Option<(f64, WindowId, Rectangle<f64, Logical>)> = None;
        self.for_each_window(area, |id, rect| {
            let rect = rect.to_f64();
            let off = pos - pos.constrain(rect);
            let distance = off.x * off.x + off.y * off.y;
            if nearest.is_none_or(|(best, ..)| distance < best) {
                nearest = Some((distance, id, rect));
            }
        });
        let (_, id, rect) = nearest?;
        // Offset from the center, relative to the size of the tile.
        let x = (pos.x - rect.loc.x) / rect.size.w.max(1.0) - 0.5;
        let y = (pos.y - rect.loc.y) / rect.size.h.max(1.0) - 0.5;
        let side = match (x.abs() >= y.abs(), x < 0.0, y < 0.0) {
            (true, true, _) => Direction::Left,
            (true, false, _) => Direction::Right,
            (false, _, true) => Direction::Up,
            (false, _, false) => Direction::Down,
        };
        Some((id, side))
    }

    /// Splits the tile of `target` and puts `window` on the given side of it.
    /// The inserted window becomes focused. Returns whether `target` exists.
    pub fn insert_beside(&mut self, window: WindowId, target: WindowId, side: Direction) -> bool {
        if !self.contains(target) {
            return false;
        }
        let orientation = match side {
            Direction::Left | Direction::Right => Orientation::Horizontal,
            Direction::Up | Direction::Down => Orientation::Vertical,
        };
        self.insert(window, Some(target), orientation);
        if matches!(side, Direction::Left | Direction::Up) {
            // `insert` puts the new window second.
            self.swap(window, target);
        }
        true
    }

    /// Moves the split borders next to `window` by the given pixels: the one
    /// after the window if there is one, otherwise the one before it.
    pub fn resize(&mut self, window: WindowId, dx: i32, dy: i32, area: Size<i32, Logical>) {
        for (after, before, delta) in [
            (Direction::Right, Direction::Left, dx),
            (Direction::Down, Direction::Up, dy),
        ] {
            if delta != 0 {
                let _ = self.move_edge(window, after, delta, area)
                    || self.move_edge(window, before, delta, area);
            }
        }
    }

    /// Moves the border on one side of `window` by `delta` pixels. Returns
    /// whether that side has a movable border: the edge of the screen is none,
    /// and only the spiral layout has adjustable splits.
    pub fn move_edge(
        &mut self,
        window: WindowId,
        side: Direction,
        delta: i32,
        area: Size<i32, Logical>,
    ) -> bool {
        let (axis, span, in_first) = match side {
            Direction::Left => (Orientation::Horizontal, area.w, false),
            Direction::Right => (Orientation::Horizontal, area.w, true),
            Direction::Up => (Orientation::Vertical, area.h, false),
            Direction::Down => (Orientation::Vertical, area.h, true),
        };
        let span = span - self.gap_outer * 2;
        self.mode == LayoutMode::Spiral
            && span > 0
            && self.root.as_mut().is_some_and(|root| {
                resize_split(root, window, axis, span as f32, delta as f32, in_first)
            })
    }

    /// Flips the orientation of the split directly holding `window`.
    pub fn toggle_split(&mut self, window: WindowId) -> bool {
        self.root
            .as_mut()
            .is_some_and(|root| flip_parent(root, window))
    }

    /// Moves focus to the next/previous window in tree order (wrapping).
    ///
    /// `delta` is +1 for next, -1 for previous. Returns the new focus.
    // The compositor's focus cycling also includes floating windows, so this
    // helper is only exercised by unit tests for now.
    #[allow(dead_code)]
    pub fn cycle_focus(&mut self, delta: i32) -> Option<WindowId> {
        let order = self.order();
        if order.is_empty() {
            self.focus = None;
            return None;
        }
        let current = self.focus.and_then(|f| order.iter().position(|w| *w == f));
        let len = order.len() as i32;
        let idx = match current {
            Some(i) => (i as i32 + delta).rem_euclid(len) as usize,
            None => 0,
        };
        self.focus = Some(order[idx]);
        self.focus
    }

    /// Windows in tree (visual) order.
    pub fn order(&self) -> Vec<WindowId> {
        let mut out = Vec::new();
        if let Some(root) = &self.root {
            collect_leaves(root, &mut out);
        }
        out
    }

    /// Calls `f` with every window and the area it should occupy.
    pub fn for_each_window(
        &self,
        area: Rectangle<i32, Logical>,
        mut f: impl FnMut(WindowId, Rectangle<i32, Logical>),
    ) {
        let Some(root) = &self.root else {
            return;
        };
        let area = self.inset_outer(area);
        match self.mode {
            LayoutMode::Spiral => assign(root, area, self.gap_inner, &mut f),
            LayoutMode::Master => {
                let order: Vec<WindowId> = self.order();
                assign_master(&order, area, self.gap_inner, &mut f);
            }
            LayoutMode::Grid => {
                let order: Vec<WindowId> = self.order();
                assign_grid(&order, area, self.gap_inner, &mut f);
            }
        }
    }
}

fn node_contains(node: &Node, window: WindowId) -> bool {
    match node {
        Node::Leaf(id) => *id == window,
        Node::Split(s) => node_contains(&s.first, window) || node_contains(&s.second, window),
    }
}

/// Moves the border of the innermost split along `axis` that has `window` in
/// its first (`in_first`) or second child. Returns whether one was found.
fn resize_split(
    node: &mut Node,
    window: WindowId,
    axis: Orientation,
    span: f32,
    delta: f32,
    in_first: bool,
) -> bool {
    let Node::Split(s) = node else {
        return false;
    };
    let first = node_contains(&s.first, window);
    if !first && !node_contains(&s.second, window) {
        return false;
    }
    let along = s.orientation == axis;
    let child = if first { &mut s.first } else { &mut s.second };
    let child_span = match (along, first) {
        (false, _) => span,
        (true, true) => span * s.ratio,
        (true, false) => span * (1.0 - s.ratio),
    };
    if resize_split(child, window, axis, child_span, delta, in_first) {
        return true;
    }
    if along && first == in_first && span > 0.0 {
        s.ratio = (s.ratio + delta / span).clamp(0.1, 0.9);
        return true;
    }
    false
}

fn flip_parent(node: &mut Node, window: WindowId) -> bool {
    let Node::Split(s) = node else {
        return false;
    };
    let holds = |child: &Node| matches!(child, Node::Leaf(id) if *id == window);
    if holds(&s.first) || holds(&s.second) {
        s.orientation = match s.orientation {
            Orientation::Horizontal => Orientation::Vertical,
            Orientation::Vertical => Orientation::Horizontal,
        };
        return true;
    }
    flip_parent(&mut s.first, window) || flip_parent(&mut s.second, window)
}

/// Wraps the leaf `focus` into a new split with `window` as the second child.
/// Returns false when the focus leaf was not found.
fn insert_at(node: &mut Node, window: WindowId, focus: WindowId, orientation: Orientation) -> bool {
    match node {
        Node::Leaf(id) if *id == focus => {
            let old = std::mem::replace(node, Node::Leaf(window));
            *node = Node::Split(Split::new(orientation, old, Node::Leaf(window)));
            true
        }
        Node::Leaf(_) => false,
        Node::Split(s) => {
            insert_at(&mut s.first, window, focus, orientation)
                || insert_at(&mut s.second, window, focus, orientation)
        }
    }
}

/// Removes `window` from the subtree, fixing up splits in place.
/// Returns whether the window was found. When a direct child leaf matched,
/// the node itself is replaced by the other child.
fn remove_at(node: &mut Node, window: WindowId) -> bool {
    match node {
        Node::Leaf(id) => *id == window,
        Node::Split(s) => {
            if matches!(*s.first, Node::Leaf(id) if id == window) {
                let sibling = std::mem::replace(&mut *s.second, Node::Leaf(0));
                *node = sibling;
                return true;
            }
            if matches!(*s.second, Node::Leaf(id) if id == window) {
                let sibling = std::mem::replace(&mut *s.first, Node::Leaf(0));
                *node = sibling;
                return true;
            }
            // Deeper match: the child already replaced itself with its sibling.
            remove_at(&mut s.first, window) || remove_at(&mut s.second, window)
        }
    }
}

fn swap_ids(node: &mut Node, a: WindowId, b: WindowId, hit: &mut [bool; 2]) {
    match node {
        Node::Leaf(id) => {
            if *id == a {
                *id = b;
                hit[0] = true;
            } else if *id == b {
                *id = a;
                hit[1] = true;
            }
        }
        Node::Split(s) => {
            swap_ids(&mut s.first, a, b, hit);
            if !hit[0] || !hit[1] {
                swap_ids(&mut s.second, a, b, hit);
            }
        }
    }
}

fn collect_leaves(node: &Node, out: &mut Vec<WindowId>) {
    match node {
        Node::Leaf(id) => out.push(*id),
        Node::Split(s) => {
            collect_leaves(&s.first, out);
            collect_leaves(&s.second, out);
        }
    }
}

fn assign(
    node: &Node,
    area: Rectangle<i32, Logical>,
    gap: i32,
    f: &mut impl FnMut(WindowId, Rectangle<i32, Logical>),
) {
    match node {
        Node::Leaf(id) => {
            if gap <= 0 {
                f(*id, area);
                return;
            }
            // Inset by gap/2 on every side; when the area is smaller than
            // the gap, keep the window inside the area instead of shifting
            // it outside.
            let (loc, size) = if area.size.w > gap && area.size.h > gap {
                let inset = gap / 2;
                (
                    area.loc + Point::from((inset, inset)),
                    Size::from((area.size.w - gap, area.size.h - gap)),
                )
            } else {
                (
                    area.loc,
                    Size::from((area.size.w.max(0), area.size.h.max(0))),
                )
            };
            f(*id, Rectangle::new(loc, size));
        }
        Node::Split(s) => {
            let ratio = s.ratio.clamp(0.1, 0.9);
            let (aw, ah) = (area.size.w, area.size.h);
            // Split along the axis while keeping at least 1 px for the
            // second child; areas of 1 px or less cannot be split.
            let split = |span: i32| -> i32 {
                if span <= 1 {
                    span.max(0)
                } else {
                    ((span as f32) * ratio)
                        .round()
                        .clamp(1.0, span as f32 - 1.0) as i32
                }
            };
            let (a, b) = match s.orientation {
                Orientation::Horizontal => {
                    let w = split(aw);
                    (
                        Rectangle::new(area.loc, Size::from((w, ah))),
                        Rectangle::new(area.loc + Point::from((w, 0)), Size::from((aw - w, ah))),
                    )
                }
                Orientation::Vertical => {
                    let h = split(ah);
                    (
                        Rectangle::new(area.loc, Size::from((aw, h))),
                        Rectangle::new(area.loc + Point::from((0, h)), Size::from((aw, ah - h))),
                    )
                }
            };
            assign(&s.first, a, gap, f);
            assign(&s.second, b, gap, f);
        }
    }
}

impl Layout {
    fn inset_outer(&self, area: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
        let inset = self.gap_outer.max(0);
        if inset == 0 {
            return area;
        }
        let w = (area.size.w - inset * 2).max(0);
        let h = (area.size.h - inset * 2).max(0);
        Rectangle::new(area.loc + Point::from((inset, inset)), Size::from((w, h)))
    }
}

fn leaf_rect(
    cell: Rectangle<i32, Logical>,
    gap: i32,
    f: &mut impl FnMut(WindowId, Rectangle<i32, Logical>),
    id: WindowId,
) {
    if gap <= 0 {
        f(id, cell);
        return;
    }
    let (loc, size) = if cell.size.w > gap && cell.size.h > gap {
        let inset = gap / 2;
        (
            cell.loc + Point::from((inset, inset)),
            Size::from((cell.size.w - gap, cell.size.h - gap)),
        )
    } else {
        (
            cell.loc,
            Size::from((cell.size.w.max(0), cell.size.h.max(0))),
        )
    };
    f(id, Rectangle::new(loc, size));
}

fn split_span(start: i32, total: i32, index: i32, parts: i32) -> (i32, i32) {
    if parts <= 0 {
        return (start, 0);
    }
    let a = ((total as f32) * (index as f32) / (parts as f32)).round() as i32;
    let b = ((total as f32) * ((index + 1) as f32) / (parts as f32)).round() as i32;
    (start + a, (b - a).max(0))
}

fn assign_master(
    order: &[WindowId],
    area: Rectangle<i32, Logical>,
    gap: i32,
    f: &mut impl FnMut(WindowId, Rectangle<i32, Logical>),
) {
    let Some((&master, rest)) = order.split_first() else {
        return;
    };
    if rest.is_empty() {
        leaf_rect(area, gap, f, master);
        return;
    }
    let master_w = if area.size.w <= 1 {
        area.size.w
    } else {
        ((area.size.w as f32) * 0.6)
            .round()
            .clamp(1.0, area.size.w as f32 - 1.0) as i32
    };
    leaf_rect(
        Rectangle::new(area.loc, Size::from((master_w, area.size.h))),
        gap,
        f,
        master,
    );
    let col_x = area.loc.x + master_w;
    let col_w = area.size.w - master_w;
    let count = rest.len() as i32;
    for (index, &id) in rest.iter().enumerate() {
        let (dy, h) = split_span(area.loc.y, area.size.h, index as i32, count);
        leaf_rect(
            Rectangle::new(Point::from((col_x, dy)), Size::from((col_w, h))),
            gap,
            f,
            id,
        );
    }
}

fn assign_grid(
    order: &[WindowId],
    area: Rectangle<i32, Logical>,
    gap: i32,
    f: &mut impl FnMut(WindowId, Rectangle<i32, Logical>),
) {
    let count = order.len() as i32;
    if count == 0 {
        return;
    }
    let cols = (count as f32).sqrt().ceil() as i32;
    let cols = cols.max(1);
    let rows = ((count + cols - 1) / cols).max(1);
    for (index, &id) in order.iter().enumerate() {
        let index = index as i32;
        let col = index % cols;
        let row = index / cols;
        let (dx, w) = split_span(area.loc.x, area.size.w, col, cols);
        let (dy, h) = split_span(area.loc.y, area.size.h, row, rows);
        leaf_rect(
            Rectangle::new(Point::from((dx, dy)), Size::from((w, h))),
            gap,
            f,
            id,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(w: i32, h: i32) -> Rectangle<i32, Logical> {
        Rectangle::from_size(Size::from((w, h)))
    }

    fn rects(layout: &Layout, w: i32, h: i32) -> Vec<(WindowId, Rectangle<i32, Logical>)> {
        let mut out = Vec::new();
        layout.for_each_window(area(w, h), |id, r| out.push((id, r)));
        out
    }

    #[test]
    fn insert_into_empty_tree_covers_area() {
        let mut l = Layout::new();
        l.insert(1, None, Orientation::Horizontal);
        assert_eq!(l.order(), vec![1]);
        let rs = rects(&l, 100, 50);
        assert_eq!(rs, vec![(1, area(100, 50))]);
    }

    #[test]
    fn second_window_splits_focused_in_half() {
        let mut l = Layout::new();
        l.insert(1, None, Orientation::Horizontal);
        l.insert(2, Some(1), Orientation::Horizontal);
        assert_eq!(l.order(), vec![1, 2]);
        let rs = rects(&l, 100, 50);
        assert_eq!(rs[0].1.size.w, 50);
        assert_eq!(rs[1].1.loc.x, 50);
        assert_eq!(rs[0].1.size.h, 50);
    }

    #[test]
    fn vertical_split_stacks() {
        let mut l = Layout::new();
        l.insert(1, None, Orientation::Vertical);
        l.insert(2, Some(1), Orientation::Vertical);
        let rs = rects(&l, 100, 80);
        assert_eq!(rs[0].1.size.h, 40);
        assert_eq!(rs[1].1.loc.y, 40);
    }

    #[test]
    fn insert_without_focus_appends() {
        let mut l = Layout::new();
        l.insert(1, None, Orientation::Horizontal);
        l.insert(2, None, Orientation::Horizontal);
        l.insert(3, Some(99), Orientation::Horizontal); // stale focus
        assert_eq!(l.order(), vec![1, 2, 3]);
    }

    #[test]
    fn remove_collapses_split() {
        let mut l = Layout::new();
        for id in 1..=3 {
            l.insert(id, Some(id - 1), Orientation::Horizontal);
        }
        l.insert(4, Some(3), Orientation::Vertical);
        assert!(l.remove(2));
        assert_eq!(l.order(), vec![1, 3, 4]);
        // Remaining tree fully covers the area.
        let rs = rects(&l, 100, 50);
        let covered: i32 = rs.iter().map(|(_, r)| r.size.w * r.size.h).sum();
        assert_eq!(covered, 100 * 50);
        assert!(!l.remove(99));
    }

    #[test]
    fn remove_last_window_empties_tree() {
        let mut l = Layout::new();
        l.insert(1, None, Orientation::Horizontal);
        assert!(l.remove(1));
        assert!(l.order().is_empty());
        assert_eq!(l.focus(), None);
    }

    #[test]
    fn cycle_focus_wraps() {
        let mut l = Layout::new();
        for id in 1..=3 {
            l.insert(id, Some(id - 1), Orientation::Horizontal);
        }
        assert_eq!(l.cycle_focus(1), Some(1)); // focus is 3 after inserts, wraps to first
        assert_eq!(l.cycle_focus(1), Some(2));
        assert_eq!(l.cycle_focus(1), Some(3));
        assert_eq!(l.cycle_focus(-1), Some(2));
    }

    #[test]
    fn swap_exchanges_positions() {
        let mut l = Layout::new();
        for id in 1..=3 {
            l.insert(id, Some(id - 1), Orientation::Horizontal);
        }
        assert!(l.swap(1, 3));
        assert_eq!(l.order(), vec![3, 2, 1]);
        let rs = rects(&l, 100, 10);
        assert_eq!(rs[0].0, 3);
        assert!(!l.swap(1, 99));
    }

    #[test]
    fn ratio_assigns_proportional_area() {
        let mut l = Layout::new();
        l.insert(1, None, Orientation::Horizontal);
        l.insert(2, Some(1), Orientation::Horizontal);
        if let Some(Node::Split(Split { ratio, .. })) = &mut l.root {
            *ratio = 0.25;
        }
        let rs = rects(&l, 100, 10);
        assert_eq!(rs[0].1.size.w, 25);
        assert_eq!(rs[1].1.size.w, 75);
        assert_eq!(rs[1].1.loc.x, 25);
    }

    #[test]
    fn gap_insets_each_window() {
        let mut l = Layout::new();
        l.set_gap(4);
        l.insert(1, None, Orientation::Horizontal);
        l.insert(2, Some(1), Orientation::Horizontal);
        let rs = rects(&l, 100, 50);
        // Each 50x50 half is inset by 2 on every side.
        assert_eq!(rs[0].1.loc, Point::from((2, 2)));
        assert_eq!(rs[0].1.size, Size::from((46, 46)));
        assert_eq!(rs[1].1.loc, Point::from((52, 2)));
        // Adjacent windows end up `gap` apart: 52 - (2 + 46) = 4.
        assert_eq!(rs[1].1.loc.x - (rs[0].1.loc.x + rs[0].1.size.w), 4);
    }

    #[test]
    fn gap_zero_covers_area_exactly() {
        let mut l = Layout::new();
        l.insert(1, None, Orientation::Horizontal);
        l.insert(2, Some(1), Orientation::Horizontal);
        let rs = rects(&l, 100, 50);
        let covered: i32 = rs.iter().map(|(_, r)| r.size.w * r.size.h).sum();
        assert_eq!(covered, 100 * 50);
    }

    #[test]
    fn separate_inner_and_outer_gaps() {
        let mut l = Layout::new();
        l.set_gaps(6, 10);
        l.insert(1, None, Orientation::Horizontal);
        l.insert(2, Some(1), Orientation::Horizontal);
        let rs = rects(&l, 100, 50);
        // Outer gap 10 + half inner gap 3 on each side.
        assert_eq!(rs[0].1.loc, Point::from((13, 13)));
        // Two 40px columns divide the 80px inner width; each inset by 3.
        assert_eq!(rs[0].1.size, Size::from((34, 24)));
        assert_eq!(rs[1].1.loc.x, 53);
        assert_eq!(rs[1].1.loc.x - (rs[0].1.loc.x + rs[0].1.size.w), 6);
    }

    #[test]
    fn gap_larger_than_area_stays_inside_area() {
        let mut l = Layout::new();
        l.set_gap(10);
        l.insert(1, None, Orientation::Horizontal);
        for (w, h) in [(4, 4), (1, 1), (0, 0), (20, 4)] {
            let rs = rects(&l, w, h);
            let r = rs[0].1;
            assert!(r.loc.x >= 0 && r.loc.y >= 0);
            assert!(r.loc.x + r.size.w <= w && r.loc.y + r.size.h <= h);
            assert!(r.size.w >= 0 && r.size.h >= 0);
        }
    }

    #[test]
    fn tiny_areas_do_not_panic() {
        let mut l = Layout::new();
        l.insert(1, None, Orientation::Horizontal);
        l.insert(2, Some(1), Orientation::Horizontal);
        for (w, h) in [(0, 0), (1, 1), (1, 10), (10, 1), (2, 2)] {
            let rs = rects(&l, w, h);
            assert_eq!(rs.len(), 2);
            for (_, r) in rs {
                assert!(r.size.w >= 0 && r.size.h >= 0);
                assert!(r.size.w <= w && r.size.h <= h);
            }
        }
    }

    #[test]
    fn nested_splits_cover_area_without_overlap() {
        let mut l = Layout::new();
        l.insert(1, None, Orientation::Horizontal);
        l.insert(2, Some(1), Orientation::Vertical);
        l.insert(3, Some(2), Orientation::Horizontal);
        let rs = rects(&l, 100, 100);
        assert_eq!(rs.len(), 3);
        // Every rect is inside the area and rects do not overlap.
        for (_, r) in &rs {
            assert!(r.loc.x >= 0 && r.loc.y >= 0);
            assert!(r.loc.x + r.size.w <= 100 && r.loc.y + r.size.h <= 100);
            assert!(r.size.w > 0 && r.size.h > 0);
        }
        let total: i32 = rs.iter().map(|(_, r)| r.size.w * r.size.h).sum();
        assert_eq!(total, 100 * 100);
    }

    #[test]
    fn master_layout_places_master_left_and_stacks_rest() {
        let mut l = Layout::new();
        l.set_mode(LayoutMode::Master);
        for id in 1..=3 {
            l.insert(id, Some(id - 1), Orientation::Horizontal);
        }
        let rs = rects(&l, 100, 60);
        // First window gets 60% width and full height.
        assert_eq!(rs[0].0, 1);
        assert_eq!(
            rs[0].1,
            Rectangle::new(Point::from((0, 0)), Size::from((60, 60)))
        );
        // Remaining two split the right column vertically.
        assert_eq!(rs[1].1.loc, Point::from((60, 0)));
        assert_eq!(rs[1].1.size, Size::from((40, 30)));
        assert_eq!(rs[2].1.loc, Point::from((60, 30)));
        assert_eq!(rs[2].1.size, Size::from((40, 30)));
    }

    #[test]
    fn grid_layout_arranges_uniform_cells() {
        let mut l = Layout::new();
        l.set_mode(LayoutMode::Grid);
        for id in 1..=4 {
            l.insert(id, Some(id - 1), Orientation::Horizontal);
        }
        let rs = rects(&l, 100, 60);
        assert_eq!(rs.len(), 4);
        assert_eq!(
            rs[0].1,
            Rectangle::new(Point::from((0, 0)), Size::from((50, 30)))
        );
        assert_eq!(
            rs[3].1,
            Rectangle::new(Point::from((50, 30)), Size::from((50, 30)))
        );
    }

    /// 1 on the left, 2 above 3 on the right.
    fn three() -> Layout {
        let mut layout = Layout::new();
        layout.insert(1, None, Orientation::Horizontal);
        layout.insert(2, Some(1), Orientation::Horizontal);
        layout.insert(3, Some(2), Orientation::Vertical);
        layout
    }

    fn tiles_of(layout: &Layout) -> Vec<(WindowId, Rectangle<i32, Logical>)> {
        let mut out = Vec::new();
        layout.for_each_window(Rectangle::from_size((1000, 800).into()), |id, rect| {
            out.push((id, rect))
        });
        out
    }

    #[test]
    fn neighbour_follows_geometry() {
        let mut tiles = tiles_of(&three());
        assert_eq!(neighbour(&tiles, 1, Direction::Right), Some(2));
        assert_eq!(neighbour(&tiles, 1, Direction::Down), None);
        assert_eq!(neighbour(&tiles, 2, Direction::Down), Some(3));
        assert_eq!(neighbour(&tiles, 3, Direction::Up), Some(2));
        assert_eq!(neighbour(&tiles, 3, Direction::Left), Some(1));
        // A floating window over tile 1, left of its center.
        tiles.push((4, Rectangle::new((50, 100).into(), (200, 200).into())));
        assert_eq!(neighbour(&tiles, 1, Direction::Left), Some(4));
        assert_eq!(neighbour(&tiles, 4, Direction::Right), Some(2));
    }

    #[test]
    fn resize_moves_the_adjacent_border() {
        let area = Size::from((1000, 800));
        let mut layout = three();
        layout.resize(1, 100, 0, area);
        assert_eq!(tiles_of(&layout)[0].1.size.w, 600);
        // The last column has no border after it, so the one before moves.
        layout.resize(3, -100, 40, area);
        let after = tiles_of(&layout);
        assert_eq!(after[0].1.size.w, 500);
        assert_eq!(after[1].1.size.h, 440);
        for _ in 0..50 {
            layout.resize(1, 100, 0, area);
        }
        assert_eq!(tiles_of(&layout)[0].1.size.w, 900);
    }

    #[test]
    fn toggle_split_flips_only_the_parent() {
        let mut layout = three();
        assert!(layout.toggle_split(3));
        let after = tiles_of(&layout);
        assert_eq!(after[1].1.size, (250, 800).into());
        assert_eq!(after[0].1.size, (500, 800).into());
        assert!(!layout.toggle_split(9));
    }

    fn quads(layout: &Layout, area: Rectangle<i32, Logical>) -> Vec<(WindowId, [i32; 4])> {
        let mut out = Vec::new();
        layout.for_each_window(area, |id, r| {
            out.push((id, [r.loc.x, r.loc.y, r.size.w, r.size.h]));
        });
        out
    }

    #[test]
    fn dropped_window_lands_on_the_side_of_the_pointer() {
        let area = Rectangle::from_size(Size::from((1000, 800)));
        let mut base = Layout::new();
        base.insert(1, None, Orientation::Horizontal);
        base.insert(2, Some(1), Orientation::Horizontal);
        for (pos, side, dropped, target) in [
            (
                (520.0, 400.0),
                Direction::Left,
                [500, 0, 250, 800],
                [750, 0, 250, 800],
            ),
            (
                (980.0, 400.0),
                Direction::Right,
                [750, 0, 250, 800],
                [500, 0, 250, 800],
            ),
            (
                (750.0, 50.0),
                Direction::Up,
                [500, 0, 500, 400],
                [500, 400, 500, 400],
            ),
            (
                (750.0, 750.0),
                Direction::Down,
                [500, 400, 500, 400],
                [500, 0, 500, 400],
            ),
        ] {
            assert_eq!(base.drop_target(area, Point::from(pos)), Some((2, side)));
            let mut layout = base.clone();
            assert!(layout.insert_beside(3, 2, side));
            assert_eq!(layout.focus(), Some(3));
            let tiles = quads(&layout, area);
            assert!(tiles.contains(&(3, dropped)), "{side:?}: {tiles:?}");
            assert!(tiles.contains(&(2, target)), "{side:?}: {tiles:?}");
        }
        assert!(!base.insert_beside(3, 9, Direction::Left));
        assert!(!base.contains(3));
    }

    #[test]
    fn drop_target_is_the_nearest_tile_and_orders_other_layouts() {
        let area = Rectangle::from_size(Size::from((1000, 800)));
        let mut layout = Layout::new();
        assert_eq!(layout.drop_target(area, Point::from((5.0, 5.0))), None);
        layout.set_gaps(20, 20);
        layout.insert(1, None, Orientation::Horizontal);
        layout.insert(2, Some(1), Orientation::Horizontal);
        // In the gap between the tiles, and beyond the tiling area.
        let at = |layout: &Layout, x, y| layout.drop_target(area, Point::from((x, y)));
        assert_eq!(at(&layout, 497.0, 400.0), Some((1, Direction::Right)));
        assert_eq!(at(&layout, 503.0, 400.0), Some((2, Direction::Left)));
        assert_eq!(at(&layout, 2000.0, 400.0), Some((2, Direction::Right)));
        for mode in [LayoutMode::Master, LayoutMode::Grid] {
            layout.set_mode(mode);
            let mut before = layout.clone();
            before.insert_beside(3, 2, Direction::Up);
            assert_eq!(before.order(), vec![1, 3, 2]);
            let mut after = layout.clone();
            after.insert_beside(3, 1, Direction::Right);
            assert_eq!(after.order(), vec![1, 3, 2]);
        }
    }

    #[test]
    fn move_edge_moves_only_the_border_on_that_side() {
        let area = Rectangle::from_size(Size::from((1000, 800)));
        let mut layout = Layout::new();
        layout.insert(1, None, Orientation::Horizontal);
        layout.insert(2, Some(1), Orientation::Horizontal);
        layout.insert(3, Some(2), Orientation::Horizontal);
        assert!(layout.move_edge(2, Direction::Left, 100, area.size));
        assert_eq!(quads(&layout, area)[0], (1, [0, 0, 600, 800]));
        assert!(layout.move_edge(2, Direction::Right, -50, area.size));
        assert_eq!(quads(&layout, area)[1], (2, [600, 0, 150, 800]));
        assert!(!layout.move_edge(1, Direction::Left, 10, area.size));
        assert!(!layout.move_edge(3, Direction::Right, 10, area.size));
        assert!(!layout.move_edge(2, Direction::Down, 10, area.size));
        layout.set_mode(LayoutMode::Grid);
        assert!(!layout.move_edge(2, Direction::Left, 10, area.size));
    }
}
