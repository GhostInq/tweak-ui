use crate::{Bounds, Half, scene::PrimitiveKind};
use std::{
    cmp,
    fmt::Debug,
    ops::{Add, Sub},
};

/// Entries per node.
const MAX_CHILDREN: usize = 12;

/// A spatial tree for the z-order of overlapping UI elements: a new bounds gets one more than the highest order among
/// the bounds it intersects, or shares it when every bounds there is of a kind drawn first (see `insert`).
///
/// Fork: an R-tree whose nodes hold their entries inline, so a search scans them in place, and a full node splits,
/// so the tree stays log-deep however bounds arrive.
#[derive(Debug)]
pub(crate) struct BoundsTree<U>
where
    U: Clone + Debug + Default + PartialEq,
{
    nodes: Vec<Node<U>>,
    root: Option<usize>,
    /// The bounds with the highest key: a new bounds that meets it needs no search.
    top: Option<(Bounds<U>, Key)>,
    /// The nodes and entries on the way down to an insert.
    path: Vec<(usize, usize)>,
    /// Nodes left to search, with their max key.
    stack: Vec<(usize, Key)>,
}

/// The order of a bounds, then its kind, which orders the bounds that share an order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    ordering: u32,
    kind: PrimitiveKind,
}

/// A leaf node's entries are bounds and their keys; an inner node's are its children, with their bounds and max keys.
#[derive(Debug, Clone)]
struct Node<U>
where
    U: Clone + Debug + Default + PartialEq,
{
    leaf: bool,
    len: usize,
    bounds: [Bounds<U>; MAX_CHILDREN],
    key: [Key; MAX_CHILDREN],
    child: [u32; MAX_CHILDREN],
}

type Entry<U> = (Bounds<U>, Key, u32);

