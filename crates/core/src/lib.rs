//! Shared deterministic Unicode feature extraction and immutable inference.
use icu_normalizer::ComposingNormalizerBorrowed;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const CLASSES: usize = 65;
pub const MAX_INPUT_BYTES: usize = 4096;
const MAGIC: &[u8; 8] = b"THIKANA1";

#[derive(Debug, Error)]
pub enum Error {
    #[error("input exceeds {MAX_INPUT_BYTES} bytes")]
    InputTooLong,
    #[error("invalid or corrupt model: {0}")]
    InvalidModel(&'static str),
    #[error("unsupported model version {0}")]
    UnsupportedVersion(u32),
    #[error("metadata: {0}")]
    Metadata(#[from] serde_json::Error),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct District {
    pub id: String,
    pub name: String,
    pub name_bn: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    pub buckets: usize,
    pub dimensions: usize,
    pub min_ngram: usize,
    pub max_ngram: usize,
    pub temperature: f32,
    pub min_probability: f32,
    pub min_margin: f32,
    pub model_version: String,
    pub districts: Vec<District>,
}
impl Config {
    pub fn validate(&self) -> Result<(), Error> {
        if self.buckets == 0
            || self.buckets > 1_000_000
            || self.dimensions == 0
            || self.dimensions > 1024
            || self.min_ngram == 0
            || self.max_ngram < self.min_ngram
            || self.max_ngram > 32
            || self.districts.len() != 64
            || !self.temperature.is_finite()
            || self.temperature <= 0.0
            || !(0.0..=1.0).contains(&self.min_probability)
            || !(0.0..=1.0).contains(&self.min_margin)
        {
            return Err(Error::InvalidModel("invalid configuration"));
        }
        Ok(())
    }
}
#[derive(Clone)]
pub enum Embeddings {
    F32(Vec<f32>),
    I8 { values: Vec<i8>, scales: Vec<f32> },
}
#[derive(Clone)]
pub struct Thikana {
    pub config: Config,
    pub embeddings: Embeddings,
    pub weights: Vec<f32>,
    pub bias: Vec<f32>,
}
#[derive(Default)]
pub struct Scratch {
    pub normalized: String,
    pub chars: Vec<char>,
    pub features: Vec<usize>,
    pub pooled: Vec<f32>,
    pub probabilities: Vec<f32>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub district: String,
    pub district_bn: String,
    pub district_id: String,
    pub probability: f32,
}
#[derive(Debug, Clone, Serialize)]
pub struct Prediction {
    pub district: Option<String>,
    pub district_bn: Option<String>,
    pub district_id: Option<String>,
    pub confidence: f32,
    pub margin: f32,
    pub unknown_probability: f32,
    pub status: &'static str,
    pub model_version: String,
    pub candidates: Vec<Candidate>,
}

/// NFC, case folding by Unicode lowercase, Bengali digits, and punctuation separation.
pub fn normalize(input: &str, out: &mut String) -> Result<(), Error> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(Error::InputTooLong);
    }
    out.clear();
    let nfc = ComposingNormalizerBorrowed::new_nfc().normalize(input);
    let mut pending_space = false;
    for c in nfc.chars().flat_map(char::to_lowercase) {
        if matches!(c, '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{feff}') {
            continue;
        }
        let c = if ('০'..='৯').contains(&c) {
            char::from_u32('0' as u32 + c as u32 - '০' as u32).unwrap()
        } else {
            c
        };
        // Bengali combining marks and virama are in this range and must stay attached.
        if c.is_alphanumeric() || ('\u{0980}'..='\u{09ff}').contains(&c) {
            if pending_space && !out.is_empty() {
                out.push(' ');
            }
            pending_space = false;
            out.push(c);
        } else {
            pending_space = true;
        }
    }
    Ok(())
}
fn hash_char(mut hash: u64, c: char) -> u64 {
    let mut buf = [0; 4];
    for b in c.encode_utf8(&mut buf).bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    hash
}
/// Hashes scalar n-grams without constructing n-gram strings.
pub fn features(input: &str, config: &Config, scratch: &mut Scratch) -> Result<(), Error> {
    normalize(input, &mut scratch.normalized)?;
    scratch.features.clear();
    for word in scratch.normalized.split_whitespace() {
        scratch.chars.clear();
        scratch.chars.push('^');
        scratch.chars.extend(word.chars());
        scratch.chars.push('$');
        for start in 0..scratch.chars.len() {
            let mut h = hash_char(14695981039346656037, 'c');
            for end in start..scratch.chars.len().min(start + config.max_ngram) {
                h = hash_char(h, scratch.chars[end]);
                if end + 1 - start >= config.min_ngram {
                    scratch.features.push((h % config.buckets as u64) as usize);
                }
            }
        }
    }
    Ok(())
}
impl Thikana {
    pub fn validate(&self) -> Result<(), Error> {
        self.config.validate()?;
        let n = self.config.buckets * self.config.dimensions;
        match &self.embeddings {
            Embeddings::F32(v) if v.len() == n && v.iter().all(|x| x.is_finite()) => {}
            Embeddings::I8 { values, scales }
                if values.len() == n
                    && scales.len() == self.config.buckets
                    && scales.iter().all(|x| x.is_finite() && *x >= 0.0) => {}
            _ => return Err(Error::InvalidModel("invalid embeddings")),
        }
        if self.weights.len() != CLASSES * self.config.dimensions
            || self.bias.len() != CLASSES
            || !self.weights.iter().chain(&self.bias).all(|x| x.is_finite())
        {
            return Err(Error::InvalidModel("invalid classifier"));
        }
        Ok(())
    }
    pub fn probabilities(&self, address: &str, s: &mut Scratch) -> Result<(), Error> {
        features(address, &self.config, s)?;
        let d = self.config.dimensions;
        s.pooled.clear();
        s.pooled.resize(d, 0.0);
        s.probabilities.clear();
        s.probabilities.resize(CLASSES, 0.0);
        if s.features.is_empty() {
            s.probabilities[64] = 1.0;
            return Ok(());
        }
        for &row in &s.features {
            let offset = row * d;
            match &self.embeddings {
                Embeddings::F32(v) => {
                    for j in 0..d {
                        s.pooled[j] += v[offset + j];
                    }
                }
                Embeddings::I8 { values, scales } => {
                    for j in 0..d {
                        s.pooled[j] += values[offset + j] as f32 * scales[row];
                    }
                }
            }
        }
        let inv = 1.0 / s.features.len() as f32;
        for x in &mut s.pooled {
            *x *= inv;
        }
        for c in 0..CLASSES {
            let mut z = self.bias[c];
            for j in 0..d {
                z += self.weights[c * d + j] * s.pooled[j];
            }
            s.probabilities[c] = z / self.config.temperature;
        }
        let max = s
            .probabilities
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        let mut sum = 0.0;
        for p in &mut s.probabilities {
            *p = (*p - max).exp();
            sum += *p;
        }
        for p in &mut s.probabilities {
            *p /= sum;
        }
        Ok(())
    }
    pub fn predict_with_scratch(
        &self,
        address: &str,
        s: &mut Scratch,
    ) -> Result<Prediction, Error> {
        self.predict_k_with_scratch(address, 0, s)
    }
    pub fn predict(&self, address: &str) -> Result<Prediction, Error> {
        self.predict_with_scratch(address, &mut Scratch::default())
    }
    pub fn predict_top_k(&self, address: &str, k: usize) -> Result<Prediction, Error> {
        self.predict_k_with_scratch(address, k, &mut Scratch::default())
    }
    pub fn predict_batch(&self, addresses: &[String]) -> Result<Vec<Prediction>, Error> {
        let mut scratch = Scratch::default();
        addresses
            .iter()
            .map(|a| self.predict_with_scratch(a, &mut scratch))
            .collect()
    }
    pub fn model_info(&self) -> &Config {
        &self.config
    }
    fn predict_k_with_scratch(
        &self,
        address: &str,
        k: usize,
        s: &mut Scratch,
    ) -> Result<Prediction, Error> {
        self.probabilities(address, s)?;
        // A single scan avoids sorting and allocation for the common top-class path.
        // Strict comparisons retain the lowest class index when probabilities tie.
        let mut first = 0;
        let mut second = 1;
        if s.probabilities[second] > s.probabilities[first] {
            std::mem::swap(&mut first, &mut second);
        }
        for i in 2..CLASSES {
            if s.probabilities[i] > s.probabilities[first] {
                second = first;
                first = i;
            } else if s.probabilities[i] > s.probabilities[second] {
                second = i;
            }
        }
        let p = s.probabilities[first];
        let margin = p - s.probabilities[second];
        let accepted =
            first < 64 && p >= self.config.min_probability && margin >= self.config.min_margin;
        let district = if accepted {
            Some(&self.config.districts[first])
        } else {
            None
        };
        let mut indices: [usize; CLASSES] = std::array::from_fn(|i| i);
        if k > 0 {
            indices.sort_unstable_by(|&a, &b| {
                s.probabilities[b]
                    .total_cmp(&s.probabilities[a])
                    .then(a.cmp(&b))
            });
        }
        let candidates = indices
            .iter()
            .copied()
            .filter(|&i| i < 64)
            .take(k.min(64))
            .map(|i| {
                let d = &self.config.districts[i];
                Candidate {
                    district: d.name.clone(),
                    district_bn: d.name_bn.clone(),
                    district_id: d.id.clone(),
                    probability: s.probabilities[i],
                }
            })
            .collect();
        Ok(Prediction {
            district: district.map(|d| d.name.clone()),
            district_bn: district.map(|d| d.name_bn.clone()),
            district_id: district.map(|d| d.id.clone()),
            confidence: p,
            margin,
            unknown_probability: s.probabilities[64],
            status: if accepted { "matched" } else { "unknown" },
            model_version: self.config.model_version.clone(),
            candidates,
        })
    }
    pub fn quantize(&self) -> Result<Self, Error> {
        self.validate()?;
        let Embeddings::F32(v) = &self.embeddings else {
            return Ok(self.clone());
        };
        let d = self.config.dimensions;
        let mut values = Vec::with_capacity(v.len());
        let mut scales = Vec::with_capacity(self.config.buckets);
        for row in v.chunks_exact(d) {
            let max = row.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            let scale = max / 127.0;
            scales.push(scale);
            values.extend(row.iter().map(|x| {
                if scale == 0.0 {
                    0
                } else {
                    (x / scale).round().clamp(-127.0, 127.0) as i8
                }
            }));
        }
        let mut m = self.clone();
        m.embeddings = Embeddings::I8 { values, scales };
        Ok(m)
    }
    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        self.validate()?;
        let meta = serde_json::to_vec(&self.config)?;
        let mut out = Vec::new();
        out.extend(MAGIC);
        out.extend(1u32.to_le_bytes());
        out.extend((meta.len() as u32).to_le_bytes());
        out.push(if matches!(self.embeddings, Embeddings::I8 { .. }) {
            1
        } else {
            0
        });
        out.extend(meta);
        fn floats(out: &mut Vec<u8>, v: &[f32]) {
            for x in v {
                out.extend(x.to_le_bytes());
            }
        }
        match &self.embeddings {
            Embeddings::F32(v) => floats(&mut out, v),
            Embeddings::I8 { values, scales } => {
                out.extend(values.iter().map(|x| *x as u8));
                floats(&mut out, scales);
            }
        }
        floats(&mut out, &self.weights);
        floats(&mut out, &self.bias);
        let crc = crc32fast::hash(&out);
        out.extend(crc.to_le_bytes());
        Ok(out)
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() < 21 || &bytes[..8] != MAGIC {
            return Err(Error::InvalidModel("header"));
        }
        let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        if version != 1 {
            return Err(Error::UnsupportedVersion(version));
        }
        let crc = u32::from_le_bytes(bytes[bytes.len() - 4..].try_into().unwrap());
        if crc32fast::hash(&bytes[..bytes.len() - 4]) != crc {
            return Err(Error::InvalidModel("checksum"));
        }
        let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let end = 17usize
            .checked_add(len)
            .ok_or(Error::InvalidModel("metadata length"))?;
        if end > bytes.len() - 4 {
            return Err(Error::InvalidModel("metadata length"));
        }
        let config: Config = serde_json::from_slice(&bytes[17..end])?;
        config.validate()?;
        let n = config.buckets * config.dimensions;
        let expected = match bytes[16] {
            0 => n * 4,
            1 => n + config.buckets * 4,
            _ => return Err(Error::InvalidModel("precision")),
        } + (CLASSES * config.dimensions + CLASSES) * 4;
        if bytes.len() - 4 - end != expected {
            return Err(Error::InvalidModel("weight length"));
        }
        let mut pos = end;
        fn read_floats(b: &[u8], pos: &mut usize, n: usize) -> Vec<f32> {
            let v = b[*pos..*pos + n * 4]
                .chunks_exact(4)
                .map(|x| f32::from_le_bytes(x.try_into().unwrap()))
                .collect();
            *pos += n * 4;
            v
        }
        let embeddings = if bytes[16] == 0 {
            Embeddings::F32(read_floats(bytes, &mut pos, n))
        } else {
            let values = bytes[pos..pos + n].iter().map(|x| *x as i8).collect();
            pos += n;
            Embeddings::I8 {
                values,
                scales: read_floats(bytes, &mut pos, config.buckets),
            }
        };
        let weights = read_floats(bytes, &mut pos, CLASSES * config.dimensions);
        let bias = read_floats(bytes, &mut pos, CLASSES);
        let m = Self {
            config,
            embeddings,
            weights,
            bias,
        };
        m.validate()?;
        Ok(m)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalization_preserves_bengali() {
        let mut s = String::new();
        normalize("  রাজশাহী, ঢাকা ১২৩\u{200d}  ", &mut s).unwrap();
        assert_eq!(s, "রাজশাহী ঢাকা 123");
        normalize("A\u{308}", &mut s).unwrap();
        assert_eq!(s, "ä");
    }
}

