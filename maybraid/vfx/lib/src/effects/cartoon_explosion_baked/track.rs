//! Validated immutable samples from the delivered sparse little-endian track.
use bevy::prelude::*;
use serde::Deserialize;

use crate::ScalarCurve;

pub(crate) const TRACK_DURATION: f32 = 14.;
const RATE: f32 = 30.;
const SAMPLE_COUNT: usize = 421;
const ROW_BYTES: usize = 64;
const FIELDS: [&str; 16] = [
	"px", "py", "pz", "qx", "qy", "qz", "qw", "sx", "sy", "sz", "dissolve", "tone", "ox", "oy",
	"oz", "openness",
];
const SHARED_MESHES: [&str; 6] =
	["puff_0", "puff_1", "puff_2", "puff_small_0", "puff_small_1", "puff_small_2"];

#[derive(Deserialize)]
struct Manifest {
	schema: String,
	duration_s: f32,
	sample_rate_hz: f32,
	sample_count: usize,
	track: TrackHeader,
	meshes: Vec<Mesh>,
	elements: Vec<Element>,
}

#[derive(Deserialize)]
struct TrackHeader {
	file: String,
	fields: Vec<String>,
	floats_per_sample: usize,
	byte_length: usize,
}

#[derive(Deserialize)]
struct Mesh {
	index: usize,
	name: String,
	file: String,
	kind: Kind,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
	Puff,
	Spike,
}

impl Kind {
	pub(crate) fn is_spike(self) -> bool {
		self == Self::Spike
	}

	pub(crate) fn label(self) -> &'static str {
		match self {
			Self::Puff => "puff",
			Self::Spike => "spike",
		}
	}
}

#[derive(Deserialize)]
pub(crate) struct Element {
	pub(crate) id: usize,
	pub(crate) mesh: usize,
	pub(crate) kind: Kind,
	pub(crate) first_sample: usize,
	sample_count: usize,
	byte_offset: usize,
	birth_s: f32,
	death_s: f32,
}

impl Element {
	pub(crate) fn end_index(&self) -> usize {
		self.first_sample + self.sample_count - 1
	}

	pub(crate) fn end(&self) -> f32 {
		self.end_index() as f32 / RATE
	}

	pub(crate) fn spike_dissolve(
		&self,
		samples: &[[f32; 16]],
		duration: f32,
	) -> Option<ScalarCurve> {
		if !self.kind.is_spike() {
			return None;
		}
		// Spike dissolution in the export is a clamped linear ramp. Its
		// zero-scale pads are separate from the interior retraction.
		let mut ramp = samples.iter().enumerate().filter(|(_, row)| {
			row[10] > 0. && row[10] < 1. && Vec3::from_slice(&row[7..10]).min_element() > 1e-7
		});
		let (first, a) = ramp.next()?;
		let (last, b) = ramp.last()?;
		let rise = b[10] - a[10];
		if rise <= 0. {
			return None;
		}
		let seconds = (last - first) as f32 / (RATE * rise);
		let start = (self.first_sample + first) as f32 / RATE - a[10] * seconds;
		Some(ScalarCurve::linear(0., 1.).during(start / duration, (start + seconds) / duration))
	}
}

pub(crate) struct Track {
	pub(crate) elements: Vec<Element>,
	pub(crate) meshes: Vec<String>,
	rows: Vec<[f32; 16]>,
}

impl Track {
	pub(crate) fn bundled() -> Result<Self, String> {
		Self::decode(
			include_bytes!(concat!(
				env!("CARGO_MANIFEST_DIR"),
				"/../../assets/vfx/dust/cartoon_explosion_baked/cartoon_explosion.explosion.json"
			)),
			include_bytes!(concat!(
				env!("CARGO_MANIFEST_DIR"),
				"/../../assets/vfx/dust/cartoon_explosion_baked/cartoon_explosion.track.bin"
			)),
		)
	}