impl<U> BoundsTree<U>
where
    U: Clone
        + Debug
        + PartialEq
        + PartialOrd
        + Add<U, Output = U>
        + Sub<Output = U>
        + Half
        + Default,
{
    /// Clears all nodes from the tree.
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.root = None;
        self.top = None;
    }

    /// Inserts bounds of the given kind into the tree and returns its assigned ordering.
    ///
    /// The ordering is one greater than the maximum ordering of any existing bounds that intersect with the new bounds.
    /// The new bounds share that maximum ordering instead if every intersecting bounds there has a kind of at most
    /// `max_shared_kind`, since those are drawn first.
    pub fn insert(
        &mut self,
        new_bounds: Bounds<U>,
        kind: PrimitiveKind,
        max_shared_kind: PrimitiveKind,
    ) -> u32 {
        let ordering = match self.find_max_key(&new_bounds) {
            None => 1,
            Some(max) if max.kind <= max_shared_kind => max.ordering,
            Some(max) => max.ordering + 1,
        };
        let key = Key { ordering, kind };
        if self.top.as_ref().is_none_or(|top| top.1 < key) {
            self.top = Some((new_bounds.clone(), key));
        }
        self.insert_entry(new_bounds, key);
        ordering
    }

    fn find_max_key(&mut self, query: &Bounds<U>) -> Option<Key> {
        let root = self.root?;
        if let Some((bounds, key)) = &self.top
            && query.intersects(bounds)
        {
            return Some(*key);
        }
        // `None` compares below every key.
        let mut max = None;
        self.stack.clear();
        self.stack.push((root, self.nodes[root].summary().1));
        while let Some((index, below)) = self.stack.pop() {
            if Some(below) <= max {
                continue;
            }
            let node = &self.nodes[index];
            for at in 0..node.len {
                let key = node.key[at];
                if Some(key) > max && query.intersects(&node.bounds[at]) {
                    if node.leaf {
                        max = Some(key);
                    } else {
                        self.stack.push((node.child[at] as usize, key));
                    }
                }
            }
        }
        max
    }

    fn insert_entry(&mut self, bounds: Bounds<U>, key: Key) {
        let Some(root) = self.root else {
            self.root = Some(self.push_node(true, &[(bounds, key, 0)]));
            return;
        };
        self.path.clear();
        let mut index = root;
        while !self.nodes[index].leaf {
            let at = self.nodes[index].best(&bounds);
            self.path.push((index, at));
            index = self.nodes[index].child[at] as usize;
        }
        let mut split = self.add(index, (bounds.clone(), key, 0));
        while let Some((parent, at)) = self.path.pop() {
            let below = self.nodes[parent].child[at] as usize;
            // A split node shrank: its entry is summed again.
            let (bounds_below, key_below) = if split.is_some() {
                self.nodes[below].summary()
            } else {
                let node = &self.nodes[parent];
                (
                    node.bounds[at].union(&bounds),
                    cmp::max(node.key[at], key),
                )
            };
            self.nodes[parent].bounds[at] = bounds_below;
            self.nodes[parent].key[at] = key_below;
            if let Some(sibling) = split {
                let (sibling_bounds, sibling_key) = self.nodes[sibling].summary();
                split = self.add(parent, (sibling_bounds, sibling_key, sibling as u32));
            }
        }
        if let Some(sibling) = split {
            let (root_bounds, root_key) = self.nodes[root].summary();
            let (sibling_bounds, sibling_key) = self.nodes[sibling].summary();
            let children = [
                (root_bounds, root_key, root as u32),
                (sibling_bounds, sibling_key, sibling as u32),
            ];
            self.root = Some(self.push_node(false, &children));
        }
    }

    /// Adds `entry` to the node at `index`; a full one keeps half of its entries and the new one, split across the
    /// longer side, and returns a new sibling with the rest.
    fn add(&mut self, index: usize, entry: Entry<U>) -> Option<usize> {
        let node = &mut self.nodes[index];
        if node.len < MAX_CHILDREN {
            node.set(node.len, entry);
            node.len += 1;
            return None;
        }
        let mut all: [Entry<U>; MAX_CHILDREN + 1] = std::array::from_fn(|at| {
            if at < MAX_CHILDREN {
                (node.bounds[at].clone(), node.key[at], node.child[at])
            } else {
                entry.clone()
            }
        });
        let size = node.summary().0.size;
        let along_x = size.width > size.height;
        let center = |bounds: &Bounds<U>| {
            if along_x {
                bounds.origin.x.clone() + bounds.size.width.half()
            } else {
                bounds.origin.y.clone() + bounds.size.height.half()
            }
        };
        all.sort_unstable_by(|a, b| {
            center(&a.0)
                .partial_cmp(&center(&b.0))
                .unwrap_or(cmp::Ordering::Equal)
        });
        let (kept, moved) = all.split_at(all.len() / 2);
        let leaf = node.leaf;
        node.len = 0;
        for entry in kept {
            node.set(node.len, entry.clone());
            node.len += 1;
        }
        Some(self.push_node(leaf, moved))
    }

    fn push_node(&mut self, leaf: bool, entries: &[Entry<U>]) -> usize {
        let mut node = Node {
            leaf,
            len: entries.len(),
            bounds: std::array::from_fn(|_| Bounds::default()),
            key: [Key::default(); MAX_CHILDREN],
            child: [0; MAX_CHILDREN],
        };
        for (at, entry) in entries.iter().enumerate() {
            node.set(at, entry.clone());
        }
        self.nodes.push(node);
        self.nodes.len() - 1
    }
}

impl<U> Node<U>
where
    U: Clone + Debug + PartialEq + PartialOrd + Add<U, Output = U> + Sub<Output = U> + Default,
{
    fn set(&mut self, at: usize, (bounds, key, child): Entry<U>) {
        self.bounds[at] = bounds;
        self.key[at] = key;
        self.child[at] = child;
    }

    /// The bounds of all its entries and their highest key.
    fn summary(&self) -> (Bounds<U>, Key) {
        let mut bounds = self.bounds[0].clone();
        for other in &self.bounds[1..self.len] {
            bounds = bounds.union(other);
        }
        (
            bounds,
            self.key[..self.len].iter().copied().max().unwrap_or_default(),
        )
    }

    /// The child that grows least to hold `bounds`.
    fn best(&self, bounds: &Bounds<U>) -> usize {
        let growth = |at: usize| {
            bounds.union(&self.bounds[at]).half_perimeter() - self.bounds[at].half_perimeter()
        };
        let mut best = (0, growth(0));
        for at in 1..self.len {
            let cost = growth(at);
            if cost < best.1 {
                best = (at, cost);
            }
        }
        best.0
    }
}

