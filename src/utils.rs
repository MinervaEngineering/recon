use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
};

use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

// Strip accents from a string.
pub fn strip_accents(s: &str) -> String {
    s.nfd().filter(|c| !is_combining_mark(*c)).collect()
}

// Normalize a name by lowercasing and removing punctuation and extra spaces.
pub fn normalize_name(name: &str) -> String {
    regex::Regex::new(r"[.-]")
        .unwrap()
        .replace_all(&name.to_lowercase(), " ")
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
}

// // Returns true if two names are similar enough.
// pub fn names_match(name1: &str, name2: &str) -> bool {
//     // threshold to be adjusted as needed
//     strsim::jaro_winkler(&name1, &name2) >= 0.9
// }

// Hash a string to a u64 value.
pub fn hash_string(s: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    s.hash(&mut hasher);
    hasher.finish()
}
