//! An offline geographic evidence guard and ordered district-mention detector.
//! This index does not select a neural class for single-district predictions.
use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

const LEXICON: &str = include_str!("../../../data/location-lexicon.tsv");
const FOREIGN: &str = include_str!("../../../data/foreign-countries.tsv");
const DETAILS: &str = include_str!("../../../data/location-details.tsv");
#[derive(Debug)]
pub(crate) struct Place {
    pub kind: &'static str,
    pub id: &'static str,
    pub district_id: &'static str,
    pub name: &'static str,
    pub name_bn: &'static str,
    pub postal: &'static str,
}
struct Index {
    names: HashMap<&'static str, (u64, u64, bool)>,
    deletes: HashMap<String, (u64, u64)>,
    districts: Vec<(Vec<char>, u64, u64)>,
    foreign: HashSet<&'static str>,
    details: HashMap<&'static str, Vec<Place>>,
}
static INDEX: OnceLock<Index> = OnceLock::new();
pub(crate) fn warm() {
    let _ = index();
}
fn index() -> &'static Index {
    INDEX.get_or_init(|| {
        let mut names = HashMap::new();
        let mut deletes: HashMap<String, (u64, u64)> = HashMap::new();
        let mut district_names = Vec::new();
        for line in LEXICON.lines() {
            let mut fields = line.split('\t');
            let (Some(name), Some(owners), Some(districts)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let (Ok(owners), Ok(districts)) = (
                u64::from_str_radix(owners, 16),
                u64::from_str_radix(districts, 16),
            ) else {
                continue;
            };
            let disputed = fields.next() == Some("1");
            names.insert(name, (owners, districts, disputed));
            if districts.count_ones() == 1
                && !name.contains(' ')
                && name.chars().count() >= 4
                && !name.chars().any(|c| c.is_ascii_digit())
            {
                district_names.push((name.chars().collect(), districts, owners));
                for (i, c) in name.char_indices() {
                    let mut deletion = String::with_capacity(name.len());
                    deletion.push_str(&name[..i]);
                    deletion.push_str(&name[i + c.len_utf8()..]);
                    let entry = deletes.entry(deletion).or_default();
                    entry.0 |= districts;
                    entry.1 |= owners;
                }
            }
        }
        let mut details: HashMap<&'static str, Vec<Place>> = HashMap::new();
        for line in DETAILS.lines() {
            let mut f = line.split('\t');
            if let (
                Some(key),
                Some(kind),
                Some(id),
                Some(district_id),
                Some(name),
                Some(name_bn),
                Some(postal),
            ) = (
                f.next(),
                f.next(),
                f.next(),
                f.next(),
                f.next(),
                f.next(),
                f.next(),
            ) {
                details.entry(key).or_default().push(Place {
                    kind,
                    id,
                    district_id,
                    name,
                    name_bn,
                    postal: if postal == "-" { "" } else { postal },
                });
            }
        }
        Index {
            names,
            deletes,
            districts: district_names,
            foreign: FOREIGN.lines().filter(|s| !s.is_empty()).collect(),
            details,
        }
    })
}
#[derive(Debug)]
pub(crate) struct Mention<'a> {
    pub mask: u64,
    pub text: &'a str,
    pub approximate: bool,
    pub ambiguous: bool,
}
#[derive(Debug)]
pub(crate) struct PlaceMatch<'a> {
    pub place: &'static Place,
    pub text: &'a str,
    pub ambiguous: bool,
    pub postcode_disputed: bool,
}
#[derive(Debug)]
pub(crate) struct PostalMatch<'a> {
    pub code: &'a str,
    pub owners: u64,
    pub disputed: bool,
}
#[derive(Debug, Default)]
pub(crate) struct Evidence<'a> {
    pub mask: Option<u64>,
    pub mentions: Vec<Mention<'a>>,
    pub disputed: bool,
    pub foreign: bool,
    pub places: Vec<PlaceMatch<'a>>,
    pub postcodes: Vec<PostalMatch<'a>>,
    pub fuzzy_truncated: bool,
    pub details_truncated: bool,
}
/// The input is the shared core's NFC-normalized, whitespace-collapsed text.
pub(crate) fn analyze(normalized: &str) -> Evidence<'_> {
    let index = index();
    let words: Vec<&str> = normalized.split_whitespace().collect();
    let mut found = Evidence::default();
    let mut i = 0;
    let mut fuzzy_attempts = 0;
    // A country name can also be a Bangladeshi locality, so treat it as
    // conflicting evidence rather than asserting that the address is foreign.
    for start_word in 0..words.len() {
        let start = words[start_word].as_ptr() as usize - normalized.as_ptr() as usize;
        for end_word in start_word..(start_word + 4).min(words.len()) {
            let end = words[end_word].as_ptr() as usize - normalized.as_ptr() as usize
                + words[end_word].len();
            if index.foreign.contains(&normalized[start..end]) {
                found.foreign = true;
            }
        }
    }
    while i < words.len() {
        let start = words[i].as_ptr() as usize - normalized.as_ptr() as usize;
        let mut matched = None;
        for end in (i..(i + 4).min(words.len())).rev() {
            let limit =
                words[end].as_ptr() as usize - normalized.as_ptr() as usize + words[end].len();
            let phrase = &normalized[start..limit];
            if let Some(&(owners, districts, disputed)) = index.names.get(phrase) {
                matched = Some((end, phrase, owners, districts, false, disputed));
                break;
            }
        }
        let fuzzy_eligible = matched.is_none()
            && (4..=32).contains(&words[i].chars().count())
            && !words[i].chars().any(|c| c.is_ascii_digit());
        if fuzzy_eligible && fuzzy_attempts >= 12 {
            found.fuzzy_truncated = true;
        }
        if fuzzy_eligible && fuzzy_attempts < 12 {
            fuzzy_attempts += 1;
            let word = words[i];
            let (mut mask, mut owners) = index.deletes.get(word).copied().unwrap_or((0, 0));
            // A shared deletion handles a one-character substitution. Ambiguous
            // results are discarded rather than forced into one district.
            for (at, c) in word.char_indices() {
                let mut key = String::with_capacity(word.len());
                key.push_str(&word[..at]);
                key.push_str(&word[at + c.len_utf8()..]);
                if let Some(&(district, source_owners)) = index.deletes.get(&key) {
                    mask |= district;
                    owners |= source_owners;
                }
                if let Some(&(source_owners, district, _)) = index.names.get(key.as_str()) {
                    if district != 0 {
                        mask |= district;
                        owners |= source_owners;
                    }
                }
            }
            if mask.count_ones() != 1 && word.chars().count() >= 6 {
                let chars: Vec<char> = word.chars().collect();
                let mut best = 3usize;
                let mut best_mask = 0u64;
                let mut best_owners = 0u64;
                for (other, district, source_owners) in &index.districts {
                    if other.len() > 32 || chars.len().abs_diff(other.len()) > 2 {
                        continue;
                    }
                    let mut prev = [0u8; 33];
                    let mut curr = [0u8; 33];
                    for (j, item) in prev.iter_mut().enumerate().take(other.len() + 1) {
                        *item = j as u8;
                    }
                    for (i, &a) in chars.iter().enumerate() {
                        curr[0] = (i + 1) as u8;
                        for (j, &b) in other.iter().enumerate() {
                            curr[j + 1] = (prev[j + 1] + 1)
                                .min(curr[j] + 1)
                                .min(prev[j] + u8::from(a != b));
                        }
                        std::mem::swap(&mut prev, &mut curr);
                    }
                    let distance = prev[other.len()] as usize;
                    if distance < best {
                        best = distance;
                        best_mask = *district;
                        best_owners = *source_owners;
                    } else if distance == best {
                        best_mask |= *district;
                        best_owners |= *source_owners;
                    }
                }
                if best <= 2 {
                    mask = best_mask;
                    owners = best_owners;
                }
            }
            if mask.count_ones() == 1 {
                matched = Some((i, word, owners, mask, true, false));
            }
        }
        if let Some((end, text, owners, districts, approximate, disputed)) = matched {
            found.disputed |= disputed;
            if !approximate {
                if let Some(places) = index.details.get(text) {
                    for place in places {
                        if !found.places.iter().any(|p| p.place.id == place.id) {
                            if found.places.len() >= 12 {
                                found.details_truncated = true;
                                continue;
                            }
                            let postcode_disputed =
                                index.names.get(place.postal).is_some_and(|x| x.2);
                            found.places.push(PlaceMatch {
                                place,
                                text,
                                ambiguous: places.len() > 1 || owners.count_ones() > 1,
                                postcode_disputed,
                            });
                        }
                    }
                }
                if text.len() == 4
                    && text.bytes().all(|b| b.is_ascii_digit())
                    && !found.postcodes.iter().any(|p| p.code == text)
                {
                    if found.postcodes.len() >= 12 {
                        found.details_truncated = true;
                    } else {
                        found.postcodes.push(PostalMatch {
                            code: text,
                            owners,
                            disputed,
                        });
                    }
                }
            }
            found.mask = Some(found.mask.map_or(owners, |previous| previous & owners));
            if districts.count_ones() == 1 && !found.mentions.iter().any(|m| m.mask == districts) {
                found.mentions.push(Mention {
                    mask: districts,
                    text,
                    approximate,
                    ambiguous: owners.count_ones() > 1,
                });
            }
            i = end + 1;
        } else {
            i += 1;
        }
    }
    found
}
