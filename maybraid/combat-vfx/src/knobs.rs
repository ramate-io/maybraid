//! Process-level intensity settings for the two combat effect families.

use std::sync::LazyLock;

fn intensity(value: Option<&str>) -> f32 {
	value
		.and_then(|value| value.parse::<f32>().ok())
		.filter(|value| value.is_finite())
		.unwrap_or(1.0)
		.clamp(0.25, 2.0)
}

pub fn spirit_intensity() -> f32 {
	static SPIRIT: LazyLock<f32> =
		LazyLock::new(|| intensity(std::env::var("MAYBRAID_SPIRIT_INTENSITY").ok().as_deref()));
	*SPIRIT
}

pub fn ooze_intensity() -> f32 {
	static OOZE: LazyLock<f32> =
		LazyLock::new(|| intensity(std::env::var("MAYBRAID_OOZE_INTENSITY").ok().as_deref()));
	*OOZE
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn intensity_defaults_to_unity_and_bounds_finite_overrides() {
		assert_eq!(intensity(None), 1.0);
		assert_eq!(intensity(Some("NaN")), 1.0);
		assert_eq!(intensity(Some("0")), 0.25);
		assert_eq!(intensity(Some("9")), 2.0);
		assert_eq!(intensity(Some("0.8")), 0.8);
	}
}
