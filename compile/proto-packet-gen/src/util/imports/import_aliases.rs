/// Gets the alias of each of the `imports`, from the names of its folders.
///
/// # Note
/// - An alias is the last name of its import.
/// - When imports share their last name, the alias of each is all its names joined with `__`.
pub(crate) fn import_aliases(imports: &[Vec<String>]) -> Vec<String> {
    let last = |names: &Vec<String>| -> String { names.last().cloned().unwrap_or_default() };
    imports
        .iter()
        .map(|names: &Vec<String>| {
            let name: String = last(names);
            let shared: usize = imports
                .iter()
                .filter(|other: &&Vec<String>| last(other) == name)
                .count();
            if shared > 1 { names.join("__") } else { name }
        })
        .collect()
}
