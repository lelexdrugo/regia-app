//! The few statistics of a series.

/// The middle of `values`, which are not empty.
pub fn median(values: &[f64]) -> f64 {
    quantile(values, 0.5)
}

/// The value below which `part` of them fall, between the two nearest.
pub fn quantile(values: &[f64], part: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let place = part * (sorted.len() - 1) as f64;
    let (below, above) = (place.floor() as usize, place.ceil() as usize);
    sorted[below] + (sorted[above] - sorted[below]) * (place - place.floor())
}

/// A series' noise: the width of its middle half.
pub fn noise(values: &[f64]) -> f64 {
    quantile(values, 0.75) - quantile(values, 0.25)
}

/// `540 to 702, n 10`.
pub fn spread(values: &[f64], digits: usize) -> String {
    format!(
        "{:.digits$} to {:.digits$}, n {}",
        quantile(values, 0.0),
        quantile(values, 1.0),
        values.len()
    )
}

/// A MB is 1,000,000 bytes, as in release.yml.
pub fn mb(bytes: u64) -> f64 {
    bytes as f64 / 1e6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_and_the_width_of_a_series() {
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&[4.0, 1.0, 2.0, 3.0]), 2.5);
        assert_eq!(median(&[7.0]), 7.0);
        assert_eq!(noise(&[1.0, 2.0, 3.0, 4.0, 5.0]), 2.0);
        assert_eq!(spread(&[2.0, 1.26], 1), "1.3 to 2.0, n 2");
        assert_eq!(mb(2_500_000), 2.5);
    }
}
