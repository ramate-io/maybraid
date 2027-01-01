//! A cheap, static approximation for Palm Court. Bake the major footprints
//! into one overhead map when the district is placed. R is proximity to a
//! footing, G is roof height in metres / 64. Neither changes as the camera
//! moves. Bake in world axes so angled sites sample the same footprints.
use bevy::{
	asset::RenderAssetUsages,
	image::ImageSampler,
	prelude::*,
	render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use urbanization_developments::quarters::{Finish, Form, Quarter};

pub(super) const SPAN: f32 = 176.;
const SIZE: usize = 512;
const CELL: f32 = SPAN / SIZE as f32;

pub(super) fn bake(q: &Quarter, rotation: Quat) -> Image {
	let mut data = vec![0u8; SIZE * SIZE * 2];
	for part in &q.parts {
		let body = matches!(part.finish_kind(), Finish::Window | Finish::CollectorPane)
			|| part.form == Form::Shard;
		let size = part.scale;
		let bottom = part.center.y - 0.5 * size.y;
		if (!body && bottom > 0.08) || size.y < 0.18 || part.center.y < 0. {
			continue;
		}
		let circle = matches!(part.form, Form::Frustum(_));
		let half = match part.form {
			Form::Frustum(_) => size.xz(),
			Form::Block | Form::Batter(_) | Form::Shard => size.xz() * 0.5,
			_ => continue,
		};
		let c = (rotation * part.center).xz();
		let height = bottom + size.y;
		let spread = if body { 6. } else { (height * 0.7).clamp(0.52, 2.6) };
		let bound = Vec2::splat(half.length() + spread);
		let pixel = |v: Vec2| {
			((v + SPAN * 0.5) / CELL).clamp(Vec2::ZERO, Vec2::splat(SIZE as f32)).as_uvec2()
		};
		let lo = pixel(c - bound);
		let hi = pixel(c + bound);
		let axis = (rotation * part.rotation * Vec3::X).xz().normalize_or_zero();
		for y in lo.y as usize..hi.y as usize {
			for x in lo.x as usize..hi.x as usize {
				let p = (Vec2::new(x as f32, y as f32) + 0.5) * CELL - SPAN * 0.5 - c;
				let distance = if circle {
					p.length() - half.x
				} else {
					let d = Vec2::new(p.dot(axis), p.perp_dot(axis)).abs() - half;
					d.max(Vec2::ZERO).length() + d.max_element().min(0.)
				};
				let idx = 2 * (y * SIZE + x);
				if body && distance <= 0. {
					data[idx + 1] = data[idx + 1].max((height * (255. / 64.)) as u8);
				}
				let fade = (1. - distance.max(0.) / spread).max(0.);
				let shade = if bottom > 0.08 { 0.54 } else { 0.89 };
				data[idx] = data[idx].max((255. * shade * fade * fade) as u8);
			}
		}
	}
	let mut image = Image::new(
		Extent3d { width: SIZE as u32, height: SIZE as u32, depth_or_array_layers: 1 },
		TextureDimension::D2,
		data,
		TextureFormat::Rg8Unorm,
		RenderAssetUsages::RENDER_WORLD,
	);
	image.sampler = ImageSampler::linear();
	image
}

#[cfg(test)]
mod tests {
	use super::*;
	use urbanization_developments::quarters::QuarterKind;
	#[test]
	fn collector_and_open_avenue_have_distinct_footprints() {
		let q = Quarter::generate(QuarterKind::PalmCourt, 73);
		let image = bake(&q, Quat::IDENTITY);
		let data = image.data.as_ref().unwrap();
		assert_eq!(data.len(), 512 * 512 * 2);
		let at = |x: usize, y: usize| &data[2 * (y * SIZE + x)..][..2];
		assert!(at(256, 128)[1] > 140);
		assert!(at(256, 128)[0] > 150);
		assert_eq!(at(271, 256), [0, 0]);
	}
}
