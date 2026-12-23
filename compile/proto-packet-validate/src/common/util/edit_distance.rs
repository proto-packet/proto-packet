/// Gets the number of single char inserts, deletes and replaces that turn `from` into `to`.
pub(crate) fn edit_distance(from: &str, to: &str) -> usize {
    let to: Vec<char> = to.chars().collect();
    let mut row: Vec<usize> = (0..=to.len()).collect();
    for (i, from_char) in from.chars().enumerate() {
        let mut diagonal: usize = row[0];
        row[0] = i + 1;
        for (j, to_char) in to.iter().enumerate() {
            let above: usize = row[j + 1];
            let replace: usize = diagonal + usize::from(from_char != *to_char);
            row[j + 1] = replace.min(above + 1).min(row[j] + 1);
            diagonal = above;
        }
    }
    row[to.len()]
}
