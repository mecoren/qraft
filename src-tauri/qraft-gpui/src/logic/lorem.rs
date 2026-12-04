//! 乱数假文：词/句/段三种粒度，可强制以 "Lorem ipsum" 开头。

use rand::Rng;
use rand::rngs::OsRng;

const WORDS: &[&str] = &[
    "lorem",
    "ipsum",
    "dolor",
    "sit",
    "amet",
    "consectetur",
    "adipiscing",
    "elit",
    "sed",
    "do",
    "eiusmod",
    "tempor",
    "incididunt",
    "ut",
    "labore",
    "et",
    "dolore",
    "magna",
    "aliqua",
    "enim",
    "ad",
    "minim",
    "veniam",
    "quis",
    "nostrud",
    "exercitation",
    "ullamco",
    "laboris",
    "nisi",
    "aliquip",
    "ex",
    "ea",
    "commodo",
    "consequat",
    "duis",
    "aute",
    "irure",
    "in",
    "reprehenderit",
    "voluptate",
    "velit",
    "esse",
    "cillum",
    "eu",
    "fugiat",
    "nulla",
    "pariatur",
    "excepteur",
    "sint",
    "occaecat",
    "cupidatat",
    "non",
    "proident",
    "sunt",
    "culpa",
    "qui",
    "officia",
    "deserunt",
    "mollit",
    "anim",
    "id",
    "est",
    "laborum",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Granularity {
    Words,
    Sentences,
    Paragraphs,
}

pub fn generate(
    granularity: Granularity,
    count: usize,
    start_with_lorem: bool,
    rng: &mut impl Rng,
) -> String {
    let n = count.clamp(1, 999);
    let mut result = match granularity {
        Granularity::Words => (0..n).map(|_| pick(rng)).collect::<Vec<_>>().join(" "),
        Granularity::Sentences => (0..n).map(|_| sentence(rng)).collect::<Vec<_>>().join(" "),
        Granularity::Paragraphs => (0..n)
            .map(|_| paragraph(rng))
            .collect::<Vec<_>>()
            .join("\n\n"),
    };
    if start_with_lorem && !result.to_lowercase().starts_with("lorem ipsum") {
        let prefix = "Lorem ipsum dolor sit amet";
        result = if granularity == Granularity::Words {
            format!("{prefix} {result}")
        } else {
            let mut chars = result.chars();
            let first = chars
                .next()
                .map(|ch| ch.to_lowercase().to_string())
                .unwrap_or_default();
            format!("{prefix}, {first}{}", chars.as_str())
        };
    }
    result
}

fn pick(rng: &mut impl Rng) -> &'static str {
    WORDS[rng.gen_range(0..WORDS.len())]
}

fn sentence(rng: &mut impl Rng) -> String {
    let len = 6 + rng.gen_range(0..10);
    let words = (0..len).map(|_| pick(rng)).collect::<Vec<_>>().join(" ");
    let mut chars = words.chars();
    let first = chars
        .next()
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_default();
    format!("{first}{}.", chars.as_str())
}

fn paragraph(rng: &mut impl Rng) -> String {
    let n = 3 + rng.gen_range(0..4);
    (0..n).map(|_| sentence(rng)).collect::<Vec<_>>().join(" ")
}

/// 无种子便捷入口（UI 使用）。
pub fn generate_with_os(granularity: Granularity, count: usize, start_with_lorem: bool) -> String {
    generate(granularity, count, start_with_lorem, &mut OsRng)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    #[test]
    fn words_have_requested_count() {
        let mut rng = StdRng::seed_from_u64(1);
        let text = generate(Granularity::Words, 5, false, &mut rng);
        assert_eq!(text.split_whitespace().count(), 5);
    }

    #[test]
    fn start_with_lorem_prefixes_each_granularity() {
        let mut rng = StdRng::seed_from_u64(2);
        for granularity in [
            Granularity::Words,
            Granularity::Sentences,
            Granularity::Paragraphs,
        ] {
            let text = generate(granularity, 1, true, &mut rng);
            assert!(text.starts_with("Lorem ipsum dolor sit amet"), "{text}");
        }
    }

    #[test]
    fn paragraphs_are_separated_by_blank_lines() {
        let mut rng = StdRng::seed_from_u64(3);
        let text = generate(Granularity::Paragraphs, 3, false, &mut rng);
        assert_eq!(text.split("\n\n").count(), 3);
    }
}
