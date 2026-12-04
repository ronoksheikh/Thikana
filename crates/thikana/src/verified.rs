//! Streaming, aggregate-only evaluation on manually verified delivery data.
use serde::Serialize;
use std::io::Read;
use thikana_core::{Scratch, Thikana};
#[derive(Default, Serialize)]
struct DistrictMetrics {
    district_id: String,
    total: usize,
    accepted: usize,
    correct: usize,
}
#[derive(Serialize)]
pub struct Report {
    model_version: String,
    total: usize,
    accepted: usize,
    correct: usize,
    wrong_assignments: usize,
    rejected: usize,
    coverage: f64,
    accepted_precision: Option<f64>,
    districts: Vec<DistrictMetrics>,
}
pub fn evaluate<R: Read>(
    model: &Thikana,
    input: R,
    address_column: &str,
    district_column: &str,
) -> Result<Report, String> {
    let mut reader = csv::Reader::from_reader(input);
    let headers = reader
        .headers()
        .map_err(|_| "unable to read CSV header".to_string())?
        .clone();
    let address_idx = headers
        .iter()
        .position(|h| h == address_column)
        .ok_or("address column not found")?;
    let district_idx = headers
        .iter()
        .position(|h| h == district_column)
        .ok_or("verified district column not found")?;
    if address_idx == district_idx {
        return Err("address and district columns must be distinct".into());
    }
    let mut by_district: Vec<DistrictMetrics> = model
        .config
        .districts
        .iter()
        .map(|d| DistrictMetrics {
            district_id: d.id.clone(),
            ..Default::default()
        })
        .collect();
    let (mut total, mut accepted, mut correct) = (0usize, 0usize, 0usize);
    let mut scratch = Scratch::default();
    for (i, record) in reader.records().enumerate() {
        let record = record.map_err(|_| format!("invalid CSV record at row {}", i + 2))?;
        let address = record
            .get(address_idx)
            .ok_or_else(|| format!("missing address at row {}", i + 2))?;
        let label = record
            .get(district_idx)
            .ok_or_else(|| format!("missing district at row {}", i + 2))?
            .trim();
        let index = model
            .config
            .districts
            .iter()
            .position(|d| d.id == label)
            .ok_or_else(|| {
                format!(
                    "invalid verified district ID at row {} (expected BD-01 through BD-64)",
                    i + 2
                )
            })?;
        if address.trim().is_empty() {
            return Err(format!("empty address at row {}", i + 2));
        }
        let p = model
            .predict_with_scratch(address, &mut scratch)
            .map_err(|_| format!("invalid address at row {}", i + 2))?;
        total += 1;
        by_district[index].total += 1;
        if p.status == "matched" {
            accepted += 1;
            by_district[index].accepted += 1;
            if p.district_id.as_deref() == Some(label) {
                correct += 1;
                by_district[index].correct += 1
            }
        }
    }
    if total == 0 {
        return Err("CSV contains no records".into());
    }
    let districts = by_district.into_iter().filter(|d| d.total > 0).collect();
    Ok(Report {
        model_version: model.config.model_version.clone(),
        total,
        accepted,
        correct,
        wrong_assignments: accepted - correct,
        rejected: total - accepted,
        coverage: accepted as f64 / total as f64,
        accepted_precision: if accepted == 0 {
            None
        } else {
            Some(correct as f64 / accepted as f64)
        },
        districts,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_aggregate_output_and_valid_labels() {
        let model =
            Thikana::from_bytes(include_bytes!("../../../models/Thikana-Base.int8")).unwrap();
        let csv =
            "address,verified_district_id\n\"Savar, Dhaka\",BD-13\n\"house 15 road 2\",BD-54\n";
        let report = evaluate(&model, csv.as_bytes(), "address", "verified_district_id").unwrap();
        let json = serde_json::to_string(&report).unwrap();
        assert!(!json.contains("Savar"));
        assert!(!json.contains("house 15"));
        assert_eq!(report.total, 2);
        assert_eq!(report.districts.len(), 2);
        assert!(evaluate(
            &model,
            "address,verified_district_id\nsecret,wrong\n".as_bytes(),
            "address",
            "verified_district_id"
        )
        .is_err());
    }
}
