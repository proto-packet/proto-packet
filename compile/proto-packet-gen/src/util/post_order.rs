/// Gets the indexes of the nodes, each after the nodes it holds.
///
/// # Note
/// - The `held` indexes of a node are the nodes it holds.
/// - This is a depth-first search, and a node in a loop comes before one of the nodes it holds.
/// - The search isn't recursive, so a long chain of nodes can't overflow the stack.
pub(crate) fn post_order(held: &[Vec<usize>]) -> Vec<usize> {
    let mut is_seen: Vec<bool> = vec![false; held.len()];
    let mut next: Vec<usize> = vec![0; held.len()];
    let mut path: Vec<usize> = Vec::default();
    let mut order: Vec<usize> = Vec::with_capacity(held.len());
    for root in 0..held.len() {
        if is_seen[root] {
            continue;
        }
        is_seen[root] = true;
        path.push(root);
        while let Some(index) = path.last().copied() {
            match held[index].get(next[index]).copied() {
                Some(held_index) => {
                    next[index] += 1;
                    if !is_seen[held_index] {
                        is_seen[held_index] = true;
                        path.push(held_index);
                    }
                }
                None => {
                    order.push(index);
                    path.pop();
                }
            }
        }
    }
    order
}
