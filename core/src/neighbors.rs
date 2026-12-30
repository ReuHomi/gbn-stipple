use super::*;

// A balanced, implicit k-d tree. Rebuilds index the current coordinates.
struct Tree<'a, T> {
    points: &'a [Point<T>],
    ids: Vec<usize>,
}

impl<T: Float> Tree<'_, T> {
    fn build(points: &[Point<T>], ids: &mut [usize], x: bool) {
        if ids.len() < 2 {
            return;
        }
        let (l, _, r) = ids.select_nth_unstable_by(ids.len() / 2, |&a, &b| {
            let coord = |i: usize| if x { points[i].x } else { points[i].y };
            coord(a).partial_cmp(&coord(b)).unwrap().then(a.cmp(&b))
        });
        Self::build(points, l, !x);
        Self::build(points, r, !x);
    }

    // The visitor can shrink the squared query radius during a nearest search.
    fn visit(
        &self,
        ids: &[usize],
        p: Point<T>,
        x: bool,
        r2: &mut T,
        f: &mut impl FnMut(usize, T, &mut T),
    ) {
        if ids.is_empty() {
            return;
        }
        let (l, rest) = ids.split_at(ids.len() / 2);
        let (&j, r) = rest.split_first().unwrap();
        let q = self.points[j];
        let d = p.distance2(q);
        if d <= *r2 {
            f(j, d, r2);
        }
        let delta = if x { p.x - q.x } else { p.y - q.y };
        let (near, far) = if delta < T::zero() { (l, r) } else { (r, l) };
        self.visit(near, p, !x, r2, f);
        if delta * delta <= *r2 {
            self.visit(far, p, !x, r2, f);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Nearest<T> {
    pub id: usize,
    pub d2: T,
    pub a: T,
}

fn shape<T: Float>(id: usize, d2: T, u: T) -> Nearest<T> {
    Nearest {
        id,
        d2,
        a: u / d2.max(u * T::epsilon()),
    }
}

fn tree_and_shapes<T: Float>(points: &[Point<T>], u: T) -> (Tree<'_, T>, Vec<Nearest<T>>) {
    let mut tree = Tree {
        points,
        ids: (0..points.len()).collect(),
    };
    Tree::build(points, &mut tree.ids, true);
    let near = points
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let mut id = usize::MAX;
            let mut d2 = T::infinity();
            tree.visit(&tree.ids, p, true, &mut d2, &mut |j, d, r| {
                if i != j && (d < *r || j < id) {
                    id = j;
                    *r = d;
                }
            });
            shape(id, d2, u)
        })
        .collect();
    (tree, near)
}

pub(crate) fn shapes<T: Float>(points: &[Point<T>], u: T) -> Vec<Nearest<T>> {
    tree_and_shapes(points, u).1
}

pub(crate) struct Lists<T> {
    pub near: Vec<Nearest<T>>,
    pub forces: Vec<Vec<usize>>,
    local: Vec<Vec<usize>>,
    anchors: Vec<(Point<T>, T)>,
    u: T,
}

impl<T: Float> Lists<T> {
    pub fn new(points: &[Point<T>], u: T, sigma: T) -> Self {
        let (tree, near) = tree_and_shapes(points, u);
        let mut forces = vec![vec![]; points.len()];
        let mut local = forces.clone();
        let support2 = (cutoff::<T>() * sigma).powi(2);
        let anchors = points
            .iter()
            .zip(&near)
            .map(|(&p, n)| (p, n.d2 * scalar(0.25)))
            .collect();
        // Visit each pair from the wider kernel. Its radius bounds the mutual radius.
        for (i, &p) in points.iter().enumerate() {
            let ri = u / near[i].a;
            let mut radius2 = ri * support2.max(scalar(9.));
            tree.visit(&tree.ids, p, true, &mut radius2, &mut |j, d, _| {
                let rj = u / near[j].a;
                if ri < rj || (ri == rj && i <= j) {
                    return;
                }
                if d <= support2 * (ri + rj) * scalar(0.5) {
                    forces[i].push(j);
                    forces[j].push(i);
                }
                // Both ends move <= half their old nearest distances. An old
                // nearest remains within 2d, so any new nearest started within
                // 3 times the larger endpoint spacing.
                if d <= ri * scalar(9.) {
                    local[i].push(j);
                    local[j].push(i);
                }
            });
        }
        Self {
            near,
            forces,
            local,
            anchors,
            u,
        }
    }

