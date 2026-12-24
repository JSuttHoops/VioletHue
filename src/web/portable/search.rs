//! Find spans across layout runs without building another copy of the page.
//! The prefix table and ring of run indices both scale with the query.
const MAX_HITS: usize = 256;

pub(super) fn visit<'a>(
    runs: impl IntoIterator<Item = (usize, &'a str)>,
    query: &str,
    mut hit: impl FnMut(usize),
) {
    if query.is_empty() || query.len() > crate::address::LIMIT {
        return;
    }
    let lower = query.to_lowercase();
    let needle = lower.as_bytes();
    let len = needle.len();
    // Knuth-Morris-Pratt preserves partial matches across word boundaries.
    let mut prefix = vec![0; len];
    let mut matched = 0;
    for i in 1..len {
        while matched != 0 && needle[i] != needle[matched] {
            matched = prefix[matched - 1];
        }
        matched += usize::from(needle[i] == needle[matched]);
        prefix[i] = matched;
    }
    let mut recent = vec![0; len];
    let (mut next, mut count, mut separate) = (0, 0, false);
    matched = 0;
    for (index, text) in runs {
        let folded;
        let run = if text.is_ascii() {
            text
        } else {
            folded = text.to_lowercase();
            &folded
        };
        let space = separate.then_some(b' ');
        separate |= !run.is_empty();
        for byte in space.into_iter().chain(run.bytes()) {
            let byte = byte.to_ascii_lowercase();
            recent[next] = index;
            next += 1;
            if next == len {
                next = 0;
            }
            while matched != 0 && needle[matched] != byte {
                matched = prefix[matched - 1];
            }
            matched += usize::from(needle[matched] == byte);
            if matched == len {
                hit(recent[next]);
                count += 1;
                if count == MAX_HITS {
                    return;
                }
                // Match the non-overlapping behavior of str::match_indices.
                matched = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_repeated_prefixes_and_unicode_match_the_starting_run() {
        let runs = ["aAaab", "SEA", "sEa", "café", "İSTANBUL", "潮", "ΟΣ"];
        for (query, expected) in [
            ("aaab", vec![0]),
            ("aa", vec![0, 0]),
            ("B SEA", vec![0]),
            ("sea", vec![1, 2]),
            ("Sea café i", vec![2]),
            ("İstanbul 潮", vec![4]),
            ("潮 ος", vec![5]),
            ("unknown", vec![]),
            ("", vec![]),
        ] {
            let mut hits = Vec::new();
            visit(runs.into_iter().enumerate(), query, |i| hits.push(i));
            assert_eq!(hits, expected, "{query}");
        }
    }

    #[test]
    fn stops_scanning_as_soon_as_the_ui_limit_is_met() {
        let runs = std::iter::repeat("word").enumerate();
        let mut count = 0;
        visit(runs, "word", |i| {
            assert_eq!(i, count);
            count += 1;
        });
        assert_eq!(count, MAX_HITS);
    }
}
