//! Desktop interface strings. Flick's interface is English-only, so each
//! source string is shown as written; `trf` still fills numbered placeholders.

use std::fmt::Display;

/// The interface string for `source`.
pub fn tr(source: &'static str) -> &'static str {
    source
}

/// `source` with numbered placeholders replaced by `values`.
pub fn trf(source: &'static str, values: &[&dyn Display]) -> String {
    interpolate(source, values)
}

fn interpolate(template: &str, values: &[&dyn Display]) -> String {
    use std::fmt::Write as _;
    let mut output = String::with_capacity(template.len());
    for (text, index) in placeholders(template) {
        match index.and_then(|index| values.get(index)) {
            Some(value) => write!(output, "{value}").expect("writing to a String"),
            None => output.push_str(text),
        }
    }
    output
}

/// Yield literal text and numbered placeholders as borrowed slices.
fn placeholders(mut remaining: &str) -> impl Iterator<Item = (&str, Option<usize>)> {
    std::iter::from_fn(move || {
        if remaining.is_empty() {
            return None;
        }
        let (text, index) = match remaining.find('{') {
            Some(0) => {
                let end = remaining[1..]
                    .bytes()
                    .take_while(u8::is_ascii_digit)
                    .count()
                    + 1;
                if end > 1
                    && remaining.as_bytes().get(end) == Some(&b'}')
                    && let Ok(index) = remaining[1..end].parse()
                {
                    (&remaining[..=end], Some(index))
                } else {
                    (&remaining[..1], None)
                }
            }
            Some(start) => (&remaining[..start], None),
            None => (remaining, None),
        };
        remaining = &remaining[text.len()..];
        Some((text, index))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interface_strings_are_english() {
        assert_eq!(tr("Appearance"), "Appearance");
    }

    #[test]
    fn replaces_reordered_and_repeated_placeholders_without_reparsing_values() {
        assert_eq!(
            interpolate("{1} → {0} ({1})", &[&"a {1}", &"b"]),
            "b → a {1} (b)"
        );
        assert_eq!(interpolate("{{label}} {12} {", &[]), "{{label}} {12} {");
    }
}
