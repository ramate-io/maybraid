//! Each part shares the same pivot space. Assemble once per shape, independently of dye.
use super::{
	gpu::{Binding, JOINTS},
	recipe::*,
	runtime::Request,
	KinPreview,
};
use crate::{ConceptSpecies, LocomotionCapsule};
use bevy::{
	asset::{io::Reader, AssetLoader, LoadContext, LoadState, RenderAssetUsages},
	mesh::{Indices, PrimitiveTopology},
	prelude::*,
};
use std::{
	collections::VecDeque,
	io::{Cursor, Error, ErrorKind, Read},
};

#[derive(Component)]
pub struct Assemble {
	pub recipe: KinRecipe,
	pub hull: LocomotionCapsule,
}

#[derive(Component)]
pub(super) struct Paint(pub [Mat4; 2]);

impl Dyes {
	fn paint(self) -> Paint {
		let colors = [
			self.skin,
			self.hair,
			self.coat,
			self.cape,
			self.lining,
			self.trim,
			self.trousers,
			self.sash,
		]
		.map(|[r, g, b]| {
			let c = Color::srgb_u8(r, g, b).to_linear();
			Vec4::new(c.red, c.green, c.blue, 1.)
		});
		Paint(std::array::from_fn(|i| {
			Mat4::from_cols(colors[i * 4], colors[i * 4 + 1], colors[i * 4 + 2], colors[i * 4 + 3])
		}))
	}
}

pub(super) struct Part {
	pub(super) positions: Vec<[f32; 3]>,
	pub(super) colors: Vec<[f32; 4]>,
	pub(super) records: Vec<u8>,
	pub(super) indices: Vec<u32>,
}

#[derive(Asset, TypePath)]
pub(super) struct Kit {
	pivots: [Vec3; JOINTS],
	parts: Vec<Part>,
}

fn invalid() -> Error {
	Error::new(ErrorKind::InvalidData, "invalid Braidman kit")
}
fn word(r: &mut Cursor<&[u8]>) -> Result<u32, Error> {
	let mut b = [0; 4];
	r.read_exact(&mut b)?;
	Ok(u32::from_le_bytes(b))
}
fn vector<const N: usize>(r: &mut Cursor<&[u8]>) -> Result<[f32; N], Error> {
	let mut v = [0.; N];
	for f in &mut v {
		*f = f32::from_bits(word(r)?);
		if !f.is_finite() {
			return Err(invalid());
		}
	}
	Ok(v)
}

// Shape in bind space only when a mesh enters the existing cache. Keep
// the pose palette unchanged, including hands, staff and attachment points.
fn fit_torso([x, y, z]: [f32; 3], shape: Shape) -> [f32; 3] {
	let falloff = |a: f32| (1. - a * a).max(0.).powi(2);
	let belly = shape.belly.amount() * falloff((y - 0.464) / 0.18);
	let chest = shape.chest.amount() * falloff((y - 0.572) / 0.093);
	let front = ((z + 0.043) / 0.118).clamp(0., 1.);
	let influence = falloff(((x.abs() - 0.115).max(0.)) / 0.087);
	let hips = shape.hips.amount() * falloff((y - 0.398) / 0.128);
	let seat = shape.butt.amount() * falloff((y - 0.385) / 0.105);
	let back = shape.back.amount() * falloff((y - 0.545) / 0.144);
	let rear = ((0.018 - z) / 0.093).clamp(0., 1.);
	let breadth = 0.24 * belly + 0.23 * chest + 0.26 * hips + 0.09 * back;
	[
		x * (1. + influence * breadth),
		y,
		z + influence
			* (front * (0.087 * belly + 0.047 * chest) - rear * (0.058 * seat + 0.047 * back)
				+ z * breadth * 0.32),
	]
}

