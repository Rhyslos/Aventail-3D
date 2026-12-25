//! Putting things that share something into groups: selected polygons
//! that share a point, dissolved points that share a polygon.

use std::collections::HashMap;
use std::hash::Hash;

/// The items in groups that share a key, directly or through others in
/// the group: each group the items' places in `items`, first to last. The
/// groups come in the order of their last items, and an item with no keys
/// is a group of its own. The time taken grows with the number of keys,
/// however big a group gets.
pub fn groups_sharing<K: Eq + Hash>(
    items: impl IntoIterator<Item = impl IntoIterator<Item = K>>,
) -> Vec<Vec<usize>> {
    // Every group is a tree with its last item at the root.
    let mut parent: Vec<usize> = Vec::new();
    let mut holder: HashMap<K, usize> = HashMap::new();
    for (item, keys) in items.into_iter().enumerate() {
        parent.push(item);
        for key in keys {
            if let Some(earlier) = holder.insert(key, item) {
                let root = root_of(&mut parent, earlier);
                parent[root] = item;
            }
        }
    }
    let mut groups: Vec<Vec<usize>> = vec![Vec::new(); parent.len()];
    for item in 0..parent.len() {
        let root = root_of(&mut parent, item);
        groups[root].push(item);
    }
    groups.retain(|g| !g.is_empty());
    groups
}

/// The last item of `item`'s group, shortening the way there for the next
/// time.
fn root_of(parent: &mut [usize], mut item: usize) -> usize {
    while parent[item] != item {
        parent[item] = parent[parent[item]];
        item = parent[item];
    }
    item
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::BTreeSet;

    /// Every item compared with every group, as it was done before: slow,
    /// but plainly right.
    fn one_by_one(items: &[Vec<u32>]) -> Vec<Vec<usize>> {
        let mut groups: Vec<(BTreeSet<u32>, BTreeSet<usize>)> = Vec::new();
        for (i, keys) in items.iter().enumerate() {
            let mut joined = (keys.iter().copied().collect(), BTreeSet::from([i]));
            groups.retain(|(shared, members)| {
                let apart = shared.is_disjoint(&joined.0);
                if !apart {
                    joined.0.extend(shared);
                    joined.1.extend(members);
                }
                apart
            });
            groups.push(joined);
        }
        groups
            .into_iter()
            .map(|(_, members)| members.into_iter().collect())
            .collect()
    }

    #[test]
    fn nothing_alone_and_repeated() {
        assert!(groups_sharing(Vec::<Vec<u32>>::new()).is_empty());
        assert_eq!(groups_sharing([vec![], vec![1], vec![]]).len(), 3);
        assert_eq!(groups_sharing([vec![1, 1], vec![1]]), [[0, 1]]);
        // The last item joins the first two groups; the third stays apart
        // and comes before them.
        assert_eq!(
            groups_sharing([vec![1], vec![2], vec![3], vec![1, 2]]),
            [vec![2], vec![0, 1, 3]]
        );
    }

    #[test]
    fn the_same_groups_as_comparing_one_by_one() {
        let mut seed = 0x9e37_79b9_u32;
        let mut random = move |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % below
        };
        for round in 0..400 {
            let kinds = 1 + random(120);
            let items: Vec<Vec<u32>> = (0..random(80))
                .map(|_| (0..random(5)).map(|_| random(kinds) as u32).collect())
                .collect();
            assert_eq!(groups_sharing(items.clone()), one_by_one(&items), "{round}");
        }
    }

    /// A key that counts how often it is compared or looked up.
    struct Counted<'a>(u32, &'a Cell<usize>);

    impl PartialEq for Counted<'_> {
        fn eq(&self, other: &Self) -> bool {
            self.1.set(self.1.get() + 1);
            self.0 == other.0
        }
    }
    impl Eq for Counted<'_> {}
    impl Hash for Counted<'_> {
        fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
            self.1.set(self.1.get() + 1);
            self.0.hash(state);
        }
    }

    #[test]
    fn work_grows_with_the_items_not_their_square() {
        // Regression (P3 of the December 2026 review): one long chain, every
        // item touching the next, took about the square of its length.
        let work = |n: u32| {
            let count = Cell::new(0);
            let chain = (0..n).map(|i| [Counted(i, &count), Counted(i + 1, &count)]);
            assert_eq!(groups_sharing(chain).len(), 1);
            count.get()
        };
        assert!(work(40_000) < work(10_000) * 6);
    }
}
