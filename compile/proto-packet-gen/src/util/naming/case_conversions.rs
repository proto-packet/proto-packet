/// Gets the snake case of the `name`. (ex: `HTTPServer` is `http_server`)
///
/// # Note
/// - A word starts at an uppercase letter after a lowercase letter or a digit.
/// - A run of uppercase letters is one word.
/// - The last letter of the run starts the next word before a lowercase letter.
/// - An underscore is kept as the break between two words.
pub(crate) fn snake_case(name: &str) -> String {
    let bytes: &[u8] = name.as_bytes();
    let mut snake_case: String = String::with_capacity(bytes.len() + 4);
    for (i, c) in bytes.iter().copied().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            let previous: u8 = bytes[i - 1];
            let next_is_lowercase: bool = bytes.get(i + 1).is_some_and(u8::is_ascii_lowercase);
            let starts_word: bool = previous.is_ascii_lowercase()
                || previous.is_ascii_digit()
                || (previous.is_ascii_uppercase() && next_is_lowercase);
            if starts_word {
                snake_case.push('_');
            }
        }
        snake_case.push(char::from(c.to_ascii_lowercase()));
    }
    snake_case
}

/// Gets the upper snake case of the `name`. (ex: `HTTPServer` is `HTTP_SERVER`)
///
/// # Note
/// - It is the [snake_case] in uppercase.
pub(crate) fn upper_snake_case(name: &str) -> String {
    snake_case(name).to_ascii_uppercase()
}

/// Gets the pascal case of the `name`. (ex: `first_name` is `FirstName`)
///
/// # Note
/// - Each part between two `_`s starts uppercase, and the `_`s are dropped.
/// - The other letters are kept, so `HTTPServer` stays `HTTPServer`.
pub(crate) fn pascal_case(name: &str) -> String {
    let mut pascal_case: String = String::with_capacity(name.len());
    for part in name.split('_') {
        let mut chars: std::str::Chars<'_> = part.chars();
        if let Some(first) = chars.next() {
            pascal_case.push(first.to_ascii_uppercase());
            pascal_case.push_str(chars.as_str());
        }
    }
    pascal_case
}

/// Gets the camel case of the `name`. (ex: `first_name` is `firstName`)
///
/// # Note
/// - It is the [pascal_case] with its first letter lowercase.
pub(crate) fn camel_case(name: &str) -> String {
    let pascal_case: String = pascal_case(name);
    let mut chars: std::str::Chars<'_> = pascal_case.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_lowercase(), chars.as_str()),
        None => String::default(),
    }
}