// Apply the same continuous displacement to skin, eyelids and painted details.
fn fit_face([x, y, z]: [f32; 3], shape: Shape) -> [f32; 3] {
	let (cx, cy, tip) = match shape.face {
		Face::Neri => (0.0305, 0.774, 0.745),
		Face::Seren => (0.0275, 0.785, 0.741),
		Face::Orr => (0.030, 0.782, 0.743),
	};
	let mask = |u: f32| (1. - u * u).max(0.).powi(2);
	let dx = x.abs() - cx;
	let dy = y - cy;
	let eye = mask(dx / 0.032) * mask(dy / 0.027) * ((z - 0.024) / 0.025).clamp(0., 1.);
	let (width, height, lift) = match shape.eyes {
		Eyes::Natural => (0., 0., 0.),
		Eyes::Almond => (0.24, -0.16, 0.28),
		Eyes::Round => (-0.09, 0.38, -0.10),
		Eyes::Narrow => (0.1, -0.42, 0.06),
	};
	let bridge = mask(x / 0.022) * mask((y - tip) / 0.029) * ((z - 0.050) / 0.028).clamp(0., 1.);
	let (base, rise, depth) = match shape.nose {
		Nose::Natural => (0., 0., 0.),
		Nose::Broad => (0.58, 0., -0.003),
		Nose::High => (-0.17, 0.002, 0.012),
		Nose::Short => (0.08, 0.006, -0.009),
	};
	[
		x + eye * dx * x.signum() * width + x * bridge * base,
		y + eye * (dy * height + dx * lift) + bridge * rise,
		z + bridge * depth,
	]
}

const STYLES: &[u8] = include_bytes!("../../../../../../../assets/characters/kin/braidman.styles");
const EVERYDAY: &[u8] =
	include_bytes!("../../../../../../../assets/characters/kin/braidman.everyday");
// The first eight garments precede the hair and beard pack. Everyday
// garments follow it, then the exposed torso and legs.
const TORSO: usize = 34;
const LEGS: usize = 35;
fn garment_slot(index: usize) -> usize {
	if index < 8 {
		16 + index
	} else {
		30 + index - 8
	}
}
const WEAR: &[u8] = include_bytes!("../../../../../../../assets/characters/kin/braidman.wear");

impl Part {
	pub(super) fn read(r: &mut Cursor<&[u8]>) -> Result<Self, Error> {
		let n = word(r)? as usize;
		let m = word(r)? as usize;
		if !(1..=100_000).contains(&n) || !(3..=600_000).contains(&m) || m % 3 != 0 {
			return Err(invalid());
		}
		let mut part = Part {
			positions: Vec::with_capacity(n),
			colors: Vec::with_capacity(n),
			records: vec![0; 8 * n],
			indices: Vec::with_capacity(m),
		};
		for _ in 0..n {
			part.positions.push(vector(r)?);
		}
		for _ in 0..n {
			let color: [f32; 4] = vector(r)?;
			if !(1.0..=9.0).contains(&color[3]) || color[3].fract() != 0. {
				return Err(invalid());
			}
			part.colors.push(color);
		}
		r.read_exact(&mut part.records)?;
		if !Binding::valid_records(&part.records) {
			return Err(invalid());
		}
		for _ in 0..m {
			let idx = word(r)?;
			if idx as usize >= n {
				return Err(invalid());
			}
			part.indices.push(idx);
		}
		Ok(part)
	}
}

impl Cut {
	/// Bind-pose garment for inventory capture and ground piles. The
	/// wear parts contain baked colors, independent of the actor’s dye channels.
	pub fn garment_mesh(garment: character_items::ClothingMesh) -> Option<Mesh> {
		use character_items::ClothingKind;
		let cut = Self::garment(garment)?;
		let index = 2 * (cut as usize - 1) + usize::from(garment.kind() == ClothingKind::Lower);
		static PARTS: std::sync::OnceLock<Result<Vec<Part>, Error>> = std::sync::OnceLock::new();
		let parts = PARTS.get_or_init(|| {
			let mut r = Cursor::new(WEAR);
			let mut daily = Cursor::new(EVERYDAY);
			(0..8)
				.map(|_| Part::read(&mut r))
				.chain((0..4).map(|_| Part::read(&mut daily)))
				.collect()
		});
		let part = parts.as_ref().ok()?.get(index)?;
		let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
		mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, part.positions.clone());
		mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, part.colors.clone());
		mesh.insert_indices(Indices::U32(part.indices.clone()));
		Some(mesh)
	}
}

