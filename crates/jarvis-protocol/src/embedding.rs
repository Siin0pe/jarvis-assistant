//! The meaning of a text as a direction: two texts close in meaning have
//! close directions, whatever their languages.

/// A text's vector, scaled to length 1, so the closeness of two of them is
/// their dot product (the cosine of their angle).
#[derive(Debug, Clone, PartialEq)]
pub struct Embedding(Vec<f32>);

impl Embedding {
    /// The direction of `values`; `None` when they have none: no value, all
    /// zero, or one that is not finite.
    #[must_use]
    pub fn new(mut values: Vec<f32>) -> Option<Self> {
        let length = values.iter().map(|value| value * value).sum::<f32>().sqrt();
        if !length.is_normal() {
            return None;
        }
        for value in &mut values {
            *value /= length;
        }
        Some(Self(values))
    }

    /// How close the two meanings are, from -1 to 1. Both come from the same
    /// model, so they hold as many values.
    #[must_use]
    pub fn closeness(&self, other: &Self) -> f32 {
        self.0.iter().zip(&other.0).map(|(a, b)| a * b).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::Embedding;

    #[test]
    fn closeness_reads_the_direction_and_not_the_length() {
        let east = Embedding::new(vec![1.0, 0.0]).unwrap();
        let far_east = Embedding::new(vec![250.0, 0.0]).unwrap();
        let north = Embedding::new(vec![0.0, 3.0]).unwrap();
        let west = Embedding::new(vec![-2.0, 0.0]).unwrap();
        for (other, expected) in [(&far_east, 1.0), (&north, 0.0), (&west, -1.0)] {
            assert!((east.closeness(other) - expected).abs() < 1e-6, "{other:?}");
        }
    }

    #[test]
    fn values_without_a_direction_are_refused() {
        for values in [
            vec![],
            vec![0.0, 0.0],
            vec![f32::NAN, 1.0],
            vec![f32::INFINITY],
        ] {
            assert_eq!(Embedding::new(values.clone()), None, "{values:?}");
        }
    }
}
