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

struct Part {
	positions: Vec<[f32; 3]>,
	colors: Vec<[f32; 4]>,
	records: Vec<u8>,
	indices: Vec<u32>,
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
	let breadth = 0.24 * belly + 0.23 * chest;
	[
		x * (1. + influence * breadth),
		y,
		z + influence * (front * (0.087 * belly + 0.047 * chest) + z * breadth * 0.32),
	]
}

const WEAR: &[u8] = include_bytes!("../../../../../../../assets/characters/kin/braidman.wear");

impl Part {
	fn read(r: &mut Cursor<&[u8]>) -> Result<Self, Error> {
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
	/// Bind-pose garment for inventory capture and ground piles. The eight
	/// wear parts contain baked colors, independent of the actor’s dye channels.
	pub fn garment_mesh(garment: character_items::ClothingMesh) -> Option<Mesh> {
		use character_items::ClothingKind;
		let cut = Self::garment(garment)?;
		let index = 2 * (cut as usize - 1) + usize::from(garment.kind() == ClothingKind::Lower);
		static PARTS: std::sync::OnceLock<Result<Vec<Part>, Error>> = std::sync::OnceLock::new();
		let parts = PARTS.get_or_init(|| {
			let mut r = Cursor::new(WEAR);
			(0..8).map(|_| Part::read(&mut r)).collect()
		});
		let part = parts.as_ref().ok()?.get(index)?;
		let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
		mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, part.positions.clone());
		mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, part.colors.clone());
		mesh.insert_indices(Indices::U32(part.indices.clone()));
		Some(mesh)
	}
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
			2,
			3,
			5 + shape.face as usize,
			if hood { usize::MAX } else { 8 + shape.hair as usize },
			if upper == 0 { 11 + shape.cape as usize } else { 14 + 2 * upper },
			if upper == 0 && shape.clasp != Clasp::None {
				13 + shape.clasp as usize
			} else {
				usize::MAX
			},
			if lower == 0 { usize::MAX } else { 15 + 2 * lower },
		] {
			if slot == usize::MAX {
				continue;
			}
			let part = &self.parts[slot];
			let base = points.len() as u32;
			if ((5..=10).contains(&slot) || slot == 16) && shape.head_size != Volume::default() {
				let anchor = self.pivots[2];
				points.extend(part.positions.iter().map(|p| {
					// Vesper combines the hood and shoulder wrap in one draw.
					let p = Vec3::from_array(if slot == 16 { fit_torso(*p, shape) } else { *p });
					let t = ((p.y - anchor.y + 0.04) / 0.12).clamp(0., 1.);
					(p + (p - anchor) * (0.24 * t * shape.head_size.amount())).to_array()
				}));
			} else if matches!(slot, 0 | 2 | 3 | 11..=23)
				&& (shape.belly != Volume::default() || shape.chest != Volume::default())
			{
				points.extend(part.positions.iter().copied().map(|p| fit_torso(p, shape)));
			} else {
				points.extend_from_slice(&part.positions);
			}
			colors.extend_from_slice(&part.colors);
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
	fn inventory_cuts_match_the_worn_meshes() {
		use character_items::{ClothingKind, ClothingMesh};
		let kit = Kit::decode(include_bytes!(
			"../../../../../../../assets/characters/kin/braidman.kinparts"
		))
		.unwrap();
		for (slot, &item) in ClothingMesh::KIN.iter().enumerate() {
			let icon = Cut::garment_mesh(item).unwrap();
			let part = &kit.parts[16 + slot];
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
		assert_eq!(count, 72);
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