/// Make a static capture mesh once per requested still. Fitting the camera
/// against posed points keeps the guard and extended limbs in frame.
pub fn pose_mesh(clip: crate::AnimClip, progress: f32, bust: bool) -> Option<Mesh> {
	static MODEL: std::sync::OnceLock<Result<Kit, Error>> = std::sync::OnceLock::new();
	let kit = MODEL
		.get_or_init(|| {
			Kit::decode(include_bytes!(
				"../../../../../../../assets/characters/kin/braidman.kinparts"
			))
		})
		.as_ref()
		.ok()?;
	let mut palette = super::pose::still(&kit.pivots, clip, progress);
	if bust {
		// Retarget the guard onto the shorter Kin forearms using gameplay IK.
		// Stagger the lead hand to leave air between both fists and the chin.
		super::pose::aim_hands(
			&mut palette,
			&kit.pivots,
			[Transform::from_xyz(-0.111, 0.718, 0.154), Transform::from_xyz(0.142, 0.688, 0.180)],
			Some(Quat::from_rotation_y(-0.24)),
		);
	}
	let mut points = Vec::new();
	let mut indices = Vec::new();
	// Short hair and uncovered shoulders keep the direction of each arm legible.
	for slot in [0, 1, 2, 3, 5, 10] {
		let part = &kit.parts[slot];
		let mut remap = vec![u32::MAX; part.positions.len()];
		for (i, (p, r)) in part.positions.iter().zip(part.records.chunks_exact(8)).enumerate() {
			if bust && p[1] < 0.433 {
				continue;
			}
			let pos = Vec3::from_array(*p);
			let skinned = (0..4)
				.map(|j| palette[r[j] as usize].transform_point3(pos) * (r[4 + j] as f32 / 255.))
				.sum::<Vec3>();
			remap[i] = points.len() as u32;
			points.push(skinned.to_array());
		}
		for tri in part.indices.chunks_exact(3) {
			let ids = [tri[0], tri[1], tri[2]].map(|i| remap[i as usize]);
			if !ids.contains(&u32::MAX) {
				indices.extend(ids);
			}
		}
	}
	let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
	mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, points);
	mesh.insert_indices(Indices::U32(indices));
	mesh.compute_smooth_normals();
	Some(mesh)
}

