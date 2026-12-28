pub mod admin;
pub mod api;
pub mod auth;
pub mod home;
pub mod portal;
pub mod public_payments;

use std::cmp::Ordering;

pub fn parse_sort(sort: Option<&str>, dir: Option<&str>, allowed: &[&str]) -> (String, String) {
    let key = sort
        .map(str::trim)
        .filter(|s| allowed.contains(s))
        .unwrap_or("")
        .to_string();
    let direction = if key.is_empty() {
        String::new()
    } else if dir.is_some_and(|d| d.trim().eq_ignore_ascii_case("desc")) {
        "desc".to_string()
    } else {
        "asc".to_string()
    };
    (key, direction)
}

pub fn apply_sort_dir(ord: Ordering, dir: &str) -> Ordering {
    if dir == "desc" { ord.reverse() } else { ord }
}

pub fn cmp_str_ci(a: &str, b: &str) -> Ordering {
    a.to_lowercase().cmp(&b.to_lowercase())
}
