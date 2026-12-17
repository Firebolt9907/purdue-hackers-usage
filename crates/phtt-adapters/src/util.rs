use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer};

use phtt_core::UsageRecord;

/// Token counters are integers in every known history, but a float or null must not
/// poison the whole line.
pub(crate) fn lenient_u64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    let n = Option::<serde_json::Number>::deserialize(d)?;
    Ok(n.and_then(|n| {
        n.as_u64()
            .or_else(|| n.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64))
    }))
}

pub(crate) fn parse_rfc3339_ms(s: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|d| d.timestamp_millis())
}

pub(crate) fn has_extension(path: &Path, ext: &str) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

/// Existing directories among `candidates` then `extras`, without duplicates.
pub(crate) fn existing_dirs(candidates: Vec<PathBuf>, extras: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for p in candidates.into_iter().chain(extras.iter().cloned()) {
        if p.is_dir() && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

pub(crate) fn is_t3(s: &str) -> bool {
    s.to_ascii_lowercase().contains("t3")
}

/// Drops records that report nothing or only zeros.
pub(crate) fn push_if_nonzero(out: &mut Vec<UsageRecord>, rec: UsageRecord) {
    if rec.total() > 0 {
        out.push(rec);
    }
}
