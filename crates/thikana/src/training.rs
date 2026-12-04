//! Deterministic synchronous mini-batch SGD with sparse embedding gradients.
use crate::Example;
use rayon::prelude::*;
use std::collections::HashMap;
use thikana_core::{Embeddings, Scratch, Thikana, CLASSES};

struct SampleGradient {
    rows: Vec<usize>,
    pooled: Vec<f32>,
    delta: Vec<f32>,
    embed: Vec<f32>,
    loss: f32,
}
fn sample(model: &Thikana, line: &str) -> Result<SampleGradient, String> {
    let example: Example = serde_json::from_str(line).map_err(|e| e.to_string())?;
    if example.label >= CLASSES {
        return Err("invalid label".into());
    }
    let mut s = Scratch::default();
    model
        .probabilities(&example.address, &mut s)
        .map_err(|e| e.to_string())?;
    let loss = -s.probabilities[example.label].max(1e-30).ln();
    s.probabilities[example.label] -= 1.0;
    for delta in &mut s.probabilities {
        *delta /= model.config.temperature;
    }
    let dim = model.config.dimensions;
    let mut embed = vec![0.0; dim];
    for c in 0..CLASSES {
        for (j, e) in embed.iter_mut().enumerate() {
            *e += s.probabilities[c] * model.weights[c * dim + j];
        }
    }
    if !s.features.is_empty() {
        let scale = 1.0 / s.features.len() as f32;
        for x in &mut embed {
            *x *= scale;
        }
    }
    Ok(SampleGradient {
        rows: s.features,
        pooled: s.pooled,
        delta: s.probabilities,
        embed,
        loss,
    })
}
/// A batch reads immutable weights in parallel; aggregation and updates happen
/// in input order. No worker writes to the model and no dense embedding gradient
/// is allocated. Hash map iteration order only affects disjoint rows.
pub fn step(model: &mut Thikana, lines: &[String], rate: f32) -> Result<f64, String> {
    if lines.is_empty() {
        return Ok(0.0);
    }
    if !matches!(model.embeddings, Embeddings::F32(_)) {
        return Err("training requires FP32 embeddings".into());
    }
    let samples: Vec<SampleGradient> = lines
        .par_iter()
        .map(|line| sample(model, line))
        .collect::<Result<_, _>>()?;
    let dim = model.config.dimensions;
    let mut head = vec![0.0; CLASSES * dim];
    let mut bias = [0.0; CLASSES];
    let mut sparse: HashMap<usize, Vec<f32>> = HashMap::new();
    let mut loss = 0.0f64;
    for s in samples {
        loss += s.loss as f64;
        for c in 0..CLASSES {
            bias[c] += s.delta[c];
            for j in 0..dim {
                head[c * dim + j] += s.delta[c] * s.pooled[j];
            }
        }
        for row in s.rows {
            let v = sparse.entry(row).or_insert_with(|| vec![0.0; dim]);
            for (v, g) in v.iter_mut().zip(&s.embed) {
                *v += g;
            }
        }
    }
    let rate = rate / lines.len() as f32;
    for (w, g) in model.weights.iter_mut().zip(head) {
        *w -= rate * g;
    }
    for (b, g) in model.bias.iter_mut().zip(bias) {
        *b -= rate * g;
    }
    let Embeddings::F32(ref mut weights) = model.embeddings else {
        return Err("training requires FP32 embeddings".into());
    };
    for (row, g) in sparse {
        for (w, g) in weights[row * dim..(row + 1) * dim].iter_mut().zip(g) {
            *w -= rate * g;
        }
    }
    Ok(loss)
}
#[cfg(test)]
mod tests {
    use super::*;
    use thikana_core::{Config, District};
    fn model() -> Thikana {
        Thikana {
            config: Config {
                buckets: 32,
                dimensions: 4,
                min_ngram: 2,
                max_ngram: 3,
                temperature: 1.0,
                min_probability: 0.85,
                min_margin: 0.15,
                model_version: "test".into(),
                districts: (1..=64)
                    .map(|i| District {
                        id: format!("BD-{i:02}"),
                        name: i.to_string(),
                        name_bn: i.to_string(),
                    })
                    .collect(),
            },
            embeddings: Embeddings::F32((0..128).map(|i| i as f32 * 0.001).collect()),
            weights: (0..260).map(|i| i as f32 * 0.0001).collect(),
            bias: vec![0.0; 65],
        }
    }
    #[test]
    fn parallel_batch_is_deterministic() {
        let lines = vec![
            r#"{"address":"রাজশাহী","label":53}"#.into(),
            r#"{"address":"dhaka","label":12}"#.into(),
            r#"{"address":"road 3","label":64}"#.into(),
        ];
        let mut a = model();
        let mut b = model();
        let one = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .unwrap();
        let many = rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .build()
            .unwrap();
        one.install(|| step(&mut a, &lines, 0.3)).unwrap();
        many.install(|| step(&mut b, &lines, 0.3)).unwrap();
        assert_eq!(a.to_bytes().unwrap(), b.to_bytes().unwrap());
    }
    #[test]
    fn loss_decreases_for_single_example() {
        let mut m = model();
        let line = r#"{"address":"dhaka","label":12}"#.to_string();
        let before = sample(&m, &line).unwrap().loss;
        step(&mut m, &[line.clone()], 0.1).unwrap();
        let after = sample(&m, &line).unwrap().loss;
        assert!(after < before, "{before} -> {after}");
    }
    #[test]
    fn minibatch_update_matches_finite_difference() {
        let original = model();
        let line = r#"{"address":"dhaka","label":12}"#.to_string();
        let mut trained = original.clone();
        let lr = 0.1f32;
        step(&mut trained, &[line.clone()], lr).unwrap();
        let idx = 12 * original.config.dimensions;
        let analytic = (original.weights[idx] - trained.weights[idx]) / lr;
        let epsilon = 0.01f32;
        let loss = |offset: f32| {
            let mut m = original.clone();
            m.weights[idx] += offset;
            sample(&m, &line).unwrap().loss
        };
        let numerical = (loss(epsilon) - loss(-epsilon)) / (2.0 * epsilon);
        assert!(
            (analytic - numerical).abs() < 0.0001,
            "gradient {analytic}, finite difference {numerical}"
        );
    }
}