impl Kit {
	fn decode(data: &[u8]) -> Result<Self, Error> {
		let mut r = Cursor::new(data);
		if word(&mut r)? != u32::from_le_bytes(*b"KIN1") {
			return Err(invalid());
		}
		let mut pivots = [Vec3::ZERO; JOINTS];
		for p in &mut pivots {
			*p = Vec3::from_array(vector(&mut r)?);
		}
		let mut parts = Vec::new();
		// The extra cuts use the same packed layout as the original kit.
		for slot in 0..24 {
			if slot == 16 {
				if r.position() != data.len() as u64 {
					return Err(invalid());
				}
				r = Cursor::new(WEAR);
			}
			parts.push(Part::read(&mut r)?);
		}
		if r.position() != WEAR.len() as u64 {
			return Err(invalid());
		}
		// In the folded bind pose the fists sit beside the upper arms. The
		// proximity bake mixed the wrist into a handful of shoulder vertices.
		// Resolve ambiguous weights on the nearer segment once at load time.
		let skin = &mut parts[0];
		for (point, record) in skin.positions.iter().zip(skin.records.chunks_exact_mut(8)) {
			for i in [9, 12] {
				if !record[..4].contains(&(i as u8)) || !record[..4].contains(&(i as u8 + 2)) {
					continue;
				}
				let pos = Vec3::from_array(*point);
				let elbow = pivots[i + 1];
				let distance = |end: Vec3| {
					let arm = end - elbow;
					let t = ((pos - elbow).dot(arm) / arm.length_squared()).clamp(0., 1.);
					pos.distance_squared(elbow + t * arm)
				};
				let upper = distance(pivots[i]) < distance(pivots[i + 2]);
				let joint = if upper { i } else { i + 2 };
				let hinge = (0.035 - pos.distance(elbow)).max(0.) / 0.035;
				let weight = (hinge * 127.) as u8;
				record.copy_from_slice(&[
					joint as u8,
					(i + 1) as u8,
					0,
					0,
					255 - weight,
					weight,
					0,
					0,
				]);
			}
		}
		// The original Orr head includes two chin tufts. Drop their triangles
		// before adding independent facial hair, keeping the original brow.
		let orr = &mut parts[7];
		orr.indices = orr
			.indices
			.chunks_exact(3)
			.filter(|tri| {
				!tri.iter().all(|&i| {
					let [_, y, z] = orr.positions[i as usize];
					let dye = orr.colors[i as usize][3];
					(dye == 3. && y < 0.75) || (dye == 1. && y < 0.710 && z > 0.047)
				})
			})
			.flatten()
			.copied()
			.collect();
		let mut styles = Cursor::new(STYLES);
		for _ in 0..6 {
			parts.push(Part::read(&mut styles)?);
		}
		if styles.position() != STYLES.len() as u64 {
			return Err(invalid());
		}
		let mut daily = Cursor::new(EVERYDAY);
		for _ in 0..6 {
			parts.push(Part::read(&mut daily)?);
		}
		if daily.position() != EVERYDAY.len() as u64 {
			return Err(invalid());
		}
		Ok(Self { pivots, parts })
	}

	fn mesh(&self, shape: Shape) -> Mesh {
		// Index order is defined by SLOTS in parts.py.
		let mut points = Vec::new();
		let mut colors = Vec::new();
		let mut records = Vec::new();
		let mut indices = Vec::new();
		let mut shape = shape;
		if shape.upper == Cut::Worn {
			shape.upper = Cut::Base;
		}
		if shape.lower == Cut::Worn {
			shape.lower = Cut::Base;
		}
		let hood = shape.upper == Cut::Vesper;
		let upper = shape.upper as usize;
		let lower = shape.lower as usize;
		for slot in [
			0,
			1,
			if lower >= Cut::Reed as usize { LEGS } else { 2 },
			if upper >= Cut::Reed as usize { TORSO } else { 3 },
			5 + shape.face as usize,
			match shape.hair {
				_ if hood => usize::MAX,
				Hair::Ponytail => 8,
				Hair::Bun => 9,
				Hair::Swept => 10,
				Hair::Braids => 24,
				Hair::Afro => 25,
				Hair::Puffs => 26,
				Hair::Bald => usize::MAX,
			},
			match shape.beard {
				Beard::None => usize::MAX,
				Beard::Moustache => 27,
				Beard::Pointed => 28,
				Beard::Full => 29,
			},
			if upper == 0 { 11 + shape.cape as usize } else { garment_slot(2 * (upper - 1)) },
			if upper == 0 && shape.clasp != Clasp::None {
				13 + shape.clasp as usize
			} else {
				usize::MAX
			},
			if lower == 0 { usize::MAX } else { garment_slot(2 * (lower - 1) + 1) },
		] {
			if slot == usize::MAX {
				continue;
			}
			let part = &self.parts[slot];
			let base = points.len() as u32;
			if (5..=7).contains(&slot)
				|| (27..=29).contains(&slot)
				|| (matches!(slot, 8..=10 | 16 | 24..=26) && shape.head_size != Volume::default())
			{
				let anchor = self.pivots[2];
				points.extend(part.positions.iter().map(|p| {
					// Vesper combines the hood and shoulder wrap in one draw.
					let p = Vec3::from_array(match slot {
						5..=7 => fit_face(*p, shape),
						16 => fit_torso(*p, shape),
						27..=29 if shape.face == Face::Neri => [p[0], p[1] + 0.005, p[2] - 0.003],
						_ => *p,
					});
					let t = ((p.y - anchor.y + 0.04) / 0.12).clamp(0., 1.);
					(p + (p - anchor) * (0.24 * t * shape.head_size.amount())).to_array()
				}));
			} else if matches!(slot, 0 | 2 | 3 | 11..=23 | 30..=35)
				&& [shape.belly, shape.chest, shape.hips, shape.butt, shape.back]
					.iter()
					.any(|v| *v != Volume::default())
			{
				points.extend(part.positions.iter().copied().map(|p| fit_torso(p, shape)));
			} else {
				points.extend_from_slice(&part.positions);
			}
			if slot == 0 && upper >= Cut::Reed as usize {
				// The arms share the coat's sleeve dye channel on covered cuts.
				colors.extend(part.colors.iter().copied().map(|mut col| {
					if col[3] == 4.0 {
						col[3] = 2.0;
					}
					col
				}));
			} else {
				colors.extend_from_slice(&part.colors);
			}
			records.extend_from_slice(&part.records);
			indices.extend(part.indices.iter().map(|i| base + i));
		}
		let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
		mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, points);
		mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
		mesh.insert_indices(Indices::U32(indices));
		let binding = Binding { pivots: self.pivots, records };
		assert!(binding.attach(&mut mesh));
		mesh
	}
}

