use crate::{Bounds, Half};
use std::{
    cmp,
    fmt::Debug,
    ops::{Add, Sub},
};

/// Entries per node.
const MAX_CHILDREN: usize = 12;

/// A spatial tree for the z-order of overlapping UI elements: a new bounds gets one more than the highest order among
/// the bounds it intersects.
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
    /// The bounds with the highest order: a new bounds that meets it needs no search.
    top: Option<(Bounds<U>, u32)>,
    /// The nodes and entries on the way down to an insert.
    path: Vec<(usize, usize)>,
    /// Nodes left to search, with their max order.
    stack: Vec<(usize, u32)>,
}

/// A leaf node's entries are bounds and their orders; an inner node's are its children, with their bounds and max
/// orders.
#[derive(Debug, Clone)]
struct Node<U>
where
    U: Clone + Debug + Default + PartialEq,
{
    leaf: bool,
    len: usize,
    bounds: [Bounds<U>; MAX_CHILDREN],
    order: [u32; MAX_CHILDREN],
    child: [u32; MAX_CHILDREN],
}

type Entry<U> = (Bounds<U>, u32, u32);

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

    /// Inserts bounds into the tree and returns its assigned ordering.
    ///
    /// The ordering is one greater than the maximum ordering of any
    /// existing bounds that intersect with the new bounds.
    pub fn insert(&mut self, new_bounds: Bounds<U>) -> u32 {
        let order = self.find_max_ordering(&new_bounds) + 1;
        if self.top.as_ref().is_none_or(|top| top.1 < order) {
            self.top = Some((new_bounds.clone(), order));
        }
        self.insert_entry(new_bounds, order);
        order
    }

    fn find_max_ordering(&mut self, query: &Bounds<U>) -> u32 {
        let Some(root) = self.root else {
            return 0;
        };
        if let Some((bounds, order)) = &self.top
            && query.intersects(bounds)
        {
            return *order;
        }
        let mut max = 0;
        self.stack.clear();
        self.stack.push((root, u32::MAX));
        while let Some((index, below)) = self.stack.pop() {
            if below <= max {
                continue;
            }
            let node = &self.nodes[index];
            for at in 0..node.len {
                let order = node.order[at];
                if order > max && query.intersects(&node.bounds[at]) {
                    if node.leaf {
                        max = order;
                    } else {
                        self.stack.push((node.child[at] as usize, order));
                    }
                }
            }
        }
        max
    }

    fn insert_entry(&mut self, bounds: Bounds<U>, order: u32) {
        let Some(root) = self.root else {
            self.root = Some(self.push_node(true, &[(bounds, order, 0)]));
            return;
        };
        self.path.clear();
        let mut index = root;
        while !self.nodes[index].leaf {
            let at = self.nodes[index].best(&bounds);
            self.path.push((index, at));
            index = self.nodes[index].child[at] as usize;
        }
        let mut split = self.add(index, (bounds.clone(), order, 0));
        while let Some((parent, at)) = self.path.pop() {
            let below = self.nodes[parent].child[at] as usize;
            // A split node shrank: its entry is summed again.
            let (bounds_below, order_below) = if split.is_some() {
                self.nodes[below].summary()
            } else {
                let node = &self.nodes[parent];
                (
                    node.bounds[at].union(&bounds),
                    cmp::max(node.order[at], order),
                )
            };
            self.nodes[parent].bounds[at] = bounds_below;
            self.nodes[parent].order[at] = order_below;
            if let Some(sibling) = split {
                let (sibling_bounds, sibling_order) = self.nodes[sibling].summary();
                split = self.add(parent, (sibling_bounds, sibling_order, sibling as u32));
            }
        }
        if let Some(sibling) = split {
            let (root_bounds, root_order) = self.nodes[root].summary();
            let (sibling_bounds, sibling_order) = self.nodes[sibling].summary();
            let children = [
                (root_bounds, root_order, root as u32),
                (sibling_bounds, sibling_order, sibling as u32),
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
                (node.bounds[at].clone(), node.order[at], node.child[at])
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
            order: [0; MAX_CHILDREN],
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
    fn set(&mut self, at: usize, (bounds, order, child): Entry<U>) {
        self.bounds[at] = bounds;
        self.order[at] = order;
        self.child[at] = child;
    }

    /// The bounds of all its entries and their highest order.
    fn summary(&self) -> (Bounds<U>, u32) {
        let mut bounds = self.bounds[0].clone();
        for other in &self.bounds[1..self.len] {
            bounds = bounds.union(other);
        }
        (
            bounds,
            self.order[..self.len].iter().copied().max().unwrap_or(0),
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
        assert_eq!(tree.insert(bounds1), 1);
        assert_eq!(tree.insert(bounds2), 2);
        assert_eq!(tree.insert(bounds3), 3);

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
        assert_eq!(tree.insert(bounds4), 1); // bounds4 does not overlap with bounds1, bounds2, or bounds3
        assert_eq!(tree.insert(bounds5), 1); // bounds5 does not overlap with any other bounds
        assert_eq!(tree.insert(bounds6), 2); // bounds6 overlaps with bounds4, so it should have a different order
    }

    #[test]
    fn test_random_iterations() {
        let max_bounds = 100;
        for seed in 1..=1000 {
            // let seed = 44;
            let mut tree = BoundsTree::default();
            let mut rng = rand::rngs::StdRng::seed_from_u64(seed as u64);
            let mut expected_quads: Vec<(Bounds<f32>, u32)> = Vec::new();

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

                let expected_ordering = expected_quads
                    .iter()
                    .filter_map(|quad| quad.0.intersects(&bounds).then_some(quad.1))
                    .max()
                    .unwrap_or(0)
                    + 1;
                expected_quads.push((bounds, expected_ordering));

                // Insert the AABB into the tree and collect intersections.
                let actual_ordering = tree.insert(bounds);
                assert_eq!(actual_ordering, expected_ordering);
            }
        }
    }
}
