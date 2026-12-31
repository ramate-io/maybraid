//! Dressing reads the final surface. The underlying crest is a Durham height
//! operation and cannot be affected by patch residency or mesh resolution.
mod river;
pub(crate) use river::dress_banks;

use super::*;
use crate::recipe::rand;
use durham::terrain::coast::ShoreSpine;

pub(crate) fn dress(
	patch: &mut Patch,
	world: u32,
	spine: ShoreSpine,
	mut sample: impl FnMut(Vec2) -> Samples,
) -> Result<(), Pending> {
	let tone = crate::formation::lithology(world, spine.station);
	let base = spine.station.x.to_bits().rotate_left(11) ^ spine.station.y.to_bits();
	for i in 0..18u32 {
		let reef = i >= 11;
		let t = if reef { 38. + (i - 11) as f32 * 2.8 } else { -26. + i as f32 * 4. };
		let id = FeatureId {
			world,
			owner: patch.owner,
			recipe: if reef { Recipe::Reef } else { Recipe::Headland },
			candidate: base.wrapping_add(i),
		};
		// Jitter must not use the viewing owner. An adjacent patch considers
		// exactly the same station before applying the half-open owner test.
		let seed = FeatureId { owner: owner(spine.station), ..id }.seed();
		let offset = if reef { 2.4 } else { 7. };
		let point = spine.point(t) + spine.axis.perp() * ((rand(seed, 3) - 0.5) * offset);
		if owner(point) != patch.owner {
			continue;
		}
		let site = sample(point)?;
		let depth = spine.level - site.bed;
		if reef {
			let Some(w) = site.water else { continue };
			if (w - spine.level).abs() > 0.15 || !(0.05..=1.9).contains(&depth) {
				continue;
			}
		} else if !(-15.0..=0.35).contains(&depth) {
			continue;
		}
		let scale = 0.78 + rand(seed, 4) * 0.35;
		let half = if reef {
			Vec3::new(1.35 + rand(seed, 8) * 0.65, 0.48 + rand(seed, 7) * 0.92, 1.65)
		} else {
			Vec3::new(2.4 + 1.45 * rand(seed, 8), 1.4 + rand(seed, 7) * 3.5, 2.3 + rand(seed, 6))
		} * scale;
		let yaw = spine.axis.to_angle() + 0.15 * (t / 15.).cos() + (rand(seed, 9) - 0.5) * 0.45;
		let dip = -0.12 + 0.07 * rand(seed, 11);
		let mut low = site.bed;
		let mut high = low;
		for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
			let support = sample(point + Vec2::from_angle(yaw).rotate(d * half.xz()) * 0.68)?;
			low = low.min(support.bed);
			high = high.max(support.bed);
		}
		if high - low > half.y * 1.6 {
			continue;
		}
		let y = low + half.y * 0.44 - half.x * dip.sin().abs();
		if y + half.y <= site.bed {
			continue;
		}
		patch.insert(Block {
			id,
			center: Vec3::new(point.x, y, point.y),
			half,
			yaw,
			dip,
			tone,
			water_level: Some(spine.level),
			support: low,
		});
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn adjacent_owners_share_a_spine_and_keep_the_gap_clear() -> anyhow::Result<()> {
		let spine = ShoreSpine { station: Vec2::new(92., 30.), axis: Vec2::X, level: 7. };
		let mut ids = std::collections::HashSet::new();
		for cell in [(1, 0), (0, 0)] {
			let mut patch = Patch { owner: cell, blocks: vec![], dunes: None, overflow: 0 };
			dress(&mut patch, 42, spine, |p| {
				Ok(if p.x < 112. {
					Surface { bed: 8., water: None }
				} else {
					Surface { bed: 6.5, water: Some(7.) }
				})
			})
			.map_err(|_| anyhow::anyhow!("unexpected deferred sample"))?;
			for b in patch.blocks {
				assert_eq!(owner(b.center.xz()), cell);
				assert!(ids.insert(b.id.candidate));
				let t = b.center.x - 92.;
				assert!(t + b.half.length() < 20. || t - b.half.length() > 34.);
			}
		}
		assert_eq!(ids.len(), 18);
		Ok(())
	}
}