#[derive(Default, TypePath)]
pub(super) struct KitLoader;
impl AssetLoader for KitLoader {
	type Asset = Kit;
	type Settings = ();
	type Error = Error;
	async fn load(
		&self,
		reader: &mut dyn Reader,
		_: &(),
		_: &mut LoadContext<'_>,
	) -> Result<Kit, Error> {
		let mut data = Vec::new();
		reader.read_to_end(&mut data).await?;
		Kit::decode(&data)
	}
	fn extensions(&self) -> &[&str] {
		&["kinparts"]
	}
}

#[derive(Default)]
pub(super) struct Cache {
	kit: Option<Handle<Kit>>,
	binding: Option<Handle<Binding>>,
	shapes: VecDeque<(Shape, Handle<Mesh>)>,
}

pub(super) fn assemble(
	mut commands: Commands,
	assets: Res<AssetServer>,
	kits: Res<Assets<Kit>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut bindings: ResMut<Assets<Binding>>,
	mut cache: Local<Cache>,
	pending: Query<(Entity, &Assemble, Option<&Children>)>,
	mut existing: Query<(&mut KinPreview, Option<&Mesh3d>), With<Paint>>,
) {
	if pending.is_empty() {
		return;
	}
	let handle = cache.kit.get_or_insert_with(|| assets.load("characters/kin/braidman.kinparts"));
	let Some(kit) = kits.get(&*handle) else {
		if let LoadState::Failed(err) = assets.load_state(handle.id()) {
			warn!("Keeping original Braidman after kit load failed: {err}");
			for (root, _, _) in &pending {
				commands.entity(root).remove::<Assemble>();
			}
		}
		return;
	};
	let binding = cache
		.binding
		.get_or_insert_with(|| bindings.add(Binding { pivots: kit.pivots, records: Vec::new() }))
		.clone();
	for (root, request, children) in &pending {
		let Assemble { recipe, hull } = *request;
		let mesh = if let Some((_, mesh)) = cache.shapes.iter().find(|(k, _)| *k == recipe.shape) {
			mesh.clone()
		} else {
			let mesh = meshes.add(kit.mesh(recipe.shape));
			if cache.shapes.len() >= 12 {
				cache.shapes.pop_front();
			}
			cache.shapes.push_back((recipe.shape, mesh.clone()));
			mesh
		};
		commands.entity(root).remove::<Assemble>();
		// Keep the rig, pose, mesh tag and camera stable during an edit.
		if let Some(child) = children.and_then(|kids| kids.iter().find(|id| existing.contains(*id)))
		{
			let (mut preview, ready) = existing.get_mut(child).unwrap();
			commands.entity(child).insert(recipe.dyes.paint());
			if preview.mesh != mesh {
				preview.mesh = mesh.clone();
				if ready.is_some() {
					commands
						.entity(child)
						.insert(Mesh3d(mesh))
						.remove::<bevy::camera::primitives::Aabb>();
				}
			}
			continue;
		}
		let half = hull.half_height();
		commands.spawn((
			Name::new("Kin Braidman"),
			ChildOf(root),
			Transform::from_xyz(0., -half, 0.)
				.with_scale(Vec3::splat(half + hull.preview_aabb().max.y)),
			Visibility::Inherited,
			KinPreview { mesh },
			recipe.dyes.paint(),
			Request {
				species: ConceptSpecies::Braidman,
				member: 0,
				binding: Some(binding.clone()),
			},
		));
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::species::braidman::BraidmanConfig;
	#[test]
	fn folded_arms_do_not_bind_the_shoulder_to_the_fist() {
		let kit = Kit::decode(include_bytes!(
			"../../../../../../../assets/characters/kin/braidman.kinparts"
		))
		.unwrap();
		let skin = &kit.parts[0];
		assert!(Binding::valid_records(&skin.records));
		for bones in skin.records.chunks_exact(8).map(|v| &v[..4]) {
			for arm in [9, 12] {
				assert!(!bones.contains(&arm) || !bones.contains(&(arm + 2)));
			}
		}
	}

	#[test]
	fn inventory_cuts_match_the_worn_meshes() {
		use character_items::{ClothingKind, ClothingMesh};
		let kit = Kit::decode(include_bytes!(
			"../../../../../../../assets/characters/kin/braidman.kinparts"
		))
		.unwrap();
		for (slot, &item) in ClothingMesh::KIN.iter().enumerate() {
			let icon = Cut::garment_mesh(item).unwrap();
			let part = &kit.parts[garment_slot(slot)];
			assert_eq!(icon.count_vertices(), part.positions.len());
			assert_eq!(icon.indices().unwrap().len(), part.indices.len());
			assert!(part.colors.iter().all(|rgba| rgba[3] == 1.));
			let shape = KinRecipe::dressed().fitted(&[item]).shape;
			let cut = Cut::ALL[1 + slot / 2];
			if item.kind() == ClothingKind::Lower {
				assert_eq!((shape.upper, shape.lower), (Cut::Base, cut));
			} else {
				assert_eq!((shape.upper, shape.lower), (cut, Cut::Base));
			}
		}
		assert!(Cut::garment_mesh(ClothingMesh::TankTop).is_none());
	}

	#[test]
	fn classic_and_custom_recipes_round_trip() {
		let mut config = BraidmanConfig::default_preview();
		let saved = serde_json::to_value(&config).unwrap();
		assert!(saved.get("kin").is_none());
		assert_eq!(serde_json::from_value::<BraidmanConfig>(saved).unwrap(), config);
		let mut recipe = KinRecipe::default();
		recipe.shape.face = Face::Orr;
		recipe.shape.clasp = Clasp::None;
		recipe.dyes.hair = [127, 53, 201];
		config.kin = Some(recipe);
		let saved = serde_json::to_value(&config).unwrap();
		assert_eq!(serde_json::from_value::<BraidmanConfig>(saved).unwrap(), config);
	}
	#[test]
	fn old_shapes_default_to_neutral_and_volumes_are_local() {
		let old: Shape = serde_json::from_str(
			r#"{"face":"neri","hair":"ponytail","cape":"draped","clasp":"river"}"#,
		)
		.unwrap();
		assert_eq!(old, KinRecipe::default().shape);
		let gut = [0.05, 0.474, 0.09];
		let ribs = [0.05, 0.58, 0.09];
		let mut large = old;
		large.belly.adjust(1.);
		let mut broad = old;
		broad.chest.adjust(1.);
		assert_eq!(fit_torso(gut, old), gut);
		assert!(fit_torso(gut, large)[2] > gut[2] + 0.08);
		assert_eq!(fit_torso(gut, broad), gut);
		assert!(fit_torso(ribs, broad)[0] > ribs[0] * 1.2);
		for p in [[0., 0.8, 0.1], [0., 0.2, 0.], [0.22, 0.48, 0.]] {
			assert_eq!(fit_torso(p, large), p);
		}
	}

	#[test]
	fn new_shape_controls_are_local_and_independent() {
		let mut shape = KinRecipe::dressed().shape;
		shape.hips.adjust(1.);
		assert!(fit_torso([0.09, 0.398, 0.], shape)[0] > 0.11);
		shape.butt.adjust(1.);
		assert!(fit_torso([0., 0.385, -0.08], shape)[2] < -0.13);
		shape.back.adjust(1.);
		assert!(fit_torso([0., 0.545, -0.08], shape)[2] < -0.12);
		assert_eq!(fit_torso([0., 0.2, 0.], shape), [0., 0.2, 0.]);
		let eye = [0.039, 0.779, 0.065];
		let tip = [0.008, 0.745, 0.083];
		shape.eyes = Eyes::Narrow;
		assert!(fit_face(eye, shape)[1] < eye[1]);
		assert_eq!(fit_face(tip, shape), tip);
		shape.nose = Nose::Broad;
		assert!(fit_face(tip, shape)[0] > tip[0]);
	}

	#[test]
	fn every_mix_has_valid_skin_and_indices() {
		let binary = include_bytes!("../../../../../../../assets/characters/kin/braidman.kinparts");
		let kit = Kit::decode(binary).unwrap();
		assert!(Kit::decode(&binary[..binary.len() - 1]).is_err());
		let mut count = 0;
		for &face in Face::ALL {
			for &hair in Hair::ALL {
				for &cape in Cape::ALL {
					for &clasp in Clasp::ALL {
						let mesh = kit.mesh(Shape {
							face,
							hair,
							cape,
							clasp,
							..KinRecipe::default().shape
						});
						assert!(Binding::attached(&mesh));
						assert!(mesh.indices().unwrap().iter().all(|i| i < mesh.count_vertices()));
						count += 1;
					}
				}
			}
		}
		assert_eq!(count, Face::ALL.len() * Hair::ALL.len() * Cape::ALL.len() * Clasp::ALL.len());
		for &upper in Cut::ALL {
			for &lower in Cut::ALL {
				let mesh = kit.mesh(Shape { upper, lower, ..KinRecipe::default().shape });
				assert!(Binding::attached(&mesh));
				assert!(mesh.indices().unwrap().iter().all(|i| i < mesh.count_vertices()));
			}
		}
	}

	#[test]
	fn old_size_names_and_new_slider_keys_are_stable() {
		for (name, expected) in [("slim", 0), ("regular", 22), ("full", 63), ("large", 100)] {
			let value: Volume = serde_json::from_value(serde_json::json!(name)).unwrap();
			assert_eq!(serde_json::to_value(value).unwrap(), serde_json::json!(expected));
		}
		let mut v = Volume::default();
		assert!(!v.adjust(f32::NAN));
		assert!(v.adjust(-2.));
		assert_eq!(v.fraction(), 0.);
		assert!(!v.adjust(-1.));
		assert!(v.adjust(0.37));
		assert_eq!(v.fraction(), 0.37);
	}

	#[test]
	fn explicit_garments_override_only_their_own_layer() {
		use character_items::ClothingMesh;
		let mut look = KinRecipe::dressed();
		look.shape.upper = Cut::Thorn;
		let dressed = look.fitted(&[ClothingMesh::TankTop, ClothingMesh::Pants]);
		assert_eq!(dressed.shape.upper, Cut::Thorn);
		assert_eq!(dressed.shape.lower, Cut::Kestrel);
		assert_eq!(look.fitted(&[]).shape.lower, Cut::Base);
	}
}
