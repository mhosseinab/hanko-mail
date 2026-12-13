//! Comparing vectors, and joining two ranked lists.

use std::collections::HashMap;

use crate::error::Result;

/// The vector in whole numbers, scaled so that the largest is 127 or -127.
pub(crate) fn pack(vector: &[f32]) -> Vec<i8> {
    let largest = vector.iter().fold(0f32, |most, n| most.max(n.abs()));
    if largest == 0.0 {
        return vec![0; vector.len()];
    }
    vector.iter().map(|n| (n / largest * 127.0).round() as i8).collect()
}

/// How close two vectors are: 1 the same direction, 0 nothing in common. An error for vectors of
/// different lengths, which are of different models.
pub fn score(a: &[i8], b: &[i8]) -> Result<f32> {
    if a.len() != b.len() {
        return Err("These vectors are of two different models.".into());
    }
    let dot = |x: &[i8], y: &[i8]| x.iter().zip(y).map(|(x, y)| i32::from(*x) * i32::from(*y)).sum::<i32>() as f32;
    let lengths = (dot(a, a) * dot(b, b)).sqrt();
    Ok(if lengths == 0.0 { 0.0 } else { dot(a, b) / lengths })
}

/// Two ranked lists of ids as one, best first (reciprocal rank fusion): high in either list is
/// good, in both better. Only the order counts, so the lists' own scores need not be comparable.
pub fn fuse(a: &[i64], b: &[i64]) -> Vec<(i64, f32)> {
    /// The usual constant: it keeps the first few places from outweighing all else.
    const K: f32 = 60.0;
    let mut sums: HashMap<i64, f32> = HashMap::new();
    for list in [a, b] {
        for (place, id) in list.iter().enumerate() {
            *sums.entry(*id).or_default() += 1.0 / (K + 1.0 + place as f32);
        }
    }
    ranked(sums)
}

/// The highest score first; the same score in the order of the ids, so the result is always the same.
fn ranked(scores: HashMap<i64, f32>) -> Vec<(i64, f32)> {
    let mut all: Vec<(i64, f32)> = scores.into_iter().collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packing_keeps_the_direction() {
        assert_eq!(pack(&[0.5, -0.25, 0.0]), [127, -64, 0]);
        assert_eq!(pack(&[-0.001, 0.0005]), [-127, 64]);
        assert_eq!(pack(&[0.0, 0.0]), [0, 0]);
    }

    #[test]
    fn the_score_is_the_cosine() {
        assert!((score(&[127, 0], &[64, 0]).unwrap() - 1.0).abs() < 1e-6);
        assert_eq!(score(&[127, 0], &[0, 127]).unwrap(), 0.0);
        assert!((score(&[127, 0], &[-127, 0]).unwrap() + 1.0).abs() < 1e-6);
        assert!((score(&[-128; 4096], &[-128; 4096]).unwrap() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_text_the_model_knew_no_word_of_is_close_to_nothing() {
        assert_eq!(score(&[0, 0], &[127, 3]).unwrap(), 0.0);
    }

    #[test]
    fn vectors_of_two_models_are_not_compared() {
        assert!(score(&[1; 384], &[1; 256]).is_err());
    }

    #[test]
    fn high_in_both_lists_beats_first_in_one() {
        let order = |a: &[i64], b: &[i64]| fuse(a, b).iter().map(|f| f.0).collect::<Vec<_>>();
        assert_eq!(order(&[1, 2, 3], &[4, 2, 5]), [2, 1, 4, 3, 5]);
        assert_eq!(order(&[], &[7, 8]), [7, 8]);
        assert_eq!(fuse(&[1], &[1])[0].1, 2.0 / 61.0);
        assert!(fuse(&[], &[]).is_empty());
    }
}
