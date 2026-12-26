//! Document calibration: raw Vanguard logit -> P(AI) by linear interpolation over the fitted points,
//! and the raw-score thresholds behind the document classes. Mirrors `litmus_engine/calibration.py`.

use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;

use crate::error::EngineError;

/// Small epsilon, the same as the Python module.
pub const EPS: f64 = 1e-6;

/// `sigmoid(x)` written so large negative inputs cannot overflow.
#[must_use]
pub fn sigmoid(x: f64) -> f64 {
    if x >= 0.0 {
        1.0 / (1.0 + (-x).exp())
    } else {
        let e = x.exp();
        e / (1.0 + e)
    }
}

/// `logit(p)` clipped to `[EPS, 1 - EPS]`.
#[must_use]
pub fn logit(p: f64) -> f64 {
    let p = p.clamp(EPS, 1.0 - EPS);
    (p / (1.0 - p)).ln()
}

/// A logistic model (`intercept + sum(coef[k] * feats[k])` through `sigmoid`).
#[derive(Debug, Clone, Deserialize)]
pub struct LinearModel {
    /// Free term.
    pub intercept: f64,
    /// Weights by feature name.
    pub coef: HashMap<String, f64>,
    /// Highlight threshold (only the sentence model carries it).
    #[serde(default)]
    pub highlight: Option<f64>,
}

impl LinearModel {
    /// `sigmoid(intercept + sum(coef * value))`; a missing feature counts as 0.0, like the Python
    /// `feats[k]` over the keys of `coef`.
    #[must_use]
    pub fn score(&self, feats: &HashMap<String, f64>) -> f64 {
        let mut z = self.intercept;
        for (k, c) in &self.coef {
            z += c * feats.get(k).copied().unwrap_or(0.0);
        }
        sigmoid(z)
    }
}

/// Thresholds of the document verdicts (keys of `calibration-int8.json`).
#[derive(Debug, Clone, Deserialize)]
pub struct Thresholds {
    /// Median raw score of the benchmark.
    #[serde(default)]
    pub raw_p50: f64,
    /// AI at high confidence when the raw score is at least this.
    pub ai_high_raw: f64,
    /// AI at moderate confidence when the raw score is at least this.
    pub ai_moderate_raw: f64,
    /// Human at high confidence when the raw score is at most this.
    pub human_high_raw: f64,
    /// Human at moderate confidence when the raw score is at most this.
    pub human_moderate_raw: f64,
}

/// What `calibration-int8.json` carries that the runtime uses.
#[derive(Debug, Clone, Deserialize)]
pub struct Calibration {
    /// Fitted date (`"2026-12-17"`), used in `model_version`.
    #[serde(default)]
    pub fitted: String,
    /// Isotonic points `[raw_logit, p_ai]`, sorted by the first value.
    pub points: Vec<[f64; 2]>,
    /// Class thresholds.
    pub thresholds: Thresholds,
}

impl Calibration {
    /// Load a calibration JSON file.
    ///
    /// # Errors
    /// Returns 500 `internal_error` when the file cannot be read or parsed.
    pub fn load(path: &Path) -> Result<Self, EngineError> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| EngineError::internal(format!("calibration {}: {e}", path.display())))?;
        serde_json::from_str(&raw).map_err(|e| EngineError::internal(format!("calibration JSON: {e}")))
    }

    /// `numpy.interp(raw_logit, xs, ys)`: flat outside the points, linear between them.
    #[must_use]
    pub fn calibrate_doc(&self, raw_logit: f64) -> f64 {
        interp(raw_logit, &self.points)
    }

    /// Document confidence for a class, from the raw-score thresholds (`None` for `mixed`).
    #[must_use]
    pub fn doc_confidence(&self, raw_logit: f64, class: &str) -> Option<&'static str> {
        let t = &self.thresholds;
        let raw = sigmoid(raw_logit);
        match class {
            "ai" => Some(if raw >= t.ai_high_raw {
                "high"
            } else if raw >= t.ai_moderate_raw {
                "moderate"
            } else {
                "uncertain"
            }),
            "human" => Some(if raw <= t.human_high_raw {
                "high"
            } else if raw <= t.human_moderate_raw {
                "moderate"
            } else {
                "uncertain"
            }),
            _ => None,
        }
    }
}