#[cfg(test)]
mod model_tests {
    use super::*;
    fn model() -> Thikana {
        Thikana {
            config: Config {
                buckets: 8,
                dimensions: 2,
                min_ngram: 2,
                max_ngram: 3,
                temperature: 1.0,
                min_probability: 0.85,
                min_margin: 0.15,
                model_version: "test".into(),
                districts: (0..64)
                    .map(|i| District {
                        id: i.to_string(),
                        name: i.to_string(),
                        name_bn: i.to_string(),
                    })
                    .collect(),
            },
            embeddings: Embeddings::F32((0..16).map(|i| i as f32 * 0.01).collect()),
            weights: (0..130).map(|i| i as f32 * 0.001).collect(),
            bias: vec![0.0; 65],
        }
    }
    #[test]
    fn roundtrip_quantization_and_corruption() {
        let m = model();
        let bytes = m.to_bytes().unwrap();
        let restored = Thikana::from_bytes(&bytes).unwrap();
        let mut a = Scratch::default();
        let mut b = Scratch::default();
        m.probabilities("রাজশাহী", &mut a).unwrap();
        restored
            .quantize()
            .unwrap()
            .probabilities("রাজশাহী", &mut b)
            .unwrap();
        assert!(a
            .probabilities
            .iter()
            .zip(&b.probabilities)
            .all(|(x, y)| (x - y).abs() < 0.001));
        let mut corrupted = bytes;
        corrupted[20] ^= 1;
        assert!(Thikana::from_bytes(&corrupted).is_err());
        let q = restored.quantize().unwrap();
        assert!(Thikana::from_bytes(&q.to_bytes().unwrap()).is_ok());
    }
    #[test]
    fn empty_and_bounds() {
        let m = model();
        assert_eq!(m.predict("!!!").unwrap().status, "unknown");
        assert!(matches!(
            m.predict(&"a".repeat(MAX_INPUT_BYTES + 1)),
            Err(Error::InputTooLong)
        ));
    }
    #[test]
    fn top_class_path_matches_sorted_candidates_and_ties() {
        let mut m = model();
        for address in ["test", "ঢাকা ১২৩", "", "!!!"] {
            let a = m.predict(address).unwrap();
            let b = m.predict_top_k(address, 3).unwrap();
            assert_eq!(a.district_id, b.district_id);
            assert_eq!(a.confidence, b.confidence);
            assert_eq!(a.margin, b.margin);
        }
        m.weights.fill(0.0);
        m.bias.fill(0.0);
        m.config.min_probability = 0.0;
        m.config.min_margin = 0.0;
        let a = m.predict("abc").unwrap();
        let b = m.predict_top_k("abc", 3).unwrap();
        assert_eq!(a.district_id.as_deref(), Some("0"));
        assert_eq!(a.district_id, b.district_id);
        assert_eq!(b.candidates[0].district_id, "0");
        assert_eq!(b.candidates[1].district_id, "1");
    }
    #[test]
    fn feature_hash_is_stable() {
        let m = model();
        let mut a = Scratch::default();
        let mut b = Scratch::default();
        features("ঢাকা ১২৩", &m.config, &mut a).unwrap();
        features("ঢাকা 123", &m.config, &mut b).unwrap();
        assert_eq!(a.features, b.features);
    }
    #[test]
    fn embedding_gradient_matches_finite_difference() {
        let m = model();
        let mut s = Scratch::default();
        m.probabilities("test", &mut s).unwrap();
        let row = s.features[0];
        let repeats = s.features.iter().filter(|&&r| r == row).count() as f32;
        let label = 2;
        let analytic = (0..CLASSES)
            .map(|c| (s.probabilities[c] - if c == label { 1.0 } else { 0.0 }) * m.weights[c * 2])
            .sum::<f32>()
            * repeats
            / s.features.len() as f32;
        let loss = |delta: f32| {
            let mut m = m.clone();
            if let Embeddings::F32(v) = &mut m.embeddings {
                v[row * 2] += delta;
            }
            let mut s = Scratch::default();
            m.probabilities("test", &mut s).unwrap();
            -s.probabilities[label].ln()
        };
        let eps = 0.01;
        let numerical = (loss(eps) - loss(-eps)) / (2.0 * eps);
        assert!(
            (analytic - numerical).abs() < 0.0001,
            "{analytic} {numerical}"
        );
    }
}
