//! Comparing vectors.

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
}