/// Linear interpolation over `[x, y]` points sorted by `x`, matching `numpy.interp` for an empty
/// points list returning 0.0 and flat extrapolation at both ends.
#[must_use]
pub fn interp(x: f64, points: &[[f64; 2]]) -> f64 {
    let Some(&[fx, fy]) = points.first() else {
        return 0.0;
    };
    // np.interp: an exact hit on a knot returns the last point with that x (duplicates resolve to the later one)
    if let Some(&[_, ey]) = points.iter().rev().find(|p| p[0].total_cmp(&x).is_eq()) {
        return ey;
    }
    if x < fx {
        return fy;
    }
    let Some(&[lx, ly]) = points.last() else {
        return 0.0;
    };
    if x > lx {
        return ly;
    }
    for (left, right) in points.iter().zip(points.iter().skip(1)) {
        let [ax, ay] = *left;
        let [bx, by] = *right;
        if x > ax && x < bx {
            let span = bx - ax;
            let t = (x - ax) / span;
            return ay + t * (by - ay);
        }
    }
    ly
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Calibration {
        Calibration {
            fitted: "2026-12-17".into(),
            points: vec![[-2.0, 0.1], [0.0, 0.4], [2.0, 0.9]],
            thresholds: Thresholds {
                raw_p50: 0.5,
                ai_high_raw: 0.9,
                ai_moderate_raw: 0.7,
                human_high_raw: 0.1,
                human_moderate_raw: 0.3,
            },
        }
    }

    #[test]
    fn interp_is_flat_outside_the_knots() {
        let c = sample();
        assert!((c.calibrate_doc(-9.0) - 0.1).abs() < 1e-12);
        assert!((c.calibrate_doc(9.0) - 0.9).abs() < 1e-12);
    }

    #[test]
    fn interp_hits_knots_and_midpoints() {
        let c = sample();
        assert!((c.calibrate_doc(-2.0) - 0.1).abs() < 1e-12);
        assert!((c.calibrate_doc(0.0) - 0.4).abs() < 1e-12);
        assert!((c.calibrate_doc(2.0) - 0.9).abs() < 1e-12);
        // between -2 and 0: halfway = 0.25
        assert!((c.calibrate_doc(-1.0) - 0.25).abs() < 1e-12);
        // between 0 and 2: at 1.0 = 0.65
        assert!((c.calibrate_doc(1.0) - 0.65).abs() < 1e-12);
    }

    #[test]
    fn interp_empty_points_is_zero() {
        assert!(interp(0.5, &[]).abs() < 1e-12);
    }

    #[test]
    fn interp_with_duplicate_x_returns_the_later_value() {
        let pts = [[0.0, 0.2], [0.0, 0.5], [1.0, 1.0]];
        assert!((interp(0.0, &pts) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn confidence_follows_the_raw_thresholds_inclusively() {
        let c = sample();
        assert_eq!(c.doc_confidence(logit(0.9) + 0.001, "ai"), Some("high"));
        assert_eq!(c.doc_confidence(logit(0.9) - 0.001, "ai"), Some("moderate"));
        assert_eq!(c.doc_confidence(logit(0.7) + 0.001, "ai"), Some("moderate"));
        assert_eq!(c.doc_confidence(logit(0.7) - 0.001, "ai"), Some("uncertain"));
        assert_eq!(c.doc_confidence(logit(0.1) - 0.001, "human"), Some("high"));
        assert_eq!(c.doc_confidence(logit(0.1) + 0.001, "human"), Some("moderate"));
        assert_eq!(c.doc_confidence(logit(0.3) - 0.001, "human"), Some("moderate"));
        assert_eq!(c.doc_confidence(logit(0.3) + 0.001, "human"), Some("uncertain"));
        assert_eq!(c.doc_confidence(0.0, "mixed"), None);
    }

    #[test]
    fn sigmoid_and_logit_are_stable_and_inverse() {
        assert!((sigmoid(0.0) - 0.5).abs() < 1e-12);
        assert!(sigmoid(-1000.0) >= 0.0 && sigmoid(-1000.0) < 1e-12);
        assert!((sigmoid(1000.0) - 1.0).abs() < 1e-12);
        for p in [0.01, 0.3, 0.9] {
            assert!((sigmoid(logit(p)) - p).abs() < 1e-12);
        }
        assert!(logit(0.0).is_finite() && logit(1.0).is_finite());
    }

    #[test]
    fn linear_model_uses_only_known_coefficients() {
        let m = LinearModel {
            intercept: -0.5,
            coef: HashMap::from([("a".to_owned(), 2.0), ("b".to_owned(), 1.0)]),
            highlight: None,
        };
        let feats = HashMap::from([("a".to_owned(), 1.0), ("extra".to_owned(), 99.0)]);
        assert!((m.score(&feats) - sigmoid(1.5)).abs() < 1e-12);
    }

    #[test]
    fn real_int8_calibration_loads_and_is_monotone() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../engine/data/calibration-int8.json");
        let cal = Calibration::load(&path).expect("calibration file");
        assert_eq!(cal.points.len(), 41);
        let mut last = f64::NEG_INFINITY;
        for p in &cal.points {
            let v = cal.calibrate_doc(p[0]);
            assert!(v >= last - 1e-12);
            last = v;
        }
        // raw 19.0 is far above the last point: returns its p (0.995 clip)
        assert!((cal.calibrate_doc(19.0) - 0.995).abs() < 1e-3);
    }
}