    fn rescan(&mut self, points: &[Point<T>], i: usize) {
        let mut best = T::infinity();
        let mut id = usize::MAX;
        for &j in &self.local[i] {
            let d = points[i].distance2(points[j]);
            if d < best || (d == best && j < id) {
                best = d;
                id = j;
            }
        }
        self.near[i] = shape(id, best, self.u);
    }

    /// Return true if the caller must rebuild immediately, before the next move.
    pub fn moved(&mut self, points: &[Point<T>], i: usize) -> bool {
        let (anchor, limit) = self.anchors[i];
        if points[i].distance2(anchor) > limit {
            return true;
        }
        self.rescan(points, i);
        for k in 0..self.local[i].len() {
            let j = self.local[i][k];
            let n = self.near[j];
            let d = points[i].distance2(points[j]);
            if d < n.d2 || (d == n.d2 && i < n.id) {
                self.near[j] = shape(i, d, self.u);
            } else if n.id == i && d > n.d2 {
                self.rescan(points, j);
            }
        }
        false
    }
}

/// Return minimum center distance and counts of unordered pairs strictly below
/// two radii. A single range search per point handles both thresholds.
pub(crate) fn pair_stats(points: &[Point<f64>], diameter: f64, limit: f64) -> (f64, u64, u64) {
    let (tree, nearest) = tree_and_shapes(points, 1.);
    let closest = nearest
        .iter()
        .map(|n| n.d2)
        .fold(f64::INFINITY, f64::min)
        .sqrt();
    let mut overlaps = 0;
    let mut violations = 0;
    let below = |distance: f64, threshold: f64| distance < threshold * (1. - 16. * f64::EPSILON);
    if below(closest, limit) {
        for (i, &p) in points.iter().enumerate() {
            let mut r2 = limit * limit;
            tree.visit(&tree.ids, p, true, &mut r2, &mut |j, d, _| {
                if i < j {
                    let distance = d.sqrt();
                    overlaps += u64::from(below(distance, diameter));
                    violations += u64::from(below(distance, limit));
                }
            });
        }
    }
    (closest, overlaps, violations)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tied_and_coincident_points() {
        let p = [0., 1., 2., 2.].map(|x| Point { x, y: 0f64 });
        let n = shapes(&p, 2.);
        assert_eq!(n[1].id, 0);
        assert_eq!(n[1].a, 2.);
        assert_eq!(n[2].id, 3);
        assert!(n[2].a.is_finite());
    }
    #[test]
    fn local_updates_match_full_search_after_every_move() {
        let map = Density::new(12, 8, &[120; 96]).unwrap();
        let mut p = map.seed::<f64>(48, 221, Initial::Stratified).unwrap();
        let mut lists = Lists::new(&p, 2., 0.7);
        for k in 0..500 {
            let i = k % p.len();
            p[i].x += 0.19 * (k as f64).sin();
            p[i].y += 0.16 * (k as f64).cos();
            if lists.moved(&p, i) {
                lists = Lists::new(&p, 2., 0.7);
            }
            for (j, q) in p.iter().enumerate() {
                let (idx, d2) = p
                    .iter()
                    .enumerate()
                    .filter(|(l, _)| j != *l)
                    .map(|(l, &r)| (l, q.distance2(r)))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap();
                assert_eq!((lists.near[j].id, lists.near[j].d2), (idx, d2));
                assert_eq!(lists.near[j].a, 2. / d2);
            }
        }
    }
    #[test]
    fn mutual_support_matches_all_pairs_and_half_distance_triggers_rebuild() {
        let mut p = [0., 1., 4., 10., 30., 32.].map(|x| Point { x, y: 0f64 });
        let mut lists = Lists::new(&p, 1., 0.7);
        for i in 0..p.len() {
            for j in 0..p.len() {
                let (a, b) = (lists.near[i].a, lists.near[j].a);
                let expected = i != j
                    && p[i].distance2(p[j]) * 2. * a * b / (a + b)
                        <= (cutoff::<f64>() * 0.7).powi(2);
                assert_eq!(lists.forces[i].contains(&j), expected);
            }
        }
        p[0].x = 0.5;
        assert!(!lists.moved(&p, 0));
        p[0].x = 0.50001;
        assert!(lists.moved(&p, 0));
    }
}