impl<U> Default for BoundsTree<U>
where
    U: Clone + Debug + Default + PartialEq,
{
    fn default() -> Self {
        BoundsTree {
            nodes: Vec::new(),
            root: None,
            top: None,
            path: Vec::new(),
            stack: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bounds, Point, Size};
    use rand::{Rng, SeedableRng};

    #[test]
    fn test_insert() {
        let mut tree = BoundsTree::<f32>::default();
        let (quad, shadow) = (PrimitiveKind::Quad, PrimitiveKind::Shadow);
        let bounds1 = Bounds {
            origin: Point { x: 0.0, y: 0.0 },
            size: Size {
                width: 10.0,
                height: 10.0,
            },
        };
        let bounds2 = Bounds {
            origin: Point { x: 5.0, y: 5.0 },
            size: Size {
                width: 10.0,
                height: 10.0,
            },
        };
        let bounds3 = Bounds {
            origin: Point { x: 10.0, y: 10.0 },
            size: Size {
                width: 10.0,
                height: 10.0,
            },
        };

        // Insert the bounds into the tree and verify the order is correct
        assert_eq!(tree.insert(bounds1, quad, shadow), 1);
        assert_eq!(tree.insert(bounds2, quad, shadow), 2);
        assert_eq!(tree.insert(bounds3, quad, shadow), 3);

        // Insert non-overlapping bounds and verify they can reuse orders
        let bounds4 = Bounds {
            origin: Point { x: 20.0, y: 20.0 },
            size: Size {
                width: 10.0,
                height: 10.0,
            },
        };
        let bounds5 = Bounds {
            origin: Point { x: 40.0, y: 40.0 },
            size: Size {
                width: 10.0,
                height: 10.0,
            },
        };
        let bounds6 = Bounds {
            origin: Point { x: 25.0, y: 25.0 },
            size: Size {
                width: 10.0,
                height: 10.0,
            },
        };
        assert_eq!(tree.insert(bounds4, quad, shadow), 1); // bounds4 does not overlap with bounds1, bounds2, or bounds3
        assert_eq!(tree.insert(bounds5, quad, shadow), 1); // bounds5 does not overlap with any other bounds
        assert_eq!(tree.insert(bounds6, quad, shadow), 2); // bounds6 overlaps with bounds4, so it should have a different order
    }

    #[test]
    fn test_random_iterations() {
        let max_bounds = 100;
        for seed in 1..=1000 {
            // let seed = 44;
            let mut tree = BoundsTree::default();
            let mut rng = rand::rngs::StdRng::seed_from_u64(seed as u64);
            let mut expected_quads: Vec<(Bounds<f32>, u32, PrimitiveKind)> = Vec::new();
            let kinds = [
                PrimitiveKind::Shadow,
                PrimitiveKind::Quad,
                PrimitiveKind::Path,
                PrimitiveKind::Underline,
            ];

            // Insert a random number of random AABBs into the tree.
            let num_bounds = rng.random_range(1..=max_bounds);
            for _ in 0..num_bounds {
                let min_x: f32 = rng.random_range(-100.0..100.0);
                let min_y: f32 = rng.random_range(-100.0..100.0);
                let width: f32 = rng.random_range(0.0..50.0);
                let height: f32 = rng.random_range(0.0..50.0);
                let bounds = Bounds {
                    origin: Point { x: min_x, y: min_y },
                    size: Size { width, height },
                };

                let kind = kinds[rng.random_range(0..kinds.len())];
                let max_shared_kind = kinds[rng.random_range(0..kinds.len())];

                let max_intersecting = expected_quads
                    .iter()
                    .filter(|quad| quad.0.intersects(&bounds))
                    .map(|quad| (quad.1, quad.2))
                    .max();
                let expected_ordering = match max_intersecting {
                    None => 1,
                    Some((ordering, max_kind)) if max_kind <= max_shared_kind => ordering,
                    Some((ordering, _)) => ordering + 1,
                };
                expected_quads.push((bounds, expected_ordering, kind));

                // Insert the AABB into the tree and collect intersections.
                let actual_ordering = tree.insert(bounds, kind, max_shared_kind);
                assert_eq!(actual_ordering, expected_ordering);
            }
        }
    }
}