	fn decode(json: &[u8], bytes: &[u8]) -> Result<Self, String> {
		let manifest: Manifest = serde_json::from_slice(json).map_err(|error| error.to_string())?;
		if manifest.schema != "maybraid.cartoon-explosion.v1"
			|| manifest.duration_s != TRACK_DURATION
			|| manifest.sample_rate_hz != RATE
			|| manifest.sample_count != SAMPLE_COUNT
			|| manifest.track.file != "cartoon_explosion.track.bin"
			|| manifest.track.fields != FIELDS
			|| manifest.track.floats_per_sample != FIELDS.len()
			|| manifest.track.byte_length != bytes.len()
			|| bytes.len() != 2_970_304
			|| manifest.elements.len() != 349
			|| manifest.meshes.len() != 17
		{
			return Err("unexpected manifest version or track layout".into());
		}

		let mut meshes = Vec::with_capacity(manifest.meshes.len());
		for (i, mesh) in manifest.meshes.iter().enumerate() {
			let expected = match i {
				0..=9 => format!("puff_{i}"),
				10 => "spike_0".into(),
				_ => format!("puff_small_{}", i - 11),
			};
			if mesh.index != i
				|| mesh.name != expected
				|| mesh.file != format!("meshes/{expected}.glb")
				|| mesh.kind.is_spike() != (i == 10)
			{
				return Err(format!("invalid mesh reference {i}"));
			}
			let dir = if SHARED_MESHES.contains(&mesh.name.as_str()) {
				"runtime_smoke"
			} else {
				"dust/cartoon_explosion_baked"
			};
			meshes.push(format!("vfx/{dir}/{}#Mesh0/Primitive0", mesh.file));
		}

		let mut offset = 0usize;
		for (i, element) in manifest.elements.iter().enumerate() {
			let limit = element.first_sample.checked_add(element.sample_count);
			if element.id != i
				|| element.mesh >= meshes.len()
				|| element.kind != manifest.meshes[element.mesh].kind
				|| element.sample_count < 2
				|| limit.is_none_or(|end| end > SAMPLE_COUNT)
				|| element.byte_offset != offset
				|| !element.birth_s.is_finite()
				|| !element.death_s.is_finite()
				|| element.birth_s < element.first_sample as f32 / RATE - 1e-5
				|| element.death_s < element.birth_s
				|| element.death_s > element.end() + 1. / RATE + 1e-5
			{
				return Err(format!("invalid active range or offset at element {i}"));
			}
			offset += element.sample_count * ROW_BYTES;
		}
		if offset != bytes.len() {
			return Err("track bytes do not match element ranges".into());
		}

		let mut rows = Vec::with_capacity(bytes.len() / ROW_BYTES);
		for sample in bytes.chunks_exact(ROW_BYTES) {
			let row = std::array::from_fn::<_, 16, _>(|i| {
				let i = 4 * i;
				f32::from_le_bytes([sample[i], sample[i + 1], sample[i + 2], sample[i + 3]])
			});
			if row.iter().any(|x| !x.is_finite())
				|| (Self::rotation(&row).length() - 1.).abs() > 1e-3
				|| row[7..10].iter().any(|&x| x < 0.)
				|| [row[10], row[11], row[15]].iter().any(|x| !(0. ..=1.).contains(x))
			{
				return Err(format!("invalid sample {}", rows.len()));
			}
			rows.push(row);
		}
		let track = Self { elements: manifest.elements, meshes, rows };
		for element in &track.elements {
			let samples = track.samples(element);
			let is_pad = |s: &[f32; 16]| s[7..10] == [0., 0., 0.] && s[10] == 1.;
			if (element.first_sample > 0 && !is_pad(&samples[0]))
				|| (element.end_index() + 1 < SAMPLE_COUNT && !is_pad(&samples[samples.len() - 1]))
				|| samples
					.windows(2)
					.any(|p| Self::rotation(&p[0]).dot(Self::rotation(&p[1])) < -1e-5)
			{
				return Err(format!("invalid padding or quaternion continuity at {}", element.id));
			}
		}
		Ok(track)
	}

	pub(crate) fn samples(&self, element: &Element) -> &[[f32; 16]] {
		let first = element.byte_offset / ROW_BYTES;
		&self.rows[first..first + element.sample_count]
	}

	fn rotation(row: &[f32; 16]) -> Quat {
		Quat::from_xyzw(row[3], row[4], row[5], row[6])
	}

	pub(crate) fn pose(samples: &[[f32; 16]], first: usize, time: f32) -> Transform {
		let start = first as f32 / RATE;
		let last = samples.len() - 1;
		let end = (first + last) as f32 / RATE;
		if time < start || time > end || !time.is_finite() {
			return Transform::IDENTITY.with_scale(Vec3::ZERO);
		}
		let index = if time == start {
			0.
		} else if time == end {
			last as f32
		} else {
			(time * RATE - first as f32).clamp(0., last as f32)
		};
		let low = index.floor() as usize;
		let a = &samples[low];
		let b = &samples[(low + 1).min(last)];
		let weight = index - low as f32;
		Transform {
			translation: Vec3::from_slice(&a[..3]).lerp(Vec3::from_slice(&b[..3]), weight),
			rotation: Self::rotation(a).lerp(Self::rotation(b), weight).normalize(),
			scale: Vec3::from_slice(&a[7..10]).lerp(Vec3::from_slice(&b[7..10]), weight),
		}
	}
}

#[cfg(test)]
mod tests {
	use bevy::prelude::*;

	use crate::effects::cartoon_explosion_baked::track::{Track, RATE};

	#[test]
	fn bundled_track_agrees_with_delivered_pose_and_visibility() -> Result<(), String> {
		let track = Track::bundled()?;
		let first = track.elements.first().ok_or("missing first element")?;
		let samples = track.samples(first);
		let sample = Track::pose(samples, first.first_sample, 0.35);
		// Interpolated element 0 from the source delivery's reference.json.
		assert!(sample.translation.abs_diff_eq(Vec3::new(0.716289, 2.3065224, -0.057555), 1e-5));
		assert!(sample.scale.abs_diff_eq(Vec3::new(1.332337, 1.380170, 1.332337), 1e-5));
		assert!(sample
			.rotation
			.abs_diff_eq(Quat::from_xyzw(-0.164347, -0.624326, -0.317897, 0.694369), 1e-5,));
		assert_eq!(Track::pose(samples, first.first_sample, first.end()).scale, Vec3::ZERO);
		assert_eq!(Track::pose(samples, first.first_sample, 0.).scale, Vec3::ZERO);
		let visible = |time| {
			track
				.elements
				.iter()
				.filter(|e| {
					Track::pose(track.samples(e), e.first_sample, time).scale.min_element() > 1e-7
				})
				.count()
		};
		assert_eq!(visible(297. / RATE), 172);
		assert_eq!(visible(14.), 0);
		Ok(())
	}

	#[test]
	fn packaged_mesh_references_exist() -> Result<(), String> {
		let track = Track::bundled()?;
		let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
		for mesh in &track.meshes {
			let (file, label) = mesh.split_once('#').ok_or("missing primitive label")?;
			assert_eq!(label, "Mesh0/Primitive0");
			assert!(assets.join(file).is_file(), "{file}");
		}
		Ok(())
	}
}
